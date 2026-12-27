//! Single producer and single consumer. Each slot transfers ownership of a Box.
//! A sleeping worker owns no UI references and never holds a lock across IPC.
use crate::transport::*;
use alloc::{boxed::Box, sync::Arc};
use core::{
    ptr,
    sync::atomic::{AtomicPtr, AtomicU32, Ordering::*},
};
use sunlight_libc::sys::{syscall4, SYS_NATIVE_FUTEX};

struct Slot<T>(AtomicPtr<T>);
impl<T> Slot<T> {
    fn new() -> Self {
        Self(AtomicPtr::new(ptr::null_mut()))
    }
    fn put(&self, value: T) {
        assert!(self
            .0
            .swap(Box::into_raw(Box::new(value)), AcqRel)
            .is_null());
    }
    fn take(&self) -> Option<T> {
        let p = self.0.swap(ptr::null_mut(), AcqRel);
        // A non-null pointer is exclusively owned by the successful remover.
        (!p.is_null()).then(|| unsafe { *Box::from_raw(p) })
    }
}
impl<T> Drop for Slot<T> {
    fn drop(&mut self) {
        self.take();
    }
}

struct Mailbox {
    signal: AtomicU32,
    job: Slot<WiseOwlConversationUiRequest>,
    reply: Slot<WiseOwlConversationUiResponse>,
}
impl Mailbox {
    fn signal(&self, value: u32) {
        self.signal.store(value, Release);
        unsafe {
            syscall4(SYS_NATIVE_FUTEX, self.signal.as_ptr() as u64, 1, 1, 0);
        }
    }
}
pub struct Worker(Option<Arc<Mailbox>>);
impl Worker {
    pub fn new() -> Self {
        Self(None)
    }
    fn start(&mut self) -> Option<&Mailbox> {
        if self.0.is_none() {
            let m = Arc::new(Mailbox {
                signal: AtomicU32::new(0),
                job: Slot::new(),
                reply: Slot::new(),
            });
            let arg = Arc::into_raw(m.clone());
            // The thread consumes the extra strong reference only on successful spawn.
            if unsafe { sunlight_libc::thread::spawn(run, arg as *mut u8) }.is_err() {
                unsafe { drop(Arc::from_raw(arg)) };
                return None;
            }
            self.0 = Some(m);
        }
        self.0.as_deref()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(m) = &self.0 {
            m.signal(2)
        }
    }
}
extern "C" fn run(arg: *mut u8) -> *mut u8 {
    let m = unsafe { Arc::from_raw(arg as *const Mailbox) };
    let mut transport = NativeConversationTransport::new();
    let mut bound = None;
    loop {
        match m.signal.load(Acquire) {
            2 => break,
            1 => {
                if m.signal.compare_exchange(1, 0, AcqRel, Acquire).is_err() {
                    continue;
                }
                if let Some(mut job) = m.job.take() {
                    let Ok(identity) = sunlight_ipc::accounts::active_session() else {
                        m.reply.put(WiseOwlConversationUiResponse::Unavailable);
                        continue;
                    };
                    if *bound.get_or_insert(identity) != identity {
                        m.reply
                            .put(WiseOwlConversationUiResponse::SessionInvalidated);
                        continue;
                    }
                    if let WiseOwlConversationUiRequest::SubmitTurn {
                        ref mut session_id, ..
                    } = job
                    {
                        *session_id = SessionId(identity.0);
                    }
                    let first = transport.submit(job);
                    m.reply.put(transport.poll().unwrap_or(first));
                }
            }
            _ => unsafe {
                // Consume the wake receipt after a registered wait (native futex ABI).
                let address = m.signal.as_ptr() as u64;
                if syscall4(SYS_NATIVE_FUTEX, address, 0, 0, u64::MAX) == 0 {
                    syscall4(SYS_NATIVE_FUTEX, address, 2, 0, 0);
                }
            },
        }
    }
    ptr::null_mut()
}
impl ConversationTransport for Worker {
    fn enqueue(
        &mut self,
        job: WiseOwlConversationUiRequest,
    ) -> Option<WiseOwlConversationUiResponse> {
        let Some(m) = self.start() else {
            return Some(WiseOwlConversationUiResponse::Unavailable);
        };
        m.job.put(job);
        m.signal(1);
        None
    }
    fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
        self.0.as_ref()?.reply.take()
    }
    fn submit(&mut self, _: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
        // ConsoleUi v1 has no interactive action challenges.
        WiseOwlConversationUiResponse::Unavailable
    }
}
