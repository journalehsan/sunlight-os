extern crate std;
use super::*;
use std::{cell::RefCell, println, time::Instant};
use sunlight_ipc::{
    account_session::SessionRef,
    bus_peer::{self as auth, Peer},
};

struct Link<'a>(&'a RefCell<Registry>, Peer);
impl Transport for Link<'_> {
    fn call(&mut self, m: IpcMsg) -> Result<IpcMsg> {
        Ok(self.0.borrow_mut().handle(self.1, m))
    }
}
fn peer(pid: u64, role: u64) -> Peer {
    Peer {
        pid,
        role,
        generation: 1,
        session: SessionRef { id: 2, epoch: 1 },
    }
}
fn state() -> State {
    State {
        kind: Kind::Browser,
        metadata: Metadata {
            track: 8,
            title: Text::try_from("日本語").unwrap(),
            artist: Text::try_from("Å").unwrap(),
            album: Text::try_from("گل").unwrap(),
            artwork: Artwork::Film,
            duration: Some(1000),
        },
        can: Capabilities {
            control: true,
            play: true,
            pause: true,
            seek: true,
            volume: true,
            rate: true,
            shuffle: true,
            looping: true,
            ..Default::default()
        },
        minimum_rate: -2.,
        maximum_rate: 2.,
        ..Default::default()
    }
}
#[test]
fn shared_probe_and_settlement() {
    let b = RefCell::new(Registry::new(5));
    let now = Instant::now();
    let mut totals = [0; 3];
    for pid in 1..=1000 {
        let mut c = Client(Link(&b, peer(pid, auth::APPLICATION)));
        let times = probe::exercise(&mut c, || now.elapsed().as_nanos() as u64).unwrap();
        for (x, y) in totals.iter_mut().zip(times) {
            *x += y
        }
        b.borrow_mut().retain(|_| false);
    }
    println!(
        "1000 iterations totals ns {:?}, registry bytes {}",
        totals,
        core::mem::size_of::<Registry>()
    );
}
#[test]
fn identity_isolation_and_exit() {
    let b = RefCell::new(Registry::new(1));
    let app = peer(10, auth::APPLICATION);
    let shell = peer(11, auth::SHELL);
    let mut a = Client(Link(&b, app));
    let mut c = Client(Link(&b, shell));
    c.subscribe().unwrap();
    let h = a.register(&state()).unwrap();
    assert_eq!(c.subscribe(), Ok(Change::Event(h, REGISTERED)));
    let snapshot = c.snapshot(h).unwrap();
    assert_eq!(snapshot.owner.pid, 10);
    assert_eq!(snapshot.state, state());
    assert_eq!(c.update(h, &state(), false), Err(Error::Denied));
    assert_eq!(c.unregister(h.id), Err(Error::Denied));
    assert_eq!(c.take(h.id), Err(Error::Denied));
    for foreign in [
        Peer {
            session: SessionRef { id: 3, epoch: 1 },
            ..shell
        },
        Peer {
            session: SessionRef { id: 2, epoch: 2 },
            ..shell
        },
        Peer {
            generation: 2,
            ..app
        },
        peer(22, auth::APPLICATION),
    ] {
        let mut other = Client(Link(&b, foreign));
        assert_eq!(other.enumerate(0), Ok(None));
        assert_eq!(other.snapshot(h), Err(Error::Missing));
        assert_eq!(other.send(h.id, Command::Play), Err(Error::Missing));
        other.subscribe().unwrap();
    }
    c.send(h.id, Command::Play).unwrap();
    assert_eq!(c.send(h.id, Command::Stop), Err(Error::Busy));
    assert_eq!(a.take(h.id), Ok(Some(Command::Play)));
    c.send(h.id, Command::Pause).unwrap();
    b.borrow_mut().retain(|p| p != shell);
    assert_eq!(a.take(h.id), Ok(None));
    assert_eq!(c.subscribe(), Ok(Change::Joined));
    b.borrow_mut().retain(|p| p != app);
    assert_eq!(
        c.subscribe(),
        Ok(Change::Event(
            Handle {
                id: h.id,
                revision: 2
            },
            REMOVED
        ))
    );
    assert_eq!(c.enumerate(0), Ok(None));
    assert_eq!(
        Client(Link(&b, peer(22, auth::APPLICATION))).subscribe(),
        Ok(Change::Quiet)
    );
}
#[test]
fn restart_reconcile_and_coalesce() {
    let b = RefCell::new(Registry::new(7));
    let mut a = Client(Link(&b, peer(1, auth::APPLICATION)));
    let mut s = state();
    s.status = PlaybackStatus::Playing;
    s.sampled_at = 10;
    let h = a.register(&s).unwrap();
    a.subscribe().unwrap();
    s.position = 2;
    s.sampled_at = 12;
    assert_eq!(a.update(h, &s, false), Ok(h));
    assert_eq!(a.subscribe(), Ok(Change::Quiet));
    a.send(h.id, Command::SetPosition(8, 9)).unwrap();
    s.metadata.track = 9;
    let h2 = a.update(h, &s, false).unwrap();
    assert_eq!(a.take(h.id), Err(Error::StaleTrack));
    assert_eq!(a.update(h, &s, false), Err(Error::Conflict));
    s.shuffle = true;
    let h3 = a.update(h2, &s, false).unwrap();
    assert_eq!(a.subscribe(), Ok(Change::Event(h3, METADATA | PROPERTIES)));
    a.register(&s).unwrap();
    a.register(&s).unwrap();
    assert_eq!(a.subscribe(), Ok(Change::Resync));
    b.replace(Registry::new(8));
    assert_eq!(s.position_at(22), 12);
    assert_eq!(a.subscribe(), Ok(Change::Joined));
    assert_eq!(a.snapshot(h3), Err(Error::Missing));
    let fresh = a.register(&s).unwrap();
    assert_ne!(fresh.id, h.id);
    assert_eq!(a.snapshot(fresh).unwrap().state, s);
}
#[test]
fn semantics_and_malformed_input() {
    use Command::*;
    let mut s = state();
    for cmd in [
        Play,
        Pause,
        PlayPause,
        Stop,
        Next,
        Previous,
        Seek(-5),
        SetPosition(8, 17),
        SetVolume(1.5),
        SetRate(-1.),
        SetShuffle(true),
        SetLoopStatus(LoopStatus::Playlist),
    ] {
        assert_eq!(unpack(pack(cmd)), Ok(cmd))
    }
    assert_eq!(s.resolve(PlayPause, 0), Ok(Play));
    assert_eq!(s.resolve(Seek(i64::MIN), 0), Ok(SetPosition(8, 0)));
    assert_eq!(s.resolve(Seek(1001), 0), Ok(Stop));
    s.can.next = true;
    assert_eq!(s.resolve(Seek(1001), 0), Ok(Next));
    assert_eq!(s.resolve(SetRate(0.), 0), Ok(Pause));
    assert_eq!(s.resolve(SetVolume(-2.), 0), Ok(SetVolume(0.)));
    for cmd in [
        SetVolume(f64::NAN),
        SetRate(3.),
        SetPosition(8, -1),
        SetPosition(8, 1001),
    ] {
        assert_eq!(s.authorize(cmd), Err(Error::Invalid))
    }
    s.status = PlaybackStatus::Playing;
    s.rate = 2.;
    assert_eq!(s.position_at(100), 200);
    assert_eq!(s.position_at(u64::MAX), 1000);
    for bad in ["/home/private", "https://secret", "x\n", "\u{202e}abc"] {
        s.metadata.title = Text::try_from(bad).unwrap();
        assert_eq!(s.validate(), Err(Error::Invalid))
    }
    let mut w = encode(&state());
    w[12] = 255;
    assert_eq!(decode(&w), Err(Error::Invalid));
    assert_eq!(unpack([1, 0, 9]), Err(Error::Invalid));
    let mut r = Registry::new(1);
    let p = peer(1, auth::APPLICATION);
    let mut m = message(BEGIN, [0; 4]);
    m.cap_count = 1;
    assert_eq!(r.handle(p, m).label, FAIL);
    let token = r.handle(p, message(BEGIN, [0; 4])).words[0];
    assert_eq!(r.handle(p, message(COMMIT, [token, 0, 0, 0])).label, FAIL);
    assert_eq!(
        r.handle(peer(4, auth::DISPLAY), message(LIST, [0; 4]))
            .label,
        FAIL
    );
}

#[test]
fn separate_players_queue_and_capacity() {
    let b = RefCell::new(Registry::new(3));
    let mut panel = Client(Link(&b, peer(50, auth::PANEL)));
    let mut last = 0;
    for pid in 1..=4 {
        let mut player = Client(Link(&b, peer(pid, auth::APPLICATION)));
        for _ in 0..4 {
            let h = player.register(&state()).unwrap();
            assert_eq!(panel.enumerate(last), Ok(Some(h)));
            last = h.id;
            panel
                .send(h.id, Command::SetPosition(8, pid as i64))
                .unwrap();
        }
        assert_eq!(player.register(&state()), Err(Error::Full));
    }
    assert_eq!(panel.register(&state()), Err(Error::Full));
    for pid in 1..=4 {
        let mut player = Client(Link(&b, peer(pid, auth::APPLICATION)));
        let mut cursor = 0;
        for _ in 0..4 {
            let h = player.enumerate(cursor).unwrap().unwrap();
            cursor = h.id;
            assert_eq!(
                player.take(cursor),
                Ok(Some(Command::SetPosition(8, pid as i64)))
            );
        }
        assert_eq!(player.enumerate(cursor), Ok(None));
    }
    b.borrow_mut().retain(|p| p.pid != 1);
    panel.register(&state()).unwrap();
}

#[test]
fn changed_notification_latency() {
    let b = RefCell::new(Registry::new(3));
    let mut player = Client(Link(&b, peer(1, auth::APPLICATION)));
    let mut panel = Client(Link(&b, peer(2, auth::PANEL)));
    let mut s = state();
    let mut h = player.register(&s).unwrap();
    panel.subscribe().unwrap();
    let mut elapsed = 0;
    for _ in 0..1000 {
        s.shuffle = !s.shuffle;
        h = player.update(h, &s, false).unwrap();
        let start = Instant::now();
        assert_eq!(panel.subscribe(), Ok(Change::Event(h, PROPERTIES)));
        elapsed += start.elapsed().as_nanos();
    }
    println!("1000 post-commit drains total ns {}", elapsed);
}

#[test]
fn cli_edges_coalesce_and_delivery_is_owner_bound() {
    use core::sync::atomic::{AtomicU64, Ordering};
    static EDGES: AtomicU64 = AtomicU64::new(0);
    let b = RefCell::new(Registry::new(47).with_notifications(|p| {
        EDGES.fetch_or(1 << p.pid, Ordering::SeqCst);
    }));
    let app = peer(1, auth::APPLICATION);
    let ctl = peer(2, auth::CONTROLLER);
    let mut player = Client(Link(&b, app));
    let mut cli = Client(Link(&b, ctl));
    let mut other = Client(Link(
        &b,
        Peer {
            pid: 3,
            session: SessionRef { id: 2, epoch: 2 },
            ..ctl
        },
    ));
    cli.subscribe().unwrap();
    other.subscribe().unwrap();
    for _ in 0..20 {
        let mut s = state();
        s.metadata.artwork = Artwork::EmbeddedCover;
        let h = player.register(&s).unwrap();
        assert_eq!(cli.snapshot(h).unwrap().state, s);
        assert_eq!(other.image(h), Err(Error::Missing));
        assert_eq!(other.send(h.id, Command::Play), Err(Error::Missing));
        assert_eq!(EDGES.swap(0, Ordering::SeqCst), 4);
        s.position = 23;
        assert_eq!(player.update(h, &s, false), Ok(h));
        assert_eq!(cli.subscribe(), Ok(Change::Event(h, REGISTERED)));
        cli.send(h.id, Command::Play).unwrap();
        assert_eq!(cli.pending(h.id), Ok(true));
        assert_eq!(EDGES.swap(0, Ordering::SeqCst), 2);
        assert_eq!(player.take(h.id), Ok(Some(Command::Play)));
        assert_eq!(cli.pending(h.id), Ok(false));
        assert_eq!(EDGES.swap(0, Ordering::SeqCst), 4);
        player.unregister(h.id).unwrap();
        assert_eq!(cli.send(h.id, Command::Stop), Err(Error::Missing));
        assert_eq!(EDGES.swap(0, Ordering::SeqCst), 4);
        assert!(matches!(cli.subscribe(), Ok(Change::Event(_, REMOVED))));
    }
    assert_eq!(other.subscribe(), Ok(Change::Quiet));
    assert_eq!(provider::label("https://user:pw@example.com"), "");
    assert_eq!(provider::label("سلام\u{202e}\n🎵"), "سلام🎵");
}

#[test]
fn provider_tracks_and_restarts_without_position_traffic() {
    struct Count<'a>(Link<'a>, &'a std::cell::Cell<u64>);
    impl Transport for Count<'_> {
        fn call(&mut self, m: IpcMsg) -> Result<IpcMsg> {
            self.1.set(self.1.get() + 1);
            self.0.call(m)
        }
    }
    let b = RefCell::new(Registry::new(12));
    let calls = std::cell::Cell::new(0);
    let mut provider =
        provider::Provider::new(Client(Count(Link(&b, peer(7, auth::APPLICATION)), &calls)));
    let mut cli = Client(Link(&b, peer(4, auth::CONTROLLER)));
    let mut s = state();
    s.status = PlaybackStatus::Playing;
    cli.subscribe().unwrap();
    provider.reconcile(s.clone(), 0, true).unwrap();
    let h = cli.enumerate(0).unwrap().unwrap();
    assert_eq!(cli.subscribe(), Ok(Change::Event(h, REGISTERED)));
    calls.set(0);
    for n in 1..=999 {
        s.position = n;
        s.sampled_at = n as u64;
        provider.reconcile(s.clone(), 0, false).unwrap();
    }
    assert_eq!(calls.get(), 0);
    cli.send(h.id, Command::Seek(-10)).unwrap();
    assert_eq!(
        provider.reconcile(s.clone(), 0, true),
        Ok(Some(Command::SetPosition(8, 989)))
    );
    s.position = 989;
    provider.reconcile(s.clone(), 1, false).unwrap();
    assert!(matches!(
        cli.subscribe(),
        Ok(Change::Event(Handle { revision: 2, .. }, DISCONTINUITY))
    ));
    cli.send(h.id, Command::SetPosition(8, 10)).unwrap();
    s.metadata.track = 9;
    assert_eq!(
        provider.reconcile(s.clone(), 1, true),
        Err(Error::StaleTrack)
    );
    *b.borrow_mut() = Registry::new(13);
    provider.reconcile(s, 1, true).unwrap();
    let new = cli.enumerate(0).unwrap().unwrap();
    assert_ne!(h.id, new.id);
    assert_eq!(cli.send(h.id, Command::Play), Err(Error::Missing));
    drop(provider);
    assert_eq!(cli.enumerate(0), Ok(None));
}

#[test]
fn thumbnail_is_atomic_owner_only_and_track_bound() {
    let b=RefCell::new(Registry::new(2));
    let mut player=Client(Link(&b,peer(1,auth::APPLICATION)));
    let mut shell=Client(Link(&b,peer(2,auth::SHELL)));
    let mut foreign=Client(Link(&b,peer(3,auth::APPLICATION)));
    let mut s=state();
    let h=player.register(&s).unwrap();
    shell.subscribe().unwrap();
    assert_eq!(shell.rpc(ART_PUT,[h.id,256,1,1]),Err(Error::Denied));
    let t=thumbnail::Thumbnail::sample(32,16,|_,_|0xff0012);
    for i in (0..thumbnail::WORDS).step_by(2) {
        assert!(matches!(shell.thumbnail(h),Err(Error::Missing)));
        player.rpc(ART_PUT,[h.id,256+i as u64,t.0[i],t.0[i+1]]).unwrap();
    }
    assert_eq!(shell.subscribe(),Ok(Change::Event(h,METADATA)));
    assert!(matches!(foreign.thumbnail(h),Err(Error::Missing)));
    let out=shell.thumbnail(h).unwrap();
    assert_eq!(out.pixels().next(),Some(0xff000000));
    assert_eq!(out.pixels().nth(300),Some(0xfff80010));
    s.metadata.track+=1;
    let new=player.update(h,&s,false).unwrap();
    assert!(matches!(shell.thumbnail(h),Err(Error::Conflict)));
    assert!(matches!(shell.thumbnail(new),Err(Error::Missing)));
}
