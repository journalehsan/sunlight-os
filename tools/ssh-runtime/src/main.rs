use ssh_runtime::{Listener, Stream};
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    time::{Duration, Instant},
};
use sunlight_ipc::{debug_log, netop::NetDiagnostic};
use sunlight_libc::net_bridge::diagnostic;
use tokio::time::{sleep, timeout};

mod cpu;
#[cfg(all(target_os = "sunlightos", feature = "mio-probe"))]
mod mio_probe;
#[cfg(all(target_os = "sunlightos", feature = "matched-transfer"))]
mod matched_transfer;
mod socket_probe;

const ADDR: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 42222);
const MS: fn(u64) -> Duration = Duration::from_millis;

fn counts() -> [u64; 3] {
    [
        NetDiagnostic::SOCKET_LIVE,
        NetDiagnostic::LISTENER_LIVE,
        NetDiagnostic::STREAM_LIVE,
    ]
    .map(|selector| diagnostic(selector).unwrap())
}

fn inventory() -> [u64; 13] {
    [
        NetDiagnostic::SOCKET_LIVE,
        NetDiagnostic::LISTENER_LIVE,
        NetDiagnostic::STREAM_LIVE,
        NetDiagnostic::RX_BUFFERS_LIVE,
        NetDiagnostic::TX_BUFFERS_LIVE,
        NetDiagnostic::RX_BYTES_RESERVED,
        NetDiagnostic::TX_BYTES_RESERVED,
        NetDiagnostic::SOCKET_ALLOC_TOTAL,
        NetDiagnostic::SOCKET_RELEASE_TOTAL,
        NetDiagnostic::LISTENER_ALLOC_TOTAL,
        NetDiagnostic::LISTENER_RELEASE_TOTAL,
        NetDiagnostic::STREAM_ALLOC_TOTAL,
        NetDiagnostic::STREAM_RELEASE_TOTAL,
    ]
    .map(|selector| diagnostic(selector).unwrap())
}

async fn exchange(client: Stream, server: Stream, tag: u8) {
    let data = vec![tag; 8193];
    let mut sent = 0;
    let mut received = 0;
    let mut buf = [0; 1023];
    while received < data.len() {
        if sent == received {
            sent += client.write(&data[sent..]).await.unwrap();
            tokio::task::yield_now().await;
            assert!(sent <= received + 4096);
        }
        let size = server.read(&mut buf).await.unwrap();
        assert!(size > 0 && buf[..size] == data[received..received + size]);
        received += size;
    }
    assert_eq!(server.write(&[tag]).await.unwrap(), 1);
    assert_eq!(client.read(&mut buf).await.unwrap(), 1);
    assert_eq!(buf[0], tag);
    client.close().unwrap();
    assert_eq!(server.read(&mut buf).await.unwrap(), 0);
    server.close().unwrap();
}

async fn run(extended: bool) {
    let start = Instant::now();
    let task = tokio::spawn(sleep(MS(5000)));
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    sleep(MS(100)).await;
    let elapsed = start.elapsed().as_millis();
    debug_log(&format!("[SSH1] timer_ms={elapsed} cancelled"));
    assert!((100..=300).contains(&elapsed));
    let reactor = ssh_runtime::Reactor::start();
    let baseline = counts();
    let initial = inventory();
    debug_log(&format!("[SSH1B] inventory_initial={initial:?}"));
    let listener = Listener::bind(&reactor, ADDR).unwrap();
    debug_log("[SSH1] listening");
    let mut telemetry = sunlight_telemetry::Telemetry::init()
        .map_err(|error| debug_log(error))
        .ok();
    let sample = |monitor: &mut sunlight_telemetry::Telemetry| {
        if !monitor.poll() {
            return None;
        }
        let snap = monitor.snapshot();
        let pid = sunlight_ipc::getpid() as u32;
        let tasks = &snap.procs[..snap.proc_count];
        let leader = tasks.iter().find(|row| row.pid == pid)?;
        let cpu: u64 = tasks
            .iter()
            .filter(|row| row.tgid == leader.tgid)
            .map(|row| row.cpu_ticks)
            .sum();
        Some((snap.sample_time_ns, cpu))
    };
    let before = timeout(MS(3000), async {
        loop {
            if let Some(value) = telemetry.as_mut().and_then(sample) {
                break value;
            }
            sleep(MS(100)).await;
        }
    })
    .await
    .ok();
    if let Ok(result) = timeout(MS(2100), listener.accept()).await {
        panic!("unexpected accept: {:?}", result.err());
    }
    if let (Some((start, cpu)), Some((end, total))) = (before, telemetry.as_mut().and_then(sample))
    {
        if end > start && total >= cpu {
            debug_log(&format!(
                "[SSH1] idle cpu_ns={} wall_ns={}",
                total - cpu,
                end - start
            ));
        }
    }
    debug_log("[SSH1] idle accept cancelled");
    if extended {
        let mut connections = Vec::new();
        let mut exchanges = Vec::new();
        for cycle in 0..100 {
            let started = Instant::now();
            let client = Stream::connect(&reactor, ADDR).await.unwrap();
            let server = listener.accept().await.unwrap();
            connections.push(started.elapsed().as_micros());
            let started = Instant::now();
            exchange(client, server, cycle).await;
            exchanges.push(started.elapsed().as_micros());
            if cycle % 10 == 9 {
                debug_log(&format!(
                    "[SSH1A] sequential={} live={:?}",
                    cycle + 1,
                    counts()
                ));
            }
        }
        for (label, mut times) in [("connect_accept", connections), ("exchange_close", exchanges)] {
            times.sort_unstable();
            debug_log(&format!("[NET-PERF] {label} n=100 p50_us={} p95_us={}", times[49], times[94]));
        }
    }
    for cycle in 0..3 {
        let first = Stream::connect(&reactor, ADDR).await.unwrap();
        let left = listener.accept().await.unwrap();
        let second = Stream::connect(&reactor, ADDR).await.unwrap();
        let right = listener.accept().await.unwrap();
        let active = counts();
        assert!(active[2] >= baseline[2] + 4);
        let peer = tokio::task::spawn_local(exchange(first, left, cycle));
        exchange(second, right, cycle + 10).await;
        peer.await.unwrap();
        debug_log(&format!(
            "[SSH1] cycle={cycle} active={active:?} duplex partial eof"
        ));
    }
    drop(listener);
    if extended {
        let restarted = Listener::bind(&reactor, ADDR).unwrap();
        let client = Stream::connect(&reactor, ADDR).await.unwrap();
        let server = restarted.accept().await.unwrap();
        let mut byte = [0];
        assert!(timeout(MS(100), server.read(&mut byte)).await.is_err());
        exchange(client, server, 0x5a).await;
        drop(restarted);
        debug_log("[SSH1B] listener restarted; cancelled read preserved stream; peer EOF verified");
    }
    timeout(MS(8000), async {
        while counts() != baseline {
            sleep(MS(100)).await;
        }
    })
    .await
    .unwrap();
    let final_inventory = inventory();
    assert_eq!(initial[..7], final_inventory[..7]);
    for index in [7, 9, 11] {
        assert_eq!(
            final_inventory[index] - initial[index],
            final_inventory[index + 1] - initial[index + 1]
        );
    }
    debug_log(&format!("[SSH1B] inventory_final={final_inventory:?}"));
    debug_log(&format!("[SSH1] restored={baseline:?}"));
}

#[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
#[no_mangle]
unsafe fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom::Error> {
    if len == 0 {
        return Ok(());
    }
    unsafe { dest.write_bytes(0, len) };
    let buffer = unsafe { std::slice::from_raw_parts_mut(dest, len) };
    if sunlight_libc::getrandom(buffer, 0) == len as isize {
        Ok(())
    } else {
        Err(getrandom::Error::new_custom(0))
    }
}

#[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
fn stats() -> [u64; 2] {
    use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, IpcMsg, RandMsg};
    let cap = nameserver_lookup_timeout("rand", 1000).unwrap();
    let reply = ipc_call_timeout(cap, IpcMsg::with_label(RandMsg::STATS), 1000).unwrap();
    assert_eq!(reply.label, RandMsg::REPLY);
    assert_eq!(reply.words[0], 1);
    [reply.words[1], reply.words[2]]
}

#[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
fn concurrent_entropy() {
    const WORKERS: usize = 4;
    const REQUESTS: usize = 64;
    let barrier = std::sync::Barrier::new(WORKERS);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                let mut seed = [0; 33];
                barrier.wait();
                for _ in 0..REQUESTS {
                    getrandom::fill(&mut seed).expect("worker secure entropy unavailable");
                    sunlight_libc::secret_store::wipe(&mut seed);
                }
            });
        }
    });
    debug_log("[SSH1B] getrandom workers=4 requests=256 bytes_per_request=33 joined=4");
}

fn main() {
    std::panic::set_hook(Box::new(|info| debug_log(&format!("[SSH1] {info}"))));
    let (argc, argv, _) = sunlight_libc::std_runtime::startup_args();
    let mut args = [""; 4];
    let count = unsafe { sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, 128) };
    debug_log(&format!("[SSH1B] argv={:?}", &args[..count]));
    #[cfg(all(target_os = "sunlightos", feature = "matched-transfer"))]
    if let Some(backend) = args.iter().find_map(|arg| arg.strip_prefix("--matched=")) {
        matched_transfer::run(backend);
        return;
    }
    if args.contains(&"--dns") {
        let name = b"example.com";
        let cap = sunlight_ipc::nameserver_lookup("net").unwrap();
        let mut request = sunlight_ipc::IpcMsg::with_label(sunlight_ipc::netop::NetOp::RESOLVE)
            .word(0, name.len() as u64);
        for (index, chunk) in name.chunks(8).enumerate() {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            request = request.word(index + 1, u64::from_le_bytes(word));
        }
        let reply = sunlight_ipc::ipc_call_timeout(cap, request, 8000).unwrap();
        assert_eq!(reply.label, request.label);
        assert_ne!(reply.words[0], 0);
        debug_log(&format!(
            "[SSH1E-DNS] example.com -> {} PASS",
            Ipv4Addr::from((reply.words[0] as u32).to_le_bytes())
        ));
        return;
    }
    #[cfg(all(target_os = "sunlightos", feature = "mio-probe"))]
    if args.contains(&"--mio") || args.contains(&"--mio-soak") {
        mio_probe::run(args.contains(&"--mio-soak"));
        return;
    }
    #[cfg(all(target_os = "sunlightos", feature = "mio-probe"))]
    if args.contains(&"--mio-lifecycle") {
        mio_probe::lifecycle();
        return;
    }
    #[cfg(all(target_os = "sunlightos", feature = "mio-probe"))]
    if args.contains(&"--mio-overhead") {
        mio_probe::overhead();
        return;
    }
    #[cfg(all(target_os = "sunlightos", feature = "mio-probe"))]
    if args.contains(&"--mio-terminate") || args.contains(&"--mio-terminate-check") {
        mio_probe::termination(args.contains(&"--mio-terminate-check"));
        return;
    }
    let extended = args.contains(&"--extended");
    let soak = args.contains(&"--soak");
    let full = args.contains(&"--full-cpu");
    let measure = args.contains(&"--measure-cpu") || soak || full;
    let mut seed = [0; 32];
    #[cfg(feature = "native-entropy-probe")]
    if args.contains(&"--rand-unavailable") {
        seed.fill(0xa5);
        assert_eq!(getrandom::fill(&mut seed), Err(getrandom::Error::new_custom(0)));
        assert_eq!(seed, [0; 32]);
        debug_log("[SSH1B] service unavailable error and wipe PASS");
        return;
    }
    #[cfg(feature = "native-entropy-probe")]
    let initial = stats();
    #[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
    getrandom::fill(&mut seed).expect("getrandom: native secure entropy unavailable");
    #[cfg(not(all(target_os = "sunlightos", feature = "native-entropy-probe")))]
    assert_eq!(
        unsafe { sunlight_libc::std_runtime::sl_std_entropy(seed.as_mut_ptr(), seed.len()) },
        0
    );
    sunlight_libc::secret_store::wipe(&mut seed);
    debug_log("[SSH1] entropy available");
    assert_eq!((sunlight_libc::getuid(), sunlight_libc::getgid()), (1000, 1000));
    let pid = sunlight_libc::getpid();
    assert_ne!(pid, 0);
    assert_eq!(pid, sunlight_ipc::getpid());
    let mut store = sunlight_libc::secret_store::SecretStore::new();
    assert_eq!(
        store.load(sunlight_libc::secret_store::SecretFileOptions::system(
            b"/etc/sunlight/ssh1b-absent"
        ), &mut [0; 32], |_| true),
        Err(sunlight_libc::secret_store::SecretStoreError::PermissionDenied)
    );
    debug_log(&format!("[SSH1B] native pid={pid} uid=1000 gid=1000 SecretStore ownership gate PASS"));
    #[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
    concurrent_entropy();
    #[cfg(feature = "native-entropy-probe")]
    {
        let end = stats();
        debug_log(&format!("[SSH1B] rand_service requests,bytes={initial:?}->{end:?}"));
        assert_eq!([end[0]-initial[0], end[1]-initial[1]], [513, 8480]);
    }
    let monitor = measure.then(cpu::start);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    debug_log("[SSH1] Tokio initialized");
    tokio::task::LocalSet::new().block_on(&runtime, async {
        if args.contains(&"--socket2") {
            socket_probe::run().await;
            return;
        }
        if let Some(monitor) = monitor {
            cpu::run(monitor, soak, full).await;
            return;
        }
        timeout(MS(if extended { 60000 } else { 30000 }), run(extended))
            .await
            .unwrap()
    });
    drop(runtime);
    debug_log("[SSH1] PASS");
}
