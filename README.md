<div align="center">

  <h1>Murup</h1>

  <p>
    <strong>Autonomous Windows Mobile Hotspot daemon &amp; frameless frosted-glass flyout engineered in Rust.</strong><br />
    <em>One-click hotspot sharing, instant Wi-Fi QR codes, live connected devices, and a quiet system-tray auto-exit timer.</em>
  </p>

  <p>
    <a href="https://github.com/Crlyzd/murup/releases"><img src="https://img.shields.io/badge/Version-v0.1.0-ff7a1a?style=flat-square" alt="Version v0.1.0" /></a>
    <a href="https://github.com/Crlyzd/murup/releases"><img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078d4?style=flat-square&logo=windows&logoColor=white" alt="Platform Windows 10 / 11" /></a>
    <a href="https://github.com/Crlyzd/murup/releases"><img src="https://img.shields.io/badge/Architecture-x64%20%7C%20ARM64-6c5ce7?style=flat-square" alt="Architecture x64 and ARM64" /></a>
    <a href="https://slint.dev"><img src="https://img.shields.io/badge/UI-Slint%201.9%20%2B%20DWM-1f2937?style=flat-square" alt="Slint 1.9 and Win32 DWM" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-0984e3?style=flat-square" alt="GPL-3.0 License" /></a>
  </p>

</div>

<br />

---

## 📖 Cultural Etymology Trivia

<div align="center">

  <h3><strong>MURUP</strong> &nbsp;<code>[ moo • roop ]</code> &nbsp;•&nbsp; <span>ꦩꦸꦫꦸꦥ꧀</span></h3>

  <p>
    In Javanese, <strong><em>murup</em></strong> means <strong>"lit, ignited, glowing, or turned on."</strong><br />
    Like a steady flame in your system tray, Murup keeps your Windows Mobile Hotspot alive when you need it, shows who is connected at a glance, and bows out quietly once the tray timer runs down.
  </p>

</div>

<br />

---

## 💡 Why Murup?

Windows includes a capable Mobile Hotspot engine, yet managing it day-to-day often means digging into the Settings app, re-checking passwords, or watching Windows automatically turn the hotspot off when devices go idle.

**Murup** wraps the native Windows WinRT Mobile Hotspot APIs inside a tiny, single-binary Rust utility paired with a frameless frosted-glass flyout:

- 🔥 **Zero-Clutter Tray Control**: Starts quietly in your notification area and wakes your Mobile Hotspot automatically on launch.
- 📱 **Instant Wi-Fi QR Code**: Generates a live scannable `WIFI:` QR code right inside the flyout whenever your network name or password updates.
- 🛡️ **Power-Saving Override**: Stops Windows (`icssvc`) from shutting down your hotspot while idle—requiring a UAC prompt only on the one-time registry toggle if `HKLM` access is restricted.
- 🪟 **Native Frosted-Glass Flyout**: Clean `460×520` bottom-right flyout supporting Windows 11 **Acrylic** and **Mica Alt** backdrops (with Windows 10 acrylic fallback) and **Dark / Light** themes.
- ⏱️ **Smart Tray Auto-Exit**: Configurable countdown (`1`, `3`, or `5` minutes) that pauses while you have the flyout open and cleanly shuts down tethering when it finishes.
- 🌐 **5 Built-In Languages**: Live switching across **English**, **Bahasa Indonesia**, **Jawa Ngoko**, **Jawa Krama**, and **Jawa Malangan**.

<br />

---

## ✨ Features

### 1. 🔥 Autonomous Mobile Hotspot & Live Client Roster
- **Background WinRT Engine**: Runs `NetworkOperatorTetheringManager` on a dedicated COM MTA worker thread with command coalescing so rapid clicks or tray toggles never queue duplicate requests.
- **Network Identity & Band Control**: Edit your **SSID** (`1–32` UTF-8 bytes), **Password** (`8–63` characters, with show/hide toggle), and **Wi-Fi Band** (`2.4 GHz` or `5 GHz`) directly from the **Hotspot** tab.
- **Vector Wi-Fi QR Code**: Automatically encodes WPA credentials (including special-character escaping) into a crisp rasterized QR card for instant phone scanning.
- **Connected Clients Table**: Displays connected devices (`Hostname`, `IP Address`, `MAC`) alongside your adapter's capacity (`count of max`).

### 2. ⚙️ Network, Power-Saving & Appearance Settings
- **Source Adapter Selection**: Choose **Auto (Active Internet)** or pin a specific non-loopback `ConnectionProfile` (`Ethernet`, `Wi-Fi`, etc.).
- **Broadcasting Medium**: Selector for `Wi-Fi` (active) and `Bluetooth` (reported clearly if unsupported by the active adapter).
- **Power-Saving Override**: Reads and toggles `HKLM\SYSTEM\CurrentControlSet\Services\icssvc\Settings\PeerlessTimeoutEnabled` (`0` = keep hotspot alive when idle), elevating once via `runas` only when direct write access is denied.
- **Start with Windows (No UAC)**: Registers `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` under the current user so Murup starts without admin prompts.
- **Acrylic / Mica Alt & Dual Theme**: Switch live between **Acrylic** and **Mica Alt** (`DWMSBT_TABBEDWINDOW`) and **Dark** / **Light** palettes (with Deep Copper accents in `Acrylic + Light`).

### 3. 🧭 System Tray & Single-Instance Lifecycle
- **Single-Instance Guard**: Launching `murup.exe` while already running signals the active process (`Local\Murup_WakeUI_Event`) to open its flyout instead of spawning duplicates.
- **Tray Controls**: Left-click the flame tray icon to toggle the flyout, double-click to open it, or right-click for **Open Murup**, **Toggle Hotspot**, and **Exit**.
- **Low Idle Footprint**: Lazily initializes the Slint `MainWindow` only when opened and trims the process working set when hidden to the tray.

<br />

---

## ⚙️ Usage & Configuration

- **Interactive Launch**: Run `murup.exe` normally (or pass `--ui`) to auto-start the hotspot and open the frosted-glass flyout immediately.
- **Silent Tray Launch**: Pass `--tray` (or `--autostart` / `--background`) to start silently in the system tray with the hotspot active and countdown running—used automatically by Windows sign-in autostart (`HKCU\...\Run`).

Preferences are automatically saved to `%APPDATA%\Murup\config.toml`:

```toml
timeout_secs = 180              # 60 (1 min), 180 (3 min), or 300 (5 min)
backdrop = "acrylic"            # "acrylic" or "mica_alt" ("mica" alias accepted)
theme = "dark"                  # "dark" or "light"
language = "en"                 # "en", "id", "jv-ngoko", "jv-krama", "jv-malangan"
auto_start = true               # HKCU Run autostart registration
broadcast_medium = "wi_fi"      # "wi_fi" or "bluetooth"
# preferred_adapter = "Wi-Fi"   # Optional pinned ConnectionProfile name
```

<br />

---

## 💻 System Requirements

| Component | Minimum Requirement | Recommended |
| :--- | :--- | :--- |
| **Operating System** | Windows 10 (64-bit, `1809+` / `19041+`) | Windows 11 (64-bit, `22H2` or newer) for native Acrylic / Mica Alt & rounded corners |
| **Architecture** | `x86_64` (`x64`) or `aarch64` (`ARM64`) | Native `x64` or `ARM64` release executable |
| **Hardware** | Wi-Fi adapter supporting Windows Mobile Hotspot | Dual-band Wi-Fi adapter (`2.4 GHz` & `5 GHz`) |
| **Privileges** | Standard User (zero UAC for normal operation) | One-time UAC prompt only if toggling `Power-Saving Override` |

<br />

---

## 🛠️ Building From Source

### Prerequisites
1. **Rust Toolchain** (`stable-x86_64-pc-windows-msvc` or `stable-aarch64-pc-windows-msvc` via `rustup`).
2. **Visual Studio 2022 Build Tools & Windows 10/11 SDK** (`rc.exe` is required by `build.rs` to compile and embed Murup's multi-size `.ico` resource; ARM64 builds additionally require the VS C++ ARM64 build tools).

### Quick Start

```powershell
# 1. Clone the repository
git clone https://github.com/Crlyzd/murup.git
cd murup

# 2. Run verification checks (tests, clippy, and governance audits)
.\build.ps1 -Check -NoPause

# 3. Launch in interactive development mode (auto-opens --ui; press R to rebuild)
.\build.ps1 -Dev -NoPause
```

<details>
<summary><b>View Unified <code>build.ps1</code> Pipeline Commands</b></summary>

<br />

- `.\build.ps1` — Open the interactive build & release menu.
- `.\build.ps1 -Dev` — Build debug binary, launch with `--ui`, press `R` to rebuild or `Q` to quit.
- `.\build.ps1 -Live` — Watch `src\`, `ui\`, `build.rs`, and `Cargo.toml` and auto-rebuild/relaunch on save.
- `.\build.ps1 -Check -NoPause` — Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `<= 250`-line ceiling check, and zero `.unwrap()`/`.expect()` audit.
- `.\build.ps1 -Build [-Run]` — Fast native build (`[profile.fast]`) into `release/murup-vX.Y.Z-<arch>-fast.exe`.
- `.\build.ps1 -BuildX64` — Size-optimized (`opt-level = "z"`, `lto = "fat"`, `/OPT:REF`, `/OPT:ICF`) Windows x64 release + `SHA256SUMS.txt`.
- `.\build.ps1 -BuildArm64` — Size-optimized Windows ARM64 release + `SHA256SUMS.txt`.
- `.\build.ps1 -BuildAll` — Build both x64 and ARM64 release binaries and generate `release/SHA256SUMS.txt`.
- `.\build.ps1 -Patch | -Minor | -Major | -TargetVersion X.Y.Z` — Synchronize version across `Cargo.toml`, `ui/about_tab.slint`, and `Cargo.lock`.
- `.\build.ps1 -NoSccache` — Bypass `sccache` wrapper if present; `.\build.ps1 -Clean` — Purge `target/` and `release/`.

</details>

<br />

---

## 🏗️ Architecture & Engineering Standards

```text
src/
├── main.rs & app.rs        # Single-instance boot, Slint event loop, ToggleGate & state coordinator
├── config.rs & error.rs    # %APPDATA%\Murup\config.toml, HKCU Run autostart, typed MurupError
├── single_instance.rs      # Win32 named mutex & wake-event listener
├── tethering/              # MTA COM worker, WinRT tethering lifecycle, adapters, clients, identity, icssvc
├── dwm/                    # HWND extraction, DWM Acrylic/Mica Alt, caption guard subclass, drag, RAM trim
├── tray/                   # Notification icon, localized menu, shared flame rasterizer, countdown timer
├── ui/                     # Lazy MainWindow controller, snapshot diffing, Wi-Fi QR rasterizer, HTTPS links
└── i18n/                   # 5-language dictionaries (en, id, jv-ngoko, jv-krama, jv-malangan)
ui/                         # Slint views & theme tokens (app, hotspot_tab, setelan_tab, about_tab, theme)
```

All contributors and AI agents adhere to [AGENTS.md](AGENTS.md):
- **250-Line Modularity Ceiling**: Every `.rs` and `.slint` source file stays at or below 250 lines.
- **Zero Panics in Production**: Zero `.unwrap()` or `.expect()` calls across runtime code paths.
- **Quarantined `unsafe`**: Win32/COM FFI `unsafe` blocks are isolated to low-level boundary modules with explicit `// SAFETY:` invariants.

<br />

---

## 💖 About the Creator & Support

Murup is designed and developed by **[Kaleksanan Bagus](https://kaleksananbagus.com)**.

<p>
  <a href="https://saweria.co/curlyzed" target="_blank"><img src="https://img.shields.io/badge/%E2%98%95_Saweria-Support_on_Saweria-fa8231?style=for-the-badge&logoColor=white" alt="Support on Saweria" /></a>
  <a href="https://ko-fi.com/curlyzed" target="_blank"><img src="https://img.shields.io/badge/%E2%98%95_Ko--fi-Support_on_Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white" alt="Support on Ko-fi" /></a>
</p>

- 🌐 **Creator Website**: [kaleksananbagus.com](https://kaleksananbagus.com)
- 🐛 **Report an Issue**: [GitHub Issues](https://github.com/Crlyzd/murup/issues/new)

<br />

---

## 🙏 Built With

- **[Slint](https://slint.dev/)** (`1.9`, `femtovg` + `winit`) — Native declarative UI toolkit.
- **[windows-rs](https://github.com/microsoft/windows-rs)** (`0.58`) — WinRT Mobile Hotspot (`NetworkOperatorTetheringManager`, `NetworkInformation`) and Win32 DWM/Shell bindings.
- **[tray-icon](https://github.com/tauri-apps/tray-icon)** (`0.19`) — System tray icon, tooltip, and native context menu.
- **[qrcode](https://github.com/kennytm/qrcode-rust)** (`0.14`) — Pure Rust Wi-Fi QR matrix encoder.

<br />

---

<p align="center">
  Released under the <strong><a href="LICENSE">GPL-3.0 License</a></strong>.
</p>
