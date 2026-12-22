pub(crate) mod tcp {
    use std::io;
    use std::net::{self, SocketAddr};
    use std::os::sunlightos::NativeSocket;

    fn socket(addr: SocketAddr) -> io::Result<NativeSocket> {
        if !addr.is_ipv4() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let socket = NativeSocket::new()?;
        socket.set_nonblocking(true)?;
        Ok(socket)
    }

    pub(crate) fn bind(addr: SocketAddr) -> io::Result<net::TcpListener> {
        let socket = socket(addr)?;
        socket.bind(&addr)?;
        socket.listen(128)?;
        Ok(socket.into())
    }

    pub(crate) fn connect(addr: SocketAddr) -> io::Result<net::TcpStream> {
        let socket = socket(addr)?;
        match socket.connect(&addr, None) {
            Ok(()) => {}
            Err(error) if error.raw_os_error() == Some(115) => {}
            Err(error) => return Err(error),
        }
        Ok(socket.into())
    }

    pub(crate) fn accept(listener: &net::TcpListener) -> io::Result<(net::TcpStream, SocketAddr)> {
        let (stream, addr) = listener.accept()?;
        stream.set_nonblocking(true)?;
        Ok((stream, addr))
    }
}

pub(crate) mod udp {
    use std::{io, net};

    pub fn bind(_: net::SocketAddr) -> io::Result<net::UdpSocket> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub(crate) fn only_v6(_: &net::UdpSocket) -> io::Result<bool> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
