use russh::{
    client,
    keys::{Algorithm, PrivateKey, PublicKey, PublicKeyOrCertificate},
    server, Disconnect, Error, Names,
};
use std::{
    future::Future,
    net::Ipv4Addr,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::{Builder, Runtime},
    time::{sleep, timeout},
};

macro_rules! evidence {
    ($($arg:tt)*) => {{
        #[cfg(target_os = "sunlightos")]
        sunlight_ipc::debug_log(&format!($($arg)*));
        #[cfg(not(target_os = "sunlightos"))]
        println!($($arg)*);
    }};
}

#[path = "../qualification_metrics.rs"]
mod metrics;
#[cfg(target_os = "sunlightos")]
#[path = "ssh_auth/mod.rs"]
mod ssh_auth;

const DEADLINE: Duration = Duration::from_secs(15);
const LOCAL: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 0);
const ROUNDS: usize = 20;
#[cfg(target_os = "sunlightos")]
const QEMU_PEER: (Ipv4Addr, u16) = (Ipv4Addr::new(10, 0, 2, 15), 22022);

struct Pinned {
    key: PublicKey,
    peer_closed: Arc<AtomicBool>,
}

impl Pinned {
    fn new(key: PublicKey) -> Self {
        Self {
            key,
            peer_closed: Arc::default(),
        }
    }
}

impl client::Handler for Pinned {
    type Error = Error;

    async fn check_server_key(&mut self, offered: &PublicKeyOrCertificate) -> Result<bool, Error> {
        Ok(
            matches!(offered, PublicKeyOrCertificate::PublicKey { key, .. }
            if key.key_data() == self.key.key_data()),
        )
    }

    async fn kex_done(
        &mut self,
        _: Option<&[u8]>,
        names: &Names,
        _: &mut client::Session,
    ) -> Result<(), Error> {
        evidence!(
            "[SSH1G] kex={:?} host={} c2s={:?} s2c={:?} mac_c2s={:?} mac_s2c={:?} strict={}",
            names.kex,
            names.key,
            names.client_cipher,
            names.server_cipher,
            names.client_mac,
            names.server_mac,
            names.strict_kex(),
        );
        Ok(())
    }

    async fn disconnected(&mut self, reason: client::DisconnectReason<Error>) -> Result<(), Error> {
        match reason {
            client::DisconnectReason::ReceivedDisconnect(info) => {
                self.peer_closed.store(
                    matches!(info.reason_code, Disconnect::ByApplication),
                    Relaxed,
                );
                Ok(())
            }
            client::DisconnectReason::Error(error) => Err(error),
        }
    }
}

struct RejectAll(Arc<AtomicUsize>);

impl server::Handler for RejectAll {
    type Error = Error;

    async fn auth_none(&mut self, _: &str) -> Result<server::Auth, Error> {
        self.0.fetch_add(1, Relaxed);
        Ok(server::Auth::reject())
    }
}

fn identity() -> PrivateKey {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).expect("ephemeral identity")
}

fn runtime() -> Runtime {
    Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

async fn pair(listener: &TcpListener) -> (TcpStream, TcpStream) {
    let (client, (server, _)) = tokio::try_join!(
        TcpStream::connect(listener.local_addr().unwrap()),
        listener.accept(),
    )
    .expect("loopback TCP pair");
    (client, server)
}

async fn sessions(sample: &mut metrics::Samples, config: Arc<server::Config>, trust: PublicKey) {
    let listener = TcpListener::bind(LOCAL).await.unwrap();
    let client_config = Arc::new(client::Config::default());
    let denials = Arc::new(AtomicUsize::new(0));
    let mut times = Vec::new();
    for round in 0..ROUNDS {
        let (left, right) = pair(&listener).await;
        let pin = Pinned::new(trust.clone());
        let peer_closed = pin.peer_closed.clone();
        let start = Instant::now();
        let (mut client, server) = tokio::try_join!(
            client::connect_stream(client_config.clone(), left, pin),
            server::run_stream(config.clone(), right, RejectAll(denials.clone())),
        )
        .expect("SSH handshake");
        times.push(start.elapsed().as_millis());
        if round == 0 {
            sample.record("established");
            let before = sample.cpu();
            sleep(Duration::from_secs(4)).await;
            let after = sample.cpu();
            sample.idle(before, after);
            sample.record("established_after_idle");
        }
        assert!(!client
            .authenticate_none("ssh1g-disposable")
            .await
            .unwrap()
            .success());
        assert_eq!(denials.load(Relaxed), round + 1);
        if round == 1 {
            server
                .handle()
                .disconnect(Disconnect::ByApplication, String::new(), String::new())
                .await
                .expect("server disconnect send");
            client.await.expect("server disconnect receipt");
            assert!(
                peer_closed.load(Relaxed),
                "client must observe server disconnect"
            );
        } else {
            client
                .disconnect(Disconnect::ByApplication, "", "")
                .await
                .unwrap();
            assert!(matches!(client.await, Ok(()) | Err(Error::Disconnect)));
        }
        server.await.expect("server disconnect completion");
    }
    times.sort_unstable();
    evidence!("[SSH1G] encrypted_denials={ROUNDS} client_disconnects={} server_disconnects=1 handshake_samples_ms={times:?} median_ms={} p95_ms={}",
        ROUNDS - 1, (times[9] + times[10]) / 2, times[18]);
}

async fn failures(config: Arc<server::Config>, trust: PublicKey) {
    let listener = TcpListener::bind(LOCAL).await.unwrap();
    let denials = Arc::new(AtomicUsize::new(0));
    let (left, right) = pair(&listener).await;
    let ((), result) = tokio::join!(
        async { drop(left) },
        server::run_stream(config.clone(), right, RejectAll(denials.clone())),
    );
    assert!(matches!(result, Err(Error::Disconnect | Error::IO(_))));
    evidence!("[SSH1G] early_client_disconnect PASS");

    let (left, right) = pair(&listener).await;
    let wrong = identity().public_key().clone();
    assert_ne!(wrong.key_data(), trust.key_data());
    let (result, server) = tokio::join!(
        client::connect_stream(
            Arc::new(client::Config::default()),
            left,
            Pinned::new(wrong)
        ),
        server::run_stream(config, right, RejectAll(denials.clone())),
    );
    assert!(matches!(result, Err(Error::UnknownKey)));
    let result = server.expect("server identification").await;
    assert!(matches!(
        result,
        Ok(()) | Err(Error::Disconnect | Error::IO(_))
    ));
    assert_eq!(denials.load(Relaxed), 0);
    evidence!("[SSH1G] unexpected_host_identity PASS");

    let (left, mut silent) = pair(&listener).await;
    let client = client::connect_stream(
        Arc::new(client::Config::default()),
        left,
        Pinned::new(trust),
    );
    use tokio::io::AsyncReadExt;
    let (result, _) = tokio::join!(timeout(Duration::from_millis(300), client), async {
        let mut id = [0; 8];
        silent.read_exact(&mut id).await.unwrap();
        assert_eq!(&id, b"SSH-2.0-");
    });
    assert!(
        result.is_err(),
        "silent peer must hit the handshake deadline"
    );
    drop(silent);
    evidence!("[SSH1G] ssh_identification_timeout PASS");
}

fn cancel_runtime(sample: &mut metrics::Samples, trust: PublicKey) {
    let rt = runtime();
    rt.block_on(async {
        let listener = TcpListener::bind(LOCAL).await.unwrap();
        let (left, mut silent) = timeout(DEADLINE, pair(&listener)).await.unwrap();
        let task = tokio::spawn(client::connect_stream(
            Arc::new(client::Config::default()),
            left,
            Pinned::new(trust),
        ));
        use tokio::io::AsyncReadExt;
        let mut id = [0; 8];
        timeout(DEADLINE, silent.read_exact(&mut id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(&id, b"SSH-2.0-");
        assert!(!task.is_finished());
        sample.record("before_runtime_cancel");
        drop((task, silent, listener));
    });
    let handle = rt.handle().clone();
    drop(rt);
    assert_eq!(handle.metrics().num_alive_tasks(), 0);
    evidence!("[SSH1G] runtime_cancellation PASS");
}

fn group(sample: &mut metrics::Samples, name: &str, future: impl Future<Output = ()>) {
    let rt = runtime();
    rt.block_on(timeout_in_runtime(future));
    let tasks = rt.metrics().num_alive_tasks();
    evidence!("[SSH1G] group={name} joined_tasks={tasks}");
    assert_eq!(tasks, 0);
    drop(rt);
    sample.settle(name);
}

async fn timeout_in_runtime(future: impl Future<Output = ()>) {
    timeout(Duration::from_secs(100), future)
        .await
        .expect("group deadline");
}

#[cfg(target_os = "sunlightos")]
#[derive(Default)]
struct OpenSshProbe {
    handle: std::sync::OnceLock<server::Handle>,
    services: AtomicUsize,
}

#[cfg(target_os = "sunlightos")]
struct CloseBeforeAuth(Arc<OpenSshProbe>);

#[cfg(target_os = "sunlightos")]
impl server::Handler for CloseBeforeAuth {
    type Error = Error;

    async fn authentication_banner(&mut self) -> Result<Option<String>, Error> {
        self.0.services.fetch_add(1, Relaxed);
        self.0
            .handle
            .get()
            .expect("fixture session handle")
            .disconnect(
                Disconnect::ByApplication,
                "ssh-1g transport complete".into(),
                String::new(),
            )
            .await
            .map_err(|_| Error::Disconnect)?;
        Ok(None)
    }
}

#[cfg(target_os = "sunlightos")]
fn openssh_peer(config: Arc<server::Config>, trust: &PublicKey) {
    let mut sample = metrics::Samples::new();
    sample.settle("before_openssh");
    let rt = runtime();
    rt.block_on(async {
        timeout(Duration::from_secs(45), async {
            let listener = TcpListener::bind(QEMU_PEER)
                .await
                .expect("isolated guest bind");
            let public_key = trust.to_openssh().expect("public key encoding");
            sunlight_ipc::debug_log(&format!("[SSH1G-OPENSSH-TRUST] {public_key}"));
            let (stream, _) = listener.accept().await.expect("OpenSSH peer");
            drop(listener);
            let probe = Arc::new(OpenSshProbe::default());
            let (handle, session) =
                server::start_stream(config, stream, CloseBeforeAuth(probe.clone()))
                    .await
                    .expect("OpenSSH identification");
            assert!(probe.handle.set(handle).is_ok());
            let result = session.await;
            if let Err(Error::IO(error)) = &result {
                evidence!("[SSH1G] OpenSSH shutdown I/O kind={:?}", error.kind());
            }
            result.expect("OpenSSH peer shutdown");
            assert_eq!(probe.services.load(Relaxed), 1);
        })
        .await
        .expect("OpenSSH deadline");
    });
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
    drop(rt);
    sample.settle("after_openssh");
}

fn main() {
    let start = Instant::now();
    #[cfg(target_os = "sunlightos")]
    if matches!(
        std::env::args().nth(2).as_deref(),
        Some("--remote-shell" | "--remote-shell-pair")
    ) {
        std::panic::set_hook(Box::new(|panic| {
            sunlight_ipc::debug_log(&format!("[SSH2D] fixture panic: {panic}"));
        }));
    }
    let unavailable = std::env::args().any(|arg| arg == "--rand-unavailable");
    #[cfg(target_os = "sunlightos")]
    if unavailable {
        assert_eq!(
            ssh_russh::init_provider_guard(),
            Err(ssh_russh::rng02_unavailable())
        );
        assert!(getrandom04::fill(&mut [0; 32]).is_err());
        println!("[SSH1G] entropy unavailable before key generation or bind PASS");
        return;
    }
    assert!(!unavailable);
    #[cfg(target_os = "sunlightos")]
    ssh_russh::init_provider_guard().expect("secure entropy required");
    #[cfg(target_os = "sunlightos")]
    let key = match std::env::args().nth(1).as_deref() {
        Some("--deny-identity") => {
            use sunlight_libc as fs;
            for path in ["/state/SSHKEY.BIN", "/state/sshkey.bin"] {
                assert_eq!(fs::open(path.as_bytes()), Err(fs::Errno::Access));
            }
            sunlight_ipc::debug_log("[SSH2A] denied");
            return;
        }
        Some("--deny-ssh-records") => {
            ssh_auth::deny_unrelated();
            return;
        }
        Some("--managed-identity" | "--ssh-auth-peer") => {
            use ssh_russh::identity::{fingerprint, manage};
            let request = std::env::args().last().unwrap();
            let key = match manage(&request) {
                Ok(key) => key,
                Err(error) => {
                    sunlight_ipc::debug_log(&format!("[SSH2A] refused {error:?}"));
                    std::process::exit(23);
                }
            };
            sunlight_ipc::debug_log(&format!("[SSH2A] verified {}", fingerprint(&key)));
            if request.ends_with(":initialize") {
                return;
            }
            key
        }
        _ => identity(),
    };
    #[cfg(target_os = "sunlightos")]
    if std::env::args().nth(1).as_deref() == Some("--ssh-auth-peer") {
        if std::env::args().nth(2).as_deref() == Some("--remote-shell-pair") {
            let mut sample = metrics::Samples::new();
            sample.settle("ssh2d_pair_before");
            assert_eq!(mio::native_registration_count(), 0);
            let second = key.clone();
            let first = ssh_auth::start_shell_worker(key, QEMU_PEER.1, true);
            let second = ssh_auth::start_shell_worker(second, QEMU_PEER.1 + 1, true);
            ssh_auth::join_shell_worker(first);
            ssh_auth::join_shell_worker(second);
            assert_eq!(mio::native_registration_count(), 0);
            sunlight_ipc::debug_log("[SSH2D-MIO] pair before=0 after=0");
            sample.settle("ssh2d_pair_after");
        } else if std::env::args().nth(2).as_deref() == Some("--remote-shell") {
            ssh_auth::join_shell_worker(ssh_auth::start_shell_worker(key, QEMU_PEER.1, false));
        } else {
            std::thread::spawn(move || ssh_auth::serve(key, QEMU_PEER.1, false)).join().unwrap();
        }
        metrics::Samples::check_protected_quota();
        return;
    }
    #[cfg(not(target_os = "sunlightos"))]
    let key = identity();
    let trust = key.public_key().clone();
    let config = Arc::new(server::Config {
        keys: vec![key],
        auth_rejection_time: Duration::ZERO,
        ..Default::default()
    });
    println!("[SSH1G] init_ms={}", start.elapsed().as_millis());

    #[cfg(target_os = "sunlightos")]
    if std::env::args().any(|arg| arg == "--disposable-qemu-openssh-peer") {
        std::thread::spawn(move || openssh_peer(config, &trust))
            .join()
            .expect("OpenSSH owner");
        metrics::Samples::check_protected_quota();
        println!("[SSH1G] OpenSSH encrypted service request and disconnect PASS");
        return;
    }

    std::thread::spawn(move || qualify_loopback(config, trust))
        .join()
        .expect("loopback owner");
    metrics::Samples::check_protected_quota();
    println!("[SSH1G] protocol lifecycle PASS");
}

fn qualify_loopback(config: Arc<server::Config>, trust: PublicKey) {
    let mut sample = metrics::Samples::new();
    sample.settle("before_sessions");
    let rt = runtime();
    rt.block_on(timeout_in_runtime(sessions(
        &mut sample,
        config.clone(),
        trust.clone(),
    )));
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
    evidence!("[SSH1G] group=after_sessions joined_tasks=0");
    drop(rt);
    sample.settle("after_sessions");
    group(
        &mut sample,
        "after_failures",
        failures(config, trust.clone()),
    );
    cancel_runtime(&mut sample, trust);
    sample.settle("after_cancel");
}
