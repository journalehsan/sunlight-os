use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{atomic::Ordering::Relaxed, mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
use sunlight_fetch::managed::{self, Control, Stream, STORAGE};
const WAIT: Duration = Duration::from_millis(250);
type Result<T> = std::result::Result<T, &'static str>;

pub fn root() -> io::Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or(io::Error::other("Missing home"))?)
        .canonicalize()?;
    let root = home.join(".sunlight-downloads");
    if !root.exists() {
        fs::DirBuilder::new().mode(0o700).create(&root)?
    }
    let m = root.symlink_metadata()?;
    if !m.is_dir() || m.mode() & 0o077 != 0 || m.uid() != fs::metadata("/proc/self")?.uid() {
        return Err(io::Error::other("Private storage required"));
    }
    Ok(root)
}
fn valid_hash(s: &str) -> bool {
    s.is_empty() || s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn leaf(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 150
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-()".contains(&b))
}
pub(super) fn directory(root: &Path, folder: &str) -> Result<File> {
    let base = root.parent().ok_or(STORAGE)?.join("Downloads");
    if !base.exists() {
        fs::create_dir(&base).map_err(|_| STORAGE)?
    }
    let open = |p: PathBuf| {
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
            .open(p)
            .map_err(|_| STORAGE)
    };
    let d = open(base)?;
    if folder.is_empty() {
        return Ok(d);
    }
    if !leaf(folder) {
        return Err("Choose an existing folder inside Downloads");
    }
    open(at(&d).join(folder))
}
fn at(d: &File) -> PathBuf {
    use std::os::fd::AsRawFd;
    PathBuf::from(format!("/proc/self/fd/{}", d.as_raw_fd()))
}
fn part(id: u64) -> String {
    format!(".sunlight-{id}.partial")
}
fn checksum(file: &mut File) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(file, &mut hash).map_err(|_| STORAGE)?;
    Ok(format!("{:x}", hash.finalize()))
}

impl Queue {
    fn apply(&mut self, root: &Path, a: Action) -> Result<&'static str> {
        match a {
            Action::List => return Ok(""),
            Action::Limit => self.limit = self.limit % 3 + 1,
            Action::Connections => {
                self.connections = match self.connections {
                    1 => 4,
                    4 => 8,
                    _ => 1,
                }
            }
            Action::Add(url, folder, mut name, expected) => {
                if !valid_hash(&expected) {
                    return Err("Expected SHA-256 must be 64 hexadecimal digits");
                }
                let expected = expected.to_ascii_lowercase();
                if self.jobs.len() >= 64 {
                    return Err("Queue full");
                }
                let u = managed::source(&url)?;
                if name.is_empty() {
                    name = u.infer_filename()
                }
                if !leaf(&name) {
                    return Err("Enter a safe filename");
                }
                let d = directory(root, &folder)?;
                if at(&d).join(&name).try_exists().map_err(|_| STORAGE)?
                    || self
                        .jobs
                        .iter()
                        .any(|j| j.name == name && j.folder == folder)
                {
                    return Err("Already exists. Change filename to keep both or cancel");
                }
                let id = self.next;
                self.next = self.next.checked_add(1).ok_or("Queue full")?;
                self.jobs.push(Job {
                    id,
                    url,
                    name,
                    folder,
                    state: Queued,
                    error: String::new(),
                    count: self.connections,
                    tag: None,
                    total: None,
                    parts: vec![],
                    active: 0,
                    speed: 0,
                    history: vec![],
                    tries: 0,
                    digest: String::new(),
                    expected,
                });
                return Ok("Added");
            }
            Action::First(id) => {
                let i = self
                    .jobs
                    .iter()
                    .position(|j| j.id == id && j.state == Queued)
                    .ok_or("Select a queued transfer")?;
                let j = self.jobs.remove(i);
                self.jobs.insert(0, j)
            }
            Action::Remove(id) => {
                let i = self
                    .jobs
                    .iter()
                    .position(|j| j.id == id)
                    .ok_or("No selection")?;
                let j = &mut self.jobs[i];
                if j.busy() {
                    if matches!(j.state, Finalizing | Cancelling) {
                        return Err("Please wait");
                    }
                    j.state = Cancelling
                } else {
                    if j.state != Completed && !j.digest.is_empty() {
                        let d = directory(root, &j.folder)?;
                        let p = at(&d).join(part(id));
                        let mut f = open_part(&p, false)?;
                        if checksum(&mut f)? != j.digest {
                            return Err("Partial changed; retained");
                        }
                        fs::remove_file(p).map_err(|_| STORAGE)?;
                    }
                    self.jobs.remove(i);
                }
            }
            Action::Pause(id) | Action::Resume(id) => {
                let mut changed = false;
                for j in &mut self.jobs {
                    if id != 0 && j.id != id {
                        continue;
                    }
                    if matches!(a, Action::Pause(_)) && j.pause() {
                        j.state = if j.busy() { Pausing } else { Paused };
                        changed = true
                    }
                    if matches!(a, Action::Resume(_))
                        && j.resume()
                        && (id != 0 || j.state == Paused)
                    {
                        j.state = Queued;
                        j.tries = 0;
                        j.error.clear();
                        changed = true
                    }
                }
                if !changed {
                    return Err("Action unavailable for this state");
                }
            }
        }
        Ok("Updated")
    }
}
fn open_part(p: &Path, new: bool) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .mode(0o600)
        .create_new(new)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)
        .map_err(|_| STORAGE)?;
    let m = f.metadata().map_err(|_| STORAGE)?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(STORAGE);
    }
    Ok(f)
}
type Plan = (Option<u64>, Option<String>, usize);
#[derive(Default)]
struct Live {
    control: Control,
    plan: Mutex<Option<Plan>>,
}
struct Running {
    live: Arc<Live>,
    task: tokio::task::JoinHandle<Outcome>,
    last: Instant,
    bytes: u64,
}
struct Outcome {
    result: Result<u64>,
    digest: String,
    dir: Option<File>,
}
fn transfer(root: &Path, j: &Job, l: &Live) -> Outcome {
    let mut out = Outcome {
        result: Err(STORAGE),
        digest: j.digest.clone(),
        dir: None,
    };
    out.result = (|| {
        let stream = Stream::probe(&j.url, j.count)?;
        let d = directory(root, &j.folder)?;
        let p = at(&d).join(part(j.id));
        let mut file = open_part(&p, j.digest.is_empty())?;
        let saved = if j.digest.is_empty() {
            None
        } else {
            if checksum(&mut file)? != j.digest {
                return Err("Partial changed; retained");
            }
            if j.bytes() == 0 {
                None
            } else {
                Some((
                    j.tag.as_deref().ok_or("Restart required")?,
                    j.total.ok_or("Invalid size")?,
                    j.parts.as_slice(),
                ))
            }
        };
        if let Some((tag, n, _)) = saved {
            if stream.validator() != Some(tag) || stream.total() != Some(n) {
                return Err("Resource changed; partial retained");
            }
        }
        *l.plan.lock().unwrap() = Some((
            stream.total(),
            stream.validator().map(str::to_owned),
            stream.count(),
        ));
        let result = stream.run(&file, &l.control, saved);
        file.sync_all().map_err(|_| STORAGE)?;
        use std::io::Seek;
        file.rewind().map_err(|_| STORAGE)?;
        out.digest = checksum(&mut file)?;
        if fs::symlink_metadata(&p).map_err(|_| STORAGE)?.ino()
            != file.metadata().map_err(|_| STORAGE)?.ino()
        {
            return Err(STORAGE);
        }
        out.dir = Some(d);
        result
    })();
    out
}
fn publish(d: &File, j: &Job) -> Result<()> {
    if !j.expected.is_empty() && j.digest != j.expected {
        return Err("SHA-256 mismatch; partial retained");
    }
    let path = at(d).join(part(j.id));
    fs::hard_link(&path, at(d).join(&j.name))
        .map_err(|_| "Publication failed or destination exists")?;
    fs::remove_file(path)
        .and_then(|_| d.sync_all())
        .map_err(|_| STORAGE)
}
fn notify(state: State) {
    if !cfg!(test)
        && matches!(state, Completed | Failed)
        && std::env::var_os("SUNLIGHT_DOWNLOADS_QUIET").is_none()
    {
        // A missing desktop notification daemon must not accumulate children.
        static PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if PENDING.swap(true, Relaxed) {
            return;
        }
        std::thread::spawn(move || {
            let _ = Command::new("notify-send")
                .args(["Sunlight Downloads", &format!("Download {state:?}")])
                .status();
            PENDING.store(false, Relaxed);
        });
    }
}
async fn tick(
    root: &Path,
    q: &mut Queue,
    running: &mut HashMap<u64, Running>,
    retry: &mut HashMap<u64, Instant>,
) {
    for j in &mut q.jobs {
        if j.state == Retry && retry.get(&j.id).is_none_or(|t| *t <= Instant::now()) {
            j.state = Queued
        }
        if let Some(w) = running.get_mut(&j.id) {
            let c = &w.live.control;
            if matches!(j.state, Pausing | Cancelling) {
                c.stop.store(true, Relaxed)
            }
            let finished = w.task.is_finished();
            if let Some((size, tag, count)) = w.live.plan.lock().unwrap().clone() {
                j.total = size;
                j.tag = tag;
                j.count = count;
                if j.state == Connecting {
                    j.state = Downloading
                }
                let lanes = &c.lanes[..count];
                j.parts = lanes.iter().map(|l| l.bytes.load(Relaxed)).collect();
                j.active = lanes.iter().filter(|l| l.active.load(Relaxed)).count();
                if w.last.elapsed() >= Duration::from_millis(500) {
                    j.speed = (j.bytes().saturating_sub(w.bytes) as f64
                        / w.last.elapsed().as_secs_f64()) as u64;
                    w.bytes = j.bytes();
                    w.last = Instant::now();
                    j.history.push(j.speed);
                    if j.history.len() > 60 {
                        j.history.remove(0);
                    }
                }
            }
            if !finished {
                continue;
            }
            let w = running.remove(&j.id).unwrap();
            j.active = 0;
            j.speed = 0;
            let Ok(out) = w.task.await else {
                j.state = Failed;
                j.error = "Worker stopped".into();
                continue;
            };
            j.digest = out.digest;
            if j.state == Cancelling {
                j.state = Cancelled;
                if let Some(d) = out.dir {
                    if fs::remove_file(at(&d).join(part(j.id))).is_ok() {
                        j.digest.clear();
                        j.parts.clear()
                    }
                }
                continue;
            }
            if j.state == Pausing
                && (j.tag.is_some() || j.bytes() == 0)
                && (out.result.is_ok() || out.result == Err(managed::STOP))
            {
                j.state = Paused;
                continue;
            }
            j.state = Finalizing;
            match out.result.and_then(|n| {
                j.total = Some(n);
                publish(&out.dir.ok_or(STORAGE)?, j)
            }) {
                Ok(()) => {
                    j.state = Completed;
                    j.error.clear()
                }
                Err(managed::INTERRUPTED) if j.tries < 2 && (j.tag.is_some() || j.bytes() == 0) => {
                    j.tries += 1;
                    j.state = Retry;
                    retry.insert(j.id, Instant::now() + Duration::from_secs(1 << j.tries));
                }
                Err(e) => {
                    j.state = Failed;
                    j.error = e.into()
                }
            }
            notify(j.state);
        } else if j.state == Queued && running.len() < q.limit {
            j.state = Connecting;
            j.error.clear();
            let live = Arc::new(Live::default());
            let l = live.clone();
            let job = j.clone();
            let path = root.to_owned();
            running.insert(
                j.id,
                Running {
                    live,
                    task: tokio::task::spawn_blocking(move || transfer(&path, &job, &l)),
                    last: Instant::now(),
                    bytes: j.bytes(),
                },
            );
        }
    }
    retry.retain(|id, _| q.jobs.iter().any(|j| j.id == *id && j.state == Retry));
}
fn save(root: &Path, q: &Queue) -> io::Result<()> {
    let path = root.join("queue.tmp");
    // A previous crash can leave an uncommitted temp entry. Never follow it.
    if let Err(e) = fs::remove_file(&path) {
        if e.kind() != io::ErrorKind::NotFound {
            return Err(e);
        }
    }
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    serde_json::to_writer(&mut f, q)?;
    f.sync_all()?;
    fs::rename(path, root.join("queue.json"))?;
    File::open(root)?.sync_all()
}
fn load(root: &Path) -> io::Result<Queue> {
    let path = root.join("queue.json");
    if !path.try_exists()? {
        return Ok(Queue::default());
    }
    let mut q: Queue = serde_json::from_reader(File::open(path)?.take(1024 * 1024))?;
    let mut ids = std::collections::HashSet::new();
    if !(1..=3).contains(&q.limit) || !matches!(q.connections, 1 | 4 | 8) || q.jobs.len() > 64 {
        return Err(io::Error::other("Invalid queue"));
    }
    for j in &mut q.jobs {
        if !valid_hash(&j.digest)
            || !valid_hash(&j.expected)
            || !leaf(&j.name)
            || (!j.folder.is_empty() && !leaf(&j.folder))
            || managed::source(&j.url).is_err()
            || j.id == 0
            || j.id >= q.next
            || !ids.insert(j.id)
            || !matches!(j.count, 1 | 4 | 8)
            || j.tries > 2
            || j.active > j.count
            || (!j.parts.is_empty() && j.parts.len() != j.count)
            || j.tag.as_ref().is_some_and(|tag| tag.len() > 256)
            || (j.state == Paused
                && j.parts.iter().any(|n| *n > 0)
                && (j.digest.is_empty() || j.tag.is_none()))
            || j.parts.len() > 8
            || j.history.len() > 60
            || j.parts
                .iter()
                .try_fold(0u64, |n, v| n.checked_add(*v))
                .is_none_or(|n| n > j.total.unwrap_or(u64::MAX))
        {
            return Err(io::Error::other("Invalid record"));
        }
        if j.busy() {
            j.state = Failed;
            j.active = 0;
            j.speed = 0;
            j.error = "Interrupted; inspect partial before restarting".into()
        }
    }
    Ok(q)
}
pub fn serve(root: PathBuf) -> io::Result<()> {
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(root.join("owner"))?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    let mut q = load(&root)?;
    let socket = root.join("control");
    let _ = fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    listener.set_nonblocking(true)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .max_blocking_threads(3)
        .build()?
        .block_on(async {
            let mut running = HashMap::new();
            let mut retry = HashMap::new();
            let mut idle = Instant::now();
            loop {
                let before: Vec<_> = q.jobs.iter().map(|j| (j.id, j.state)).collect();
                for _ in 0..8 {
                    let Ok((mut s, _)) = listener.accept() else {
                        break;
                    };
                    idle = Instant::now();
                    s.set_read_timeout(Some(WAIT))?;
                    s.set_write_timeout(Some(WAIT))?;
                    let Ok(a) = serde_json::from_reader::<_, Action>((&s).take(16384)) else {
                        continue;
                    };
                    let edit = !matches!(a, Action::List);
                    let message = match q.apply(&root, a) {
                        Ok(m) => {
                            if edit {
                                save(&root, &q)?
                            }
                            m
                        }
                        Err(m) => m,
                    };
                    let _ = s.write_all(&serde_json::to_vec(&(&q, message))?);
                }
                tick(&root, &mut q, &mut running, &mut retry).await;
                if before
                    .into_iter()
                    .ne(q.jobs.iter().map(|j| (j.id, j.state)))
                {
                    save(&root, &q)?
                }
                if !running.is_empty() || q.jobs.iter().any(|j| matches!(j.state, Queued | Retry)) {
                    idle = Instant::now()
                }
                if idle.elapsed() > Duration::from_secs(5) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            fs::remove_file(socket)
        })
}
fn exchange(mut stream: UnixStream, a: &Action) -> io::Result<Snapshot> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(&serde_json::to_vec(a)?)?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut data = vec![];
    stream.take(1024 * 1024).read_to_end(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}
pub fn client(root: PathBuf) -> (mpsc::SyncSender<Action>, mpsc::Receiver<Snapshot>) {
    let (tx, rx) = mpsc::sync_channel(16);
    let (send, recv) = mpsc::sync_channel(2);
    std::thread::spawn(move || {
        let mut action = rx
            .recv_timeout(Duration::from_millis(30))
            .unwrap_or(Action::List);
        loop {
            let mut stream = exchange_probe(&root);
            if stream.is_err() {
                if let Ok(exe) = std::env::current_exe() {
                    if let Ok(mut child) = Command::new(exe)
                        .arg("--worker")
                        .process_group(0)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        std::thread::spawn(move || {
                            let _ = child.wait();
                        });
                    }
                }
                std::thread::sleep(WAIT);
                stream = exchange_probe(&root);
            }
            let result = stream
                .and_then(|s| exchange(s, &action))
                .unwrap_or_else(|_| (Queue::default(), "Coordinator unavailable".into()));
            if send.send(result).is_err() {
                break;
            }
            action = match rx.recv_timeout(WAIT) {
                Ok(a) => a,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => Action::List,
            };
        }
    });
    (tx, recv)
}
fn exchange_probe(root: &Path) -> io::Result<UnixStream> {
    UnixStream::connect(root.join("control"))
}

#[cfg(test)]
#[path = "../examples/fixture.rs"]
pub(crate) mod fixture;
#[cfg(test)]
mod tests {
    #[test]
    fn storage_and_resume_integrity() {
        let tmp = tempfile::tempdir().unwrap();
        let url = server();
        let s = Stream::probe(&format!("{url}/test"), 4).unwrap();
        let full = OpenOptions::new().write(true).open("/dev/full").unwrap();
        assert_eq!(s.run(&full, &Control::default(), None), Err(STORAGE));
        let r = tmp.path().join("private");
        let mut q = Queue::default();
        add(&mut q, &r, &format!("{url}/test"));
        let j = &mut q.jobs[0];
        let live = Live::default();
        let out = transfer(&r, j, &live);
        let n = out.result.unwrap();
        j.digest = out.digest;
        j.total = Some(n);
        j.parts = live.control.lanes[..4]
            .iter()
            .map(|l| l.bytes.load(Relaxed))
            .collect();
        j.expected = "0".repeat(64);
        assert_eq!(
            publish(out.dir.as_ref().unwrap(), j),
            Err("SHA-256 mismatch; partial retained")
        );
        j.tag = Some("\"obsolete\"".into());
        assert_eq!(
            transfer(&r, j, &Live::default()).result,
            Err("Resource changed; partial retained")
        );
        j.tag = Some("\"v1\"".into());
        fs::write(tmp.path().join("Downloads").join(part(j.id)), b"tamper").unwrap();
        assert_eq!(
            transfer(&r, j, &Live::default()).result,
            Err("Partial changed; retained")
        );
    }
    use super::*;
    fn server() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || fixture::serve(listener, 2));
        url
    }
    fn add(q: &mut Queue, r: &Path, url: &str) {
        q.apply(r, Action::Add(url.into(), "".into(), "".into(), "".into()))
            .unwrap();
    }
    fn check(path: &Path, n: usize) {
        let got = fs::read(path).unwrap();
        let expected: Vec<_> = (0..n).map(fixture::byte).collect();
        assert_eq!(got.len(), n);
        assert_eq!(Sha256::digest(&got), Sha256::digest(&expected));
        assert!(got == expected)
    }
    #[test]
    fn controlled() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path().join("private");
        fs::create_dir(&r).unwrap();
        let mut q = Queue::default();
        let url = server();
        for name in [
            "small",
            "test-plain",
            "test-unknown",
            "test-range",
            "test-bad",
            "test-changed",
        ] {
            add(&mut q, &r, &format!("{url}/{name}"));
            let j = q.jobs.last().unwrap();
            let live = Live::default();
            let out = transfer(&r, j, &live);
            if name.contains("bad") || name.contains("changed") {
                assert!(out.result.is_err());
                continue;
            }
            out.result.unwrap();
            publish(&out.dir.unwrap(), j).unwrap();
            check(
                &tmp.path().join("Downloads").join(name),
                if name == "small" { 129 } else { 524293 },
            );
            assert_eq!(
                live.plan.lock().unwrap().as_ref().unwrap().2,
                if name.contains("plain") || name.contains("unknown") {
                    1
                } else {
                    4
                }
            );
        }
    }
    #[test]
    fn queue_restart() {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async {
                let tmp = tempfile::tempdir().unwrap();
                let r = tmp.path().join("private");
                fs::create_dir(&r).unwrap();
                let mut q = Queue {
                    limit: 1,
                    connections: 1,
                    ..Default::default()
                };
                let url = server();
                for name in ["test-retry", "test-pause", "test-cancel"] {
                    add(&mut q, &r, &format!("{url}/{name}"))
                }
                let mut running = HashMap::new();
                let mut retry = HashMap::new();
                let mut restarted = false;
                for _ in 0..800 {
                    tick(&r, &mut q, &mut running, &mut retry).await;
                    assert!(running.len() <= 1);
                    if !restarted && q.jobs[1].state == Downloading && q.jobs[1].bytes() > 0 {
                        q.apply(&r, Action::Pause(2)).unwrap();
                        assert!(q.apply(&r, Action::Pause(2)).is_err());
                        q.apply(&r, Action::Pause(3)).unwrap();
                    }
                    if q.jobs[1].state == Paused {
                        save(&r, &q).unwrap();
                        q = load(&r).unwrap();
                        assert!(q.jobs[1].bytes() > 0);
                        q.apply(&r, Action::Resume(2)).unwrap();
                        q.apply(&r, Action::Resume(3)).unwrap();
                        restarted = true
                    }
                    if q.jobs[2].state == Downloading {
                        q.apply(&r, Action::Remove(3)).unwrap();
                    }
                    if q.jobs[2].state == Cancelled && q.jobs[0].state == Completed {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(6)).await
                }
                assert!(restarted);
                assert_eq!(q.jobs[0].tries, 1);
                assert_eq!(q.jobs[2].state, Cancelled);
                assert!(!tmp.path().join("Downloads").join(part(3)).exists());
                for j in &q.jobs[..2] {
                    assert_eq!(j.state, Completed);
                    check(&tmp.path().join("Downloads").join(&j.name), 524293)
                }
            });
    }
    #[test]
    fn destination() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("private");
        let mut q = Queue::default();
        let url = "http://localhost/test";
        for bad in [
            "file:///etc/passwd",
            "http://host/../..",
            "https://user:pass@host/",
            "http://localhost/\r\nX",
            "http://host/?token=x",
        ] {
            assert!(q
                .apply(
                    &root,
                    Action::Add(bad.into(), "".into(), "".into(), "".into())
                )
                .is_err())
        }
        for (folder, name) in [("../", "a"), ("", "/etc/passwd"), ("", "..")] {
            assert!(q
                .apply(
                    &root,
                    Action::Add(url.into(), folder.into(), name.into(), "".into())
                )
                .is_err())
        }
        let d = directory(&root, "").unwrap();
        add(&mut q, &root, url);
        fs::write(at(&d).join("test"), b"keep").unwrap();
        fs::write(at(&d).join(part(1)), b"new").unwrap();
        assert!(publish(&d, &q.jobs[0]).is_err());
        assert_eq!(fs::read(at(&d).join("test")).unwrap(), b"keep");
        std::os::unix::fs::symlink("/", at(&d).join("escape")).unwrap();
        assert!(directory(&root, "escape").is_err());
    }
}
