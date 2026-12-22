use super::*;
use cpu::{matched, sample};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use ssh_runtime::Reactor;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use sunlight_ipc::netop::NetReady;
use sunlight_telemetry::Telemetry;

fn socket() -> Socket {
    Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP)).unwrap()
}
fn listen() -> Socket {
    let listener = socket();
    listener.bind(&ADDR.into()).unwrap();
    listener.listen(4).unwrap();
    let listener: TcpListener = listener.into();
    assert_eq!(
        SockRef::from(&listener)
            .local_addr()
            .unwrap()
            .as_socket_ipv4(),
        Some(ADDR)
    );
    listener.into()
}
fn pair(listener: &Socket) -> (Socket, Socket) {
    let client = socket();
    client.connect(&ADDR.into()).unwrap();
    let (server, peer) = listener.accept().unwrap();
    assert_eq!(client.local_addr().unwrap(), peer);
    assert_eq!(client.peer_addr().unwrap(), server.local_addr().unwrap());
    (client, server)
}
async fn settle(initial: [u64; 13]) {
    timeout(MS(9000), async {
        while counts() != initial[..3] {
            sleep(MS(100)).await
        }
    })
    .await
    .unwrap();
    let end = inventory();
    assert_eq!(end[..7], initial[..7]);
    for index in [7, 9, 11] {
        assert_eq!(
            end[index] - initial[index],
            end[index + 1] - initial[index + 1]
        );
    }
    debug_log(&format!("[SSH1C] inventory={end:?}"));
}
async fn idle(monitor: &mut Telemetry, label: &str, future: impl std::future::Future) {
    let mut future = std::pin::pin!(future);
    assert!(timeout(MS(2000), &mut future).await.is_err());
    let before = sample(monitor);
    let start = Instant::now();
    assert!(timeout(MS(12000), &mut future).await.is_err());
    matched(label, before, sample(monitor), 0, start.elapsed());
}
fn latency(label: &str, mut times: Vec<u128>) {
    times.sort_unstable();
    debug_log(&format!(
        "[SSH1C] {label} n=100 p50_us={} p95_us={}",
        times[49], times[94]
    ));
}
pub async fn run() {
    let mut monitor = Telemetry::init().unwrap();
    timeout(MS(8000), async {
        loop {
            monitor.poll();
            let snapshot = monitor.snapshot();
            if snapshot.procs[..snapshot.proc_count]
                .iter()
                .any(|task| task.name.starts_with(b"net_server\0"))
            {
                break;
            }
            sleep(MS(100)).await;
        }
    })
    .await
    .expect("net_server telemetry");
    let reactor = Reactor::start();
    let initial = inventory();
    debug_log(&format!("[SSH1C] initial={initial:?}"));
    assert_eq!(
        Socket::new(Domain::IPV6, Type::STREAM, None)
            .unwrap_err()
            .kind(),
        ErrorKind::Unsupported
    );
    assert_eq!(
        Socket::new(Domain::IPV4, Type::DGRAM, None)
            .unwrap_err()
            .kind(),
        ErrorKind::Unsupported
    );
    let refused = socket();
    refused.set_nonblocking(true).unwrap();
    assert_eq!(
        refused.connect(&ADDR.into()).unwrap_err().raw_os_error(),
        Some(115)
    );
    timeout(MS(25000), reactor.wait_socket(&refused, NetReady::WRITE))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(
        refused.take_error().unwrap().unwrap().kind(),
        ErrorKind::ConnectionRefused
    );
    assert!(refused.take_error().unwrap().is_none());
    drop(refused);
    debug_log("[SSH1C] pending refusal consumed once PASS");
    let listener = listen();
    assert_eq!(
        socket().bind(&ADDR.into()).unwrap_err().kind(),
        ErrorKind::AddrInUse
    );
    listener.set_nonblocking(true).unwrap();
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    idle(
        &mut monitor,
        "socket_listener",
        reactor.wait_socket(&listener, NetReady::ACCEPT),
    )
    .await;
    listener.set_nonblocking(false).unwrap();
    let client = socket();
    client.set_nonblocking(true).unwrap();
    assert_eq!(
        client.connect(&ADDR.into()).unwrap_err().raw_os_error(),
        Some(115)
    );
    reactor.wait_socket(&client, NetReady::WRITE).await.unwrap();
    assert!(client.take_error().unwrap().is_none());
    let listener: TcpListener = listener.into();
    let (mut stream, peer) = listener.accept().unwrap();
    assert_eq!(peer, client.local_addr().unwrap().as_socket().unwrap());
    let listener = Socket::from(listener);
    let mut client: TcpStream = client.into();
    client.write_all(b"std").unwrap();
    let mut payload = [0; 3];
    stream.read_exact(&mut payload).unwrap();
    assert_eq!(&payload, b"std");
    let mut server = Socket::from(stream);
    SockRef::from(&client).set_tcp_nodelay(true).unwrap();
    assert!(client.nodelay().unwrap());
    assert_eq!(
        client.read(&mut [0]).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    let mut client = Socket::from(client);
    assert!(client.nonblocking().unwrap());
    server.set_read_timeout(Some(MS(80))).unwrap();
    assert_eq!(
        server.read(&mut [0]).unwrap_err().kind(),
        ErrorKind::TimedOut
    );
    server.set_read_timeout(None).unwrap();
    idle(
        &mut monitor,
        "socket_stream",
        reactor.wait_socket(&server, NetReady::READ),
    )
    .await;
    debug_log(&format!(
        "[SSH1C] socket_active_inventory={:?}",
        inventory()
    ));
    let mut sent = 0;
    loop {
        match client.send(&[9; 8193]) {
            Ok(count) => {
                assert!(count > 0 && count < 8193);
                sent += count;
                assert!(sent < 4_194_304);
            }
            Err(err) => {
                assert_eq!(err.kind(), ErrorKind::WouldBlock);
                break;
            }
        }
    }
    debug_log(&format!("[SSH1C] backpressure={sent}"));
    let mut data = vec![0; sent];
    server.read_exact(&mut data).unwrap();
    assert!(data.iter().all(|byte| *byte == 9));
    client.set_nonblocking(false).unwrap();
    client.write_all(b"ok").unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    assert_eq!(client.send(b"x").unwrap_err().kind(), ErrorKind::BrokenPipe);
    server.read_exact(&mut data[..2]).unwrap();
    assert_eq!(&data[..2], b"ok");
    assert_eq!(server.read(&mut data).unwrap(), 0);
    server.write_all(b"r").unwrap();
    client.read_exact(&mut data[..1]).unwrap();
    assert_eq!(data[0], b'r');
    client.shutdown(Shutdown::Read).unwrap();
    assert_eq!(client.read(&mut data).unwrap(), 0);
    drop((client, server));
    debug_log("[SSH1C] std ownership nonblocking timeout half-close PASS");
    let mut times = vec![];
    for tag in 0..100u8 {
        let start = Instant::now();
        let mut client = socket();
        client.connect(&ADDR.into()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        times.push(start.elapsed().as_micros());
        client.write_all(&[tag]).unwrap();
        let mut byte = [0];
        server.read_exact(&mut byte).unwrap();
        assert_eq!(byte, [tag]);
        server.write_all(&byte).unwrap();
        client.read_exact(&mut byte).unwrap();
        assert_eq!(byte, [tag]);
        drop(client);
        assert_eq!(server.read(&mut byte).unwrap(), 0);
    }
    latency("socket_connect", times);
    let mut pairs: Vec<_> = (0..3).map(|_| pair(&listener)).collect();
    for (index, (client, _)) in pairs.iter_mut().enumerate() {
        client.write_all(&[index as u8]).unwrap();
    }
    for (index, (_, server)) in pairs.iter_mut().enumerate() {
        let mut byte = [0];
        server.read_exact(&mut byte).unwrap();
        assert_eq!(byte, [index as u8]);
    }
    drop((pairs, listener));
    let listener = listen();
    let (client, mut server) = pair(&listener);
    debug_log("[SSH1C] concurrent=3 restart PASS");
    let mut buffer = [0; 1024];
    let before = sample(&mut monitor);
    let start = Instant::now();
    let mut bytes = 0;
    while start.elapsed() < MS(5500) {
        let sent = client.send(&[7; 4096]).unwrap();
        let mut left = sent;
        while left > 0 {
            let count = server.read(&mut buffer).unwrap();
            assert!(count > 0 && buffer[..count].iter().all(|byte| *byte == 7));
            left -= count;
        }
        bytes += sent as u64;
    }
    let elapsed = start.elapsed();
    matched(
        "socket_transfer",
        before,
        sample(&mut monitor),
        bytes,
        elapsed,
    );
    drop((client, server, listener));
    settle(initial).await;

    let listener = Listener::bind(&reactor, ADDR).unwrap();
    idle(&mut monitor, "adapter_listener", listener.accept()).await;
    let client = Stream::connect(&reactor, ADDR).await.unwrap();
    let server = listener.accept().await.unwrap();
    idle(&mut monitor, "adapter_stream", server.read(&mut buffer)).await;
    debug_log(&format!(
        "[SSH1C] adapter_active_inventory={:?}",
        inventory()
    ));
    let before = sample(&mut monitor);
    let start = Instant::now();
    let mut bytes = 0;
    while start.elapsed() < MS(5500) {
        let sent = client.write(&[7; 4096]).await.unwrap();
        let mut left = sent;
        while left > 0 {
            let count = server.read(&mut buffer).await.unwrap();
            assert!(count > 0 && buffer[..count].iter().all(|byte| *byte == 7));
            left -= count;
        }
        bytes += sent as u64;
    }
    let elapsed = start.elapsed();
    matched(
        "adapter_transfer",
        before,
        sample(&mut monitor),
        bytes,
        elapsed,
    );
    drop((client, server));
    let mut times = vec![];
    for tag in 0..100u8 {
        let start = Instant::now();
        let client = Stream::connect(&reactor, ADDR).await.unwrap();
        let server = listener.accept().await.unwrap();
        times.push(start.elapsed().as_micros());
        assert_eq!(client.write(&[tag]).await.unwrap(), 1);
        let mut byte = [0];
        assert_eq!(server.read(&mut byte).await.unwrap(), 1);
        assert_eq!(byte, [tag]);
        assert_eq!(server.write(&byte).await.unwrap(), 1);
        assert_eq!(client.read(&mut byte).await.unwrap(), 1);
        assert_eq!(byte, [tag]);
        drop(client);
        assert_eq!(server.read(&mut byte).await.unwrap(), 0);
    }
    latency("adapter_connect", times);
    drop(listener);
    settle(initial).await;
    debug_log("[SSH1C] PASS");
}
