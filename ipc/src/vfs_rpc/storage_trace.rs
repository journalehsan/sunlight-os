//! Private qualification counters, never part of a frame or authorization.
//! Each image has its own counter. Only the single synchronous VFS owner
//! can compare these prefixes, within one uninterrupted registration.
use core::sync::atomic::{AtomicUsize, Ordering};

pub const LIMIT: usize = 128;
static COMPLETED: AtomicUsize = AtomicUsize::new(0);

#[inline]
pub fn enabled() -> bool {
    option_env!("SUNLIGHT_STORAGE_TRACE") == Some("1")
        && option_env!("SUNLIGHT_MINIX_RW") == Some("1")
}

#[inline]
pub fn position() -> usize {
    if enabled() {
        COMPLETED.load(Ordering::Relaxed)
    } else {
        0
    }
}

fn advance(counter: &AtomicUsize) -> Option<usize> {
    counter
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
            (n < LIMIT).then_some(n + 1)
        })
        .ok()
        .map(|n| n + 1)
}

#[inline]
pub fn completed() -> Option<usize> {
    if enabled() {
        advance(&COMPLETED)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_never_wraps_or_reuses_credit() {
        let count = AtomicUsize::new(0);
        for n in 1..=LIMIT {
            assert_eq!(advance(&count), Some(n));
        }
        for _ in 0..1024 {
            assert_eq!(advance(&count), None);
        }
    }

    #[test]
    fn ordinary_build_retains_nothing() {
        if !enabled() {
            assert_eq!(completed(), None);
            assert_eq!(position(), 0);
        }
    }
}

#[inline(never)]
pub fn emit(args: core::fmt::Arguments<'_>) {
    use core::fmt::Write;
    let mut line = crate::input_diag::Line::new();
    if enabled() && line.write_fmt(args).is_ok() {
        crate::debug_log(line.as_str());
    }
}
