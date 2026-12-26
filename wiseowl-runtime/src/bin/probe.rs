use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use wiseowl_runtime::tokio;

fn main() -> io::Result<()> {
    wiseowl_runtime::block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let server = tokio::task::spawn_local(async move {
            let (mut stream, _) = listener.accept().await?;
            let mut request = [0u8; 4];
            stream.read_exact(&mut request).await?;
            stream.write_all(b"pong").await?;
            Ok::<_, io::Error>(request)
        });
        let mut client = TcpStream::connect(address).await?;
        client.write_all(b"ping").await?;
        let mut response = [0u8; 4];
        client.read_exact(&mut response).await?;
        assert_eq!(&response, b"pong");
        assert_eq!(&server.await.map_err(io::Error::other)??, b"ping");
        tokio::time::sleep(Duration::from_millis(2)).await;
        println!(
            "[OWL-RUNTIME] tokio={} kind={:?} tcp=PASS timer=PASS",
            wiseowl_runtime::TOKIO_VERSION,
            wiseowl_runtime::kind()
        );
        Ok(())
    })
}
