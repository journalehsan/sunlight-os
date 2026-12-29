use super::*;
use sunlight_media_session::{
    native::provider::{label, micros},
    Artwork, Capabilities,
    Command::*,
    LoopStatus, Metadata, PlaybackStatus, State,
};

impl MelodyMinaApp {
    pub(super) fn sync_session(&mut self) -> bool {
        let view = self.media.view();
        if !self.has_active_source || !view.controls().play_pause {
            if view.playback_state != PlaybackState::Loading || !self.has_active_source {
                self.session.close();
            }
            return false;
        }
        let live = self.media.snapshot();
        if live.state
            != match view.playback_state {
                PlaybackState::Playing => sunlight_media::PlaybackState::Playing,
                PlaybackState::Paused => sunlight_media::PlaybackState::Paused,
                PlaybackState::Ready => sunlight_media::PlaybackState::Ready,
                PlaybackState::Ended => sunlight_media::PlaybackState::Ended,
                _ => return false,
            }
        {
            return false;
        }
        let status = match view.playback_state {
            PlaybackState::Playing => PlaybackStatus::Playing,
            PlaybackState::Paused => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        };
        let state = State {
            status,
            position: micros(live.position.as_millis()),
            volume: live.volume as f64 / 100.,
            shuffle: self.shuffle,
            looping: match self.repeat_mode {
                RepeatMode::Off => LoopStatus::None,
                RepeatMode::One => LoopStatus::Track,
                RepeatMode::All => LoopStatus::Playlist,
            },
            metadata: Metadata {
                track: live.generation,
                duration: view.duration_ms.map(micros),
                title: label(self.track_title()),
                artist: label(&self.track_artist),
                album: label(&self.track_album),
                artwork: if self.artwork.is_some() {
                    Artwork::EmbeddedCover
                } else {
                    Artwork::Music
                },
            },
            can: Capabilities {
                control: true,
                play: true,
                pause: true,
                next: self.control_enabled(5)
                    && (!self.shuffle
                        || !self.shuffle_remaining.is_empty()
                        || (self.repeat_mode == RepeatMode::All && self.active_queue.len() > 1)),
                previous: self.control_enabled(3),
                seek: view.controls().seek,
                volume: true,
                shuffle: true,
                looping: true,
                rate: false,
            },
            ..State::default()
        };
        let command = self.session.sync(state, live.seek_epoch);
        if let Some(image) = &self.artwork {
            self.session.thumbnail(live.generation, || {
                sunlight_media_session::native::thumbnail::Thumbnail::sample(
                    image.width as usize,
                    image.height as usize,
                    |x, y| image.pixel(x as u32, y as u32),
                )
            });
        }
        match command {
            Some(Play) if !self.media.shows_pause() => self.activate_control(4),
            Some(Pause) if self.media.shows_pause() => self.activate_control(4),
            Some(Stop) => self.activate_control(2),
            Some(Next) => self.activate_control(5),
            Some(Previous) => self.activate_control(3),
            Some(SetPosition(_, us)) => self.media.seek_ms(us as u64 / 1000).is_ok(),
            Some(SetVolume(value)) => self
                .media
                .set_volume((value.min(1.) * 100. + 0.5) as u32)
                .is_ok(),
            Some(SetShuffle(on)) if on != self.shuffle => self.activate_control(7),
            Some(SetLoopStatus(mode)) => {
                self.repeat_mode = match mode {
                    LoopStatus::None => RepeatMode::Off,
                    LoopStatus::Track => RepeatMode::One,
                    LoopStatus::Playlist => RepeatMode::All,
                };
                true
            }
            _ => false,
        }
    }
}
