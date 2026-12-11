//! A private Wi-Fi Direct group that Android can join directly from a QR code.
use anyhow::{Context, Result, bail};
use std::time::Duration;
use windows::{
    Devices::WiFiDirect::{
        WiFiDirectAdvertisementPublisher, WiFiDirectAdvertisementPublisherStatus as Status,
    },
    Security::Credentials::PasswordCredential,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

pub struct WinRt;

impl WinRt {
    pub fn initialize() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
        Ok(Self)
    }
}

impl Drop for WinRt {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

pub struct Network {
    publisher: WiFiDirectAdvertisementPublisher,
    ssid: String,
    password: String,
}

impl Network {
    pub async fn start() -> Result<Self> {
        let publisher = WiFiDirectAdvertisementPublisher::new()
            .context("Windows no pudo iniciar Wi-Fi Direct")?;
        let advertisement = publisher.Advertisement()?;
        let legacy = advertisement.LegacySettings()?;
        let mut random = [0; 20];
        getrandom::fill(&mut random)?;
        let id = random.map(|byte| format!("{byte:02x}")).concat();
        let (password, suffix) = id.split_at(32);
        let ssid = format!("DIRECT-ReExAudio-{suffix}");
        let credentials = PasswordCredential::new()?;
        credentials.SetPassword(&HSTRING::from(password))?;
        legacy.SetSsid(&HSTRING::from(&ssid))?;
        legacy.SetPassphrase(&credentials)?;
        legacy.SetIsEnabled(true)?;
        advertisement.SetIsAutonomousGroupOwnerEnabled(true)?;
        let network = Self {
            publisher,
            ssid,
            password: password.into(),
        };
        network
            .publisher
            .Start()
            .context("No se pudo anunciar la red Wi-Fi Direct")?;
        for _ in 0..30 {
            match network.publisher.Status()? {
                Status::Started => return Ok(network),
                Status::Aborted => break,
                _ => tokio::time::sleep(Duration::from_millis(200)).await,
            }
        }
        bail!(
            "Windows no pudo activar la red Wi-Fi Direct. Comprueba que el Wi-Fi esté encendido y desactiva la Zona con cobertura inalámbrica móvil si está activa."
        )
    }

    pub fn running(&self) -> bool {
        self.publisher.Status().ok() == Some(Status::Started)
    }

    pub fn link(&self, token: &str, profile: &str) -> String {
        format!(
            "redmiaudio://p2p/{token}?profile={profile}&ssid={}&key={}",
            self.ssid, self.password
        )
    }
}

impl Drop for Network {
    fn drop(&mut self) {
        let _ = self.publisher.Stop();
    }
}
