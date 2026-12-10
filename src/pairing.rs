use anyhow::{Context, Result, bail, ensure};
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpSocket, TcpStream},
    time::timeout,
};

pub(crate) fn validate_token(token: &str) -> Result<()> {
    ensure!(
        !token.is_empty() && !token.contains(['\r', '\n']),
        "Token de emparejamiento inválido"
    );
    Ok(())
}

/// Authenticate against the phone's pairing listener before starting PC audio.
pub async fn confirm_peer(address: SocketAddr, token: &str) -> Result<()> {
    confirm_peer_from(address, token, None).await
}

pub(crate) async fn confirm_peer_from(
    address: SocketAddr,
    token: &str,
    source: Option<SocketAddr>,
) -> Result<()> {
    validate_token(token)?;
    let mut peer = timeout(Duration::from_secs(10), async {
        if let Some(source) = source {
            let socket = if source.is_ipv4() {
                TcpSocket::new_v4()?
            } else {
                TcpSocket::new_v6()?
            };
            socket.bind(source)?;
            socket.connect(address).await
        } else {
            TcpStream::connect(address).await
        }
    })
    .await
    .context("El celular no respondió al emparejamiento")??;
    timeout(Duration::from_secs(5), async {
        peer.write_all(format!("{token}\n").as_bytes()).await?;
        let mut response = [0; 3];
        peer.read_exact(&mut response).await?;
        if &response != b"OK\n" {
            bail!("El celular no confirmó la conexión");
        }
        Ok(())
    })
    .await
    .context("El celular no confirmó la conexión a tiempo")?
}
