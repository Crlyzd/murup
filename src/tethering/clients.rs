use std::net::{Ipv4Addr, Ipv6Addr};

use windows::Networking::NetworkOperators::NetworkOperatorTetheringManager;

use crate::error::Result;

/// Represents a single device currently connected to the Mobile Hotspot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedClient {
    pub hostname: String,
    pub ip_address: String,
    pub mac_address: String,
}

/// Snapshot of active Mobile Hotspot client capacity and connected devices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientRoster {
    pub count: u32,
    pub max_count: u32,
    pub clients: Vec<ConnectedClient>,
}

/// Queries connected client count, capacity, and device details from WinRT.
pub fn read_client_roster(manager: &NetworkOperatorTetheringManager) -> Result<ClientRoster> {
    let count = manager.ClientCount()?;
    let max_count = manager.MaxClientCount()?;
    let raw_clients = manager.GetTetheringClients()?;
    let len = raw_clients.Size()?;
    let mut clients = Vec::with_capacity(len as usize);

    for idx in 0..len {
        let client = raw_clients.GetAt(idx)?;
        let mac_address = match client.MacAddress() {
            Ok(mac) => {
                let text = mac.to_string_lossy().trim().to_string();
                if text.is_empty() {
                    "Unknown".to_string()
                } else {
                    text
                }
            }
            Err(_) => "Unknown".to_string(),
        };

        let mut host_entries = Vec::new();
        if let Ok(hosts) = client.HostNames() {
            let host_len: u32 = hosts.Size().unwrap_or_default();
            for h_idx in 0..host_len {
                let Ok(host) = hosts.GetAt(h_idx) else {
                    continue;
                };
                let entry = match host.CanonicalName() {
                    Ok(name) => name.to_string_lossy(),
                    Err(_) => match host.RawName() {
                        Ok(raw) => raw.to_string_lossy(),
                        Err(_) => continue,
                    },
                };
                if !entry.trim().is_empty() {
                    host_entries.push(entry);
                }
            }
        }

        let (hostname, ip_address) = classify_host_entries(&host_entries);
        clients.push(ConnectedClient {
            hostname,
            ip_address,
            mac_address,
        });
    }

    Ok(ClientRoster {
        count,
        max_count,
        clients,
    })
}

/// Separates raw WinRT `HostNames()` entries into `(hostname, ip_address)` with UI fallbacks.
pub fn classify_host_entries(entries: &[String]) -> (String, String) {
    let mut hostname: Option<String> = None;
    let mut ipv4: Option<String> = None;
    let mut ipv6: Option<String> = None;

    for raw in entries {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        if entry.parse::<Ipv4Addr>().is_ok() {
            if ipv4.is_none() {
                ipv4 = Some(entry.to_string());
            }
        } else if is_ipv6_addr(entry) {
            if ipv6.is_none() {
                ipv6 = Some(entry.to_string());
            }
        } else if hostname.is_none() {
            hostname = Some(entry.to_string());
        }
    }

    let resolved_host = match hostname {
        Some(h) => h,
        None => "Unknown".to_string(),
    };
    let resolved_ip = match ipv4.or(ipv6) {
        Some(ip) => ip,
        None => "—".to_string(),
    };

    (resolved_host, resolved_ip)
}

fn is_ipv6_addr(value: &str) -> bool {
    let without_zone = match value.split_once('%') {
        Some((addr, _zone)) => addr,
        None => value,
    };
    without_zone.parse::<Ipv6Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::classify_host_entries;

    #[test]
    fn extracts_hostname_and_prefers_ipv4() {
        let entries = vec![
            "fe80::1%12".to_string(),
            "Pixel-9.local".to_string(),
            "192.168.137.42".to_string(),
        ];
        let (host, ip) = classify_host_entries(&entries);
        assert_eq!(host, "Pixel-9.local");
        assert_eq!(ip, "192.168.137.42");
    }

    #[test]
    fn falls_back_to_ipv6_when_no_ipv4_present() {
        let entries = vec!["laptop".to_string(), "fe80::ab:cd".to_string()];
        let (host, ip) = classify_host_entries(&entries);
        assert_eq!(host, "laptop");
        assert_eq!(ip, "fe80::ab:cd");
    }

    #[test]
    fn applies_fallbacks_for_missing_fields() {
        assert_eq!(
            classify_host_entries(&[]),
            ("Unknown".to_string(), "—".to_string())
        );
        assert_eq!(
            classify_host_entries(&["   ".to_string(), "192.168.137.99".to_string()]),
            ("Unknown".to_string(), "192.168.137.99".to_string())
        );
        assert_eq!(
            classify_host_entries(&["AndroidPhone".to_string()]),
            ("AndroidPhone".to_string(), "—".to_string())
        );
    }
}
