use super::*;
use std::future::{poll_fn, Future};
use std::sync::mpsc as channel;
use std::task::Poll;
use std::thread;
use sunlight_ipc::netop::NetWait;
use sunlight_libc::errno::EIO;

const LEASE_MS: u64 = 1_800_000;
type Ticket = [u64; 2];
type Completion = oneshot::Sender<Result<IpcMsg>>;

struct Registration(CapabilityToken, Ticket);

fn control(op: u64, ticket: Ticket) -> IpcMsg {
    IpcMsg::with_label(op).word(0, ticket[0]).word(1, ticket[1])
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = ipc_call_timeout(self.0, control(NetOp::WAIT_CANCEL, self.1), 1000);
    }
}

pub(super) struct Collector {
    send: Option<channel::Sender<(Ticket, Completion)>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.send.take();
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}

impl Collector {
    pub(super) fn start() -> Result<Self> {
        let (send, receive) = channel::channel::<(Ticket, Completion)>();
        let worker = thread::Builder::new().spawn(move || {
            for (ticket, done) in receive {
                let result = sunlight_ipc::nameserver_lookup_timeout("net", 1000)
                    .ok_or_else(|| Error::other("net unavailable"))
                    .and_then(|cap| {
                        ipc_call_timeout(cap, control(NetOp::WAIT_COLLECT, ticket), LEASE_MS + 1000)
                            .map_err(|_| Error::other("collection failed"))
                    });
                let _ = done.send(result);
            }
        })?;
        Ok(Self {
            send: Some(send),
            thread: Some(worker),
        })
    }

    pub(super) async fn wait(
        &self,
        pending: &mut Vec<Wait>,
        incoming: &mut mpsc::Receiver<Wait>,
    ) -> std::result::Result<WaitOutcome, i32> {
        let cap = sunlight_ipc::nameserver_lookup_timeout("net", 1000).ok_or(EIO)?;
        let mut ticket = [0u64; 2];
        if unsafe { sunlight_libc::std_runtime::sl_std_entropy(ticket.as_mut_ptr().cast(), 16) }
            != 0
        {
            return Err(EIO);
        }
        let (page, token) = shm_alloc().map_err(|_| EIO)?;
        for (index, wait) in pending.iter().enumerate() {
            unsafe {
                page.cast::<u64>().add(index).write(wait.id);
                page.add(NetWait::INTEREST_OFFSET)
                    .cast::<u32>()
                    .add(index)
                    .write(wait.mask);
            }
        }
        let request = IpcMsg::with_label(NetOp::WAIT_ARM)
            .word(0, pending.len() as u64)
            .word(1, LEASE_MS)
            .word(2, ticket[0])
            .word(3, ticket[1])
            .with_cap(0, token);
        let reply = ipc_call_timeout(cap, request, 1000);
        let _ = shm_free(token);
        let mut reply = reply.map_err(|_| EIO)?;
        if reply.label != NetOp::WAIT {
            return Err(EIO);
        }
        if reply.words[0] == NetStatus::WOULD_BLOCK {
            let registration = Registration(cap, ticket);
            let (done, mut result) = oneshot::channel();
            self.send
                .as_ref()
                .unwrap()
                .send((ticket, done))
                .map_err(|_| EIO)?;
            let outcome = poll_fn(|cx| {
                if let Poll::Ready(value) = std::pin::Pin::new(&mut result).poll(cx) {
                    return Poll::Ready(Some(value));
                }
                if pending
                    .iter_mut()
                    .any(|wait| wait.wake.poll_closed(cx).is_ready())
                {
                    return Poll::Ready(None);
                }
                if pending.len() < NetWait::MAX_IDENTITIES {
                    if let Poll::Ready(Some(wait)) = incoming.poll_recv(cx) {
                        pending.push(wait);
                        return Poll::Ready(None);
                    }
                }
                Poll::Pending
            })
            .await;
            let Some(value) = outcome else {
                return Ok(WaitOutcome::Empty);
            };
            reply = value.map_err(|_| EIO)?.map_err(|_| EIO)?;
            if reply.label != NetOp::WAIT {
                return Err(EIO);
            }
            std::mem::forget(registration);
        }
        match reply.words[0] {
            NetStatus::OK => Ok(WaitOutcome::Ready(reply.words[1], reply.words[2])),
            NetStatus::TIMEOUT => Ok(WaitOutcome::Empty),
            NetStatus::NOT_CONNECTED => Ok(WaitOutcome::Gone),
            _ => Err(EIO),
        }
    }
}
