//! Desktop client for the existing token-authenticated WebSocket audio transport.
use crate::config::{Profile, State};
use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};
use tokio::time::{Instant, interval, timeout};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Error as WebSocketError, Message, error::ProtocolError},
};
use tokio_util::sync::CancellationToken;

#[cfg(target_os = "linux")]
use std::process::Stdio;
#[cfg(target_os = "linux")]
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, ChildStdin, ChildStdout, Command},
};

const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const PEER_TIMEOUT: Duration = Duration::from_secs(35);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Desktop,
    Microphone,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Receive(Source),
    Send(Source),
    Duplex,
}

pub fn endpoint(mode: Mode) -> &'static str {
    match mode {
        Mode::Receive(Source::Desktop) => "listen",
        Mode::Receive(Source::Microphone) | Mode::Duplex => "microphone",
        Mode::Send(Source::Desktop) => "send-stereo",
        Mode::Send(Source::Microphone) => "send",
    }
}

pub fn peer_url(base: &str, endpoint: &str, profile: Profile) -> Result<String> {
    let base = normalize_link(base)?;
    Ok(format!("{base}/{endpoint}?profile={}", profile.name()))
}

/// Accepts the same pairing link that the desktop QR and Android client use.
/// The query contains Android profile hints, while this client selects its own profile.
pub fn normalize_link(link: &str) -> Result<String> {
    let link = link.trim();
    let uri: tokio_tungstenite::tungstenite::http::Uri =
        link.parse().context("Enlace de emparejamiento inválido")?;
    let scheme = match uri.scheme_str() {
        Some("http" | "ws") => "ws",
        Some("https" | "wss") => "wss",
        _ => bail!("Usa el enlace http:// o ws:// que muestra el otro PC"),
    };
    let authority = uri.authority().context("Falta la dirección del otro PC")?;
    if authority.as_str().contains('@') || uri.host().is_none() || link.contains('#') {
        bail!("Dirección de emparejamiento inválida");
    }
    let token = uri.path().strip_prefix('/').unwrap_or("");
    if token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        bail!("El enlace debe contener un único token de emparejamiento");
    }
    Ok(format!("{scheme}://{authority}/{token}"))
}

pub async fn run(base: &str, mode: Mode, profile: Profile) -> Result<()> {
    run_with_status(base, mode, profile, None).await
}

async fn run_with_status(
    base: &str,
    mode: Mode,
    profile: Profile,
    ready: Option<&AtomicU8>,
) -> Result<()> {
    let state = State::load()?;
    let base = normalize_link(base)?;
    if base
        .rsplit_once('/')
        .is_some_and(|(_, token)| token == state.token)
    {
        bail!("El enlace pertenece a este PC. Usa el enlace del otro equipo");
    }
    let cfg = state.config()?;
    let base = base.as_str();
    if mode == Mode::Duplex {
        // Avoid capturing the desktop mix in full duplex. Use headphones to prevent acoustic echo.
        tokio::try_join!(
            receive(base, Source::Microphone, profile, &cfg.reverse_sink, ready),
            send(base, Source::Microphone, profile, &cfg.microphone, ready),
        )?;
    } else {
        match mode {
            Mode::Receive(source) => {
                receive(base, source, profile, &cfg.reverse_sink, ready).await?
            }
            Mode::Send(source) => send(base, source, profile, &cfg.microphone, ready).await?,
            Mode::Duplex => unreachable!(),
        }
    }
    Ok(())
}

pub async fn run_reconnecting(
    base: &str,
    mode: Mode,
    profile: Profile,
    cancel: &CancellationToken,
) -> Result<()> {
    run_reconnecting_with_status(base, mode, profile, cancel, None).await
}

pub async fn run_reconnecting_with_status(
    base: &str,
    mode: Mode,
    profile: Profile,
    cancel: &CancellationToken,
    ready: Option<&AtomicU8>,
) -> Result<()> {
    let mut delay = 1u64;
    loop {
        if let Some(ready) = ready {
            ready.store(0, Ordering::Release);
        }
        let started = Instant::now();
        let result = tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            result = run_with_status(base, mode, profile, ready) => result,
        };
        match result {
            Ok(()) => return Ok(()),
            Err(error) if retryable(&error) => {
                eprintln!("Conexión PC interrumpida; reintentando en {delay} s");
                tokio::select! {
                    _ = cancel.cancelled() => return Ok(()),
                    _ = tokio::time::sleep(Duration::from_secs(delay)) => {}
                }
                delay = if started.elapsed() > Duration::from_secs(30) {
                    1
                } else {
                    (delay * 2).min(8)
                };
            }
            Err(error) => return Err(error),
        }
    }
}

fn retryable(error: &anyhow::Error) -> bool {
    if error
        .downcast_ref::<tokio::time::error::Elapsed>()
        .is_some()
    {
        return true;
    }
    match error.downcast_ref::<WebSocketError>() {
        Some(
            WebSocketError::Io(_)
            | WebSocketError::ConnectionClosed
            | WebSocketError::AlreadyClosed
            | WebSocketError::Protocol(ProtocolError::ResetWithoutClosingHandshake),
        ) => true,
        Some(WebSocketError::Http(response)) => {
            matches!(response.status().as_u16(), 408 | 429 | 503)
        }
        _ => false,
    }
}

async fn receive(
    base: &str,
    source: Source,
    profile: Profile,
    output: &str,
    ready: Option<&AtomicU8>,
) -> Result<()> {
    let route = endpoint(Mode::Receive(source));
    let url = peer_url(base, route, profile)?;
    let (mut socket, _) = timeout(Duration::from_secs(10), connect_async(&url))
        .await
        .context("El otro PC no respondió a tiempo")?
        .context("No se pudo conectar al otro PC")?;
    let channels = if source == Source::Desktop { 2 } else { 1 };
    let mut playback = LocalPlayback::open(output, channels, profile).await?;
    if let Some(ready) = ready {
        ready.fetch_add(1, Ordering::AcqRel);
    }
    let mut heartbeat = interval(Duration::from_secs(10));
    let mut last_seen = Instant::now();
    loop {
        tokio::select! {
            message = socket.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    if !bytes.len().is_multiple_of(channels * 2) {
                        bail!("El PC remoto envió PCM incompleto");
                    }
                    last_seen = Instant::now();
                    playback.write(&bytes).await?;
                }
                Some(Ok(Message::Close(_))) | None => return Err(WebSocketError::ConnectionClosed.into()),
                Some(Ok(_)) => last_seen = Instant::now(),
                Some(Err(error)) => return Err(error.into()),
            },
            _ = heartbeat.tick() => {
                if last_seen.elapsed() > PEER_TIMEOUT { return Err(anyhow::Error::new(WebSocketError::ConnectionClosed).context("El PC remoto dejó de responder")); }
                timeout(WRITE_TIMEOUT, socket.send(Message::Ping(Vec::new().into()))).await??;
            }
        }
    }
}

async fn send(
    base: &str,
    source: Source,
    profile: Profile,
    microphone: &str,
    ready: Option<&AtomicU8>,
) -> Result<()> {
    let route = endpoint(Mode::Send(source));
    let url = peer_url(base, route, profile)?;
    let (mut socket, _) = timeout(Duration::from_secs(10), connect_async(&url))
        .await
        .context("El otro PC no respondió a tiempo")?
        .context("No se pudo conectar al otro PC")?;
    let mut capture = LocalCapture::open(source, profile, microphone).await?;
    if let Some(ready) = ready {
        ready.fetch_add(1, Ordering::AcqRel);
    }
    let mut heartbeat = interval(Duration::from_secs(10));
    let mut last_seen = Instant::now();
    loop {
        tokio::select! {
            data = capture.read() => {
                let data = data?;
                timeout(WRITE_TIMEOUT, socket.send(Message::Binary(data.into()))).await??;
            }
            message = socket.next() => match message {
                Some(Ok(Message::Close(_))) | None => return Err(WebSocketError::ConnectionClosed.into()),
                Some(Ok(_)) => last_seen = Instant::now(),
                Some(Err(error)) => return Err(error.into()),
            },
            _ = heartbeat.tick() => {
                if last_seen.elapsed() > PEER_TIMEOUT { return Err(anyhow::Error::new(WebSocketError::ConnectionClosed).context("El PC remoto dejó de responder")); }
                timeout(WRITE_TIMEOUT, socket.send(Message::Ping(Vec::new().into()))).await??;
            }
        }
    }
}

#[cfg(target_os = "linux")]
struct LocalCapture {
    _child: Child,
    stdout: ChildStdout,
    chunk: Vec<u8>,
}

#[cfg(target_os = "linux")]
impl LocalCapture {
    async fn open(source: Source, profile: Profile, microphone: &str) -> Result<Self> {
        let (capture, _, size) = profile.audio();
        let (device, channels, chunk) = match source {
            Source::Desktop => ("redmi_phone.monitor", 2, size),
            Source::Microphone if microphone.is_empty() => ("@DEFAULT_SOURCE@", 1, size / 2),
            Source::Microphone => (microphone, 1, size / 2),
        };
        let mut child = Command::new("parec")
            .args(["--raw", "--format=s16le", "--rate=48000"])
            .arg(format!("--device={device}"))
            .arg(format!("--channels={channels}"))
            .arg(format!("--latency-msec={capture}"))
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("No se pudo abrir la captura local")?;
        let stdout = child.stdout.take().context("No se abrió la captura")?;
        Ok(Self {
            _child: child,
            stdout,
            chunk: vec![0; chunk],
        })
    }

    async fn read(&mut self) -> Result<Vec<u8>> {
        self.stdout
            .read_exact(&mut self.chunk)
            .await
            .context("La captura local terminó")?;
        Ok(self.chunk.clone())
    }
}

#[cfg(windows)]
struct LocalCapture(crate::audio_windows::Capture);

#[cfg(windows)]
impl LocalCapture {
    async fn open(source: Source, _profile: Profile, microphone: &str) -> Result<Self> {
        Ok(Self(match source {
            Source::Desktop => crate::audio_windows::Capture::start(100)?,
            Source::Microphone => crate::audio_windows::Capture::start_microphone(microphone, 100)?,
        }))
    }

    async fn read(&mut self) -> Result<Vec<u8>> {
        self.0.recv().await.context("La captura local terminó")
    }
}

#[cfg(target_os = "linux")]
struct LocalPlayback {
    _child: Child,
    stdin: ChildStdin,
}

#[cfg(target_os = "linux")]
impl LocalPlayback {
    async fn open(output: &str, channels: usize, profile: Profile) -> Result<Self> {
        if output.is_empty() || output == crate::VIRTUAL {
            bail!("Selecciona una salida física en Ajustes antes de escuchar otro PC");
        }
        let (_, playback, _) = profile.audio();
        let mut child = Command::new("pacat")
            .args(["--playback", "--raw", "--format=s16le", "--rate=48000"])
            .arg(format!("--device={output}"))
            .arg(format!("--channels={channels}"))
            .arg(format!("--latency-msec={playback}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("No se pudo abrir el altavoz local")?;
        let stdin = child.stdin.take().context("No se abrió la salida")?;
        Ok(Self {
            _child: child,
            stdin,
        })
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        timeout(WRITE_TIMEOUT, self.stdin.write_all(bytes))
            .await
            .context("El altavoz local no responde")??;
        Ok(())
    }
}

#[cfg(windows)]
struct LocalPlayback {
    device: crate::audio_windows::Playback,
    channels: usize,
}

#[cfg(windows)]
impl LocalPlayback {
    async fn open(output: &str, channels: usize, _profile: Profile) -> Result<Self> {
        Ok(Self {
            device: if channels == 2 {
                crate::audio_windows::Playback::start_stereo(output)?
            } else {
                crate::audio_windows::Playback::start(output)?
            },
            channels,
        })
    }

    async fn write(&mut self, bytes: &[u8]) -> Result<()> {
        if self.channels == 2 {
            self.device.enqueue_stereo(bytes)
        } else {
            self.device.enqueue(bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_preserve_android_routes() {
        assert_eq!(endpoint(Mode::Receive(Source::Desktop)), "listen");
        assert_eq!(endpoint(Mode::Send(Source::Microphone)), "send");
        assert_eq!(endpoint(Mode::Receive(Source::Microphone)), "microphone");
        assert_eq!(endpoint(Mode::Send(Source::Desktop)), "send-stereo");
    }

    #[test]
    fn peer_url_requires_host_and_token() {
        assert_eq!(
            peer_url("ws://127.0.0.1:53317/secret", "listen", Profile::Balanced).unwrap(),
            "ws://127.0.0.1:53317/secret/listen?profile=balanced"
        );
        assert_eq!(
            peer_url(
                "http://127.0.0.1:53317/secret?profile=performance",
                "listen",
                Profile::Balanced
            )
            .unwrap(),
            "ws://127.0.0.1:53317/secret/listen?profile=balanced"
        );
        assert!(peer_url("ws://127.0.0.1:53317", "listen", Profile::Balanced).is_err());
        assert!(peer_url("ws://127.0.0.1:53317/a/b", "listen", Profile::Balanced).is_err());
        assert!(peer_url("ws://user@127.0.0.1/secret", "listen", Profile::Balanced).is_err());
        assert!(peer_url("redmiaudio://p2p/secret", "listen", Profile::Balanced).is_err());
    }

    #[test]
    fn reconnects_only_for_transport_failures() {
        assert!(retryable(&WebSocketError::ConnectionClosed.into()));
        assert!(retryable(
            &WebSocketError::Protocol(ProtocolError::ResetWithoutClosingHandshake).into()
        ));
        assert!(!retryable(&anyhow::anyhow!("Dispositivo de audio ausente")));
    }
}
