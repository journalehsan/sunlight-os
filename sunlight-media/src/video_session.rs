//! Single-owner silent MJPEG playback. Drop the session to stop and release
//! the source and both frame leases. The caller owns input, waits and painting.
use crate::{
    avi::{AviDemuxer, AviError},
    generation::{Generation, PlaybackGenerations},
    source::{BufferedSource, MediaSource, SourceError},
    timing::{MediaDuration, Rounding, Timestamp},
    video::{DecodedFrame, PendingFrame, VideoError, VideoFramePool},
    video_clock::{ClockError, Decision, State, VideoClock},
};

#[derive(Debug)]
pub enum SessionError {
    Container(AviError),
    Decode(VideoError),
    Clock(ClockError),
}
use SessionError::*;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCounts {
    pub decoded: u64,
    /// Published to the consumer, independent of compositor acknowledgement.
    pub published: u64,
    pub dropped: u64,
}

pub struct VideoSession<S> {
    owner: PlaybackGenerations,
    token: Generation,
    avi: Option<AviDemuxer<S>>,
    pool: VideoFramePool,
    clock: VideoClock,
    current: DecodedFrame,
    pending: Option<PendingFrame>,
    next: Timestamp,

    counts: FrameCounts,
    position_ms: u64,
    duration_ms: u64,
}

impl<S: MediaSource> VideoSession<S> {
    /// Anchor only after the first validated picture is ready.
    pub fn open(
        source: impl FnOnce(&Generation) -> Result<S, SourceError>,
        now: impl FnOnce() -> u64,
    ) -> Result<Self, SessionError> {
        let mut owner = PlaybackGenerations::new();
        let token = owner.begin();
        let input = source(&token)
            .and_then(BufferedSource::new)
            .map_err(|e| Container(e.into()))?;
        let mut avi = AviDemuxer::buffered(input, &token).map_err(Container)?;
        let duration_ms = avi
            .metadata()
            .declared_duration
            .to_monotonic_millis(Rounding::Nearest)
            .map_err(|_| Clock(ClockError::Overflow))?;
        let pool = VideoFramePool::default();
        let packet = avi
            .next_packet()
            .map_err(Container)?
            .ok_or(Container(AviError::NoVideo))?;
        let first = packet.pts;
        let current = pool
            .decode_mjpeg(&packet)
            .map_err(Decode)?
            .publish(&mut owner, |frame| frame)
            .map_err(Decode)?;
        let clock = VideoClock::start(&token, Some(first), now()).map_err(Clock)?;
        Ok(Self {
            owner,
            token,
            avi: Some(avi),
            pool,
            clock,
            current,
            pending: None,
            // Classic AVI start and packet ordinal are bounded by u32.
            next: Timestamp::new(first.ticks + 1, first.base),

            counts: FrameCounts {
                decoded: 1,
                published: 1,
                dropped: 0,
            },
            position_ms: 0,
            duration_ms,
        })
    }

    pub fn state(&self) -> State {
        self.clock.state()
    }
    pub fn frame(&self) -> &DecodedFrame {
        &self.current
    }
    pub fn counts(&self) -> FrameCounts {
        self.counts
    }
    pub fn position_ms(&self) -> u64 {
        self.position_ms
    }
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }
    pub fn pause(&mut self, now: u64) -> Result<(), ClockError> {
        self.clock.pause(now)
    }
    pub fn resume(&mut self, now: u64) -> Result<(), ClockError> {
        self.clock.resume(now)
    }

    /// None means idle. Zero requests one decode turn after the previous paint.
    pub fn deadline_ns(&self) -> Result<Option<u64>, ClockError> {
        if self.state() != State::Playing {
            return Ok(None);
        }
        if self.pending.is_none() && self.avi.is_some() {
            return Ok(Some(0));
        }
        self.clock.deadline(self.next).map(Some)
    }

    fn elapsed_ms(&self, frames: u64) -> Result<u64, SessionError> {
        MediaDuration::new(frames, self.next.base)
            .to_monotonic_millis(Rounding::Nearest)
            .map_err(|_| Clock(ClockError::Overflow))
    }

    /// At most one JPEG per turn. Return true for a new picture or EOF.
    /// On error the caller must retire this session.
    pub fn advance(&mut self, now: impl FnOnce() -> u64) -> Result<bool, SessionError> {
        if self.state() != State::Playing {
            return Ok(false);
        }
        if let Some(avi) = self.avi.as_mut().filter(|_| self.pending.is_none()) {
            if let Some(packet) = avi.next_packet().map_err(Container)? {
                self.pending = Some(self.pool.decode_mjpeg(&packet).map_err(Decode)?);
                self.counts.decoded += 1;
            } else {
                self.avi = None; // Release the file and packet storage before the final hold.
            }
        }
        let now = now();
        if self.avi.is_none() {
            if !self.clock.finish(self.counts.decoded, now).map_err(Clock)? {
                return Ok(false);
            }
            self.duration_ms = self.elapsed_ms(self.counts.decoded)?;
            self.position_ms = self.duration_ms;
            return Ok(true);
        }
        let decision = self
            .clock
            .decide(&self.token, self.next, now)
            .map_err(Clock)?;
        match decision {
            Decision::Wait(_) => return Ok(false),
            Decision::Due | Decision::Late(_) | Decision::Expired => {}
            _ => return Err(Clock(ClockError::Transition)),
        }
        // Never discard the final picture, even with an inaccurate header.
        let skip = decision == Decision::Expired
            && self
                .avi
                .as_mut()
                .ok_or(Clock(ClockError::Transition))?
                .peek_size()
                .map_err(Container)?
                .is_some();
        let pending = self.pending.take().ok_or(Clock(ClockError::Transition))?;
        self.next.ticks += 1;
        if skip {
            self.counts.dropped += 1;
            return Ok(false);
        }
        self.current = pending
            .publish(&mut self.owner, |frame| frame)
            .map_err(Decode)?;
        self.counts.published += 1;
        self.position_ms = self.elapsed_ms(self.counts.decoded - 1)?;
        Ok(true)
    }
}
