use super::*;
use sunlight_ipc::{accounts::*, monotonic_millis};
use sunlight_sessiond::remote::{Connection, RemoteSession, RemoteSessions};

fn release(server: &mut PtyServer, record: RemoteSession) {
    if let Some((id, generation)) = record.pty {
        if let Ok(index) = server.locate(id, generation) {
            server.sessions[index].destroy();
        }
    }
}

pub(super) fn reap(server: &mut PtyServer, sessions: &mut RemoteSessions) {
    sessions.reap(
        monotonic_millis(),
        |owner| sunlight_ipc::process_is_alive_generation(owner.pid, owner.generation),
        |record| release(server, record),
    );
}

pub(super) fn dispatch(
    server: &mut PtyServer,
    sessions: &mut RemoteSessions,
    msg: &IpcMsg,
) -> Option<IpcMsg> {
    let caller = pty_caller_credentials(if msg.label == SSH_ARM {
        msg.words[0]
    } else {
        msg.badge
    })?;
    apply(server, sessions, msg, caller, monotonic_millis())
}

fn apply(
    server: &mut PtyServer,
    sessions: &mut RemoteSessions,
    msg: &IpcMsg,
    mut caller: PtyCallerCredentials,
    now: u64,
) -> Option<IpcMsg> {
    let reply = IpcMsg::with_label(REPLY);
    if msg.cap_count != 0 {
        return None;
    }
    let [id, value, length, ..] = msg.words;
    #[cfg(not(test))]
    if msg.label == SSH_ARM {
        debug_log("[SSH2C] received grant request");
    }
    let owner = Connection {
        pid: caller.pid,
        generation: caller.generation,
    };
    match (msg.label, msg.word_count) {
        (SSH_ARM, 3) if msg.badge == 7 => {
            #[cfg(not(test))]
            debug_log("[SSH2C] resolved grant owner");
            let grant =
                sessions.arm(owner, value.try_into().ok()?, length.try_into().ok()?, now)?;
            return Some(reply.word(0, grant));
        }
        (SSH_OPEN, 1) => {
            let record = sessions.access(owner, id, true, now)?;
            return Some(reply.word(0, record.generation.get()));
        }
        (SSH_CLOSE | SSH_EOF, 1) => {
            let mut closed = false;
            sessions.retire(
                |record| record.owner == owner && record.id.get() == id,
                |record| {
                    release(server, record);
                    closed = true;
                },
            );
            if !closed {
                return None;
            }
            let live = server
                .sessions
                .iter()
                .filter(|session| session.live)
                .count();
            return Some(reply.word(0, sessions.count() as u64).word(1, live as u64));
        }
        _ => {}
    }
    let record = sessions.access(owner, id, false, now)?;
    if msg.label == SSH_PTY && msg.word_count == 2 && record.pty.is_none() {
        caller.uid = record.uid;
        caller.gid = record.gid;
        let Some((size, (slot, generation, _, _))) = TerminalWinsize::from_wire(value)
            .and_then(|size| server.create(caller, 0, size).ok().map(|pty| (size, pty)))
        else {
            sessions.retire(
                |entry| entry.owner == owner && entry.id.get() == id,
                |entry| release(server, entry),
            );
            return None;
        };
        record.pty = Some((slot, generation));
        return Some(reply.word(0, size.to_wire()));
    }
    let (slot, generation) = record.pty?;
    let session = &mut server.sessions[server.locate(slot, generation).ok()?];
    match (msg.label, msg.word_count) {
        (SSH_RESIZE, 2) => {
            session.size = TerminalWinsize::from_wire(value)?;
            Some(reply.word(0, session.size.to_wire()))
        }
        (SSH_DATA, 3) if (1..=8).contains(&length) => {
            let mut buffer = [0; 8];
            let count = length as usize;
            if session.input.push_slice(&value.to_le_bytes()[..count]) != count
                || session.input.pop_slice(&mut buffer) != count
                || session.output.push_slice(&buffer[..count]) != count
                || session.output.pop_slice(&mut buffer) != count
            {
                return None;
            }
            Some(
                reply
                    .word(0, u64::from_le_bytes(buffer))
                    .word(1, session.size.to_wire()),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn foreign_resize_stale_close_and_allocation_rollback() {
    let mut server = PtyServer::new();
    let mut sessions = RemoteSessions::default();
    let first = PtyCallerCredentials {
        pid: 10,
        generation: 2,
        uid: 0,
        gid: 0,
    };
    let second = PtyCallerCredentials { pid: 11, ..first };
    let mut send = |caller: PtyCallerCredentials, label, id, value| {
        let mut msg = IpcMsg::with_label(label).word(0, id);
        msg.badge = caller.pid;
        if label == SSH_ARM {
            msg.badge = 7;
            msg = msg.word(1, value).word(2, value);
        } else if label == SSH_PTY || label == SSH_RESIZE {
            msg = msg.word(1, value);
        }
        apply(&mut server, &mut sessions, &msg, caller, 1)
    };
    let one = send(first, SSH_ARM, 10, 2101).unwrap().words[0];
    let two = send(second, SSH_ARM, 11, 2102).unwrap().words[0];
    let size = DEFAULT_WINDOW_SIZE.to_wire();
    assert!(send(second, SSH_OPEN, one, 0).is_none());
    send(first, SSH_OPEN, one, 0).unwrap();
    send(second, SSH_OPEN, two, 0).unwrap();
    send(first, SSH_PTY, one, size).unwrap();
    assert!(send(second, SSH_RESIZE, one, size).is_none());
    assert!(send(second, SSH_CLOSE, one, 0).is_none());
    assert!(send(second, SSH_PTY, two, 0).is_none());
    assert!(send(second, SSH_PTY, two, size).is_none());
    assert_eq!(send(first, SSH_CLOSE, one, 0).unwrap().words[..2], [0, 0]);
    assert!(send(first, SSH_CLOSE, one, 0).is_none());
}
