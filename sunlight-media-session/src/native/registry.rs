use super::*;
use sunlight_ipc::bus_peer::{self as auth, Peer};
const LIMIT: usize = 16;
struct Entry {
    owner: Peer,
    h: Handle,
    state: State,
    art: [u64; thumbnail::WORDS],
    used: usize,
    pending: Option<(Peer, Command)>,
}
struct Upload {
    peer: Peer,
    token: u64,
    h: Handle,
    seeked: bool,
    next: u64,
    data: Words,
}
struct Subscription {
    peer: Peer,
    change: Change,
}
/// Ring 3, serialized by the SunBus receive loop. No endpoint or heap ownership.
pub struct Registry {
    signal: fn(Peer),
    pub provider: fn(Peer),
    pub image: fn(u64, u64) -> [u8; 24],
    serial: u64,
    entries: [Option<Entry>; LIMIT],
    uploads: [Option<Upload>; 8],
    subs: [Option<Subscription>; LIMIT],
}
fn visible(p: Peer, owner: Peer) -> bool {
    p == owner
        || (p.session == owner.session
            && matches!(p.role, auth::SHELL | auth::PANEL | auth::CONTROLLER))
}
impl Registry {
    pub const fn new(broker_pid: u32) -> Self {
        Self {
            signal: |_| {},
            provider: |_| {},
            image: |_, _| [0; 24],
            serial: (broker_pid as u64) << 32,
            entries: [const { None }; LIMIT],
            uploads: [const { None }; 8],
            subs: [const { None }; LIMIT],
        }
    }
    pub fn with_notifications(mut self, signal: fn(Peer)) -> Self {
        self.signal = signal;
        self
    }
    fn serial(&mut self) -> Result<u64> {
        if self.serial as u32 == u32::MAX {
            return Err(Error::Full);
        }
        self.serial += 1;
        Ok(self.serial)
    }
    fn event(&mut self, owner: Peer, h: Handle, mask: u64) {
        if mask == 0 {
            return;
        }
        for sub in self
            .subs
            .iter_mut()
            .flatten()
            .filter(|s| visible(s.peer, owner))
        {
            if sub.change == Change::Quiet {
                (self.signal)(sub.peer);
            }
            sub.change = match sub.change {
                Change::Quiet => Change::Event(h, mask),
                Change::Event(old, bits) if old.id == h.id => Change::Event(h, bits | mask),
                _ => Change::Resync,
            }
        }
    }
    fn remove(&mut self, i: usize) {
        if let Some(e) = self.entries[i].take() {
            if let Some((sender, _)) = e.pending {
                (self.signal)(sender);
            }
            self.event(
                e.owner,
                Handle {
                    id: e.h.id,
                    revision: e.h.revision + 1,
                },
                REMOVED,
            )
        }
    }
    pub fn retain(&mut self, mut live: impl FnMut(Peer) -> bool) {
        for slot in &mut self.subs {
            if slot.as_ref().is_some_and(|s| !live(s.peer)) {
                *slot = None
            }
        }
        for slot in &mut self.uploads {
            if slot.as_ref().is_some_and(|s| !live(s.peer)) {
                *slot = None
            }
        }
        for i in 0..LIMIT {
            if let Some(e) = &mut self.entries[i] {
                if !live(e.owner) {
                    self.remove(i)
                } else if e.pending.is_some_and(|(p, _)| !live(p)) {
                    e.pending = None
                }
            }
        }
    }
    pub fn handle(&mut self, p: Peer, m: IpcMsg) -> IpcMsg {
        let r = if m.word_count != 4 || m.cap_count != 0 {
            Err(Error::Invalid)
        } else {
            self.dispatch(p, m.label, m.words[..4].try_into().unwrap())
        };
        match r {
            Ok(w) => message(OK, w),
            Err(e) => message(FAIL, [e as u64, 0, 0, 0]),
        }
    }
    fn index(&self, p: Peer, id: u64) -> Result<usize> {
        self.entries
            .iter()
            .position(|e| {
                e.as_ref()
                    .is_some_and(|e| e.h.id == id && visible(p, e.owner))
            })
            .ok_or(Error::Missing)
    }
    fn check_owner(&self, p: Peer, h: Handle) -> Result<usize> {
        let i = self.index(p, h.id)?;
        let e = self.entries[i].as_ref().unwrap();
        if e.owner != p {
            return Err(Error::Denied);
        }
        if e.h != h {
            return Err(Error::Conflict);
        }
        Ok(i)
    }
    fn dispatch(&mut self, p: Peer, op: u64, w: Frame) -> Result<Frame> {
        if !matches!(
            p.role,
            auth::APPLICATION | auth::PANEL | auth::SHELL | auth::CONTROLLER
        ) || p.session.id == 0
            || p.session.epoch == 0
        {
            return Err(Error::Denied);
        }
        let [id, b, c, d] = w;
        match op {
            BEGIN if d == 0 => {
                let h = Handle { id, revision: b };
                let seeked = boolean(c)?;
                if id != 0 {
                    self.check_owner(p, h)?;
                } else if b != 0 || seeked {
                    return Err(Error::Invalid);
                }
                let token = self.serial()?;
                let i = self
                    .uploads
                    .iter()
                    .position(|u| u.as_ref().is_some_and(|u| u.peer == p))
                    .or_else(|| self.uploads.iter().position(Option::is_none))
                    .ok_or(Error::Full)?;
                self.uploads[i] = Some(Upload {
                    peer: p,
                    token,
                    h,
                    seeked,
                    next: 0,
                    data: [0; 36],
                });
                return Ok([token, 0, 0, 0]);
            }
            PUT => {
                let u = self
                    .uploads
                    .iter_mut()
                    .flatten()
                    .find(|u| u.peer == p && u.token == id)
                    .ok_or(Error::Conflict)?;
                if b != u.next || b >= 18 {
                    return Err(Error::Invalid);
                }
                let i = b as usize * 2;
                u.data[i..i + 2].copy_from_slice(&[c, d]);
                u.next += 1;
            }
            COMMIT if b | c | d == 0 => {
                let u = self
                    .uploads
                    .iter_mut()
                    .find(|u| u.as_ref().is_some_and(|u| u.peer == p && u.token == id))
                    .ok_or(Error::Conflict)?
                    .take()
                    .unwrap();
                if u.next != 18 {
                    return Err(Error::Invalid);
                }
                let state = decode(&u.data)?;
                let (h, mask) = if u.h.id == 0 {
                    if self
                        .entries
                        .iter()
                        .flatten()
                        .filter(|e| e.owner == p)
                        .count()
                        >= 4
                    {
                        return Err(Error::Full);
                    }
                    let h = Handle {
                        id: self.serial()?,
                        revision: 1,
                    };
                    let slot = self
                        .entries
                        .iter_mut()
                        .find(|s| s.is_none())
                        .ok_or(Error::Full)?;
                    *slot = Some(Entry {
                        owner: p,
                        h,
                        state,
                        art: [0; thumbnail::WORDS],
                        used: 0,
                        pending: None,
                    });
                    (self.provider)(p);
                    (h, REGISTERED)
                } else {
                    let i = self.check_owner(p, u.h)?;
                    let e = self.entries[i].as_mut().unwrap();
                    let old = &e.state;
                    if old.kind != state.kind
                        || old.can.control != state.can.control
                        || state.sampled_at < old.sampled_at
                    {
                        return Err(Error::Invalid);
                    }
                    let mut mask = 0;
                    if old.status != state.status {
                        mask |= PLAYBACK
                    }
                    if old.metadata.track != state.metadata.track
                        || old.metadata.artwork != state.metadata.artwork
                    {
                        e.used = 0;
                    }
                    if old.metadata != state.metadata {
                        mask |= METADATA
                    }
                    if mask != 0
                        || old.can != state.can
                        || old.rate != state.rate
                        || old.minimum_rate != state.minimum_rate
                        || old.maximum_rate != state.maximum_rate
                        || old.volume != state.volume
                        || old.shuffle != state.shuffle
                        || old.looping != state.looping
                    {
                        mask |= PROPERTIES
                    }
                    if u.seeked {
                        mask |= DISCONTINUITY
                    }
                    if mask != 0 {
                        e.h.revision += 1;
                        e.state = state
                    }
                    (e.h, mask)
                };
                self.event(p, h, mask);
                return Ok([h.id, h.revision, 0, 0]);
            }
            LIST if b | c | d == 0 => {
                if let Some(e) = self
                    .entries
                    .iter()
                    .flatten()
                    .filter(|e| visible(p, e.owner) && e.h.id > id)
                    .min_by_key(|e| e.h.id)
                {
                    return Ok([e.h.id, e.h.revision, 0, 0]);
                }
            }
            JOIN | LEAVE if w == [0; 4] => {
                if let Some(slot) = self
                    .subs
                    .iter_mut()
                    .find(|s| s.as_ref().is_some_and(|s| s.peer == p))
                {
                    if op == LEAVE {
                        *slot = None
                    } else {
                        let change =
                            core::mem::replace(&mut slot.as_mut().unwrap().change, Change::Quiet);
                        return Ok(match change {
                            Change::Quiet => [0; 4],
                            Change::Event(h, mask) => [3, h.id, h.revision, mask],
                            _ => [2, 0, 0, 0],
                        });
                    }
                } else if op == JOIN {
                    *self
                        .subs
                        .iter_mut()
                        .find(|s| s.is_none())
                        .ok_or(Error::Full)? = Some(Subscription {
                        peer: p,
                        change: Change::Quiet,
                    });
                    return Ok([1, 0, 0, 0]);
                }
            }
            ART_PUT | ART_READ | PENDING | IMAGE | READ | OWNER | SEND | TAKE | REMOVE => {
                let i = self.index(p, id)?;
                let e = self.entries[i].as_mut().unwrap();
                match op {
                    ART_READ | IMAGE | READ | OWNER if e.h.revision != b => {
                        return Err(Error::Conflict)
                    }
                    ART_PUT => {
                        if e.owner != p {
                            return Err(Error::Denied);
                        }
                        if !matches!(
                            e.state.metadata.artwork,
                            Artwork::EmbeddedCover | Artwork::Film
                        ) || e.h.revision != b >> 8
                            || e.used != (b & 255) as usize
                            || e.used >= thumbnail::WORDS
                        {
                            return Err(Error::Conflict);
                        }
                        e.art[e.used..e.used + 2].copy_from_slice(&[c, d]);
                        e.used += 2;
                        if e.used == thumbnail::WORDS {
                            let h = e.h;
                            self.event(p, h, METADATA);
                        }
                    }
                    ART_READ if d == 0 && c < (thumbnail::WORDS / 4) as u64 => {
                        if e.used != thumbnail::WORDS {
                            return Err(Error::Missing);
                        }
                        let start = c as usize * 4;
                        return Ok(e.art[start..start + 4].try_into().unwrap());
                    }
                    IMAGE if c | d == 0 => {
                        let bytes = (self.image)(e.owner.pid, e.owner.generation);
                        let mut out = [0; 4];
                        for (word, chunk) in out.iter_mut().zip(bytes.chunks_exact(8)) {
                            *word = u64::from_le_bytes(chunk.try_into().unwrap());
                        }
                        return Ok(out);
                    }
                    PENDING if b | c | d == 0 => {
                        return Ok([
                            e.pending.is_some_and(|(sender, _)| sender == p) as u64,
                            0,
                            0,
                            0,
                        ])
                    }
                    OWNER if c | d == 0 => {
                        return Ok([
                            e.owner.pid,
                            e.owner.generation,
                            p.session.id,
                            p.session.epoch,
                        ])
                    }
                    READ if c < 9 && d == 0 => {
                        let offset = c as usize * 4;
                        return Ok(encode(&e.state)[offset..offset + 4].try_into().unwrap());
                    }
                    SEND => {
                        let cmd = e.state.authorize(unpack([b, c, d])?)?;
                        if e.pending.is_some() {
                            return Err(Error::Busy);
                        }
                        e.pending = Some((p, cmd));
                        (self.signal)(e.owner);
                    }
                    TAKE | REMOVE if e.owner != p => return Err(Error::Denied),
                    TAKE if b | c | d == 0 => {
                        if let Some((sender, cmd)) = e.pending.take() {
                            (self.signal)(sender);
                            let [a, b, c] = pack(e.state.authorize(cmd)?);
                            return Ok([a, b, c, 0]);
                        }
                    }
                    REMOVE if b | c | d == 0 => self.remove(i),
                    _ => return Err(Error::Invalid),
                }
            }
            _ => return Err(Error::Invalid),
        }
        Ok([0; 4])
    }
}
