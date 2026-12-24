extern crate std;
use self::std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};
use super::*;
use crate::Stat;

#[derive(Default)]
struct TestFs {
    nodes: RefCell<BTreeMap<String, (u8, u16, Vec<u8>)>>,
    handles: RefCell<BTreeMap<u32, (String, usize)>>,
    next: Cell<u32>,
    fail_write: Cell<Option<Errno>>,
    fail_publish: Cell<Option<Errno>>,
    collide: Cell<bool>,
    fail_finish: Cell<bool>,
    source_changed: Cell<bool>,
}

impl TestFs {
    fn insert(&self, path: &str, kind: u8, content: &[u8]) {
        self.nodes
            .borrow_mut()
            .insert(path.into(), (kind, 0o755, content.into()));
    }
    fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.nodes.borrow().get(path).map(|node| node.2.clone())
    }
    fn settled(&self) {
        assert!(self.handles.borrow().is_empty());
        assert!(self
            .nodes
            .borrow()
            .keys()
            .all(|path| !path.contains(".sun-transfer-")));
    }
}

impl Backend for TestFs {
    fn canonical(&self, path: &str, directory: bool) -> Result<String, Errno> {
        let stat = self.stat(path)?;
        if directory && stat.stat.file_type != FT_DIR {
            return Err(Errno::NotDir);
        }
        Ok(path.into())
    }
    fn stat(&self, path: &str) -> Result<TimedStat, Errno> {
        let nodes = self.nodes.borrow();
        let (kind, mode, bytes) = nodes.get(path).ok_or(Errno::NoEntry)?;
        let stat = Stat {
            size: bytes.len() as u64,
            file_type: *kind,
            mode: *mode,
            ..Stat::zeroed()
        };
        Ok(TimedStat {
            stat,
            mtime_ns: 1,
            ctime_ns: 1,
        })
    }
    fn fstat(&self, fd: Fd) -> Result<TimedStat, Errno> {
        let handles = self.handles.borrow();
        let (path, offset) = handles.get(&fd.0).ok_or(Errno::BadFd)?;
        let mut stat = self.stat(path)?;
        if *offset != 0 && self.source_changed.get() {
            stat.mtime_ns += 1;
        }
        Ok(stat)
    }
    fn open(&self, path: &str, directory: bool) -> Result<Fd, Errno> {
        self.canonical(path, directory)?;
        let fd = self.next.get() + 1;
        self.next.set(fd);
        self.handles.borrow_mut().insert(fd, (path.into(), 0));
        Ok(Fd(fd))
    }
    fn close(&self, fd: Fd) -> Result<(), Errno> {
        self.handles
            .borrow_mut()
            .remove(&fd.0)
            .ok_or(Errno::BadFd)?;
        Ok(())
    }
    fn create(&self, dir: Fd, path: &str, mode: u16, directory: bool) -> Result<Fd, Errno> {
        assert_eq!(
            self.handles.borrow().get(&dir.0).unwrap().0,
            path.rsplit_once('/').unwrap().0
        );
        if self.stat(path).is_ok() {
            return Err(Errno::Exists);
        }
        self.nodes.borrow_mut().insert(
            path.into(),
            (if directory { FT_DIR } else { FT_FILE }, mode, Vec::new()),
        );
        self.open(path, directory)
    }
    fn read(&self, fd: Fd, output: &mut [u8]) -> Result<usize, Errno> {
        let mut handles = self.handles.borrow_mut();
        let (path, offset) = handles.get_mut(&fd.0).ok_or(Errno::BadFd)?;
        let nodes = self.nodes.borrow();
        let bytes = &nodes.get(path).ok_or(Errno::NoEntry)?.2[*offset..];
        let count = output.len().min(bytes.len()).min(7);
        output[..count].copy_from_slice(&bytes[..count]);
        *offset += count;
        Ok(count)
    }
    fn write(&self, fd: Fd, bytes: &[u8]) -> Result<usize, Errno> {
        if let Some(failure) = self.fail_write.get() {
            return Err(failure);
        }
        let mut handles = self.handles.borrow_mut();
        let (path, offset) = handles.get_mut(&fd.0).ok_or(Errno::BadFd)?;
        let count = bytes.len().min(3);
        self.nodes
            .borrow_mut()
            .get_mut(path)
            .unwrap()
            .2
            .extend_from_slice(&bytes[..count]);
        *offset += count;
        Ok(count)
    }
    fn finish(&self, _: Fd) -> Result<(), Errno> {
        if self.fail_finish.get() {
            Err(Errno::Failed)
        } else {
            Ok(())
        }
    }
    fn mutate(&self, fd: Fd, source: &str, target: Option<(Fd, &str)>) -> Result<(), Errno> {
        assert_eq!(self.handles.borrow().get(&fd.0).unwrap().0, source);
        if let Some((_, target)) = target {
            if let Some(failure) = self.fail_publish.get() {
                return Err(failure);
            }
            if self.collide.replace(false) {
                self.insert(target, FT_FILE, b"concurrent");
            }
            if self.stat(target).is_ok() {
                return Err(Errno::Exists);
            }
        }
        let mut nodes = self.nodes.borrow_mut();
        let data = nodes.remove(source).ok_or(Errno::NoEntry)?;
        if let Some((_, target)) = target {
            nodes.insert(target.into(), data);
        }
        Ok(())
    }
    fn visit(
        &self,
        path: &str,
        mut visit: impl FnMut(crate::DirectoryRecord<'_>) -> bool,
    ) -> Result<(), Errno> {
        let names: Vec<_> = self
            .nodes
            .borrow()
            .keys()
            .filter(|name| {
                name.rsplit_once('/')
                    .is_some_and(|(parent, _)| parent == path)
            })
            .cloned()
            .collect();
        for name in names {
            let stat = self.stat(&name)?.stat;
            if !visit(crate::DirectoryRecord {
                name: name.rsplit('/').next().unwrap().as_bytes(),
                kind: stat.file_type,
                size: stat.size,
            }) {
                break;
            }
        }
        Ok(())
    }
}

struct Probe {
    state: State,
    trace: Vec<State>,
    counts: Counts,
    choice: Choice,
    cancel_preparing: bool,
    cancel_at: Option<u64>,
    cancel_commit: bool,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            state: State::Queued,
            trace: Vec::new(),
            counts: Counts::default(),
            choice: Choice::Skip,
            cancel_preparing: false,
            cancel_at: None,
            cancel_commit: false,
        }
    }
}
impl Observer for Probe {
    fn phase(&mut self, state: State) {
        self.state = state;
        self.trace.push(state);
    }
    fn checkpoint(&mut self) -> bool {
        !(self.cancel_preparing && self.state == State::Preparing)
            && self.cancel_at.is_none_or(|bytes| self.counts.bytes < bytes)
    }
    fn begin_commit(&mut self) -> bool {
        self.trace.push(State::Finalizing);
        !self.cancel_commit
    }
    fn progress(&mut self, counts: Counts) {
        self.counts = counts;
    }
    fn current(&mut self, _: &str) {}
    fn conflict(&mut self, _: Conflict) -> Choice {
        self.trace.push(State::WaitingForConflict);
        self.choice
    }
}

fn fixture(paths: &[&str], cut: bool) -> (TestFs, Request) {
    let fs = TestFs::default();
    fs.insert("/input", FT_DIR, b"");
    fs.insert("/output", FT_DIR, b"");
    let request = Request {
        id: 17,
        cut,
        paths: paths.iter().map(|path| (*path).into()).collect(),
        destination: "/output".into(),
    };
    (fs, request)
}

#[test]
fn streaming_short_reads_and_writes_count_confirmed_bytes() {
    let (fs, request) = fixture(&["/input/a", "/input/empty", "/input/tree"], false);
    let payload = b"abcdefghijklm nopqrstuvwxyz";
    fs.insert("/input/a", FT_FILE, payload);
    fs.insert("/input/empty", FT_FILE, b"");
    fs.insert("/input/tree", FT_DIR, b"");
    fs.insert("/input/tree/empty-dir", FT_DIR, b"");
    fs.insert("/input/tree/b", FT_FILE, payload);
    let mut probe = Probe::default();
    let result = run(&fs, &request, &mut probe);
    assert_eq!(result.state, State::Completed);
    assert_eq!(fs.bytes("/output/a").as_deref(), Some(payload.as_slice()));
    assert_eq!(
        fs.bytes("/output/tree/b").as_deref(),
        Some(payload.as_slice())
    );
    assert_eq!(
        fs.stat("/output/tree/empty-dir").unwrap().stat.file_type,
        FT_DIR
    );
    assert_eq!(fs.bytes("/output/empty"), Some(Vec::new()));
    assert_eq!(probe.counts.bytes, 2 * payload.len() as u64);
    assert_eq!(probe.counts.done, 5);
    assert_eq!(probe.counts.remaining(), Some((0, 0)));
    assert_eq!(probe.counts.percent(State::Finalizing), Some(99));
    assert_eq!(probe.counts.percent(State::Completed), Some(100));
    fs.settled();
}

#[test]
fn publication_race_keep_both_preserves_other_writer() {
    let (fs, request) = fixture(&["/input/report.txt"], false);
    fs.insert("/input/report.txt", FT_FILE, b"copied");
    fs.collide.set(true);
    let mut probe = Probe {
        choice: Choice::KeepBoth,
        ..Probe::default()
    };
    assert_eq!(run(&fs, &request, &mut probe).state, State::Completed);
    assert!(probe.trace.contains(&State::WaitingForConflict));
    assert_eq!(fs.bytes("/output/report.txt").unwrap(), b"concurrent");
    assert_eq!(fs.bytes("/output/report (copy).txt").unwrap(), b"copied");
    fs.settled();
}

#[test]
fn cancel_preparation_stream_and_commit_leave_sources_and_previous_publications() {
    for probe in [
        Probe {
            cancel_preparing: true,
            ..Probe::default()
        },
        Probe {
            cancel_at: Some(12),
            ..Probe::default()
        },
        Probe {
            cancel_commit: true,
            ..Probe::default()
        },
    ] {
        let (fs, request) = fixture(&["/input/first", "/input/second"], false);
        fs.insert("/input/first", FT_FILE, b"first");
        fs.insert("/input/second", FT_FILE, b"many bytes from second");
        let keep_first = probe.cancel_at.is_some();
        let result = run(&fs, &request, &mut { probe });
        assert_eq!(result.state, State::Cancelled);
        assert_eq!(
            fs.bytes("/input/second").unwrap(),
            b"many bytes from second"
        );
        assert_eq!(fs.bytes("/output/second"), None);
        assert_eq!(fs.bytes("/output/first").is_some(), keep_first);
        fs.settled();
    }
}

#[test]
fn faults_and_source_changes_do_not_publish_or_discard_original() {
    for case in 0..5 {
        let (fs, request) = fixture(&["/input/data"], false);
        fs.insert("/input/data", FT_FILE, b"data");
        match case {
            0 => fs.fail_write.set(Some(Errno::NoSpace)),
            1 => fs.fail_write.set(Some(Errno::Access)),
            2 => fs.fail_publish.set(Some(Errno::Unsupported)),
            3 => fs.fail_finish.set(true),
            4 => fs.source_changed.set(true),
            _ => unreachable!(),
        }
        assert_eq!(
            run(&fs, &request, &mut Probe::default()).state,
            State::Failed
        );
        assert_eq!(fs.bytes("/input/data").unwrap(), b"data");
        assert_eq!(fs.bytes("/output/data"), None);
        fs.settled();
    }
}

#[test]
fn cut_selection_records_non_prefix_completion_and_rejects_cross_filesystem_move() {
    let (fs, request) = fixture(&["/input/first", "/input/second"], true);
    fs.insert("/input/first", FT_FILE, b"first");
    fs.insert("/input/second", FT_FILE, b"second");
    fs.insert("/output/first", FT_FILE, b"existing");
    let mut probe = Probe::default();
    let result = run(&fs, &request, &mut probe);
    assert_eq!(result.outcomes, [Outcome::Skipped, Outcome::Completed]);
    assert_eq!(result.state, State::CompletedWithErrors);
    assert_eq!(probe.counts.bytes, 0);
    assert_eq!(fs.bytes("/input/first").unwrap(), b"first");
    assert_eq!(fs.bytes("/output/first").unwrap(), b"existing");
    assert_eq!(fs.bytes("/output/second").unwrap(), b"second");
    fs.fail_publish.set(Some(Errno::Unsupported));
    let request = Request {
        paths: ["/input/first".into()].into(),
        destination: "/output".into(),
        id: 18,
        cut: true,
    };
    assert_eq!(
        run(&fs, &request, &mut Probe::default()).state,
        State::Failed
    );
    assert_eq!(fs.bytes("/input/first").unwrap(), b"first");
    fs.settled();
}

#[test]
fn history_bounds_stalls_pauses_and_clock_anomalies() {
    let mut history = History::default();
    assert!(!history.record(SAMPLE_NS, 0, 0));
    assert!(!history.record(SAMPLE_NS - 1, 0, 0));
    assert!(!history.record(SAMPLE_NS, 0, 0));
    assert!(history.record(2 * SAMPLE_NS, SAMPLE_NS, 5_000_000_000));
    assert_eq!(history.iter().last().unwrap().rate, Some(25_000_000_000));
    assert!(history.record(3 * SAMPLE_NS, SAMPLE_NS, 5_000_000_000));
    assert_eq!(history.iter().last().unwrap().rate, None);
    for tick in 4..=400 {
        history.record(tick * SAMPLE_NS, (tick - 2) * SAMPLE_NS, 5_000_000_000);
    }
    assert_eq!(history.iter().count(), 300);
    assert_eq!(history.iter().next().unwrap().wall, 101 * SAMPLE_NS);
    assert_eq!(history.iter().last().unwrap().rate, Some(0));
    assert_eq!(rate(u64::MAX, 1), Some(u64::MAX));
    let counts = Counts {
        bytes: 5_000_000_000,
        total: Some((10_000_000_000, 2)),
        ..Counts::default()
    };
    assert_eq!(counts.percent(State::Running), Some(50));
    assert_eq!(eta(counts, 0), None);
    assert_eq!(eta(counts, 2_000_000_000), Some(2));
}
