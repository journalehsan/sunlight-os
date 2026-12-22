use super::{debug_log, diagnostic, inventory, Duration, Instant, NetDiagnostic};
use mio::net::{TcpListener, TcpStream, UdpSocket};
use mio::{Events, Interest, Poll, Token, Waker};
use std::io::{ErrorKind, Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::thread;

const WAIT: Duration = Duration::from_secs(5);
const READ: Interest = Interest::READABLE;
const WRITE: Interest = Interest::WRITABLE;
const WAKE: Token = Token(4096);

fn waiters() -> u64 {
    diagnostic(NetDiagnostic::GUEST_WAITERS_LIVE).unwrap()
}

fn settle_sockets(expected: u64) {
    let start = Instant::now();
    loop {
        let live = diagnostic(NetDiagnostic::SOCKET_LIVE).unwrap();
        if live == expected {
            return;
        }
        assert!(
            start.elapsed() < WAIT + Duration::from_secs(2),
            "socket settlement: live={live} expected={expected}"
        );
        thread::yield_now();
    }
}

fn await_armed() {
    let start = Instant::now();
    while waiters() == 0 {
        assert!(start.elapsed() < WAIT, "poll did not arm");
        thread::yield_now();
    }
}

fn until(poll: &mut Poll, events: &mut Events, ready: impl Fn(&mio::event::Event) -> bool) {
    let start = Instant::now();
    loop {
        let remaining = WAIT.saturating_sub(start.elapsed());
        assert!(!remaining.is_zero(), "expected event missing: {events:?}");
        poll.poll(events, Some(remaining)).unwrap();
        if events.iter().any(&ready) {
            return;
        }
    }
}

fn bind(port: u16) -> TcpListener {
    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).unwrap()
}

fn connect(
    poll: &mut Poll,
    events: &mut Events,
    listener: &TcpListener,
    token: usize,
) -> (TcpStream, TcpStream) {
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap_or_else(|error| {
        panic!(
            "connect token={token}: {error}; inventory={:?}; allocation_failures={:?}",
            inventory(),
            diagnostic(NetDiagnostic::ALLOCATION_FAILURES_TOTAL)
        )
    });
    poll.registry()
        .register(&mut client, Token(token), WRITE)
        .unwrap();
    until(poll, events, |event| {
        event.token() == Token(token) && event.is_writable()
    });
    assert!(client.take_error().unwrap().is_none());
    let start = Instant::now();
    let server = loop {
        match listener.accept() {
            Ok((server, _)) => break server,
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                assert!(start.elapsed() < WAIT);
                poll.poll(events, Some(WAIT.saturating_sub(start.elapsed())))
                    .unwrap();
            }
            Err(error) => panic!("accept: {error}"),
        }
    };
    (client, server)
}

fn multiplex(poll: &mut Poll, events: &mut Events, listeners: &[TcpListener; 2], count: usize) {
    let mut pairs = Vec::new();
    for index in 0..count {
        let (mut client, mut server) = connect(poll, events, &listeners[index % 2], 100 + index);
        assert_eq!(client.write(&[index as u8]).unwrap(), 1);
        poll.registry()
            .register(&mut server, Token(200 + index), READ | WRITE)
            .unwrap();
        pairs.push((client, server));
    }
    // Reset every interest after all streams are live, including sources
    // whose early events were consumed while building the connection set.
    for (index, (_, server)) in pairs.iter_mut().enumerate() {
        poll.registry()
            .reregister(server, Token(300 + index), READ | WRITE)
            .unwrap();
    }
    let mut combined = 0;
    let mut seen = vec![false; count];
    let start = Instant::now();
    while seen.iter().any(|ready| !ready) {
        let remaining = WAIT.saturating_sub(start.elapsed());
        assert!(
            !remaining.is_zero(),
            "multiplex count={count} seen={seen:?}"
        );
        poll.poll(events, Some(remaining)).unwrap();
        for event in events.iter() {
            let token = event.token().0;
            if !(300..300 + count).contains(&token) || !event.is_readable() {
                continue;
            }
            let index = token - 300;
            assert!(!seen[index]);
            if event.is_writable() {
                combined += 1;
            }
            let mut byte = [0];
            assert_eq!(pairs[index].1.read(&mut byte).unwrap(), 1);
            assert_eq!(byte[0], index as u8);
            assert_eq!(
                pairs[index].1.read(&mut byte).unwrap_err().kind(),
                ErrorKind::WouldBlock
            );
            seen[index] = true;
        }
    }
    assert!(combined > 0);
    drop(pairs);
    debug_log(&format!(
        "[SSH1D] multiplex count={count} simultaneous_read_write={combined} PASS"
    ));
}

fn wake_test(poll: &mut Poll, events: &mut Events, waker: &Arc<Waker>) {
    let first = waker.clone();
    let second = waker.clone();
    let waking = thread::spawn(move || {
        await_armed();
        let other = thread::spawn(move || second.wake().unwrap());
        first.wake().unwrap();
        other.join().unwrap();
    });
    poll.poll(events, None).unwrap();
    let woke = events.iter().any(|event| event.token() == WAKE);
    waking.join().unwrap();
    assert!(woke);
    assert_eq!(waiters(), 0);
    poll.poll(events, Some(Duration::ZERO)).unwrap();
    assert!(events.iter().all(|event| event.token() == WAKE));
}

fn active(
    poll: &mut Poll,
    events: &mut Events,
    listener: &TcpListener,
    monitor: &mut sunlight_telemetry::Telemetry,
) {
    let (mut client, mut server) = connect(poll, events, listener, 20);
    poll.registry()
        .register(&mut server, Token(21), READ)
        .unwrap();
    let before = super::cpu::sample(monitor);
    let start = Instant::now();
    let mut bytes = 0;
    let mut writes = 0;
    let mut reads = 0;
    let mut buffer = [0; 1024];
    let mut latencies = Vec::new();
    while start.elapsed() < Duration::from_millis(5500) {
        let sent = client.write(&[0x5a; 4096]).unwrap();
        writes += 1;
        let waiting = Instant::now();
        until(poll, events, |event| {
            event.token() == Token(21) && event.is_readable()
        });
        latencies.push(waiting.elapsed().as_micros());
        let mut received = 0;
        loop {
            reads += 1;
            match server.read(&mut buffer) {
                Ok(size) => {
                    assert!(size > 0 && buffer[..size].iter().all(|byte| *byte == 0x5a));
                    received += size;
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock && received == sent => break,
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    until(poll, events, |event| {
                        event.token() == Token(21) && event.is_readable()
                    });
                }
                Err(error) => panic!("transfer: {error}"),
            }
        }
        assert_eq!(received, sent);
        bytes += received as u64;
    }
    super::cpu::matched(
        "mio-active",
        before,
        super::cpu::sample(monitor),
        bytes,
        start.elapsed(),
    );
    latencies.sort_unstable();
    debug_log(&format!(
        "[SSH1D] write_to_event_samples={} p50_us={} p95_us={} writes={writes} reads={reads}",
        latencies.len(),
        latencies[latencies.len() / 2],
        latencies[latencies.len() * 95 / 100]
    ));
}

fn idle(poll: &mut Poll, events: &mut Events, listener: &TcpListener, seconds: u64) {
    let port = listener.local_addr().unwrap();
    let owner = sunlight_ipc::getpid() as u32;
    std::thread::scope(|scope| {
        let sampling = scope.spawn(|| {
            let mut monitor = sunlight_telemetry::Telemetry::init().unwrap();
            await_armed();
            let before = super::cpu::sample_for(&mut monitor, owner);
            let start = Instant::now();
            thread::park_timeout(Duration::from_secs(seconds));
            assert!(start.elapsed() >= Duration::from_secs(seconds));
            super::cpu::matched(
                "mio-listener",
                before,
                super::cpu::sample_for(&mut monitor, owner),
                0,
                start.elapsed(),
            );
            let mut peer = std::net::TcpStream::connect(port).unwrap();
            peer.write_all(b"M").unwrap();
            let mut reply = [0];
            peer.read_exact(&mut reply).unwrap();
            assert_eq!(reply, *b"R");
        });
        poll.poll(events, None).unwrap();
        assert!(events
            .iter()
            .any(|event| event.token() == Token(1) && event.is_readable()));
        let (mut child, _) = listener.accept().unwrap();
        poll.registry()
            .register(&mut child, Token(44), READ)
            .unwrap();
        until(poll, events, |event| {
            event.token() == Token(44) && event.is_readable()
        });
        let mut byte = [0];
        assert_eq!(child.read(&mut byte).unwrap(), 1);
        assert_eq!(byte, *b"M");
        assert_eq!(child.write(b"R").unwrap(), 1);
        sampling.join().unwrap();
    });
    debug_log(&format!(
        "[SSH1D] idle_seconds={seconds} event_and_duplex PASS"
    ));
}

pub(super) fn termination(verify: bool) {
    if verify {
        settle_sockets(0);
        assert_eq!(waiters(), 0);
        let end = inventory();
        assert_eq!(end[..7], [0; 7]);
        assert_eq!(end[7], end[8]);
        debug_log(&format!(
            "[SSH1D] termination settled inventory={end:?} waiters=0 PASS"
        ));
        return;
    }
    let mut poll = Poll::new().unwrap();
    let mut listener = bind(42223);
    poll.registry()
        .register(&mut listener, Token(1), READ)
        .unwrap();
    thread::spawn(|| {
        await_armed();
        debug_log("[SSH1D] terminating process with live socket and armed waiter");
        sunlight_libc::exit(23);
    });
    poll.poll(&mut Events::with_capacity(4), None).unwrap();
    panic!("poll returned before forced group exit");
}

pub(super) fn lifecycle() {
    let mut poll = Poll::new().unwrap();
    let mut listener = bind(42223);
    let addr = listener.local_addr().unwrap();
    poll.registry()
        .register(&mut listener, Token(1), READ)
        .unwrap();
    let registry = poll.registry().try_clone().unwrap();
    thread::scope(|scope| {
        let (release, hold) = std::sync::mpsc::channel();
        let source = &mut listener;
        let peer = scope.spawn(move || {
            await_armed();
            registry.deregister(source).unwrap();
            registry.register(source, Token(2), READ).unwrap();
            let peer = std::net::TcpStream::connect(addr).unwrap();
            hold.recv().unwrap();
            drop(peer);
            source
        });
        let mut events = Events::with_capacity(4);
        poll.poll(&mut events, Some(WAIT)).unwrap();
        assert!(!events.is_empty());
        assert!(events
            .iter()
            .all(|event| event.token() == Token(2) && event.is_readable()));
        release.send(()).unwrap();
        drop(peer.join().unwrap().accept().unwrap());
    });
    assert_eq!(waiters(), 0);
    drop(listener);
    drop(poll);
    settle_sockets(0);
    debug_log("[SSH1D] registry removal and token replacement during poll PASS");
}

pub(super) fn overhead() {
    const PAIRS: usize = 32;
    let owner = sunlight_ipc::getpid() as u32;
    let mut monitor = sunlight_telemetry::Telemetry::init().unwrap();
    let mut poll = Poll::new().unwrap();
    let mut listener = bind(42223);
    let mut streams = Vec::with_capacity(PAIRS * 2);
    let registry = poll.registry();
    registry.register(&mut listener, Token(1), READ).unwrap();
    let mut events = Events::with_capacity(16);
    for index in 0..PAIRS {
        let (mut client, server) = connect(&mut poll, &mut events, &listener, 100 + index);
        poll.registry().deregister(&mut client).unwrap();
        streams.extend([client, server]);
    }
    poll.registry().deregister(&mut listener).unwrap();

    let mut last = 0;
    let mut measure = || {
        let start = Instant::now();
        loop {
            monitor.poll();
            let snapshot = monitor.snapshot();
            if snapshot.sample_time_ns > last {
                let tasks = &snapshot.procs[..snapshot.proc_count];
                if let Some(task) = tasks.iter().find(|task| task.pid == owner) {
                    last = snapshot.sample_time_ns;
                    break task.mem_kb;
                }
            }
            assert!(start.elapsed() < WAIT);
            thread::yield_now();
        }
    };
    let before = measure();
    let service_before = inventory();
    poll.registry()
        .register(&mut listener, Token(1), READ)
        .unwrap();
    for (index, stream) in streams.iter_mut().enumerate() {
        poll.registry()
            .register(stream, Token(100 + index), READ)
            .unwrap();
    }
    let registered = measure();
    let service_after = inventory();
    assert_eq!(service_before, service_after);
    assert_eq!(waiters(), 0);
    poll.poll(&mut events, Some(Duration::ZERO)).unwrap();
    assert!(events.is_empty());
    debug_log(&format!(
        "[SSH1D] registered={} guest_task_mem_kib={before}->{registered} service_unchanged={service_after:?}",
        streams.len() + 1
    ));
    drop(streams);
    drop(listener);
    drop(poll);
    settle_sockets(0);
    debug_log("[SSH1D] registration memory sample PASS");
}

pub(super) fn run(soak: bool) {
    let mut monitor = sunlight_telemetry::Telemetry::init().unwrap();
    let mut poll = Poll::new().unwrap();
    let mut events = Events::with_capacity(8);
    poll.poll(&mut events, Some(Duration::ZERO)).unwrap();
    assert!(events.is_empty());
    let start = Instant::now();
    poll.poll(&mut events, Some(Duration::from_millis(50)))
        .unwrap();
    assert!(events.is_empty() && start.elapsed() >= Duration::from_millis(50));
    let start = Instant::now();
    loop {
        monitor.poll();
        let snapshot = monitor.snapshot();
        if snapshot.procs[..snapshot.proc_count]
            .iter()
            .any(|task| task.name.starts_with(b"net_server\0"))
        {
            break;
        }
        assert!(start.elapsed() < WAIT);
        thread::yield_now();
    }
    let initial = inventory();
    debug_log(&format!(
        "[SSH1D] initial={initial:?} waiters={}",
        waiters()
    ));
    assert_eq!(waiters(), 0);
    if !soak {
        let duration = Duration::from_secs(12);
        let before = super::cpu::sample(&mut monitor);
        let start = Instant::now();
        while let Some(left) = duration
            .checked_sub(start.elapsed())
            .filter(|left| !left.is_zero())
        {
            thread::park_timeout(left);
        }
        super::cpu::matched(
            "mio-parked",
            before,
            super::cpu::sample(&mut monitor),
            0,
            start.elapsed(),
        );
    }
    assert_eq!(
        UdpSocket::bind("127.0.0.1:0".parse().unwrap())
            .unwrap_err()
            .kind(),
        ErrorKind::Unsupported
    );
    let mut first = bind(42223);
    poll.registry()
        .register(&mut first, Token(1), READ)
        .unwrap();
    let waker = Arc::new(Waker::new(poll.registry(), WAKE).unwrap());
    let start = Instant::now();
    poll.poll(&mut events, Some(Duration::from_millis(50)))
        .unwrap();
    assert!(events.is_empty() && start.elapsed() >= Duration::from_millis(50));
    assert_eq!(waiters(), 0);
    wake_test(&mut poll, &mut events, &waker);
    idle(&mut poll, &mut events, &first, if soak { 900 } else { 12 });
    let mut second = bind(42224);
    poll.registry()
        .try_clone()
        .unwrap()
        .register(&mut second, Token(2), READ)
        .unwrap();
    let mut listeners = [first, second];
    settle_sockets(2);
    for count in [1, 4, 8, 16, 32] {
        multiplex(&mut poll, &mut events, &listeners, count);
        settle_sockets(2);
    }
    let mut connection = Vec::new();
    for cycle in 0..100 {
        let start = Instant::now();
        let (mut client, mut server) = connect(&mut poll, &mut events, &listeners[0], 10);
        connection.push(start.elapsed().as_micros());
        poll.registry()
            .register(&mut server, Token(11), READ)
            .unwrap();
        for token in 12..22 {
            poll.registry()
                .reregister(&mut server, Token(token), READ | WRITE)
                .unwrap();
        }
        poll.registry()
            .reregister(&mut server, Token(11), READ)
            .unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        until(&mut poll, &mut events, |event| {
            event.token() == Token(11) && event.is_read_closed()
        });
        assert_eq!(server.read(&mut [0]).unwrap(), 0);
        assert_eq!(server.write(b"R").unwrap(), 1);
        poll.registry().deregister(&mut server).unwrap();
        assert_eq!(
            poll.registry().deregister(&mut server).unwrap_err().kind(),
            ErrorKind::NotFound
        );
        client.read(&mut [0]).ok();
        drop((client, server));
        if cycle % 16 == 15 {
            settle_sockets(2);
        }
    }
    connection.sort_unstable();
    debug_log(&format!(
        "[SSH1D] cycles=100 reregistrations=1100 connect_p50_us={} connect_p95_us={} PASS",
        connection[49], connection[94]
    ));
    active(&mut poll, &mut events, &listeners[0], &mut monitor);
    poll.registry().deregister(&mut listeners[0]).unwrap();
    drop(listeners);
    let mut refused = TcpStream::connect("127.0.0.1:42223".parse().unwrap()).unwrap();
    poll.registry()
        .register(&mut refused, Token(1), WRITE)
        .unwrap();
    until(&mut poll, &mut events, |event| {
        event.token() == Token(1) && event.is_error()
    });
    assert_eq!(
        refused.take_error().unwrap().unwrap().kind(),
        ErrorKind::ConnectionRefused
    );
    assert!(refused.take_error().unwrap().is_none());
    drop(refused);
    let mut restarted = bind(42223);
    poll.registry()
        .register(&mut restarted, Token(1), READ)
        .unwrap();
    drop(connect(&mut poll, &mut events, &restarted, 10));
    drop(restarted);
    drop(waker);
    drop(poll);
    settle_sockets(initial[0]);
    let end = inventory();
    debug_log(&format!("[SSH1D] final={end:?} waiters={}", waiters()));
    assert_eq!(end[..7], initial[..7]);
    assert_eq!(waiters(), 0);
    for index in [7, 9, 11] {
        assert_eq!(
            end[index] - initial[index],
            end[index + 1] - initial[index + 1]
        );
    }
    debug_log("[SSH1D] PASS");
}
