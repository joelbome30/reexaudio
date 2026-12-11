//! Silence local speakers only where Windows exposes a pre-volume loopback tap.
use anyhow::{Context, Result};
use std::{
    ptr,
    sync::{Mutex, OnceLock, mpsc},
    thread,
};
use windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    },
    System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    },
};

#[repr(C)]
struct OsVersion {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    service_pack: [u16; 128],
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OsVersion) -> i32;
}

fn supports_pre_volume_loopback() -> bool {
    let mut version = OsVersion {
        size: std::mem::size_of::<OsVersion>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // RtlGetVersion reports the real build independently of the app manifest.
    unsafe { RtlGetVersion(&mut version) == 0 && version.build >= 26100 }
}

#[derive(Default)]
struct Manager {
    users: usize,
    stop: Option<mpsc::Sender<()>>,
    worker: Option<thread::JoinHandle<()>>,
}

static MANAGER: OnceLock<Mutex<Manager>> = OnceLock::new();

fn manager() -> &'static Mutex<Manager> {
    MANAGER.get_or_init(|| Mutex::new(Manager::default()))
}

pub struct LocalMute;

impl LocalMute {
    pub fn begin() -> Result<Option<Self>> {
        // Earlier Windows versions may feed endpoint mute into WASAPI loopback.
        if !supports_pre_volume_loopback() {
            return Ok(None);
        }
        let mut state = manager().lock().unwrap_or_else(|e| e.into_inner());
        if state.users == 0 {
            let (stop_tx, stop_rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::sync_channel(1);
            let worker = thread::Builder::new()
                .name("reexaudio-local-mute".into())
                .spawn(move || mute_worker(stop_rx, ready_tx))?;
            match ready_rx
                .recv()
                .context("El control de volumen no respondió")?
            {
                Ok(()) => {
                    state.stop = Some(stop_tx);
                    state.worker = Some(worker);
                }
                Err(error) => {
                    let _ = worker.join();
                    anyhow::bail!("{error}");
                }
            }
        }
        state.users += 1;
        Ok(Some(Self))
    }
}

impl Drop for LocalMute {
    fn drop(&mut self) {
        let mut state = manager().lock().unwrap_or_else(|e| e.into_inner());
        state.users -= 1;
        if state.users == 0 {
            // Dropping the sender wakes the COM thread and restores the old mute state.
            state.stop.take();
            if let Some(worker) = state.worker.take() {
                let _ = worker.join();
            }
        }
    }
}

fn mute_worker(stop: mpsc::Receiver<()>, ready: mpsc::SyncSender<std::result::Result<(), String>>) {
    let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() };
    if let Err(error) = initialized {
        let _ = ready.send(Err(error.to_string()));
        return;
    }
    let result = (|| -> Result<_> {
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole)? };
        let volume: IAudioEndpointVolume = unsafe { device.Activate(CLSCTX_ALL, None)? };
        let was_muted = unsafe { volume.GetMute()?.as_bool() };
        if !was_muted {
            unsafe { volume.SetMute(true, ptr::null())? };
        }
        Ok((volume, was_muted))
    })();
    match result {
        Ok((volume, was_muted)) => {
            let _ = ready.send(Ok(()));
            let _ = stop.recv();
            // Respect a later user change to the endpoint's mute state.
            if !was_muted
                && unsafe { volume.GetMute().is_ok_and(|mute| mute.as_bool()) }
                && let Err(error) = unsafe { volume.SetMute(false, ptr::null()) }
            {
                eprintln!("No se pudo restaurar el sonido del PC: {error}");
            }
        }
        Err(error) => {
            let _ = ready.send(Err(error.to_string()));
        }
    }
    unsafe { CoUninitialize() };
}
