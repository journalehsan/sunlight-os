//! Development-only persistent SSH worker for the ordinary SunlightOS desktop.
//!
//! Built only for the `--ssh` development profile and embedded by the kernel
//! under the `ssh_dev` feature. It reuses the qualified SSH-2D russh handler,
//! UAC authorization, Session Manager and PTY broker, but keeps listening so
//! the developer can log in and out repeatedly without rebooting.
use std::{net::Ipv4Addr, time::Duration};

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
/// QEMU user-net guest address; the host maps `127.0.0.1:<port>` here.
const QEMU_PEER: (Ipv4Addr, u16) = (Ipv4Addr::new(10, 0, 2, 15), 22022);
/// Stable development host-key binding (`sha256("sunlight-ssh-dev-2d1")`).
const DEV_BINDING: &str = "f98da4cf23a40214c7cabd8f3a5701e5d880111634b4940cb7ad287275ee8989";

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
}

fn main() {
    #[cfg(target_os = "sunlightos")]
    {
        ssh_russh::init_provider_guard().expect("secure entropy required");
        let key = match ssh_russh::identity::manage_dev(DEV_BINDING) {
            Ok(key) => key,
            Err(error) => {
                evidence!("[SSH2D-DEV] host identity unavailable: {error:?}");
                std::process::exit(23);
            }
        };
        let public = key.public_key().to_openssh().expect("public host key");
        evidence!("[SSH2D-DEV-TRUST] {public}");
        evidence!(
            "[SSH2D-DEV-FINGERPRINT] {}",
            ssh_russh::identity::fingerprint(&key)
        );
        ssh_auth::serve_dev(key, QEMU_PEER);
    }
    #[cfg(not(target_os = "sunlightos"))]
    {
        let _ = (runtime, QEMU_PEER, DEV_BINDING);
        println!("ssh-dev-worker is a SunlightOS guest service");
    }
}
