---
name: murup-winrt-tethering
description: >-
  Guides implementation of Murup's Windows Mobile Hotspot engine in Rust using WinRT
  (NetworkOperatorTetheringManager, ConnectionProfile, power-saving override, and live client roster).
  Use when implementing or debugging src/tethering/ modules.
---

# Murup WinRT Tethering Skill

## Scope
Applies to all files under `src/tethering/`. Every file must stay **under 250 lines** and contain **zero `unwrap()` or `expect()`** calls in production paths.

## Core WinRT APIs (`windows` crate)
Enable the required WinRT/Win32 features in `Cargo.toml`:
- `Networking_NetworkOperators` (`NetworkOperatorTetheringManager`, `NetworkOperatorTetheringAccessPointConfiguration`, `TetheringOperationalState`, `TetheringOperationStatus`, `NetworkOperatorTetheringClient`)
- `Networking_Connectivity` (`NetworkInformation`, `ConnectionProfile`)
- `Foundation` / `Foundation_Collections` (`IAsyncOperation`, `IVectorView`)
- `Win32_System_Com` (`CoInitializeEx`, `COINIT_MULTITHREADED`) for background daemon threads.

## Implementation Checklist
1. **COM / WinRT Threading**:
   - Initialize COM in MTA (`COINIT_MULTITHREADED`) on the tethering worker thread; never block the Slint UI thread with synchronous `.get()` calls.
   - Communicate state updates to the UI via bounded channels or `slint::invoke_from_event_loop`.
2. **Master Hotspot Toggle**:
   - Obtain `ConnectionProfile` via `NetworkInformation::GetInternetConnectionProfile()` or a user-selected adapter profile.
   - Instantiate `NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile)`.
   - Call `StartTetheringAsync()?.await` / `StopTetheringAsync()?.await` (or poll/bridge async WinRT operations cleanly) and map `TetheringOperationStatus` into typed `Result`.
3. **Source Adapter & Broadcasting Medium**:
   - Enumerate `NetworkInformation::GetConnectionProfiles()` for Ethernet, Cellular, or secondary Wi-Fi upstream adapters.
   - Configure downstream medium (`Wi-Fi` vs `Bluetooth`) where supported by `NetworkOperatorTetheringManager`.
4. **Network Identity & QR Payload**:
   - Read/write `NetworkOperatorTetheringAccessPointConfiguration` (`Ssid`, `Passphrase`, `Band` 2.4 GHz vs 5 GHz) via `GetCurrentAccessPointConfiguration()` and `ConfigureAccessPointAsync()`.
   - Format the Wi-Fi QR string strictly as: `WIFI:T:WPA;S:<SSID>;P:<PASSWORD>;;` (escaping `;`, `:`, `,`, `\` as needed).
5. **Live Connected Client Roster**:
   - Query `manager.GetTetheringClients()?` and `manager.ClientCount()?` / `manager.MaxClientCount()?`.
   - Extract Hostname (`HostNames()`), IP address, and MAC address (`MacAddress()`) into a clean UI-ready struct.
6. **Power-Saving Override**:
   - Manage the Windows Mobile Hotspot idle-timeout / power-saving registry or service setting (`icssvc` / `Peerless` / `Tethering` power-saving keys) with explicit error handling and graceful fallback if elevation is required.
