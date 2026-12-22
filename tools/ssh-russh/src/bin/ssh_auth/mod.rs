use russh::{
    keys::{Algorithm, PrivateKey},
    server::{self, Auth, PublicKeyOffer, VerifiedPublicKey},
    Error,
};
use std::{sync::Arc, time::Duration};
use sunlight_ipc::{accounts::*, IpcMsg};
use tokio::{net::TcpListener, time::timeout};

fn authority(login: &str, key: &[u8]) -> Option<(u32, u32)> {
    if !ssh_login_valid(login.as_bytes()) || login == "root" || key.len() != 32 {
        return None;
    }
    let endpoint = sunlight_ipc::nameserver_lookup_timeout("uac", TIMEOUT_MS)?;
    let (ptr, token) = sunlight_ipc::shm_create(SHM_BYTES, 0).ok()?;
    let mut payload = [0; SSH_KEY_REQUEST_BYTES];
    payload[..login.len()].copy_from_slice(login.as_bytes());
    payload[SSH_LOGIN_BYTES..].copy_from_slice(key);
    unsafe { std::ptr::copy_nonoverlapping(payload.as_ptr(), ptr, payload.len()) };
    let result = sunlight_ipc::ipc_call_timeout(
        endpoint,
        IpcMsg::with_label(SSH_KEY_CHECK).with_cap(0, token),
        TIMEOUT_MS,
    );
    if sunlight_ipc::shm_free(token).is_err() {
        sunlight_ipc::debug_log("[SSH2B] Account request buffer release failed");
        return None;
    }
    let reply = result.inspect_err(|error| {
        sunlight_ipc::debug_log(&format!("[SSH2B] Account transport unavailable: {error:?}"));
    }).ok()?;
    if reply.label != SSH_KEY_OK || reply.word_count != 2 || reply.cap_count != 0 {
        return None;
    }
    let uid = u32::try_from(reply.words[0]).ok()?;
    let gid = u32::try_from(reply.words[1]).ok()?;
    (uid != 0 && gid != 0).then_some((uid, gid))
}

pub(super) fn deny_unrelated() {
    use sunlight_ipc::vfs_rpc::file_transport::{HOST_IDENTITY, SSH_AUTHORIZATION};
    for path in [HOST_IDENTITY, SSH_AUTHORIZATION] {
        for name in [path.to_owned(), path.to_ascii_lowercase()] {
            assert_eq!(
                sunlight_libc::open(name.as_bytes()),
                Err(sunlight_libc::Errno::Access)
            );
        }
    }
    let endpoint = sunlight_ipc::nameserver_lookup_timeout("uac", TIMEOUT_MS).unwrap();
    let (_, buffer) = sunlight_ipc::shm_create(SHM_BYTES, 0).unwrap();
    assert!(sunlight_ipc::ipc_call_timeout(
        endpoint,
        IpcMsg::with_label(SSH_KEY_CHECK).with_cap(0, buffer),
        TIMEOUT_MS,
    )
    .is_err());
    sunlight_ipc::shm_free(buffer).unwrap();
    sunlight_ipc::debug_log("[SSH2B] unrelated caller raw records and lookup denied");
}

struct Identity {
    uid: u32,
    gid: u32,
}

#[derive(Default)]
struct Connection {
    identity: Option<Identity>,
    offered: usize,
    verified: usize,
}

impl Drop for Connection {
    fn drop(&mut self) {
        let bound = self.identity.take().is_some();
        sunlight_ipc::debug_log(&format!(
            "[SSH2B] released bound={bound} offers={} verified={}",
            self.offered, self.verified
        ));
    }
}

impl server::Handler for Connection {
    type Error = Error;

    async fn auth_publickey_offered(
        &mut self,
        login: &str,
        key: PublicKeyOffer<'_>,
    ) -> Result<Auth, Error> {
        self.offered += 1;
        Ok(
            if self.identity.is_none()
                && ssh_login_valid(login.as_bytes())
                && login != "root"
                && *key.algorithm == Algorithm::Ed25519
            {
                Auth::Accept
            } else {
                Auth::reject()
            },
        )
    }

    async fn auth_publickey(
        &mut self,
        login: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Error> {
        self.verified += 1;
        if self.identity.is_some() || *key.algorithm != Algorithm::Ed25519 {
            return Ok(Auth::reject());
        }
        let Some(public) = key.public_key.key_data().ed25519() else {
            return Ok(Auth::reject());
        };
        let start = std::time::Instant::now();
        let decision = authority(login, public.as_ref());
        sunlight_ipc::debug_log(&format!(
            "[SSH2B] account_lookup_ms={} allowed={} retained_refs=0",
            start.elapsed().as_millis(),
            decision.is_some()
        ));
        let Some((uid, gid)) = decision else {
            return Ok(Auth::reject());
        };
        self.identity = Some(Identity { uid, gid });
        Ok(Auth::Accept)
    }

    async fn auth_succeeded(&mut self, _: &mut server::Session) -> Result<(), Error> {
        let identity = self.identity.as_ref().ok_or(Error::Disconnect)?;
        sunlight_ipc::debug_log(&format!(
            "[SSH2B] authenticated uid={} gid={} grants=0",
            identity.uid, identity.gid
        ));
        Ok(())
    }
}

pub(super) fn serve(key: PrivateKey) {
    let trust = key.public_key().to_openssh().expect("public host key");
    let config = Arc::new(server::Config {
        keys: vec![key],
        methods: russh::MethodSet::from(&[russh::MethodKind::PublicKey][..]),
        auth_rejection_time: Duration::from_millis(250),
        max_auth_attempts: 4,
        inactivity_timeout: Some(Duration::from_secs(10)),
        ..Default::default()
    });
    let mut sample = super::metrics::Samples::new();
    sample.settle("ssh2b_before");
    let runtime = super::runtime();
    runtime.block_on(async {
        timeout(Duration::from_secs(25), async {
            let listener = TcpListener::bind(super::QEMU_PEER).await.unwrap();
            sunlight_ipc::debug_log(&format!("[SSH2B-OPENSSH-TRUST] {trust}"));
            let (stream, _) = listener.accept().await.unwrap();
            drop(listener);
            let session = server::run_stream(config, stream, Connection::default())
                .await
                .expect("SSH identification");
            sample.record("ssh2b_connected");
            assert!(matches!(
                session.await,
                Ok(()) | Err(Error::Disconnect | Error::IO(_))
            ));
        })
        .await
        .expect("SSH fixture deadline");
    });
    assert_eq!(runtime.metrics().num_alive_tasks(), 0);
    sunlight_ipc::debug_log("[SSH2B] joined_tasks=0");
    drop(runtime);
    sample.settle("ssh2b_after");
}
