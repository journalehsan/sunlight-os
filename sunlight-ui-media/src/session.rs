use crate::{
    platform::{now, wait, Worker},
    AudioStreamInfo, State,
};
use alloc::{boxed::Box, collections::VecDeque, sync::Arc, vec::Vec};
use spin::Mutex;
use sunlight_media::{
    generation::{Generation, PlaybackGenerations},
    source::{MediaSource, SourceError},
    video::DecodedFrame,
    video_clock,
    video_session::{SessionError, VideoSession},
};
#[cfg(not(target_os = "none"))]
#[path = "wav.rs"]
mod wav;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Play,
    Pause,
    Stop,
    Seek(u64),
    Volume(u8),
    Mute(bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejected {
    Unsupported,
    Busy,
    InvalidState,
    Worker,
}

/// Owned display copy. The two leased decoder slots stay with VideoSession.
#[derive(Debug)]
pub struct Picture {
    pub(crate) pixels: Vec<u8>,
    pub(crate) layout: sunlight_media::video::BgraLayout,
}
impl Picture {
    pub fn copy(frame: &DecodedFrame) -> Result<Self, &'static str> {
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(frame.pixels().len())
            .map_err(|_| "Insufficient frame memory")?;
        pixels.extend_from_slice(frame.pixels());
        Ok(Self {
            pixels,
            layout: frame.layout(),
        })
    }
    pub fn dimensions(&self) -> (usize, usize) {
        (self.layout.width(), self.layout.height())
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    /// Decoder accounting for the current video pass, before UI coalescing.
    pub video_counts: sunlight_media::video_session::FrameCounts,
    pub state: State,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub audio: Option<AudioStreamInfo>,
    pub picture: Option<Arc<Picture>>,
    pub volume: u8,
    pub muted: bool,
    pub error: Option<&'static str>,
    pub seek_epoch: u64,
}
impl Snapshot {
    pub fn seekable(&self) -> bool {
        self.audio.is_some_and(|a| a.seekable)
    }
    pub fn can_play(&self) -> bool {
        matches!(
            self.state,
            State::Ready | State::Playing | State::Paused | State::Ended
        )
    }
    fn fail(&mut self, e: &'static str) {
        *self = Self {
            state: State::Error,
            error: Some(e),
            ..Self::default()
        }
    }
}

type ResultOf<T> = Result<T, &'static str>;
trait Playback {
    fn busy(&self) -> bool {
        false
    }
    fn command(&mut self, c: Command, s: &mut Snapshot) -> ResultOf<()>;
    /// Return the delay to the next service turn, or None when dormant.
    fn advance(&mut self, s: &mut Snapshot) -> ResultOf<Option<u64>>;
}
type Open = dyn Fn(&Generation, &mut Snapshot) -> ResultOf<Box<dyn Playback>> + Send;
/// Factory called only on the worker, including for replay. The outer
/// generation is cancelled immediately on replacement or disposal.
pub struct Source(Box<Open>);
impl Source {
    pub fn video<S: MediaSource + 'static>(
        open: impl Fn(&Generation) -> Result<S, SourceError> + Send + 'static,
    ) -> Self {
        Self(Box::new(move |token, s| {
            let mut v = VideoSession::open(|_| open(token), now).map_err(video_error)?;
            v.pause(now()).map_err(|_| "Video clock unavailable")?;
            s.state = State::Ready;
            publish(&v, s)?;
            Ok(Box::new(v))
        }))
    }
    #[cfg(target_os = "none")]
    pub fn audio_file(path: alloc::string::String) -> Self {
        Self(Box::new(move |_, s| {
            let mut player = sunlight_media::MediaPlayer::new();
            player.open(&path).map_err(|e| e.user_message())?;
            s.volume = player.snapshot().volume;
            Ok(Box::new(player))
        }))
    }
}

fn video_error(e: SessionError) -> &'static str {
    use sunlight_media::avi::AviError;
    match e {
        SessionError::Container(AviError::Source(_)) => "Cannot read video source",
        SessionError::Container(_) => "Invalid or unsupported MJPEG AVI",
        SessionError::Decode(_) => "Cannot decode MJPEG frame",
        SessionError::Clock(_) => "Video timing error",
    }
}
fn publish<S: MediaSource>(v: &VideoSession<S>, s: &mut Snapshot) -> ResultOf<()> {
    s.video_counts = v.counts();
    s.position_ms = v.position_ms();
    s.duration_ms = Some(v.duration_ms()).filter(|d| *d > 0);
    if v.state() == video_clock::State::Ended {
        s.state = State::Ended
    } else {
        s.picture = Some(Arc::new(Picture::copy(v.frame())?))
    }
    Ok(())
}
impl<S: MediaSource> Playback for VideoSession<S> {
    fn command(&mut self, c: Command, s: &mut Snapshot) -> ResultOf<()> {
        match c {
            Command::Play if self.state() == video_clock::State::Paused => {
                self.resume(now()).map_err(|_| "Cannot resume video")?;
                s.state = State::Playing
            }
            Command::Pause if self.state() == video_clock::State::Playing => {
                self.pause(now()).map_err(|_| "Cannot pause video")?;
                s.state = State::Paused
            }
            _ => {}
        }
        Ok(())
    }
    fn advance(&mut self, s: &mut Snapshot) -> ResultOf<Option<u64>> {
        if self.advance(now).map_err(video_error)? {
            publish(self, s)?
        }
        Ok(self
            .deadline_ns()
            .map_err(|_| "Video timing error")?
            .map(|t| t.saturating_sub(now())))
    }
}

#[cfg(target_os = "none")]
impl Playback for sunlight_media::MediaPlayer {
    fn busy(&self) -> bool {
        self.command_pending()
    }
    fn command(&mut self, c: Command, s: &mut Snapshot) -> ResultOf<()> {
        match c {
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Stop => self.stop(),
            Command::Seek(t) => self.seek(sunlight_media::MediaTime::from_millis(t)),
            Command::Volume(v) => {
                s.volume = v;
                self.set_volume(if s.muted { 0 } else { v })
            }
            Command::Mute(m) => {
                s.muted = m;
                self.set_volume(if m { 0 } else { s.volume })
            }
        }
        .map_err(|e| e.user_message())
    }
    fn advance(&mut self, s: &mut Snapshot) -> ResultOf<Option<u64>> {
        // Acquire the command acknowledgement before sampling its effects.
        // A Ready snapshot taken just before Play completes must not put
        // the adapter to sleep while the audio worker is playing.
        let pending = self.command_pending();
        let a = self.snapshot();
        if let Some(e) = a.error {
            return Err(e.user_message());
        }
        s.state = a.state;
        s.position_ms = a.position.as_millis();
        s.seek_epoch = a.seek_epoch;
        s.audio = a.stream;
        s.duration_ms = a.stream.and_then(|i| i.duration).map(|d| d.as_millis());
        Ok(if pending {
            Some(5_000_000)
        } else if matches!(s.state, State::Playing | State::Loading) {
            Some(20_000_000)
        } else {
            None
        })
    }
}

#[derive(Default)]
struct Mailbox {
    load: Option<(Generation, Source)>,
    queue: VecDeque<Command>,
    latest: Option<Snapshot>,
    closed: bool,
}
pub(crate) struct Shared(Mutex<Mailbox>);

/// One lazily spawned worker per loaded controller. Drop requests shutdown
/// and waits for retirement (bounded on the native alloc-only runtime).
/// Use poll on the UI thread, never drive decoding from a paint callback.
#[derive(Default)]
pub struct Controller {
    worker: Option<Worker>,
    shared: Option<Arc<Shared>>,
    owner: PlaybackGenerations,
    snapshot: Snapshot,
}
impl Controller {
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }
    pub fn load(&mut self, source: Source) -> Result<(), Rejected> {
        if self.worker.is_none() {
            let shared = Arc::new(Shared(Mutex::new(Mailbox::default())));
            self.worker = Some(Worker::spawn(shared.clone()).map_err(|_| {
                self.snapshot.fail("Cannot start media worker");
                Rejected::Worker
            })?);
            self.shared = Some(shared);
        }
        let mut m = self.shared.as_ref().unwrap().0.lock();
        if m.closed {
            return Err(Rejected::InvalidState);
        }
        m.queue.clear();
        m.latest = None;
        m.load = Some((self.owner.begin(), source));
        self.snapshot = Snapshot {
            state: State::Loading,
            ..Snapshot::default()
        };
        drop(m);
        self.worker.as_ref().unwrap().wake();
        Ok(())
    }
    pub fn command(&mut self, c: Command) -> Result<(), Rejected> {
        let s = &self.snapshot;
        if !s.can_play() {
            return Err(Rejected::InvalidState);
        }
        match c {
            Command::Seek(t) if !s.seekable() || s.duration_ms.is_some_and(|d| t > d) => {
                return Err(Rejected::Unsupported)
            }
            Command::Volume(101..) => return Err(Rejected::Unsupported),
            Command::Volume(_) | Command::Mute(_) if s.audio.is_none() => {
                return Err(Rejected::Unsupported)
            }
            _ => {}
        }
        let mut m = self.shared.as_ref().unwrap().0.lock();
        if m.queue.len() >= 16 {
            return Err(Rejected::Busy);
        }
        m.queue.push_back(c);
        drop(m);
        self.worker.as_ref().unwrap().wake();
        Ok(())
    }
    /// Consume the latest change without waiting for a worker or decoder.
    pub fn poll(&mut self) -> bool {
        if let Some(s) = self
            .shared
            .as_ref()
            .and_then(|a| a.0.try_lock()?.latest.take())
        {
            self.snapshot = s;
            true
        } else {
            false
        }
    }
    /// Invalidate outstanding work and clear presentation immediately.
    /// The controller remains terminal until close() joins the worker.
    pub fn cancel(&mut self) {
        self.owner.cancel();
        if let Some(shared) = self.shared.as_ref() {
            let mut m = shared.0.lock();
            m.closed = true;
            m.latest = None;
            m.queue.clear();
            let discarded = m.load.take();
            drop(m);
            drop(discarded);
        }
        if let Some(w) = &self.worker {
            w.wake()
        }
        self.snapshot = Snapshot::default();
    }
    pub fn close(&mut self) {
        self.cancel();
        self.shared = None;
        if let Some(w) = self.worker.take() {
            w.join()
        }
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        self.close()
    }
}

pub(crate) fn run(shared: Arc<Shared>) {
    let mut active: Option<(Generation, Source)> = None;
    let mut backend: Option<Box<dyn Playback>> = None;
    let mut s = Snapshot::default();
    let mut delay = None;
    loop {
        let mut m = shared.0.lock();
        if m.closed {
            return;
        }
        let replacement = m.load.take();
        let busy = replacement.is_none() && backend.as_ref().is_some_and(|b| b.busy());
        let cmd = if busy { None } else { m.queue.pop_front() };
        if replacement.is_none() && cmd.is_none() && delay.is_none() {
            drop(m);
            wait(60_000_000_000);
            continue;
        }
        drop(m);
        let reload = replacement.is_some();
        if let Some(next) = replacement {
            active = Some(next)
        }
        let Some((token, source)) = &active else {
            continue;
        };
        let before = (s.state, s.position_ms, s.seek_epoch, s.volume, s.muted);
        let result = (|| {
            let restart = s.picture.is_some()
                && (cmd == Some(Command::Stop)
                    || (cmd == Some(Command::Play) && s.state == State::Ended));
            if reload || restart {
                backend = None;
                s = Snapshot {
                    state: State::Loading,
                    ..Snapshot::default()
                };
                backend = Some((source.0)(token, &mut s)?);
            }
            let Some(b) = backend.as_mut() else {
                return Ok(None);
            };
            if let Some(c) = cmd {
                b.command(c, &mut s)?
            }
            b.advance(&mut s)
        })();
        delay = match result {
            Ok(d) => d,
            Err(e) => {
                backend = None;
                s.fail(e);
                None
            }
        };
        let mut m = shared.0.lock();
        if token.is_cancelled() {
            continue;
        }
        if reload
            || cmd.is_some()
            || before != (s.state, s.position_ms, s.seek_epoch, s.volume, s.muted)
        {
            m.latest = Some(s.clone())
        }
        if (!m.queue.is_empty() && (!busy || delay.is_none())) || m.closed {
            continue;
        }
        drop(m);
        if let Some(ns) = delay.filter(|&n| n > 0) {
            wait(ns)
        }
    }
}
