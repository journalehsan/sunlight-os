//! PowerCtl request latch. Only powerd takes and clears an admitted request.
use core::sync::atomic::{AtomicU8, Ordering};

const IDLE: u8 = 0;
const OFF: u8 = 1;
const RESET: u8 = 2;
const CLAIMED: u8 = 4;

pub(super) struct PowerRequest(AtomicU8);

impl PowerRequest {
    pub(super) const fn new() -> Self {
        Self(AtomicU8::new(IDLE))
    }

    /// Coalesce matching requests, but never silently substitute a different transition.
    pub(super) fn submit(&self, reboot: bool) -> Result<bool, ()> {
        let intent = if reboot { RESET } else { OFF };
        match self
            .0
            .compare_exchange(IDLE, intent, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => Ok(true),
            Err(current) if current & !CLAIMED == intent => Ok(false),
            Err(_) => Err(()),
        }
    }

    pub(super) fn take(&self, button: bool) -> u64 {
        // A guest request already in the latch wins over a simultaneous button.
        let previous =
            self.0
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |state| match state {
                    IDLE if button => Some(CLAIMED | OFF),
                    OFF | RESET => Some(CLAIMED | state),
                    _ => None,
                });
        match previous {
            Ok(IDLE) => 1,
            Ok(_) => 2,
            Err(_) => 0,
        }
    }

    pub(super) fn restarting(&self) -> bool {
        self.0.load(Ordering::Acquire) == (CLAIMED | RESET)
    }

    pub(super) fn clear(&self) {
        self.0.store(IDLE, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_and_guest_do_not_overwrite_restart() {
        let request = PowerRequest::new();
        assert_eq!(request.submit(true), Ok(true));
        assert_eq!(request.submit(true), Ok(false));
        assert_eq!(request.submit(false), Err(()));
        assert!(!request.restarting());
        assert_eq!(request.take(true), 2);
        assert!(request.restarting());
        assert_eq!(request.take(false), 0);
        assert_eq!(request.submit(false), Err(()));
        assert!(request.restarting());
    }

    #[test]
    fn refusal_releases_intent_for_next_request() {
        let request = PowerRequest::new();
        assert_eq!(request.take(false), 0);
        assert_eq!(request.take(true), 1);
        assert_eq!(request.submit(true), Err(()));
        request.clear();
        assert_eq!(request.submit(true), Ok(true));
        assert_eq!(request.take(false), 2);
        request.clear();
        assert_eq!(request.submit(false), Ok(true));
        assert_eq!(request.take(false), 2);
        assert!(!request.restarting());
    }
}
