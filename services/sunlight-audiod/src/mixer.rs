//! Single-writer playback engine. Render is speculative until the backend accepts a period.
use crate::{lease::Lease, PcmQueue, MAX_QUEUE_BYTES};
use sunlight_audio::hda::{ENGINE_PERIOD_COUNT as PERIODS, PERIOD_FRAME_COUNT as FRAMES};
use sunlight_ipc::{AudioStreamStatus, AudiodMsg as Msg, IpcMsg};

pub const LIMIT: usize = 8;
pub const RATE: u32 = 48000;
pub const GAIN: u64 = 1;
pub const MUTE: u64 = 2;
pub const PAUSE: u64 = 3;
pub const RESUME: u64 = 4;
pub const DRAIN: u64 = 5;
pub const FLUSH: u64 = 6;
/// Opt into sparse checks of audioctl's fixed stimulus before first write.
pub const VERIFY_TONE: u64 = 7;
/// Discard pre-seek samples but retain the paused lease and its mixer settings.
pub const FLUSH_PAUSED: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub pid: u64,
    pub generation: u64,
    pub app: u64,
    pub session: [u64; 2],
    pub image: [u64; 3],
    pub controller: bool,
}
impl Peer {
    pub fn caller(pid: u64) -> Option<Self> {
        let (generation, [app, id, epoch, active]) = Msg::playback_peer(pid, false);
        if generation == 0 || app == 0 {
            return None;
        }
        let (again, [a, b, c, identity]) = Msg::playback_peer(pid, true);
        if again != generation || identity != app {
            return None;
        }
        let mut name = [0; 24];
        for (dst, word) in name.chunks_exact_mut(8).zip([a, b, c]) {
            dst.copy_from_slice(&word.to_le_bytes());
        }
        let name = name.split(|v| *v == 0).next()?;
        Some(Self {
            pid,
            generation,
            app,
            session: [id, epoch],
            image: [a, b, c],
            controller: active == 1
                && id != 0
                && matches!(
                    name,
                    b"audioctl"
                        | b"control-panel"
                        | b"sunlight-vortex-shell"
                        | b"sunlight-control-panel"
                ),
        })
    }
    fn sees(self, owner: Self) -> bool {
        self.owns(owner)
            || (self.controller && self.session[0] != 0 && self.session == owner.session)
    }
    fn owns(self, owner: Self) -> bool {
        self.pid == owner.pid
            && self.generation == owner.generation
            && self.app == owner.app
            && self.session == owner.session
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Ready,
    Running,
    Paused,
    Draining,
    Drained,
}

#[derive(Clone, Copy, Default)]
struct Span {
    phase: u32,
    frames: u32,
    source: u32,
}
struct Track {
    owner: Peer,
    key: Lease,
    explicit: bool,
    rate: u32,
    channels: usize,
    state: State,
    gain: u8,
    mute: bool,
    phase: u32,
    history: Option<[i16; 2]>,
    submitted: u64,
    completed: u64,
    underruns: u32,
    last_starved_ms: u64,
    low_periods: u64,
    empty_periods: u64,
    mixed_frames: u64,
    starved: bool,
    fixture: bool,
    tags: [Span; PERIODS],
}
impl Track {
    fn width(&self) -> usize {
        self.channels * 2
    }
    fn active(&self) -> bool {
        matches!(self.state, State::Running | State::Draining)
    }
    fn status(&self, cursor: (usize, u16)) -> AudioStreamStatus {
        let tag = self.tags[cursor.0];
        let n = tag.frames.min(cursor.1 as u32);
        let partial = ((tag.phase + n * self.rate) / RATE).min(tag.source);
        let consumed = self.completed + partial as u64;
        AudioStreamStatus {
            stream_id: self.owner.pid,
            submitted_frames: self.submitted,
            consumed_frames: consumed,
            buffered_frames: (self.submitted - consumed) as u32,
            underruns: self.underruns,
        }
    }
    fn finish(&mut self) -> bool {
        if self.state == State::Draining && self.completed == self.submitted {
            self.state = State::Drained;
            true
        } else {
            false
        }
    }
}

pub struct Engine<'a> {
    tracks: [Option<Track>; LIMIT],
    queues: &'a mut [PcmQueue; LIMIT],
    cursor: (usize, u16),
    sequence: u64,
    pub revision: u64,
}
pub struct Plan {
    spans: [Span; LIMIT],
    pub bytes: usize,
}
impl<'a> Engine<'a> {
    pub const fn new(queues: &'a mut [PcmQueue; LIMIT]) -> Self {
        Self {
            tracks: [const { None }; LIMIT],
            queues,
            cursor: (0, 0),
            sequence: 0,
            revision: 0,
        }
    }
    pub fn occupied(&self) -> bool {
        self.tracks.iter().any(Option::is_some)
    }
    /// Only a running producer can be late. Paused and draining leases
    /// still own DMA tags but do not require a writable next descriptor.
    pub fn expects_input(&self) -> bool {
        self.tracks
            .iter()
            .flatten()
            .any(|t| t.state == State::Running)
    }
    pub fn queued(&self) -> usize {
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                t.as_ref()
                    .filter(|t| t.active())
                    .map(|t| self.queues[i].len() / t.width())
            })
            .sum()
    }
    pub fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1)
    }
    pub fn reap(&mut self, mut alive: impl FnMut(u64, u64) -> bool) {
        for i in 0..LIMIT {
            if self.tracks[i]
                .as_ref()
                .is_some_and(|t| !alive(t.owner.pid, t.owner.generation))
            {
                self.remove(i)
            }
        }
    }
    fn remove(&mut self, i: usize) {
        self.tracks[i] = None;
        self.queues[i].clear();
        self.changed()
    }
    fn owned(&self, p: Peer) -> Option<usize> {
        self.tracks
            .iter()
            .position(|t| t.as_ref().is_some_and(|t| p.owns(t.owner)))
    }
    pub fn status(&self, p: Peer) -> AudioStreamStatus {
        self.owned(p)
            .map(|i| self.tracks[i].as_ref().unwrap().status(self.cursor))
            .unwrap_or(AudioStreamStatus {
                stream_id: p.pid,
                submitted_frames: 0,
                consumed_frames: 0,
                buffered_frames: 0,
                underruns: 0,
            })
    }
    pub fn create(
        &mut self,
        p: Peer,
        service: u64,
        rate: u64,
        channels: u64,
        explicit: bool,
    ) -> Result<Lease, u64> {
        if !matches!(rate, 44100 | 48000) || !matches!(channels, 1 | 2) {
            return Err(Msg::ERR_INVALID_FORMAT);
        }
        if service == 0 || p.generation == 0 || p.app == 0 {
            return Err(Msg::ERR_BAD_REQUEST);
        }
        if self.owned(p).is_some()
            || self
                .tracks
                .iter()
                .flatten()
                .filter(|t| t.owner.app == p.app)
                .count()
                >= 2
        {
            return Err(Msg::ERR_OVERFLOW);
        }
        let i = self
            .tracks
            .iter()
            .position(Option::is_none)
            .ok_or(Msg::ERR_OVERFLOW)?;
        self.sequence = self.sequence.checked_add(1).ok_or(Msg::ERR_OVERFLOW)?;
        let key = Lease {
            service,
            sequence: self.sequence,
        };
        self.tracks[i] = Some(Track {
            owner: p,
            key,
            explicit,
            rate: rate as u32,
            channels: channels as usize,
            state: State::Ready,
            gain: 100,
            mute: false,
            phase: 0,
            history: None,
            submitted: 0,
            completed: 0,
            underruns: 0,
            last_starved_ms: 0,
            low_periods: 0,
            empty_periods: 0,
            mixed_frames: 0,
            starved: false,
            fixture: false,
            tags: [Span::default(); PERIODS],
        });
        self.changed();
        Ok(key)
    }
    pub fn release(&mut self, p: Peer, key: Option<Lease>) -> Result<AudioStreamStatus, u64> {
        let status = self.status(p);
        if let Some(i) = self.owned(p) {
            let t = self.tracks[i].as_ref().unwrap();
            if t.explicit.then_some(t.key) != key {
                return Err(Msg::ERR_BAD_REQUEST);
            }
            self.remove(i);
        } else if key.is_some() {
            return Err(Msg::ERR_BAD_REQUEST);
        }
        Ok(status)
    }
    /// Checked and submitted in a single non-reentrant audiod dispatch.
    pub fn check_offset(&self, p: Peer, key: Lease, offset: u64) -> Result<(), u64> {
        let i = self.owned(p).ok_or(Msg::ERR_BAD_REQUEST)?;
        let t = self.tracks[i].as_ref().unwrap();
        if !t.explicit || t.key != key || t.submitted != offset {
            return Err(Msg::ERR_BAD_REQUEST);
        }
        Ok(())
    }

    pub fn submit(
        &mut self,
        p: Peer,
        service: u64,
        key: Option<Lease>,
        bytes: &[u8],
    ) -> Result<AudioStreamStatus, u64> {
        if bytes.is_empty() || bytes.len() > 4096 {
            return Err(Msg::ERR_OVERFLOW);
        }
        if self.owned(p).is_none() {
            if key.is_some() {
                return Err(Msg::ERR_UNAVAILABLE);
            }
            if bytes.len() % 4 != 0 {
                return Err(Msg::ERR_INVALID_FORMAT);
            }
            self.create(p, service, 48000, 2, false)?;
        }
        let i = self.owned(p).unwrap();
        let t = self.tracks[i].as_mut().unwrap();
        if t.explicit.then_some(t.key) != key || t.state == State::Draining {
            return Err(Msg::ERR_UNAVAILABLE);
        }
        if bytes.len() % t.width() != 0 {
            return Err(Msg::ERR_INVALID_FORMAT);
        }
        let total = t
            .submitted
            .checked_add((bytes.len() / t.width()) as u64)
            .ok_or(Msg::ERR_OVERFLOW)?;
        self.queues[i].push(bytes).map_err(|_| Msg::ERR_OVERFLOW)?;
        t.submitted = total;
        if matches!(t.state, State::Ready | State::Drained) {
            t.state = State::Running;
            self.revision += 1
        }
        if t.starved {
            t.starved = false;
            self.revision += 1
        }
        Ok(t.status(self.cursor))
    }
    pub fn request(&mut self, p: Peer, m: &IpcMsg) -> Result<IpcMsg, u64> {
        let reply = IpcMsg::with_label(Msg::REPLY);
        let w = m.words;
        if m.cap_count != 0 {
            return Err(Msg::ERR_BAD_REQUEST);
        }
        match (m.label, m.word_count) {
            (Msg::MIX_REVISION, 0) => return Ok(reply.word(0, self.revision)),
            (Msg::MIX_NEXT, 1) => {
                let next = self
                    .tracks
                    .iter()
                    .flatten()
                    .filter(|t| p.sees(t.owner) && t.key.sequence > w[0])
                    .min_by_key(|t| t.key.sequence);
                return Ok(match next {
                    Some(t) => reply
                        .word(0, t.key.service)
                        .word(1, t.key.sequence)
                        .word(2, t.owner.pid)
                        .word(3, t.owner.app),
                    None => reply,
                });
            }
            (Msg::MIX_INFO, 3) | (Msg::MIX_CONTROL, 4) => {}
            _ => return Err(Msg::ERR_BAD_REQUEST),
        }
        let i = self
            .tracks
            .iter()
            .position(|t| {
                t.as_ref().is_some_and(|t| {
                    t.key.service == w[0] && t.key.sequence == w[1] && p.sees(t.owner)
                })
            })
            .ok_or(Msg::ERR_BAD_REQUEST)?;
        let t = self.tracks[i].as_mut().unwrap();
        if m.label == Msg::MIX_INFO {
            return match w[2] {
                0 => Ok(reply
                    .word(0, t.rate as u64)
                    .word(1, t.channels as u64)
                    .word(
                        2,
                        t.gain as u64 | ((t.mute as u64) << 8) | ((t.state as u64) << 16),
                    )
                    .word(3, self.queues[i].len() as u64)),
                1 => Ok(sunlight_ipc::pack_audio_stream_status(
                    t.status(self.cursor),
                )),
                2 => Ok(reply
                    .word(0, t.owner.image[0])
                    .word(1, t.owner.image[1])
                    .word(2, t.owner.image[2])
                    .word(3, t.owner.generation)),
                3 => Ok(reply
                    .word(0, t.owner.session[0])
                    .word(1, t.owner.session[1])
                    .word(2, MAX_QUEUE_BYTES as u64)),
                4 => Ok(reply
                    .word(0, t.last_starved_ms)
                    .word(1, t.low_periods)
                    .word(2, t.empty_periods)
                    .word(3, t.mixed_frames)),
                _ => Err(Msg::ERR_BAD_REQUEST),
            };
        }
        match (w[2], w[3]) {
            (GAIN, v @ 0..=100) => t.gain = v as u8,
            (MUTE, v @ 0..=1) => t.mute = v != 0,
            _ if !p.owns(t.owner) || !t.explicit => return Err(Msg::ERR_BAD_REQUEST),
            (VERIFY_TONE, 0)
                if t.state == State::Ready
                    && p.image == [u64::from_le_bytes(*b"audioctl"), 0, 0] =>
            {
                t.fixture = true
            }
            (PAUSE, 0) if t.state == State::Running => t.state = State::Paused,
            (RESUME, 0) if t.state == State::Paused => t.state = State::Running,
            (DRAIN, 0) => {
                t.state = State::Draining;
                t.finish();
            }
            (FLUSH | FLUSH_PAUSED, 0) => {
                self.queues[i].clear();
                t.phase = 0;
                t.history = None;
                t.tags.fill(Span::default());
                t.completed = 0;
                t.submitted = 0;
                t.state = if w[2] == FLUSH_PAUSED {
                    State::Paused
                } else {
                    State::Ready
                };
                t.starved = false;
            }
            _ => return Err(Msg::ERR_BAD_REQUEST),
        }
        self.changed();
        Ok(reply)
    }
    pub fn observe_dma(&mut self, first: usize, count: usize, current: usize, frames: u16) {
        self.cursor = (current % PERIODS, frames);
        for t in self.tracks.iter_mut().flatten() {
            for n in 0..count.min(PERIODS) {
                let tag = core::mem::take(&mut t.tags[(first + n) % PERIODS]);
                t.completed += tag.source as u64;
            }
            if t.finish() {
                self.revision += 1
            }
        }
    }
    pub fn render(&self, out: &mut [u8; FRAMES * 4], master: u8) -> Plan {
        let mut plan = Plan {
            spans: [Span::default(); LIMIT],
            bytes: 0,
        };
        let mut sum = [[0i32; 2]; FRAMES];
        for (i, t) in self.tracks.iter().enumerate() {
            let Some(t) = t.as_ref().filter(|t| t.active()) else {
                continue;
            };
            let q = &self.queues[i];
            let available = q.len() / t.width();
            let span = &mut plan.spans[i];
            span.phase = t.phase;
            let mut pos = t.phase;
            for pair in &mut sum {
                let src = (pos / RATE) as usize;
                if src >= available {
                    break;
                }
                if !t.mute {
                    for (ch, sample) in pair.iter_mut().enumerate() {
                        let current = sample_at(q, src, ch, t.channels);
                        // Causal first-order hold. A one-source-frame delay avoids
                        // depending on the next IPC page at a fractional boundary.
                        let s = if t.rate == RATE {
                            current
                        } else {
                            let previous = if src == 0 {
                                t.history.map_or(current, |pair| pair[ch])
                            } else {
                                sample_at(q, src - 1, ch, t.channels)
                            };
                            let frac = (pos % RATE) as i32;
                            ((previous as i32 * (RATE as i32 - frac) + current as i32 * frac)
                                / RATE as i32) as i16
                        };
                        *sample += s as i32 * t.gain as i32;
                    }
                }
                span.frames += 1;
                pos += t.rate;
            }
            span.source = (pos / RATE).min(available as u32);
            plan.bytes = plan.bytes.max(span.frames as usize * 4);
        }
        for (dst, s) in out.chunks_exact_mut(2).zip(sum.iter().flatten()) {
            let value = (*s as i64 * master.min(100) as i64 / 10000).clamp(-32768, 32767);
            dst.copy_from_slice(&(value as i16).to_le_bytes());
        }
        plan
    }
    pub fn commit(&mut self, period: usize, plan: Plan) {
        self.commit_at(period, plan, 0)
    }

    pub fn commit_at(&mut self, period: usize, plan: Plan, render_ms: u64) {
        for (i, t) in self.tracks.iter_mut().enumerate() {
            let Some(t) = t.as_mut().filter(|t| t.active()) else {
                continue;
            };
            let span = plan.spans[i];
            t.tags[period] = span;
            t.mixed_frames = t.mixed_frames.saturating_add(span.source as u64);
            if t.state == State::Running {
                let ready = self.queues[i].len() / t.width();
                if ready == 0 {
                    t.empty_periods = t.empty_periods.saturating_add(1);
                }
                if ready as u64 * (RATE as u64) < 2 * FRAMES as u64 * t.rate as u64 {
                    t.low_periods = t.low_periods.saturating_add(1);
                }
            }
            if span.source > 0 && t.rate != RATE {
                t.history = Some(core::array::from_fn(|ch| {
                    sample_at(&self.queues[i], span.source as usize - 1, ch, t.channels)
                }));
            }
            self.queues[i].consume(span.source as usize * t.width());
            t.phase = span.phase + span.frames * t.rate - span.source * RATE;
            if span.frames < FRAMES as u32 && t.state == State::Running && !t.starved {
                t.starved = true;
                t.last_starved_ms = render_ms;
                t.underruns = t.underruns.saturating_add(1);
                self.revision += 1
            }
        }
    }
}

use crate::{AudioClient, AudioClientError};
impl AudioClient {
    pub fn open_s16(&self, rate: u32, channels: u8) -> Result<Lease, AudioClientError> {
        let m = self.call(
            IpcMsg::with_label(Msg::OPEN_PCM)
                .word(0, rate.into())
                .word(1, channels.into())
                .word(2, 16),
        )?;
        if m.word_count != 2 || m.words[0] == 0 || m.words[1] == 0 {
            return Err(AudioClientError::Transport);
        }
        self.stream_id.set(None);
        Ok(Lease {
            service: m.words[0],
            sequence: m.words[1],
        })
    }
    pub fn next_stream(&self, after: u64) -> Result<Option<(Lease, u64, u64)>, AudioClientError> {
        let m = self.call(IpcMsg::with_label(Msg::MIX_NEXT).word(0, after))?;
        match m.word_count {
            0 => Ok(None),
            4 if m.words[1] > after => Ok(Some((
                Lease {
                    service: m.words[0],
                    sequence: m.words[1],
                },
                m.words[2],
                m.words[3],
            ))),
            _ => Err(AudioClientError::Transport),
        }
    }
    pub fn mixer_info(&self, key: Lease, page: u64) -> Result<[u64; 4], AudioClientError> {
        let m = self.call(
            IpcMsg::with_label(Msg::MIX_INFO)
                .word(0, key.service)
                .word(1, key.sequence)
                .word(2, page),
        )?;
        if m.word_count != if page == 3 { 3 } else { 4 } {
            return Err(AudioClientError::Transport);
        }
        Ok([m.words[0], m.words[1], m.words[2], m.words[3]])
    }
    pub fn control_stream(
        &self,
        key: Lease,
        action: u64,
        value: u64,
    ) -> Result<(), AudioClientError> {
        self.call(
            IpcMsg::with_label(Msg::MIX_CONTROL)
                .word(0, key.service)
                .word(1, key.sequence)
                .word(2, action)
                .word(3, value),
        )?;
        Ok(())
    }
    /// Revision scoped by service incarnation and active controller session.
    pub fn mixer_stamp(&self) -> Result<[u64; 4], AudioClientError> {
        let m = self.call(IpcMsg::with_label(Msg::MIX_REVISION).word(0, 1))?;
        if m.word_count != 4 {
            return Err(AudioClientError::Transport);
        }
        Ok([m.words[0], m.words[1], m.words[2], m.words[3]])
    }
    /// Atomically snapshot progress and release only this explicit lease.
    pub fn stop_pcm(&self, key: Lease) -> Result<AudioStreamStatus, AudioClientError> {
        let reply = self.call(
            IpcMsg::with_label(Msg::STOP)
                .word(0, key.service)
                .word(1, key.sequence),
        )?;
        let status = self.decode_stream_reply(&reply)?;
        self.stream_id.set(None);
        Ok(status)
    }
    pub fn mixer_revision(&self) -> Result<u64, AudioClientError> {
        Ok(self.call(IpcMsg::with_label(Msg::MIX_REVISION))?.words[0])
    }
    pub fn mixer_timing(&self) -> Result<[u64; 4], AudioClientError> {
        let m = self.call(IpcMsg::with_label(Msg::MIX_TIMING))?;
        Ok([m.words[0], m.words[1], m.words[2], m.words[3]])
    }
}

fn sample_at(q: &PcmQueue, src: usize, ch: usize, channels: usize) -> i16 {
    let off = q.head + 2 * (src * channels + ch % channels);
    i16::from_le_bytes([
        q.buf[off % MAX_QUEUE_BYTES],
        q.buf[(off + 1) % MAX_QUEUE_BYTES],
    ])
}

#[cfg(test)]
mod tests;

impl Engine<'_> {
    /// Keep enough headroom to absorb IPC jitter, without filling the whole
    /// device with the first producer's packets. Defer short packets while a
    /// guard is available, so the next page can complete a fractional period.
    pub fn defer_render(&self) -> bool {
        let mut short = false;
        let mut pending = 0;
        for (i, t) in self.tracks.iter().enumerate() {
            let Some(t) = t else { continue };
            pending = pending.max(t.tags.iter().filter(|s| s.frames != 0).count());
            if t.state == State::Running
                && !t.starved
                && self.queues[i].len() / t.width()
                    < ((t.phase + (FRAMES as u32 - 1) * t.rate) / RATE + 1) as usize
            {
                short = true
            }
        }
        pending >= 4 || (short && pending >= 3)
    }

    /// Sparse independent check restricted to the embedded diagnostic's
    /// generated square wave. No client samples or hashes leave the service.
    pub fn check_fixture(&self, plan: &Plan, out: &[u8; 4096], master: u8) -> Option<bool> {
        let mut sources = 0;
        for (i, span) in plan.spans.iter().enumerate() {
            if span.frames == 0 {
                continue;
            }
            let t = self.tracks[i].as_ref()?;
            if !t.fixture {
                return None;
            }
            sources += 1;
        }
        if sources < 2 {
            return None;
        }
        for n in (0..plan.bytes / 4).step_by(61) {
            let mut sum = 0i64;
            for (i, span) in plan.spans.iter().enumerate() {
                if n >= span.frames as usize {
                    continue;
                }
                let t = self.tracks[i].as_ref()?;
                if t.mute {
                    continue;
                }
                let base = t.submitted - (self.queues[i].len() / t.width()) as u64;
                let time = base * 48000 + span.phase as u64 + n as u64 * t.rate as u64;
                let index = time / 48000;
                let wave = |x: u64| {
                    if (x * 1760 / t.rate as u64) % 2 == 0 {
                        1500i64
                    } else {
                        -1500
                    }
                };
                let sample = if t.rate == 48000 {
                    wave(index)
                } else {
                    let a = wave(index.saturating_sub(1));
                    (a * 48000 + (wave(index) - a) * (time % 48000) as i64) / 48000
                };
                sum += sample * t.gain as i64;
            }
            let expected = (sum * master as i64 / 10000) as i16;
            for ch in 0..2 {
                let j = 4 * n + 2 * ch;
                if i16::from_le_bytes([out[j], out[j + 1]]) != expected {
                    return Some(false);
                }
            }
        }
        Some(true)
    }
}

impl AudioClient {
    pub fn mixer_diagnostics(&self) -> Result<[u64; 4], AudioClientError> {
        let m = self.call(IpcMsg::with_label(Msg::MIX_TIMING).word(0, 1))?;
        Ok([m.words[0], m.words[1], m.words[2], m.words[3]])
    }
}
