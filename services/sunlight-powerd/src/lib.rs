#![no_std]

//! Classification for a single poll of Display's idempotent owner snapshot.
use sunlight_ipc::{IpcCallError, IpcMsg, SessionMsg};

#[derive(Debug, PartialEq, Eq)]
pub enum Drain {
    Settled,
    Pending,
    Deadline,
    Refused,
}

pub fn classify(result: Result<IpcMsg, IpcCallError>) -> Drain {
    match result {
        Ok(reply)
            if reply.label == SessionMsg::REPLY
                && reply.word_count == 1
                && reply.cap_count == 0 =>
        {
            if reply.words[0] == 0 {
                Drain::Settled
            } else {
                Drain::Pending
            }
        }
        Ok(reply)
            if reply.label == SessionMsg::ERROR
                && reply.word_count == 1
                && reply.cap_count == 0
                && reply.words[0] == SessionMsg::ERR_BUSY =>
        {
            Drain::Deadline
        }
        Err(IpcCallError::Timeout) => Drain::Deadline,
        _ => Drain::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_current_empty_snapshot_settles() {
        let reply = IpcMsg::with_label(SessionMsg::REPLY);
        assert_eq!(classify(Ok(reply)), Drain::Refused);
        assert_eq!(classify(Ok(reply.word(0, 2))), Drain::Pending);
        assert_eq!(classify(Ok(reply.word(0, 0))), Drain::Settled);
    }

    #[test]
    fn nested_and_outer_deadlines_are_inconclusive() {
        let error = IpcMsg::with_label(SessionMsg::ERROR);
        assert_eq!(classify(Err(IpcCallError::Timeout)), Drain::Deadline);
        assert_eq!(
            classify(Ok(error.word(0, SessionMsg::ERR_BUSY))),
            Drain::Deadline
        );
        for code in [
            SessionMsg::ERR_STALE,
            SessionMsg::ERR_UNAUTHORIZED,
            SessionMsg::ERR_INVALID_STATE,
        ] {
            assert_eq!(classify(Ok(error.word(0, code))), Drain::Refused);
        }
        assert_eq!(classify(Err(IpcCallError::PeerClosed)), Drain::Refused);
    }
}
