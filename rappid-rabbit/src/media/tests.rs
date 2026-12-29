use super::*;
use rappid_rabbit::{css::StyleContext, document_canvas::RABBIT_FONTS};
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

fn page(base: &str, html: &str) -> DocumentRenderState {
    let dom = golden_fish::parse_html(html).unwrap();
    let styles = StyleContext::build(&dom, &[]);
    DocumentRenderState::new(
        1,
        base.into(),
        dom,
        styles,
        sunlight_ui::Size::new(640, 640),
        &RABBIT_FONTS,
    )
}

#[test]
fn candidates_are_same_origin_http_and_capability_checked() {
    let base = ParsedUrl::parse("http://example.test:9000/pages/a").unwrap();
    for raw in [
        "file:///etc/passwd",
        "data:video/x-msvideo,abc",
        "//example.test/a",
        "https://example.test:9000/a",
        "//other.test:9000/a",
        "x\r\nInjected:1",
        "",
    ] {
        let dom =
            golden_fish::parse_html(&format!("<video src='{raw}'><source src='other'></video>"))
                .unwrap();
        assert!(candidate(&dom, dom.query_selector("video").unwrap().unwrap(), &base).is_none());
    }
    let dom=golden_fish::parse_html("<video><source type='video/mp4' src='bad'><source type='video/x-msvideo; codecs=h264' src='bad'><source type='video/x-msvideo' src='ok.avi'></video>").unwrap();
    assert_eq!(
        candidate(&dom, dom.query_selector("video").unwrap().unwrap(), &base)
            .unwrap()
            .path,
        "/pages/ok.avi"
    );
}

#[test]
fn deferred_video_cannot_autoplay_and_replacement_detaches_old_source() {
    let mut state = page(
        "http://127.0.0.1/",
        "<video autoplay controls preload=none src='a'></video>",
    );
    let mut v = Videos::default();
    let shield = FilterListManager::new();
    let stats = Arc::default();
    v.sync(&state, &shield, &stats);
    let id = *v.elements.keys().next().unwrap();
    assert!(!v.active());
    assert_eq!(v.elements[&id].player.snapshot().state, State::Idle);
    Arc::make_mut(&mut state.dom).set_attribute(id, "src", Some("file:///bad"));
    state.dom_revision += 1;
    v.sync(&state, &shield, &stats);
    assert!(v.elements[&id].pending.is_none());
    let parent = state.dom.parent(id).unwrap();
    Arc::make_mut(&mut state.dom)
        .remove_child(parent, id)
        .unwrap();
    state.dom_revision += 1;
    v.sync(&state, &shield, &stats);
    assert!(v.elements.is_empty());
}

#[test]
fn reload_cancels_inflight_range_and_discards_late_result() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut state = page(
        &format!("http://{}/", listener.local_addr().unwrap()),
        "<video controls src='slow'></video>",
    );
    let mut v = Videos::default();
    let shield = FilterListManager::new();
    let stats = Arc::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let server = thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        client.read(&mut buf).unwrap();
        client
            .write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 100\r\n\r\nx")
            .unwrap();
        tx.send(()).unwrap();
        thread::sleep(Duration::from_millis(80));
        let _ = client.write_all(&[0; 99]);
    });
    v.sync(&state, &shield, &stats);
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    let id = *v.elements.keys().next().unwrap();
    Arc::make_mut(&mut state.dom).set_attribute(id, "preload", Some("none"));
    state.document_id += 1;
    v.sync(&state, &shield, &stats);
    server.join().unwrap();
    assert!(!v.poll());
    assert_eq!(v.elements[&id].player.snapshot().state, State::Idle);
    assert!(!v.active());
}

#[test]
fn invalid_responses_do_not_become_video() {
    for headers in [
        "302 Found\r\nLocation: http://example.invalid/",
        "200 OK\r\nContent-Length: 1",
        "206 Partial Content\r\nContent-Length: 131073",
        "206 Partial Content\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/1\r\nContent-Type: video/mp4\r\nETag: \"x\"",
        "206 Partial Content\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/9000000\r\nContent-Type: video/x-msvideo\r\nETag: \"x\"",
    ]{
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();
        let document=format!("http://{}/",listener.local_addr().unwrap());
        let server=thread::spawn(move ||{
            let (mut client,_)=listener.accept().unwrap();
            let mut buf=[0;1024];
            client.read(&mut buf).unwrap();
            write!(client,"HTTP/1.1 {headers}\r\n\r\nx").unwrap();
        });
        let request=http::Request{url:ParsedUrl::parse(&document).unwrap(),document,shield:Arc::new(FilterListManager::new()),stats:Arc::default()};
        let mut owner=sunlight_media::generation::PlaybackGenerations::new();
        assert!(http::Cursor::open(request,&owner.begin()).is_err());
        server.join().unwrap();
    }
}

#[cfg(feature = "js-dom-fixture")]
#[test]
#[ignore = "requires the isolated gallery server on loopback port 8765"]
fn observations_from_live_http_playback_reach_only_the_owning_fixture() {
    use rappid_rabbit::dom_fixture::FixtureSession;
    let mut state = page(
        "http://127.0.0.1:8765/",
        include_str!("../../../tools/golden-fish-test/fixtures/media/gallery.html"),
    );
    let id = state.dom.get_element_by_id("first").unwrap();
    let mut session = FixtureSession::new(&state).unwrap();
    let mut videos = Videos::default();
    videos.sync(&state, &FilterListManager::new(), &Arc::default());
    session.evaluate(&mut state,r#"
        var movie=document.getElementById('first');
        var events='';
        movie.addEventListener('loadedmetadata',function(){events=events+'m';});
        movie.addEventListener('play',function(){events=events+'p';});
        movie.addEventListener('playing',function(){events=events+'g';});
        movie.addEventListener('timeupdate',function(){events=events+'t';});
        movie.addEventListener('pause',function(){events=events+'s';});
        if(movie.canPlayType('video/mp4')!=='' || movie.canPlayType('video/x-msvideo')!=='maybe')throw 'mime';
    "#,&RABBIT_FONTS).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    for expected in [State::Ready, State::Playing, State::Paused] {
        if expected != State::Ready {
            assert!(videos.click(Some(id)))
        }
        loop {
            assert!(Instant::now() < deadline);
            videos.poll_fixture(&mut state, &mut session).unwrap();
            let s = videos.elements[&id].player.snapshot();
            if s.state == expected && (expected != State::Playing || s.position_ms >= 300) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    session
        .evaluate(
            &mut state,
            r#"
        if(!movie.paused || movie.ended || movie.duration!==15 || movie.videoWidth!==320 ||
           movie.videoHeight!==180 || movie.currentTime<=0 || events!=='mpgts') throw events;
    "#,
            &RABBIT_FONTS,
        )
        .unwrap();
    let stale = videos.elements[&id].observation(&state, id);
    state.dom_revision += 1;
    assert!(session
        .media_event(
            &mut state,
            stale,
            rappid_rabbit::dom_fixture::MediaEvent::Ended,
            &RABBIT_FONTS
        )
        .is_err());
    state.document_id += 1;
    assert!(session
        .evaluate(&mut state, "throw 'wrong owner'", &RABBIT_FONTS)
        .is_err());
}

#[test]
#[ignore = "requires the isolated gallery server on loopback port 8765"]
fn active_and_paused_pictures_settle_after_removal_reload_and_drop() {
    let mut state = page(
        "http://127.0.0.1:8765/",
        include_str!("../../../tools/golden-fish-test/fixtures/media/gallery.html"),
    );
    let first = state.dom.get_element_by_id("first").unwrap();
    let blue = state.dom.get_element_by_id("blue").unwrap();
    let mut videos = Videos::default();
    let shield = FilterListManager::new();
    let stats = Arc::default();
    let wait = |v: &mut Videos, node, expected| {
        let deadline = Instant::now() + Duration::from_secs(4);
        while v.elements[&node].player.snapshot().state != expected {
            assert!(Instant::now() < deadline);
            v.poll();
            thread::sleep(Duration::from_millis(5));
        }
    };
    let weak = |v: &Videos, node| {
        Arc::downgrade(
            v.elements[&node]
                .player
                .snapshot()
                .picture
                .as_ref()
                .unwrap(),
        )
    };
    for _ in 0..3 {
        videos.sync(&state, &shield, &stats);
        for id in [first, blue] {
            wait(&mut videos, id, State::Ready);
            assert!(videos.click(Some(id)));
            wait(&mut videos, id, State::Playing);
        }
        assert!(videos.click(Some(first)));
        wait(&mut videos, first, State::Paused);
        let a = weak(&videos, first);
        let b = weak(&videos, blue);
        assert_eq!(
            videos.elements[&blue].player.snapshot().state,
            State::Playing
        );
        state.document_id += 1;
        videos.sync(&state, &shield, &stats);
        assert!(a.upgrade().is_none() && b.upgrade().is_none());
    }
    wait(&mut videos, blue, State::Ready);
    videos.click(Some(blue));
    wait(&mut videos, blue, State::Playing);
    let b = weak(&videos, blue);
    let parent = state.dom.parent(blue).unwrap();
    Arc::make_mut(&mut state.dom)
        .remove_child(parent, blue)
        .unwrap();
    state.dom_revision += 1;
    videos.sync(&state, &shield, &stats);
    assert!(b.upgrade().is_none());
    wait(&mut videos, first, State::Ready);
    let a = weak(&videos, first);
    Arc::make_mut(&mut state.dom).set_attribute(first, "src", Some("invalid.avi"));
    state.dom_revision += 1;
    videos.sync(&state, &shield, &stats);
    wait(&mut videos, first, State::Error);
    assert!(a.upgrade().is_none());
    drop(videos);
    assert_eq!(Arc::strong_count(&stats), 1);
}
