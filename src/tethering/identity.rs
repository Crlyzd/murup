use windows::core::HSTRING;
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringManager, TetheringWiFiBand,
};

use crate::error::{MurupError, Result};

/// Supported Wi-Fi hotspot broadcast frequency bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WifiBand {
    Band24Ghz,
    Band5Ghz,
    #[default]
    Auto,
}

/// Mobile Hotspot network identity and wireless configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkIdentity {
    pub ssid: String,
    pub passphrase: String,
    pub band: WifiBand,
}

/// Reads the current hotspot SSID, passphrase, and Wi-Fi band from WinRT.
pub fn read_identity(manager: &NetworkOperatorTetheringManager) -> Result<NetworkIdentity> {
    let cfg = manager.GetCurrentAccessPointConfiguration()?;
    let ssid = cfg.Ssid()?.to_string_lossy();
    let passphrase = cfg.Passphrase()?.to_string_lossy();
    let band = match cfg.Band() {
        Ok(raw) => map_from_winrt_band(raw),
        Err(_) => WifiBand::Auto,
    };

    Ok(NetworkIdentity {
        ssid,
        passphrase,
        band,
    })
}

/// Updates the Mobile Hotspot SSID, passphrase, and Wi-Fi band via WinRT.
pub fn update_identity(
    manager: &NetworkOperatorTetheringManager,
    id: &NetworkIdentity,
) -> Result<()> {
    validate_identity(id)?;

    let cfg = manager.GetCurrentAccessPointConfiguration()?;
    cfg.SetSsid(&HSTRING::from(id.ssid.as_str()))?;
    cfg.SetPassphrase(&HSTRING::from(id.passphrase.as_str()))?;

    let target_band = map_to_winrt_band(id.band);
    match cfg.IsBandSupported(target_band) {
        Ok(true) => {
            cfg.SetBand(target_band)?;
        }
        Ok(false) => {
            if id.band != WifiBand::Auto {
                return Err(MurupError::Unsupported(format!(
                    "Wi-Fi band {:?} is not supported by this adapter",
                    id.band
                )));
            }
        }
        Err(_) => {
            if id.band != WifiBand::Auto {
                cfg.SetBand(target_band)?;
            }
        }
    }

    manager.ConfigureAccessPointAsync(&cfg)?.get()?;
    Ok(())
}

fn validate_identity(id: &NetworkIdentity) -> Result<()> {
    let ssid_bytes = id.ssid.len();
    if id.ssid.is_empty() || ssid_bytes > 32 {
        return Err(MurupError::Config(
            "Hotspot SSID must be 1 to 32 UTF-8 bytes".to_string(),
        ));
    }
    let pass_len = id.passphrase.chars().count();
    if !(8..=63).contains(&pass_len) {
        return Err(MurupError::Config(
            "Hotspot passphrase must be 8 to 63 characters".to_string(),
        ));
    }
    Ok(())
}

fn map_from_winrt_band(band: TetheringWiFiBand) -> WifiBand {
    match band {
        TetheringWiFiBand::TwoPointFourGigahertz => WifiBand::Band24Ghz,
        TetheringWiFiBand::FiveGigahertz => WifiBand::Band5Ghz,
        _ => WifiBand::Auto,
    }
}

fn map_to_winrt_band(band: WifiBand) -> TetheringWiFiBand {
    match band {
        WifiBand::Band24Ghz => TetheringWiFiBand::TwoPointFourGigahertz,
        WifiBand::Band5Ghz => TetheringWiFiBand::FiveGigahertz,
        WifiBand::Auto => TetheringWiFiBand::Auto,
    }
}

#[cfg(test)]
mod tests {
    use super::{map_from_winrt_band, map_to_winrt_band, WifiBand};
    use windows::Networking::NetworkOperators::TetheringWiFiBand;

    #[test]
    fn maps_wifi_bands_roundtrip() {
        assert_eq!(
            map_from_winrt_band(map_to_winrt_band(WifiBand::Band24Ghz)),
            WifiBand::Band24Ghz
        );
        assert_eq!(
            map_from_winrt_band(map_to_winrt_band(WifiBand::Band5Ghz)),
            WifiBand::Band5Ghz
        );
        assert_eq!(
            map_from_winrt_band(map_to_winrt_band(WifiBand::Auto)),
            WifiBand::Auto
        );
        assert_eq!(
            map_from_winrt_band(TetheringWiFiBand::SixGigahertz),
            WifiBand::Auto
        );
    }
}
