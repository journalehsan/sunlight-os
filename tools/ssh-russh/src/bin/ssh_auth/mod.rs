use russh::{
    keys::{Algorithm, PrivateKey},
    server::{self, Auth, PublicKeyOffer, VerifiedPublicKey},
    Error,
};
use std::{sync::{Arc, Mutex}, time::Duration};
use sunlight_ipc::{accounts::*, CapabilityToken, IpcMsg, TerminalWinsize};
use tokio::{net::TcpListener, time::timeout};

mod terminal;
mod shell;

fn authority(login: &str, key: &[u8], purpose: Option<u64>) -> Option<(u32, u32, u64)> {
    if !ssh_login_valid(login.as_bytes()) || login == "root" || key.len() != 32 {
        return None;
    }
    let endpoint = sunlight_ipc::nameserver_lookup_timeout("uac", TIMEOUT_MS)?;
    let (ptr, token) = sunlight_ipc::shm_create(SHM_BYTES, 0).ok()?;
    let mut payload = [0; SSH_KEY_REQUEST_BYTES];
    payload[..login.len()].copy_from_slice(login.as_bytes());
    payload[SSH_LOGIN_BYTES..].copy_from_slice(key);
    unsafe { std::ptr::copy_nonoverlapping(payload.as_ptr(), ptr, payload.len()) };
    let request = IpcMsg::with_label(SSH_KEY_CHECK).with_cap(0, token);
    let result = sunlight_ipc::ipc_call_timeout(
        endpoint,
        purpose.map_or(request, |label| request.word(0, label)),
        TIMEOUT_MS,
    );
    if sunlight_ipc::shm_free(token).is_err() {
        sunlight_ipc::debug_log("[SSH2B] Account request buffer release failed");
        return None;
    }
    let reply = result
        .inspect_err(|error| {
            sunlight_ipc::debug_log(&format!("[SSH2B] Account transport unavailable: {error:?}"));
        })
        .ok()?;
    if reply.label != SSH_KEY_OK
        || reply.word_count != 2 + u32::from(purpose == Some(SSH_ARM))
        || reply.cap_count != u32::from(purpose == Some(SSH_SHELL_OPEN))
    {
        return None;
    }
    let uid = u32::try_from(reply.words[0]).ok()?;
    let gid = u32::try_from(reply.words[1]).ok()?;
    let grant = if purpose == Some(SSH_SHELL_OPEN) { reply.caps[0].0 } else { reply.words[2] };
    (uid != 0 && gid != 0 && (purpose.is_none() || grant != 0)).then_some((uid, gid, grant))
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
    remote: bool,
    shell_mode: bool,
    shell_channel: Option<russh::ChannelId>,
    shell_size: Option<TerminalWinsize>,
    shell_key: Option<(String, [u8; 32])>,
    shell: Arc<Mutex<Option<shell::Shell>>>,
    input_closed: bool,
    terminal: Option<terminal::Terminal>,
    identity: Option<Identity>,
    offered: usize,
    verified: usize,
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(shell) = self.shell.lock().unwrap().take() {
            shell.close();
        }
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
        let decision = authority(login, public.as_ref(), self.remote.then_some(SSH_ARM));
        sunlight_ipc::debug_log(&format!(
            "[SSH2B] account_lookup_ms={} allowed={} retained_refs=0",
            start.elapsed().as_millis(),
            decision.is_some()
        ));
        let Some((uid, gid, grant)) = decision else {
            return Ok(Auth::reject());
        };
        self.identity = Some(Identity { uid, gid });
        if self.remote {
            self.terminal = Some(terminal::Terminal::new(grant)?);
        } else if self.shell_mode {
            self.shell_key = Some((login.to_owned(), *public.as_ref()));
        }
        Ok(Auth::Accept)
    }

    async fn auth_succeeded(&mut self, _: &mut server::Session) -> Result<(), Error> {
        let identity = self.identity.as_ref().ok_or(Error::Disconnect)?;
        sunlight_ipc::debug_log(&format!(
            "[SSH2B] authenticated uid={} gid={} grants={}",
            identity.uid,
            identity.gid,
            usize::from(self.remote)
        ));
        Ok(())
    }
    async fn channel_open_session(
        &mut self,
        channel: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Error> {
        if let Some(terminal) = self.terminal.as_mut().filter(|t| t.channel.is_none()) {
            terminal.open(channel.id())?;
            reply.accept().await;
        } else if self.shell_mode && self.identity.is_some() && self.shell_channel.is_none() {
            self.shell_channel = Some(channel.id());
            reply.accept().await;
        }
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: russh::ChannelId,
        _: &str,
        cols: u32,
        rows: u32,
        width: u32,
        height: u32,
        _: &[(russh::Pty, u32)],
        session: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            let Some(size) = Self::dimensions([cols, rows, width, height]) else {
                return session.channel_failure(channel);
            };
            if self.shell_channel != Some(channel) || self.shell_size.is_some() {
                return session.channel_failure(channel);
            }
            self.shell_size = Some(size);
            return session.channel_success(channel);
        }
        self.active(channel)?
            .geometry(false, [cols, rows, width, height])?;
        session.channel_success(channel)
    }

    async fn window_change_request(
        &mut self,
        channel: russh::ChannelId,
        cols: u32,
        rows: u32,
        width: u32,
        height: u32,
        _: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            if let (Some(current), Some(size)) =
                (self.shell_size.as_mut(), Self::dimensions([cols, rows, width, height]))
            {
                if self.shell_channel == Some(channel) {
                    *current = size;
                    if let Some(shell) = *self.shell.lock().unwrap() {
                        shell.resize(size)?;
                    }
                }
            }
            return Ok(());
        }
        self.active(channel)?
            .geometry(true, [cols, rows, width, height])
    }

    async fn subsystem_request(
        &mut self,
        channel: russh::ChannelId,
        name: &str,
        session: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            return session.channel_failure(channel);
        }
        let terminal = self.active(channel)?;
        if name != "sunlight-pty-test" || !terminal.allocated || terminal.running {
            return session.channel_failure(channel);
        }
        terminal.running = true;
        session.channel_success(channel)?;
        session.data(channel, b"READY\n".to_vec())
    }

    async fn shell_request(
        &mut self,
        channel: russh::ChannelId,
        session: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode && self.shell_channel == Some(channel) {
            if let (Some(size), Some((login, key)), Some(identity)) =
                (self.shell_size, self.shell_key.take(), self.identity.as_ref())
            {
                let start = std::time::Instant::now();
                if let Some((uid, gid, proof)) = authority(&login, &key, Some(SSH_SHELL_OPEN)) {
                    if uid == identity.uid && gid == identity.gid {
                        let shell = shell::Shell::open(channel, CapabilityToken(proof), size)?;
                        *self.shell.lock().unwrap() = Some(shell);
                        sunlight_ipc::debug_log(&format!("[SSH2D] shell_launch_ms={}", start.elapsed().as_millis()));
                        return session.channel_success(channel);
                    }
                }
            }
        }
        session.channel_failure(channel)
    }

    async fn exec_request(
        &mut self,
        channel: russh::ChannelId,
        _: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Error> {
        session.channel_failure(channel)
    }

    async fn data(
        &mut self,
        channel: russh::ChannelId,
        data: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            let shell = self.shell_for(channel)?;
            if self.input_closed {
                return Err(Error::Disconnect);
            }
            return shell.write(data).await;
        }
        session.data(channel, self.active(channel)?.echo(data)?)
    }

    async fn channel_eof(
        &mut self,
        channel: russh::ChannelId,
        session: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            let shell = self.shell_for(channel)?;
            if !self.input_closed {
                self.input_closed = true;
                shell.write(&[4]).await?;
            }
            return Ok(());
        }
        self.active(channel)?.finish(true)?;
        session.exit_status_request(channel, 0)?;
        session.eof(channel)?;
        session.close(channel)
    }

    async fn channel_close(
        &mut self,
        channel: russh::ChannelId,
        _: &mut server::Session,
    ) -> Result<(), Error> {
        if self.shell_mode {
            if self.shell_channel == Some(channel) {
                if let Some(shell) = self.shell.lock().unwrap().take() {
                    shell.close();
                }
            }
            return Ok(());
        }
        self.active(channel)?.finish(false)
    }
}

impl Connection {
    fn dimensions(fields: [u32; 4]) -> Option<TerminalWinsize> {
        let [cols, rows, width, height] = fields.map(|n| u16::try_from(n).unwrap_or(u16::MAX));
        let size = TerminalWinsize::new(cols, rows, width, height);
        size.is_valid().then_some(size)
    }

    fn shell_for(&self, channel: russh::ChannelId) -> Result<shell::Shell, Error> {
        (*self.shell.lock().unwrap()).filter(|shell| shell.channel == channel).ok_or(Error::Disconnect)
    }

    fn active(&mut self, channel: russh::ChannelId) -> Result<&mut terminal::Terminal, Error> {
        self.terminal
            .as_mut()
            .filter(|t| t.channel == Some(channel))
            .ok_or(Error::Disconnect)
    }
}

pub(super) fn start_shell_worker(
    key: PrivateKey, port: u16, pair: bool,
) -> (std::sync::mpsc::Receiver<()>, std::thread::JoinHandle<()>) {
    let (finished, settled) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        serve(key, port, pair);
        let _ = finished.send(());
    });
    (settled, worker)
}

pub(super) fn join_shell_worker(
    (settled, worker): (std::sync::mpsc::Receiver<()>, std::thread::JoinHandle<()>),
) {
    let _ = settled.recv();
    worker.join().unwrap();
}

pub(super) fn serve(key: PrivateKey, port: u16, pair: bool) {
    let shell_mode = pair || std::env::args().nth(2).as_deref() == Some("--remote-shell");
    let trust = key.public_key().to_openssh().expect("public host key");
    let config = Arc::new(server::Config {
        keys: vec![key],
        methods: russh::MethodSet::from(&[russh::MethodKind::PublicKey][..]),
        auth_rejection_time: Duration::from_millis(250),
        max_auth_attempts: 4,
        inactivity_timeout: (!shell_mode).then_some(Duration::from_secs(10)),
        ..Default::default()
    });
    let mut sample = super::metrics::Samples::new();
    if !pair {
        if shell_mode {
            assert_eq!(mio::native_registration_count(), 0);
            sunlight_ipc::debug_log("[SSH2D-MIO] before=0");
        }
        sample.settle("ssh2b_before");
    }
    let runtime = super::runtime();
    runtime.block_on(async {
        timeout(Duration::from_secs(if shell_mode { 1860 } else { 25 }), async {
            let listener = TcpListener::bind((super::QEMU_PEER.0, port)).await.unwrap();
            if pair {
                sunlight_ipc::debug_log(&format!("[SSH2D-PAIR-{port}] {trust}"));
            } else {
                sunlight_ipc::debug_log(&format!("[SSH2B-OPENSSH-TRUST] {trust}"));
            }
            let (stream, _) = listener.accept().await.unwrap();
            drop(listener);
            let mut connection = Connection::default();
            connection.remote = std::env::args().nth(2).as_deref() == Some("--remote-pty");
            connection.shell_mode = shell_mode;
            let bridge = Arc::clone(&connection.shell);
            let mut session = server::run_stream(config, stream, connection)
                .await
                .expect("SSH identification");
            if !pair {
                sample.record("ssh2b_connected");
            }
            if shell_mode {
                use std::{future::{poll_fn, Future}, pin::Pin, task::Poll};
                if !pair {
                    let connected = mio::native_registration_count();
                    assert_eq!(connected, 1);
                    sunlight_ipc::debug_log("[SSH2D-MIO] connected=1");
                }
                let handle = session.handle();
                let mut previous_cr = false;
                let mut interval = tokio::time::interval(Duration::from_millis(20));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    let result = poll_fn(|context| {
                        if let Poll::Ready(result) = Pin::new(&mut session).poll(context) {
                            return Poll::Ready(Some(result));
                        }
                        interval.poll_tick(context).map(|_| None)
                    }).await;
                    if let Some(result) = result {
                        if let Err(error) = result {
                            assert!(matches!(error, Error::Disconnect | Error::IO(_)), "SSH session: {error}");
                        }
                        break;
                    }
                    let shell = *bridge.lock().unwrap();
                    if let Some(shell) = shell {
                        if shell.pump(&handle, &mut previous_cr).await.unwrap_or(true) {
                            if bridge.lock().unwrap().take().is_some() {
                                shell.close();
                            }
                        }
                    }
                }
                return;
            }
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
    if !pair {
        if shell_mode {
            assert_eq!(mio::native_registration_count(), 0);
            sunlight_ipc::debug_log("[SSH2D-MIO] after=0");
        }
        sample.settle("ssh2b_after");
    }
}

/// Development-only persistent worker: accept sequential/concurrent OpenSSH
/// PTY shell sessions on the guest loopback-mapped port. Each connection gets
/// its own Account session, PTY and native shell through the ordinary UAC,
/// Session Manager and PTY broker. The worker never exits after a session.
pub(super) fn serve_dev(key: PrivateKey, addr: (std::net::Ipv4Addr, u16)) {
    let config = Arc::new(server::Config {
        keys: vec![key],
        methods: russh::MethodSet::from(&[russh::MethodKind::PublicKey][..]),
        auth_rejection_time: Duration::from_millis(250),
        max_auth_attempts: 4,
        inactivity_timeout: None,
        ..Default::default()
    });
    let runtime = super::runtime();
    runtime.block_on(async {
        let listener = match TcpListener::bind(addr).await {
            Ok(listener) => listener,
            Err(error) => {
                sunlight_ipc::debug_log(&format!("[SSH2D-DEV] bind failed: {error}"));
                return;
            }
        };
        sunlight_ipc::debug_log("[SSH2D-DEV] listening");
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(pair) => pair,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    sunlight_ipc::debug_log("[SSH2D-DEV] accept interrupted; polling listener again");
                    tokio::task::yield_now().await;
                    continue;
                }
                Err(error) => {
                    sunlight_ipc::debug_log(&format!("[SSH2D-DEV] accept failed: {error}"));
                    break;
                }
            };
            let config = Arc::clone(&config);
            tokio::spawn(async move {
                run_dev_connection(config, stream).await;
            });
        }
    });
}

async fn run_dev_connection(config: Arc<server::Config>, stream: tokio::net::TcpStream) {
    use std::{future::{poll_fn, Future}, pin::Pin, task::Poll};
    let mut connection = Connection::default();
    connection.shell_mode = true;
    let bridge = Arc::clone(&connection.shell);
    let mut session = match server::run_stream(config, stream, connection).await {
        Ok(session) => session,
        Err(error) => {
            sunlight_ipc::debug_log(&format!("[SSH2D-DEV] identification failed: {error}"));
            return;
        }
    };
    let handle = session.handle();
    let mut previous_cr = false;
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let result = poll_fn(|context| {
            if let Poll::Ready(result) = Pin::new(&mut session).poll(context) {
                return Poll::Ready(Some(result));
            }
            interval.poll_tick(context).map(|_| None)
        })
        .await;
        if let Some(result) = result {
            if let Err(error) = result {
                sunlight_ipc::debug_log(&format!("[SSH2D-DEV] session ended: {error}"));
            }
            break;
        }
        let shell = *bridge.lock().unwrap();
        if let Some(shell) = shell {
            if shell.pump(&handle, &mut previous_cr).await.unwrap_or(true) {
                if bridge.lock().unwrap().take().is_some() {
                    shell.close();
                }
            }
        }
    }
}
