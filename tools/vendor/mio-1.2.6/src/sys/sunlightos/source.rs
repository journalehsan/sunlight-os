use super::*;
use crate::Interest;
use std::os::sunlightos::NativeSocket;

pub(crate) struct IoSourceState {
    registration: Option<(Weak<Core>, u64)>,
}

fn interests(interest: Interest, listener: bool) -> io::Result<u32> {
    if !(interest.is_readable() || interest.is_writable()) || (listener && interest.is_writable()) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(FAILURE
        | if interest.is_readable() {
            if listener {
                NetReady::ACCEPT as u32
            } else {
                NetReady::READ as u32 | EOF
            }
        } else {
            0
        }
        | if interest.is_writable() { WRITE } else { 0 })
}

impl IoSourceState {
    pub fn new() -> Self {
        Self { registration: None }
    }

    pub fn register(
        &mut self,
        selector: &Selector,
        socket: &NativeSocket,
        token: Token,
        interest: Interest,
        listener: bool,
    ) -> io::Result<()> {
        if socket.owner_task() != selector.core.owner {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !socket.nonblocking() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut state = selector.core.state.lock().unwrap();
        if state.closed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if self
            .registration
            .as_ref()
            .and_then(|(core, _)| core.upgrade())
            .is_some_and(|core| {
                Arc::ptr_eq(&core, &selector.core) || !core.state.lock().unwrap().closed
            })
            || state
                .records
                .iter()
                .any(|record| record.identity == socket.identity())
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if state.records.len() == NetPoll::MAX_IDENTITIES {
            return Err(io::Error::other("native Mio registry capacity exceeded"));
        }
        let interests = interests(interest, listener)?;
        let identity = socket.identity();
        state.records.push(Record {
            identity,
            token,
            interests,
            armed: interests,
            terminal: 0,
        });
        #[cfg(feature = "sunlight-poll-diagnostics")]
        LIVE_REGISTRATIONS.fetch_add(1, Ordering::SeqCst);
        selector.core.changed(&mut state);
        self.registration = Some((Arc::downgrade(&selector.core), identity));
        Ok(())
    }

    fn identity(&self, selector: &Selector) -> io::Result<u64> {
        self.registration
            .as_ref()
            .and_then(|(core, identity)| {
                Weak::ptr_eq(core, &Arc::downgrade(&selector.core)).then_some(*identity)
            })
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    pub fn reregister(
        &mut self,
        selector: &Selector,
        token: Token,
        interest: Interest,
        listener: bool,
    ) -> io::Result<()> {
        let interests = interests(interest, listener)?;
        let identity = self.identity(selector)?;
        let mut state = selector.core.state.lock().unwrap();
        let record = state
            .records
            .iter_mut()
            .find(|record| record.identity == identity)
            .ok_or(io::ErrorKind::NotFound)?;
        record.token = token;
        record.interests = interests;
        record.armed = interests;
        record.terminal = 0;
        selector.core.changed(&mut state);
        Ok(())
    }

    pub fn deregister(&mut self, selector: &Selector) -> io::Result<()> {
        self.identity(selector)?;
        self.remove();
        Ok(())
    }

    fn remove(&mut self) {
        if let Some((core, identity)) = self.registration.take() {
            if let Some(core) = core.upgrade() {
                let mut state = core.state.lock().unwrap();
                #[cfg(feature = "sunlight-poll-diagnostics")]
                let previous = state.records.len();
                state.records.retain(|record| record.identity != identity);
                #[cfg(feature = "sunlight-poll-diagnostics")]
                LIVE_REGISTRATIONS.fetch_sub(previous - state.records.len(), Ordering::SeqCst);
                core.changed(&mut state);
            }
        }
    }

    pub fn do_io<T, R>(
        &self,
        operation: impl FnOnce(&T) -> io::Result<R>,
        socket: &T,
    ) -> io::Result<R> {
        self.io(READ | WRITE, operation, socket)
    }

    pub fn read<T, R>(
        &self,
        operation: impl FnOnce(&T) -> io::Result<R>,
        socket: &T,
    ) -> io::Result<R> {
        self.io(READ, operation, socket)
    }

    pub fn write<T, R>(
        &self,
        operation: impl FnOnce(&T) -> io::Result<R>,
        socket: &T,
    ) -> io::Result<R> {
        self.io(WRITE, operation, socket)
    }

    fn io<T, R>(
        &self,
        directions: u32,
        operation: impl FnOnce(&T) -> io::Result<R>,
        socket: &T,
    ) -> io::Result<R> {
        let registered = self
            .registration
            .as_ref()
            .and_then(|(core, identity)| core.upgrade().map(|core| (core, *identity)));
        if let Some((core, _)) = &registered {
            core.owner()?;
        }
        let result = operation(socket);
        if result
            .as_ref()
            .is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock)
        {
            if let Some((core, identity)) = registered {
                let mut state = core.state.lock().unwrap();
                if let Some(record) = state
                    .records
                    .iter_mut()
                    .find(|record| record.identity == identity)
                {
                    let new = record.armed | (directions & record.interests & !record.terminal);
                    if new != record.armed {
                        record.armed = new;
                        core.changed(&mut state);
                    }
                }
            }
        }
        result
    }
}

impl Drop for IoSourceState {
    fn drop(&mut self) {
        self.remove();
    }
}
