use std::io::{Error, ErrorKind, Result};
use std::net::SocketAddrV4;
use sunlight_ipc::netop::{NetOp, NetReady, NetStatus};
use sunlight_ipc::{
    ipc_call_timeout, nameserver_lookup, shm_alloc, shm_free, CapabilityToken, IpcMsg,
};
use sunlight_libc::net_bridge::WaitOutcome;
mod readiness;

use std::rc::Rc;
use tokio::sync::{mpsc, oneshot};

struct Wait {
    id: u64,
    mask: u32,
    wake: oneshot::Sender<Result<()>>,
}

#[derive(Clone)]
pub struct Reactor(Rc<mpsc::Sender<Wait>>);

impl Reactor {
    pub async fn wait_socket(&self, socket: &socket2::Socket, interest: u64) -> Result<()> {
        self.ready(socket.as_ref().identity(), interest).await
    }

    pub fn start() -> Self {
        let (send, mut recv) = mpsc::channel::<Wait>(32);
        tokio::task::spawn_local(async move {
            let collector = readiness::Collector::start();
            let mut pending = Vec::<Wait>::new();
            loop {
                pending.retain(|wait| !wait.wake.is_closed());
                if pending.is_empty() {
                    let Some(wait) = recv.recv().await else { break };
                    pending.push(wait);
                }
                while pending.len() < 32 {
                    let Ok(wait) = recv.try_recv() else { break };
                    pending.push(wait);
                }
                let result = match &collector {
                    Ok(worker) => worker.wait(&mut pending, &mut recv).await,
                    Err(_) => Err(sunlight_libc::errno::EIO),
                };
                let mut index = 0;
                while index < pending.len() {
                    let wait = &pending[index];
                    let status = match result {
                        Ok(WaitOutcome::Ready(id, bits))
                            if id == wait.id && bits & wait.mask as u64 != 0 =>
                        {
                            if bits & (NetReady::RESET | NetReady::CLOSED | NetReady::ERROR) != 0 {
                                Err(ErrorKind::ConnectionAborted.into())
                            } else {
                                Ok(())
                            }
                        }
                        Err(code) => Err(Error::from_raw_os_error(code)),
                        Ok(WaitOutcome::Gone) => Err(ErrorKind::NotConnected.into()),
                        _ => {
                            index += 1;
                            continue;
                        }
                    };
                    let _ = pending.swap_remove(index).wake.send(status);
                }
                tokio::task::yield_now().await;
            }
        });
        Self(Rc::new(send))
    }
}

struct Socket {
    reactor: Reactor,
    endpoint: CapabilityToken,
    id: u64,
    page: std::cell::Cell<Option<TransferPage>>,
}

struct TransferPage(*mut u8, CapabilityToken);

impl Drop for TransferPage {
    fn drop(&mut self) {
        let _ = shm_free(self.1);
    }
}

fn call(endpoint: CapabilityToken, request: IpcMsg) -> Result<u64> {
    let label = request.label;
    let reply = ipc_call_timeout(endpoint, request, 1000)
        .map_err(|err| Error::other(format!("net {label}: {err:?}")))?;
    if reply.label != label {
        return Err(Error::new(ErrorKind::InvalidData, "wrong net reply"));
    }
    match reply.words[1] {
        NetStatus::OK => Ok(reply.words[0]),
        NetStatus::EOF if label == NetOp::RECV_SHM => Ok(0),
        NetStatus::WOULD_BLOCK => Err(ErrorKind::WouldBlock.into()),
        NetStatus::RESET => Err(ErrorKind::ConnectionReset.into()),
        status => Err(Error::other(format!("net {label} status {status}"))),
    }
}

impl Socket {
    fn open(reactor: &Reactor, op: u64, addr: SocketAddrV4) -> Result<Self> {
        let endpoint = nameserver_lookup("net").ok_or_else(|| Error::other("net unavailable"))?;
        let id = call(endpoint, IpcMsg::with_label(NetOp::SOCKET))?;
        if id == 0 {
            return Err(Error::other("empty identity"));
        }
        let socket = Self {
            reactor: reactor.clone(),
            endpoint,
            id,
            page: Default::default(),
        };
        call(
            endpoint,
            socket
                .request(op)
                .word(1, u32::from_le_bytes(addr.ip().octets()) as u64)
                .word(2, addr.port() as u64),
        )?;
        Ok(socket)
    }

    fn request(&self, op: u64) -> IpcMsg {
        IpcMsg::with_label(op).word(0, self.id)
    }

    async fn ready(&self, interest: u64) -> Result<()> {
        self.reactor.ready(self.id, interest).await
    }
}

impl Reactor {
    async fn ready(&self, id: u64, interest: u64) -> Result<()> {
        let mask = interest
            | NetReady::RESET
            | NetReady::CLOSED
            | NetReady::ERROR
            | if interest == NetReady::READ {
                NetReady::EOF
            } else {
                0
            };
        let (wake, ready) = oneshot::channel();
        self.0
            .send(Wait {
                id,
                mask: mask as u32,
                wake,
            })
            .await
            .map_err(|_| Error::other("reactor stopped"))?;
        ready.await.map_err(|_| Error::other("reactor stopped"))?
    }

}

impl Socket {
    fn close(&mut self) -> Result<()> {
        if self.id != 0 {
            let request = self.request(NetOp::CLOSE);
            self.id = 0;
            call(self.endpoint, request)?;
        }
        Ok(())
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

pub struct Listener(Socket);
pub struct Stream(Socket);

impl Listener {
    pub fn bind(reactor: &Reactor, addr: SocketAddrV4) -> Result<Self> {
        let socket = Socket::open(reactor, NetOp::BIND, addr)?;
        call(socket.endpoint, socket.request(NetOp::LISTEN).word(1, 4))?;
        Ok(Self(socket))
    }

    pub async fn accept(&self) -> Result<Stream> {
        let endpoint = self.0.endpoint;
        loop {
            match call(endpoint, self.0.request(NetOp::ACCEPT)) {
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    self.0.ready(NetReady::ACCEPT).await?
                }
                Ok(0) => return Err(Error::other("empty accepted identity")),
                result => {
                    return Ok(Stream(Socket {
                        reactor: self.0.reactor.clone(),
                        endpoint,
                        id: result?,
                        page: Default::default(),
                    }))
                }
            }
        }
    }
}

enum Buffer<'a> {
    Read(&'a mut [u8]),
    Write(&'a [u8]),
}

impl Stream {
    pub async fn connect(reactor: &Reactor, addr: SocketAddrV4) -> Result<Self> {
        let socket = Socket::open(reactor, NetOp::CONNECT, addr)?;
        socket.ready(NetReady::WRITE).await?;
        Ok(Self(socket))
    }

    fn transfer(&self, buffer: Buffer<'_>) -> Result<usize> {
        let (op, len) = match &buffer {
            Buffer::Read(dst) => (NetOp::RECV_SHM, dst.len()),
            Buffer::Write(src) => (NetOp::SEND_SHM, src.len()),
        };
        let len = len.min(4096);
        if len == 0 {
            return Ok(0);
        }
        let page = match self.0.page.take() {
            Some(page) => page,
            None => {
                let (ptr, token) = shm_alloc().map_err(|_| Error::other("SHM allocation"))?;
                TransferPage(ptr, token)
            }
        };
        let (ptr, token) = (page.0, page.1);
        if let Buffer::Write(src) = &buffer {
            unsafe {
                std::ptr::copy_nonoverlapping(src.as_ptr(), ptr, len);
            }
        }
        let result = call(
            self.0.endpoint,
            self.0.request(op).word(1, len as u64).with_cap(0, token),
        )
        .and_then(|count| {
            let count = count as usize;
            if count > len {
                return Err(ErrorKind::InvalidData.into());
            }
            if let Buffer::Read(dst) = buffer {
                unsafe {
                    std::ptr::copy_nonoverlapping(ptr, dst.as_mut_ptr(), count);
                }
            } else if count == 0 {
                return Err(ErrorKind::WriteZero.into());
            }
            Ok(count)
        });
        if result.is_ok() {
            self.0.page.set(Some(page));
        }
        result
    }

    pub async fn read(&self, dst: &mut [u8]) -> Result<usize> {
        loop {
            match self.transfer(Buffer::Read(dst)) {
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    self.0.ready(NetReady::READ).await?
                }
                result => return result,
            }
        }
    }

    pub async fn write(&self, src: &[u8]) -> Result<usize> {
        loop {
            match self.transfer(Buffer::Write(src)) {
                Err(err) if err.kind() == ErrorKind::WouldBlock => {
                    self.0.ready(NetReady::WRITE).await?
                }
                result => return result,
            }
        }
    }

    pub fn close(mut self) -> Result<()> {
        self.0.close()
    }
}
