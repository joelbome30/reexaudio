//! HTTP/WebSocket compatibility with the native Android client.
#[cfg(target_os = "linux")]
use crate::audio::Routing;
use crate::{
    VERSION,
    config::{Profile, State, asset},
};
use anyhow::{Context, Result, bail};
use axum::{
    Router,
    body::Body,
    extract::{
        Path, Query, State as AppState, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
#[cfg(target_os = "linux")]
use std::process::Stdio;
#[cfg(all(windows, feature = "desktop"))]
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::{path::PathBuf, sync::Arc, time::Duration};
#[cfg(target_os = "linux")]
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use tokio::{
    sync::Semaphore,
    time::{Instant, interval, timeout},
};
use tokio_util::{io::ReaderStream, sync::CancellationToken, task::TaskTracker};

const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const PEER_TIMEOUT: Duration = Duration::from_secs(35);

#[cfg(all(windows, feature = "desktop"))]
static DESKTOP_SENDERS: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(windows, feature = "desktop"))]
static DESKTOP_PEAK: AtomicU16 = AtomicU16::new(0);

#[cfg(all(windows, feature = "desktop"))]
struct DesktopSender;

#[cfg(all(windows, feature = "desktop"))]
impl DesktopSender {
    fn new() -> Self {
        DESKTOP_SENDERS.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

#[cfg(all(windows, feature = "desktop"))]
impl Drop for DesktopSender {
    fn drop(&mut self) {
        DESKTOP_SENDERS.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(all(windows, feature = "desktop"))]
pub(crate) fn desktop_audio_level() -> (bool, f32) {
    let active = DESKTOP_SENDERS.load(Ordering::Relaxed) > 0;
    let peak = DESKTOP_PEAK.swap(0, Ordering::Relaxed);
    (
        active,
        if active {
            f32::from(peak) / 32_768.0
        } else {
            0.0
        },
    )
}
const MAX_MESSAGE: usize = 262_144;
#[derive(Clone)]
pub struct Server {
    pub state: State,
    pub apk: PathBuf,
    pub cancel: CancellationToken,
    pub tasks: TaskTracker,
    pub capture_program: PathBuf,
    pub playback_program: PathBuf,
    sessions: Arc<Semaphore>,
}
impl Server {
    pub fn new(state: State) -> Self {
        let installed = asset("app.apk");
        let apk = if installed.exists() {
            installed
        } else {
            asset("android/app/build/outputs/apk/debug/app-debug.apk")
        };
        Self {
            state,
            apk,
            capture_program: "parec".into(),
            playback_program: "pacat".into(),
            cancel: CancellationToken::new(),
            tasks: TaskTracker::new(),
            sessions: Arc::new(Semaphore::new(8)),
        }
    }
    pub fn router(&self) -> Router {
        Router::new()
            .route("/{token}", get(landing))
            .route("/{token}/{endpoint}", get(endpoint))
            .with_state(self.clone())
    }
}
#[derive(Deserialize)]
struct Params {
    profile: Option<String>,
}
async fn landing(AppState(server): AppState<Server>, Path(token): Path<String>) -> Response {
    if token != server.state.token {
        return StatusCode::NOT_FOUND.into_response();
    }
    let download = if server.apk.is_file() {
        format!(
            "<p><a href='/{token}/ReExAudio-{VERSION}.apk'>Descargar ReExAudio {VERSION}</a></p>"
        )
    } else {
        String::new()
    };
    ([(header::CACHE_CONTROL, "no-store")], Html(format!("<!doctype html><html lang='es'><meta name='viewport' content='width=device-width,initial-scale=1'><title>ReExAudio</title><style>body{{font:20px system-ui;max-width:35rem;margin:4rem auto;padding:1rem;background:#17191d;color:white}}a{{color:#b5ceaa}}</style><h1>ReExAudio</h1><p>Instala la app Android y escanea el QR del PC.</p>{download}</html>"))).into_response()
}
async fn endpoint(
    AppState(server): AppState<Server>,
    Path((token, endpoint)): Path<(String, String)>,
    Query(params): Query<Params>,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    if token != server.state.token {
        return StatusCode::NOT_FOUND.into_response();
    }
    if endpoint == "app.apk" || endpoint == format!("ReExAudio-{VERSION}.apk") {
        let Ok(file) = tokio::fs::File::open(&server.apk).await else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let Ok(meta) = file.metadata().await else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        return (
            [
                (
                    header::CONTENT_TYPE,
                    "application/vnd.android.package-archive".to_string(),
                ),
                (header::CONTENT_LENGTH, meta.len().to_string()),
                (header::CACHE_CONTROL, "no-store".into()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=ReExAudio-{VERSION}.apk"),
                ),
            ],
            Body::from_stream(ReaderStream::new(file)),
        )
            .into_response();
    }
    if !matches!(
        endpoint.as_str(),
        "listen" | "microphone" | "send" | "send-stereo"
    ) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(ws) = ws else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(permit) = server.sessions.clone().try_acquire_owned() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if server.cancel.is_cancelled() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let cfg = match server.state.config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("Configuración: {e:#}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let profile = params
        .profile
        .as_deref()
        .map(Profile::from_name)
        .unwrap_or(cfg.profile);
    if matches!(endpoint.as_str(), "send" | "send-stereo")
        && (cfg.reverse_sink.is_empty() || cfg.reverse_sink == crate::VIRTUAL)
    {
        return (
            StatusCode::CONFLICT,
            "Selecciona una salida física en el PC",
        )
            .into_response();
    }
    #[cfg(windows)]
    if endpoint == "listen" && !cfg.pc_audio {
        return (StatusCode::CONFLICT, "Activa Enviar sonido del PC").into_response();
    }
    let task = server.tasks.token();
    ws.max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| async move {
            // Keep upgraded sessions in the shutdown barrier as well as normal HTTP requests.
            #[cfg(target_os = "linux")]
            let result = stream(
                socket,
                &endpoint,
                profile,
                &cfg,
                server.cancel.clone(),
                if matches!(endpoint.as_str(), "listen" | "microphone") {
                    &server.capture_program
                } else {
                    &server.playback_program
                },
            )
            .await;
            #[cfg(windows)]
            let result =
                stream_windows(socket, &endpoint, profile, &cfg, server.cancel.clone()).await;
            if let Err(e) = result {
                eprintln!("Sesión {endpoint}: {e:#}");
            }
            drop(task);
            drop(permit);
        })
}
#[cfg(target_os = "linux")]
async fn stream(
    mut socket: WebSocket,
    direction: &str,
    profile: Profile,
    cfg: &crate::config::Config,
    cancel: CancellationToken,
    program: &std::path::Path,
) -> Result<()> {
    let (capture, playback, chunk_size) = profile.audio();
    let listening = matches!(direction, "listen" | "microphone");
    let channels = if matches!(direction, "listen" | "send-stereo") {
        2
    } else {
        1
    };
    let mut cmd = Command::new(program);
    cmd.args(["--format=s16le", "--rate=48000", "--raw"]);
    if listening {
        let source = match direction {
            "microphone" if cfg.microphone.is_empty() => "@DEFAULT_SOURCE@",
            "microphone" => &cfg.microphone,
            _ => "redmi_phone.monitor",
        };
        cmd.args([
            &format!("--device={source}"),
            &format!("--channels={channels}"),
            &format!("--latency-msec={capture}"),
        ])
        .stdout(Stdio::piped())
        .stdin(Stdio::null());
    } else {
        cmd.args([
            "--playback",
            &format!("--device={}", cfg.reverse_sink),
            &format!("--channels={channels}"),
            &format!("--latency-msec={playback}"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null());
    }
    let mut child = cmd
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .context("No se pudo abrir el audio")?;
    let mut input = child.stdin.take();
    let mut output = child.stdout.take();
    let mut buffer = vec![
        0;
        if direction == "microphone" {
            chunk_size / 2
        } else {
            chunk_size
        }
    ];
    let mut filled = 0;
    let mut heartbeat = interval(Duration::from_secs(10));
    let mut last_seen = Instant::now();
    let result = async {
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => break,
                status = child.wait() => { bail!("El proceso de audio terminó: {}", status?); }
                message = socket.next() => {
                    match message {
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(Message::Ping(_))) => {
                            last_seen = Instant::now();
                            timeout(WRITE_TIMEOUT, socket.flush()).await??;
                        }
                        Some(Ok(Message::Pong(_))) => last_seen = Instant::now(),
                        Some(Ok(Message::Binary(data))) if !listening => {
                            if data.len() % (channels * 2) != 0 { bail!("PCM s16le incompleto"); }
                            last_seen = Instant::now();
                            timeout(WRITE_TIMEOUT, input.as_mut().unwrap().write_all(&data)).await
                                .context("La salida de audio no responde")??;
                        }
                        Some(Ok(_)) => {},
                        Some(Err(e)) => return Err(e.into()),
                    }
                }
                count = async { output.as_mut().unwrap().read(&mut buffer[filled..]).await }, if listening => {
                    let count = count?;
                    if count == 0 { bail!("La captura de audio terminó"); }
                    filled += count;
                    if filled == buffer.len() {
                        timeout(WRITE_TIMEOUT, socket.send(Message::Binary(buffer.clone().into()))).await
                            .context("El celular no recibe audio a tiempo")??;
                        filled = 0;
                    }
                }
                _ = heartbeat.tick() => {
                    if last_seen.elapsed() > PEER_TIMEOUT { bail!("El celular dejó de responder"); }
                    timeout(WRITE_TIMEOUT, socket.send(Message::Ping(Vec::new().into()))).await??;
                }
            }
        }
        Ok(())
    }.await;
    // Every exit path releases the audio process, including stalled sockets and shutdown.
    let _ = child.kill().await;
    let _ = child.wait().await;
    let _ = timeout(Duration::from_millis(300), socket.close()).await;
    result
}
#[cfg(target_os = "linux")]
pub async fn run() -> Result<()> {
    let state = State::load()?;
    let server = Server::new(state.clone());
    let address = std::env::var("REEXAUDIO_LISTEN").unwrap_or_else(|_| "0.0.0.0:53317".into());
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .context("El puerto del servidor está ocupado o no está disponible")?;
    let bound = listener.local_addr()?;
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let routing = Routing::start(&state).await?;
    let cancel = server.cancel.clone();
    let stopped = cancel.clone();
    let app = server.router();
    let mut http = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(stopped.cancelled_owned())
            .await
    });
    let result = async {
        crate::system::notify_ready()?;
        eprintln!("ReExAudio {VERSION}: servidor listo en {bound}");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = terminate.recv() => {},
            result = &mut http => { result??; }
        }
        Ok::<_, anyhow::Error>(())
    }
    .await;
    cancel.cancel();
    // A slow APK download must not prevent restoration of the PC audio route.
    if !http.is_finished() && timeout(Duration::from_secs(3), &mut http).await.is_err() {
        http.abort();
        let _ = http.await;
    }
    server.tasks.close();
    server.tasks.wait().await;
    let restored = routing.restore(&state).await;
    result?;
    restored
}

#[cfg(windows)]
async fn stream_windows(
    mut socket: WebSocket,
    direction: &str,
    profile: Profile,
    cfg: &crate::config::Config,
    cancel: CancellationToken,
) -> Result<()> {
    let listening = matches!(direction, "listen" | "microphone");
    let mut capture = if listening {
        Some(if direction == "microphone" {
            crate::audio_windows::Capture::start_microphone(&cfg.microphone, cfg.volume)?
        } else {
            crate::audio_windows::Capture::start(cfg.volume)?
        })
    } else {
        None
    };
    #[cfg(feature = "desktop")]
    let _desktop_sender = (direction == "listen").then(DesktopSender::new);
    let playback = if listening {
        None
    } else {
        Some(if direction == "send-stereo" {
            crate::audio_windows::Playback::start_stereo(&cfg.reverse_sink)?
        } else {
            crate::audio_windows::Playback::start(&cfg.reverse_sink)?
        })
    };
    let (_, _, base_chunk_size) = profile.audio();
    let chunk_size = if direction == "microphone" {
        base_chunk_size / 2
    } else {
        base_chunk_size
    };
    let mut pending = Vec::with_capacity(chunk_size * 2);
    let mut heartbeat = interval(Duration::from_secs(10));
    let mut last_seen = Instant::now();
    let result = async {
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => break,
                message = socket.next() => {
                    match message {
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(Message::Ping(_))) => {
                            last_seen = Instant::now();
                            timeout(WRITE_TIMEOUT, socket.flush()).await??;
                        }
                        Some(Ok(Message::Pong(_))) => last_seen = Instant::now(),
                        Some(Ok(Message::Binary(data))) if !listening => {
                            last_seen = Instant::now();
                            if direction == "send-stereo" {
                                playback.as_ref().unwrap().enqueue_stereo(&data)?;
                            } else {
                                playback.as_ref().unwrap().enqueue(&data)?;
                            }
                        }
                        Some(Ok(_)) => {},
                        Some(Err(e)) => return Err(e.into()),
                    }
                }
                data = async { capture.as_mut().unwrap().recv().await }, if listening => {
                    let data = data.context("La captura de audio terminó")?;
                    pending.extend_from_slice(&data);
                    while pending.len() >= chunk_size {
                        let chunk: Vec<u8> = pending.drain(..chunk_size).collect();
                        #[cfg(feature = "desktop")]
                        let peak = (direction == "listen").then(|| {
                            chunk.as_chunks::<2>().0.iter().map(|sample| i16::from_le_bytes(*sample).unsigned_abs()).max().unwrap_or(0)
                        });
                        timeout(WRITE_TIMEOUT, socket.send(Message::Binary(chunk.into()))).await
                            .context("El celular no recibe audio a tiempo")??;
                        #[cfg(feature = "desktop")]
                        if let Some(peak) = peak {
                            DESKTOP_PEAK.fetch_max(peak, Ordering::Relaxed);
                        }
                    }
                }
                _ = heartbeat.tick() => {
                    if last_seen.elapsed() > PEER_TIMEOUT { bail!("El celular dejó de responder"); }
                    timeout(WRITE_TIMEOUT, socket.send(Message::Ping(Vec::new().into()))).await??;
                }
            }
        }
        Ok(())
    }
    .await;
    let _ = timeout(Duration::from_millis(300), socket.close()).await;
    result
}

#[cfg(windows)]
pub struct WindowsServerHandle {
    cancel: CancellationToken,
    task: tokio::task::JoinHandle<Result<()>>,
}

#[cfg(windows)]
impl WindowsServerHandle {
    pub fn is_finished(&self) -> bool {
        self.task.is_finished()
    }

    pub async fn stop(self) -> Result<()> {
        self.cancel.cancel();
        self.task.await??;
        Ok(())
    }
}

#[cfg(windows)]
pub async fn start_windows(state: State) -> Result<WindowsServerHandle> {
    let server = Server::new(state);
    let address = std::env::var("REEXAUDIO_LISTEN").unwrap_or_else(|_| "0.0.0.0:53317".into());
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .context("El puerto del servidor está ocupado o no está disponible")?;
    let cancel = server.cancel.clone();
    let task = tokio::spawn(async move {
        let stopped = server.cancel.clone();
        axum::serve(listener, server.router())
            .with_graceful_shutdown(stopped.cancelled_owned())
            .await?;
        server.tasks.close();
        server.tasks.wait().await;
        Ok(())
    });
    Ok(WindowsServerHandle { cancel, task })
}

#[cfg(windows)]
pub async fn run() -> Result<()> {
    let state = State::load()?;
    let server = start_windows(state).await?;
    eprintln!("ReExAudio {VERSION}: servidor listo en el puerto 53317");
    tokio::signal::ctrl_c().await?;
    server.stop().await
}
