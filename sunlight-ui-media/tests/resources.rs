//! Run each ignored case separately with --nocapture --test-threads=1.
#![cfg(target_os = "linux")]
use std::{
    fs,
    mem::size_of,
    thread,
    time::{Duration, Instant},
};
use sunlight_media::video_session::VideoSession;
use sunlight_ui_media::*;
const AVI: &str = "../assets/video/sunlight-scene-sample.avi";
fn ticks() -> u64 {
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    stat.rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(|s| s.parse::<u64>().unwrap())
        .sum()
}
#[derive(Default, Debug)]
struct Sample {
    private_kib: u64,
    rss_kib: u64,
    fds: usize,
    tasks: usize,
}
impl Sample {
    fn observe(&mut self) {
        let stat = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
        let value = |key: &str| {
            stat.lines()
                .find(|l| l.starts_with(key))
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        self.private_kib = self
            .private_kib
            .max(value("Private_Clean:") + value("Private_Dirty:"));
        self.rss_kib = self.rss_kib.max(value("Rss:"));
        self.fds = self.fds.max(fs::read_dir("/proc/self/fd").unwrap().count());
        self.tasks = self
            .tasks
            .max(fs::read_dir("/proc/self/task").unwrap().count());
    }
}
fn measure(direct: bool) {
    let view = MediaView::default();
    let mut surface = vec![0xff000000; 320 * 180];
    let rect = sunlight_ui::Rect::new(0, 0, 320, 180);
    let mut max_paint = 0;
    println!(
        "controller={} view={} player={} snapshot={} direct={}",
        size_of::<Controller>(),
        size_of::<MediaView>(),
        size_of::<MediaPlayer>(),
        size_of::<Snapshot>(),
        size_of::<VideoSession<LocalFile>>()
    );
    let mut idle = Sample::default();
    idle.observe();
    let mut c = Controller::default();
    let start = Instant::now();
    let now = || start.elapsed().as_nanos() as u64;
    let mut v = if direct {
        Some(VideoSession::open(|_| LocalFile::open(AVI), now).unwrap())
    } else {
        c.load(Source::video(|_| LocalFile::open(AVI))).unwrap();
        while !c.poll() {
            assert!(start.elapsed().as_secs() < 5);
            thread::sleep(Duration::from_millis(2))
        }
        assert_eq!(c.snapshot().state, State::Ready);
        c.command(Command::Play).unwrap();
        None
    };
    let mut peak = Sample::default();
    let mut max_poll = 0;
    let mut play_ticks = ticks();
    let mut paused = false;
    let mut updates = 0;
    let mut painted = None;
    loop {
        let (ms, ended) = if let Some(v) = &mut v {
            if v.advance(now).unwrap() {
                updates += 1
            }
            (
                v.position_ms(),
                v.state() == sunlight_media::video_clock::State::Ended,
            )
        } else {
            let t = Instant::now();
            if c.poll() {
                updates += 1
            }
            max_poll = max_poll.max(t.elapsed().as_micros());
            (c.snapshot().position_ms, c.snapshot().state == State::Ended)
        };
        if painted != Some(ms) && !ended {
            let t = Instant::now();
            let mut canvas = sunlight_ui::Canvas::new(&mut surface, 320, 320, 180);
            if let Some(v) = &v {
                view.draw_frame(&mut canvas, rect, rect, v.frame());
            } else {
                view.draw(&mut canvas, rect, rect, c.snapshot(), None);
            }
            std::hint::black_box(&surface);
            max_paint = max_paint.max(t.elapsed().as_micros());
            painted = Some(ms);
        }
        if ms >= 1000 && !paused {
            if let Some(v) = &mut v {
                v.pause(now()).unwrap()
            } else {
                c.command(Command::Pause).unwrap();
                while c.snapshot().state != State::Paused {
                    assert!(start.elapsed().as_secs() < 5);
                    c.poll();
                    thread::sleep(Duration::from_millis(2))
                }
            }
            let t = ticks();
            thread::sleep(Duration::from_secs(2));
            let delta = ticks() - t;
            println!("pause_ticks={delta}");
            play_ticks += delta;
            paused = true;
            if let Some(v) = &mut v {
                v.resume(now()).unwrap()
            } else {
                c.command(Command::Play).unwrap()
            }
        }
        peak.observe();
        if ended {
            assert_eq!(ms, 5000);
            break;
        }
        assert!(start.elapsed().as_secs() < 10);
        thread::sleep(Duration::from_millis(10))
    }
    println!(
        "elapsed_ms={} play_ticks={} max_poll_us={max_poll} max_paint_us={max_paint} updates={updates}",
        start.elapsed().as_millis(),
        ticks() - play_ticks
    );
    drop(v);
    c.close();
    thread::sleep(Duration::from_millis(100));
    let mut closed = Sample::default();
    closed.observe();
    println!("idle={idle:?} peak={peak:?} closed={closed:?}");
    assert_eq!((closed.tasks, closed.fds), (idle.tasks, idle.fds));
}
#[test]
#[ignore = "isolated process measurement"]
fn direct() {
    measure(true)
}
#[test]
#[ignore = "isolated process measurement"]
fn controller() {
    measure(false)
}
