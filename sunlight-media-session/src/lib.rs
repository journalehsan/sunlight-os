#![no_std]
//! Transport-independent SUNMEDIA-SESSION-01. All times are microseconds.
#[cfg(feature = "native")]
pub mod native;
pub mod probe;

pub const VERSION: u16 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Error {
    Invalid = 1,
    Denied,
    Missing,
    Unsupported,
    StaleTrack,
    Conflict,
    Busy,
    Full,
    Offline,
}
pub type Result<T> = core::result::Result<T, Error>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackStatus {
    Playing,
    Paused,
    #[default]
    Stopped,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopStatus {
    #[default]
    None,
    Track,
    Playlist,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Audio,
    Video,
    Browser,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub control: bool,
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
    pub volume: bool,
    pub rate: bool,
    pub shuffle: bool,
    pub looping: bool,
}
/// Only built-in public icons. No dereferenceable paths, URLs or capabilities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Artwork {
    #[default]
    None,
    Music,
    Film,
    /// Local decoded cover, scoped to this session and track. No read authority.
    EmbeddedCover,
}
pub type Text = heapless::String<64>;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub track: u64,
    pub title: Text,
    pub artist: Text,
    pub album: Text,
    pub artwork: Artwork,
    pub duration: Option<i64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub kind: Kind,
    pub status: PlaybackStatus,
    pub metadata: Metadata,
    pub position: i64,
    pub sampled_at: u64,
    pub rate: f64,
    pub minimum_rate: f64,
    pub maximum_rate: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub looping: LoopStatus,
    pub can: Capabilities,
}
impl Default for State {
    fn default() -> Self {
        Self {
            kind: Kind::Audio,
            status: PlaybackStatus::Stopped,
            metadata: Metadata::default(),
            position: 0,
            sampled_at: 0,
            rate: 1.,
            minimum_rate: 1.,
            maximum_rate: 1.,
            volume: 1.,
            shuffle: false,
            looping: LoopStatus::None,
            can: Capabilities::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    Seek(i64),
    SetPosition(u64, i64),
    SetVolume(f64),
    SetRate(f64),
    SetShuffle(bool),
    SetLoopStatus(LoopStatus),
}
impl State {
    pub fn validate(&self) -> Result<()> {
        let m = &self.metadata;
        if self.position < 0
            || m.duration.is_some_and(|d| d < self.position)
            || (m.track == 0
                && (m != &Metadata::default()
                    || self.can.seek
                    || self.position != 0
                    || self.status != PlaybackStatus::Stopped))
            || ![self.rate, self.volume, self.minimum_rate, self.maximum_rate]
                .iter()
                .all(|v| v.is_finite())
            || self.volume < 0.
            || self.rate == 0.
            || self.minimum_rate > 1.
            || self.maximum_rate < 1.
            || !(self.minimum_rate..=self.maximum_rate).contains(&self.rate)
            || (!self.can.control && self.can != Capabilities::default())
            || [&m.title, &m.artist, &m.album].iter().any(|s| {
                s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                }) || s.contains(['/', '\\'])
                    || s.contains(':') && s.contains('@')
            })
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    pub fn position_at(&self, now: u64) -> i64 {
        let elapsed = if self.status == PlaybackStatus::Playing {
            (now.saturating_sub(self.sampled_at) as f64 * self.rate) as i64
        } else {
            0
        };
        self.position
            .saturating_add(elapsed)
            .clamp(0, self.metadata.duration.unwrap_or(i64::MAX).max(0))
    }
    /// Check again at the player immediately before acting, using its current track.
    pub fn authorize(&self, c: Command) -> Result<Command> {
        use Command::*;
        let a = self.can;
        if !a.control
            || !match c {
                Play => a.play,
                Pause => a.pause,
                PlayPause => a.pause && (self.status == PlaybackStatus::Playing || a.play),
                Stop => true,
                Next => a.next,
                Previous => a.previous,
                Seek(_) | SetPosition(..) => a.seek,
                SetVolume(_) => a.volume,
                SetRate(0.) => a.pause,
                SetRate(_) => a.rate,
                SetShuffle(_) => a.shuffle,
                SetLoopStatus(_) => a.looping,
            }
        {
            return Err(Error::Unsupported);
        }
        match c {
            SetPosition(t, _) if t == 0 || t != self.metadata.track => Err(Error::StaleTrack),
            SetPosition(_, x) if x < 0 || self.metadata.duration.is_some_and(|d| x > d) => {
                Err(Error::Invalid)
            }
            SetRate(0.) => Ok(Pause),
            SetRate(r)
                if !r.is_finite() || !(self.minimum_rate..=self.maximum_rate).contains(&r) =>
            {
                Err(Error::Invalid)
            }
            SetVolume(v) if !v.is_finite() => Err(Error::Invalid),
            SetVolume(v) => Ok(SetVolume(v.max(0.))),
            _ => Ok(c),
        }
    }
    pub fn resolve(&self, c: Command, now: u64) -> Result<Command> {
        use Command::*;
        match self.authorize(c)? {
            Seek(offset) => {
                let x = self.position_at(now).saturating_add(offset).max(0);
                if self.metadata.duration.is_some_and(|d| x > d) {
                    Ok(if self.can.next { Next } else { Stop })
                } else {
                    Ok(SetPosition(self.metadata.track, x))
                }
            }
            PlayPause => Ok(if self.status == PlaybackStatus::Playing {
                Pause
            } else {
                Play
            }),
            other => Ok(other),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    pub id: u64,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner {
    pub pid: u64,
    pub generation: u64,
    pub account_session: u64,
    pub epoch: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub handle: Handle,
    pub owner: Owner,
    pub state: State,
}
impl Snapshot {
    pub fn identity(&self) -> Text {
        use core::fmt::Write;
        let mut name = Text::new();
        let _ = write!(
            name,
            "Application {}.{}",
            self.owner.pid, self.owner.generation
        );
        name
    }
    pub fn icon(&self) -> &'static str {
        "application-x-executable"
    }
}
pub const REGISTERED: u64 = 1;
pub const REMOVED: u64 = 2;
pub const PROPERTIES: u64 = 4;
pub const PLAYBACK: u64 = 8;
pub const METADATA: u64 = 16;
pub const DISCONTINUITY: u64 = 32;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Joined,
    Quiet,
    Resync,
    Event(Handle, u64),
}
pub trait Sessions {
    fn register(&mut self, state: &State) -> Result<Handle>;
    fn update(&mut self, h: Handle, state: &State, seeked: bool) -> Result<Handle>;
    fn enumerate(&mut self, after: u64) -> Result<Option<Handle>>;
    fn snapshot(&mut self, h: Handle) -> Result<Snapshot>;
    fn send(&mut self, id: u64, command: Command) -> Result<()>;
    fn take(&mut self, id: u64) -> Result<Option<Command>>;
    fn subscribe(&mut self) -> Result<Change>;
    fn unsubscribe(&mut self) -> Result<()>;
    fn unregister(&mut self, id: u64) -> Result<()>;
}
