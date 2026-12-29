#![cfg(target_os = "linux")]
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use sunlight_media::{output::AudioSink, source::SourceError, MediaError};
use sunlight_ui::{Canvas, Event, Rect, Theme};
use sunlight_ui_media::*;
use Command::*;

const AVI: &str = "../assets/video/sunlight-scene-sample.avi";
fn video() -> Source {
    Source::video(|_| LocalFile::open(AVI))
}
fn until(c: &mut Controller, condition: impl Fn(&Snapshot) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(9);
    loop {
        c.poll();
        let s = c.snapshot();
        if condition(s) {
            return;
        }
        assert!(
            Instant::now() < deadline && s.state != State::Error,
            "{:?} {:?} {}",
            s.state,
            s.error,
            s.position_ms
        );
        thread::sleep(Duration::from_millis(2))
    }
}
fn state(c: &mut Controller, target: State) {
    until(c, |s| s.state == target)
}
fn ready() -> Controller {
    let mut c = Controller::default();
    c.load(video()).unwrap();
    state(&mut c, State::Ready);
    c
}

#[test]
fn empty_error_and_recovery() {
    let mut c = Controller::default();
    assert_eq!(c.snapshot().state, State::Idle);
    assert_eq!(c.command(Play), Err(Rejected::InvalidState));
    assert!(!c.poll());
    c.load(Source::video(|_| LocalFile::open("missing-file")))
        .unwrap();
    assert_eq!(c.snapshot().state, State::Loading);
    state(&mut c, State::Error);
    assert!(c.snapshot().error.is_some());
    c.load(video()).unwrap();
    state(&mut c, State::Ready);
    assert_eq!(
        c.snapshot().picture.as_ref().unwrap().dimensions(),
        (320, 180)
    );
    assert_eq!(c.command(Seek(1)), Err(Rejected::Unsupported));
    assert_eq!(c.command(Mute(true)), Err(Rejected::Unsupported));
    assert_eq!(c.command(Volume(10)), Err(Rejected::Unsupported));
}
#[test]
fn independent_transport_pause_stop_eof_and_replay() {
    let mut a = ready();
    let b = ready();
    for _ in 0..5 {
        a.command(Play).unwrap();
        a.command(Pause).unwrap()
    }
    state(&mut a, State::Paused);
    let pos = a.snapshot().position_ms;
    thread::sleep(Duration::from_millis(70));
    a.poll();
    assert_eq!(a.snapshot().position_ms, pos);
    a.command(Play).unwrap();
    until(&mut a, |s| s.position_ms > 0);
    assert_eq!(b.snapshot().state, State::Ready);
    a.command(Stop).unwrap();
    state(&mut a, State::Ready);
    assert_eq!(a.snapshot().position_ms, 0);
    a.command(Play).unwrap();
    state(&mut a, State::Ended);
    assert_eq!(a.snapshot().position_ms, 5000);
    a.command(Play).unwrap();
    state(&mut a, State::Playing);
    assert!(a.snapshot().position_ms < 500);
    a.command(Pause).unwrap();
    state(&mut a, State::Paused);
    let picture = Arc::downgrade(a.snapshot().picture.as_ref().unwrap());
    a.close();
    a.close();
    assert!(picture.upgrade().is_none());
}
#[test]
fn cancellation_during_open_and_replacement() {
    for replace in [false, true] {
        let mut c = ready();
        c.command(Play).unwrap();
        state(&mut c, State::Playing);
        let (tx, rx) = std::sync::mpsc::channel();
        c.load(Source::video(move |g| {
            tx.send(()).unwrap();
            let start = Instant::now();
            while !g.is_cancelled() && start.elapsed() < Duration::from_secs(2) {
                thread::sleep(Duration::from_millis(1))
            }
            Err::<LocalFile, _>(SourceError::InvalidRead)
        }))
        .unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(c.snapshot().picture.is_none());
        let start = Instant::now();
        if replace {
            c.load(video()).unwrap();
            state(&mut c, State::Ready);
            assert!(c.snapshot().error.is_none())
        }
        c.close();
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(!c.poll())
    }
}
#[test]
fn custom_view_clips_scales_and_never_plays_on_show() {
    let c = ready();
    let mut pixels = [0; 10000];
    let mut view = MediaView::default();
    for (fit, count) in [
        (Fit::Contain, 5600),
        (Fit::Cover, 10000),
        (Fit::Stretch, 10000),
    ] {
        view.fit = fit;
        pixels.fill(0);
        let r = Rect::new(0, 0, 100, 100);
        view.draw(
            &mut Canvas::new(&mut pixels, 100, 100, 100),
            r,
            r,
            c.snapshot(),
            None,
        );
        assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), count);
    }
    pixels.fill(0);
    let clip = Rect::new(4, 8, 20, 20);
    view.hidden = true;
    view.draw(
        &mut Canvas::new(&mut pixels, 100, 100, 100),
        clip,
        clip,
        c.snapshot(),
        None,
    );
    assert!(pixels.iter().all(|&p| p == 0));
    view.hidden = false;
    view.draw(
        &mut Canvas::new(&mut pixels, 100, 100, 100),
        Rect::new(-8, -8, 60, 60),
        clip,
        &Snapshot::default(),
        c.snapshot().picture.as_deref(),
    );
    assert_eq!(pixels.iter().filter(|&&p| p != 0).count(), 400);
    assert_eq!(c.snapshot().state, State::Ready);
}
#[test]
fn controls_and_host_owned_fullscreen() {
    let mut c = ready();
    let mut player = MediaPlayer::default();
    let r = Rect::new(0, 0, 320, 128);
    for theme in [Theme::sunlight_light(), Theme::sunlight_dark()] {
        let mut pixels = vec![0; 320 * 128];
        player.draw(
            &mut Canvas::new(&mut pixels, 320, 320, 128),
            r,
            &theme,
            c.snapshot(),
        );
        assert!(pixels.contains(&theme.accent.0));
    }
    assert_eq!(
        player.update(Event::Key('f'), r, &mut c),
        Ok(Response::Ignored)
    );
    player.fullscreen = Some(false);
    assert_eq!(
        player.update(Event::Key('f'), r, &mut c),
        Ok(Response::Fullscreen(true))
    );
    player.fullscreen = Some(true);
    assert_eq!(
        player.update(Event::Key('\u{1b}'), r, &mut c),
        Ok(Response::Fullscreen(false))
    );
    player.update(Event::click(28, 108), r, &mut c).unwrap();
    state(&mut c, State::Playing);
    player.update(Event::Key(' '), r, &mut c).unwrap();
    state(&mut c, State::Paused);
}

struct Capture {
    frames: u64,
    volume: Arc<AtomicU8>,
}
impl AudioSink for Capture {
    fn write(&mut self, b: &[u8]) -> Result<u64, MediaError> {
        assert!(b.len() <= 4096);
        thread::sleep(Duration::from_millis(1));
        self.frames += b.len() as u64 / 4;
        Ok(self.frames)
    }
    fn position_frames(&mut self) -> Result<u64, MediaError> {
        Ok(self.frames)
    }
    fn drain(&mut self) -> Result<u64, MediaError> {
        Ok(self.frames)
    }
    fn flush(&mut self) -> Result<(), MediaError> {
        Ok(())
    }
    fn set_position_frames(&mut self, f: u64) {
        self.frames = f
    }
    fn set_volume(&mut self, v: u8) {
        self.volume.store(v, Ordering::SeqCst)
    }
}
#[test]
fn replace_playing_video_with_streaming_wav_seek_gain_and_end() {
    let mut c = ready();
    c.command(Play).unwrap();
    state(&mut c, State::Playing);
    let gain = Arc::new(AtomicU8::new(0));
    let volume = gain.clone();
    c.load(Source::wav(move || {
        Ok((
            LocalFile::open("../assets/sounds/melody-mina-sample-48k-stereo.wav").unwrap(),
            Capture {
                frames: 0,
                volume: volume.clone(),
            },
        ))
    }))
    .unwrap();
    state(&mut c, State::Ready);
    assert!(c.snapshot().picture.is_none() && c.snapshot().seekable());
    assert_eq!(c.snapshot().duration_ms, Some(6000));
    let mut player = MediaPlayer::default();
    let r = Rect::new(0, 0, 400, 128);
    player.update(Event::click(200, 70), r, &mut c).unwrap();
    until(&mut c, |s| s.seek_epoch == 1);
    assert!(c.snapshot().position_ms.abs_diff(3000) < 30);
    player
        .update(
            Event::key_press(0x4d, true, false, false, false, false),
            r,
            &mut c,
        )
        .unwrap();
    until(&mut c, |s| s.seek_epoch == 2);
    assert!(c.snapshot().position_ms > 3030);
    c.command(Volume(37)).unwrap();
    c.command(Mute(true)).unwrap();
    until(&mut c, |s| s.muted);
    assert_eq!(gain.load(Ordering::SeqCst), 0);
    player.update(Event::Key('m'), r, &mut c).unwrap();
    until(&mut c, |s| !s.muted);
    assert_eq!(gain.load(Ordering::SeqCst), 37);
    c.command(Play).unwrap();
    state(&mut c, State::Playing);
    c.command(Pause).unwrap();
    state(&mut c, State::Paused);
    c.command(Play).unwrap();
    state(&mut c, State::Ended);
    assert_eq!(c.snapshot().position_ms, 6000);
    c.command(Play).unwrap();
    state(&mut c, State::Playing);
    c.command(Stop).unwrap();
    state(&mut c, State::Ready);
    assert_eq!(c.snapshot().position_ms, 0);
    c.close();
    assert_eq!(Arc::strong_count(&gain), 1);
}

#[test]
#[ignore = "requires qualified SUNSCENE-01B derivatives in target"]
fn qualified_pair_to_eof() {
    let mut pair = [Controller::default(), Controller::default()];
    for (c, name) in pair.iter_mut().zip(["First Light", "Blue World"]) {
        c.load(Source::video(move |_| {
            LocalFile::open(format!("../target/sunscene-01b/{name}.avi"))
        }))
        .unwrap();
        state(c, State::Ready);
        assert_eq!(c.snapshot().duration_ms, Some(15000));
        c.command(Play).unwrap();
    }
    let start = Instant::now();
    let mut draws = [0, 0];
    let mut pixels = vec![0; 320 * 180];
    let rect = Rect::new(0, 0, 320, 180);
    loop {
        for (i, c) in pair.iter_mut().enumerate() {
            if c.poll() {
                let s = c.snapshot();
                assert_eq!(s.error, None);
                MediaView::default().draw(
                    &mut Canvas::new(&mut pixels, 320, 320, 180),
                    rect,
                    rect,
                    s,
                    None,
                );
                draws[i] += 1;
            }
        }
        if pair.iter().all(|c| c.snapshot().state == State::Ended) {
            break;
        }
        assert!(start.elapsed().as_secs() < 25);
        thread::sleep(Duration::from_millis(5))
    }
    for c in &pair {
        assert_eq!(c.snapshot().position_ms, 15000)
    }
    assert!(draws.iter().all(|&n| n > 100));
    println!("elapsed={:?} changed snapshots={draws:?}", start.elapsed());
}

/// Block the next actual compressed input read after the first frame.
/// A cancelled source must never publish its late result or keep the FD.
#[test]
fn cancel_during_frame_read_is_terminal_until_join() {
    use std::sync::atomic::AtomicBool;
    use sunlight_media::{generation::Generation, source::MediaSource};
    struct Input {
        file: LocalFile,
        generation: Generation,
        armed: Arc<AtomicBool>,
        started: std::sync::mpsc::Sender<()>,
    }
    impl MediaSource for Input {
        fn length(&self) -> Option<u64> {
            self.file.length()
        }
        fn position(&self) -> u64 {
            self.file.position()
        }
        fn is_seekable(&self) -> bool {
            true
        }
        fn seek_absolute(&mut self, p: u64) -> Result<(), SourceError> {
            self.file.seek_absolute(p)
        }
        fn read(&mut self, data: &mut [u8]) -> Result<usize, SourceError> {
            if self.armed.swap(false, Ordering::SeqCst) {
                self.started.send(()).unwrap();
                let start = Instant::now();
                while !self.generation.is_cancelled() && start.elapsed() < Duration::from_secs(3) {
                    thread::sleep(Duration::from_millis(1))
                }
            }
            self.file.read(data)
        }
    }
    let (started, rx) = std::sync::mpsc::channel();
    let armed = Arc::new(AtomicBool::new(false));
    let flag = armed.clone();
    let mut c = Controller::default();
    c.load(Source::video(move |g| {
        Ok(Input {
            file: LocalFile::open(AVI)?,
            generation: g.clone(),
            armed: flag.clone(),
            started: started.clone(),
        })
    }))
    .unwrap();
    state(&mut c, State::Ready);
    armed.store(true, Ordering::SeqCst);
    c.command(Play).unwrap();
    rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let start = Instant::now();
    c.cancel();
    assert_eq!(c.snapshot().state, State::Idle);
    assert_eq!(c.load(video()), Err(Rejected::InvalidState));
    assert!(!c.poll());
    c.close();
    assert_eq!(Arc::strong_count(&armed), 1);
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn keyboard_focus_and_unknown_duration() {
    let mut c = ready();
    let mut p = MediaPlayer::default();
    let r = Rect::new(0, 0, 320, 120);
    assert_eq!(
        p.update(
            Event::key_press(0x0f, true, false, false, false, false),
            r,
            &mut c
        ),
        Ok(Response::Changed)
    );
    p.update(Event::Key('\n'), r, &mut c).unwrap();
    assert_eq!(c.snapshot().state, State::Ready);
    let s = Snapshot {
        state: State::Ready,
        duration_ms: None,
        ..Snapshot::default()
    };
    assert!(!s.seekable());
    let mut pixels = vec![0; 320 * 120];
    p.draw(
        &mut Canvas::new(&mut pixels, 320, 320, 120),
        r,
        &Theme::sunlight_light(),
        &s,
    );
    p.view.hidden = true;
    assert_eq!(p.update(Event::Key(' '), r, &mut c), Ok(Response::Ignored));
}
