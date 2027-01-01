//! Untimed operations supported by the same-VM, same-address wait queue.
use crate::abi::{EINVAL, ENOSYS, EOPNOTSUPP};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Wait,
    Wake,
}

const PRIVATE: u64 = 128;
const REALTIME: u64 = 256;

/// WAIT_BITSET with all bits set and no deadline needs neither a clock
/// conversion nor a selective wake queue. Never drop a supplied deadline.
pub fn decode(op: u64, timeout: u64, mask: u32) -> Result<Operation, u32> {
    match op & !PRIVATE {
        1 => Ok(Operation::Wake),
        6 => Err(EOPNOTSUPP), // musl LOCK_PI probe
        0 if timeout == 0 => Ok(Operation::Wait),
        cmd if cmd == 9 || cmd == (9 | REALTIME) => match mask {
            0 => Err(EINVAL),
            u32::MAX if timeout == 0 => Ok(Operation::Wait),
            _ => Err(ENOSYS),
        },
        _ => Err(ENOSYS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_and_nptl_waits_share_wake() {
        for flag in [0, PRIVATE] {
            assert_eq!(decode(flag, 0, 0), Ok(Operation::Wait));
            assert_eq!(decode(flag | 1, 123, 0), Ok(Operation::Wake));
            for op in [9, 9 | REALTIME] {
                assert_eq!(decode(flag | op, 0, u32::MAX), Ok(Operation::Wait));
                assert_eq!(decode(flag | op, 0, 0), Err(EINVAL));
                assert_eq!(decode(flag | op, 0, 1), Err(ENOSYS));
                assert_eq!(decode(flag | op, 1, u32::MAX), Err(ENOSYS));
            }
        }
    }

    #[test]
    fn never_convert_deadlines_or_unknown_commands_to_sleep() {
        assert_eq!(decode(PRIVATE, 1, 0), Err(ENOSYS));
        assert_eq!(decode(6 | PRIVATE, 0, 0), Err(EOPNOTSUPP));
        for op in [10, REALTIME | 1, 512 | 9, 3] {
            assert_eq!(decode(op, 0, u32::MAX), Err(ENOSYS));
        }
    }
}
