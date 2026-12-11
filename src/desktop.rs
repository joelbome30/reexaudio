//! All I/O runs on one worker. Only event-loop callbacks touch Slint models.
#[cfg(target_os = "linux")]
use crate::{SERVICE, VIRTUAL, audio, p2p::WifiDirect, system};
use crate::{
    VERSION,
    config::{Config, Profile, State},
    peer::{self, Mode, Source},
};
#[cfg(windows)]
use crate::{audio_windows, p2p_windows, server};
use anyhow::{Context, Result};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
slint::include_modules!();

enum Action {
    Quit,
    Refresh,
    Devices,
    Pairing,
    Save(Config),
    TutorialFinished,
    SearchP2p,
    ConnectP2p(usize),
    Toggle,
    PeerToggle(String, Mode),
}

struct PeerHandle {
    cancel: CancellationToken,
    thread: std::thread::JoinHandle<Result<()>>,
    ready: Arc<AtomicU8>,
    mode: Mode,
}

impl PeerHandle {
    fn start(link: String, mode: Mode, profile: Profile) -> Result<Self> {
        let base = peer::normalize_link(&link)?;
        peer::peer_url(&base, peer::endpoint(mode), profile)?;
        let cancel = CancellationToken::new();
        let stopped = cancel.clone();
        let ready = Arc::new(AtomicU8::new(0));
        let thread_ready = ready.clone();
        let thread = std::thread::Builder::new()
            .name("reexaudio-peer".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(peer::run_reconnecting_with_status(
                    &base,
                    mode,
                    profile,
                    &stopped,
                    Some(thread_ready.as_ref()),
                ))
            })?;
        Ok(Self {
            cancel,
            thread,
            ready,
            mode,
        })
    }

    fn status(&self) -> &'static str {
        let channels = self.ready.load(Ordering::Acquire);
        if channels == if self.mode == Mode::Duplex { 2 } else { 1 } {
            "PC remoto conectado · audio activo"
        } else if channels > 0 {
            "PC remoto conectado · preparando segundo flujo"
        } else {
            "Conectando con el PC remoto…"
        }
    }

    fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    fn finish(self) -> Result<()> {
        self.thread
            .join()
            .map_err(|_| anyhow::anyhow!("El cliente PC a PC terminó inesperadamente"))?
    }

    fn stop(self) -> Result<()> {
        self.cancel.cancel();
        self.finish()
    }
}
fn items(values: Vec<String>) -> ModelRc<MenuItem> {
    ModelRc::new(VecModel::from(
        values
            .into_iter()
            .map(|text| MenuItem {
                text: text.into(),
                enabled: true,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    ))
}
fn apply_theme(ui: &AppWindow) {
    let palette = ui.global::<MaterialPalette>();
    let mut schemes = palette.get_schemes();
    let colors = match ui.get_accent() {
        1 => [0xa8d5a2, 0x12380f, 0x2b5127, 0xc3efbc, 0x416b39, 0xffffff],
        2 => [0xd2bcff, 0x381e72, 0x4f378b, 0xeaddff, 0x6750a4, 0xffffff],
        _ => [0xadc6ff, 0x002e69, 0x284777, 0xd8e2ff, 0x445e91, 0xffffff],
    };
    let color =
        |rgb: u32| slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    schemes.dark.primary = color(colors[0]);
    schemes.dark.onPrimary = color(colors[1]);
    schemes.dark.primaryContainer = color(colors[2]);
    schemes.dark.onPrimaryContainer = color(colors[3]);
    schemes.light.primary = color(colors[4]);
    schemes.light.onPrimary = color(colors[5]);
    schemes.light.primaryContainer = color(colors[3]);
    schemes.light.onPrimaryContainer = color(colors[1]);
    palette.set_schemes(schemes);
}
fn settings(ui: &AppWindow, original: &Config) -> Config {
    use slint::Model;
    let mut cfg = original.clone();
    cfg.dark = ui.get_dark();
    cfg.accent = ui.get_accent() as u8;
    cfg.pc_audio = ui.get_pc_audio();
    cfg.volume = ui.get_volume().round().clamp(0., 150.) as u16;
    cfg.profile = match ui.get_profile() {
        0 => Profile::Performance,
        2 => Profile::Quality,
        _ => Profile::Balanced,
    };
    cfg.connection = if ui.get_direct() { "direct" } else { "local" }.into();
    cfg.reverse_sink = ui
        .get_outputs()
        .row_data(ui.get_output_index() as usize)
        .map(|item| item.text.to_string())
        .unwrap_or_default();
    cfg.microphone = if ui.get_microphone_index() > 0 {
        ui.get_microphones()
            .row_data(ui.get_microphone_index() as usize)
            .map(|item| item.text.to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };
    cfg
}

fn show_microphones(ui: &AppWindow, names: Vec<String>, selected: &str) {
    let index = names
        .iter()
        .position(|name| name == selected)
        .map_or(0, |index| index as i32 + 1);
    let mut labels = vec!["Predeterminado del sistema".into()];
    labels.extend(names);
    ui.set_microphones(items(labels));
    ui.set_microphone_index(index);
}

fn send(ui: &AppWindow, sender: &mpsc::Sender<Action>, action: Action) {
    match sender.try_send(action) {
        Ok(()) => {
            ui.set_busy(true);
            ui.set_has_error(false);
            ui.set_feedback("Aplicando…".into());
        }
        Err(_) => {
            ui.set_has_error(true);
            ui.set_feedback("Hay una operación pendiente. Inténtalo de nuevo.".into());
        }
    }
}

fn local_network_address() -> Result<std::net::IpAddr> {
    // Multicast stays on the local link and also works on an offline LAN.
    // Some VPNs do not have a multicast route; use the usual route as a fallback.
    for destination in ["224.0.0.1:9", "1.1.1.1:80"] {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        if socket.connect(destination).is_ok() {
            let address = socket.local_addr()?.ip();
            if !address.is_unspecified() && !address.is_loopback() {
                return Ok(address);
            }
        }
    }
    anyhow::bail!("No hay una dirección de red local disponible")
}
pub fn run() -> Result<()> {
    let (state, cfg) = match State::load().and_then(|state| {
        let cfg = state.config()?;
        Ok((state, cfg))
    }) {
        Ok(loaded) => loaded,
        Err(error) => {
            let ui = AppWindow::new()?;
            ui.set_service_status("No se pudo abrir la configuración".into());
            ui.set_feedback(format!("{error:#}").into());
            ui.set_has_error(true);
            ui.set_version(VERSION.into());
            ui.run()?;
            return Ok(());
        }
    };
    let ui = AppWindow::new()?;
    ui.set_version(VERSION.into());
    let tutorial_seen = cfg
        .extra
        .get("tutorial_seen")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    ui.set_show_tutorial(!tutorial_seen);
    ui.set_dark(cfg.dark);
    ui.set_accent(cfg.accent as i32);
    ui.set_direct(cfg.connection == "direct");
    ui.set_windows_desktop(cfg!(windows));
    ui.set_pc_audio(cfg.pc_audio);
    ui.set_volume(cfg.volume as f32);
    ui.set_profile(match cfg.profile {
        Profile::Performance => 0,
        Profile::Balanced => 1,
        Profile::Quality => 2,
    });
    apply_theme(&ui);
    let (sender, receiver) = mpsc::channel(16);
    let weak = ui.as_weak();
    let worker = std::thread::Builder::new()
        .name("reexaudio-control".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime");
            runtime.block_on(worker(state, receiver, weak));
        })?;
    macro_rules! action {
        ($register:ident, $action:expr) => {{
            let weak = ui.as_weak();
            let tx = sender.clone();
            ui.$register(move || {
                if let Some(ui) = weak.upgrade() {
                    send(&ui, &tx, $action);
                }
            });
        }};
    }
    let volume_timer = std::rc::Rc::new(slint::Timer::default());
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        let cfg = cfg.clone();
        let timer = volume_timer.clone();
        ui.on_volume_changed(move || {
            if weak.upgrade().is_none_or(|ui| ui.get_busy()) {
                return;
            }
            let weak = weak.clone();
            let tx = tx.clone();
            let cfg = cfg.clone();
            timer.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(200),
                move || {
                    if let Some(ui) = weak.upgrade() {
                        send(&ui, &tx, Action::Save(settings(&ui, &cfg)));
                    }
                },
            );
        });
    }
    action!(on_refresh_pairing, Action::Pairing);
    action!(on_search_p2p, Action::SearchP2p);
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        ui.on_connect_p2p(move || {
            if let Some(ui) = weak.upgrade() {
                send(
                    &ui,
                    &tx,
                    Action::ConnectP2p(ui.get_p2p_peer_index() as usize),
                );
            }
        });
    }
    action!(on_refresh_devices, Action::Devices);
    action!(on_toggle, Action::Toggle);
    action!(on_tutorial_finished, Action::TutorialFinished);
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        ui.on_peer_toggle(move || {
            if let Some(ui) = weak.upgrade() {
                let mode = match ui.get_peer_mode() {
                    0 => Mode::Receive(Source::Desktop),
                    1 => Mode::Receive(Source::Microphone),
                    2 => Mode::Send(Source::Desktop),
                    3 => Mode::Send(Source::Microphone),
                    _ => Mode::Duplex,
                };
                send(
                    &ui,
                    &tx,
                    Action::PeerToggle(ui.get_peer_link().to_string(), mode),
                );
            }
        });
    }
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        let cfg = cfg.clone();
        ui.on_settings_changed(move || {
            if let Some(ui) = weak.upgrade() {
                send(&ui, &tx, Action::Save(settings(&ui, &cfg)));
            }
        });
    }
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        ui.on_appearance_changed(move || {
            if let Some(ui) = weak.upgrade() {
                apply_theme(&ui);
                send(&ui, &tx, Action::Save(settings(&ui, &cfg)));
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_copy_link(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_feedback("Enlace de emparejamiento copiado".into());
                ui.set_has_error(false);
            }
        });
    }
    let timer = slint::Timer::default();
    {
        let weak = ui.as_weak();
        let tx = sender.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(3),
            move || {
                if weak.upgrade().is_some_and(|ui| !ui.get_busy()) {
                    let _ = tx.try_send(Action::Refresh);
                }
            },
        );
    }
    sender.try_send(Action::Devices)?;
    #[cfg(windows)]
    sender.try_send(Action::Toggle)?;
    sender.try_send(Action::Pairing)?;
    let result = ui.run();
    drop(timer);
    drop(volume_timer);
    // Finish an in-flight operation before dropping its runtime/process handles.
    // The window is already closed; the independent audio service keeps running.
    let _ = sender.blocking_send(Action::Quit);
    worker
        .join()
        .map_err(|_| anyhow::anyhow!("El controlador de escritorio terminó inesperadamente"))?;
    result?;
    Ok(())
}
#[cfg(target_os = "linux")]
async fn worker(state: State, mut receiver: mpsc::Receiver<Action>, ui: slint::Weak<AppWindow>) {
    // A package manager may have installed the user unit during this login session.
    let _ = system::command("systemctl", &["--user", "daemon-reload"]).await;
    let mut p2p_peers: Vec<(String, String)> = Vec::new();
    let mut peer_running: Option<PeerHandle> = None;
    let mut peer_status = "Sin conexión PC a PC".to_string();
    while let Some(action) = receiver.recv().await {
        if matches!(action, Action::Quit) {
            break;
        }
        if peer_running.as_ref().is_some_and(PeerHandle::is_finished)
            && let Some(handle) = peer_running.take()
        {
            peer_status = match handle.finish() {
                Ok(()) => "PC remoto desconectado".into(),
                Err(error) => format!("Conexión PC terminada: {error:#}"),
            };
        }
        let polling = matches!(action, Action::Refresh);
        let connecting = matches!(action, Action::ConnectP2p(_));
        if !polling {
            let _ = ui.upgrade_in_event_loop(|ui| ui.set_busy(true));
        }
        let result = async {
            match action {
                Action::Quit => unreachable!(),
                Action::Refresh => refresh(&ui).await?,
                Action::Devices => {
                    let microphones = system::microphones().await?;
                    let outputs: Vec<String> = system::sinks()
                        .await?
                        .into_iter()
                        .map(|(_, name)| name)
                        .filter(|name| name != VIRTUAL)
                        .collect();
                    let mut cfg = state.config()?;
                    let index = outputs
                        .iter()
                        .position(|name| name == &cfg.reverse_sink)
                        .unwrap_or(0);
                    cfg.reverse_sink = outputs.get(index).cloned().unwrap_or_default();
                    state.save(&cfg)?;
                    let selected = if outputs.is_empty() { -1 } else { index as i32 };
                    ui.upgrade_in_event_loop(move |ui| {
                        ui.set_outputs(items(outputs));
                        ui.set_output_index(selected);
                        show_microphones(&ui, microphones, &cfg.microphone);
                    })?;
                    refresh(&ui).await?;
                }
                Action::Pairing => pairing(&state, &ui).await?,
                Action::Save(cfg) => {
                    let previous = state.config()?;
                    let mut cfg = cfg;
                    if let Some(seen) = previous.extra.get("tutorial_seen") {
                        cfg.extra.insert("tutorial_seen".into(), seen.clone());
                    }
                    let changed =
                        previous.connection != cfg.connection || previous.profile != cfg.profile;
                    state.save(&cfg)?;
                    if cfg.volume != previous.volume
                        && system::sinks().await?.iter().any(|(_, n)| n == VIRTUAL)
                    {
                        audio::set_volume(cfg.volume).await?;
                    }
                    if changed {
                        pairing(&state, &ui).await?;
                    }
                }
                Action::TutorialFinished => {
                    let mut cfg = state.config()?;
                    cfg.extra.insert("tutorial_seen".into(), true.into());
                    state.save(&cfg)?;
                }
                Action::SearchP2p => {
                    p2p_peers = WifiDirect::default().discover().await?;
                    let labels = p2p_peers
                        .iter()
                        .map(|(name, address)| format!("{name} · {address}"))
                        .collect();
                    let count = p2p_peers.len();
                    ui.upgrade_in_event_loop(move |ui| {
                        ui.set_p2p_peers(items(labels));
                        ui.set_p2p_peer_index(0);
                        ui.set_pairing_note(
                            if count == 0 {
                                "No se encontró el celular. Reintenta P2P en Android y busca de nuevo."
                            } else {
                                "Elige tu teléfono y pulsa Conectar celular."
                            }
                            .into(),
                        );
                    })?;
                }
                Action::ConnectP2p(index) => {
                    let (name, address) = p2p_peers
                        .get(index)
                        .context("Busca el celular de nuevo antes de conectar")?;
                    let name = name.clone();
                    let address = address.clone();
                    return_auto_status(&ui, &format!("Conectando con {name}…")).await?;
                    WifiDirect::default().connect(&address, &state.token).await?;
                    system::command("systemctl", &["--user", "start", SERVICE]).await?;
                    refresh(&ui).await?;
                    return_auto_status(
                        &ui,
                        "Celular conectado. Ya puedes iniciar el audio desde Android.",
                    )
                    .await?;
                }
                Action::Toggle => {
                    let active = system::service_state().await?;
                    system::command(
                        "systemctl",
                        &[
                            "--user",
                            if active == "active" { "stop" } else { "start" },
                            SERVICE,
                        ],
                    )
                    .await?;
                    refresh(&ui).await?;
                }
                Action::PeerToggle(link, mode) => {
                    if let Some(handle) = peer_running.take() {
                        handle.stop()?;
                        peer_status = "PC remoto desconectado".into();
                    } else {
                        let profile = state.config()?.profile;
                        peer_running = Some(PeerHandle::start(link, mode, profile)?);
                        peer_status = "Sesión PC en curso · esperando audio".into();
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if let Some(handle) = &peer_running {
            peer_status = handle.status().into();
        }
        let peer_active = peer_running.is_some();
        let status = peer_status.clone();
        let _ = ui.upgrade_in_event_loop(move |ui| {
            ui.set_peer_active(peer_active);
            ui.set_peer_status(status.into());
        });
        if !polling || result.is_err() {
            let error = result.err().map(|e| format!("{e:#}"));
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.set_busy(false);
                ui.set_has_error(error.is_some());
                if let Some(error) = error {
                    ui.set_feedback(error.into());
                    if connecting {
                        ui.set_pairing_note("No se completó la conexión P2P. Reintenta desde Android y vuelve a buscar.".into());
                    }
                } else if !polling {
                    ui.set_feedback("Listo. Elige escuchar o enviar audio desde Android.".into());
                }
            });
        }
    }
    if let Some(handle) = peer_running {
        let _ = handle.stop();
    }
}
#[cfg(windows)]
async fn worker(state: State, mut receiver: mpsc::Receiver<Action>, ui: slint::Weak<AppWindow>) {
    let winrt = p2p_windows::WinRt::initialize();
    let mut wifi_peers = Vec::new();
    let mut wifi_link: Option<p2p_windows::Link> = None;
    let mut running: Option<server::WindowsServerHandle> = None;
    let mut peer_running: Option<PeerHandle> = None;
    let mut peer_status = "Sin conexión PC a PC".to_string();
    while let Some(action) = receiver.recv().await {
        if matches!(action, Action::Quit) {
            break;
        }
        if peer_running.as_ref().is_some_and(PeerHandle::is_finished)
            && let Some(handle) = peer_running.take()
        {
            peer_status = match handle.finish() {
                Ok(()) => "PC remoto desconectado".into(),
                Err(error) => format!("Conexión PC terminada: {error:#}"),
            };
        }
        if wifi_link.as_ref().is_some_and(|link| !link.connected()) {
            wifi_link = None;
            let _ = return_auto_status(
                &ui,
                "Wi-Fi Direct desconectado. Vuelve a enlazar el celular.",
            )
            .await;
        }
        let polling = matches!(action, Action::Refresh);
        let pairing_action = matches!(action, Action::SearchP2p | Action::ConnectP2p(_));
        if running.as_ref().is_some_and(|handle| handle.is_finished())
            && let Some(handle) = running.take()
            && let Err(error) = handle.stop().await
        {
            let message = format!("El servidor se detuvo: {error:#}");
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.set_has_error(true);
                ui.set_feedback(message.into());
            });
        }
        let result = async {
            match action {
                Action::Quit => unreachable!(),
                Action::Refresh => {}
                Action::Devices => {
                    let microphones = audio_windows::microphones()?;
                    let outputs = audio_windows::outputs()?;
                    let mut cfg = state.config()?;
                    let index = outputs
                        .iter()
                        .position(|name| name == &cfg.reverse_sink)
                        .or_else(|| {
                            let default = audio_windows::default_output()?;
                            outputs.iter().position(|name| name == &default)
                        })
                        .unwrap_or(0);
                    cfg.reverse_sink = outputs.get(index).cloned().unwrap_or_default();
                    state.save(&cfg)?;
                    let selected = if outputs.is_empty() { -1 } else { index as i32 };
                    ui.upgrade_in_event_loop(move |ui| {
                        ui.set_outputs(items(outputs));
                        ui.set_output_index(selected);
                        show_microphones(&ui, microphones, &cfg.microphone);
                    })?;
                }
                Action::Pairing => pairing(&state, &ui).await?,
                Action::Save(mut cfg) => {
                    let previous = state.config()?;
                    if let Some(seen) = previous.extra.get("tutorial_seen") {
                        cfg.extra.insert("tutorial_seen".into(), seen.clone());
                    }
                    if previous.connection != cfg.connection {
                        wifi_link = None;
                        wifi_peers.clear();
                        ui.upgrade_in_event_loop(|ui| ui.set_p2p_peers(items(Vec::new())))?;
                    }
                    let changed =
                        previous.connection != cfg.connection || previous.profile != cfg.profile;
                    state.save(&cfg)?;
                    audio_windows::set_volume(cfg.volume);
                    if changed {
                        pairing(&state, &ui).await?;
                    }
                }
                Action::TutorialFinished => {
                    let mut cfg = state.config()?;
                    cfg.extra.insert("tutorial_seen".into(), true.into());
                    state.save(&cfg)?;
                }
                Action::SearchP2p => {
                    winrt
                        .as_ref()
                        .map_err(|error| anyhow::anyhow!("{error:#}"))?;
                    wifi_peers.clear();
                    ui.upgrade_in_event_loop(|ui| ui.set_p2p_peers(items(Vec::new())))?;
                    return_auto_status(&ui, "Buscando celulares por Wi-Fi Direct…").await?;
                    wifi_peers = p2p_windows::discover().await?;
                    let labels = wifi_peers
                        .iter()
                        .map(|peer| peer.Name().map(|name| name.to_string()))
                        .collect::<windows::core::Result<Vec<_>>>()?;
                    ui.upgrade_in_event_loop(move |ui| {
                        ui.set_pairing_note(
                            if labels.is_empty() {
                                "No se encontró el celular. Reintenta en Android y busca de nuevo."
                            } else {
                                "Elige tu teléfono y pulsa Conectar celular."
                            }
                            .into(),
                        );
                        ui.set_p2p_peers(items(labels));
                        ui.set_p2p_peer_index(0);
                    })?;
                }
                Action::ConnectP2p(index) => {
                    let phone = wifi_peers
                        .get(index)
                        .context("Busca el celular antes de conectar")?;
                    wifi_link = None;
                    return_auto_status(&ui, "Acepta la solicitud de conexión si aparece.").await?;
                    if running.is_none() {
                        running = Some(server::start_windows(state.clone()).await?);
                    }
                    let link = p2p_windows::connect(phone, &state.token).await?;
                    wifi_link = Some(link);
                    return_auto_status(&ui, "Celular conectado. Inicia el audio desde Android.")
                        .await?;
                }
                Action::Toggle => {
                    if let Some(handle) = running.take() {
                        handle.stop().await?;
                    } else {
                        running = Some(server::start_windows(state.clone()).await?);
                    }
                }
                Action::PeerToggle(link, mode) => {
                    if let Some(handle) = peer_running.take() {
                        handle.stop()?;
                        peer_status = "PC remoto desconectado".into();
                    } else {
                        let profile = state.config()?.profile;
                        peer_running = Some(PeerHandle::start(link, mode, profile)?);
                        peer_status = "Sesión PC en curso · esperando audio".into();
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if let Some(handle) = &peer_running {
            peer_status = handle.status().into();
        }
        let active = running.is_some();
        let peer_active = peer_running.is_some();
        let status = peer_status.clone();
        let error = result.err().map(|error| format!("{error:#}"));
        let _ = ui.upgrade_in_event_loop(move |ui| {
            ui.set_active(active);
            ui.set_peer_active(peer_active);
            ui.set_peer_status(status.into());
            ui.set_service_status(
                if active {
                    "Servidor activo · Listo para Android"
                } else {
                    "Audio detenido"
                }
                .into(),
            );
            if !polling || error.is_some() {
                ui.set_busy(false);
                ui.set_has_error(error.is_some());
                if pairing_action && let Some(message) = &error {
                    ui.set_pairing_note(message.as_str().into());
                }
                ui.set_feedback(
                    error
                        .unwrap_or_else(|| {
                            "Listo. Elige escuchar o enviar audio desde Android.".into()
                        })
                        .into(),
                );
            }
        });
    }
    if let Some(handle) = running {
        let _ = handle.stop().await;
    }
    if let Some(handle) = peer_running {
        let _ = handle.stop();
    }
}

async fn return_auto_status(ui: &slint::Weak<AppWindow>, message: &str) -> Result<()> {
    let message = message.to_string();
    ui.upgrade_in_event_loop(move |ui| ui.set_pairing_note(message.into()))?;
    Ok(())
}
#[cfg(target_os = "linux")]
async fn refresh(ui: &slint::Weak<AppWindow>) -> Result<()> {
    let state = system::service_state().await?;
    let active = state == "active";
    let message = match state.as_str() {
        "active" => "Servidor activo · Listo para Android",
        "activating" => "Preparando el audio…",
        "deactivating" => "Restaurando la salida de audio…",
        "failed" => "El servicio falló · Consulta journalctl --user -u redmi-audio",
        _ => "Audio detenido",
    };
    ui.upgrade_in_event_loop(move |ui| {
        ui.set_active(active);
        ui.set_service_status(message.into());
    })?;
    Ok(())
}
async fn pairing(state: &State, ui: &slint::Weak<AppWindow>) -> Result<()> {
    ui.upgrade_in_event_loop(|ui| {
        ui.set_qr_ready(false);
        ui.set_pairing_link(SharedString::default());
        ui.set_pairing_note("Preparando el QR…".into());
    })?;
    let result = async {
        let cfg = state.config()?;
        #[cfg(target_os = "linux")]
        let (base, note) = if cfg.connection == "direct" {
            let peer = WifiDirect::default().address().await?;
            (
                format!(
                    "redmiaudio://p2p/{}?profile={}&peer={peer}",
                    state.token,
                    cfg.profile.name()
                ),
                "Escanea este QR en Android, pulsa Buscar celular y elige tu teléfono.".to_string(),
            )
        } else {
            let address = local_network_address()?;
            (
                format!(
                    "http://{address}:53317/{}?profile={}",
                    state.token,
                    cfg.profile.name()
                ),
                format!("Red local: {address} · Inicia el audio para conectar."),
            )
        };
        #[cfg(windows)]
        let (base, note) = if cfg.connection == "direct" {
            (
                format!(
                    "redmiaudio://p2p/{}?profile={}",
                    state.token,
                    cfg.profile.name()
                ),
                "Escanea el QR desde ReExAudio en Android y espera a que el teléfono te pida buscarlo desde Windows.".to_string(),
            )
        } else {
            let address = local_network_address()?;
            (
                format!(
                    "http://{address}:53317/{}?profile={}",
                    state.token,
                    cfg.profile.name()
                ),
                format!("Red local: {address} · Inicia el audio para conectar."),
            )
        };
        let qr = qrcode::QrCode::new(base.as_bytes())?;
        let modules = qr.width() + 8;
        let scale = 256 / modules;
        let size = modules * scale;
        let mut pixels = vec![255u8; size * size * 3];
        for y in 0..qr.width() {
            for x in 0..qr.width() {
                if qr[(x, y)] == qrcode::Color::Dark {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let offset = (((y + 4) * scale + dy) * size + (x + 4) * scale + dx) * 3;
                            pixels[offset..offset + 3].fill(0);
                        }
                    }
                }
            }
        }
        ui.upgrade_in_event_loop(move |ui| {
            let buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
                &pixels,
                size as u32,
                size as u32,
            );
            ui.set_qr(slint::Image::from_rgb8(buffer));
            ui.set_pairing_link(base.into());
            ui.set_pairing_note(note.into());
            ui.set_qr_ready(true);
        })?;
        Ok::<_, anyhow::Error>(())
    }
    .await;
    if let Err(ref e) = result {
        let message = format!("{e:#}");
        let _ = ui.upgrade_in_event_loop(move |ui| ui.set_pairing_note(message.into()));
    }
    result
}
