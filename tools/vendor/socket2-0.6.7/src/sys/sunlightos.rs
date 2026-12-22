#![allow(non_camel_case_types)]
use crate::{
    Domain, MaybeUninitSlice as PublicSlice, MsgHdr, Protocol, RecvFlags, SockAddr, TcpKeepalive,
    Type,
};
use std::io::{self, ErrorKind, IoSlice, Read, Result, Write};
use std::mem::MaybeUninit;
use std::net::{Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::sunlightos::NativeSocket;
use std::time::Duration;
pub(crate) type c_int = i32;
pub(crate) type sa_family_t = u16;
pub(crate) type socklen_t = u32;
pub(crate) const AF_INET: i32 = 2;
pub(crate) const AF_INET6: i32 = 10;
pub(crate) const AF_UNIX: i32 = 1;
pub(crate) const SOCK_STREAM: i32 = 1;
pub(crate) const SOCK_DGRAM: i32 = 2;
pub(crate) const SOCK_RAW: i32 = 3;
pub(crate) const SOCK_SEQPACKET: i32 = 5;
pub(crate) const IPPROTO_TCP: i32 = 6;
pub(crate) const IPPROTO_UDP: i32 = 17;
pub(crate) const IPPROTO_ICMP: i32 = 1;
pub(crate) const IPPROTO_ICMPV6: i32 = 58;
pub(crate) const MSG_TRUNC: i32 = 32;
impl_debug!(Domain, self::AF_INET, self::AF_INET6, self::AF_UNIX);
impl_debug!(Type, self::SOCK_STREAM, self::SOCK_DGRAM);
impl_debug!(Protocol, self::IPPROTO_TCP, self::IPPROTO_UDP);
impl_debug!(RecvFlags, self::MSG_TRUNC);
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub(crate) struct sockaddr_storage {
    pub ss_family: u16,
    bytes: [u8; 126],
}
#[repr(C)]
pub(crate) struct sockaddr_in {
    pub sin_family: u16,
    pub sin_port: u16,
    pub sin_addr: [u8; 4],
    pub sin_zero: [u8; 8],
}
#[repr(C)]
pub(crate) struct sockaddr_in6 {
    pub sin6_family: u16,
    pub sin6_port: u16,
    pub sin6_flowinfo: u32,
    pub sin6_addr: [u8; 16],
    pub sin6_scope_id: u32,
}
pub(crate) fn to_in_addr(ip: &Ipv4Addr) -> [u8; 4] {
    ip.octets()
}
pub(crate) fn from_in_addr(ip: [u8; 4]) -> Ipv4Addr {
    ip.into()
}
pub(crate) fn to_in6_addr(ip: &Ipv6Addr) -> [u8; 16] {
    ip.octets()
}
pub(crate) fn from_in6_addr(ip: [u8; 16]) -> Ipv6Addr {
    ip.into()
}
fn unsupported<T>() -> Result<T> {
    Err(ErrorKind::Unsupported.into())
}
pub(crate) fn unix_sockaddr(_: &std::path::Path) -> Result<SockAddr> {
    unsupported()
}
#[repr(transparent)]
pub(crate) struct MaybeUninitSlice<'a>(&'a mut [MaybeUninit<u8>]);
impl<'a> MaybeUninitSlice<'a> {
    pub fn new(buf: &'a mut [MaybeUninit<u8>]) -> Self {
        Self(buf)
    }
    pub fn as_slice(&self) -> &[MaybeUninit<u8>] {
        self.0
    }
    pub fn as_mut_slice(&mut self) -> &mut [MaybeUninit<u8>] {
        self.0
    }
}
#[derive(Debug)]
pub(crate) struct msghdr {
    name: (*mut crate::SockAddrStorage, u32),
    iov: (*mut u8, usize),
    control: (*mut u8, usize),
    flags: i32,
}
pub(crate) fn set_msghdr_name(msg: &mut msghdr, ptr: *mut crate::SockAddrStorage, len: u32) {
    msg.name = (ptr, len)
}
pub(crate) fn set_msghdr_iov(msg: &mut msghdr, ptr: *mut u8, len: usize) {
    msg.iov = (ptr, len)
}
pub(crate) fn set_msghdr_control(msg: &mut msghdr, ptr: *mut u8, len: usize) {
    msg.control = (ptr, len)
}
pub(crate) fn set_msghdr_flags(msg: &mut msghdr, flags: i32) {
    msg.flags = flags
}
pub(crate) fn msghdr_flags(msg: &msghdr) -> RecvFlags {
    RecvFlags(msg.flags)
}
pub(crate) fn msghdr_control_len(msg: &msghdr) -> usize {
    msg.control.1
}
/// A generation-checked Ring 3 TCP socket.
#[repr(transparent)]
#[derive(Debug)]
pub struct Socket(NativeSocket);
/// A borrow that does not duplicate or release the socket.
#[derive(Debug)]
pub struct SockRef<'a>(&'a Socket);
impl std::ops::Deref for SockRef<'_> {
    type Target = Socket;
    fn deref(&self) -> &Socket {
        self.0
    }
}
impl AsRef<NativeSocket> for Socket {
    fn as_ref(&self) -> &NativeSocket {
        &self.0
    }
}
impl<'a, T: AsRef<NativeSocket>> From<&'a T> for SockRef<'a> {
    fn from(value: &'a T) -> Self {
        Self(unsafe { &*(value.as_ref() as *const NativeSocket).cast::<Socket>() })
    }
}
macro_rules! convert {
    ($ty:ty) => {
        impl From<$ty> for Socket {
            fn from(value: $ty) -> Self {
                Self(value.into())
            }
        }
        impl From<Socket> for $ty {
            fn from(value: Socket) -> Self {
                value.0.into()
            }
        }
    };
}
convert!(TcpListener);
convert!(TcpStream);
fn address(addr: &SockAddr) -> Result<SocketAddr> {
    addr.as_socket().ok_or(ErrorKind::Unsupported.into())
}
#[allow(missing_docs)]
impl Socket {
    pub fn new(domain: Domain, ty: Type, protocol: Option<Protocol>) -> Result<Self> {
        if domain != Domain::IPV4
            || ty != Type::STREAM
            || !matches!(protocol, None | Some(Protocol::TCP) | Some(Protocol(0)))
        {
            return unsupported();
        }
        NativeSocket::new().map(Self)
    }
    pub fn new_raw(domain: Domain, ty: Type, protocol: Option<Protocol>) -> Result<Self> {
        Self::new(domain, ty, protocol)
    }
    pub fn bind(&self, addr: &SockAddr) -> Result<()> {
        self.0.bind(&address(addr)?)
    }
    pub fn listen(&self, backlog: i32) -> Result<()> {
        self.0.listen(backlog)
    }
    pub fn accept(&self) -> Result<(Self, SockAddr)> {
        self.0
            .accept()
            .map(|(socket, addr)| (Self(socket), addr.into()))
    }
    pub fn accept_raw(&self) -> Result<(Self, SockAddr)> {
        self.accept()
    }
    pub fn connect(&self, addr: &SockAddr) -> Result<()> {
        self.0.connect(&address(addr)?, None)
    }
    pub fn connect_timeout(&self, addr: &SockAddr, time: Duration) -> Result<()> {
        self.0.connect(&address(addr)?, Some(time))
    }
    pub fn set_nonblocking(&self, value: bool) -> Result<()> {
        self.0.set_nonblocking(value)
    }
    pub fn nonblocking(&self) -> Result<bool> {
        Ok(self.0.nonblocking())
    }
    pub fn local_addr(&self) -> Result<SockAddr> {
        self.0.local_addr().map(Into::into)
    }
    pub fn peer_addr(&self) -> Result<SockAddr> {
        self.0.peer_addr().map(Into::into)
    }
    pub fn r#type(&self) -> Result<Type> {
        Ok(Type::STREAM)
    }
    pub fn domain(&self) -> Result<Domain> {
        Ok(Domain::IPV4)
    }
    pub fn protocol(&self) -> Result<Option<Protocol>> {
        Ok(Some(Protocol::TCP))
    }
    pub fn shutdown(&self, how: Shutdown) -> Result<()> {
        self.0.shutdown(how)
    }
    pub fn take_error(&self) -> Result<Option<io::Error>> {
        self.0.take_error()
    }
    pub fn tcp_nodelay(&self) -> Result<bool> {
        self.0.nodelay()
    }
    pub fn set_tcp_nodelay(&self, value: bool) -> Result<()> {
        self.0.set_nodelay(value)
    }
    pub fn send(&self, buf: &[u8]) -> Result<usize> {
        self.0.send(buf)
    }
    pub fn recv(&self, buf: &mut [MaybeUninit<u8>]) -> Result<usize> {
        self.0.recv(buf)
    }
    pub fn send_with_flags(&self, buf: &[u8], flags: i32) -> Result<usize> {
        if flags == 0 {
            self.send(buf)
        } else {
            unsupported()
        }
    }
    pub fn recv_with_flags(&self, buf: &mut [MaybeUninit<u8>], flags: i32) -> Result<usize> {
        if flags == 0 {
            self.recv(buf)
        } else {
            unsupported()
        }
    }
    pub fn send_vectored(&self, bufs: &[IoSlice<'_>]) -> Result<usize> {
        bufs.iter()
            .find(|buf| !buf.is_empty())
            .map_or(Ok(0), |buf| self.send(buf))
    }
    pub fn recv_vectored(&self, bufs: &mut [PublicSlice<'_>]) -> Result<(usize, RecvFlags)> {
        bufs.iter_mut()
            .find(|buf| !buf.is_empty())
            .map_or(Ok(0), |buf| self.recv(buf))
            .map(|count| (count, RecvFlags(0)))
    }
    pub fn try_clone(&self) -> Result<Self> {
        unsupported()
    }
    pub fn peek(&self, _: &mut [MaybeUninit<u8>]) -> Result<usize> {
        unsupported()
    }
    pub fn set_tcp_keepalive(&self, _: &TcpKeepalive) -> Result<()> {
        unsupported()
    }
    pub fn sendmsg(&self, _: &MsgHdr<'_, '_, '_>, _: i32) -> Result<usize> {
        unsupported()
    }
    pub fn reuse_address(&self) -> Result<bool> {
        unsupported()
    }
    pub fn set_reuse_address(&self, _: bool) -> Result<()> {
        unsupported()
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
    pub fn send_buffer_size(&self) -> Result<usize> {
        unsupported()
    }
    pub fn set_send_buffer_size(&self, _: usize) -> Result<()> {
        unsupported()
    }
    pub fn recv_buffer_size(&self) -> Result<usize> {
        unsupported()
    }
    pub fn set_recv_buffer_size(&self, _: usize) -> Result<()> {
        unsupported()
    }
    pub fn ttl_v4(&self) -> Result<u32> {
        unsupported()
    }
    pub fn set_ttl_v4(&self, _: u32) -> Result<()> {
        unsupported()
    }
    pub fn only_v6(&self) -> Result<bool> {
        unsupported()
    }
    pub fn set_only_v6(&self, _: bool) -> Result<()> {
        unsupported()
    }
    pub fn broadcast(&self) -> Result<bool> {
        unsupported()
    }
    pub fn set_broadcast(&self, _: bool) -> Result<()> {
        unsupported()
    }
    pub fn read_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.0.timeout(false))
    }
    pub fn set_read_timeout(&self, value: Option<Duration>) -> Result<()> {
        self.0.set_timeout(false, value)
    }
    pub fn write_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.0.timeout(true))
    }
    pub fn set_write_timeout(&self, value: Option<Duration>) -> Result<()> {
        self.0.set_timeout(true, value)
    }
}
impl Read for Socket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Safety: the `recv` implementation promises not to write uninitialised
        // bytes to the `buf`fer, so this casting is safe.
        let buf = unsafe { &mut *(buf as *mut [u8] as *mut [MaybeUninit<u8>]) };
        self.recv(buf)
    }
}

impl<'a> Read for &'a Socket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // Safety: see other `Read::read` impl.
        let buf = unsafe { &mut *(buf as *mut [u8] as *mut [MaybeUninit<u8>]) };
        self.recv(buf)
    }
}

impl Write for Socket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.send(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> Write for &'a Socket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.send(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
