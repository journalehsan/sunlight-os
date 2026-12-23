use std::io;
use std::sync::{mpsc, Arc, Condvar, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};
use sunlight_ipc::netop::{NetOp, NetPoll, NetReady, NetStatus};
use sunlight_ipc::{
    ipc_call_timeout, nameserver_lookup_timeout, shm_alloc, shm_free, CapabilityToken, IpcCallError, IpcMsg,
};

use crate::Token;

const READ: u32 = (NetReady::READ | NetReady::ACCEPT) as u32;
const WRITE: u32 = NetReady::WRITE as u32;
const EOF: u32 = NetReady::EOF as u32;
const FAILURE: u32 = (NetReady::RESET | NetReady::CLOSED | NetReady::ERROR) as u32;
const RPC_MS: u64 = 1000;
type Ticket = [u64; 2];
type Completion = io::Result<IpcMsg>;

#[cfg(feature = "sunlight-poll-diagnostics")]
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(feature = "sunlight-poll-diagnostics")]
static LIVE_REGISTRATIONS: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "sunlight-poll-diagnostics")]
pub(crate) fn native_registration_count() -> usize {
    LIVE_REGISTRATIONS.load(Ordering::SeqCst)
}

#[derive(Clone, Debug)]
pub struct Event(Token, u32);
pub type Events = Vec<Event>;

pub mod event {
    use super::*;
    use std::fmt;

    pub fn token(event: &Event) -> Token {
        event.0
    }
    pub fn is_readable(event: &Event) -> bool {
        event.1 & (READ | EOF) != 0
    }
    pub fn is_writable(event: &Event) -> bool {
        event.1 & WRITE != 0
    }
    pub fn is_error(event: &Event) -> bool {
        event.1 & FAILURE != 0
    }
    pub fn is_read_closed(event: &Event) -> bool {
        event.1 & (EOF | FAILURE) != 0
    }
    pub fn is_write_closed(event: &Event) -> bool {
        event.1 & FAILURE != 0
    }
    pub fn is_priority(_: &Event) -> bool {
        false
    }
    pub fn is_aio(_: &Event) -> bool {
        false
    }
    pub fn is_lio(_: &Event) -> bool {
        false
    }
    pub fn debug_details(fmt: &mut fmt::Formatter<'_>, event: &Event) -> fmt::Result {
        write!(fmt, "{:#x}", event.1)
    }
}

#[derive(Clone, Copy)]
struct Record {
    identity: u64,
    token: Token,
    interests: u32,
    armed: u32,
    terminal: u32,
}

#[derive(Default)]
struct State {
    records: Vec<Record>,
    version: u64,
    cursor: usize,
    waker: Option<(Token, bool)>,
    completion: Option<Completion>,
    closed: bool,
    failed: bool,
}

#[cfg(feature = "sunlight-poll-diagnostics")]
impl Drop for State {
    fn drop(&mut self) {
        LIVE_REGISTRATIONS.fetch_sub(self.records.len(), Ordering::SeqCst);
    }
}

struct Core {
    owner: u64,
    state: Mutex<State>,
    changed: Condvar,
}

impl Core {
    fn changed(&self, state: &mut State) {
        state.version = state.version.wrapping_add(1);
        self.changed.notify_one();
    }

    fn owner(&self) -> io::Result<()> {
        if sunlight_ipc::getpid() != self.owner {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "selector belongs to another native task",
            ));
        }
        Ok(())
    }
}

struct Worker {
    jobs: mpsc::Sender<(Ticket, u64)>,
    thread: thread::JoinHandle<()>,
}

impl Worker {
    fn start(core: &Arc<Core>) -> io::Result<Self> {
        let (jobs, receive) = mpsc::channel();
        let weak = Arc::downgrade(core);
        let thread = thread::Builder::new().spawn(move || {
            for (ticket, lease) in receive {
                let result = net_cap().and_then(|cap| {
                    ipc_call_timeout(cap, control(NetOp::WAIT_COLLECT, ticket), lease + RPC_MS)
                        .map_err(|error| match error {
                            IpcCallError::Timeout => interrupted_wait(),
                            _ => transport_error(error),
                        })
                });
                let Some(core) = weak.upgrade() else { break };
                core.state.lock().unwrap().completion = Some(result);
                core.changed.notify_one();
            }
        })?;
        Ok(Self { jobs, thread })
    }

    fn stop(self, join: bool) {
        drop(self.jobs);
        if join {
            let _ = self.thread.join();
        }
    }
}

pub(crate) struct Selector {
    core: Arc<Core>,
    worker: Mutex<Option<Worker>>,
    scratch: Mutex<Option<WaitPage>>,
}

struct WaitPage {
    base: usize,
    token: CapabilityToken,
}

impl WaitPage {
    fn allocate() -> io::Result<Self> {
        let (base, token) = shm_alloc().map_err(transport_error)?;
        Ok(Self { base: base as usize, token })
    }
}

impl Drop for WaitPage {
    fn drop(&mut self) {
        let _ = shm_free(self.token);
    }
}

impl std::fmt::Debug for Selector {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("Selector")
            .field("owner", &self.core.owner)
            .finish_non_exhaustive()
    }
}

fn net_cap() -> io::Result<sunlight_ipc::CapabilityToken> {
    nameserver_lookup_timeout("net", RPC_MS).ok_or_else(|| io::ErrorKind::NotConnected.into())
}

fn transport_error(error: impl std::fmt::Debug) -> io::Error {
    io::Error::other(format!("native readiness transport: {error:?}"))
}

fn interrupted_wait() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "network readiness IPC deadline expired")
}

fn control(op: u64, ticket: Ticket) -> IpcMsg {
    IpcMsg::with_label(op).word(0, ticket[0]).word(1, ticket[1])
}

struct Pending {
    cap: sunlight_ipc::CapabilityToken,
    ticket: Ticket,
}

impl Pending {
    fn cancel(&self) -> io::Result<()> {
        let reply = ipc_call_timeout(self.cap, control(NetOp::WAIT_CANCEL, self.ticket), RPC_MS)
            .map_err(transport_error)?;
        if reply.label == NetOp::WAIT
            && matches!(reply.words[0], NetStatus::OK | NetStatus::NOT_CONNECTED)
        {
            Ok(())
        } else {
            Err(io::Error::other("invalid cancellation reply"))
        }
    }
}

impl Selector {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            core: Arc::new(Core {
                owner: sunlight_ipc::getpid(),
                state: Mutex::new(State::default()),
                changed: Condvar::new(),
            }),
            worker: Mutex::new(None),
            scratch: Mutex::new(None),
        })
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            core: self.core.clone(),
            worker: Mutex::new(None),
            scratch: Mutex::new(None),
        })
    }

    pub fn close(&self) {
        let mut state = self.core.state.lock().unwrap();
        state.closed = true;
        #[cfg(feature = "sunlight-poll-diagnostics")]
        LIVE_REGISTRATIONS.fetch_sub(state.records.len(), Ordering::SeqCst);
        state.records.clear();
        state.waker = None;
        self.core.changed(&mut state);
    }

    pub fn select(&self, events: &mut Events, timeout: Option<Duration>) -> io::Result<()> {
        events.clear();
        self.core.owner()?;
        if events.capacity() == 0 {
            return Ok(());
        }
        let start = Instant::now();
        let remaining = || timeout.map(|duration| duration.saturating_sub(start.elapsed()));
        loop {
            let mut state = self.core.state.lock().unwrap();
            if state.closed || state.failed {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            if let Some((token, pending @ true)) = &mut state.waker {
                events.push(Event(*token, READ));
                *pending = false;
                return Ok(());
            }
            let version = state.version;
            let count = state.records.len();
            let snapshot: Vec<_> = (0..count)
                .map(|offset| (state.cursor + offset) % count)
                .filter_map(|index| {
                    let record = state.records[index];
                    (record.armed != 0).then_some((index, record))
                })
                .collect();
            let left = remaining();
            if snapshot.is_empty() {
                if left == Some(Duration::ZERO) {
                    return Ok(());
                }
                match left {
                    Some(left) => drop(self.core.changed.wait_timeout(state, left).unwrap()),
                    None => drop(self.core.changed.wait(state).unwrap()),
                }
                continue;
            }
            drop(state);

            let lease = left.map_or(NetPoll::MAX_LEASE_MS, |left| {
                left.as_nanos()
                    .div_ceil(1_000_000)
                    .min(NetPoll::MAX_LEASE_MS as u128) as u64
            });
            let (request, reply) = self.arm(&snapshot, lease)?;
            let armed = reply.label == NetOp::WAIT && reply.words[0] == NetStatus::WOULD_BLOCK;
            let reply = if armed {
                if lease == 0 {
                    return Ok(());
                }
                match self.collect(&request, version, lease, &remaining)? {
                    Some(reply) => reply,
                    None => continue,
                }
            } else {
                reply
            };
            if armed
                && reply.label == NetOp::WAIT
                && reply.words[0] == NetStatus::NOT_CONNECTED
                && remaining() == Some(Duration::ZERO)
            {
                return Ok(());
            }
            if reply.label == NetOp::WAIT && reply.words[0] == NetStatus::TIMEOUT {
                if remaining() == Some(Duration::ZERO) {
                    return Ok(());
                }
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "network observation lease expired",
                ));
            }
            if reply.label != NetOp::WAIT_BATCH || reply.words[0] != NetStatus::OK {
                return Err(io::Error::other(format!(
                    "network readiness request failed: armed={armed} label={:#x} status={}",
                    reply.label, reply.words[0]
                )));
            }
            let mut state = self.core.state.lock().unwrap();
            if state.version != version {
                continue;
            }
            deliver(&mut state, events, &snapshot, reply)?;
            return Ok(());
        }
    }

    fn arm(&self, snapshot: &[(usize, Record)], lease: u64) -> io::Result<(Pending, IpcMsg)> {
        let cap = net_cap().map_err(|error| {
            if error.kind() == io::ErrorKind::NotConnected {
                interrupted_wait()
            } else {
                error
            }
        })?;
        let mut ticket = [0; 2];
        if lease != 0
            && unsafe { sunlight_libc::std_runtime::sl_std_entropy(ticket.as_mut_ptr().cast(), 16) }
                != 0
        {
            return Err(io::Error::other("wait ticket entropy unavailable"));
        }
        let mut scratch = self.scratch.lock().unwrap();
        if scratch.is_none() {
            *scratch = Some(WaitPage::allocate()?);
        }
        let scratch_page = scratch.as_ref().unwrap();
        let page = scratch_page.base as *mut u8;
        for (index, (_, record)) in snapshot.iter().enumerate() {
            unsafe {
                page.cast::<u64>().add(index).write(record.identity);
                page.add(NetPoll::INTEREST_OFFSET)
                    .cast::<u32>()
                    .add(index)
                    .write(record.armed);
            }
        }
        let request = Pending { cap, ticket };
        let reply = ipc_call_timeout(
            cap,
            IpcMsg::with_label(NetOp::WAIT_BATCH)
                .word(0, snapshot.len() as u64)
                .word(1, lease)
                .word(2, ticket[0])
                .word(3, ticket[1])
                .with_cap(0, scratch_page.token),
            RPC_MS,
        );
        match reply {
            Ok(reply) => Ok((request, reply)),
            Err(error) => {
                *scratch = None;
                let cancelled = lease == 0 || request.cancel().is_ok();
                if error == IpcCallError::Timeout && cancelled {
                    return Err(interrupted_wait());
                }
                Err(transport_error(error))
            }
        }
    }

    fn collect(
        &self,
        request: &Pending,
        version: u64,
        lease: u64,
        remaining: &impl Fn() -> Option<Duration>,
    ) -> io::Result<Option<IpcMsg>> {
        let mut worker = self.worker.lock().unwrap();
        if worker.is_none() {
            match Worker::start(&self.core) {
                Ok(started) => *worker = Some(started),
                Err(error) => {
                    let _ = request.cancel();
                    return Err(error);
                }
            }
        }
        if worker
            .as_ref()
            .unwrap()
            .jobs
            .send((request.ticket, lease))
            .is_err()
        {
            let _ = request.cancel();
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let mut state = self.core.state.lock().unwrap();
        loop {
            if let Some(completion) = state.completion.take() {
                drop(state);
                if completion.as_ref().is_err_and(|error| error.kind() == io::ErrorKind::Interrupted) {
                    request.cancel()?;
                    return completion.map(Some);
                }
                if completion.as_ref().is_err()
                    || completion.as_ref().is_ok_and(|reply| {
                        reply.label != NetOp::WAIT_BATCH
                            && !(reply.label == NetOp::WAIT && reply.words[0] == NetStatus::TIMEOUT)
                    })
                {
                    let _ = request.cancel();
                }
                return completion.map(Some);
            }
            let left = remaining();
            if state.version != version
                || state.waker.is_some_and(|(_, pending)| pending)
                || left == Some(Duration::ZERO)
            {
                drop(state);
                if let Err(error) = request.cancel() {
                    self.core.state.lock().unwrap().failed = true;
                    worker.take().unwrap().stop(false);
                    return Err(error);
                }
                let mut state = self.core.state.lock().unwrap();
                while state.completion.take().is_none() {
                    state = self.core.changed.wait(state).unwrap();
                }
                return Ok(None);
            }
            state = match left {
                Some(left) => self.core.changed.wait_timeout(state, left).unwrap().0,
                None => self.core.changed.wait(state).unwrap(),
            };
        }
    }
}

impl Drop for Selector {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.get_mut().unwrap().take() {
            worker.stop(true);
        }
    }
}

fn deliver(
    state: &mut State,
    events: &mut Events,
    snapshot: &[(usize, Record)],
    reply: IpcMsg,
) -> io::Result<()> {
    if !(2..=4).contains(&reply.word_count) {
        return Err(io::Error::other("invalid readiness batch size"));
    }
    for word in &reply.words[1..reply.word_count as usize] {
        for shift in (0..64).step_by(16) {
            if events.len() == events.capacity() {
                return Ok(());
            }
            let packed = (word >> shift) as u16;
            if packed == 0 {
                continue;
            }
            let Some(&(index, _)) = snapshot.get((packed >> 8) as usize) else {
                return Err(io::Error::other("invalid readiness index"));
            };
            let record = &mut state.records[index];
            let bits = (packed & 0xff) as u32 & record.armed;
            if bits == 0 {
                continue;
            }
            let terminal = if bits & FAILURE != 0 {
                u32::MAX
            } else if bits & EOF != 0 {
                EOF | READ
            } else {
                0
            };
            record.terminal |= terminal;
            record.armed &= !(bits | terminal);
            events.push(Event(record.token, bits));
            state.cursor = index + 1;
        }
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct Waker(Weak<Core>);

impl Waker {
    pub fn new(selector: &Selector, token: Token) -> io::Result<Self> {
        let mut state = selector.core.state.lock().unwrap();
        if state.closed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if state.waker.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        state.waker = Some((token, false));
        Ok(Self(Arc::downgrade(&selector.core)))
    }

    pub fn wake(&self) -> io::Result<()> {
        let core = self.0.upgrade().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut state = core.state.lock().unwrap();
        let (_, pending) = state.waker.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        *pending = true;
        core.changed.notify_one();
        Ok(())
    }
}

impl Drop for Waker {
    fn drop(&mut self) {
        if let Some(core) = self.0.upgrade() {
            core.state.lock().unwrap().waker = None;
        }
    }
}

#[cfg(feature = "net")]
mod source;
#[cfg(feature = "net")]
pub(crate) use source::IoSourceState;
