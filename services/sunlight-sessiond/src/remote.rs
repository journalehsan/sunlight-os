use crate::allocate_session_identity;
use sunlight_ipc::{SessionGeneration, SessionId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Connection {
    pub pid: u64,
    pub generation: u64,
}

#[derive(Clone, Copy)]
pub struct RemoteSession {
    pub owner: Connection,
    pub uid: u32,
    pub gid: u32,
    pub id: SessionId,
    pub generation: SessionGeneration,
    pub pty: Option<(u64, u64)>,
    deadline: u64,
    opened: bool,
}

#[derive(Default)]
pub struct RemoteSessions {
    records: [Option<RemoteSession>; 8],
    sequence: u64,
    epoch: u64,
}

impl RemoteSessions {
    pub fn arm(&mut self, owner: Connection, uid: u32, gid: u32, now: u64) -> Option<u64> {
        if uid == 0
            || gid == 0
            || owner.pid == 0
            || owner.generation == 0
            || self
                .records
                .iter()
                .flatten()
                .any(|record| record.owner == owner)
        {
            return None;
        }
        let slot = self.records.iter_mut().find(|entry| entry.is_none())?;
        if self.sequence == 0 {
            self.sequence = 1 << 63;
            self.epoch = 1;
        }
        let (id, generation) = allocate_session_identity(&mut self.sequence, &mut self.epoch)?;
        *slot = Some(RemoteSession {
            owner,
            uid,
            gid,
            id,
            generation,
            pty: None,
            deadline: now.checked_add(5000)?,
            opened: false,
        });
        Some(id.get())
    }

    pub fn access(
        &mut self,
        owner: Connection,
        id: u64,
        open: bool,
        now: u64,
    ) -> Option<&mut RemoteSession> {
        let record = self.records.iter_mut().flatten().find(|record| {
            record.owner == owner
                && record.id.get() == id
                && record.deadline > now
                && record.opened != open
        })?;
        if open {
            record.deadline = now.checked_add(25000)?;
            record.opened = true;
        }
        Some(record)
    }

    pub fn retire(
        &mut self,
        mut remove: impl FnMut(&RemoteSession) -> bool,
        mut release: impl FnMut(RemoteSession),
    ) {
        for slot in &mut self.records {
            if slot.as_ref().is_some_and(&mut remove) {
                release(slot.take().unwrap());
            }
        }
    }

    pub fn reap(
        &mut self,
        now: u64,
        alive: impl Fn(Connection) -> bool,
        release: impl FnMut(RemoteSession),
    ) {
        self.retire(
            |record| now >= record.deadline || !alive(record.owner),
            release,
        );
    }

    pub fn count(&self) -> usize {
        self.records.iter().flatten().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_use_owner_death_timeout_and_reuse() {
        let mut sessions = RemoteSessions::default();
        let first = Connection {
            pid: 12,
            generation: 1,
        };
        let other = Connection {
            generation: 2,
            ..first
        };
        assert!(sessions.arm(first, 0, 1, 0).is_none());
        assert!(sessions.access(first, 1, true, 0).is_none());
        let id = sessions.arm(first, 42, 42, 0).unwrap();
        let second = sessions.arm(other, 43, 43, 0).unwrap();
        assert!(sessions.access(other, id, true, 1).is_none());
        assert!(sessions.access(first, id, false, 1).is_none());
        sessions.access(first, id, true, 2).unwrap().pty = Some((3, 4));
        assert!(sessions.access(first, id, true, 3).is_none());
        assert_eq!(sessions.access(other, second, true, 3).unwrap().uid, 43);
        sessions.reap(
            4,
            |owner| owner == other,
            |record| assert_eq!(record.pty, Some((3, 4))),
        );
        assert!(sessions.access(first, id, false, 4).is_none());
        assert_ne!(sessions.arm(first, 42, 42, 5).unwrap(), id);
        sessions.reap(5005, |_| true, |_| {});
        assert_eq!(sessions.count(), 1);
        sessions.reap(25003, |_| true, |_| {});
        assert_eq!(sessions.count(), 0);
    }
}
