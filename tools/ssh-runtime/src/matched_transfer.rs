use mio::{Events, Interest, Poll, Token};
use socket2::{Domain, Protocol, Socket, Type};
use ssh_runtime::{Listener, Reactor, Stream};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::{Duration, Instant};
use sunlight_ipc::{debug_log, netop::NetDiagnostic as Net};
use sunlight_libc::net_bridge::diagnostic;
use sunlight_telemetry::Telemetry;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const ADDRESS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 42300);
const CHUNK: usize = 4096;
const ROUNDS: usize = 1024;
const IDLE: Duration = Duration::from_secs(12);
const DEADLINE: Duration = Duration::from_secs(10);

struct Snapshot {
    time: u64,
    probe: u64,
    service: u64,
    switches: u64,
    wait: u64,
    requests: u64,
    polls: u64,
    notifications: u64,
    mapped_kib: u32,
    threads: usize,
}

fn snapshot(telemetry: &mut Telemetry) -> Snapshot {
    let tgid = sunlight_libc::getpid() as u32;
    let start = Instant::now();
    loop {
        telemetry.poll();
        let system = telemetry.snapshot();
        let tasks = &system.procs[..system.proc_count];
        if let Some(service) = tasks
            .iter()
            .find(|task| task.name.starts_with(b"net_server\0"))
        {
            let probe = tasks.iter().filter(|task| {
                task.tgid == tgid || (task.ppid == tgid && task.name.starts_with(b"native-c.elf\0"))
            });
            if let Some(mapped_kib) = probe.clone().map(|task| task.mem_kb).max() {
                let (polls, notifications) = mio::native_poll_counts();
                let switches = system.cpu_telemetry.cores[..system.cpu_count as usize]
                    .iter()
                    .map(|core| core.context_switches)
                    .sum();
                return Snapshot {
                    time: system.sample_time_ns,
                    probe: probe.clone().map(|task| task.cpu_ticks).sum(),
                    service: service.cpu_ticks,
                    switches,
                    wait: diagnostic(Net::GUEST_WAIT_REQUESTS).unwrap(),
                    requests: diagnostic(Net::GUEST_REQUESTS).unwrap(),
                    polls,
                    notifications,
                    mapped_kib,
                    threads: probe.map(|task| task.metrics.threads as usize).sum(),
                };
            }
        }
        assert!(
            start.elapsed() < DEADLINE,
            "telemetry did not publish process rows"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn record(backend: &str, phase: &str, first: &Snapshot, last: &Snapshot, elapsed: Duration) {
    debug_log(&format!(
        "[SSH1E-PERF] backend={backend} phase={phase} elapsed_us={} sample_ns={} probe_ns={} service_ns={} switches={} waits={} requests={} polls={} notifications={} mapped_kib={} threads={}",
        elapsed.as_micros(), last.time - first.time, last.probe - first.probe,
        last.service - first.service, last.switches - first.switches, last.wait - first.wait,
        last.requests - first.requests, last.polls - first.polls,
        last.notifications - first.notifications, last.mapped_kib, last.threads,
    ));
}

fn socket_pair() -> io::Result<(Socket, Socket)> {
    let listener = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    listener.bind(&ADDRESS.into())?;
    listener.listen(4)?;
    let client = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    client.connect_timeout(&ADDRESS.into(), DEADLINE)?;
    let peer = listener.accept()?.0;
    client.set_read_timeout(Some(DEADLINE))?;
    peer.set_read_timeout(Some(DEADLINE))?;
    Ok((client, peer))
}

struct Selector {
    poll: Poll,
    events: Events,
}

impl Selector {
    fn poll(&mut self, time: Duration) -> io::Result<()> {
        self.poll.poll(&mut self.events, Some(time))
    }
}

enum Endpoint {
    Adapter(Stream),
    Socket2(Socket),
    Mio(mio::net::TcpStream),
    Tokio(tokio::net::TcpStream),
}

impl Endpoint {
    async fn read(
        &mut self,
        buffer: &mut [u8],
        selector: &mut Option<Selector>,
    ) -> io::Result<usize> {
        match self {
            Self::Adapter(stream) => stream.read(buffer).await,
            Self::Socket2(stream) => stream.read(buffer),
            Self::Tokio(stream) => stream.read(buffer).await,
            Self::Mio(stream) => loop {
                match stream.read(buffer) {
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        let selector = selector.as_mut().unwrap();
                        selector.poll(DEADLINE)?;
                        if selector.events.is_empty() {
                            return Err(ErrorKind::TimedOut.into());
                        }
                    }
                    result => return result,
                }
            },
        }
    }

    async fn write(&mut self, buffer: &[u8], selector: &mut Option<Selector>) -> io::Result<usize> {
        match self {
            Self::Adapter(stream) => stream.write(buffer).await,
            Self::Socket2(stream) => stream.write(buffer),
            Self::Tokio(stream) => stream.write(buffer).await,
            Self::Mio(stream) => loop {
                match stream.write(buffer) {
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        let selector = selector.as_mut().unwrap();
                        selector.poll(DEADLINE)?;
                        if selector.events.is_empty() {
                            return Err(ErrorKind::TimedOut.into());
                        }
                    }
                    result => return result,
                }
            },
        }
    }
}

async fn measure(backend: &str, monitor: &mut Telemetry, baseline: Snapshot) -> io::Result<()> {
    let mut selector = None;
    let (mut client, mut peer) = match backend {
        "adapter" => {
            let reactor = Reactor::start();
            let listener = Listener::bind(&reactor, ADDRESS)?;
            let (client, peer) = tokio::time::timeout(DEADLINE, async {
                tokio::try_join!(Stream::connect(&reactor, ADDRESS), listener.accept())
            })
            .await??;
            (Endpoint::Adapter(client), Endpoint::Adapter(peer))
        }
        "socket2" => {
            let (client, peer) = socket_pair()?;
            (Endpoint::Socket2(client), Endpoint::Socket2(peer))
        }
        "mio" => {
            let (client, peer) = socket_pair()?;
            client.set_nonblocking(true)?;
            peer.set_nonblocking(true)?;
            let mut client = mio::net::TcpStream::from_std(client.into());
            let mut peer = mio::net::TcpStream::from_std(peer.into());
            let poll = Poll::new()?;
            let interests = Interest::READABLE | Interest::WRITABLE;
            poll.registry().register(&mut client, Token(1), interests)?;
            poll.registry().register(&mut peer, Token(2), interests)?;
            selector = Some(Selector {
                poll,
                events: Events::with_capacity(16),
            });
            (Endpoint::Mio(client), Endpoint::Mio(peer))
        }
        "tokio" => {
            let listener = tokio::net::TcpListener::bind(ADDRESS).await?;
            let (client, (peer, _)) = tokio::time::timeout(DEADLINE, async {
                tokio::try_join!(tokio::net::TcpStream::connect(ADDRESS), listener.accept())
            })
            .await??;
            (Endpoint::Tokio(client), Endpoint::Tokio(peer))
        }
        _ => return Err(ErrorKind::InvalidInput.into()),
    };
    let mut buffer = [0; CHUNK];
    let mut payload = [0; CHUNK];
    let mut total_reads = 0;
    let mut total_writes = 0;
    let mut latency = Vec::with_capacity(ROUNDS);
    if let Some(selector) = &mut selector {
        selector.poll(Duration::ZERO)?;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut idle_first = snapshot(monitor);
    let mut idle_start = Instant::now();
    match &mut peer {
        Endpoint::Socket2(peer) => {
            peer.set_read_timeout(Some(IDLE))?;
            assert_eq!(
                peer.read(&mut buffer).unwrap_err().kind(),
                ErrorKind::TimedOut
            );
            peer.set_read_timeout(Some(DEADLINE))?;
        }
        Endpoint::Mio(_) => {
            let selector = selector.as_mut().unwrap();
            selector.poll(IDLE)?;
            assert!(selector.events.is_empty());
        }
        _ => {
            tokio::select! {
                biased;
                result = peer.read(&mut buffer, &mut selector) => panic!("unexpected idle read: {result:?}"),
                () = async {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    idle_first = snapshot(monitor);
                    idle_start = Instant::now();
                    tokio::time::sleep(IDLE).await;
                } => {}
            }
        }
    }
    let idle_last = snapshot(monitor);
    record(
        backend,
        "idle",
        &idle_first,
        &idle_last,
        idle_start.elapsed(),
    );
    debug_log(&format!(
        "[SSH1E-PERF] backend={backend} baseline_kib={} idle_kib={} baseline_threads={} idle_threads={}",
        baseline.mapped_kib, idle_last.mapped_kib, baseline.threads, idle_last.threads,
    ));
    let active_first = snapshot(monitor);
    let active_start = Instant::now();
    for round in 0..ROUNDS {
        let start = Instant::now();
        for (index, byte) in payload.iter_mut().enumerate() {
            *byte = ((round + index) % 251) as u8;
        }
        for reverse in [false, true] {
            let (sender, receiver) = if reverse {
                (&mut peer, &mut client)
            } else {
                (&mut client, &mut peer)
            };
            let mut offset = 0;
            while offset < CHUNK {
                let count = sender.write(&payload[offset..], &mut selector).await?;
                assert!(count > 0);
                offset += count;
                total_writes += 1;
            }
            let mut offset = 0;
            while offset < CHUNK {
                let count = receiver
                    .read(
                        &mut buffer[offset..(offset + 1024).min(CHUNK)],
                        &mut selector,
                    )
                    .await?;
                assert!(count > 0);
                offset += count;
                total_reads += 1;
            }
            assert_eq!(payload, buffer);
        }
        latency.push(start.elapsed().as_micros());
    }
    let elapsed = active_start.elapsed();
    let active_last = snapshot(monitor);
    record(backend, "active", &active_first, &active_last, elapsed);
    latency.sort_unstable();
    let bytes = CHUNK * ROUNDS * 2;
    debug_log(&format!(
        "[SSH1E-PERF] backend={backend} bytes={bytes} reads={total_reads} writes={total_writes} rtt_p50_us={} rtt_p95_us={}",
        latency[(ROUNDS - 1) / 2], latency[(ROUNDS * 95).div_ceil(100) - 1],
    ));
    drop((client, peer));
    tokio::time::timeout(DEADLINE, async {
        while diagnostic(Net::SOCKET_LIVE).unwrap() != 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await?;
    assert_eq!(diagnostic(Net::GUEST_WAITERS_LIVE).unwrap(), 0);
    Ok(())
}

pub(super) fn run(backend: &str) {
    let mut monitor = Telemetry::init().unwrap();
    let baseline = snapshot(&mut monitor);
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_time();
    if backend == "tokio" {
        builder.enable_io();
    }
    let runtime = builder.build().unwrap();
    let local = tokio::task::LocalSet::new();
    local
        .block_on(&runtime, measure(backend, &mut monitor, baseline))
        .unwrap();
    drop(local);
    drop(runtime);
    debug_log(&format!("[SSH1E-PERF] backend={backend} PASS"));
}
