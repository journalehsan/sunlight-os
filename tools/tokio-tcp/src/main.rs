use std::io::{self, ErrorKind};
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::{oneshot, Barrier};
use tokio::time::{sleep, timeout};

const DEADLINE: Duration = Duration::from_secs(15);
const LOCAL: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 0);

#[cfg(target_os = "sunlightos")]
mod evidence {
    use super::*;
    use sunlight_ipc::netop::NetDiagnostic as Net;

    fn sample(key: u64) -> u64 {
        sunlight_libc::net_bridge::diagnostic(key).expect("network diagnostics unavailable")
    }

    pub async fn settle(expected: u64) {
        timeout(DEADLINE, async {
            while sample(Net::SOCKET_LIVE) != expected {
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("native sockets did not settle");
    }

    pub fn metrics(phase: &str) {
        println!(
            "[SSH1E] {phase} sockets={} waiters={} alloc={} release={} rx_bytes={} tx_bytes={}",
            sample(Net::SOCKET_LIVE),
            sample(Net::GUEST_WAITERS_LIVE),
            sample(Net::SOCKET_ALLOC_TOTAL),
            sample(Net::SOCKET_RELEASE_TOTAL),
            sample(Net::RX_BYTES_RESERVED),
            sample(Net::TX_BYTES_RESERVED)
        );
    }

    pub fn idle_counts() -> (u64, u64) {
        (
            sample(Net::GUEST_WAIT_REQUESTS),
            sample(Net::GUEST_REQUESTS),
        )
    }

    pub fn observe_steady_idle() -> (u64, u64) {
        let start = Instant::now();
        while sample(Net::GUEST_WAITERS_LIVE) == 0 {
            assert!(start.elapsed() < DEADLINE, "no parked network waiter");
            std::thread::sleep(Duration::from_millis(10));
        }
        let before = idle_counts();
        std::thread::sleep(Duration::from_secs(12));
        let after = idle_counts();
        assert_eq!(sample(Net::GUEST_WAITERS_LIVE), 1);
        (after.0 - before.0, after.1 - before.1)
    }

    pub fn verify_runtime_drop() {
        assert_eq!(sample(Net::SOCKET_LIVE), 0);
        assert_eq!(sample(Net::GUEST_WAITERS_LIVE), 0);
        assert_eq!(
            sample(Net::SOCKET_ALLOC_TOTAL),
            sample(Net::SOCKET_RELEASE_TOTAL)
        );
        metrics("after_runtime_drop");
    }
}

#[cfg(not(target_os = "sunlightos"))]
mod evidence {
    pub async fn settle(_: u64) {}
    pub fn metrics(_: &str) {}
    pub fn idle_counts() -> (u64, u64) {
        (0, 0)
    }
    pub fn observe_steady_idle() -> (u64, u64) {
        std::thread::sleep(Duration::from_secs(12));
        (0, 0)
    }
    pub fn verify_runtime_drop() {}
}

async fn pair(listener: &TcpListener) -> io::Result<(TcpStream, TcpStream)> {
    let (client, accepted) = tokio::try_join!(
        TcpStream::connect(listener.local_addr()?),
        listener.accept()
    )?;
    Ok((client, accepted.0))
}

async fn exchange(mut client: TcpStream, mut peer: TcpStream, tag: u8) -> io::Result<()> {
    client.write_all(&[tag, tag ^ 0xff]).await?;
    client.shutdown().await?;
    let mut payload = [0; 2];
    peer.read_exact(&mut payload).await?;
    assert_eq!(payload, [tag, tag ^ 0xff]);
    assert_eq!(peer.read(&mut [0]).await?, 0);
    peer.write_all(&payload).await?;
    peer.shutdown().await?;
    client.read_exact(&mut payload).await?;
    assert_eq!(payload, [tag, tag ^ 0xff]);
    assert_eq!(client.read(&mut [0]).await?, 0);
    Ok(())
}

async fn concurrent(listener: &TcpListener, count: usize) -> io::Result<()> {
    let barrier = Arc::new(Barrier::new(count + 1));
    let address = listener.local_addr()?;
    let mut clients = Vec::new();
    for tag in 0..count as u8 {
        let barrier = barrier.clone();
        clients.push(tokio::spawn(async move {
            let mut conn = TcpStream::connect(address).await?;
            barrier.wait().await;
            conn.write_all(&[tag]).await?;
            assert_eq!(conn.read_u8().await?, tag ^ 0xff);
            conn.shutdown().await
        }));
    }

    let mut peers = Vec::new();
    for _ in 0..count {
        peers.push(listener.accept().await?.0);
    }
    evidence::metrics("concurrent_live");
    barrier.wait().await;
    let mut seen = vec![false; count];
    for mut peer in peers {
        let tag = peer.read_u8().await?;
        assert!(!std::mem::replace(&mut seen[tag as usize], true));
        peer.write_all(&[tag ^ 0xff]).await?;
        peer.shutdown().await?;
    }
    for client in clients {
        client.await.map_err(io::Error::other)??;
    }
    println!("[SSH1E] concurrent={count} PASS");
    Ok(())
}

async fn transfer(listener: &TcpListener) -> io::Result<()> {
    let (client, mut peer) = pair(listener).await?;
    let (mut reader, mut writer) = client.into_split();
    let block: Vec<u8> = (0..65_536).map(|index| (index % 251) as u8).collect();
    writer.writable().await?;
    let mut accepted = 0;
    let mut partial = false;
    loop {
        match writer.try_write(&block[accepted % 251..]) {
            Ok(count) => {
                assert!(count > 0);
                partial |= count < block.len() - accepted % 251;
                accepted += count;
                assert!(accepted <= 32 * 1024 * 1024, "backpressure not observed");
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => break,
            Err(err) => return Err(err),
        }
    }
    assert!(accepted > 0);
    let total = accepted + 2 * 1024 * 1024;
    let start = Instant::now();
    let (_, _) = tokio::try_join!(
        async {
            let mut offset = accepted;
            while offset < total {
                let phase = offset % 251;
                let count = (total - offset).min(4096);
                writer.write_all(&block[phase..phase + count]).await?;
                offset += count;
            }
            writer.shutdown().await?;
            assert_eq!(reader.read_u8().await?, 0xa5);
            Ok::<_, io::Error>(())
        },
        async {
            let mut offset = 0;
            let mut buf = [0; 1024];
            while offset < total {
                let count = peer.read(&mut buf).await?;
                assert!(count > 0);
                for (index, byte) in buf[..count].iter().enumerate() {
                    assert_eq!(*byte, ((offset + index) % 251) as u8);
                }
                offset += count;
            }
            assert_eq!(offset, total);
            assert_eq!(peer.read(&mut [0]).await?, 0);
            peer.write_u8(0xa5).await?;
            peer.shutdown().await
        }
    )?;
    println!(
        "[SSH1E] transfer bytes={total} elapsed_ms={} queued={accepted} partial={partial} backpressure=PASS",
        start.elapsed().as_millis()
    );
    Ok(())
}

async fn cancellation(listener: &TcpListener) -> io::Result<()> {
    tokio::select! {
        biased;
        result = listener.accept() => panic!("unexpected accept: {result:?}"),
        () = sleep(Duration::from_millis(70)) => {}
    }
    let (mut client, peer) = pair(listener).await?;
    let (mut reader, mut writer) = peer.into_split();
    let (started, pending) = oneshot::channel();
    let task = tokio::spawn(async move {
        started.send(()).unwrap();
        reader.read_u8().await
    });
    pending.await.map_err(io::Error::other)?;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(timeout(Duration::from_millis(70), client.read_u8())
        .await
        .is_err());
    writer.write_u8(42).await?;
    assert_eq!(client.read_u8().await?, 42);
    writer.shutdown().await?;
    assert_eq!(client.read(&mut [0]).await?, 0);

    let (send, receive) = oneshot::channel();
    let worker = std::thread::spawn(|| send.send(77).unwrap());
    assert_eq!(receive.await.map_err(io::Error::other)?, 77);
    worker.join().unwrap();
    println!("[SSH1E] cancellation timer recovery cross_thread_wakeup PASS");
    Ok(())
}

async fn conversions() -> io::Result<()> {
    let socket = TcpSocket::new_v4()?;
    socket.bind(LOCAL.into())?;
    let std_listener = socket.listen(32)?.into_std()?;
    let listener = TcpListener::from_std(std_listener)?;
    let target = listener.local_addr()?;
    let (conn, _) = tokio::try_join!(TcpSocket::new_v4()?.connect(target), listener.accept())?;
    drop(TcpStream::from_std(conn.into_std()?)?);

    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
    socket.set_nonblocking(true)?;
    let socket = TcpSocket::from_std_stream(socket.into());
    let (mut conn, (peer, _)) = tokio::try_join!(socket.connect(target), listener.accept())?;
    assert_eq!(
        peer.try_read(&mut [0]).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    conn.write_u8(63).await?;
    peer.readable().await?;
    let mut peer = TcpStream::from_std(peer.into_std()?)?;
    assert_eq!(peer.read_u8().await?, 63);
    exchange(conn, peer, 96).await?;
    println!("[SSH1E] socket2/std/Tokio ownership conversions PASS");
    Ok(())
}

async fn run(soak: bool) -> io::Result<()> {
    evidence::settle(0).await;
    evidence::metrics("start");
    timeout(DEADLINE, conversions()).await??;
    evidence::settle(0).await;
    let listener = TcpListener::bind(LOCAL).await?;
    let address = listener.local_addr()?;
    let mut latencies = Vec::new();
    for cycle in 0..100 {
        let start = Instant::now();
        let (client, peer) = timeout(DEADLINE, pair(&listener)).await??;
        latencies.push(start.elapsed().as_micros());
        timeout(DEADLINE, exchange(client, peer, cycle)).await??;
        if cycle % 16 == 15 {
            evidence::settle(1).await;
        }
    }
    evidence::settle(1).await;
    latencies.sort_unstable();
    println!(
        "[SSH1E] 100 cycles p50_us={} p95_us={} PASS",
        latencies[49], latencies[94]
    );
    for count in [1, 4, 8, 16, 32] {
        timeout(DEADLINE, concurrent(&listener, count)).await??;
        evidence::settle(1).await;
    }
    timeout(DEADLINE, transfer(&listener)).await??;
    timeout(DEADLINE, cancellation(&listener)).await??;

    if soak {
        let (mut client, mut peer) = timeout(DEADLINE, pair(&listener)).await??;
        tokio::select! {
            biased;
            result = peer.read_u8() => panic!("unexpected idle read: {result:?}"),
            () = async {
                sleep(Duration::from_millis(200)).await;
                evidence::metrics("soak_start");
                #[cfg(target_os = "sunlightos")]
                sunlight_ipc::debug_log("[SSH1E] established idle sample started");
                let before = evidence::idle_counts();
                let start = Instant::now();
                sleep(Duration::from_secs(900)).await;
                assert!(start.elapsed() >= Duration::from_secs(900));
                let after = evidence::idle_counts();
                println!("[SSH1E] idle_wait_delta={} idle_request_delta={}", after.0 - before.0, after.1 - before.1);
                evidence::metrics("soak_end");
            } => {}
        }
        client.write_u8(99).await?;
        assert_eq!(timeout(DEADLINE, peer.read_u8()).await??, 99);
        exchange(client, peer, 97).await?;
        println!("[SSH1E] established_idle_seconds=900 PASS");
    }

    drop(listener);
    evidence::settle(0).await;
    let error = timeout(DEADLINE, TcpStream::connect(address))
        .await?
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ConnectionRefused);
    evidence::settle(0).await;
    let socket = TcpSocket::new_v4()?;
    #[cfg(not(target_os = "sunlightos"))]
    socket.set_reuseaddr(true)?;
    socket.bind(address)?;
    let listener = socket.listen(32)?;
    let (client, peer) = timeout(DEADLINE, pair(&listener)).await??;
    timeout(DEADLINE, exchange(client, peer, 98)).await??;
    drop(listener);
    evidence::settle(0).await;
    evidence::metrics("final");
    println!("[SSH1E] refusal restart PASS");
    Ok(())
}

fn pending_drop() -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime
        .block_on(async {
            let listener = TcpListener::bind(LOCAL).await?;
            let (started, pending) = oneshot::channel();
            tokio::spawn(async move {
                started.send(()).unwrap();
                listener.accept().await
            });
            pending.await?;
            sleep(Duration::from_millis(70)).await;
            Ok::<_, Box<dyn std::error::Error>>(())
        })
        .map_err(|error| io::Error::other(error.to_string()))?;
    drop(runtime);
    evidence::verify_runtime_drop();
    println!("[SSH1E] pending accept runtime destruction PASS");
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn current(soak: bool) -> io::Result<()> {
    run(soak).await
}

#[cfg(not(target_os = "sunlightos"))]
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn multi(soak: bool) -> io::Result<()> {
    run(soak).await
}

#[cfg(target_os = "sunlightos")]
fn options() -> (bool, bool, bool) {
    let (argc, argv, _) = sunlight_libc::std_runtime::startup_args();
    let mut args = [""; 4];
    let count = unsafe { sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, 128) };
    let args = &args[..count];
    (
        args.contains(&"--soak"),
        args.contains(&"--multi"),
        args.contains(&"--connect-timeout"),
    )
}

#[cfg(not(target_os = "sunlightos"))]
fn options() -> (bool, bool, bool) {
    let args: Vec<_> = std::env::args().collect();
    (
        args.iter().any(|arg| arg == "--soak"),
        args.iter().any(|arg| arg == "--multi"),
        args.iter().any(|arg| arg == "--connect-timeout"),
    )
}

#[tokio::main(flavor = "current_thread")]
async fn connect_timeout() -> io::Result<()> {
    let address = "192.0.2.1:42424".parse::<std::net::SocketAddr>().unwrap();
    let limit = Duration::from_secs(2);
    let start = Instant::now();
    let result = timeout(limit, TcpStream::connect(address)).await;
    assert!(
        result.is_err(),
        "expected a stalled connect, got {result:?}"
    );
    assert!(start.elapsed() >= limit);
    evidence::settle(0).await;
    let listener = TcpListener::bind(LOCAL).await?;
    let (client, mut peer) = timeout(DEADLINE, pair(&listener)).await??;
    let (done, steady) = oneshot::channel();
    let observer = std::thread::spawn(move || {
        done.send(evidence::observe_steady_idle()).unwrap();
    });
    let (waits, requests) = tokio::select! {
        biased;
        result = peer.read_u8() => panic!("unexpected idle read: {result:?}"),
        result = steady => result.map_err(io::Error::other)?,
    };
    observer.join().unwrap();
    assert_eq!((waits, requests), (0, 0));
    println!("[SSH1E] timer_free_idle_seconds=12 waits={waits} requests={requests} PASS");
    timeout(DEADLINE, exchange(client, peer, 99)).await??;
    drop(listener);
    evidence::settle(0).await;
    println!("[SSH1E] stalled connect timed out; loopback recovered PASS");
    Ok(())
}

#[cfg(target_os = "sunlightos")]
fn verify_native_flavors() -> io::Result<()> {
    assert_eq!(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap_err()
            .kind(),
        ErrorKind::Unsupported
    );
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()?;
    assert_eq!(
        rt.block_on(async {
            tokio::spawn(async {
                sleep(Duration::from_millis(50)).await;
                42
            })
            .await
            .unwrap()
        }),
        42
    );
    drop(rt);
    println!("[SSH1E] multi-thread I/O rejected and compute/timer runtime PASS");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (soak, multithread, stalled) = options();
    if stalled {
        connect_timeout()?;
        return Ok(());
    }
    if multithread {
        #[cfg(not(target_os = "sunlightos"))]
        multi(soak)?;
        #[cfg(target_os = "sunlightos")]
        verify_native_flavors()?;
    } else {
        current(soak)?;
    }
    pending_drop()?;
    println!("[SSH1E] PASS");
    Ok(())
}
