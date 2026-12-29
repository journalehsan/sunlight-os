//! sunlightd - SunlightOS service supervisor daemon
//! Reads .service and .socket unit files and manages process lifecycle

#![no_std]
#![cfg_attr(not(test), no_main)]

extern crate alloc;
#[cfg(test)]
extern crate std;

#[cfg(not(test))]
struct BumpAllocator;

#[cfg(not(test))]
unsafe impl core::alloc::GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        static mut HEAP: [u8; 65536] = [0; 65536];
        static mut NEXT: usize = 0;
        let start = NEXT;
        let align = layout.align();
        let aligned = (start + align - 1) & !(align - 1);
        let end = aligned + layout.size();
        if end > HEAP.len() {
            return core::ptr::null_mut();
        }
        NEXT = end;
        HEAP.as_mut_ptr().add(aligned)
    }
    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: core::alloc::Layout) {}
}

#[cfg(not(test))]
#[global_allocator]
static BUMP: BumpAllocator = BumpAllocator;

use demand_runtime::DemandManager;
use sunlight_ipc::demand as demand_wire;
use sunlight_ipc::{
    debug_log, endpoint_create, ipc_call, monotonic_millis, nameserver_lookup, nameserver_register,
    process_is_alive, CapabilityToken, IpcMsg, SpawnRequest,
};
use sunlight_libc::{self as libc, Errno, O_CREAT, O_RDONLY, O_TRUNC, O_WRONLY};
use sunlightd::activation::Phase;
use sunlightd::graph::DepGraph;
use sunlightd::ipc::{extract_unit_name, ControlReply, ListEntry, StatusReply, SunlightdOp};
use sunlightd::supervisor::{
    detail_from_spawn_error, ExitDisposition, ServiceEntry, ServiceState, DETAIL_ALREADY_RUNNING,
    DETAIL_ALREADY_STOPPED, DETAIL_IDENTITY, DETAIL_IN_PROGRESS, DETAIL_KILL_FAILED, DETAIL_NONE,
    DETAIL_NOT_FOUND, DETAIL_RECOVERY_BLOCKED, DETAIL_RESTART_ABORTED, DETAIL_SPAWN,
    DETAIL_STOP_TIMEOUT, DETAIL_TERMINATION_UNCONFIRMED, DETAIL_TRANSITION_BUSY, OP_RESTART,
    OP_START, OP_STOP,
};
use sunlightd::unit::ActivationPolicy;
use sunlightd::unit::{parse_service_unit, ServiceUnit, SocketUnit, MAX_UNITS};

macro_rules! serial_println {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let mut buf = heapless::String::<256>::new();
        let _ = write!(&mut buf, $($arg)*);
        debug_log(&buf);
    }};
}

mod demand_runtime;
mod idle_runtime;
mod recovery_runtime;

const ENABLED_STATE_PATH: &[u8] = b"/state/sunlightd/enabled-services";
const ENABLED_STATE_TMP_PATH: &[u8] = b"/state/sunlightd/enabled-services.tmp";
const ENABLED_STATE_VERSION: &str = "v1";
const ENABLED_STATE_MAX_BYTES: usize = 2048;
const SIGKILL: u32 = 9;
const SIGTERM: u32 = 15;
/// Grace period for SIGTERM before existing SIGKILL escalation.
const STOP_GRACE_MS: u64 = 3_000;
/// Additional bounded wait after SIGKILL before reporting unconfirmed termination.
const STOP_FORCE_WAIT_MS: u64 = 2_000;
/// Total stop deadline (grace + force wait). Requests never block longer than this.
const STOP_DEADLINE_MS: u64 = STOP_GRACE_MS + STOP_FORCE_WAIT_MS;
const FAILURE_STARTUP: u32 = 3;

struct ServiceTable {
    services: [Option<ServiceEntry>; MAX_UNITS],
    count: usize,
    dependencies: sunlightd::dependency::Dependencies,
}

struct BootStartup {
    pending: [bool; MAX_UNITS],
    remaining: usize,
    completion_logged: bool,
}

use sunlight_ipc::{service_lifecycle as lifecycle, supervision::Identity};

const TIMEZONE: &str = "timezone_service";
const TIMEZONE_READY_TIMEOUT_MS: u64 = 5_000;
const DEPENDENCY_PROVIDER: &str = "d2-fixture";
const DEPENDENCY_CLIENT: &str = "d2-dependent";

fn timezone_pilot(unit: &ServiceUnit) -> bool {
    unit.exec_start == "/sbin/timezone_service"
}

fn dependency_fixture(unit: &ServiceUnit) -> bool {
    cfg!(feature = "recovery-dependency-fixtures")
        && matches!(
            unit.exec_start.as_str(),
            "/test/d2-fixture" | "/test/d2-dependent"
        )
}

fn lifecycle_endpoint(unit: &ServiceUnit) -> Option<&'static str> {
    if unit.exec_start.as_str() == "/sbin/sunbus" {
        return Some("sunbus");
    }
    if timezone_pilot(unit) {
        Some("tz")
    } else if dependency_fixture(unit) {
        match unit.exec_start.as_str() {
            "/test/d2-fixture" => Some(DEPENDENCY_PROVIDER),
            "/test/d2-dependent" => Some(DEPENDENCY_CLIENT),
            _ => None,
        }
    } else {
        None
    }
}

impl ServiceTable {
    fn new() -> Self {
        Self {
            dependencies: sunlightd::dependency::Dependencies::default(),
            services: [const { None }; MAX_UNITS],
            count: 0,
        }
    }

    fn add(&mut self, unit: ServiceUnit) -> Result<usize, &'static str> {
        let name = binary_name_of(&unit.exec_start);
        if unit.recovery.is_some()
            && (!cfg!(feature = "timezone-recovery") || lifecycle_endpoint(&unit).is_none())
        {
            return Err("Service is not approved for automatic recovery");
        }
        if name.len() > 31 || lifecycle::bootstrap_owned(name) || self.find_by_name(name).is_some()
        {
            serial_println!("[SUNLIGHTD] rejecting invalid or overlapping unit {}", name);
            return Err("Invalid or overlapping service identity");
        }
        if self.count >= MAX_UNITS {
            return Err("Service table full");
        }
        let idx = self.count;
        self.services[idx] = Some(ServiceEntry::new(unit));
        self.count += 1;
        Ok(idx)
    }

    /// Find service index by binary name extracted from ExecStart path.
    fn find_by_name(&self, name: &str) -> Option<usize> {
        let name = name.strip_suffix(".service").unwrap_or(name);
        for i in 0..self.count {
            if let Some(ref entry) = self.services[i] {
                let bin = binary_name_of(&entry.unit.exec_start);
                if bin == name {
                    return Some(i);
                }
            }
        }
        None
    }

    fn get_mut(&mut self, idx: usize) -> Option<&mut ServiceEntry> {
        if idx < self.count {
            self.services[idx].as_mut()
        } else {
            None
        }
    }

    fn get(&self, idx: usize) -> Option<&ServiceEntry> {
        if idx < self.count {
            self.services[idx].as_ref()
        } else {
            None
        }
    }

    fn find_by_unit_id(&self, unit_id: &str) -> Option<usize> {
        for i in 0..self.count {
            if let Some(ref entry) = self.services[i] {
                if service_unit_id(entry) == unit_id {
                    return Some(i);
                }
            }
        }
        None
    }
}

impl BootStartup {
    fn new(services: &ServiceTable) -> Self {
        let mut pending = [false; MAX_UNITS];
        let mut remaining = 0usize;
        for idx in 0..services.count {
            if let Some(entry) = services.get(idx) {
                if entry.enabled && entry.unit.activation == ActivationPolicy::Resident {
                    pending[idx] = true;
                    remaining += 1;
                }
            }
        }
        Self {
            pending,
            remaining,
            completion_logged: false,
        }
    }

    fn is_pending(&self, idx: usize) -> bool {
        idx < self.pending.len() && self.pending[idx]
    }

    fn mark_done(&mut self, idx: usize) {
        if self.is_pending(idx) {
            self.pending[idx] = false;
            self.remaining = self.remaining.saturating_sub(1);
        }
    }

    fn is_complete(&self) -> bool {
        self.remaining == 0
    }
}

/// Extract binary name from an ExecStart path like "/sbin/niced" → "niced".
fn binary_name_of(exec_start: &str) -> &str {
    if let Some(pos) = exec_start.rfind('/') {
        &exec_start[(pos + 1)..]
    } else {
        exec_start
    }
}

fn service_unit_id(entry: &ServiceEntry) -> heapless::String<64> {
    let mut unit_name = heapless::String::<64>::new();
    let _ = unit_name.push_str(binary_name_of(&entry.unit.exec_start));
    let _ = unit_name.push_str(".service");
    unit_name
}

fn collect_enabled_state(services: &ServiceTable) -> heapless::String<ENABLED_STATE_MAX_BYTES> {
    let mut content = heapless::String::<ENABLED_STATE_MAX_BYTES>::new();
    let _ = content.push_str(ENABLED_STATE_VERSION);
    let _ = content.push('\n');
    for idx in 0..services.count {
        let Some(entry) = services.get(idx) else {
            continue;
        };
        let unit_id = service_unit_id(entry);
        let _ = content.push_str(unit_id.as_str());
        let _ = content.push('=');
        let _ = content.push_str(if entry.enabled { "1" } else { "0" });
        let _ = content.push('\n');
    }
    content
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PersistStateError {
    InvalidUtf8,
    MissingVersion,
    UnsupportedVersion,
    MalformedRecord,
    InvalidStateValue,
}

fn apply_enabled_state_from_str(
    services: &mut ServiceTable,
    content: &str,
) -> Result<(), PersistStateError> {
    let mut lines = content.lines();
    let Some(version) = lines.next() else {
        return Err(PersistStateError::MissingVersion);
    };
    if version != ENABLED_STATE_VERSION {
        return Err(PersistStateError::UnsupportedVersion);
    }

    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((unit_id, state)) = line.split_once('=') else {
            return Err(PersistStateError::MalformedRecord);
        };
        let enabled = match state {
            "0" => false,
            "1" => true,
            _ => return Err(PersistStateError::InvalidStateValue),
        };
        if let Some(idx) = services.find_by_unit_id(unit_id) {
            if let Some(entry) = services.get_mut(idx) {
                entry.enabled = enabled;
            }
        } else {
            serial_println!("[SUNLIGHTD] Ignoring unknown service state '{}'", unit_id);
        }
    }

    Ok(())
}

fn load_persisted_enabled_state(services: &mut ServiceTable) {
    let fd = match libc::open_with_flags(ENABLED_STATE_PATH, O_RDONLY) {
        Ok(fd) => fd,
        Err(Errno::Failed) => return,
        Err(err) => {
            serial_println!("[SUNLIGHTD] enabled-state open failed: {:?}", err);
            return;
        }
    };

    let mut buf = [0u8; ENABLED_STATE_MAX_BYTES];
    let mut total = 0usize;
    let result = loop {
        if total == buf.len() {
            break Err(PersistStateError::MalformedRecord);
        }
        match libc::read(fd, &mut buf[total..]) {
            Ok(0) => break Ok(total),
            Ok(n) => total += n,
            Err(_) => break Err(PersistStateError::MalformedRecord),
        }
    };
    let _ = libc::close(fd);

    let Ok(total) = result else {
        serial_println!("[SUNLIGHTD] enabled-state rejected: unreadable");
        return;
    };
    let text = match core::str::from_utf8(&buf[..total]) {
        Ok(text) => text,
        Err(_) => {
            serial_println!("[SUNLIGHTD] enabled-state rejected: invalid utf8");
            return;
        }
    };

    if let Err(err) = apply_enabled_state_from_str(services, text) {
        serial_println!("[SUNLIGHTD] enabled-state rejected: {:?}", err);
    } else {
        serial_println!("[SUNLIGHTD] loaded persisted enabled state");
    }
}

fn persist_enabled_state(services: &ServiceTable) -> Result<(), &'static str> {
    let content = collect_enabled_state(services);
    let fd = libc::open_with_flags(ENABLED_STATE_TMP_PATH, O_WRONLY | O_CREAT | O_TRUNC)
        .map_err(|_| "open-temp")?;
    libc::chmod(ENABLED_STATE_TMP_PATH, 0o600).map_err(|_| "chmod-temp")?;
    libc::write_all(fd, content.as_bytes()).map_err(|_| "write-temp")?;
    libc::close(fd).map_err(|_| "close-temp")?;
    libc::rename(ENABLED_STATE_TMP_PATH, ENABLED_STATE_PATH).map_err(|_| "rename-temp")?;
    Ok(())
}

fn normalize_dep_unit_name(dep: &str) -> heapless::String<64> {
    let mut unit_name = heapless::String::<64>::new();
    if dep.contains('.') {
        let _ = unit_name.push_str(dep);
    } else {
        let _ = unit_name.push_str(dep);
        let _ = unit_name.push_str(".service");
    }
    unit_name
}

fn pack_path_words(msg: &mut IpcMsg, path: &str) {
    let bytes = path.as_bytes();
    for i in 0..4 {
        let mut word = 0u64;
        for j in 0..8 {
            let idx = i * 8 + j;
            if idx < bytes.len() {
                word |= (bytes[idx] as u64) << (j * 8);
            }
        }
        msg.words[i] = word;
    }
    msg.word_count = 4;
}

#[cfg(feature = "identity-phase-c-test")]
fn lookup_user_credentials(username: &str) -> Option<(u32, u32)> {
    lookup_service_credentials(username, false)
}

fn lookup_service_credentials(username: &str, bounded: bool) -> Option<(u32, u32)> {
    let vfs = if bounded {
        sunlight_ipc::nameserver_lookup_timeout("vfs", 100)?
    } else {
        nameserver_lookup("vfs")?
    };
    let mut msg = IpcMsg::with_label(sunlight_ipc::VfsMsg::GETPWNAM);
    pack_path_words(&mut msg, username);
    let reply = if bounded {
        sunlight_ipc::ipc_call_timeout(vfs, msg, 250).ok()?
    } else {
        ipc_call(vfs, msg)
    };
    if reply.label != sunlight_ipc::VfsMsg::REPLY || reply.words[0] != 0 {
        return None;
    }
    Some((reply.words[1] as u32, reply.words[2] as u32))
}

fn capability_summary(mask: u64) -> heapless::String<192> {
    let mut out = heapless::String::<192>::new();
    let mut wrote_any = false;
    for name in sunlight_ipc::service_capability_mask_to_names(mask) {
        if wrote_any {
            let _ = out.push(',');
        }
        let _ = out.push_str(name);
        wrote_any = true;
    }
    if !wrote_any {
        let _ = out.push_str("none");
    }
    out
}

/// Load unit files for services managed by sunlightd.
/// kernel → init → sunlightd; vfs/net/tty are managed by kernel/init, not here.
fn load_units() -> (ServiceTable, heapless::Vec<SocketUnit, 8>){
    let mut services = ServiceTable::new();
    let sockets: heapless::Vec<SocketUnit, 8> = heapless::Vec::new();

    // solar.service — disabled by default; start with: sunlightctl start solar
    let solar_service = r#"[Unit]
Description=Solar HTTP Server
After=net_server.service

[Service]
Type=simple
ExecStart=/sbin/solar
Restart=on-failure
RestartSec=3
User=root
Capability=network
Capability=vfs
Capability=kv-store
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(solar_service.as_bytes()) {
        if let Ok(idx) = services.add(unit) {
            if let Some(entry) = services.get_mut(idx) {
                entry.enabled = false;
            }
        }
    }

    // timezone_service.service
    let tz_service = r#"[Unit]
Description=SunlightOS Timezone Service

[Service]
Type=simple
ExecStart=/sbin/timezone_service
Restart=on-failure
RestartSec=3
User=root
Capability=time-sync
Capability=vfs
Capability=service-lifecycle
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    let mut unit = parse_service_unit(tz_service.as_bytes()).expect("timezone unit");
    if cfg!(feature = "timezone-recovery") {
        use sunlightd::unit::RestartPolicy;
        unit.restart = match option_env!("SUNLIGHT_TIMEZONE_RESTART").unwrap_or("on-failure") {
            "on-failure" => RestartPolicy::OnFailure,
            "always" => RestartPolicy::Always,
            "no" => RestartPolicy::No,
            _ => panic!("invalid timezone recovery policy"),
        };
        unit.recovery = parse_service_unit(b"[Service]\nRecoveryLimits=250 8000 5 60000 60000\n")
            .expect("timezone recovery limits")
            .recovery;
    }
    services.add(unit).expect("timezone service admission");

    #[cfg(feature = "recovery-dependency-fixtures")]
    {
        let limits = "Restart=on-failure\nRecoveryLimits=250 8000 5 60000 60000\nUser=root\n";
        let provider = alloc::format!("[Service]\nExecStart=/test/{DEPENDENCY_PROVIDER}\n{limits}");
        let dependent = alloc::format!(
            "[Unit]\nRequires={DEPENDENCY_PROVIDER}.service\nAfter={DEPENDENCY_PROVIDER}.service\n\
             [Service]\nExecStart=/test/{DEPENDENCY_CLIENT}\nCapability=demand-fixture\n{limits}"
        );
        services
            .add(parse_service_unit(provider.as_bytes()).expect("fixture provider unit"))
            .expect("fixture provider admission");
        services
            .add(parse_service_unit(dependent.as_bytes()).expect("fixture dependent unit"))
            .expect("fixture dependent admission");
    }

    // timed.service — authoritative UTC + NTP synchronization
    let timed_service = r#"[Unit]
Description=SunlightOS Time Service (UTC + NTP)
After=timezone_service.service

[Service]
Type=simple
ExecStart=/sbin/timed
Restart=on-failure
RestartSec=3
User=root
Capability=time-sync
Capability=network
Capability=vfs
Capability=secure-random
Capability=service-lifecycle
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(timed_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // niced.service
    let niced_service = r#"[Unit]
Description=SunlightOS Nice Priority Daemon

[Service]
Type=simple
ExecStart=/sbin/niced
Restart=on-failure
RestartSec=3
User=root
Capability=service-lifecycle
Capability=scheduler-control
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(niced_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // gcd.service
    let gcd_service = r#"[Unit]
Description=SunlightOS Generic Control Daemon

[Service]
Type=simple
ExecStart=/sbin/gcd
Restart=on-failure
RestartSec=3
User=root
Capability=scheduler-control
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(gcd_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // uac_service.service
    let uac_service = r#"[Unit]
Description=SunlightOS User Access Control Service

[Service]
Type=simple
ExecStart=/sbin/uac_service
Restart=on-failure
RestartSec=3
User=root
Capability=authentication
Capability=time-sync
Capability=session-identity
Capability=vfs
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(uac_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // The development SSH shell path resolves the PTY broker by name, so the
    // Session Manager needs the `pty` lookup capability only in that profile.
    let sessiond_service = alloc::format!(
        r#"[Unit]
Description=SunlightOS Session Manager
After=sunlight-display.service uac_service.service
Requires=uac_service.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-sessiond
Restart=on-failure
RestartSec=1
User=root
Capability=logging
Capability=spawn-user
Capability=session-lock
Capability=vfs
Capability=secure-random
{}StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#,
        if cfg!(feature = "ssh-dev") {
            "Capability=pty\n"
        } else {
            ""
        }
    );
    if let Ok(unit) = parse_service_unit(sessiond_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // Development-only SSH worker (tools/runs.sh --ssh). Absent from ordinary
    // and production images: the unit is only compiled when the development
    // build enables the `ssh-dev` feature.
    if cfg!(feature = "ssh-dev") {
        let ssh_dev_worker = r#"[Unit]
Description=SunlightOS Development SSH Worker
Requires=uac_service.service sunlight-sessiond.service rand_service.service net_server.service

[Service]
Type=simple
ExecStart=/sbin/ssh-dev-worker
Restart=on-failure
RestartSec=1
User=root
Capability=network
Capability=secure-random
Capability=authentication
Capability=session-identity
Capability=pty
Capability=vfs
Capability=host-key-admin
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
        if let Ok(unit) = parse_service_unit(ssh_dev_worker.as_bytes()) {
            let _ = services.add(unit);
        }
    }

    // sunlight-sm.service - Storage Manager for controlled writes to protected paths (whitelist)
    let sm_service = r#"[Unit]
Description=SunlightOS Storage Manager (controlled persistent writes)
After=uac_service.service
Requires=uac_service.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-sm
Restart=on-failure
RestartSec=3
User=root
Capability=vfs
Capability=storage-admin
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(sm_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // sunapp-installer.service - Ring-3 frontend for UAC-authorized system
    // SunApp publication. It has no direct write authority; UAC performs the
    // one-use authorization and asks SM's narrow sm-install endpoint to stage
    // and publish the bundle.
    let sunapp_installer_service = r#"[Unit]
Description=SunlightOS SunApp Installer
After=uac_service.service sunlight-sm.service
Requires=uac_service.service sunlight-sm.service

[Service]
Type=simple
ExecStart=/sbin/sunapp-installer
Capability=vfs
Restart=on-failure
RestartSec=3
User=root
Capability=authentication
Capability=session-identity
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(sunapp_installer_service.as_bytes()) {
        let _ = services.add(unit);
    }
    if option_env!("SUNLIGHT_USB_RUNTIME") == Some("1") {
        let unit = b"[Unit]\nDescription=Authenticated block read probe\nAfter=sunlight-sm.service\nRequires=sunlight-sm.service\n\n[Service]\nType=oneshot\nExecStart=/sbin/block-probe\nUser=root\nRestart=no\nCapability=block-read\n\n[Install]\nWantedBy=sunlight.target\n";
        if let Ok(unit) = parse_service_unit(unit) {
            let _ = services.add(unit);
        }
        let denied = b"[Unit]\nDescription=Unprivileged block caller\nAfter=sunlight-sm.service\n\n[Service]\nType=oneshot\nExecStart=/sbin/block-denied\nUser=root\nRestart=no\nCapability=logging\n\n[Install]\nWantedBy=sunlight.target\n";
        if let Ok(unit) = parse_service_unit(denied) {
            let _ = services.add(unit);
        }
    }

    let bus = r#"[Unit]
Description=SunBus event broker
After=sunlight-sm.service

[Service]
Type=simple
ExecStart=/sbin/sunbus
Restart=on-failure
RestartSec=1
User=root
Capability=logging

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(bus.as_bytes()) {
        let _ = services.add(unit);
    }

    // sunlight-kv.service - persistent key-value storage (append-only log backend)
    // The shared log uses sunlight-sm; broker-private records use KV-owned ramfs.
    let legacy_kv_service = r#"[Unit]
Description=SunlightOS Key-Value Storage Daemon
After=sunlight-sm.service
Requires=sunlight-sm.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-kv
Restart=on-failure
RestartSec=3
User=root
Capability=storage-admin
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    let persistent_unit;
    let kv_service = if cfg!(feature = "vfs-persistent-kv") {
        persistent_unit = legacy_kv_service
            .replace(
                "After=sunlight-sm.service\nRequires=sunlight-sm.service\n",
                "",
            )
            .replace("Capability=storage-admin\n", "");
        persistent_unit.as_str()
    } else {
        legacy_kv_service
    };
    if let Ok(unit) = parse_service_unit(kv_service.as_bytes()) {
        let _ = services.add(unit);
    }

    let clipd_service = r#"[Unit]
Description=SunlightOS Clipboard Service

[Service]
Type=simple
ExecStart=/sbin/sunlight-clipd
Restart=on-failure
RestartSec=3
User=root
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(clipd_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // wiseowl-memoryd.service — Wise Owl Phase 1.1 short-term cognitive memory.
    // Optional cognitive service: depends on sunlight-kv for promotion and
    // consumes MemoryDB identity status before durable promotion. Bounded restart
    // avoids restart storms; KV absence still leaves RAM-only operation.
    let wiseowl_memory_service = r#"[Unit]
Description=Wise Owl Short-Term Memory Service
After=sunlight-kv.service wiseowl-memorydb.service
Wants=sunlight-kv.service
Wants=wiseowl-memorydb.service

[Service]
Type=simple
ExecStart=/sbin/wiseowl-memoryd
Restart=on-failure
RestartSec=5
StartLimitBurst=5
StartLimitIntervalSec=60
User=root
Capability=kv-store
Capability=logging
Capability=wiseowl-memorydb
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(wiseowl_memory_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // wiseowl-memorydb.service — Wise Owl Phase 2 durable long-term memory DB.
    // Independent of short-term wiseowl-memoryd. Uses /state/wiseowl-memorydb.
    let wiseowl_memorydb_service = r#"[Unit]
Description=Wise Owl Long-Term Memory Database
After=vfs_server.service rand_service.service
Requires=rand_service.service

[Service]
Type=simple
ExecStart=/sbin/wiseowl-memorydb
Restart=on-failure
RestartSec=1
StartLimitBurst=5
StartLimitIntervalSec=60
User=root
Capability=logging
Capability=secure-random
Capability=vfs
Capability=storage-admin
[Storage]
Persistent=yes
Namespace=wiseowl-memorydb
Temporary=yes
Rights=read,write,create,rename,delete,sync
RequiresStateStorage=yes
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(wiseowl_memorydb_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // wiseowl-indexd.service — Wise Owl Phase 3 document indexer.
    // Separate from memorydb; consumes memorydb transactional APIs. Bounded
    // restart avoids restart storms on database outage.
    let wiseowl_index_service = r#"[Unit]
Description=Wise Owl Document Indexer
After=vfs_server.service wiseowl-memorydb.service
Wants=wiseowl-memorydb.service

[Service]
Type=simple
ExecStart=/sbin/wiseowl-indexd
Restart=on-failure
RestartSec=1
StartLimitBurst=5
StartLimitIntervalSec=60
User=root
Capability=logging
Capability=vfs
Capability=wiseowl-memorydb
[Storage]
Persistent=yes
Namespace=wiseowl-indexd
Temporary=yes
Rights=read,write,create,rename,delete,sync
RequiresStateStorage=yes
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(wiseowl_index_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // wiseowl-braind.service — Wise Owl Phase 4B bounded cognitive brain.
    // Serves greeting and context requests for Welcome Wizard and CLI.
    // Independent of other Wise Owl services; degrades gracefully when
    // optional context sources (KV, MemoryDB, Index) are unavailable.
    let wiseowl_brain_service = r#"[Unit]
Description=Wise Owl Cognitive Brain Service
After=vfs_server.service
Wants=sunlight-kv.service
Wants=wiseowl-memorydb.service
Wants=wiseowl-indexd.service

[Service]
Type=simple
ExecStart=/sbin/wiseowl-braind
Restart=on-failure
RestartSec=2
StartLimitBurst=5
StartLimitIntervalSec=60
User=root
Capability=logging
Capability=kv-store
Capability=user-session
Capability=wiseowl-memorydb
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(wiseowl_brain_service.as_bytes()) {
        let _ = services.add(unit);
    }

    let dialogd_service = r#"[Unit]
Description=SunlightOS Dialog Host
After=sunlight-display.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-dialogd
Restart=on-failure
RestartSec=3
User=root
Capability=logging
Capability=user-session
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(dialogd_service.as_bytes()) {
        let _ = services.add(unit);
    }

    let lock_presenter_service = r#"[Unit]
Description=Vortex Lock Screen Presenter
After=uac_service.service
Requires=uac_service.service

[Service]
Type=simple
ExecStart=/bin/vortex-lock-presenter
Restart=no
User=root
Capability=authentication
Capability=display
Capability=session-lock
Capability=logging
Capability=vfs
Capability=time-sync
Capability=kv-store
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(lock_presenter_service.as_bytes()) {
        if let Ok(idx) = services.add(unit) {
            if let Some(entry) = services.get_mut(idx) {
                entry.enabled = false;
            }
        }
    }

    // rand_service.service - ChaCha20 CSPRNG (libc crypto getrandom routes here).
    // MUST start before sunlight-tls: TLS handshakes pull randomness from it.
    let rand_service = r#"[Unit]
Description=SunlightOS Random Service

[Service]
Type=simple
ExecStart=/sbin/rand_service
Restart=on-failure
RestartSec=3
User=root
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(rand_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // Native account coordinator. No explicit VFS/KV bits; UserSession still
    // permits KV IPC for the broker and VFS lookup for inherited Rabbit. The
    // panel receives metadata only; the private backing log is KV-owned.
    let account_broker_service = r#"[Unit]
Description=SunlightOS Account Broker
After=sunlight-tls.service rand_service.service
Requires=sunlight-tls.service rand_service.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-account-broker
Restart=on-failure
RestartSec=3
User=root
Capability=network
Capability=secure-random
Capability=user-session
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(account_broker_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // sunlight-tls.service - TLS service (rustls over IPC, certs via sunlight-kv,
    // handshake randomness via rand_service). Starts after kv + rand_service.
    let tls_service = r#"[Unit]
Description=SunlightOS TLS Service
After=sunlight-kv.service rand_service.service net_server.service networkd.service resolved.service
Requires=sunlight-kv.service rand_service.service net_server.service

[Service]
Type=simple
ExecStart=/sbin/sunlight-tls
Restart=on-failure
RestartSec=3
User=root
Capability=network
Capability=kv-store
Capability=secure-random
Capability=time-sync
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(tls_service.as_bytes()) {
        let _ = services.add(unit);
    }

    // secret_store_test.service exercises the generic private-secret storage
    // contract. It is intentionally disabled and has the narrow host-key
    // administration capability rather than broad filesystem write access.
    let secret_store_test_service = r#"[Unit]
Description=SunlightOS Secret Storage Regression Service
After=rand_service.service
Requires=rand_service.service

[Service]
Type=oneshot
ExecStart=/sbin/secret_store_test
Restart=no
User=root
Capability=host-key-admin
Capability=secure-random
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(secret_store_test_service.as_bytes()) {
        if let Ok(idx) = services.add(unit) {
            if let Some(entry) = services.get_mut(idx) {
                entry.enabled = false;
            }
        }
    }

    let gpu_comp = r#"[Unit]
Description=Sunlight GPU surface service

[Service]
Type=simple
ExecStart=/sbin/sunlight-gpu-comp
Restart=always
RestartSec=3
User=root
Capability=logging

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(gpu_comp.as_bytes()) {
        let _ = services.add(unit);
    }

    // sunlight-thumbd.service — disabled: thumbnail pre-warming panics on
    // malformed simg data and leaves the process in a zombie-Ready loop.
    let thumbd_service = r#"[Unit]
Description=SunlightOS Thumbnail Daemon

[Service]
Type=simple
ExecStart=/sbin/sunlight-thumbd
Restart=no
User=root
Capability=logging
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=sunlight.target
"#;
    if let Ok(unit) = parse_service_unit(thumbd_service.as_bytes()) {
        if let Ok(idx) = services.add(unit) {
            if let Some(entry) = services.get_mut(idx) {
                entry.enabled = false;
            }
        }
    }

    #[cfg(feature = "document-service")]
    {
        let definition = "[Unit]\nDescription=Document rendering service\nAfter=vfs_server.service\n\n[Service]\nType=simple\nExecStart=/sbin/sunlight-docserv\nRestart=on-failure\nRestartSec=1\nUser=root\nCapability=logging\nCapability=user-session\nStandardOutput=journal\nStandardError=journal\n\n[Install]\nWantedBy=sunlight.target\n";
        if let Ok(unit) = parse_service_unit(definition.as_bytes()) {
            let _ = services.add(unit);
        }
    }
    #[cfg(feature = "document-ui-gate")]
    {
        let definition = "[Unit]\nDescription=Native document viewer gate\nAfter=sunlight-docserv.service\n\n[Service]\nType=simple\nExecStart=/bin/sunlight-docview\nRestart=no\nUser=root\nCapability=logging\nCapability=user-session\n\n[Install]\nWantedBy=sunlight.target\n";
        if let Ok(unit) = parse_service_unit(definition.as_bytes()) {
            let _ = services.add(unit);
        }
    }
    #[cfg(feature = "demand-test")]
    demand_runtime::add_test_units(&mut services);
    (services, sockets)
}

/// Build dependency graph and return topological order
fn build_dep_graph(
    services: &ServiceTable,
) -> Result<heapless::Vec<usize, MAX_UNITS>, &'static str> {
    let mut graph = DepGraph::new();

    for i in 0..services.count {
        if let Some(ref entry) = services.services[i] {
            let unit_name = service_unit_id(entry);
            graph.add_unit(&unit_name).map_err(|_| "Graph add failed")?;
        }
    }

    for i in 0..services.count {
        if let Some(ref entry) = services.services[i] {
            let unit_name = service_unit_id(entry);

            for dep in &entry.unit.after {
                let dep_name = normalize_dep_unit_name(dep);
                let _ = graph.add_edge(&dep_name, &unit_name);
            }
            for dep in &entry.unit.requires {
                let dep_name = normalize_dep_unit_name(dep);
                let _ = graph.add_edge(&dep_name, &unit_name);
            }
        }
    }

    graph
        .topological_order()
        .map_err(|_| "Topological sort failed")
}

/// Observation of a managed process. Spawned services are parented to init
/// (kernel spawn path hardcodes `ppid = 1`), so `waitpid` from sunlightd is
/// usually not authoritative. Prefer exit codes from wait when available, and
/// fall back to `process_is_alive` for liveness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProcessObservation {
    Alive,
    Exited {
        code: u64,
    },
    /// Process is gone; exit status unavailable (not our waitable child).
    Gone,
}

#[cfg(feature = "gpu-comp-test")]
mod gpu_gate;

fn observe_managed_process(pid: u32) -> ProcessObservation {
    match libc::try_waitpid(pid as u64) {
        Ok(Some(code)) => ProcessObservation::Exited { code },
        Ok(None) => ProcessObservation::Alive,
        Err(_) => {
            if process_is_alive(pid as u64) {
                ProcessObservation::Alive
            } else {
                ProcessObservation::Gone
            }
        }
    }
}

fn observe_service_process(
    services: &mut ServiceTable,
    idx: usize,
    pid: u32,
) -> ProcessObservation {
    if let Some(entry) = services
        .get_mut(idx)
        .filter(|entry| lifecycle_endpoint(&entry.unit).is_some())
    {
        if let Some(instance) = entry
            .instance()
            .filter(|instance| instance.pid == u64::from(pid))
        {
            use demand_wire::InstanceStatus;
            match demand_wire::instance_status(pid, instance.generation) {
                Some(InstanceStatus::Reaped {
                    private_frames,
                    page_tables,
                    exit_code,
                    ..
                }) if demand_wire::release_reap_receipt(pid, instance.generation) => {
                    entry.recovery_blocked = false;
                    if entry.unit.recovery.is_some() {
                        if timezone_pilot(&entry.unit) {
                            recovery_runtime::trace_instance("detected", pid, instance.generation);
                        }
                        serial_println!(
                            "[SM03B] detected pid={} generation={} at={}",
                            pid,
                            instance.generation,
                            monotonic_millis()
                        );
                    }
                    serial_println!(
                        "[SERVICE-LIFECYCLE] {} reaped pid={} generation={} private_frames={} page_tables={} exit={}",
                        if timezone_pilot(&entry.unit) { "timezone" } else { binary_name_of(&entry.unit.exec_start) },
                        pid, instance.generation, private_frames, page_tables, exit_code
                    );
                    return ProcessObservation::Exited {
                        code: exit_code as u64,
                    };
                }
                Some(InstanceStatus::Live | InstanceStatus::Exiting) => {
                    return ProcessObservation::Alive
                }
                _ => {}
            }
        }
        entry.recovery_blocked = true;
        return ProcessObservation::Alive;
    }
    if services
        .get(idx)
        .is_some_and(|e| e.unit.idle.unload_when_idle && e.activation.runtime.is_some())
    {
        return ProcessObservation::Alive;
    }
    if let Some(entry) = services.get(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand {
            if let Some(runtime) = entry.activation.runtime {
                if !sunlight_ipc::session_query_process(pid as u64)
                    .is_some_and(|p| p.generation == runtime.process_generation)
                {
                    return ProcessObservation::Gone;
                }
            }
        }
    }
    observe_managed_process(pid)
}

fn spawn_named_with_identity(
    spawn_cap: CapabilityToken,
    path: &str,
    name: &str,
    uid: u32,
    gid: u32,
    capability_mask: u64,
    bounded: bool,
    tracked: bool,
) -> Result<(u32, u64), u32> {
    use sunlight_ipc::SpawnMsg;

    let req = SpawnRequest::new(path, name)
        .with_identity(uid, gid)
        .with_service_caps(capability_mask);
    let mut msg = IpcMsg::empty();
    req.pack_into(&mut msg);
    if tracked {
        msg.label = demand_wire::SPAWN_TRACKED;
    }

    let reply = if bounded {
        sunlight_ipc::ipc_call_timeout(spawn_cap, msg, 1_000).map_err(|_| DETAIL_SPAWN)?
    } else {
        ipc_call(spawn_cap, msg)
    };
    if reply.label == SpawnMsg::REPLY {
        Ok((reply.words[0] as u32, reply.words[1]))
    } else {
        // Kernel packs SpawnError discriminant into words[0] on ERROR.
        Err(detail_from_spawn_error(reply.words[0]))
    }
}

fn entry_pid(entry: &ServiceEntry) -> Option<u32> {
    entry.state.pid()
}

fn clear_dead_instance_for_start(services: &mut ServiceTable, idx: usize, exit_code: Option<i32>) {
    let now = monotonic_millis();
    if let Some(entry) = services.get_mut(idx) {
        // Intentional start replaces crash-restart policy for this observation.
        entry.stop_requested = false;
        entry.restart_after_stop = false;
        entry.diagnostics.last_exit_status = exit_code;
        entry.diagnostics.termination_unconfirmed = false;
        if let Some(code) = exit_code {
            entry.record_result(
                sunlightd::supervisor::DETAIL_EXITED,
                sunlightd::supervisor::DETAIL_EXITED,
                code as u32,
            );
        } else {
            entry.record_result(
                sunlightd::supervisor::DETAIL_EXITED,
                sunlightd::supervisor::DETAIL_EXITED,
                0,
            );
        }
        entry.mark_stopped();
        let _ = now;
    }
}

fn spawn_service_at(
    services: &mut ServiceTable,
    idx: usize,
    spawn_cap: CapabilityToken,
) -> Result<u32, u32> {
    // Refuse to spawn a second instance while any prior instance may still live.
    if let Some(entry) = services.get(idx) {
        if entry.unit.recovery.is_some() && recovery_runtime::shutdown() {
            return Err(DETAIL_RECOVERY_BLOCKED);
        }
        if entry.recovery_blocked {
            return Err(DETAIL_TERMINATION_UNCONFIRMED);
        }
        if entry.state.may_still_be_alive() {
            // Reconcile first: stale Running/Stopping after external death.
            if let Some(pid) = entry.state.pid() {
                match observe_service_process(services, idx, pid) {
                    ProcessObservation::Alive => {
                        return Err(DETAIL_ALREADY_RUNNING);
                    }
                    ProcessObservation::Exited { code } => {
                        clear_dead_instance_for_start(services, idx, Some(code as i32));
                    }
                    ProcessObservation::Gone => {
                        clear_dead_instance_for_start(services, idx, None);
                    }
                }
            } else {
                return Err(DETAIL_ALREADY_RUNNING);
            }
        }
    }

    if services
        .get(idx)
        .is_some_and(|e| e.unit.activation == ActivationPolicy::OnDemand)
        && !demand_runtime::dependencies_ready(services, idx)
    {
        return Err(DETAIL_TRANSITION_BUSY);
    }
    if services
        .get(idx)
        .is_some_and(|entry| dependency_fixture(&entry.unit) && !deps_ready(services, &entry.unit))
    {
        return Err(DETAIL_TRANSITION_BUSY);
    }
    if let Some(entry) = services.get_mut(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand {
            if entry.activation.phase != Phase::Starting {
                entry
                    .activation
                    .request(monotonic_millis())
                    .map_err(|_| DETAIL_TRANSITION_BUSY)?;
            }
            if entry.activation.spawn_attempted {
                return Err(DETAIL_TRANSITION_BUSY);
            }
        }
    }
    if services
        .get(idx)
        .is_some_and(|e| e.unit.activation == ActivationPolicy::OnDemand)
    {
        let mut selected = [false; MAX_UNITS];
        selected[idx] = true;
        demand_runtime::reserve_dependencies(services, &selected, false)
            .map_err(|_| DETAIL_TRANSITION_BUSY)?;
        demand_runtime::bind_dependencies(services, idx).map_err(|_| DETAIL_TRANSITION_BUSY)?;
    }
    if let Some(entry) = services.get_mut(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand {
            entry.activation.spawn_attempted = true;
        }
    }
    let Some(unit) = services.get(idx).map(|entry| entry.unit.clone()) else {
        return Err(DETAIL_SPAWN);
    };
    let mut path = heapless::String::<256>::new();
    let _ = path.push_str(&unit.exec_start);
    let bin = binary_name_of(&path);
    let mut name_buf = heapless::String::<64>::new();
    let _ = name_buf.push_str(bin);
    let Some((uid, gid)) = lookup_service_credentials(
        unit.user.as_str(),
        unit.activation == ActivationPolicy::OnDemand,
    ) else {
        serial_println!(
            "[SUNLIGHTD] failed to resolve User={} for {}",
            unit.user,
            name_buf
        );
        if let Some(entry) = services.get_mut(idx) {
            entry.record_result(DETAIL_IDENTITY, DETAIL_IDENTITY, 0);
            entry.mark_failed(-1, monotonic_millis());
            recovery_runtime::startup_failed(entry, monotonic_millis());
        }
        return Err(DETAIL_IDENTITY);
    };
    serial_println!(
        "[SUNLIGHTD] capability profile {} uid={} gid={} caps={}",
        name_buf,
        uid,
        gid,
        capability_summary(unit.capability_mask)
    );
    match spawn_named_with_identity(
        spawn_cap,
        &path,
        &name_buf,
        uid,
        gid,
        unit.capability_mask,
        unit.activation == ActivationPolicy::OnDemand,
        unit.idle.unload_when_idle || lifecycle_endpoint(&unit).is_some(),
    ) {
        Ok((pid, process_generation)) => {
            let now = monotonic_millis();
            if let Some(entry) = services.get_mut(idx) {
                let needs_ready = lifecycle_endpoint(&unit).is_some()
                    || unit.service_type == sunlightd::unit::ServiceType::Notify
                    || unit.activation == ActivationPolicy::OnDemand;
                entry.mark_spawned(
                    Identity {
                        pid: u64::from(pid),
                        generation: process_generation,
                    },
                    now,
                    needs_ready,
                );
                if entry.unit.activation == ActivationPolicy::OnDemand {
                    entry.activation.spawned(pid, process_generation, now);
                }
            }
            serial_println!("[SUNLIGHTD] spawned {} pid={}", name_buf, pid);
            if unit.recovery.is_some() {
                serial_println!(
                    "[SM03B] launched pid={} generation={} at={}",
                    pid,
                    process_generation,
                    now
                );
                return Ok(pid);
            }
            // Immediate post-spawn death must not leave Running.
            match observe_service_process(services, idx, pid) {
                ProcessObservation::Exited { code } => {
                    serial_println!(
                        "[SUNLIGHTD] {} exited immediately after spawn code={}",
                        name_buf,
                        code
                    );
                    apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32));
                    return Err(sunlightd::supervisor::DETAIL_EXITED);
                }
                ProcessObservation::Gone => {
                    serial_println!(
                        "[SUNLIGHTD] {} gone immediately after spawn (no exit status)",
                        name_buf
                    );
                    apply_confirmed_exit(services, idx, spawn_cap, None);
                    return Err(sunlightd::supervisor::DETAIL_EXITED);
                }
                ProcessObservation::Alive => {}
            }
            if let Some(entry) = services.get(idx) {
                if !matches!(
                    entry.state,
                    ServiceState::Starting {
                        needs_ready: true,
                        ..
                    }
                ) {
                    if let Some(entry) = services.get_mut(idx) {
                        entry.mark_running(pid, now);
                    }
                }
            }
            Ok(pid)
        }
        Err(kind) => {
            serial_println!("[SUNLIGHTD] failed to spawn {} detail={}", name_buf, kind);
            if let Some(entry) = services.get_mut(idx) {
                entry.record_result(kind, kind, 0);
                entry.mark_failed(-1, monotonic_millis());
                recovery_runtime::startup_failed(entry, monotonic_millis());
            }
            Err(kind)
        }
    }
}

fn apply_confirmed_exit(
    services: &mut ServiceTable,
    idx: usize,
    spawn_cap: CapabilityToken,
    exit_code: Option<i32>,
) {
    let now = monotonic_millis();
    if let Some(entry) = services.get_mut(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand {
            if entry.activation.phase != Phase::Failed {
                entry.activation.fail(demand_wire::DIED, now);
            }
            entry.activation.runtime = None;
            if entry.restart_after_stop {
                entry.activation.retry_at = now;
            }
        }
    }
    let disposition = services.get_mut(idx).map(|entry| {
        if entry.unit.recovery.is_some() {
            recovery_runtime::confirmed_exit(entry, exit_code, now)
        } else {
            entry.observe_confirmed_exit(exit_code, now)
        }
    });
    if disposition == Some(ExitDisposition::Restart) {
        let _ = spawn_service_at(services, idx, spawn_cap);
    }
}

/// Outcome of a stop request. Never reports success without confirmed death.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StopOutcome {
    Confirmed { pid: u32 },
    AlreadyStopped,
    Timeout { pid: u32 },
    KillFailed { pid: u32 },
    NotFound,
}

fn signal_service(services: &ServiceTable, idx: usize, pid: u32, signal: u32) -> Result<(), ()> {
    if let Some(entry) = services
        .get(idx)
        .filter(|entry| lifecycle_endpoint(&entry.unit).is_some())
    {
        let instance = entry
            .instance()
            .filter(|instance| instance.pid == u64::from(pid))
            .ok_or(())?;
        if signal == SIGTERM && lifecycle_endpoint(&entry.unit) == Some("sunbus") {
            if let Some(cap) = sunlight_ipc::nameserver_lookup_timeout("sunbus", 50) {
                if demand_wire::endpoint_identity(cap, pid, instance.generation).is_some()
                    && sunlight_ipc::ipc_call_timeout(
                        cap, IpcMsg::with_label(demand_wire::COMMIT_EXIT), 50,
                    ).is_ok_and(|reply| reply.label == demand_wire::OK)
                {
                    return Ok(());
                }
            }
        }
        return demand_wire::kill_instance(pid, instance.generation, signal)
            .then_some(())
            .ok_or(());
    }
    if let Some(entry) = services.get(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand {
            let r = entry.activation.runtime.ok_or(())?;
            return demand_wire::kill_instance(pid, r.process_generation, signal)
                .then_some(())
                .ok_or(());
        }
    }
    libc::kill(pid as u64, signal).map_err(|_| ())
}

fn stop_service(
    services: &mut ServiceTable,
    idx: usize,
    spawn_cap: CapabilityToken,
    restart_after_stop: bool,
) -> StopOutcome {
    if let Some(entry) = services.get_mut(idx) {
        if entry.unit.activation == ActivationPolicy::OnDemand
            && (matches!(entry.activation.phase, Phase::Starting | Phase::Ready)
                || entry.activation.runtime.is_some())
        {
            entry
                .activation
                .fail(demand_wire::STOPPED, monotonic_millis());
        }
    }
    // Reconcile before deciding; may clear stale active state.
    if let Some(pid) = services
        .get(idx)
        .filter(|entry| entry.unit.recovery.is_none())
        .and_then(entry_pid)
    {
        match observe_service_process(services, idx, pid) {
            ProcessObservation::Exited { code } => {
                apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32));
            }
            ProcessObservation::Gone => {
                apply_confirmed_exit(services, idx, spawn_cap, None);
            }
            ProcessObservation::Alive => {}
        }
    }

    let pid = services.get(idx).and_then(entry_pid);
    let Some(pid) = pid else {
        if let Some(entry) = services.get_mut(idx) {
            if entry.unit.recovery.is_some() {
                entry.recovery.reset();
                entry.waiting_for_dependencies = false;
                if !restart_after_stop {
                    entry.recovery.last_exit = lifecycle::RecoveryReason::AdministrativeStop;
                }
            }
            if restart_after_stop {
                // Nothing to stop; start replacement.
                if entry.unit.activation == ActivationPolicy::OnDemand
                    && entry.activation.runtime.is_none()
                {
                    entry.activation.retry_at = monotonic_millis();
                }
                entry.set_last_op(if restart_after_stop {
                    OP_RESTART
                } else {
                    OP_STOP
                });
                entry.mark_restarting(monotonic_millis(), monotonic_millis());
                return match spawn_service_at(services, idx, spawn_cap) {
                    Ok(_) => StopOutcome::Confirmed { pid: 0 },
                    Err(_) => StopOutcome::KillFailed { pid: 0 },
                };
            }
            entry.mark_stopped();
            entry.record_result(DETAIL_ALREADY_STOPPED, DETAIL_ALREADY_STOPPED, 0);
        }
        return StopOutcome::AlreadyStopped;
    };

    let started_at = match services.get(idx).map(|e| e.state) {
        Some(ServiceState::Starting { started_at, .. })
        | Some(ServiceState::Running { started_at, .. })
        | Some(ServiceState::Stopping { started_at, .. }) => started_at,
        _ => monotonic_millis(),
    };
    let now = monotonic_millis();
    if let Some(entry) = services.get_mut(idx) {
        entry.recovery.stop_reason = lifecycle::RecoveryReason::None;
        entry.set_last_op(if restart_after_stop {
            OP_RESTART
        } else {
            OP_STOP
        });
        entry.mark_stopping(pid, started_at, now, restart_after_stop);
    }

    // Deliver SIGTERM. Kill failures are recorded but we still wait for death
    // (process may exit for other reasons). Generic kill semantics are out of
    // scope for this patch — report outcomes truthfully only.
    if signal_service(services, idx, pid, SIGTERM).is_err() {
        serial_println!(
            "[SUNLIGHTD] SIGTERM failed for pid={} (process may ignore or kill unsupported)",
            pid
        );
    }

    let start = monotonic_millis();
    let mut sent_sigkill = false;
    loop {
        match observe_service_process(services, idx, pid) {
            ProcessObservation::Exited { code } => {
                apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32));
                return StopOutcome::Confirmed { pid };
            }
            ProcessObservation::Gone => {
                apply_confirmed_exit(services, idx, spawn_cap, None);
                return StopOutcome::Confirmed { pid };
            }
            ProcessObservation::Alive => {
                let elapsed = monotonic_millis().saturating_sub(start);
                if !sent_sigkill && elapsed >= STOP_GRACE_MS {
                    // Existing auto-SIGKILL escalation (preserved, not newly
                    // introduced). Wait remains bounded; no redesign of kill.
                    if signal_service(services, idx, pid, SIGKILL).is_err() {
                        serial_println!(
                            "[SUNLIGHTD] SIGKILL failed for pid={} — termination unconfirmed",
                            pid
                        );
                        if let Some(entry) = services.get_mut(idx) {
                            // Clear restart intent: must not spawn while old may live.
                            entry.restart_after_stop = false;
                            entry.record_result(DETAIL_KILL_FAILED, DETAIL_KILL_FAILED, pid);
                            entry.mark_stop_timeout(monotonic_millis());
                        }
                        return StopOutcome::KillFailed { pid };
                    }
                    sent_sigkill = true;
                }
                if elapsed >= STOP_DEADLINE_MS {
                    if let Some(entry) = services.get_mut(idx) {
                        // Abort restart: previous instance not confirmed dead.
                        entry.restart_after_stop = false;
                        entry.mark_stop_timeout(monotonic_millis());
                        entry.record_result(
                            DETAIL_STOP_TIMEOUT,
                            DETAIL_TERMINATION_UNCONFIRMED,
                            pid,
                        );
                    }
                    serial_println!(
                        "[SUNLIGHTD] stop timeout pid={} after {}ms (termination unconfirmed)",
                        pid,
                        STOP_DEADLINE_MS
                    );
                    return StopOutcome::Timeout { pid };
                }
                if services
                    .get(idx)
                    .is_some_and(|entry| entry.unit.recovery.is_some())
                {
                    let _ = sunlight_ipc::sleep_for_ns(5_000_000);
                } else {
                    sunlight_ipc::process_yield();
                }
            }
        }
    }
}

fn poll_service_exits(services: &mut ServiceTable, spawn_cap: CapabilityToken) {
    for idx in 0..services.count {
        let pid = services
            .get(idx)
            .filter(|entry| entry.unit.recovery.is_none())
            .and_then(entry_pid);
        let Some(pid) = pid else {
            continue;
        };
        match observe_service_process(services, idx, pid) {
            ProcessObservation::Exited { code } => {
                apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32));
            }
            ProcessObservation::Gone => {
                apply_confirmed_exit(services, idx, spawn_cap, None);
            }
            ProcessObservation::Alive => {}
        }
    }
}

fn reconcile_timezone_readiness(services: &mut ServiceTable) {
    let Some(idx) = services.find_by_name(TIMEZONE) else {
        return;
    };
    reconcile_lifecycle_readiness(services, idx);
}

fn reconcile_lifecycle_readiness(services: &mut ServiceTable, idx: usize) {
    let Some(entry) = services.get_mut(idx) else {
        return;
    };
    let Some(endpoint) = lifecycle_endpoint(&entry.unit) else {
        return;
    };
    let timezone = timezone_pilot(&entry.unit);
    let name = match endpoint {
        "sunbus" => "sunbus",
        "d2-fixture" => DEPENDENCY_PROVIDER,
        "d2-dependent" => DEPENDENCY_CLIENT,
        _ => "timezone",
    };
    let ServiceState::Starting {
        pid, started_at, ..
    } = entry.state
    else {
        return;
    };
    if entry.readiness != lifecycle::Readiness::Pending || entry.recovery_blocked {
        return;
    }
    let Some(instance) = entry.instance() else {
        return;
    };
    let recovery = entry.unit.recovery.is_some();
    let ready = (!recovery
        || monotonic_millis().saturating_sub(started_at) < TIMEZONE_READY_TIMEOUT_MS)
        && sunlight_ipc::nameserver_lookup_timeout(endpoint, 100).is_some_and(|cap| {
            demand_wire::endpoint_identity(cap, pid, instance.generation).is_some()
                && (!recovery
                    || sunlight_ipc::ipc_call_timeout(
                        cap,
                        IpcMsg::with_label(sunlight_ipc::TzMsg::GET_ZONE),
                        100,
                    )
                    .is_ok_and(|reply| reply.label == sunlight_ipc::TzMsg::REPLY))
        });
    if ready {
        if entry.mark_ready(instance, started_at) {
            if recovery {
                if timezone {
                    recovery_runtime::trace_instance("verified", pid, instance.generation);
                }
                entry.recovery.ready_since = Some(monotonic_millis());
                serial_println!(
                    "[SM03B] functional ready pid={} generation={} at={}",
                    pid,
                    instance.generation,
                    entry.recovery.ready_since.unwrap()
                );
            }
            serial_println!(
                "[SERVICE-LIFECYCLE] {} ready pid={} generation={} ready_ms={}",
                name,
                pid,
                instance.generation,
                monotonic_millis().saturating_sub(started_at)
            );
            if timezone {
                serial_println!("[SunlightOS] timezone OK");
            }
        }
    } else if monotonic_millis().saturating_sub(started_at) >= TIMEZONE_READY_TIMEOUT_MS {
        entry.mark_readiness_failed(FAILURE_STARTUP, 0);
        serial_println!(
            "[SERVICE-LIFECYCLE] {} readiness timeout pid={} generation={}",
            name,
            pid,
            instance.generation
        );
        if recovery {
            recovery_runtime::readiness_timeout(services, idx, pid, started_at);
        }
    }
}

fn find_service_idx_by_pid(services: &ServiceTable, pid: u32) -> Option<usize> {
    for idx in 0..services.count {
        let Some(entry) = services.get(idx) else {
            continue;
        };
        if entry_pid(entry) == Some(pid) {
            return Some(idx);
        }
    }
    None
}

fn accept_notification(services: &ServiceTable, idx: usize, pid: u32) -> bool {
    let current = services.get(idx).and_then(ServiceEntry::instance);
    current.is_some_and(|instance| {
        instance.pid == u64::from(pid)
            && sunlight_ipc::process_is_alive_generation(instance.pid, instance.generation)
    })
}

fn wait_for_spawn_cap() -> CapabilityToken {
    loop {
        if let Some(cap) = nameserver_lookup("spawn") {
            return cap;
        }
        sunlight_ipc::process_yield();
    }
}

fn dep_unit_to_ready_name(dep: &str) -> &str {
    let dep = dep.strip_suffix(".service").unwrap_or(dep);
    match dep {
        "timezone_service" => "tz",
        "timed" => "timed",
        "uac_service" => "uac",
        "sunlight-sessiond" => sunlight_ipc::SESSION_ENDPOINT,
        "sunlight-sm" => "sm",
        "rand_service" => "rand",
        "net_server" => "net",
        "vfs_server" => "vfs",
        "sunlight-gpu-comp" => sunlight_ipc::gpu_comp::ENDPOINT,
        "sunlight-thumbd" => "thumbd",
        "sunlight-docserv" => "docserv",
        "wiseowl-memorydb" => "wiseowl.memorydb.v1",
        // init-launched compositor; nameserver id is display_server, not the unit stem.
        "sunlight-display" => "display_server",
        other => other,
    }
}

fn unit_is_enabled(services: &ServiceTable, dep: &str) -> bool {
    let dep_service = dep.strip_suffix(".service").unwrap_or(dep);
    services
        .find_by_name(dep_service)
        .and_then(|idx| services.get(idx))
        .map(|entry| entry.enabled)
        .unwrap_or(true)
}

fn deps_ready(services: &ServiceTable, unit: &ServiceUnit) -> bool {
    for dep in &unit.requires {
        if !dependency_available(services, dep) {
            return false;
        }
    }
    for dep in &unit.after {
        if unit.requires.contains(dep) || !unit_is_enabled(services, dep) {
            continue;
        }
        if !dependency_available(services, dep) {
            return false;
        }
    }
    true
}

fn dependency_available(services: &ServiceTable, dep: &str) -> bool {
    let name = dep.strip_suffix(".service").unwrap_or(dep);
    if name == TIMEZONE
        || (cfg!(feature = "recovery-dependency-fixtures")
            && matches!(name, DEPENDENCY_PROVIDER | DEPENDENCY_CLIENT))
    {
        return services
            .find_by_name(name)
            .and_then(|idx| services.get(idx))
            .is_some_and(|entry| {
                entry.readiness == lifecycle::Readiness::Ready
                    && !entry.recovery_blocked
                    && lifecycle_endpoint(&entry.unit)
                        .and_then(|endpoint| sunlight_ipc::nameserver_lookup_timeout(endpoint, 100))
                        .zip(entry.instance())
                        .and_then(|(cap, instance)| {
                            demand_wire::endpoint_identity(
                                cap,
                                instance.pid as u32,
                                instance.generation,
                            )
                        })
                        .is_some()
            });
    }
    nameserver_lookup(dep_unit_to_ready_name(dep)).is_some()
}

fn autostart_services(
    services: &mut ServiceTable,
    startup: &mut BootStartup,
    spawn_cap: CapabilityToken,
) {
    if startup.is_complete() {
        if !startup.completion_logged {
            serial_println!("[SUNLIGHTD] Autostart queue drained");
            startup.completion_logged = true;
        }
        return;
    }

    for idx in 0..services.count {
        if !startup.is_pending(idx) {
            continue;
        }

        let Some(entry) = services.get(idx) else {
            startup.mark_done(idx);
            continue;
        };

        if !entry.enabled {
            services.get_mut(idx).unwrap().waiting_for_dependencies = false;
            startup.mark_done(idx);
            continue;
        }

        if !deps_ready(services, &entry.unit) {
            services.get_mut(idx).unwrap().waiting_for_dependencies = true;
            continue;
        }
        let _ = spawn_service_at(services, idx, spawn_cap);

        startup.mark_done(idx);
    }
}

/// Reply label codes for control operations.
const REPLY_OK: u64 = 1;
const REPLY_NOP: u64 = 2; // already in desired state (enable/disable no-op)
const REPLY_TIMEOUT: u64 = 3; // stop/restart deadline expired; termination unconfirmed
const REPLY_ERR: u64 = 0xff;

fn pack_control_err(reply: &mut IpcMsg, kind: u32, pid: u32, detail: u32, unconfirmed: bool) {
    ControlReply {
        kind,
        pid,
        detail,
        termination_unconfirmed: unconfirmed,
    }
    .pack(reply);
}

fn refresh_unit(services: &mut ServiceTable, idx: usize, spawn_cap: CapabilityToken) {
    if services
        .get(idx)
        .is_some_and(|entry| entry.unit.recovery.is_some())
    {
        return;
    }
    if let Some(pid) = services.get(idx).and_then(entry_pid) {
        match observe_service_process(services, idx, pid) {
            ProcessObservation::Exited { code } => {
                apply_confirmed_exit(services, idx, spawn_cap, Some(code as i32))
            }
            ProcessObservation::Gone => apply_confirmed_exit(services, idx, spawn_cap, None),
            ProcessObservation::Alive => {}
        }
    }
    if services
        .get(idx)
        .is_some_and(|entry| timezone_pilot(&entry.unit))
    {
        reconcile_timezone_readiness(services);
    }
}

fn inspect_lifecycle(msg: &IpcMsg, services: &ServiceTable) -> Option<IpcMsg> {
    match msg.label {
        lifecycle::RECOVERY => Some(
            services
                .find_by_name(&extract_unit_name(msg))
                .and_then(|idx| services.get(idx))
                .map_or(IpcMsg::with_label(REPLY_ERR), recovery_runtime::inspect),
        ),
        lifecycle::STATUS => {
            let idx = match services.find_by_name(&extract_unit_name(msg)) {
                Some(idx) => idx,
                None => return Some(IpcMsg::with_label(REPLY_ERR)),
            };
            let entry = services.get(idx).unwrap();
            #[cfg(feature = "ssh-dev")]
            if lifecycle_endpoint(&entry.unit) == Some("sunbus") {
                if let Some(instance) = entry.instance() {
                    if let Some(sample) = demand_wire::instance_account(instance.pid as u32,instance.generation) {
                        serial_println!(
                            "[SUNBUS-ACCOUNT] pid={} ms={} runtime_ns={} mapped_pages={} shared_pages={}",
                            instance.pid, monotonic_millis(), sample[0], sample[1], sample[2]
                        );
                    }
                }
            }
            let startup = match (entry.unit.activation, entry.enabled) {
                (ActivationPolicy::OnDemand, true) => 2,
                (ActivationPolicy::Resident, true) => 1,
                _ => 0,
            };
            let exit = entry.diagnostics.last_exit_status;
            let flags = entry.lifecycle_state() as u64
                | ((entry.readiness as u64) << 8)
                | ((entry.last_readiness as u64) << 16)
                | (startup << 24)
                | (u64::from(entry.last_failure.0 & 0xff) << 32)
                | (u64::from(exit.is_some()) << 40);
            Some(
                IpcMsg::with_label(REPLY_OK)
                    .word(0, flags)
                    .word(
                        1,
                        u64::from(entry.state.pid().unwrap_or(0))
                            | (u64::from(entry.total_restarts) << 32),
                    )
                    .word(2, entry.generation)
                    .word(
                        3,
                        u64::from(exit.unwrap_or_default() as u32)
                            | (u64::from(entry.last_failure.1) << 32),
                    ),
            )
        }
        lifecycle::LIST => {
            let mut reply = IpcMsg::empty();
            if let Some(entry) = usize::try_from(msg.words[0])
                .ok()
                .and_then(|idx| services.get(idx))
            {
                reply.label = REPLY_OK;
                sunlightd::ipc::pack_unit_name(&mut reply, binary_name_of(&entry.unit.exec_start));
                reply.word_count = 4;
            }
            Some(reply)
        }
        lifecycle::DEPENDENCIES => {
            let mut request = *msg;
            let offset = (request.words[3] >> 56) as usize;
            request.words[3] &= u64::MAX >> 8;
            let Some(entry) = services
                .find_by_name(&extract_unit_name(&request))
                .and_then(|idx| services.get(idx))
            else {
                return Some(IpcMsg::with_label(lifecycle::DEP_UNKNOWN_UNIT));
            };
            let unit = &entry.unit;
            let mut deps = unit
                .requires
                .iter()
                .map(|dep| (lifecycle::DEP_REQUIRES, dep))
                .chain(
                    unit.after
                        .iter()
                        .filter(|dep| !unit.requires.contains(dep))
                        .map(|dep| (lifecycle::DEP_AFTER, dep)),
                )
                .chain(unit.wants.iter().map(|dep| (lifecycle::DEP_WANTS, dep)));
            let Some((kind, dep)) = deps.nth(offset) else {
                return Some(IpcMsg::with_label(lifecycle::DEP_END));
            };
            let status = if kind == lifecycle::DEP_AFTER && !unit_is_enabled(services, dep) {
                lifecycle::DEP_SKIPPED
            } else if dependency_available(services, dep) {
                lifecycle::DEP_AVAILABLE
            } else {
                0
            };
            let mut reply = IpcMsg::with_label(kind | status);
            sunlightd::ipc::pack_unit_name(&mut reply, dep);
            reply.word_count = 4;
            Some(reply)
        }
        _ => None,
    }
}

/// Handle control IPC messages
fn handle_control_message(
    msg: &IpcMsg,
    services: &mut ServiceTable,
    spawn_cap: CapabilityToken,
) -> IpcMsg {
    let mut reply = IpcMsg::empty();

    let op = match SunlightdOp::from_u32(msg.label as u32) {
        Some(op) => op,
        None => {
            reply.label = REPLY_ERR;
            pack_control_err(&mut reply, DETAIL_NONE, 0, 0, false);
            return reply;
        }
    };

    if matches!(op, SunlightdOp::Stop | SunlightdOp::Restart) {
        let name = extract_unit_name(msg);
        if services
            .find_by_name(&name)
            .and_then(|i| services.get(i))
            .is_some_and(|e| e.unit.idle.unload_when_idle && e.activation.runtime.is_some())
        {
            // Cooperative units must never reach legacy SIGKILL escalation.
            reply.label = REPLY_ERR;
            pack_control_err(&mut reply, DETAIL_TRANSITION_BUSY, 0, 0, true);
            return reply;
        }
    }

    match op {
        SunlightdOp::Start => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                if let Some(entry) = services.get_mut(idx) {
                    entry.set_last_op(OP_START);
                    if entry.unit.recovery.is_some()
                        && !entry.state.may_still_be_alive()
                        && !entry.recovery_blocked
                        && !recovery_runtime::shutdown()
                    {
                        entry.recovery.reset();
                    }
                }
                // Stopping / timed-out active instances must not be duplicated.
                if let Some(entry) = services.get(idx) {
                    if matches!(entry.state, ServiceState::Stopping { .. }) {
                        let pid = entry.state.pid().unwrap_or(0);
                        reply.label = REPLY_ERR;
                        pack_control_err(
                            &mut reply,
                            DETAIL_TRANSITION_BUSY,
                            pid,
                            DETAIL_IN_PROGRESS,
                            true,
                        );
                        if let Some(entry) = services.get_mut(idx) {
                            entry.record_result(
                                DETAIL_TRANSITION_BUSY,
                                DETAIL_TRANSITION_BUSY,
                                pid,
                            );
                        }
                        return reply;
                    }
                }
                match spawn_service_at(services, idx, spawn_cap) {
                    Ok(pid) => {
                        reply.label = REPLY_OK;
                        pack_control_err(&mut reply, DETAIL_NONE, pid, 0, false);
                        if let Some(entry) = services.get_mut(idx) {
                            entry.record_result(DETAIL_NONE, DETAIL_NONE, 0);
                        }
                    }
                    Err(DETAIL_ALREADY_RUNNING) => {
                        let pid = services.get(idx).and_then(entry_pid).unwrap_or(0);
                        reply.label = REPLY_NOP;
                        pack_control_err(&mut reply, DETAIL_ALREADY_RUNNING, pid, 0, false);
                    }
                    Err(kind) => {
                        reply.label = REPLY_ERR;
                        pack_control_err(&mut reply, kind, 0, 0, false);
                    }
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::Stop => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                match stop_service(services, idx, spawn_cap, false) {
                    StopOutcome::Confirmed { pid, .. } => {
                        reply.label = REPLY_OK;
                        pack_control_err(&mut reply, DETAIL_NONE, pid, 0, false);
                    }
                    StopOutcome::AlreadyStopped => {
                        reply.label = REPLY_NOP;
                        pack_control_err(&mut reply, DETAIL_ALREADY_STOPPED, 0, 0, false);
                    }
                    StopOutcome::Timeout { pid } => {
                        reply.label = REPLY_TIMEOUT;
                        pack_control_err(
                            &mut reply,
                            DETAIL_STOP_TIMEOUT,
                            pid,
                            DETAIL_TERMINATION_UNCONFIRMED,
                            true,
                        );
                    }
                    StopOutcome::KillFailed { pid } => {
                        reply.label = REPLY_TIMEOUT;
                        pack_control_err(
                            &mut reply,
                            DETAIL_KILL_FAILED,
                            pid,
                            DETAIL_TERMINATION_UNCONFIRMED,
                            true,
                        );
                    }
                    StopOutcome::NotFound => {
                        reply.label = REPLY_ERR;
                        pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
                    }
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::Restart => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                let entry = services.get(idx).unwrap();
                let pilot = timezone_pilot(&entry.unit);
                let scoped_fixture = (cfg!(feature = "session-h4-test")
                    && matches!(
                        binary_name_of(&entry.unit.exec_start),
                        "uac_service" | "sunlight-sessiond"
                    ))
                    || (cfg!(feature = "ssh-dev")
                        && entry.unit.exec_start == "/sbin/ssh-dev-worker");
                if !pilot && !scoped_fixture && lifecycle_endpoint(&entry.unit) != Some("sunbus") {
                    reply.label = REPLY_ERR;
                    pack_control_err(
                        &mut reply,
                        sunlightd::supervisor::DETAIL_RECOVERY_BLOCKED,
                        0,
                        0,
                        false,
                    );
                    return reply;
                }
                if entry.recovery_blocked {
                    reply.label = REPLY_ERR;
                    pack_control_err(
                        &mut reply,
                        DETAIL_TERMINATION_UNCONFIRMED,
                        entry_pid(entry).unwrap_or(0),
                        0,
                        true,
                    );
                    return reply;
                }
                #[cfg(feature = "session-h4-test")]
                if unit_name == "uac_service" || unit_name == "sunlight-sessiond" {
                    sunlight_ipc::debug_log(&alloc::format!(
                        "[H4-MANAGER] checkpoint=accepted sender={} target={}",
                        msg.badge,
                        services.get(idx).and_then(entry_pid).unwrap_or(0)
                    ));
                }
                match stop_service(services, idx, spawn_cap, true) {
                    StopOutcome::Confirmed { pid } => {
                        if let Some(replacement_pid) = services.get(idx).and_then(entry_pid) {
                            reply.label = REPLY_OK;
                            pack_control_err(&mut reply, DETAIL_NONE, replacement_pid, 0, false);
                        } else {
                            // Confirmed stop but replacement spawn failed.
                            let kind = services
                                .get(idx)
                                .map(|e| e.diagnostics.last_error_kind)
                                .filter(|k| *k != DETAIL_NONE)
                                .unwrap_or(DETAIL_SPAWN);
                            reply.label = REPLY_ERR;
                            pack_control_err(&mut reply, kind, pid, 0, false);
                        }
                    }
                    StopOutcome::AlreadyStopped => {
                        // stop_service already attempted start when restart_after_stop
                        // and no pid; if still inactive, report spawn error.
                        if services
                            .get(idx)
                            .map(|e| e.state.is_active())
                            .unwrap_or(false)
                        {
                            reply.label = REPLY_OK;
                            let pid = services.get(idx).and_then(entry_pid).unwrap_or(0);
                            pack_control_err(&mut reply, DETAIL_NONE, pid, 0, false);
                        } else {
                            let kind = services
                                .get(idx)
                                .map(|e| e.diagnostics.last_error_kind)
                                .filter(|k| *k != DETAIL_NONE && *k != DETAIL_ALREADY_STOPPED)
                                .unwrap_or(DETAIL_SPAWN);
                            reply.label = REPLY_ERR;
                            pack_control_err(&mut reply, kind, 0, 0, false);
                        }
                    }
                    StopOutcome::Timeout { pid } => {
                        // Must not start a replacement while old instance may live.
                        if let Some(entry) = services.get_mut(idx) {
                            entry.record_result(DETAIL_RESTART_ABORTED, DETAIL_STOP_TIMEOUT, pid);
                        }
                        reply.label = REPLY_TIMEOUT;
                        pack_control_err(
                            &mut reply,
                            DETAIL_RESTART_ABORTED,
                            pid,
                            DETAIL_TERMINATION_UNCONFIRMED,
                            true,
                        );
                    }
                    StopOutcome::KillFailed { pid } => {
                        if let Some(entry) = services.get_mut(idx) {
                            entry.record_result(DETAIL_RESTART_ABORTED, DETAIL_KILL_FAILED, pid);
                        }
                        reply.label = REPLY_TIMEOUT;
                        pack_control_err(
                            &mut reply,
                            DETAIL_RESTART_ABORTED,
                            pid,
                            DETAIL_TERMINATION_UNCONFIRMED,
                            true,
                        );
                    }
                    StopOutcome::NotFound => {
                        reply.label = REPLY_ERR;
                        pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
                    }
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::Reload => {
            // Unit files are compiled-in; reload is a no-op but not an error.
            reply.label = REPLY_OK;
        }

        SunlightdOp::Enable => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                if services
                    .get(idx)
                    .map(|entry| entry.enabled)
                    .unwrap_or(false)
                {
                    reply.label = REPLY_NOP;
                } else {
                    if let Some(entry) = services.get_mut(idx) {
                        entry.enabled = true;
                    }
                    match persist_enabled_state(services) {
                        Ok(()) => reply.label = REPLY_OK,
                        Err(err) => {
                            if let Some(entry) = services.get_mut(idx) {
                                entry.enabled = false;
                            }
                            serial_println!(
                                "[SUNLIGHTD] enable persist failed for {}: {}",
                                unit_name,
                                err
                            );
                            reply.label = REPLY_ERR;
                        }
                    }
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::Disable => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                if !services.get(idx).map(|entry| entry.enabled).unwrap_or(true) {
                    reply.label = REPLY_NOP;
                } else {
                    if let Some(entry) = services.get_mut(idx) {
                        entry.enabled = false;
                    }
                    match persist_enabled_state(services) {
                        Ok(()) => reply.label = REPLY_OK,
                        Err(err) => {
                            if let Some(entry) = services.get_mut(idx) {
                                entry.enabled = true;
                            }
                            serial_println!(
                                "[SUNLIGHTD] disable persist failed for {}: {}",
                                unit_name,
                                err
                            );
                            reply.label = REPLY_ERR;
                        }
                    }
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::NotifyReady => {
            if find_service_idx_by_pid(services, msg.badge as u32)
                .and_then(|i| services.get(i))
                .is_some_and(|e| e.unit.activation == ActivationPolicy::OnDemand)
            {
                return demand_wire::error(demand_wire::STALE);
            }
            let pid = msg.badge as u32;
            if let Some(idx) = find_service_idx_by_pid(services, pid) {
                let next = services
                    .get(idx)
                    .filter(|entry| !timezone_pilot(&entry.unit))
                    .and_then(|entry| match entry.state {
                        ServiceState::Starting {
                            pid, started_at, ..
                        } => Some((pid, started_at)),
                        ServiceState::Running { pid, started_at } => Some((pid, started_at)),
                        _ => None,
                    });
                if let Some((_, started_at)) =
                    next.filter(|_| accept_notification(services, idx, pid))
                {
                    let entry = services.get_mut(idx).unwrap();
                    reply.label = if entry.mark_ready(entry.instance().unwrap(), started_at) {
                        REPLY_OK
                    } else {
                        REPLY_ERR
                    };
                } else {
                    reply.label = REPLY_ERR;
                }
            } else {
                reply.label = REPLY_ERR;
            }
        }

        SunlightdOp::NotifyFailed => {
            if find_service_idx_by_pid(services, msg.badge as u32)
                .and_then(|i| services.get(i))
                .is_some_and(|e| e.unit.activation == ActivationPolicy::OnDemand)
            {
                return demand_wire::error(demand_wire::STALE);
            }
            let pid = msg.badge as u32;
            if let Some(idx) = find_service_idx_by_pid(services, pid).filter(|&idx| {
                accept_notification(services, idx, pid)
                    && services.get(idx).is_some_and(|entry| {
                        !timezone_pilot(&entry.unit)
                            && matches!(
                                entry.state,
                                ServiceState::Starting { .. } | ServiceState::Running { .. }
                            )
                    })
            }) {
                let exit_code = msg.words[0] as i32;
                let detail = (msg.words[1] as u32).max(FAILURE_STARTUP);
                if let Some(entry) = services.get_mut(idx) {
                    entry.mark_readiness_failed(detail, exit_code as u32);
                }
                reply.label = REPLY_OK;
            } else {
                reply.label = REPLY_ERR;
            }
        }

        SunlightdOp::Status => {
            let unit_name = extract_unit_name(msg);
            if let Some(idx) = services.find_by_name(&unit_name) {
                // Cheap liveness reconcile on status so operators see truth.
                refresh_unit(services, idx, spawn_cap);
                if let Some(entry) = services.get(idx) {
                    let status = StatusReply::from_entry(
                        entry.state,
                        entry.enabled,
                        entry.restart_count,
                        &entry.diagnostics,
                        entry.last_status_detail,
                    );
                    status.pack(&mut reply);
                    reply.label = REPLY_OK;
                }
            } else {
                reply.label = REPLY_ERR;
                pack_control_err(&mut reply, DETAIL_NOT_FOUND, 0, 0, false);
            }
        }

        SunlightdOp::List => {
            // words[0] from client = requested index
            let idx = msg.words[0] as usize;
            if idx < services.count {
                if let Some(entry) = services.get(idx) {
                    let mut name = heapless::String::<64>::new();
                    let _ = name.push_str(binary_name_of(&entry.unit.exec_start));
                    let list_entry = ListEntry {
                        name,
                        state: entry.state.wire_code(),
                        pid: entry.state.pid().unwrap_or(0),
                        restarts: entry.restart_count,
                        enabled: entry.enabled,
                    };
                    list_entry.pack(&mut reply, services.count);
                    reply.label = REPLY_OK;
                }
            }
            // label stays 0 when idx >= count → client stops iterating
        }

        SunlightdOp::GetLog => {
            reply.label = REPLY_ERR; // not yet implemented
        }
    }

    reply
}

#[cfg(feature = "identity-phase-c-test")]
struct IdentityPhaseCGate {
    step: u8,
    started_ms: u64,
    first_pid: u32,
    duplicate_pid: u32,
    last_probe_ms: u64,
}

#[cfg(feature = "identity-phase-c-test")]
impl IdentityPhaseCGate {
    const fn new() -> Self {
        Self {
            step: 0,
            started_ms: 0,
            first_pid: 0,
            duplicate_pid: 0,
            last_probe_ms: 0,
        }
    }

    fn index_memorydb_ready() -> Option<bool> {
        let cap = nameserver_lookup("wiseowl.index.v1")?;
        let reply = sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(0x4E0E), 3_000).ok()?;
        // The native register IPC ABI carries words 0..3. GetHealth's word 3
        // is a nonzero MemoryDB generation only while the connection is Ready.
        (reply.label == 0x4E80).then_some(reply.words[3] != 0)
    }

    fn consumer_ready(endpoint: &str, op: u64, reply_label: u64) -> Option<bool> {
        let cap = nameserver_lookup(endpoint)?;
        let reply =
            sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(op).word(0, 0xC1A0_0001), 3_000)
                .ok()?;
        (reply.label == reply_label).then_some(reply.words[0] == 1)
    }

    fn brain_ready() -> Option<bool> {
        Self::consumer_ready("wiseowl.brain.v1", 0xB00E, 0xBF80)
    }

    fn memory_ready() -> Option<bool> {
        Self::consumer_ready("wiseowl-memoryd", 0x4F10, 0x4F80)
    }

    fn memory_ram_available() -> bool {
        let Some(cap) = nameserver_lookup("wiseowl-memoryd") else {
            return false;
        };
        let Ok(reply) = sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(0x4F02), 3_000)
        else {
            return false;
        };
        reply.label == 0x4F80 && reply.words[0] == 2 && reply.words[1] != 0
    }

    fn poll(&mut self, services: &mut ServiceTable, spawn_cap: CapabilityToken) {
        let Some(idx) = services.find_by_name("wiseowl-memorydb") else {
            return;
        };
        match self.step {
            0 => {
                if nameserver_lookup("wiseowl.memorydb.v1").is_none()
                    || nameserver_lookup("wiseowl.index.v1").is_none()
                    || nameserver_lookup("wiseowl.brain.v1").is_none()
                    || nameserver_lookup("wiseowl-memoryd").is_none()
                {
                    return;
                }
                if Self::index_memorydb_ready() != Some(true)
                    || Self::brain_ready() != Some(true)
                    || Self::memory_ready() != Some(true)
                {
                    return;
                }
                serial_println!("[WISEOWL-IDENTITY-C] consumers initially active");
                let Some(first_pid) = services.get(idx).and_then(entry_pid) else {
                    return;
                };
                let Some(unit) = services.get(idx).map(|entry| entry.unit.clone()) else {
                    return;
                };
                let Some((uid, gid)) = lookup_user_credentials(unit.user.as_str()) else {
                    return;
                };
                let duplicate = spawn_named_with_identity(
                    spawn_cap,
                    &unit.exec_start,
                    "wiseowl-memorydb",
                    uid,
                    gid,
                    unit.capability_mask,
                    false,
                    false,
                );
                match duplicate {
                    Ok((pid, _)) => {
                        self.first_pid = first_pid;
                        self.duplicate_pid = pid;
                        self.started_ms = monotonic_millis();
                        self.step = 1;
                        serial_println!(
                            "[WISEOWL-IDENTITY-C] duplicate launched first={} second={}",
                            first_pid,
                            pid
                        );
                    }
                    Err(error) => serial_println!(
                        "[WISEOWL-IDENTITY-C] duplicate launch failed detail={}",
                        error
                    ),
                }
            }
            1 if monotonic_millis().saturating_sub(self.started_ms) >= 2000 => {
                let _ = libc::kill(self.duplicate_pid as u64, SIGKILL);
                if matches!(
                    observe_managed_process(self.duplicate_pid),
                    ProcessObservation::Alive
                ) {
                    return;
                }
                serial_println!(
                    "[WISEOWL-IDENTITY-C] duplicate stopped pid={}",
                    self.duplicate_pid
                );
                match stop_service(services, idx, spawn_cap, false) {
                    StopOutcome::Confirmed { pid } if pid == self.first_pid => {
                        self.step = 2;
                        serial_println!(
                            "[WISEOWL-IDENTITY-C] MemoryDB-only restart old_pid={}",
                            pid
                        );
                    }
                    _ => serial_println!("[WISEOWL-IDENTITY-C] MemoryDB-only restart failed"),
                }
            }
            2 => {
                if monotonic_millis().saturating_sub(self.last_probe_ms) < 100 {
                    return;
                }
                self.last_probe_ms = monotonic_millis();
                if Self::index_memorydb_ready() != Some(false)
                    || Self::brain_ready() != Some(false)
                    || Self::memory_ready() != Some(false)
                    || !Self::memory_ram_available()
                {
                    return;
                }
                serial_println!(
                    "[WISEOWL-IDENTITY-C] memory RAM session available while durable blocked"
                );
                serial_println!("[WISEOWL-IDENTITY-C] consumers paused while MemoryDB absent");
                match spawn_service_at(services, idx, spawn_cap) {
                    Ok(_) => {
                        self.step = 3;
                        self.started_ms = monotonic_millis();
                    }
                    Err(error) => serial_println!(
                        "[WISEOWL-IDENTITY-C] replacement spawn failed detail={}",
                        error
                    ),
                }
            }
            3 => {
                if monotonic_millis().saturating_sub(self.last_probe_ms) < 100 {
                    return;
                }
                self.last_probe_ms = monotonic_millis();
                let replacement = services.get(idx).and_then(entry_pid);
                let index_ready = Self::index_memorydb_ready();
                let brain_ready = Self::brain_ready();
                let memory_ready = Self::memory_ready();
                if monotonic_millis().saturating_sub(self.started_ms) >= 3000 {
                    let db_ready = nameserver_lookup("wiseowl.memorydb.v1")
                        .and_then(|cap| {
                            sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(0x4D0F), 1_000)
                                .ok()
                        })
                        .map(|reply| reply.words[0])
                        .unwrap_or(2);
                    serial_println!(
                        "[WISEOWL-IDENTITY-C] replacement probe pid={} index={} db={}",
                        replacement.unwrap_or(0),
                        match index_ready {
                            Some(true) => 1,
                            Some(false) => 0,
                            None => 2,
                        },
                        db_ready
                    );
                    self.started_ms = monotonic_millis();
                }
                if replacement.is_some_and(|pid| pid != self.first_pid)
                    && nameserver_lookup("wiseowl.memorydb.v1").is_some()
                    && index_ready == Some(true)
                    && brain_ready == Some(true)
                    && memory_ready == Some(true)
                {
                    serial_println!(
                        "[WISEOWL-IDENTITY-C] replacement ready old_pid={} new_pid={}",
                        self.first_pid,
                        replacement.unwrap_or(0)
                    );
                    self.step = 4;
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "recovery-test")]
static RECOVERY_TEST_STAGE: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "recovery-test")]
fn recovery_test_fault(stage: u64, services: &ServiceTable, idx: usize) {
    if RECOVERY_TEST_STAGE.load(core::sync::atomic::Ordering::Acquire) == stage
        && binary_name_of(&services.get(idx).unwrap().unit.exec_start) == "d3-parent"
    {
        serial_println!(
            "[D36R-FAULT] stage={} at_ms={} holds={} phase={}",
            stage,
            monotonic_millis(),
            services.dependencies.count(),
            services.get(idx).unwrap().activation.phase as u64
        );
        sunlight_ipc::ProcessExit::exit(86);
    }
}

fn recovery_message(msg: &IpcMsg) -> Option<IpcMsg> {
    use sunlight_ipc::supervision as own;
    #[cfg(feature = "recovery-test")]
    if msg.label == own::TEST_ARM {
        RECOVERY_TEST_STAGE.store(msg.words[0], core::sync::atomic::Ordering::Release);
        return Some(IpcMsg::with_label(demand_wire::OK));
    }
    #[cfg(feature = "recovery-test")]
    if msg.label == own::TEST_CRASH {
        sunlight_ipc::ipc_reply(IpcMsg::with_label(demand_wire::OK));
        sunlight_ipc::ProcessExit::exit(86);
    }
    #[cfg(feature = "recovery-test")]
    if msg.label == own::TEST_PROBE {
        let cap = CapabilityToken(msg.words[0]);
        let pid = msg.words[1] as u32;
        let generation = msg.words[2];
        assert!(demand_wire::endpoint_identity(cap, pid, generation).is_none());
        // SIGCHLD is non-destructive even if this denial check regresses.
        assert!(!demand_wire::kill_instance(pid, generation, 17));
        assert!(!demand_wire::release_reap_receipt(pid, generation));
        assert!(sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(1), 100).is_err());
        assert!(libc::spawn(b"/sbin/d1-fixture", &[], None).is_err());
        assert!(libc::open(b"/etc/passwd").is_err());
        assert!(libc::kill(pid as u64, 17).is_err());
        serial_println!("[D36R-TEST] blocked authority probes PASS");
        return Some(IpcMsg::with_label(demand_wire::OK));
    }
    let operation = match msg.label {
        own::RPC_STATUS => own::STATUS,
        own::RPC_RECORD => own::RECORD,
        own::RPC_DETAIL => own::DETAIL,
        own::RPC_ACCOUNT => own::ACCOUNT,
        own::RPC_PATH => own::PATH,
        _ => return None,
    };
    Some(match own::query(operation, msg.words[0]) {
        Some(words) => IpcMsg::with_label(demand_wire::OK)
            .word(0, words[0])
            .word(1, words[1])
            .word(2, words[2])
            .word(3, words[3]),
        None => demand_wire::error(demand_wire::STALE),
    })
}

fn recovery_blocked_loop(ep: sunlight_ipc::EndpointId) -> ! {
    use sunlight_ipc::supervision as own;
    let status = own::query(own::STATUS, 0).expect("diagnostic supervisor grant");
    serial_println!(
        "[D36R] RecoveryBlocked epoch={} retained={} attempts={} leases=unknown holds=unknown",
        status[1],
        status[2],
        status[3]
    );
    // No unit loading, startup queue, graph reconstruction, lease expiry or stop.
    loop {
        if let Some(msg) = sunlight_ipc::ipc_recv_timeout(ep, 500) {
            let reply =
                recovery_message(&msg).unwrap_or_else(|| demand_wire::error(own::ERROR_BLOCKED));
            sunlight_ipc::ipc_reply(reply);
        }
    }
}

#[cfg(not(test))]
#[no_mangle]
fn _start() -> ! {
    sunlight_ipc::debug_log("[SUNLIGHTD] main() reached\n");
    serial_println!("[SUNLIGHTD] Starting sunlightd v0.2");

    // A basename, PID or existing endpoint never grants management authority.
    let Some(ownership) = sunlight_ipc::supervision::query(sunlight_ipc::supervision::STATUS, 0)
    else {
        serial_println!("[SUNLIGHTD] no kernel supervisor grant; startup rejected");
        sunlight_ipc::ProcessExit::exit(1);
    };
    #[cfg(feature = "recovery-test")]
    if ownership[0] == sunlight_ipc::supervision::BLOCKED
        && option_env!("D36R_SCENARIO") == Some("registration-timeout")
    {
        let pause = endpoint_create();
        let _ = sunlight_ipc::ipc_recv_timeout(pause, 6200);
        assert!(sunlight_ipc::endpoint_destroy(pause));
    }
    // Register self FIRST (before any other IPC lookups, to avoid deadlock)
    let ep = endpoint_create();
    if !nameserver_register("sunlightd", ep) {
        // A live-name conflict or registration failure must not leave an
        // undiscoverable manager launching another set of resident services.
        // This guard does not reconcile services left by a dead manager; Init
        // must not enable automatic restart without that ownership contract.
        serial_println!("[SUNLIGHTD] registration rejected; refusing service startup");
        sunlight_ipc::ProcessExit::exit(1);
    }
    serial_println!("[SUNLIGHTD] Registered as 'sunlightd'");
    #[cfg(feature = "recovery-test")]
    {
        let competing = endpoint_create();
        assert!(!nameserver_register("sunlightd", competing));
        assert!(sunlight_ipc::endpoint_destroy(competing));
        serial_println!("[D36R-TEST] conflicting endpoint registration rejected PASS");
    }
    if ownership[0] != sunlight_ipc::supervision::ACTIVE {
        recovery_blocked_loop(ep);
    }

    // Load unit files
    let (mut services, _sockets) = load_units();
    recovery_runtime::register(&mut services, ep);
    load_persisted_enabled_state(&mut services);
    serial_println!("[SUNLIGHTD] Loaded {} service units", services.count);

    // Build dependency graph (validates the declarative dependency metadata)
    let _order = match build_dep_graph(&services) {
        Ok(o) => o,
        Err(e) => {
            serial_println!("[SUNLIGHTD] ERROR: {}", e);
            loop {}
        }
    };

    serial_println!("[SUNLIGHTD] Autostart: parallel where possible, gated by service readiness");
    serial_println!("[SUNLIGHTD] TLS waits for rand_service, sunlight-kv, and the network stack");
    serial_println!("[SunlightOS] sunlightd OK");

    // Spawn enabled services owned by sunlightd (kernel/init own vfs/net/tty — not our job).
    // Independent services can launch together; dependent services wait until
    // their providers have registered with the nameserver.
    let spawn_cap = wait_for_spawn_cap();
    let mut startup = BootStartup::new(&services);
    #[cfg(feature = "recovery-dependency-fixtures")]
    if let Some(idx) = services.find_by_name(DEPENDENCY_PROVIDER) {
        startup.mark_done(idx);
    }
    autostart_services(&mut services, &mut startup, spawn_cap);

    #[cfg(feature = "identity-phase-c-test")]
    let mut identity_phase_c_gate = IdentityPhaseCGate::new();

    // Incoming calls wake immediately; a 50 ms deadline drives dependency
    // startup and exit supervision without a permanently runnable poll loop.
    let mut demand = DemandManager::new();
    #[cfg(feature = "gpu-comp-test")]
    let mut gate = gpu_gate::Gate::default();
    loop {
        demand.tick(&mut services, spawn_cap);
        poll_service_exits(&mut services, spawn_cap);
        recovery_runtime::tick(&mut services, spawn_cap);
        reconcile_timezone_readiness(&mut services);
        if let Some(idx) = services.find_by_name("sunbus") {
            reconcile_lifecycle_readiness(&mut services, idx);
        }
        #[cfg(feature = "recovery-dependency-fixtures")]
        for name in [DEPENDENCY_PROVIDER, DEPENDENCY_CLIENT] {
            if let Some(idx) = services.find_by_name(name) {
                reconcile_lifecycle_readiness(&mut services, idx);
            }
        }
        #[cfg(feature = "gpu-comp-test")]
        gate.poll(&services, spawn_cap);
        autostart_services(&mut services, &mut startup, spawn_cap);
        #[cfg(feature = "identity-phase-c-test")]
        identity_phase_c_gate.poll(&mut services, spawn_cap);
        let timeout = recovery_runtime::receive_timeout(&services, demand.receive_timeout());
        if let Some(msg) = sunlight_ipc::ipc_recv_timeout(ep, timeout) {
            if msg.label == sunlight_ipc::supervision::REAP_CHANGED && msg.badge == 0 {
                recovery_runtime::changed(&mut services, spawn_cap);
                continue;
            }
            let reply = if let Some(reply) = recovery_message(&msg) {
                reply
            } else if let Some(reply) = inspect_lifecycle(&msg, &services) {
                reply
            } else if demand_runtime::is_demand_op(msg.label) {
                demand.handle(&msg, &mut services)
            } else {
                handle_control_message(&msg, &mut services, spawn_cap)
            };
            if matches!(msg.label, 1..=3) {
                demand.control_changed(&mut services);
            }
            // Commit an immediate resolution reply before maintenance can
            // close that generation's admission barrier. Deferred D1
            // replies have already relinquished the current reply target.
            sunlight_ipc::ipc_reply(reply);
            #[cfg(feature = "recovery-test")]
            if msg.label == demand_wire::HELLO && reply.label == demand_wire::OK {
                if let Some(idx) = find_service_idx_by_pid(&services, msg.badge as u32) {
                    recovery_test_fault(1, &services, idx);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_for_test() -> ServiceTable {
        let (services, _) = load_units();
        services
    }

    #[test]
    fn compiled_default_for_solar_is_disabled() {
        let services = load_for_test();
        let idx = services.find_by_name("solar").expect("solar service");
        assert!(!services.get(idx).unwrap().enabled);
    }

    #[test]
    fn sunbus_is_a_tracked_boot_unit() {
        let services = load_for_test();
        let bus = services.get(services.find_by_name("sunbus").unwrap()).unwrap();
        assert!(bus.enabled);
        assert_eq!(lifecycle_endpoint(&bus.unit), Some("sunbus"));
        assert!(!lifecycle::bootstrap_owned("sunbus"));
    }

    #[test]
    fn recovery_profile_admits_only_timezone_and_opt_in_fixtures() {
        let services = load_for_test();
        let admitted: usize = (0..services.count)
            .filter(|&idx| {
                let entry = services.get(idx).unwrap();
                if entry.unit.recovery.is_some() {
                    assert!(timezone_pilot(&entry.unit) || dependency_fixture(&entry.unit));
                    true
                } else {
                    false
                }
            })
            .count();
        assert_eq!(
            admitted,
            usize::from(cfg!(feature = "timezone-recovery"))
                + 2 * usize::from(cfg!(feature = "recovery-dependency-fixtures"))
        );
        let mut table = ServiceTable::new();
        let unit = parse_service_unit(
            b"[Service]\nExecStart=/sbin/wiseowl-memorydb\nRecoveryLimits=250 8000 5 60000 60000\n",
        )
        .unwrap();
        assert!(table.add(unit).is_err());
    }

    #[test]
    fn tls_service_can_resolve_secure_random_provider() {
        let services = load_for_test();
        let idx = services
            .find_by_name("sunlight-tls")
            .expect("sunlight-tls service");
        let mask = services.get(idx).unwrap().unit.capability_mask;

        assert!(mask & sunlight_ipc::ServiceCapability::SecureRandom.bit() != 0);
        assert!(sunlight_ipc::service_capability_allows_hashed_name(
            mask,
            sunlight_ipc::name_to_u64("rand")
        ));
    }

    #[test]
    fn catalog_can_read_vfs_without_storage_administration() {
        let services = load_for_test();
        let idx = services.find_by_name("sunapp-installer").unwrap();
        let mask = services.get(idx).unwrap().unit.capability_mask;
        assert_ne!(mask & sunlight_ipc::ServiceCapability::Vfs.bit(), 0);
        assert_eq!(mask & sunlight_ipc::ServiceCapability::StorageAdmin.bit(), 0);
    }

    #[test]
    fn memorydb_service_has_vfs_capability_for_protected_state() {
        let services = load_for_test();
        let idx = services
            .find_by_name("wiseowl-memorydb")
            .expect("wiseowl-memorydb service");
        let mask = services.get(idx).unwrap().unit.capability_mask;
        assert!(mask & sunlight_ipc::ServiceCapability::Vfs.bit() != 0);
    }

    #[test]
    fn persisted_state_overrides_defaults() {
        let mut services = load_for_test();
        apply_enabled_state_from_str(
            &mut services,
            "v1\nsolar.service=1\nsunlight-tls.service=0\n",
        )
        .expect("valid state");

        let solar = services.find_by_name("solar").unwrap();
        let tls = services.find_by_name("sunlight-tls").unwrap();
        assert!(services.get(solar).unwrap().enabled);
        assert!(!services.get(tls).unwrap().enabled);
    }

    #[test]
    fn malformed_state_fails_closed() {
        let mut services = load_for_test();
        let solar = services.find_by_name("solar").unwrap();
        let original = services.get(solar).unwrap().enabled;

        let err = apply_enabled_state_from_str(&mut services, "v1\nsolar.service=enabled\n");
        assert_eq!(err, Err(PersistStateError::InvalidStateValue));
        assert_eq!(services.get(solar).unwrap().enabled, original);
    }

    #[test]
    fn unknown_services_are_ignored() {
        let mut services = load_for_test();
        apply_enabled_state_from_str(&mut services, "v1\nfuture-ssh.service=1\n")
            .expect("unknown entries should be ignored");
        let solar = services.find_by_name("solar").unwrap();
        assert!(!services.get(solar).unwrap().enabled);
    }

    #[test]
    fn serialized_state_is_versioned_and_unit_scoped() {
        let services = load_for_test();
        let content = collect_enabled_state(&services);
        assert!(content.starts_with("v1\n"));
        assert!(content.contains("solar.service=0\n"));
        assert!(content.contains("sunlight-tls.service=1\n"));
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    serial_println!("[SUNLIGHTD] PANIC: {}", _info);
    loop {}
}
