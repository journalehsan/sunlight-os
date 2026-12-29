use super::*;

#[test]
fn files_document_is_one_bounded_absolute_argument() {
    let path = "/home/user/Videos/First Light.AVI";
    assert_eq!(
        document(&["scene", "--sunlight-launch=123", path]).as_deref(),
        Some(path)
    );
    for args in [
        vec!["scene"],
        vec!["scene", "relative.avi"],
        vec!["scene", path, path],
        vec!["scene", "/bad\0name"],
        vec!["scene", "--sunlight-launch=123"],
    ] {
        assert_eq!(document(&args), None);
    }
    assert!(document(&["scene", &"/".repeat(sunlight_libc::MAX_PATH)]).is_none());
}

#[test]
fn dialog_filter_matches_shared_resolver() {
    let request = video_request(None);
    let selectable = |name: &str| {
        let mime = sunlight_libc::sun_open::mime_from_path(name.as_bytes());
        request
            .allowed_mime_types
            .iter()
            .any(|m| m.as_bytes() == mime)
            && name.rsplit_once('.').is_some_and(|(_, ext)| {
                request
                    .allowed_extensions
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(ext))
            })
    };
    assert!(selectable("sunlight-scene-sample.avi"));
    assert!(selectable("First Light.AVI"));
    assert!(!selectable("First Light.mp4"));
    assert!(!selectable("video.avi.wav"));
}

use std::time::{Duration, Instant};

fn fixture() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../assets/video/sunlight-scene-sample.avi")
        .canonicalize()
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}
fn until(app: &mut SceneApp, state: State) {
    let start = Instant::now();
    while app.state() != state {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            app.state()
        );
        app.update(Event::Tick);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn controls_replace_stop_replay_and_close() {
    let mut app = SceneApp::new();
    app.update(Event::Key(' '));
    assert_eq!(app.state(), State::Idle);
    app.start(fixture());
    until(&mut app, State::Playing);
    let play = Event::Click { x: 30, y: 500 };
    app.update(play);
    until(&mut app, State::Paused);
    app.update(Event::Key(' '));
    until(&mut app, State::Playing);
    app.update(Event::Click { x: 104, y: 500 });
    until(&mut app, State::Ready);
    assert_eq!(app.transport.snapshot().position_ms, 0);
    app.update(play);
    until(&mut app, State::Playing);
    for invalid in [
        "/nonexistent/missing.avi",
        "Cargo.toml",
        "../assets/video/First Light.mp4",
    ] {
        app.start(invalid.into());
        until(&mut app, State::Error);
        assert!(app.transport.snapshot().picture.is_none());
        assert!(app.transport.snapshot().error.is_some());
    }
    app.start(fixture());
    until(&mut app, State::Playing);
    app.close_requested();
    assert_eq!(app.state(), State::Idle);
}

#[test]
fn canvas_fits_both_themes() {
    let mut app = SceneApp::new();
    app.start(fixture());
    until(&mut app, State::Playing);
    for theme in [Theme::sunlight_light(), Theme::sunlight_dark()] {
        for (w, h, bar) in [(320, 336, 30), (256, 228, 20)] {
            let mut pixels = vec![0; (w * h) as usize];
            app.view(&mut Canvas::new(&mut pixels, w, w, h), &theme);
            let black = Color::rgb(0, 0, 0).0;
            let row = w as usize;
            let end = bar + row * 9 / 16;
            assert!(pixels[..bar * row].iter().all(|p| *p == black));
            assert!(pixels[end * row..(end + bar) * row]
                .iter()
                .all(|p| *p == black));
            assert!(pixels[bar * row..end * row].iter().any(|p| *p != black));
            assert!(app.open_button().rect.right() <= w as i32);
        }
    }
}

#[test]
#[ignore = "uses local derivatives and wall clock"]
fn timed_first_light() {
    let dir = std::path::PathBuf::from(std::env::var_os("SUNSCENE_SAMPLES").unwrap());
    let mut app = SceneApp::new();
    let mut pixels = vec![0; (WIN_W * WIN_H) as usize];
    let mut canvas = Canvas::new(&mut pixels, WIN_W, WIN_W, WIN_H);
    let theme = Theme::sunlight_dark();
    app.start(dir.join("First Light.avi").to_str().unwrap().into());
    until(&mut app, State::Ready);
    let start = Instant::now();
    let mut painted = 0;
    let mut last = 0;
    loop {
        let s = app.transport.snapshot();
        if last != s.video_counts.published {
            last = s.video_counts.published;
            app.view(&mut canvas, &theme);
            painted += 1;
        }
        if app.state() == State::Ended {
            break;
        }
        std::thread::sleep(Duration::from_millis(app.poll_timeout_ms()));
        app.update(Event::Tick);
        assert!(start.elapsed().as_secs() < 30);
    }
    let counts = app.transport.snapshot().video_counts;
    println!("elapsed={:?} painted={painted} {counts:?}", start.elapsed());
    assert_eq!(counts.decoded, 360);
    assert_eq!(counts.published + counts.dropped, 360);
    assert_eq!(counts.published, painted);
    app.update(Event::Key(' '));
    until(&mut app, State::Playing);
    app.start(dir.join("Blue World.avi").to_str().unwrap().into());
    until(&mut app, State::Playing);
    app.update(Event::Key('s'));
    until(&mut app, State::Ready);
}

#[test]
fn repeated_replacement_and_close() {
    let mut app = SceneApp::new();
    for cycle in 0..20 {
        app.start(fixture());
        until(&mut app, State::Playing);
        let old = std::sync::Arc::downgrade(app.transport.snapshot().picture.as_ref().unwrap());
        for _ in 0..8 {
            app.update(Event::Key(' '));
        }
        app.start("Cargo.toml".into());
        app.start(fixture());
        until(&mut app, State::Playing);
        assert!(old.upgrade().is_none());
        if cycle % 2 == 0 {
            app.update(Event::Key(' '));
            until(&mut app, State::Paused);
        }
        let current = std::sync::Arc::downgrade(app.transport.snapshot().picture.as_ref().unwrap());
        app.close_requested();
        assert!(current.upgrade().is_none());
        assert_eq!(app.state(), State::Idle);
    }
}

#[test]
#[ignore = "isolated Linux process resource census"]
fn settled_resources() {
    fn census() -> (usize, usize, u64) {
        let private = std::fs::read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("Private_Clean:") || l.starts_with("Private_Dirty:"))
            .map(|l| l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap())
            .sum();
        (
            std::fs::read_dir("/proc/self/task").unwrap().count(),
            std::fs::read_dir("/proc/self/fd").unwrap().count(),
            private,
        )
    }
    let mut app = SceneApp::new();
    let idle = census();
    println!("tasks, descriptors, private KiB at idle {idle:?}");
    for i in 0..20 {
        app.start(fixture());
        until(&mut app, State::Playing);
        app.start(fixture());
        until(&mut app, State::Playing);
        if i % 2 == 0 {
            app.update(Event::Key('s'));
            until(&mut app, State::Ready);
            app.update(Event::Key(' '));
            until(&mut app, State::Playing);
        } else {
            app.update(Event::Key(' '));
            until(&mut app, State::Paused);
        }
        let live = census();
        assert_eq!((live.0, live.1), (idle.0 + 1, idle.1 + 1));
        app.close_requested();
        std::thread::sleep(Duration::from_millis(10));
        let closed = census();
        println!("{i} live {live:?} closed {closed:?}");
        assert_eq!((closed.0, closed.1), (idle.0, idle.1));
    }
}
