#[cfg(target_os = "sunlightos")]
use sunlight_ipc::netop::NetDiagnostic as Net;

pub struct Samples {
    #[cfg(target_os = "sunlightos")]
    monitor: Box<sunlight_telemetry::Telemetry>,
}

pub type Cpu = (u64, u64, u64);

#[cfg(target_os = "sunlightos")]
fn net(selector: u64) -> u64 {
    sunlight_libc::net_bridge::diagnostic(selector).expect("net diagnostics")
}

impl Samples {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "sunlightos")]
            monitor: Box::new(sunlight_telemetry::Telemetry::init().expect("telemetry")),
        }
    }

    pub fn record(&mut self, phase: &str) {
        #[cfg(target_os = "sunlightos")]
        {
            self.monitor.poll();
            let snapshot = self.monitor.snapshot();
            let pid = sunlight_libc::getpid() as u32;
            let mapped = snapshot.procs[..snapshot.proc_count]
                .iter()
                .find(|task| task.pid == pid)
                .map(|task| task.metrics.mapped_bytes);
            evidence!(
                "[SSH1G] {phase} mapped_bytes={mapped:?} sockets={} waiters={} alloc={} free={} reserved_rx={} reserved_tx={}",
                net(Net::SOCKET_LIVE),
                net(Net::GUEST_WAITERS_LIVE),
                net(Net::SOCKET_ALLOC_TOTAL),
                net(Net::SOCKET_RELEASE_TOTAL),
                net(Net::RX_BYTES_RESERVED),
                net(Net::TX_BYTES_RESERVED),
            );
        }
        #[cfg(not(target_os = "sunlightos"))]
        let _ = phase;
    }

    pub fn settle(&mut self, phase: &str) {
        #[cfg(target_os = "sunlightos")]
        {
            let start = std::time::Instant::now();
            while net(Net::SOCKET_LIVE) != 0 || net(Net::GUEST_WAITERS_LIVE) != 0 {
                assert!(
                    start.elapsed() < super::DEADLINE,
                    "network resources did not settle"
                );
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(net(Net::SOCKET_ALLOC_TOTAL), net(Net::SOCKET_RELEASE_TOTAL));
            assert_eq!(net(Net::RX_BYTES_RESERVED), 0);
            assert_eq!(net(Net::TX_BYTES_RESERVED), 0);
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }
        self.record(phase);
    }

    pub fn cpu(&mut self) -> Option<Cpu> {
        #[cfg(target_os = "sunlightos")]
        {
            self.monitor.poll();
            let snap = self.monitor.snapshot();
            let tasks = &snap.procs[..snap.proc_count];
            let pid = sunlight_libc::getpid() as u32;
            let probe = tasks
                .iter()
                .filter(|entry| entry.tgid == pid)
                .map(|entry| entry.cpu_ticks)
                .sum();
            let service = tasks
                .iter()
                .find(|entry| entry.name.starts_with(b"net_server\0"))?
                .cpu_ticks;
            Some((snap.sample_time_ns, probe, service))
        }
        #[cfg(not(target_os = "sunlightos"))]
        None
    }

    pub fn idle(&self, before: Option<Cpu>, after: Option<Cpu>) {
        if let (Some((start, probe, net)), Some((end, probe_end, net_end))) = (before, after) {
            assert!(
                end > start,
                "telemetry did not publish during established idle"
            );
            evidence!(
                "[SSH1G] idle_window_ns={} idle_probe_ns={} idle_net_ns={}",
                end - start,
                probe_end - probe,
                net_end - net
            );
        }
    }

    pub fn check_protected_quota() {
        #[cfg(target_os = "sunlightos")]
        {
            use sunlight_libc::mman::{sl_secure_alloc, sl_secure_unmap};
            let bytes = 1024 * 1024;
            let probe = sl_secure_alloc(bytes);
            assert!(!probe.is_null(), "locked mapping quota did not settle");
            assert_eq!(sl_secure_unmap(probe, bytes), 0);
            println!("[SSH1G] protected_mapping_quota fully_reusable_bytes={bytes}");
        }
    }
}
