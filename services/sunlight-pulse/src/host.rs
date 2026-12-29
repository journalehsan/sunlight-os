//! Hosted protocol qualification using a paced, hashing PCM consumer.
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::{Duration, Instant};
use sunlight_pulse::{BackendError, Client, Gateway, Header, Playback, Sink, HEADER_BYTES};

const CLIENT_LIMIT: usize = 16;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const STREAM_TIMEOUT: Duration = Duration::from_secs(15);
const PCM_RATE: u128 = 192_000;

#[derive(Default)]
struct TestSink(Option<Run>);

struct Run {
    acquired: Instant,
    last_tick: Option<Instant>,
    queue: VecDeque<u8>,
    limit: usize,
    high_water: usize,
    received: u64,
    consumed: u64,
    digest: Sha256,
    finished: Option<Instant>,
}

impl Run {
    fn pump(&mut self, now: Instant) {
        let Some(last) = self.last_tick else { return };
        let available = (now.duration_since(last).as_nanos() * PCM_RATE / 1_000_000_000)
            .min(self.queue.len() as u128) as usize
            & !3;
        let (front, tail) = self.queue.as_slices();
        let first = available.min(front.len());
        self.digest.update(&front[..first]);
        self.digest.update(&tail[..available - first]);
        self.queue.drain(..available);
        self.consumed += available as u64;
        if self.queue.is_empty() {
            if available > 0 {
                self.finished = Some(
                    last + Duration::from_nanos(
                        (available as u128 * 1_000_000_000 / PCM_RATE) as u64,
                    ),
                );
            }
            self.last_tick = None;
        } else {
            self.last_tick = Some(
                last + Duration::from_nanos((available as u128 * 1_000_000_000 / PCM_RATE) as u64),
            );
        }
    }
}

impl Playback for TestSink {
    fn sink(&mut self) -> Option<Sink> {
        Some(Sink {
            name: "hosted_pcm_consumer",
            description: "Hosted paced PCM qualification consumer",
            driver: "sunlight-pulse-host",
            volume: 65536,
            muted: false,
            running: self.0.as_ref().is_some_and(|run| !run.queue.is_empty()),
            latency_usec: 0,
        })
    }

    fn acquire(&mut self, window: u32) -> Result<(), BackendError> {
        if self.0.is_some() {
            return Err(BackendError::Busy);
        }
        self.0 = Some(Run {
            acquired: Instant::now(),
            last_tick: None,
            queue: VecDeque::with_capacity(window as usize),
            limit: window as usize,
            high_water: 0,
            received: 0,
            consumed: 0,
            digest: Sha256::new(),
            finished: None,
        });
        Ok(())
    }

    fn write(&mut self, pcm: &[u8]) -> Result<(), BackendError> {
        let run = self.0.as_mut().ok_or(BackendError::Io)?;
        let now = Instant::now();
        run.pump(now);
        if run.queue.len() + pcm.len() > run.limit {
            return Err(BackendError::Io);
        }
        if run.received == 0 {
            eprintln!("first_pcm_us={}", run.acquired.elapsed().as_micros());
        }
        run.last_tick.get_or_insert(now);
        run.queue.extend(pcm);
        run.high_water = run.high_water.max(run.queue.len());
        run.received += pcm.len() as u64;
        Ok(())
    }

    fn consumed(&mut self) -> Result<u64, BackendError> {
        let run = self.0.as_mut().ok_or(BackendError::Io)?;
        run.pump(Instant::now());
        Ok(run.consumed)
    }

    fn release(&mut self) -> Result<(), BackendError> {
        let mut run = self.0.take().ok_or(BackendError::Io)?;
        run.pump(Instant::now());
        let end = run.finished.unwrap_or_else(Instant::now);
        eprintln!(
            "received_frames={} consumed_frames={} residue_bytes={} peak_queue_bytes={} elapsed_us={} consumed_sha256={:x}",
            run.received / 4,
            run.consumed / 4,
            run.queue.len(),
            run.high_water,
            end.duration_since(run.acquired).as_micros(),
            run.digest.finalize(),
        );
        Ok(())
    }
}

struct Connection {
    socket: UnixStream,
    client: Client,
    input: Vec<u8>,
    needed: usize,
    channel: Option<u32>,
    output: Vec<u8>,
    written: usize,
    deadline: Option<Instant>,
    last_activity: Instant,
}

impl Connection {
    fn new(socket: UnixStream, id: u32) -> Self {
        let now = Instant::now();
        Self {
            socket,
            client: Client::admitted(id),
            input: Vec::new(),
            needed: HEADER_BYTES,
            channel: None,
            output: Vec::new(),
            written: 0,
            deadline: Some(now + IO_TIMEOUT),
            last_activity: now,
        }
    }

    fn receive(&mut self, gateway: &mut Gateway<'_, TestSink>, now: Instant) -> io::Result<()> {
        let mut scratch = [0; 8192];
        let count = scratch.len().min(self.needed - self.input.len());
        let n = match self.socket.read(&mut scratch[..count]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => n,
            Err(error) if retry(&error) => return Ok(()),
            Err(error) => return Err(error),
        };
        self.deadline.get_or_insert(now + IO_TIMEOUT);
        self.last_activity = now;
        self.input.extend_from_slice(&scratch[..n]);
        if self.input.len() < self.needed {
            return Ok(());
        }
        if let Some(channel) = self.channel.take() {
            let reply = gateway
                .receive(&mut self.client, channel, &self.input)
                .map_err(|_| io::ErrorKind::InvalidData)?;
            self.needed = HEADER_BYTES;
            self.deadline = None;
            if let Some(reply) = reply {
                self.queue(reply, now);
            }
        } else {
            let header = Header::parse(self.input.as_slice().try_into().unwrap())
                .map_err(|_| io::ErrorKind::InvalidData)?;
            self.channel = Some(header.channel);
            self.needed = header.bytes;
        }
        self.input.clear();
        Ok(())
    }

    fn queue(&mut self, bytes: Vec<u8>, now: Instant) {
        self.output = bytes;
        self.written = 0;
        self.deadline = Some(now + IO_TIMEOUT);
    }

    fn flush(&mut self, now: Instant) -> io::Result<()> {
        match self.socket.write(&self.output[self.written..]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => self.written += n,
            Err(error) if retry(&error) => return Ok(()),
            Err(error) => return Err(error),
        }
        if self.written == self.output.len() {
            if self.client.close_after_reply {
                return Err(io::ErrorKind::ConnectionAborted.into());
            }
            self.output.clear();
            self.deadline =
                (self.channel.is_some() || !self.input.is_empty()).then_some(now + IO_TIMEOUT);
        }
        Ok(())
    }

    fn step(
        &mut self,
        gateway: &mut Gateway<'_, TestSink>,
        events: i16,
        now: Instant,
    ) -> io::Result<()> {
        if self.deadline.is_some_and(|end| now >= end)
            || (gateway.owns_playback(&self.client) && now - self.last_activity >= STREAM_TIMEOUT)
        {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if events & libc::POLLIN != 0 && self.output.is_empty() {
            self.receive(gateway, now)?;
        }
        if events & libc::POLLOUT != 0 {
            self.flush(now)?;
        }
        if events & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        // Keep the original deadline for partially delivered frames.
        if self.output.is_empty() && self.channel.is_none() && self.input.is_empty() {
            if let Some(bytes) = gateway
                .progress(&self.client)
                .map_err(|_| io::ErrorKind::Other)?
            {
                self.queue(bytes, now);
            }
        }
        Ok(())
    }
}

fn retry(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
    )
}

fn check_peer(socket: &UnixStream, owner: u32) -> io::Result<()> {
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of_val(&credentials) as libc::socklen_t;
    let result = unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut credentials as *mut libc::ucred).cast(),
            &mut size,
        )
    };
    if result != 0
        || size as usize != std::mem::size_of_val(&credentials)
        || credentials.pid <= 0
        || credentials.uid != owner
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn serve(listener: UnixListener, owner: u32, mut gateway: Gateway<'_, TestSink>) -> io::Result<()> {
    let mut clients: Vec<Connection> = Vec::with_capacity(CLIENT_LIMIT);
    let mut next_id = 1u32;
    loop {
        let now = Instant::now();
        let mut timeout = -1;
        let mut descriptors = [libc::pollfd {
            fd: -1,
            events: 0,
            revents: 0,
        }; CLIENT_LIMIT + 1];
        descriptors[0] = libc::pollfd {
            fd: listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        for (index, client) in clients.iter().enumerate() {
            descriptors[index + 1] = libc::pollfd {
                fd: client.socket.as_raw_fd(),
                events: if client.output.is_empty() {
                    libc::POLLIN
                } else {
                    libc::POLLOUT
                },
                revents: 0,
            };
            let wait = if gateway.owns_playback(&client.client) {
                5
            } else if let Some(end) = client.deadline {
                end.saturating_duration_since(now).as_millis().min(5000) as i32
            } else {
                continue;
            };
            timeout = if timeout < 0 { wait } else { timeout.min(wait) };
        }
        let count =
            unsafe { libc::poll(descriptors.as_mut_ptr(), (clients.len() + 1) as _, timeout) };
        if count < 0 {
            let error = io::Error::last_os_error();
            if retry(&error) {
                continue;
            }
            return Err(error);
        }

        let now = Instant::now();
        for index in (0..clients.len()).rev() {
            if clients[index]
                .step(&mut gateway, descriptors[index + 1].revents, now)
                .is_err()
            {
                gateway
                    .disconnect(&clients.swap_remove(index).client)
                    .map_err(|_| io::ErrorKind::Other)?;
            }
        }
        if descriptors[0].revents & libc::POLLIN != 0 {
            match listener.accept() {
                Ok((socket, _))
                    if clients.len() < CLIENT_LIMIT && check_peer(&socket, owner).is_ok() =>
                {
                    socket.set_nonblocking(true)?;
                    clients.push(Connection::new(socket, next_id));
                    next_id = next_id
                        .checked_add(1)
                        .ok_or_else(|| io::Error::other("client IDs exhausted"))?;
                }
                Ok(_) => {}
                Err(error) if retry(&error) => {}
                Err(error) => return Err(error),
            }
        }
    }
}

fn main() -> io::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("expected private fixture directory"))?;
    let dir = Path::new(&dir);
    let uid = unsafe { libc::geteuid() };
    let metadata = dir.symlink_metadata()?;
    if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut cookie = [0; 256];
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join("cookie"))?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != uid
        || metadata.mode() & 0o077 != 0
        || metadata.len() != 256
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    file.read_exact(&mut cookie)?;
    let mut instance = [0; 4];
    File::open("/dev/urandom")?.read_exact(&mut instance)?;
    let user = std::env::var("USER").unwrap_or_else(|_| uid.to_string());
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname")?;
    let path = dir.join("native");
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let outcome = serve(
        listener,
        uid,
        Gateway::new(
            TestSink::default(),
            cookie,
            u32::from_ne_bytes(instance),
            &user,
            host.trim(),
        ),
    );
    std::fs::remove_file(path)?;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_trusted_peer_uid_from_an_unrelated_uid() {
        let (socket, _peer) = UnixStream::pair().unwrap();
        let uid = unsafe { libc::geteuid() };
        assert!(check_peer(&socket, uid).is_ok());
        assert_eq!(
            check_peer(&socket, uid ^ 1).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn fragmented_control_frames_and_invalid_descriptors() {
        let (socket, mut peer) = UnixStream::pair().unwrap();
        socket.set_nonblocking(true).unwrap();
        let mut connection = Connection::new(socket, 1);
        let mut gateway = Gateway::new(TestSink::default(), [7; 256], 1, "test", "test");
        let body = b"L\0\0\0\x08L\0\0\0\x01L\0\0\0\x23x\0\0\x01\0";
        let mut descriptor = [0; HEADER_BYTES];
        descriptor[..4].copy_from_slice(&((body.len() + 256) as u32).to_be_bytes());
        descriptor[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        for byte in descriptor
            .into_iter()
            .chain(body.iter().copied())
            .chain([7; 256])
        {
            assert!(connection.output.is_empty());
            peer.write_all(&[byte]).unwrap();
            connection.receive(&mut gateway, Instant::now()).unwrap();
        }
        assert_eq!(
            &connection.output[20..],
            b"L\0\0\0\x02L\0\0\0\x01L\0\0\0\x23"
        );
        connection.flush(Instant::now()).unwrap();

        descriptor[..4].copy_from_slice(&65537u32.to_be_bytes());
        peer.write_all(&descriptor).unwrap();
        assert_eq!(
            connection
                .receive(&mut gateway, Instant::now())
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn unexpected_eof_and_unfinished_frame_timeout() {
        let (socket, mut peer) = UnixStream::pair().unwrap();
        let mut connection = Connection::new(socket, 1);
        let mut gateway = Gateway::new(TestSink::default(), [7; 256], 1, "test", "test");
        peer.write_all(&[0]).unwrap();
        connection.receive(&mut gateway, Instant::now()).unwrap();
        assert_eq!(
            connection
                .step(&mut gateway, 0, Instant::now() + IO_TIMEOUT)
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
        drop(peer);
        assert_eq!(
            connection
                .receive(&mut gateway, Instant::now())
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
