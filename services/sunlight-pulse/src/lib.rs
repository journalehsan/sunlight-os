#![no_std]

extern crate alloc;

use alloc::vec::Vec;
pub use wire::{Header, Malformed, HEADER_BYTES};
use wire::{ReadTags, Tags, CONTROL};

mod wire;

const VERSION: u32 = 35;
const INVALID_INDEX: u32 = u32::MAX;
const PCM_SPEC: [u8; 6] = [3, 2, 0, 0, 187, 128];
const MIN_REQUEST: u32 = 4096;
const MAX_WINDOW: u32 = 32 * 1024;
const SINK_INDEX: u32 = 0;
const CHANNEL: u32 = 0;

const ERROR: u32 = 0;
const REPLY: u32 = 2;
const CREATE: u32 = 3;
const DELETE: u32 = 4;
const AUTH: u32 = 8;
const SET_CLIENT_NAME: u32 = 9;
const LOOKUP_SINK: u32 = 10;
const DRAIN: u32 = 12;
const SERVER_INFO: u32 = 20;
const SINK_INFO: u32 = 21;
const SINK_LIST: u32 = 22;
const SOURCE_LIST: u32 = 24;
const SINK_INPUT_LIST: u32 = 30;
const REQUEST: u32 = 61;
const STARTED: u32 = 86;

const ACCESS: u32 = 1;
const INVALID: u32 = 3;
const NO_ENTITY: u32 = 5;
const BAD_STATE: u32 = 15;
const BAD_VERSION: u32 = 17;
const UNSUPPORTED: u32 = 19;
const IO: u32 = 25;
const BUSY: u32 = 26;

#[derive(Clone, Copy)]
pub struct Sink {
    pub name: &'static str,
    pub description: &'static str,
    pub driver: &'static str,
    /// PulseAudio volume units, 65536 for normal.
    pub volume: u32,
    pub muted: bool,
    pub running: bool,
    pub latency_usec: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendError {
    Busy,
    Unavailable,
    Io,
}

impl BackendError {
    fn code(self) -> u32 {
        match self {
            Self::Busy => BUSY,
            Self::Unavailable => NO_ENTITY,
            Self::Io => IO,
        }
    }
}

/// A single exclusive PCM lease. Counters are byte offsets from acquisition
/// and include only submitted PCM. A successful write accepts all bytes.
pub trait Playback {
    fn sink(&mut self) -> Option<Sink>;
    fn acquire(&mut self, window: u32) -> Result<(), BackendError>;
    fn write(&mut self, pcm: &[u8]) -> Result<(), BackendError>;
    fn consumed(&mut self) -> Result<u64, BackendError>;
    fn release(&mut self) -> Result<(), BackendError>;
}

pub struct Client {
    id: u32,
    authenticated: bool,
    identified: bool,
    pub close_after_reply: bool,
}

impl Client {
    /// Transport must check trusted peer identity before creating a client.
    pub const fn admitted(id: u32) -> Self {
        Self {
            id,
            authenticated: false,
            identified: false,
            close_after_reply: false,
        }
    }
}

struct Stream {
    owner: u32,
    window: u32,
    credit: u32,
    received: u64,
    consumed: u64,
    drain: Option<u32>,
    started: bool,
}

pub struct Gateway<'a, B> {
    backend: B,
    cookie: [u8; 256],
    server_instance: u32,
    user: &'a str,
    host: &'a str,
    stream: Option<Stream>,
}

impl<'a, B: Playback> Gateway<'a, B> {
    pub const fn new(
        backend: B,
        cookie: [u8; 256],
        server_instance: u32,
        user: &'a str,
        host: &'a str,
    ) -> Self {
        Self {
            backend,
            cookie,
            server_instance,
            user,
            host,
            stream: None,
        }
    }

    pub fn owns_playback(&self, client: &Client) -> bool {
        self.stream.as_ref().is_some_and(|s| s.owner == client.id)
    }

    pub fn disconnect(&mut self, client: &Client) -> Result<(), BackendError> {
        if self.owns_playback(client) {
            self.release()?;
        }
        Ok(())
    }

    fn release(&mut self) -> Result<(), BackendError> {
        // Keep the reservation if native settlement failed.
        self.backend.release()?;
        self.stream = None;
        Ok(())
    }

    /// The caller serializes I/O and periodically services only the active
    /// playback connection. Idle control clients require no backend polling.
    pub fn progress(&mut self, client: &Client) -> Result<Option<Vec<u8>>, BackendError> {
        if !self.owns_playback(client) {
            return Ok(None);
        }
        let stream = self.stream.as_mut().unwrap();
        stream.update(self.backend.consumed()?)?;
        if !stream.started && stream.consumed != 0 {
            stream.started = true;
            let mut event = Tags::command(STARTED, INVALID_INDEX);
            event.u32(CHANNEL);
            return Ok(Some(event.finish()));
        }
        if let Some(tag) = stream.drain {
            if stream.consumed == stream.received {
                stream.drain = None;
                return Ok(Some(Tags::command(REPLY, tag).finish()));
            }
            return Ok(None);
        }
        let free = stream.window - (stream.received - stream.consumed) as u32 - stream.credit;
        if free >= MIN_REQUEST {
            stream.credit += free;
            let mut request = Tags::command(REQUEST, INVALID_INDEX);
            request.u32(CHANNEL);
            request.u32(free);
            return Ok(Some(request.finish()));
        }
        Ok(None)
    }

    pub fn receive(
        &mut self,
        client: &mut Client,
        channel: u32,
        data: &[u8],
    ) -> Result<Option<Vec<u8>>, Malformed> {
        if channel != CONTROL {
            if channel != CHANNEL || !self.owns_playback(client) {
                return Err(Malformed);
            }
            let stream = self.stream.as_mut().unwrap();
            let bytes = u32::try_from(data.len()).map_err(|_| Malformed)?;
            if bytes == 0 || bytes % 4 != 0 || bytes > stream.credit || stream.drain.is_some() {
                return Err(Malformed);
            }
            let offset = stream
                .received
                .checked_add(u64::from(bytes))
                .ok_or(Malformed)?;
            self.backend.write(data).map_err(|_| Malformed)?;
            stream.credit -= bytes;
            stream.received = offset;
            return Ok(None);
        }
        let mut read = ReadTags(data);
        let command = read.u32()?;
        let tag = read.u32()?;
        let mut reply = Tags::command(REPLY, tag);
        let error = if command == AUTH {
            let version = read.u32()?;
            let supplied = read.arbitrary(256)?;
            read.end()?;
            let matches = bool::from(subtle::ConstantTimeEq::ct_eq(
                supplied,
                self.cookie.as_slice(),
            ));
            let error = if client.authenticated {
                BAD_STATE
            } else if !matches {
                ACCESS
            } else if version & 0x0000_ffff < VERSION || version & 0x3fff_0000 != 0 {
                BAD_VERSION
            } else {
                client.authenticated = true;
                reply.u32(VERSION);
                0
            };
            client.close_after_reply = error != 0;
            error
        } else if !client.authenticated {
            client.close_after_reply = true;
            ACCESS
        } else if command == SET_CLIENT_NAME {
            read.properties()?;
            read.end()?;
            client.identified = true;
            reply.u32(client.id);
            0
        } else if !client.identified {
            BAD_STATE
        } else {
            match self.command(client, command, tag, &mut read, &mut reply)? {
                Some(error) => error,
                None => return Ok(None),
            }
        };
        if error != 0 {
            reply = Tags::command(ERROR, tag);
            reply.u32(error);
        }
        Ok(Some(reply.finish()))
    }

    fn command(
        &mut self,
        client: &Client,
        command: u32,
        tag: u32,
        read: &mut ReadTags<'_>,
        reply: &mut Tags,
    ) -> Result<Option<u32>, Malformed> {
        let error = match command {
            SERVER_INFO => {
                read.end()?;
                reply.string(Some("sunlight-pulse"));
                reply.string(Some(env!("CARGO_PKG_VERSION")));
                reply.string(Some(self.user));
                reply.string(Some(self.host));
                reply.spec();
                reply.string(self.backend.sink().map(|sink| sink.name));
                reply.string(None);
                reply.u32(self.server_instance);
                reply.map();
                0
            }
            LOOKUP_SINK | SINK_INFO | SINK_LIST => {
                let index = if command == SINK_INFO {
                    read.u32()?
                } else {
                    INVALID_INDEX
                };
                let name = if command != SINK_LIST {
                    read.string()?
                } else {
                    None
                };
                read.end()?;
                let Some(sink) = self.backend.sink() else {
                    return Ok(Some(if command == SINK_LIST { 0 } else { NO_ENTITY }));
                };
                if !selects_sink(index, name, sink.name) {
                    NO_ENTITY
                } else {
                    if command == LOOKUP_SINK {
                        reply.u32(SINK_INDEX);
                    } else {
                        sink_info(reply, sink);
                    }
                    0
                }
            }
            SOURCE_LIST => {
                read.end()?;
                0
            }
            SINK_INPUT_LIST => {
                read.end()?;
                if let Some(stream) = self.stream.as_mut() {
                    let consumed = self.backend.consumed();
                    let Some(sink) = self.backend.sink() else {
                        return Ok(Some(NO_ENTITY));
                    };
                    if consumed.and_then(|n| stream.update(n)).is_err() {
                        return Ok(Some(IO));
                    }
                    stream.info(reply, sink.latency_usec);
                }
                0
            }
            CREATE => self.create(client, read, reply)?,
            DELETE | DRAIN => {
                let index = read.u32()?;
                read.end()?;
                if index != CHANNEL || !self.owns_playback(client) {
                    return Ok(Some(NO_ENTITY));
                }
                let stream = self.stream.as_mut().unwrap();
                if stream.drain.is_some() {
                    BAD_STATE
                } else if command == DELETE {
                    self.release().err().map_or(0, BackendError::code)
                } else {
                    stream.drain = Some(tag);
                    return Ok(None);
                }
            }
            _ => UNSUPPORTED,
        };
        Ok(Some(error))
    }

    fn create(
        &mut self,
        client: &Client,
        read: &mut ReadTags<'_>,
        reply: &mut Tags,
    ) -> Result<u32, Malformed> {
        let spec = read.spec()?;
        let map = read.map()?;
        let index = read.u32()?;
        let name = read.string()?;
        let maximum = read.u32()?;
        let corked = read.bool()?;
        let target = read.u32()?;
        let prebuffer = read.u32()?;
        let minimum = read.u32()?;
        let _sync_id = read.u32()?;
        let volume = read.volume()?;
        for _ in 0..6 {
            // Mapping and device-movement preferences are satisfied by the
            // single exact-format sink.
            read.bool()?;
        }
        let variable_rate = read.bool()?;
        let muted = read.bool()?;
        let adjust_latency = read.bool()?;
        read.properties()?;
        let volume_set = read.bool()?;
        let early_requests = read.bool()?;
        let muted_set = read.bool()?;
        let dont_inhibit_suspend = read.bool()?;
        let fail_on_suspend = read.bool()?;
        let relative_volume = read.bool()?;
        let passthrough = read.bool()?;
        if read.u8()? != 0 {
            return Ok(UNSUPPORTED);
        }
        read.end()?;
        if spec != PCM_SPEC || map != [1, 2] || volume.len() != 8 {
            return Ok(UNSUPPORTED);
        }
        if corked
            || variable_rate
            || muted
            || adjust_latency
            || early_requests
            || muted_set
            || dont_inhibit_suspend
            || fail_on_suspend
            || relative_volume
            || passthrough
            || volume_set
            || !matches!(prebuffer, 0 | INVALID_INDEX)
        {
            return Ok(UNSUPPORTED);
        }
        let Some(sink) = self.backend.sink() else {
            return Ok(NO_ENTITY);
        };
        if !selects_sink(index, name, sink.name) {
            return Ok(NO_ENTITY);
        }
        let window = maximum.min(target).min(MAX_WINDOW) & !3;
        if window < MIN_REQUEST || (minimum != INVALID_INDEX && minimum > MIN_REQUEST) {
            return Ok(INVALID);
        }
        if self.stream.is_some() {
            return Ok(BUSY);
        }
        if let Err(error) = self.backend.acquire(window) {
            return Ok(error.code());
        }
        self.stream = Some(Stream {
            owner: client.id,
            window,
            credit: window,
            received: 0,
            consumed: 0,
            drain: None,
            started: false,
        });
        reply.u32(CHANNEL);
        reply.u32(client.id);
        reply.u32(window);
        reply.u32(window);
        reply.u32(window);
        reply.u32(0);
        reply.u32(MIN_REQUEST);
        reply.spec();
        reply.map();
        reply.u32(SINK_INDEX);
        reply.string(Some(sink.name));
        reply.bool(false);
        reply.tagged_u64(b'U', sink.latency_usec);
        reply.format();
        Ok(0)
    }
}

fn selects_sink(index: u32, name: Option<&str>, sink: &str) -> bool {
    match name {
        Some(name) => index == INVALID_INDEX && (name == sink || name == "@DEFAULT_SINK@"),
        None => matches!(index, SINK_INDEX | INVALID_INDEX),
    }
}

fn sink_info(reply: &mut Tags, sink: Sink) {
    reply.u32(SINK_INDEX);
    reply.string(Some(sink.name));
    reply.string(Some(sink.description));
    reply.spec();
    reply.map();
    reply.u32(INVALID_INDEX);
    reply.volume(sink.volume);
    reply.bool(sink.muted);
    reply.u32(INVALID_INDEX);
    reply.string(None);
    reply.tagged_u64(b'U', sink.latency_usec);
    reply.string(Some(sink.driver));
    reply.u32(0x0002); // Latency reporting.
    reply.0.extend_from_slice(b"PN");
    reply.tagged_u64(b'U', sink.latency_usec);
    reply.0.push(b'V');
    reply.0.extend_from_slice(&65536u32.to_be_bytes());
    reply.u32(u32::from(!sink.running));
    reply.u32(0); // No advertised volume control.
    reply.u32(INVALID_INDEX);
    reply.u32(0); // No selectable ports.
    reply.string(None);
    reply.0.extend_from_slice(b"B\x01");
    reply.format();
}

impl Stream {
    fn update(&mut self, consumed: u64) -> Result<(), BackendError> {
        if consumed < self.consumed || consumed > self.received || consumed % 4 != 0 {
            return Err(BackendError::Io);
        }
        self.consumed = consumed;
        Ok(())
    }

    fn info(&self, reply: &mut Tags, latency: u64) {
        reply.u32(self.owner);
        reply.string(Some("PCM playback"));
        reply.u32(INVALID_INDEX);
        reply.u32(self.owner);
        reply.u32(SINK_INDEX);
        reply.spec();
        reply.map();
        reply.volume(65536);
        reply.tagged_u64(b'U', (self.received - self.consumed) * 1_000_000 / 192_000);
        reply.tagged_u64(b'U', latency);
        reply.string(None);
        reply.string(Some("sunlight-pulse"));
        reply.bool(false);
        reply.0.extend_from_slice(b"PN000");
        reply.format();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct SinkClock {
        leased: bool,
        written: u64,
        consumed: u64,
    }

    impl Playback for SinkClock {
        fn sink(&mut self) -> Option<Sink> {
            Some(Sink {
                name: "test",
                description: "Test consumer",
                driver: "test",
                volume: 65536,
                muted: false,
                running: self.leased,
                latency_usec: 0,
            })
        }

        fn acquire(&mut self, _: u32) -> Result<(), BackendError> {
            assert!(!self.leased);
            self.leased = true;
            Ok(())
        }

        fn write(&mut self, data: &[u8]) -> Result<(), BackendError> {
            self.written += data.len() as u64;
            Ok(())
        }

        fn consumed(&mut self) -> Result<u64, BackendError> {
            Ok(self.consumed)
        }

        fn release(&mut self) -> Result<(), BackendError> {
            *self = Self::default();
            Ok(())
        }
    }

    fn send(
        gateway: &mut Gateway<'_, SinkClock>,
        client: &mut Client,
        tags: Tags,
    ) -> Option<Vec<u8>> {
        gateway
            .receive(client, CONTROL, &tags.finish()[HEADER_BYTES..])
            .unwrap()
    }

    fn auth(version: u32, cookie: u8) -> Tags {
        let mut tags = Tags::command(AUTH, 12);
        tags.u32(version);
        tags.0.extend_from_slice(b"x\0\0\x01\0");
        tags.0.extend_from_slice(&[cookie; 256]);
        tags
    }

    fn admitted(gateway: &mut Gateway<'_, SinkClock>, id: u32) -> Client {
        let mut client = Client::admitted(id);
        send(gateway, &mut client, auth(VERSION | 0xc000_0000, 7)).unwrap();
        assert!(client.authenticated);
        let mut name = Tags::command(SET_CLIENT_NAME, 13);
        name.0.extend_from_slice(b"PN");
        send(gateway, &mut client, name).unwrap();
        client
    }

    fn create_spec(rate: u32) -> Tags {
        let mut tags = Tags::command(CREATE, 14);
        tags.0.extend_from_slice(b"a\x03\x02");
        tags.0.extend_from_slice(&rate.to_be_bytes());
        tags.map();
        tags.u32(INVALID_INDEX);
        tags.string(None);
        tags.u32(INVALID_INDEX);
        tags.bool(false);
        for value in [INVALID_INDEX, INVALID_INDEX, INVALID_INDEX, 0] {
            tags.u32(value);
        }
        tags.volume(65536);
        tags.0.extend_from_slice(b"000000000PN0000000B\0");
        tags
    }

    fn response(bytes: &[u8], command: u32, tag: u32, values: &[u32]) {
        let mut tags = ReadTags(&bytes[HEADER_BYTES..]);
        assert_eq!(tags.u32().unwrap(), command);
        assert_eq!(tags.u32().unwrap(), tag);
        for value in values {
            assert_eq!(tags.u32().unwrap(), *value);
        }
    }

    #[test]
    fn rejects_wrong_cookie_version_and_unsupported_commands() {
        let mut gateway = Gateway::new(SinkClock::default(), [7; 256], 1, "test", "test");
        let mut invalid = Client::admitted(1);
        response(
            &send(&mut gateway, &mut invalid, auth(VERSION, 6)).unwrap(),
            ERROR,
            12,
            &[ACCESS],
        );
        assert!(invalid.close_after_reply);
        let mut older = Client::admitted(2);
        response(
            &send(&mut gateway, &mut older, auth(VERSION - 1, 7)).unwrap(),
            ERROR,
            12,
            &[BAD_VERSION],
        );
        let mut client = admitted(&mut gateway, 3);
        response(
            &send(&mut gateway, &mut client, Tags::command(5, 15)).unwrap(),
            ERROR,
            15,
            &[UNSUPPORTED],
        );
        response(
            &send(&mut gateway, &mut client, create_spec(44_100)).unwrap(),
            ERROR,
            14,
            &[UNSUPPORTED],
        );
        assert!(!gateway.backend.leased);
    }

    #[test]
    fn credits_bound_writes_and_drain_waits_for_consumption() {
        let mut gateway = Gateway::new(SinkClock::default(), [7; 256], 1, "test", "test");
        let mut owner = admitted(&mut gateway, 1);
        let mut other = admitted(&mut gateway, 2);
        response(
            &send(&mut gateway, &mut owner, create_spec(48_000)).unwrap(),
            REPLY,
            14,
            &[CHANNEL, 1, MAX_WINDOW],
        );
        response(
            &send(&mut gateway, &mut other, create_spec(48_000)).unwrap(),
            ERROR,
            14,
            &[BUSY],
        );
        assert!(gateway
            .receive(&mut owner, CHANNEL, &[0; MAX_WINDOW as usize])
            .is_ok());
        assert!(gateway.receive(&mut owner, CHANNEL, &[0; 4]).is_err());
        assert_eq!(gateway.backend.written, u64::from(MAX_WINDOW));
        assert!(gateway.progress(&owner).unwrap().is_none());

        gateway.backend.consumed = u64::from(MIN_REQUEST);
        response(
            &gateway.progress(&owner).unwrap().unwrap(),
            STARTED,
            INVALID_INDEX,
            &[CHANNEL],
        );
        response(
            &gateway.progress(&owner).unwrap().unwrap(),
            REQUEST,
            INVALID_INDEX,
            &[CHANNEL, MIN_REQUEST],
        );
        let mut drain = Tags::command(DRAIN, 17);
        drain.u32(CHANNEL);
        assert!(send(&mut gateway, &mut owner, drain).is_none());
        assert!(gateway.progress(&owner).unwrap().is_none());
        gateway.backend.consumed = u64::from(MAX_WINDOW);
        response(&gateway.progress(&owner).unwrap().unwrap(), REPLY, 17, &[]);
        gateway.disconnect(&other).unwrap();
        assert!(gateway.backend.leased);
        gateway.disconnect(&owner).unwrap();
        assert!(!gateway.backend.leased);
        response(
            &send(&mut gateway, &mut other, create_spec(48_000)).unwrap(),
            REPLY,
            14,
            &[CHANNEL, 2, MAX_WINDOW],
        );
    }
}
