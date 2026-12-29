//! Hosted adapter for the native-rate subset. Pacing and position belong
//! to the supplied sink. No timer or silent fallback.
use super::*;
use sunlight_media::{
    decoder::{AudioDecoder, WavDecoder, WavSource},
    output::{AudioSink, PcmPacketizer, PERIOD_FRAMES},
    MediaError, MediaTime,
};

struct Wav<D: WavSource, O> {
    decoder: WavDecoder<D>,
    sink: O,
    pcm: PcmPacketizer,
}
fn message(e: MediaError) -> &'static str {
    e.user_message()
}
impl Source {
    /// Supply an authorized WAV cursor and a backpressured 48 kHz stereo sink.
    /// The factory executes on the controller worker.
    pub fn wav<D: WavSource + 'static, O: AudioSink + 'static>(
        open: impl Fn() -> Result<(D, O), MediaError> + Send + 'static,
    ) -> Self {
        Self(Box::new(move |_, s| {
            let (input, mut sink) = open().map_err(message)?;
            let decoder = WavDecoder::open(input).map_err(message)?;
            let info = decoder.stream_info();
            if info.sample_rate_hz != 48000 || info.channels != 2 {
                return Err("Requires 48 kHz stereo WAV");
            }
            sink.set_volume(100);
            s.volume = 100;
            s.audio = Some(info);
            s.duration_ms = info.duration.map(|t| t.as_millis());
            s.state = State::Ready;
            Ok(Box::new(Wav {
                decoder,
                sink,
                pcm: PcmPacketizer::new(),
            }))
        }))
    }
}
impl<D: WavSource, O: AudioSink> Wav<D, O> {
    fn reset(&mut self, ms: u64, s: &mut Snapshot) -> ResultOf<()> {
        self.sink.flush().map_err(message)?;
        self.pcm.clear();
        let t = self
            .decoder
            .seek(MediaTime::from_millis(ms))
            .map_err(message)?;
        self.sink.set_position_frames(t.frames_at(48000));
        s.position_ms = t.as_millis();
        Ok(())
    }
}
impl<D: WavSource, O: AudioSink> Playback for Wav<D, O> {
    fn command(&mut self, c: Command, s: &mut Snapshot) -> ResultOf<()> {
        match c {
            Command::Play => {
                if s.state == State::Ended {
                    self.reset(0, s)?
                }
                s.state = State::Playing
            }
            Command::Pause if s.state == State::Playing => {
                let frames = self.sink.position_frames().map_err(message)?;
                self.reset(frames / 48, s)?;
                s.state = State::Paused;
            }
            Command::Pause => {}
            Command::Seek(t) => {
                self.reset(t, s)?;
                s.seek_epoch += 1;
                if s.state != State::Playing {
                    s.state = State::Paused
                }
            }
            Command::Stop => {
                self.reset(0, s)?;
                s.state = State::Ready
            }
            Command::Volume(v) => s.volume = v,
            Command::Mute(m) => s.muted = m,
        }
        self.sink.set_volume(if s.muted { 0 } else { s.volume });
        Ok(())
    }
    fn advance(&mut self, s: &mut Snapshot) -> ResultOf<Option<u64>> {
        if s.state != State::Playing {
            return Ok(None);
        }
        let mut buf = [0; PERIOD_FRAMES * 2];
        let chunk = self.decoder.decode(&mut buf).map_err(message)?;
        for pair in buf[..chunk.frames * 2].chunks_exact(2) {
            if let Some(frames) = self
                .pcm
                .push([pair[0], pair[1]], &mut self.sink)
                .map_err(message)?
            {
                s.position_ms = frames / 48
            }
        }
        if chunk.end_of_stream {
            self.pcm.finish(&mut self.sink).map_err(message)?;
            s.position_ms = self.sink.drain().map_err(message)? / 48;
            s.state = State::Ended;
            return Ok(None);
        }
        Ok(Some(0))
    }
}
