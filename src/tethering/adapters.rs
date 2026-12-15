use windows::core::GUID;
use windows::Networking::Connectivity::{ConnectionProfile, NetworkInformation};

use crate::error::{MurupError, Result};

/// Represents an upstream network adapter / connection profile available for sharing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAdapter {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// Lists available upstream network connection profiles, excluding loopback interfaces.
pub fn list_source_adapters() -> Result<Vec<SourceAdapter>> {
    let profiles = NetworkInformation::GetConnectionProfiles()?;
    let count = profiles.Size()?;
    let mut adapters = Vec::with_capacity(count as usize);

    for idx in 0..count {
        let profile = profiles.GetAt(idx)?;
        let Ok(name_h) = profile.ProfileName() else {
            continue;
        };
        let name = name_h.to_string_lossy();
        if name.trim().is_empty() {
            continue;
        }

        let (id, iana_type) = match profile.NetworkAdapter() {
            Ok(adapter) => {
                let iana: u32 = adapter.IanaInterfaceType().unwrap_or_default();
                if iana == 24 {
                    continue;
                }
                let guid = match adapter.NetworkAdapterId() {
                    Ok(g) => format_guid(&g),
                    Err(_) => name.clone(),
                };
                (guid, Some(iana))
            }
            Err(_) => (name.clone(), None),
        };

        let kind = match iana_type {
            Some(iana) => classify_iana_kind(iana, &name),
            None => match classify_name_hint(&name) {
                Some(hint) => hint.to_string(),
                None => "Other".to_string(),
            },
        };

        if !adapters.iter().any(|a: &SourceAdapter| a.id == id && a.name == name) {
            adapters.push(SourceAdapter { id, name, kind });
        }
    }

    Ok(adapters)
}

/// Finds a `ConnectionProfile` matching `name`, falling back to the active internet profile.
pub fn find_profile_by_name(name: Option<&str>) -> Result<ConnectionProfile> {
    if let Some(target) = name.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(profiles) = NetworkInformation::GetConnectionProfiles() {
            let count: u32 = profiles.Size().unwrap_or_default();
            let mut case_insensitive_match: Option<ConnectionProfile> = None;

            for idx in 0..count {
                let Ok(profile) = profiles.GetAt(idx) else {
                    continue;
                };
                let Ok(profile_name) = profile.ProfileName() else {
                    continue;
                };
                let current = profile_name.to_string_lossy();
                if current == target {
                    return Ok(profile);
                }
                if case_insensitive_match.is_none() && current.eq_ignore_ascii_case(target) {
                    case_insensitive_match = Some(profile);
                }
            }

            if let Some(matched) = case_insensitive_match {
                return Ok(matched);
            }
        }
    }

    NetworkInformation::GetInternetConnectionProfile().map_err(|err| MurupError::Win32 {
        context: "GetInternetConnectionProfile",
        detail: format!("no active upstream connection profile found: {err}"),
    })
}

/// Maps an IANA interface type and profile name into a human-readable adapter category.
pub fn classify_iana_kind(iana_type: u32, profile_name: &str) -> String {
    match iana_type {
        6 => "Ethernet".to_string(),
        71 => "Wi-Fi".to_string(),
        243 | 244 => "Cellular".to_string(),
        23 => "PPP".to_string(),
        131 => "Tunnel".to_string(),
        _ => match classify_name_hint(profile_name) {
            Some(hint) => hint.to_string(),
            None => "Other".to_string(),
        },
    }
}

fn classify_name_hint(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("wi-fi") || lower.contains("wifi") || lower.contains("wlan") {
        Some("Wi-Fi")
    } else if lower.contains("ethernet") || lower.contains("lan") {
        Some("Ethernet")
    } else if lower.contains("cellular")
        || lower.contains("wwan")
        || lower.contains("lte")
        || lower.contains("5g")
    {
        Some("Cellular")
    } else if lower.contains("bluetooth") {
        Some("Bluetooth")
    } else {
        None
    }
}

fn format_guid(guid: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1,
        guid.data2,
        guid.data3,
        guid.data4[0],
        guid.data4[1],
        guid.data4[2],
        guid.data4[3],
        guid.data4[4],
        guid.data4[5],
        guid.data4[6],
        guid.data4[7],
    )
}

#[cfg(test)]
mod tests {
    use super::classify_iana_kind;

    #[test]
    fn classifies_standard_iana_types() {
        assert_eq!(classify_iana_kind(6, "Local Area Connection"), "Ethernet");
        assert_eq!(classify_iana_kind(71, "HomeNet"), "Wi-Fi");
        assert_eq!(classify_iana_kind(243, "Carrier"), "Cellular");
        assert_eq!(classify_iana_kind(244, "Carrier 5G"), "Cellular");
        assert_eq!(classify_iana_kind(131, "WireGuard"), "Tunnel");
    }

    #[test]
    fn classifies_unknown_iana_by_name_hint() {
        assert_eq!(classify_iana_kind(1, "USB Wi-Fi Dongle"), "Wi-Fi");
        assert_eq!(classify_iana_kind(1, "Realtek Ethernet"), "Ethernet");
        assert_eq!(classify_iana_kind(1, "Generic Adapter"), "Other");
    }
}
