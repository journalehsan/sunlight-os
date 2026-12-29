//! Optional attachment to a single native MJPEG controller.
use crate::{Command, Snapshot, State};
use core::sync::atomic::{AtomicU64, Ordering};
use sunlight_media_session::{
    self as bus,
    native::provider::{label, micros, Provider},
};
static TRACK: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct VideoSessionLink {
    provider: Provider,
    metadata: bus::Metadata,
    browser: bool,
}

impl VideoSessionLink {
    pub fn scene(path: &str) -> Self {
        Self::new(false, path.rsplit('/').next().unwrap_or(""))
    }
    // Intentionally accepts no document-derived strings.
    pub fn browser() -> Self {
        Self::new(true, "Browser video")
    }
    fn new(browser: bool, title: &str) -> Self {
        Self {
            browser,
            metadata: bus::Metadata {
                track: TRACK.fetch_add(1, Ordering::Relaxed),
                title: label(title),
                artwork: bus::Artwork::Film,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    fn state(&self, s: &Snapshot, foreground: bool) -> bus::State {
        let mut metadata = self.metadata.clone();
        metadata.duration = s.duration_ms.map(micros);
        bus::State {
            metadata,
            kind: if self.browser {
                bus::Kind::Browser
            } else {
                bus::Kind::Video
            },
            status: match s.state {
                State::Playing => bus::PlaybackStatus::Playing,
                State::Paused => bus::PlaybackStatus::Paused,
                _ => bus::PlaybackStatus::Stopped,
            },
            position: micros(s.position_ms),
            can: bus::Capabilities {
                control: true,
                play: foreground,
                pause: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    pub fn sync(&mut self, s: &Snapshot, foreground: bool) -> Option<Command> {
        if cfg!(target_os = "linux") {
            return None;
        }
        if !s.can_play() {
            self.provider.close();
            return None;
        }
        let command = self.provider.sync(self.state(s, foreground), 0);
        // Keep document pixels private, including same-origin posters.
        if !self.browser {
            if let Some(frame) = &s.picture {
                self.provider.thumbnail(self.metadata.track, || {
                    let (w, h) = frame.dimensions();
                    bus::native::thumbnail::Thumbnail::sample(w, h, |x, y| {
                        let i = y * frame.layout.stride() + 4 * x;
                        u32::from_le_bytes(frame.pixels[i..i+4].try_into().unwrap())
                    })
                });
            }
        }
        match command? {
            bus::Command::Play if s.state != State::Playing => Some(Command::Play),
            bus::Command::Pause if s.state == State::Playing => Some(Command::Pause),
            bus::Command::Stop => Some(Command::Stop),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_instances_never_publish_document_metadata_or_background_play() {
        let a = VideoSessionLink::browser();
        let b = VideoSessionLink::browser();
        let s = Snapshot {
            state: State::Paused,
            duration_ms: Some(1289),
            position_ms: 10,
            ..Default::default()
        };
        let background = a.state(&s, false);
        assert_ne!(background.metadata.track, b.state(&s, true).metadata.track);
        assert_eq!(background.metadata.title, "Browser video");
        assert!(background.metadata.artist.is_empty() && background.metadata.album.is_empty());
        assert_eq!(
            background.authorize(bus::Command::Play),
            Err(bus::Error::Unsupported)
        );
        let scene = VideoSessionLink::scene("/home/user/private/映画.avi").state(&s, true);
        assert_eq!(scene.metadata.title, "映画.avi");
        assert_eq!(scene.metadata.duration, Some(1_289_000));
        assert_eq!(scene.position, 10_000);
        for c in [
            bus::Command::Next,
            bus::Command::Previous,
            bus::Command::Seek(1),
            bus::Command::SetRate(2.),
            bus::Command::SetVolume(0.5),
        ] {
            assert_eq!(scene.authorize(c), Err(bus::Error::Unsupported));
        }
    }
}
