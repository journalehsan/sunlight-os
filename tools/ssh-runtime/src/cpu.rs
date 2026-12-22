use super::{exchange, Listener, Stream, ADDR};
use ssh_runtime::Reactor;
use std::time::{Duration, Instant};
use sunlight_ipc::{debug_log, netop::NetDiagnostic};
use sunlight_libc::net_bridge::diagnostic;
use sunlight_telemetry::Telemetry;
use tokio::time::{sleep, timeout};

const WINDOW: Duration = Duration::from_secs(62);
const SETTLE: Duration = Duration::from_secs(3);

pub(super) struct Sample {
    time: u64,
    counters: [u64; 7],
    net: [u64; 3],
    requests: u64,
}

pub(super) fn sample(monitor: &mut Telemetry) -> Sample {
    sample_for(monitor, sunlight_libc::getpid() as u32)
}

pub(super) fn sample_for(monitor: &mut Telemetry, process: u32) -> Sample {
    monitor.poll();
    let snapshot = monitor.snapshot();
    let tasks = &snapshot.procs[..snapshot.proc_count];
    let probe_ns = tasks.iter().filter(|task| task.tgid == process).map(|task| task.cpu_ticks).sum();
    let net_ns = tasks.iter().find(|task| task.name.starts_with(b"net_server\0")).unwrap().cpu_ticks;
    let cores = &snapshot.cpu_counters[..snapshot.cpu_count as usize];
    assert!(!cores.is_empty());
    Sample {
        requests: diagnostic(NetDiagnostic::GUEST_REQUESTS).unwrap(),
        time: snapshot.sample_time_ns,
        counters: [
            cores.iter().map(|core| core.busy_ns).sum(), probe_ns, net_ns,
            cores.iter().map(|core| core.timer_irqs).sum(),
            cores.iter().map(|core| core.wakeups).sum(),
            cores.iter().map(|core| core.ipc_wakeups).sum(),
            snapshot.net_rx_bytes + snapshot.net_tx_bytes,
        ],
        net: [
            NetDiagnostic::GUEST_PROGRESS_LOOPS,
            NetDiagnostic::GUEST_RECEIVE_TIMEOUTS,
            NetDiagnostic::GUEST_WAIT_REQUESTS,
        ].map(|selector| diagnostic(selector).unwrap()),
    }
}

pub(super) fn matched(label:&str, before: Sample, after: Sample, bytes:u64, elapsed: Duration) {
    let elapsed_ns = elapsed.as_nanos();
    let ns=after.time-before.time;
    let probe=after.counters[1]-before.counters[1];
    let service=after.counters[2]-before.counters[2];
    let waits=after.net[2]-before.net[2];
    let requests=after.requests-before.requests;
    let busy = after.counters[0] - before.counters[0];
    let wakes = after.counters[4] - before.counters[4];
    assert!(ns>=4_000_000_000);
    if bytes==0 {assert_eq!(waits,0);}
    debug_log(&format!("[SSH1C] {label} ns={ns} probe={probe} service={service} waits={waits} requests={requests} bytes={bytes} elapsed_ns={elapsed_ns} busy={busy} wakes={wakes}"));
}

fn record(label: &str, before: Sample, after: Sample, transfers: u64) {
    let period_ns = after.time.checked_sub(before.time).unwrap();
    assert!(period_ns >= if label == "active" { 5_000_000_000 } else { 60_000_000_000 });
    let counters = std::array::from_fn::<_, 7, _>(|index| after.counters[index] - before.counters[index]);
    let net = std::array::from_fn::<_, 3, _>(|index| after.net[index] - before.net[index]);
    debug_log(&format!(
        "[SSH1B-CPU] label={label} ns={period_ns} counters={counters:?} net={net:?} transfers={transfers}"
    ));
}

pub fn start() -> Telemetry {
    let mut monitor = Telemetry::init().unwrap();
    debug_log("[SSH1B-CPU] phase=baseline");
    std::thread::sleep(SETTLE);
    let before = sample(&mut monitor);
    std::thread::sleep(WINDOW);
    let after = sample(&mut monitor);
    record("baseline", before, after, 0);
    monitor
}

async fn inactive(monitor: &mut Telemetry) {
    use sunlight_ipc::{ipc_call_timeout, nameserver_lookup, IpcMsg, netop::{NetOp, NetStatus}};
    let cap = nameserver_lookup("net").unwrap();
    let request = |msg| {
        let reply = ipc_call_timeout(cap, msg, 1000).unwrap();
        assert_eq!(reply.words[1], NetStatus::OK);
        reply.words[0]
    };
    let id = request(IpcMsg::with_label(NetOp::SOCKET));
    assert_ne!(id, 0);
    for label in ["created", "bound"] {
        if label == "bound" {
            request(IpcMsg::with_label(NetOp::BIND).word(0, id)
                .word(1, u32::from_le_bytes(ADDR.ip().octets()) as u64)
                .word(2, ADDR.port() as u64));
        }
        debug_log(&format!("[SSH1B-CPU] phase={label}"));
        sleep(SETTLE).await;
        let before = sample(monitor);
        sleep(WINDOW).await;
        record(label, before, sample(monitor), 0);
    }
    request(IpcMsg::with_label(NetOp::CLOSE).word(0, id));
}

pub async fn run(mut monitor: Telemetry, soak: bool, full: bool) {
    debug_log("[SSH1B-CPU] phase=runtime");
    sleep(SETTLE).await;
    let before = sample(&mut monitor);
    sleep(WINDOW).await;
    let after = sample(&mut monitor);
    record("runtime", before, after, 0);
    if full {
        inactive(&mut monitor).await;
    }

    let reactor = Reactor::start();
    let listener = Listener::bind(&reactor, ADDR).unwrap();
    debug_log("[SSH1B-CPU] phase=listener");
    {
        let mut accept = std::pin::pin!(listener.accept());
        assert!(timeout(SETTLE, &mut accept).await.is_err());
        let before = sample(&mut monitor);
        assert!(timeout(WINDOW, &mut accept).await.is_err());
        let after = sample(&mut monitor);
        record("listener", before, after, 0);
    }

    let client = Stream::connect(&reactor, ADDR).await.unwrap();
    let server = listener.accept().await.unwrap();
    debug_log("[SSH1B-CPU] phase=established");
    {
        let mut buffer = [0];
        let mut read = std::pin::pin!(server.read(&mut buffer));
        assert!(timeout(SETTLE, &mut read).await.is_err());
        let before = sample(&mut monitor);
        let window = if soak { Duration::from_secs(902) } else { WINDOW };
        assert!(timeout(window, &mut read).await.is_err());
        let after = sample(&mut monitor);
        record("established", before, after, 0);
        if soak {
            assert_eq!(client.write(&[17]).await.unwrap(), 1);
            assert_eq!(timeout(SETTLE, &mut read).await.unwrap().unwrap(), 1);
        }
    }
    if soak {
        let mut byte = [0];
        for value in 1..=8 {
            let mut read = std::pin::pin!(client.read(&mut byte));
            assert!(timeout(SETTLE, &mut read).await.is_err());
            assert_eq!(server.write(&[value]).await.unwrap(), 1);
            assert_eq!(timeout(SETTLE, &mut read).await.unwrap().unwrap(), 1);
        }
        debug_log("[NET-PERF] resumed pending reads in both directions");
    }
    debug_log("[SSH1B-CPU] phase=active");
    let mut buffer = [0; 1024];
    let before = sample(&mut monitor);
    let deadline = Instant::now() + if full { WINDOW } else { Duration::from_secs(10) };
    let mut transfers = 0;
    while Instant::now() < deadline {
        let sent = client.write(&[0x5a; 4096]).await.unwrap();
        assert!(sent > 0);
        let mut completed = 0;
        while completed < sent {
            let read = server.read(&mut buffer).await.unwrap();
            assert!(read > 0 && buffer[..read].iter().all(|&byte| byte == 0x5a));
            completed += read;
        }
        assert_eq!(completed, sent);
        transfers += sent as u64;
        if full {
            let echoed = server.write(&buffer[..completed.min(buffer.len())]).await.unwrap();
            let mut received = 0;
            while received < echoed {
                let count = client.read(&mut buffer).await.unwrap();
                assert!(count > 0 && buffer[..count].iter().all(|&byte| byte == 0x5a));
                received += count;
            }
            assert_eq!(received, echoed);
            transfers += received as u64;
        }
    }
    let after = sample(&mut monitor);
    record("active", before, after, transfers);
    exchange(client, server, 0x5a).await;
    drop(listener);
    drop(reactor);

    debug_log("[SSH1B-CPU] phase=settled");
    timeout(Duration::from_secs(8), async {
        while super::counts() != [0; 3] {
            sleep(Duration::from_millis(100)).await;
        }
    }).await.unwrap();
    sleep(SETTLE).await;
    let before = sample(&mut monitor);
    sleep(WINDOW).await;
    let after = sample(&mut monitor);
    record("settled", before, after, 0);
    debug_log("[SSH1B-CPU] PASS");
}
