extern crate std;
use super::*;
use std::{sync::Mutex, thread, time::Instant};
fn peer(pid: u64, role: u64) -> Peer {
    Peer {
        pid,
        generation: 1,
        role,
        session: SessionRef { id: 4, epoch: 2 },
    }
}
fn join() -> IpcMsg {
    IpcMsg::with_label(M::SUBSCRIBE).word(0, Topic::Layout as u64)
}
fn publish(revision: u64) -> IpcMsg {
    Event {
        topic: Topic::Layout,
        session: SessionRef { id: 4, epoch: 2 },
        revision,
    }
    .encode(M::PUBLISH)
}
fn send(b: &mut Broker, p: Peer, m: IpcMsg) -> IpcMsg {
    b.handle(p, m, |_| true)
}
#[test]
fn permissions_and_malformed() {
    let mut b = Broker::default();
    let owner = peer(1, auth::KEYBOARD);
    for role in [
        0,
        auth::DISPLAY,
        auth::SHELL,
        auth::PANEL,
        auth::APPLICATION,
    ] {
        assert_eq!(send(&mut b, peer(2, role), publish(1)).label, M::ERROR);
    }
    for m in [
        join(),
        publish(0),
        publish(2).word(0, 55),
        publish(2).word(2, 0),
        IpcMsg::with_label(3),
    ] {
        assert_eq!(send(&mut b, owner, m).label, M::ERROR)
    }
    assert_eq!(b.handle(owner, publish(2), |_| false).label, M::ERROR);
    for m in [
        join().word(1, 33),
        join().word(0, 0),
        IpcMsg::with_label(M::EVENT),
    ] {
        assert_eq!(send(&mut b, peer(4, auth::SHELL), m).label, M::ERROR)
    }
    assert_eq!(send(&mut b, peer(3, 0), join()).label, M::ERROR);
    assert_eq!(
        send(&mut b, peer(3, auth::APPLICATION), join()).label,
        M::ERROR
    );
}
#[test]
fn routing_coalescing_and_restarts() {
    let mut b = Broker::default();
    let slow = peer(2, auth::PANEL);
    let mut other = peer(3, auth::SHELL);
    other.session.epoch += 1;
    let display = peer(4, auth::DISPLAY);
    let config = peer(5, auth::PANEL);
    let cfg = join().word(0, Topic::Configuration as u64);
    send(&mut b, config, cfg);
    for p in [slow, display, other] {
        send(&mut b, p, join());
    }
    for i in 1..=1000 {
        let owner = peer(10 + i / 500, auth::KEYBOARD);
        assert_eq!(send(&mut b, owner, publish(i)).words[0], 2);
        assert_eq!(
            Event::decode(&send(&mut b, display, join()))
                .unwrap()
                .revision,
            i
        );
    }
    assert_eq!(send(&mut b, other, join()).label, M::ACK);
    assert_eq!(send(&mut b, config, cfg).label, M::ACK);
    assert_eq!(send(&mut b, slow, join()).words[3], 1000);
    assert_eq!(send(&mut b, slow, join()).word_count, 0);
    b = Broker::default();
    assert_eq!(send(&mut b, slow, join()).words[0], 1);
}
#[test]
fn capacity_reuse_and_settlement() {
    let mut b = Broker::default();
    for i in 1..=LIMIT as u64 {
        assert_eq!(send(&mut b, peer(i, auth::PANEL), join()).label, M::ACK)
    }
    let mut replacement = peer(1, auth::PANEL);
    replacement.generation += 1;
    assert_eq!(send(&mut b, replacement, join()).label, M::ERROR);
    b.retain(|p| p == replacement);
    for _ in 0..1000 {
        assert_eq!(send(&mut b, replacement, join()).words[0], 1);
        let mut drop = join();
        drop.label = M::UNSUBSCRIBE;
        assert_eq!(send(&mut b, replacement, drop).label, M::ACK);
    }
    assert!(b.0.iter().all(Option::is_none));
}
#[test]
fn concurrent_publishers_serialized() {
    let broker = Mutex::new(Broker::default());
    send(&mut broker.lock().unwrap(), peer(5, auth::SHELL), join());
    thread::scope(|s| {
        for id in 1..=4 {
            let b = &broker;
            s.spawn(move || {
                for n in 1..=500 {
                    assert_eq!(
                        send(&mut b.lock().unwrap(), peer(id, auth::KEYBOARD), publish(n)).words[0],
                        1
                    )
                }
            });
        }
    });
    assert_eq!(
        send(&mut broker.lock().unwrap(), peer(5, auth::SHELL), join()).words[3],
        500
    );
}
#[test]
#[ignore]
fn benchmark() {
    let mut b = Broker::default();
    let p = peer(2, auth::PANEL);
    let owner = peer(1, auth::KEYBOARD);
    send(&mut b, p, join());
    for drain in [false, true] {
        let start = Instant::now();
        for n in 1..=1_000_000 {
            assert_eq!(send(&mut b, owner, publish(n)).words[0], 1);
            if drain {
                assert_eq!(send(&mut b, p, join()).words[3], n)
            }
        }
        std::println!(
            "drain={drain} elapsed={:?} table={} slot={}",
            start.elapsed(),
            core::mem::size_of::<Broker>(),
            core::mem::size_of::<Option<Slot>>()
        );
    }
}
