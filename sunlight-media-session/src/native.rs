//! Four-register v1 transport. Mutations never retry on ambiguous timeout.
use super::*;
use sunlight_ipc::{CapabilityToken, IpcMsg, SunBusMsg};
mod registry;
pub mod provider;
pub use registry::Registry;
const BASE: u64 = 0x534d_0100;
const BEGIN: u64 = BASE + 1;
const PUT: u64 = BASE + 2;
const COMMIT: u64 = BASE + 3;
const LIST: u64 = BASE + 4;
const READ: u64 = BASE + 5;
const OWNER: u64 = BASE + 6;
const SEND: u64 = BASE + 7;
const TAKE: u64 = BASE + 8;
const JOIN: u64 = BASE + 9;
const LEAVE: u64 = BASE + 10;
const REMOVE: u64 = BASE + 11;
const IMAGE: u64 = BASE + 14;
const PENDING: u64 = BASE + 15;
const ART_PUT: u64 = BASE + 16;
const ART_READ: u64 = BASE + 17;
pub mod thumbnail;
const OK: u64 = BASE + 12;
const FAIL: u64 = BASE + 13;
pub fn accepts(label: u64) -> bool {
    (BEGIN..=REMOVE).contains(&label) || matches!(label, IMAGE | PENDING | ART_PUT | ART_READ)
}
type Words = [u64; 36];
type Frame = [u64; 4];
fn message(label: u64, w: Frame) -> IpcMsg {
    IpcMsg::with_label(label)
        .word(0, w[0])
        .word(1, w[1])
        .word(2, w[2])
        .word(3, w[3])
}
fn boolean(x: u64) -> Result<bool> {
    match x {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::Invalid),
    }
}
fn looping(x: u64) -> Result<LoopStatus> {
    match x {
        0 => Ok(LoopStatus::None),
        1 => Ok(LoopStatus::Track),
        2 => Ok(LoopStatus::Playlist),
        _ => Err(Error::Invalid),
    }
}
fn pack(c: Command) -> [u64; 3] {
    use Command::*;
    match c {
        Play => [1, 0, 0],
        Pause => [2, 0, 0],
        PlayPause => [3, 0, 0],
        Stop => [4, 0, 0],
        Next => [5, 0, 0],
        Previous => [6, 0, 0],
        Seek(x) => [7, x as u64, 0],
        SetPosition(t, x) => [8, t, x as u64],
        SetVolume(v) => [9, v.to_bits(), 0],
        SetRate(v) => [10, v.to_bits(), 0],
        SetShuffle(b) => [11, b as u64, 0],
        SetLoopStatus(l) => [12, l as u64, 0],
    }
}
fn unpack(w: [u64; 3]) -> Result<Command> {
    use Command::*;
    let [op, x, y] = w;
    let c = match op {
        1 => Play,
        2 => Pause,
        3 => PlayPause,
        4 => Stop,
        5 => Next,
        6 => Previous,
        7 => Seek(x as i64),
        8 => SetPosition(x, y as i64),
        9 => SetVolume(f64::from_bits(x)),
        10 => SetRate(f64::from_bits(x)),
        11 => SetShuffle(boolean(x)?),
        12 => SetLoopStatus(looping(x)?),
        _ => return Err(Error::Invalid),
    };
    if pack(c) != w {
        return Err(Error::Invalid);
    }
    Ok(c)
}
fn encode(s: &State) -> Words {
    let mut w = [0; 36];
    let m = &s.metadata;
    let a = s.can;
    let mut mask = 0;
    for b in [
        a.control, a.play, a.pause, a.next, a.previous, a.seek, a.volume, a.rate, a.shuffle,
        a.looping,
    ]
    .into_iter()
    .rev()
    {
        mask = mask * 2 + b as u64
    }
    w[..12].copy_from_slice(&[
        s.kind as u64,
        s.status as u64,
        m.track,
        m.duration.unwrap_or(-1) as u64,
        s.position as u64,
        s.sampled_at,
        s.rate.to_bits(),
        s.minimum_rate.to_bits(),
        s.maximum_rate.to_bits(),
        s.volume.to_bits(),
        mask,
        s.shuffle as u64 | (s.looping as u64) << 8 | (m.artwork as u64) << 16,
    ]);
    for (dest, text) in w[12..].chunks_mut(8).zip([&m.title, &m.artist, &m.album]) {
        for (word, bytes) in dest.iter_mut().zip(text.as_bytes().chunks(8)) {
            let mut buf = [0; 8];
            buf[..bytes.len()].copy_from_slice(bytes);
            *word = u64::from_le_bytes(buf)
        }
    }
    w
}
fn decode(w: &Words) -> Result<State> {
    let text = |start: usize| -> Result<Text> {
        let mut buf = [0; 64];
        for (dest, x) in buf.chunks_mut(8).zip(&w[start..]) {
            dest.copy_from_slice(&x.to_le_bytes())
        }
        let n = buf.iter().position(|x| *x == 0).unwrap_or(64);
        if buf[n..].iter().any(|x| *x != 0) {
            return Err(Error::Invalid);
        }
        Text::try_from(core::str::from_utf8(&buf[..n]).map_err(|_| Error::Invalid)?)
            .map_err(|_| Error::Invalid)
    };
    let bit = |i: u32| w[10] & (1u64 << i) != 0;
    if w[10] >= 1024 {
        return Err(Error::Invalid);
    }
    let s = State {
        kind: match w[0] {
            0 => Kind::Audio,
            1 => Kind::Video,
            2 => Kind::Browser,
            _ => return Err(Error::Invalid),
        },
        status: match w[1] {
            0 => PlaybackStatus::Playing,
            1 => PlaybackStatus::Paused,
            2 => PlaybackStatus::Stopped,
            _ => return Err(Error::Invalid),
        },
        metadata: Metadata {
            track: w[2],
            duration: (w[3] != u64::MAX).then_some(w[3] as i64),
            title: text(12)?,
            artist: text(20)?,
            album: text(28)?,
            artwork: match w[11] >> 16 {
                0 => Artwork::None,
                1 => Artwork::Music,
                2 => Artwork::Film,
                3 => Artwork::EmbeddedCover,
                _ => return Err(Error::Invalid),
            },
        },
        position: w[4] as i64,
        sampled_at: w[5],
        rate: f64::from_bits(w[6]),
        minimum_rate: f64::from_bits(w[7]),
        maximum_rate: f64::from_bits(w[8]),
        volume: f64::from_bits(w[9]),
        shuffle: boolean(w[11] & 255)?,
        looping: looping((w[11] >> 8) & 255)?,
        can: Capabilities {
            control: bit(0),
            play: bit(1),
            pause: bit(2),
            next: bit(3),
            previous: bit(4),
            seek: bit(5),
            volume: bit(6),
            rate: bit(7),
            shuffle: bit(8),
            looping: bit(9),
        },
    };
    s.validate()?;
    Ok(s)
}
pub trait Transport {
    fn call(&mut self, m: IpcMsg) -> Result<IpcMsg>;
}
#[derive(Debug, Clone, Copy)]
pub enum Failure {
    Discovery,
    Request(u64, sunlight_ipc::IpcCallError),
}
#[derive(Default)]
pub struct Native {
    endpoint: Option<CapabilityToken>,
    pub failure: Option<Failure>,
}
// Leave room for cold page faults and scheduling under desktop load.
const DEADLINE_MS: u64 = 500;
impl Transport for Native {
    fn call(&mut self, m: IpcMsg) -> Result<IpcMsg> {
        self.failure = None;
        let cap = match self.endpoint.take() {
            Some(c) => c,
            None => sunlight_ipc::nameserver_lookup_timeout(SunBusMsg::ENDPOINT, DEADLINE_MS)
                .ok_or_else(|| {
                    self.failure = Some(Failure::Discovery);
                    Error::Offline
                })?,
        };
        let op = m.label.wrapping_sub(BASE);
        let reply = sunlight_ipc::ipc_call_timeout(cap, m, DEADLINE_MS).map_err(|why| {
            self.failure = Some(Failure::Request(op, why));
            Error::Offline
        })?;
        self.endpoint = Some(cap);
        Ok(reply)
    }
}
#[derive(Default)]
pub struct Client<T = Native>(pub T);
impl<T: Transport> Client<T> {
    pub fn image(&mut self, h: Handle) -> Result<[u8; 24]> {
        let words = self.rpc(IMAGE, [h.id, h.revision, 0, 0])?;
        let mut bytes = [0; 24];
        for (out, word) in bytes.chunks_exact_mut(8).zip(words) {
            out.copy_from_slice(&word.to_le_bytes());
        }
        Ok(bytes)
    }
    pub fn pending(&mut self, id: u64) -> Result<bool> {
        Ok(self.rpc(PENDING, [id, 0, 0, 0])?[0] != 0)
    }
    fn rpc(&mut self, op: u64, w: Frame) -> Result<Frame> {
        let r = self.0.call(message(op, w))?;
        if r.cap_count != 0 || r.word_count != 4 {
            return Err(Error::Invalid);
        }
        match r.label {
            OK => Ok(r.words[..4].try_into().unwrap()),
            FAIL => Err(match r.words[0] {
                2 => Error::Denied,
                3 => Error::Missing,
                4 => Error::Unsupported,
                5 => Error::StaleTrack,
                6 => Error::Conflict,
                7 => Error::Busy,
                8 => Error::Full,
                _ => Error::Invalid,
            }),
            _ => Err(Error::Invalid),
        }
    }
}
impl<T: Transport> Sessions for Client<T> {
    fn register(&mut self, s: &State) -> Result<Handle> {
        self.update(Handle { id: 0, revision: 0 }, s, false)
    }
    fn update(&mut self, h: Handle, s: &State, seeked: bool) -> Result<Handle> {
        s.validate()?;
        let token = self.rpc(BEGIN, [h.id, h.revision, seeked as u64, 0])?[0];
        for (i, pair) in encode(s).chunks_exact(2).enumerate() {
            self.rpc(PUT, [token, i as u64, pair[0], pair[1]])?;
        }
        let [id, revision, ..] = self.rpc(COMMIT, [token, 0, 0, 0])?;
        Ok(Handle { id, revision })
    }
    fn enumerate(&mut self, after: u64) -> Result<Option<Handle>> {
        let [id, revision, ..] = self.rpc(LIST, [after, 0, 0, 0])?;
        Ok((id != 0).then_some(Handle { id, revision }))
    }
    fn snapshot(&mut self, h: Handle) -> Result<Snapshot> {
        let [pid, generation, account_session, epoch] =
            self.rpc(OWNER, [h.id, h.revision, 0, 0])?;
        let mut w = [0; 36];
        for (i, chunk) in w.chunks_mut(4).enumerate() {
            chunk.copy_from_slice(&self.rpc(READ, [h.id, h.revision, i as u64, 0])?)
        }
        Ok(Snapshot {
            handle: h,
            owner: Owner {
                pid,
                generation,
                account_session,
                epoch,
            },
            state: decode(&w)?,
        })
    }
    fn send(&mut self, id: u64, c: Command) -> Result<()> {
        let [a, b, d] = pack(c);
        self.rpc(SEND, [id, a, b, d])?;
        Ok(())
    }
    fn take(&mut self, id: u64) -> Result<Option<Command>> {
        let [a, b, c, _] = self.rpc(TAKE, [id, 0, 0, 0])?;
        if a == 0 {
            Ok(None)
        } else {
            unpack([a, b, c]).map(Some)
        }
    }
    fn subscribe(&mut self) -> Result<Change> {
        let [code, id, revision, mask] = self.rpc(JOIN, [0; 4])?;
        Ok(match code {
            0 => Change::Quiet,
            1 => Change::Joined,
            2 => Change::Resync,
            3 => Change::Event(Handle { id, revision }, mask),
            _ => return Err(Error::Invalid),
        })
    }
    fn unsubscribe(&mut self) -> Result<()> {
        self.rpc(LEAVE, [0; 4])?;
        Ok(())
    }
    fn unregister(&mut self, id: u64) -> Result<()> {
        self.rpc(REMOVE, [id, 0, 0, 0])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
