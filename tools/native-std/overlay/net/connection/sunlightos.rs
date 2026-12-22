use crate::io::{BorrowedCursor, Error, ErrorKind, IoSlice, IoSliceMut, Result};
use crate::net::{self, Shutdown, SocketAddr, ToSocketAddrs};
use crate::sync::atomic::{AtomicBool, Ordering::Relaxed};
use crate::sync::Mutex;
use crate::sys::{unsupported, AsInner, FromInner, IntoInner};
use crate::time::{Duration, Instant};

unsafe extern "C" {
    fn sl_tcp_owner() -> u64;
    fn sl_tcp_call(id: u64, op: u64, arg: u64, extra: u64, out: *mut u64) -> i32;
    fn sl_tcp_transfer(
        id: u64,
        write: bool,
        buf: *mut u8,
        len: usize,
        page: *mut [usize; 2],
    ) -> isize;
}
fn call(id: u64, op: u64, arg: u64, extra: u64) -> Result<u64> {
    let mut value = 0;
    let code = unsafe { sl_tcp_call(id, op, arg, extra, &mut value) };
    if code == 0 {
        Ok(value)
    } else {
        Err(Error::from_raw_os_error(code))
    }
}

#[derive(Debug)]
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
pub struct NativeSocket {
    id: u64,
    owner: u64,
    page: Mutex<[usize; 2]>,
    nonblock: AtomicBool,
    connecting: AtomicBool,
    read_closed: AtomicBool,
    write_closed: AtomicBool,
    timeouts: Mutex<[Option<Duration>; 2]>,
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl Drop for NativeSocket {
    fn drop(&mut self) {
        let _ = call(self.id, 8, 0, 0);
        unsafe {
            sl_tcp_transfer(
                self.id,
                false,
                crate::ptr::null_mut(),
                0,
                self.page.get_mut().unwrap(),
            );
        }
    }
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl NativeSocket {
    fn owned(id: u64) -> Self {
        Self {
            id,
            owner: unsafe { sl_tcp_owner() },
            page: Mutex::new([0; 2]),
            nonblock: false.into(),
            connecting: false.into(),
            read_closed: false.into(),
            write_closed: false.into(),
            timeouts: Mutex::new([None; 2]),
        }
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn new() -> Result<Self> {
        call(0, 1, 0, 0).map(Self::owned)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn identity(&self) -> u64 {
        self.id
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn owner_task(&self) -> u64 {
        self.owner
    }
    fn address(&self, op: u64, addr: &SocketAddr) -> Result<()> {
        let SocketAddr::V4(addr) = addr else {
            return unsupported();
        };
        call(
            self.id,
            op,
            u32::from_le_bytes(addr.ip().octets()) as u64,
            addr.port() as u64,
        )
        .map(drop)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn bind(&self, addr: &SocketAddr) -> Result<()> {
        self.address(3, addr)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn listen(&self, backlog: i32) -> Result<()> {
        if backlog <= 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        call(self.id, 4, backlog as u64, 0).map(drop)
    }
    fn wait(&self, mask: u64, deadline: Option<Instant>) -> Result<u64> {
        let millis = match deadline {
            Some(end) => {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(ErrorKind::TimedOut.into());
                }
                left.as_millis().max(1).min(u32::MAX as u128) as u64
            }
            None => u32::MAX as u64,
        };
        call(self.id, 17, mask | 16 | 32 | 64, millis)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn connect(&self, addr: &SocketAddr, timeout: Option<Duration>) -> Result<()> {
        if timeout == Some(Duration::ZERO) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let end = timeout
            .map(|value| {
                Instant::now()
                    .checked_add(value)
                    .ok_or(ErrorKind::InvalidInput)
            })
            .transpose()?;
        self.address(2, addr)?;
        self.connecting.store(true, Relaxed);
        if self.nonblocking() && timeout.is_none() {
            return Err(Error::from_raw_os_error(115));
        }
        let bits = self.wait(4, end)?;
        self.connecting.store(false, Relaxed);
        if bits & 4 == 0 {
            return Err(ErrorKind::ConnectionRefused.into());
        }
        Ok(())
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn take_error(&self) -> Result<Option<Error>> {
        if !self.connecting.load(Relaxed) {
            return Ok(None);
        }
        let bits = match call(self.id, 28, 0, 0) {
            Ok(bits) => bits,
            Err(err) if err.raw_os_error() == Some(9) => 32,
            Err(err) => return Err(err),
        };
        if bits & (4 | 16 | 32 | 64) != 0 && self.connecting.swap(false, Relaxed) && bits & 4 == 0 {
            return Ok(Some(ErrorKind::ConnectionRefused.into()));
        }
        Ok(None)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn accept(&self) -> Result<(Self, SocketAddr)> {
        loop {
            match call(self.id, 5, 0, 0) {
                Err(err) if err.kind() == ErrorKind::WouldBlock && !self.nonblocking() => {
                    self.wait(1, None)?;
                }
                result => {
                    let socket = Self::owned(result?);
                    let addr = socket.peer_addr()?;
                    return Ok((socket, addr));
                }
            }
        }
    }
    fn endpoint(&self, op: u64) -> Result<SocketAddr> {
        let value = call(self.id, op, 0, 0)?;
        Ok(SocketAddr::from((
            (value as u32).to_le_bytes(),
            (value >> 32) as u16,
        )))
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.endpoint(21)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn peer_addr(&self) -> Result<SocketAddr> {
        self.endpoint(22)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn nonblocking(&self) -> bool {
        self.nonblock.load(Relaxed)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn set_nonblocking(&self, flag: bool) -> Result<()> {
        self.nonblock.store(flag, Relaxed);
        Ok(())
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn nodelay(&self) -> Result<bool> {
        call(self.id, 27, 0, 0).map(|value| value != 0)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn set_nodelay(&self, flag: bool) -> Result<()> {
        call(self.id, 27, 1 + flag as u64, 0).map(drop)
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn timeout(&self, write: bool) -> Option<Duration> {
        self.timeouts.lock().unwrap()[write as usize]
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn set_timeout(&self, write: bool, time: Option<Duration>) -> Result<()> {
        if time == Some(Duration::ZERO) {
            return Err(ErrorKind::InvalidInput.into());
        }
        self.timeouts.lock().unwrap()[write as usize] = time;
        Ok(())
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn shutdown(&self, how: Shutdown) -> Result<()> {
        self.peer_addr()?;
        if how != Shutdown::Read && !self.write_closed.load(Relaxed) {
            call(self.id, 26, 0, 0)?;
            self.write_closed.store(true, Relaxed);
        }
        if how != Shutdown::Write {
            self.read_closed.store(true, Relaxed);
        }
        Ok(())
    }
    fn transfer(&self, write: bool, buf: *mut u8, len: usize) -> Result<usize> {
        if len == 0 || (!write && self.read_closed.load(Relaxed)) {
            return Ok(0);
        }
        if write && self.write_closed.load(Relaxed) {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let deadline = self
            .timeout(write)
            .map(|value| {
                Instant::now()
                    .checked_add(value)
                    .ok_or(ErrorKind::InvalidInput)
            })
            .transpose()?;
        loop {
            let count = unsafe {
                sl_tcp_transfer(self.id, write, buf, len, &mut *self.page.lock().unwrap())
            };
            if count >= 0 {
                return Ok(count as usize);
            }
            if count != -11 || self.nonblocking() {
                return Err(Error::from_raw_os_error(-count as i32));
            }
            self.wait(if write { 4 } else { 2 | 8 }, deadline)?;
        }
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn recv(&self, buf: &mut [crate::mem::MaybeUninit<u8>]) -> Result<usize> {
        self.transfer(false, buf.as_mut_ptr().cast(), buf.len())
    }
    #[stable(feature = "sunlight_tcp", since = "1.0.0")]
    pub fn send(&self, buf: &[u8]) -> Result<usize> {
        self.transfer(true, buf.as_ptr().cast_mut(), buf.len())
    }
}
#[derive(Debug)]
pub struct TcpStream(NativeSocket);
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl From<net::TcpStream> for NativeSocket {
    fn from(socket: net::TcpStream) -> Self {
        socket.into_inner().0
    }
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl From<NativeSocket> for net::TcpStream {
    fn from(socket: NativeSocket) -> Self {
        Self::from_inner(TcpStream(socket))
    }
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl AsRef<NativeSocket> for net::TcpStream {
    fn as_ref(&self) -> &NativeSocket {
        &self.as_inner().0
    }
}
impl TcpStream {
    pub fn socket_addr(&self) -> Result<SocketAddr> {
        self.0.local_addr()
    }
    pub fn set_nonblocking(&self, flag: bool) -> Result<()> {
        self.0.set_nonblocking(flag)
    }
    pub fn take_error(&self) -> Result<Option<Error>> {
        self.0.take_error()
    }
    pub fn duplicate(&self) -> Result<Self> {
        unsupported()
    }
    pub fn ttl(&self) -> Result<u32> {
        unsupported()
    }
    pub fn set_ttl(&self, _: u32) -> Result<()> {
        unsupported()
    }
    pub fn connect<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        super::each_addr(addr, |addr| {
            let socket = NativeSocket::new()?;
            socket.connect(addr, None)?;
            Ok(Self(socket))
        })
    }
    pub fn connect_timeout(addr: &SocketAddr, time: Duration) -> Result<Self> {
        let socket = NativeSocket::new()?;
        socket.connect(addr, Some(time))?;
        Ok(Self(socket))
    }
    pub fn peer_addr(&self) -> Result<SocketAddr> {
        self.0.peer_addr()
    }
    pub fn shutdown(&self, how: Shutdown) -> Result<()> {
        self.0.shutdown(how)
    }
    pub fn read(&self, buf: &mut [u8]) -> Result<usize> {
        self.0.transfer(false, buf.as_mut_ptr(), buf.len())
    }
    pub fn read_buf(&self, mut cursor: BorrowedCursor<'_>) -> Result<()> {
        let count = self.read(cursor.ensure_init())?;
        unsafe { cursor.advance(count) };
        Ok(())
    }
    pub fn read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
        bufs.iter_mut()
            .find(|buf| !buf.is_empty())
            .map_or(Ok(0), |buf| self.read(buf))
    }
    pub fn write_vectored(&self, bufs: &[IoSlice<'_>]) -> Result<usize> {
        bufs.iter()
            .find(|buf| !buf.is_empty())
            .map_or(Ok(0), |buf| self.write(buf))
    }
    pub fn is_read_vectored(&self) -> bool {
        false
    }
    pub fn is_write_vectored(&self) -> bool {
        false
    }
    pub fn write(&self, buf: &[u8]) -> Result<usize> {
        self.0.send(buf)
    }
    pub fn peek(&self, _: &mut [u8]) -> Result<usize> {
        unsupported()
    }
    pub fn nodelay(&self) -> Result<bool> {
        self.0.nodelay()
    }
    pub fn set_nodelay(&self, value: bool) -> Result<()> {
        self.0.set_nodelay(value)
    }
    pub fn keepalive(&self) -> Result<bool> {
        unsupported()
    }
    pub fn set_keepalive(&self, _: bool) -> Result<()> {
        unsupported()
    }
    pub fn linger(&self) -> Result<Option<Duration>> {
        unsupported()
    }
    pub fn set_linger(&self, _: Option<Duration>) -> Result<()> {
        unsupported()
    }
    pub fn read_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.0.timeout(false))
    }
    pub fn write_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.0.timeout(true))
    }
    pub fn set_read_timeout(&self, value: Option<Duration>) -> Result<()> {
        self.0.set_timeout(false, value)
    }
    pub fn set_write_timeout(&self, value: Option<Duration>) -> Result<()> {
        self.0.set_timeout(true, value)
    }
}
#[derive(Debug)]
pub struct TcpListener(NativeSocket);
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl From<net::TcpListener> for NativeSocket {
    fn from(socket: net::TcpListener) -> Self {
        socket.into_inner().0
    }
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl From<NativeSocket> for net::TcpListener {
    fn from(socket: NativeSocket) -> Self {
        Self::from_inner(TcpListener(socket))
    }
}
#[stable(feature = "sunlight_tcp", since = "1.0.0")]
impl AsRef<NativeSocket> for net::TcpListener {
    fn as_ref(&self) -> &NativeSocket {
        &self.as_inner().0
    }
}
impl TcpListener {
    pub fn socket_addr(&self) -> Result<SocketAddr> {
        self.0.local_addr()
    }
    pub fn set_nonblocking(&self, flag: bool) -> Result<()> {
        self.0.set_nonblocking(flag)
    }
    pub fn take_error(&self) -> Result<Option<Error>> {
        self.0.take_error()
    }
    pub fn duplicate(&self) -> Result<Self> {
        unsupported()
    }
    pub fn ttl(&self) -> Result<u32> {
        unsupported()
    }
    pub fn set_ttl(&self, _: u32) -> Result<()> {
        unsupported()
    }
    pub fn bind<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        super::each_addr(addr, |addr| {
            let socket = NativeSocket::new()?;
            socket.bind(addr)?;
            socket.listen(4)?;
            Ok(Self(socket))
        })
    }
    pub fn accept(&self) -> Result<(TcpStream, SocketAddr)> {
        self.0
            .accept()
            .map(|(socket, addr)| (TcpStream(socket), addr))
    }
    pub fn only_v6(&self) -> Result<bool> {
        unsupported()
    }
    pub fn set_only_v6(&self, _: bool) -> Result<()> {
        unsupported()
    }
}
