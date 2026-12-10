#[cfg(target_os = "linux")]
pub mod audio;
#[cfg(windows)]
pub mod audio_windows;
pub mod config;
#[cfg(feature = "desktop")]
pub mod desktop;
#[cfg(windows)]
mod local_mute;
#[cfg(target_os = "linux")]
pub mod p2p;
#[cfg(all(windows, feature = "desktop"))]
mod p2p_windows;
pub mod pairing;
pub mod peer;
pub mod server;
#[cfg(target_os = "linux")]
pub mod system;
pub const VERSION: &str = env!("REEXAUDIO_VERSION");
pub const SERVICE: &str = "redmi-audio.service";
pub const VIRTUAL: &str = "redmi_phone";
