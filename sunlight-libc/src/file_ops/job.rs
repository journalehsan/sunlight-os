//! Bounded transfer execution. Scheduling and presentation are caller-owned.
use super::{child, copy_name, format, normalize, within, String, Vec};
use crate::{Errno, Fd, TimedStat, FT_DIR, FT_FILE};

#[cfg(test)]
#[path = "job_tests.rs"]
mod tests;

pub const MAX_SOURCES: usize = 64;
const MAX_DEPTH: usize = 32;
const MAX_NODES: u64 = 8192;
const SAMPLES: usize = 300;
pub const SAMPLE_NS: u64 = 200_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Queued,
    Preparing,
    Running,
    PauseRequested,
    Paused,
    ResumeRequested,
    WaitingForConflict,
    Cancelling,
    Finalizing,
    Completed,
    CompletedWithErrors,
    Cancelled,
    Failed,
}

impl State {
    pub fn terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::CompletedWithErrors | Self::Cancelled | Self::Failed
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Skip,
    KeepBoth,
    Cancel,
}

#[derive(Clone, Debug)]
pub struct Conflict {
    pub source: String,
    pub destination: String,
    pub existing: Option<(u64, u64)>,
    pub incoming: (u64, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pending,
    Completed,
    Skipped,
    Failed(&'static str),
}

pub struct Request {
    pub id: u64,
    pub cut: bool,
    pub paths: Vec<String>,
    pub destination: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub total: Option<(u64, u64)>,
    pub bytes: u64,
    pub done: u64,
    pub failed: u64,
    pub skipped: u64,
    pub retired_bytes: u64,
    pub retired_items: u64,
}

impl Counts {
    pub fn remaining(&self) -> Option<(u64, u64)> {
        self.total.map(|(bytes, items)| {
            (
                bytes.saturating_sub(self.bytes.saturating_add(self.retired_bytes)),
                items.saturating_sub(self.done.saturating_add(self.retired_items)),
            )
        })
    }

    pub fn percent(&self, state: State) -> Option<u32> {
        if state == State::Completed {
            return Some(100);
        }
        let (bytes, items) = self.total?;
        let (done, total) = if bytes != 0 {
            (self.bytes, bytes)
        } else {
            (self.done, items)
        };
        Some(((u128::from(done) * 100 / u128::from(total.max(1))).min(99)) as u32)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub wall: u64,
    pub rate: Option<u64>,
}

pub struct History {
    samples: [Sample; SAMPLES],
    next: usize,
    len: usize,
    previous: Option<(u64, u64, u64)>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            samples: [Sample::default(); SAMPLES],
            next: 0,
            len: 0,
            previous: None,
        }
    }
}

pub fn rate(bytes: u64, ns: u64) -> Option<u64> {
    (ns != 0).then(|| {
        ((u128::from(bytes) * 1_000_000_000) / u128::from(ns)).min(u128::from(u64::MAX)) as u64
    })
}

impl History {
    pub fn record(&mut self, wall: u64, active: u64, bytes: u64) -> bool {
        let Some((then, elapsed, transferred)) = self.previous else {
            self.previous = Some((wall, active, bytes));
            return false;
        };
        let Some(interval) = wall.checked_sub(then) else {
            return false;
        };
        if interval < SAMPLE_NS {
            return false;
        }
        let delta = active
            .checked_sub(elapsed)
            .filter(|value| *value <= interval);
        let rate = delta
            .zip(bytes.checked_sub(transferred))
            .and_then(|(ns, bytes)| rate(bytes, ns));
        self.samples[self.next] = Sample { wall, rate };
        self.next = (self.next + 1) % SAMPLES;
        self.len = (self.len + 1).min(SAMPLES);
        self.previous = Some((wall, active, bytes));
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = Sample> + '_ {
        let first = (self.next + SAMPLES - self.len) % SAMPLES;
        (0..self.len).map(move |index| self.samples[(first + index) % SAMPLES])
    }
}

pub fn eta(counts: Counts, active_ns: u64) -> Option<u64> {
    let (remaining, _) = counts.remaining()?;
    if active_ns < 1_000_000_000 || counts.bytes == 0 || remaining == 0 {
        return None;
    }
    let speed = rate(counts.bytes, active_ns)?.max(1);
    Some(remaining.div_ceil(speed).min(7 * 24 * 60 * 60))
}

pub trait Observer {
    fn phase(&mut self, state: State);
    fn checkpoint(&mut self) -> bool;
    fn begin_commit(&mut self) -> bool;
    fn progress(&mut self, counts: Counts);
    fn current(&mut self, path: &str);
    fn conflict(&mut self, conflict: Conflict) -> Choice;
}

/// The same execution code runs with the native VFS and deterministic hosted fixtures.
pub trait Backend {
    fn canonical(&self, path: &str, directory: bool) -> Result<String, Errno>;
    fn stat(&self, path: &str) -> Result<TimedStat, Errno>;
    fn fstat(&self, fd: Fd) -> Result<TimedStat, Errno>;
    fn open(&self, path: &str, directory: bool) -> Result<Fd, Errno>;
    fn close(&self, fd: Fd) -> Result<(), Errno>;
    fn create(&self, dir: Fd, path: &str, mode: u16, directory: bool) -> Result<Fd, Errno>;
    fn read(&self, fd: Fd, bytes: &mut [u8]) -> Result<usize, Errno>;
    fn write(&self, fd: Fd, bytes: &[u8]) -> Result<usize, Errno>;
    fn finish(&self, fd: Fd) -> Result<(), Errno>;
    fn mutate(&self, fd: Fd, source: &str, target: Option<(Fd, &str)>) -> Result<(), Errno>;
    fn visit(
        &self,
        path: &str,
        visit: impl FnMut(crate::DirectoryRecord<'_>) -> bool,
    ) -> Result<(), Errno>;
}

pub struct Native;

impl Backend for Native {
    fn canonical(&self, path: &str, directory: bool) -> Result<String, Errno> {
        let mut bytes = [0; crate::NATIVE_PATH_MAX];
        let len = if directory {
            crate::resolve_directory_path(path.as_bytes(), &mut bytes)?
        } else {
            crate::resolve_path(path.as_bytes(), &mut bytes)?
        };
        Ok(String::from(
            core::str::from_utf8(&bytes[..len]).map_err(|_| Errno::Inval)?,
        ))
    }
    fn stat(&self, path: &str) -> Result<TimedStat, Errno> {
        crate::with_native_path(path.as_bytes(), |path| {
            let mut out = TimedStat::zeroed();
            crate::sys::check(unsafe {
                crate::sys::syscall2(
                    crate::sys::SYS_STAT_TIMED,
                    path.as_ptr() as u64,
                    &mut out as *mut _ as u64,
                )
            })
            .map(|_| out)
        })
    }
    fn fstat(&self, fd: Fd) -> Result<TimedStat, Errno> {
        crate::fstat_timed(fd)
    }
    fn open(&self, path: &str, directory: bool) -> Result<Fd, Errno> {
        let flags = if directory { 0x1_0000 } else { 0 };
        crate::with_native_path(path.as_bytes(), |path| {
            crate::open_v1(path, flags | crate::O_CLOEXEC | crate::O_NOFOLLOW, 0)
        })
    }
    fn close(&self, fd: Fd) -> Result<(), Errno> {
        crate::close(fd)
    }
    fn create(&self, dir: Fd, path: &str, mode: u16, directory: bool) -> Result<Fd, Errno> {
        crate::guarded_file_create(dir, path.as_bytes(), mode, directory)
    }
    fn read(&self, fd: Fd, bytes: &mut [u8]) -> Result<usize, Errno> {
        crate::read(fd, bytes)
    }
    fn write(&self, fd: Fd, bytes: &[u8]) -> Result<usize, Errno> {
        crate::write(fd, bytes)
    }
    fn finish(&self, fd: Fd) -> Result<(), Errno> {
        crate::file_finish(fd)
    }
    fn mutate(&self, fd: Fd, source: &str, target: Option<(Fd, &str)>) -> Result<(), Errno> {
        crate::guarded_file_mutation(
            fd,
            source.as_bytes(),
            target.map(|(dir, path)| (dir, path.as_bytes())),
        )
    }
    fn visit(
        &self,
        path: &str,
        visit: impl FnMut(crate::DirectoryRecord<'_>) -> bool,
    ) -> Result<(), Errno> {
        crate::visit_directory_v1(
            path.as_bytes(),
            &mut [0; crate::DIRECTORY_PAGE_BYTES],
            visit,
        )
    }
}

struct Handle<'a, B: Backend> {
    fs: &'a B,
    fd: Option<Fd>,
}

impl<'a, B: Backend> Handle<'a, B> {
    fn new(fs: &'a B, fd: Fd) -> Self {
        Self { fs, fd: Some(fd) }
    }
    fn fd(&self) -> Fd {
        self.fd.unwrap()
    }
    fn close(mut self) -> Result<(), Errno> {
        self.fs.close(self.fd.take().unwrap())
    }
}

impl<B: Backend> Drop for Handle<'_, B> {
    fn drop(&mut self) {
        if let Some(fd) = self.fd.take() {
            let _ = self.fs.close(fd);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Cancel,
    Skip,
    Error(&'static str),
}

impl From<&'static str> for Stop {
    fn from(message: &'static str) -> Self {
        Self::Error(message)
    }
}

fn io_error(error: Errno, otherwise: &'static str) -> Stop {
    Stop::Error(match error {
        Errno::ReadOnly => "The destination is read-only",
        Errno::Access => "Permission denied during transfer",
        Errno::NoSpace | Errno::NoMemory => "Destination storage or memory is full",
        Errno::Unsupported => "Safe transfer is unavailable on this filesystem",
        Errno::Busy => "File or filesystem is busy",
        Errno::BadFd => "A file or directory changed during the transfer",
        _ => otherwise,
    })
}

fn signature(stat: TimedStat) -> (u8, u64, u16, u64, u64) {
    (
        stat.stat.file_type,
        stat.stat.size,
        stat.stat.mode,
        stat.mtime_ns,
        stat.ctime_ns,
    )
}

#[derive(Clone, Copy, Default)]
struct Work {
    bytes: u64,
    items: u64,
}

pub struct ResultSet {
    pub state: State,
    pub outcomes: Vec<Outcome>,
    pub error: Option<&'static str>,
}

struct Engine<'a, B, O> {
    fs: &'a B,
    observer: &'a mut O,
    counts: Counts,
    id: u64,
    serial: u64,
    nodes: u64,
    buffer: [u8; crate::DIRECTORY_PAGE_BYTES],
}

impl<B: Backend, O: Observer> Engine<'_, B, O> {
    fn check(&mut self) -> Result<(), Stop> {
        if self.observer.checkpoint() {
            Ok(())
        } else {
            Err(Stop::Cancel)
        }
    }

    fn begin_commit(&mut self) -> Result<(), Stop> {
        if self.observer.begin_commit() {
            Ok(())
        } else {
            Err(Stop::Cancel)
        }
    }

    fn scan(&mut self, path: &str, depth: usize, total: &mut Work) -> Result<(), Stop> {
        self.check()?;
        self.nodes += 1;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err("Folder exceeds the transfer size or depth limit".into());
        }
        let stat = self
            .fs
            .stat(path)
            .map_err(|e| io_error(e, "Source is unavailable"))?;
        total.items += 1;
        match stat.stat.file_type {
            FT_FILE => {
                total.bytes = total
                    .bytes
                    .checked_add(stat.stat.size)
                    .ok_or("Total size is too large")?;
                Ok(())
            }
            FT_DIR => self.children(path, |engine, source, _| {
                engine.scan(source, depth + 1, total)
            }),
            _ => Err("Unsupported source type".into()),
        }
    }

    fn children(
        &mut self,
        path: &str,
        mut visit: impl FnMut(&mut Self, &str, &str) -> Result<(), Stop>,
    ) -> Result<(), Stop> {
        let mut result = Ok(());
        self.fs
            .visit(path, |entry| {
                if matches!(entry.name, b"." | b"..") {
                    return true;
                }
                result = (|| {
                    let name =
                        core::str::from_utf8(entry.name).map_err(|_| "Invalid source name")?;
                    let source = child(path, name)?;
                    visit(self, &source, name)
                })();
                result.is_ok()
            })
            .map_err(|e| io_error(e, "Cannot enumerate source folder"))?;
        result
    }

    fn alternate(
        &mut self,
        folder: &str,
        name: &str,
        directory: bool,
        number: &mut usize,
    ) -> Result<String, Stop> {
        while *number < 999 {
            self.check()?;
            *number += 1;
            let name = copy_name(name, directory, *number);
            let path = child(folder, &name)?;
            match self.fs.stat(&path) {
                Err(Errno::NoEntry) => return Ok(path),
                Ok(_) => (),
                Err(error) => return Err(io_error(error, "Cannot check candidate name")),
            }
        }
        Err("No unused copy name is available".into())
    }

    fn publish<T>(
        &mut self,
        source: &str,
        stat: TimedStat,
        folder: &str,
        auto_keep: bool,
        mut publish: impl FnMut(&mut Self, &str) -> Result<T, Errno>,
    ) -> Result<(T, String), Stop> {
        let name = source.rsplit('/').next().ok_or("Invalid source name")?;
        let directory = stat.stat.file_type == FT_DIR;
        let mut target = child(folder, name)?;
        let mut number = 0;
        let mut keep = auto_keep;
        if keep {
            target = self.alternate(folder, name, directory, &mut number)?;
        }
        loop {
            self.check()?;
            self.begin_commit()?;
            let result = publish(self, &target);
            self.observer.phase(State::Running);
            match result {
                Ok(value) => return Ok((value, target)),
                Err(Errno::Exists) => {
                    if !keep {
                        let existing = self
                            .fs
                            .stat(&target)
                            .ok()
                            .map(|info| (info.stat.size, info.mtime_ns));
                        match self.observer.conflict(Conflict {
                            source: String::from(source),
                            destination: target.clone(),
                            incoming: (stat.stat.size, stat.mtime_ns),
                            existing,
                        }) {
                            Choice::Skip => return Err(Stop::Skip),
                            Choice::Cancel => return Err(Stop::Cancel),
                            Choice::KeepBoth => keep = true,
                        }
                    }
                    target = self.alternate(folder, name, directory, &mut number)?;
                }
                Err(error) => return Err(io_error(error, "Cannot publish the destination")),
            }
        }
    }

    fn stage(&mut self, parent: Fd, folder: &str, mode: u16) -> Result<(Fd, String), Stop> {
        for _ in 0..16 {
            self.check()?;
            self.serial += 1;
            let name = format!(".sun-transfer-{:x}-{:x}", self.id, self.serial);
            let path = child(folder, &name)?;
            match self.fs.create(parent, &path, mode, false) {
                Ok(fd) => return Ok((fd, path)),
                Err(Errno::Exists) => (),
                Err(error) => return Err(io_error(error, "Cannot stage a destination file")),
            }
        }
        Err("Cannot allocate a unique staging name".into())
    }

    fn copy(
        &mut self,
        source: &str,
        folder: &str,
        parent: Fd,
        depth: usize,
        auto_keep: bool,
    ) -> Result<(), Stop> {
        self.check()?;
        self.nodes += 1;
        if depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err("Folder changed or exceeds the transfer limit".into());
        }
        self.observer.current(source);
        let stat = self
            .fs
            .stat(source)
            .map_err(|e| io_error(e, "Cannot read source metadata"))?;
        let mode = stat.stat.mode & 0o777;
        if stat.stat.file_type == FT_DIR {
            let (fd, target) =
                self.publish(source, stat, folder, auto_keep, |engine, target| {
                    engine.fs.create(parent, target, mode, true)
                })?;
            let child_dir = Handle::new(self.fs, fd);
            self.children(source, |engine, path, _| {
                engine.copy(path, &target, child_dir.fd(), depth + 1, false)
            })?;
            if signature(stat)
                != signature(self.fs.stat(source).map_err(|_| "Source folder changed")?)
            {
                return Err("Source folder changed during copy; published files were kept".into());
            }
            child_dir
                .close()
                .map_err(|_| "Cannot release destination directory")?;
        } else if stat.stat.file_type == FT_FILE {
            self.copy_file(source, folder, parent, stat, auto_keep)?;
        } else {
            return Err("Unsupported source type".into());
        }
        self.counts.done += 1;
        self.observer.progress(self.counts);
        Ok(())
    }

    fn copy_file(
        &mut self,
        source: &str,
        folder: &str,
        parent: Fd,
        stat: TimedStat,
        auto_keep: bool,
    ) -> Result<(), Stop> {
        let input = Handle::new(
            self.fs,
            self.fs
                .open(source, false)
                .map_err(|e| io_error(e, "Cannot open source"))?,
        );
        if signature(stat)
            != signature(
                self.fs
                    .fstat(input.fd())
                    .map_err(|_| "Cannot validate source")?,
            )
        {
            return Err("Source changed before opening".into());
        }
        let (fd, stage) = self.stage(parent, folder, stat.stat.mode & 0o777)?;
        let output = Handle::new(self.fs, fd);
        let result = (|| {
            let mut size = 0u64;
            loop {
                self.check()?;
                let read = self
                    .fs
                    .read(input.fd(), &mut self.buffer)
                    .map_err(|e| io_error(e, "Cannot read source file"))?;
                if read == 0 {
                    break;
                }
                size = size
                    .checked_add(read as u64)
                    .ok_or("Source size overflow")?;
                if read > self.buffer.len() || size > stat.stat.size {
                    return Err("Source grew while being copied".into());
                }
                let mut offset = 0;
                while offset < read {
                    self.check()?;
                    let written = self
                        .fs
                        .write(fd, &self.buffer[offset..read])
                        .map_err(|e| io_error(e, "Cannot write destination"))?;
                    if written == 0 || written > read - offset {
                        return Err("Destination write made no valid progress".into());
                    }
                    offset += written;
                    self.counts.bytes = self.counts.bytes.saturating_add(written as u64);
                    self.observer.progress(self.counts);
                }
            }
            if size != stat.stat.size
                || signature(stat)
                    != signature(
                        self.fs
                            .fstat(input.fd())
                            .map_err(|_| "Cannot validate source")?,
                    )
            {
                return Err("Source changed during copy".into());
            }
            input.close().map_err(|_| "Cannot release source file")?;
            self.check()?;
            self.observer.phase(State::Finalizing);
            self.fs
                .finish(fd)
                .map_err(|e| io_error(e, "Cannot finish destination file"))?;
            self.observer.phase(State::Running);
            self.publish(source, stat, folder, auto_keep, |engine, target| {
                engine.fs.mutate(fd, &stage, Some((parent, target)))
            })?;
            Ok(())
        })();
        if result.is_err() {
            match self.fs.mutate(fd, &stage, None) {
                Ok(()) | Err(Errno::NoEntry | Errno::BadFd) => (),
                Err(_) => return Err("Could not confirm staging cleanup; source was kept".into()),
            }
        }
        let close = output
            .close()
            .map_err(|_| Stop::Error("Cannot release destination file"));
        result.and(close)
    }
}

pub fn run<B: Backend, O: Observer>(fs: &B, request: &Request, observer: &mut O) -> ResultSet {
    let mut engine = Engine {
        fs,
        observer,
        counts: Counts::default(),
        id: request.id,
        serial: 0,
        nodes: 0,
        buffer: [0; crate::DIRECTORY_PAGE_BYTES],
    };
    let mut outcomes = Vec::new();
    engine.observer.phase(State::Preparing);
    let mut execute = || -> Result<(), Stop> {
        if !(1..=MAX_SOURCES).contains(&request.paths.len()) {
            return Err("Select between 1 and 64 source items".into());
        }
        outcomes.resize(request.paths.len(), Outcome::Pending);
        engine.check()?;
        let dest = fs
            .canonical(&normalize(&request.destination)?, true)
            .map_err(|e| io_error(e, "Destination directory is unavailable"))?;
        let parent = Handle::new(
            fs,
            fs.open(&dest, true)
                .map_err(|e| io_error(e, "Cannot open destination directory"))?,
        );
        let mut paths = Vec::<Option<String>>::new();
        let mut work = Vec::new();
        let mut known = Work::default();
        for (index, path) in request.paths.iter().enumerate() {
            engine.check()?;
            let mut item = Work::default();
            let prepared = (|| {
                let source = fs
                    .canonical(&normalize(path)?, false)
                    .map_err(|e| io_error(e, "Clipboard source is unavailable"))?;
                if source == "/" || within(&dest, &source) {
                    return Err("Cannot transfer a folder into itself or its children".into());
                }
                if paths
                    .iter()
                    .flatten()
                    .any(|old| within(&source, old) || within(old, &source))
                {
                    return Err("Duplicate or overlapping source".into());
                }
                engine.observer.current(&source);
                if request.cut {
                    item.items = 1;
                } else {
                    engine.scan(&source, 0, &mut item)?;
                }
                known.bytes = known
                    .bytes
                    .checked_add(item.bytes)
                    .ok_or("Transfer size overflow")?;
                known.items += item.items;
                Ok(source)
            })();
            match prepared {
                Ok(source) => {
                    paths.push(Some(source));
                    work.push(item);
                }
                Err(Stop::Error(message)) => {
                    outcomes[index] = Outcome::Failed(message);
                    paths.push(None);
                    work.push(Work::default());
                    engine.counts.failed += 1;
                }
                Err(stop) => return Err(stop),
            }
        }
        engine.nodes = 0;
        engine.counts.total = Some((known.bytes, known.items));
        engine.observer.progress(engine.counts);
        engine.observer.phase(State::Running);
        for (index, source) in paths.iter().enumerate() {
            let Some(source) = source else {
                continue;
            };
            engine.check()?;
            engine.observer.current(source);
            let same = source
                .rsplit_once('/')
                .is_some_and(|(parent, _)| (if parent.is_empty() { "/" } else { parent }) == dest);
            let before = engine.counts;
            let result = if request.cut {
                (|| {
                    if same {
                        return Err("Item is already in this folder".into());
                    }
                    let stat = fs.stat(source).map_err(|_| "Move source is unavailable")?;
                    if !matches!(stat.stat.file_type, FT_FILE | FT_DIR) {
                        return Err("Unsupported move source".into());
                    }
                    let input = Handle::new(
                        fs,
                        fs.open(source, stat.stat.file_type == FT_DIR)
                            .map_err(|e| io_error(e, "Cannot retain move source"))?,
                    );
                    if signature(stat)
                        != signature(
                            fs.fstat(input.fd())
                                .map_err(|_| "Cannot validate move source")?,
                        )
                    {
                        return Err("Move source changed before opening".into());
                    }
                    engine.publish(source, stat, &dest, false, |engine, target| {
                        engine
                            .fs
                            .mutate(input.fd(), source, Some((parent.fd(), target)))
                    })?;
                    engine.counts.done += 1;
                    Ok(())
                })()
            } else {
                engine.copy(source, &dest, parent.fd(), 0, same)
            };
            match result {
                Ok(()) => outcomes[index] = Outcome::Completed,
                Err(Stop::Cancel) => return Err(Stop::Cancel),
                Err(stop) => {
                    let left_items = work[index]
                        .items
                        .saturating_sub(engine.counts.done - before.done);
                    let left_bytes = work[index]
                        .bytes
                        .saturating_sub(engine.counts.bytes - before.bytes);
                    engine.counts.retired_items += left_items;
                    engine.counts.retired_bytes =
                        engine.counts.retired_bytes.saturating_add(left_bytes);
                    outcomes[index] = match stop {
                        Stop::Skip => {
                            engine.counts.skipped += left_items.max(1);
                            Outcome::Skipped
                        }
                        Stop::Error(message) => {
                            engine.counts.failed += 1;
                            Outcome::Failed(message)
                        }
                        Stop::Cancel => unreachable!(),
                    };
                }
            }
            engine.observer.progress(engine.counts);
        }
        parent
            .close()
            .map_err(|_| "Cannot release destination directory")?;
        Ok(())
    };
    let (state, error) = match execute() {
        Ok(()) => {
            let error = outcomes.iter().find_map(|outcome| match outcome {
                Outcome::Failed(message) => Some(*message),
                Outcome::Skipped => Some("Some items were skipped"),
                _ => None,
            });
            let state = if error.is_none() {
                State::Completed
            } else if engine.counts.done != 0 || engine.counts.skipped != 0 {
                State::CompletedWithErrors
            } else {
                State::Failed
            };
            (state, error)
        }
        Err(Stop::Cancel) => (State::Cancelled, None),
        Err(Stop::Error(message)) => (State::Failed, Some(message)),
        Err(Stop::Skip) => unreachable!(),
    };
    engine.observer.phase(state);
    ResultSet {
        state,
        outcomes,
        error,
    }
}
