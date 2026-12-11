//! Connect to the phone using Windows Wi-Fi Direct and the existing QR handshake.
use crate::pairing::confirm_peer_from;
use anyhow::{Context, Result, bail};
use std::{future::IntoFuture, net::Ipv4Addr, time::Duration};
use tokio::time::timeout;
use windows::{
    Devices::{
        Enumeration::{DeviceInformation, DeviceInformationKind, DevicePairingResultStatus},
        WiFiDirect::{
            WiFiDirectConnectionParameters, WiFiDirectConnectionStatus, WiFiDirectDevice,
            WiFiDirectDeviceSelectorType,
        },
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

pub struct WinRt;

impl WinRt {
    // The desktop worker runs on one dedicated OS thread.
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

pub struct Link(WiFiDirectDevice);

impl Link {
    pub fn connected(&self) -> bool {
        self.0.ConnectionStatus().ok() == Some(WiFiDirectConnectionStatus::Connected)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.0.Close();
    }
}

pub async fn discover() -> Result<Vec<DeviceInformation>> {
    let selector =
        WiFiDirectDevice::GetDeviceSelector2(WiFiDirectDeviceSelectorType::AssociationEndpoint)?;
    let operation = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &selector,
        None,
        DeviceInformationKind::AssociationEndpoint,
    )?;
    let devices = match timeout(Duration::from_secs(20), operation.clone().into_future()).await {
        Ok(result) => result?,
        Err(error) => {
            let _ = operation.Cancel();
            return Err(error).context("La búsqueda Wi-Fi Direct agotó el tiempo");
        }
    };
    (0..devices.Size()?)
        .map(|index| devices.GetAt(index).map_err(Into::into))
        .collect()
}

pub async fn connect(device: &DeviceInformation, token: &str) -> Result<Link> {
    let pairing = device.Pairing()?;
    if !pairing.IsPaired()? {
        let operation = pairing.PairAsync()?;
        let status = match timeout(Duration::from_secs(50), operation.clone().into_future()).await {
            Ok(result) => result?.Status()?,
            Err(error) => {
                let _ = operation.Cancel();
                return Err(error).context("Windows no terminó el emparejamiento");
            }
        };
        if !matches!(
            status,
            DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired
        ) {
            bail!("Windows no pudo emparejar el celular: {status:?}");
        }
    }

    let parameters = WiFiDirectConnectionParameters::new()?;
    parameters.SetGroupOwnerIntent(0)?;
    let operation = WiFiDirectDevice::FromIdAsync2(&device.Id()?, &parameters)?;
    let link = Link(
        match timeout(Duration::from_secs(30), operation.clone().into_future()).await {
            Ok(result) => result?,
            Err(error) => {
                let _ = operation.Cancel();
                return Err(error).context("Windows no pudo formar el grupo Wi-Fi Direct a tiempo");
            }
        },
    );
    // Group negotiation can finish before the adapter has an IPv4 address.
    let (local, remote) = timeout(Duration::from_secs(8), async {
        loop {
            let endpoints = link.0.GetConnectionEndpointPairs()?;
            for index in 0..endpoints.Size()? {
                let pair = endpoints.GetAt(index)?;
                let local = pair.LocalHostName()?.CanonicalName()?.to_string();
                let remote = pair.RemoteHostName()?.CanonicalName()?.to_string();
                if let (Ok(local), Ok(remote)) =
                    (local.parse::<Ipv4Addr>(), remote.parse::<Ipv4Addr>())
                    && !local.is_unspecified()
                    && !remote.is_unspecified()
                {
                    return Ok::<_, windows::core::Error>((local, remote));
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .context("Windows no obtuvo una dirección IPv4 para Wi-Fi Direct")??;
    confirm_peer_from((remote, 53318).into(), token, Some((local, 0).into()))
        .await
        .context("El grupo Wi-Fi Direct se formó, pero Android no confirmó el QR")?;
    Ok(link)
}
