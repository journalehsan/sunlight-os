//! Report the first observed close condition. Activity does not renew a lease.
pub const LEASE_MS: u64 = 30 * 60 * 1000;

pub fn close_reason(
    closed: bool,
    owner_alive: bool,
    now: u64,
    deadline: u64,
) -> Option<&'static str> {
    if closed {
        Some("closed")
    } else if !owner_alive {
        Some("owner-gone")
    } else if now >= deadline {
        Some("lease")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_disconnect_owner_loss_and_expiry() {
        for start in 0..1000 {
            let end = start + LEASE_MS;
            assert_eq!(close_reason(false, true, end - 1, end), None);
            assert_eq!(close_reason(true, true, start, end), Some("closed"));
            assert_eq!(close_reason(false, false, start, end), Some("owner-gone"));
            assert_eq!(close_reason(false, true, end, end), Some("lease"));
            assert_eq!(close_reason(true, false, end, end), Some("closed"));
        }
    }
}
