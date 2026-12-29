//! One registration per live playback instance. UI owners call sync on their
//! existing event loop. No broker traffic for ordinary clock progression.
use super::*;

pub fn now_us() -> u64 {
    sunlight_ipc::monotonic::monotonic_now_us()
        .unwrap_or_else(|_| sunlight_ipc::monotonic_millis().saturating_mul(1000))
}

pub fn label(value: &str) -> Text {
    let mut out = Text::new();
    if value.contains(['/', '\\']) || (value.contains(':') && value.contains('@')) {
        return out;
    }
    for c in value
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        if out.push(c).is_err() {
            break;
        }
    }
    out
}

pub fn micros(ms: u64) -> i64 {
    ms.saturating_mul(1000).min(i64::MAX as u64) as i64
}

pub struct Provider<T: Transport = Native> {
    client: Client<T>,
    handle: Option<Handle>,
    published: Option<State>,
    epoch: u64,
    sequence: u64,
    recover: bool,
    retry_after: u64,
}
impl Default for Provider {
    fn default() -> Self {
        Self::new(Client::default())
    }
}
impl<T: Transport> Provider<T> {
    pub(super) fn new(client: Client<T>) -> Self {
        Self {
            client,
            handle: None,
            published: None,
            epoch: 0,
            sequence: 0,
            recover: false,
            retry_after: 0,
        }
    }
    pub fn close(&mut self) {
        if let Some(h) = self.handle.take() {
            let _ = self.client.unregister(h.id);
        }
        self.published = None;
        self.recover = false;
        self.retry_after = 0;
    }
    pub fn sync(&mut self, mut state: State, epoch: u64) -> Option<Command> {
        let now = now_us();
        state.sampled_at = now;
        if let Some(duration) = state.metadata.duration {
            state.position = state.position.min(duration)
        }
        let seq = sunlight_ipc::bus_peer::sequence();
        if self.sequence == seq && now < self.retry_after {
            return None;
        }
        let wake = self.sequence != seq;
        self.sequence = seq;
        match self.reconcile(state, epoch, wake) {
            Ok(command) => {
                self.retry_after = 0;
                command
            }
            Err(error @ (Error::Offline | Error::Conflict)) => {
                // Retry a discarded endpoint once. A sustained outage waits for READY.
                self.retry_after = if self.recover && error == Error::Offline {
                    u64::MAX
                } else {
                    now.saturating_add(500_000)
                };
                self.recover = true;
                None
            }
            Err(_) => {
                self.retry_after = now.saturating_add(1_000_000);
                None
            }
        }
    }
    pub(super) fn reconcile(
        &mut self,
        state: State,
        epoch: u64,
        wake: bool,
    ) -> Result<Option<Command>> {
        let mut drain = wake;
        if self.recover {
            // Recover an ambiguous commit by owner and track before registering.
            let mut cursor = 0;
            let mut found = None;
            while let Some(h) = self.client.enumerate(cursor)? {
                cursor = h.id;
                let snap = self.client.snapshot(h)?;
                if snap.owner.pid == sunlight_ipc::getpid() as u64
                    && (self.handle.is_some_and(|old| old.id == h.id)
                        || snap.state.metadata.track == state.metadata.track)
                {
                    found = Some(h);
                    break;
                }
            }
            self.handle = found;
            self.published = None;
            self.recover = false;
            drain = true;
        }
        let seeked = self.epoch != epoch
            && self
                .published
                .as_ref()
                .is_some_and(|old| old.metadata.track == state.metadata.track);
        let changed = self.published.as_ref().is_none_or(|old| {
            let mut comparison = state.clone();
            comparison.position = old.position;
            comparison.sampled_at = old.sampled_at;
            comparison != *old
        });
        if changed || seeked {
            let result = match self.handle {
                Some(h) => self.client.update(h, &state, seeked),
                None => self.client.register(&state),
            };
            self.handle = Some(match result {
                Err(Error::Missing) => self.client.register(&state)?,
                result => result?,
            });
            self.published = Some(state.clone());
            self.epoch = epoch;
        }
        if drain {
            if let Some(h) = self.handle {
                match self.client.take(h.id) {
                    Ok(Some(command)) => return state.resolve(command, state.sampled_at).map(Some),
                    Err(Error::Missing) => self.handle = Some(self.client.register(&state)?),
                    other => return other,
                }
            }
        }
        Ok(None)
    }
}
impl<T: Transport> Drop for Provider<T> {
    fn drop(&mut self) {
        self.close()
    }
}
