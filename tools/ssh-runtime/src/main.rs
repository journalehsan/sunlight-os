use ssh_runtime::{Listener, Stream};
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    time::{Duration, Instant},
};
use sunlight_ipc::{debug_log, netop::NetDiagnostic};
use sunlight_libc::net_bridge::diagnostic;
use tokio::time::{sleep, timeout};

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
        for cycle in 0..100 {
            let client = Stream::connect(&reactor, ADDR).await.unwrap();
            let server = listener.accept().await.unwrap();
            exchange(client, server, cycle).await;
            if cycle % 10 == 9 {
                debug_log(&format!(
                    "[SSH1A] sequential={} live={:?}",
                    cycle + 1,
                    counts()
                ));
            }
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
    timeout(MS(8000), async {
        while counts() != baseline {
            sleep(MS(100)).await;
        }
    })
    .await
    .unwrap();
    debug_log(&format!("[SSH1] restored={baseline:?}"));
}

#[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
#[no_mangle]
unsafe fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom::Error> {
    if len == 0 {
        return Ok(());
    }
    unsafe { dest.write_bytes(0, len) };
    if unsafe { sunlight_libc::std_runtime::sl_std_entropy(dest, len) } == 0 {
        Ok(())
    } else {
        Err(getrandom::Error::new_custom(0))
    }
}

fn main() {
    std::panic::set_hook(Box::new(|info| debug_log(&format!("[SSH1] {info}"))));
    let mut seed = [0; 32];
    #[cfg(all(target_os = "sunlightos", feature = "native-entropy-probe"))]
    getrandom::fill(&mut seed).expect("getrandom: native secure entropy unavailable");
    #[cfg(not(all(target_os = "sunlightos", feature = "native-entropy-probe")))]
    assert_eq!(
        unsafe { sunlight_libc::std_runtime::sl_std_entropy(seed.as_mut_ptr(), seed.len()) },
        0
    );
    sunlight_libc::secret_store::wipe(&mut seed);
    debug_log("[SSH1] entropy available");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    debug_log("[SSH1] Tokio initialized");
    let extended = std::env::args().skip(1).any(|arg| arg == "--extended");
    tokio::task::LocalSet::new().block_on(&runtime, async {
        timeout(MS(if extended { 60000 } else { 30000 }), run(extended))
            .await
            .unwrap()
    });
    drop(runtime);
    debug_log("[SSH1] PASS");
}
