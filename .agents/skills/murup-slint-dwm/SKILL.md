---
name: murup-slint-dwm
description: >-
  Guides implementation of Murup's frameless frosted-glass Slint UI, Win32 DWM Acrylic/Mica
  backdrop injection, custom window dragging, vector QR rendering, and system tray countdown.
  Use when implementing or debugging ui/, src/ui/, src/dwm/, or src/tray/.
---

# Murup Slint & DWM Frosted UI Skill

## Scope
Applies to `ui/`, `src/ui/`, `src/dwm/`, and `src/tray/`. Every file must stay **under 250 lines**, with **zero `unwrap()`/`expect()`** in runtime paths, and all `unsafe` blocks quarantined to `src/dwm/` (or Win32 FFI helpers) with `// SAFETY:` comments.

## Borderless Transparent Blur Architecture
1. **Slint Root Window (`ui/app.slint`)**:
   - Set `no-frame: true;` on the root `Window`.
   - Set `background: #00000000;` (or a subtle 10% translucent dark tint) to prevent opaque software backbuffer clearing.
2. **HWND Extraction (`src/dwm/blur.rs`)**:
   - Obtain the window handle via `raw-window-handle` (`window.window_handle()` -> `RawWindowHandle::Win32(handle)` -> `HWND(handle.hwnd.get() as _)`).
3. **DWM Backdrop & Rounded Corners**:
   - Call `DwmSetWindowAttribute` with:
     - `DWMWA_SYSTEMBACKDROP_TYPE` (value `3` for Acrylic, `2` for Mica).
     - `DWMWA_WINDOW_CORNER_PREFERENCE` = `DWMWCP_ROUND`.
   - Gracefully degrade (log warning, do not panic) on Windows 10 builds where `DWMWA_SYSTEMBACKDROP_TYPE` is unsupported.
4. **Custom Window Dragging**:
   - Implement a top titlebar `TouchArea` in Slint that triggers a Rust callback.
   - In Rust, call `ReleaseCapture()` and `SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0))`.

## UI Structure (Three-Tab Layout)
- **Tab 1 — `Hotspot` (Main Feature)**:
  - Master Hotspot Toggle, Network Identity Card (SSID, Passphrase, 2.4 GHz / 5 GHz band with inline edit), Embedded Vector QR Code, and Live Connected Client Roster (`"X of Y"`, Hostname, IP, MAC).
- **Tab 2 — `Setelan` (Settings)**:
  - Source Adapter selector, Broadcasting Medium selector (`Wi-Fi` / `Bluetooth`), Power-Saving Override toggle, Start with Windows (`HKCU\...\Run`) toggle, Tray Auto-Exit Timeout, Appearance (`Acrylic` / `Mica`, `Dark` / `Light`), and 5-Language selector (`English`, `Bahasa Indonesia`, `Jawa Ngoko`, `Jawa Krama`, `Jawa Malangan`).
- **Tab 3 — `Babagan & Dhukungan` (About & Community Support)**:
  - Hero Badge (`Murup v0.1.0 (x64)`), Author Attribution (`"Made with ❤️ by Kaleksanan Bagus"`), GitHub & Docs links, Sponsorship buttons (`Saweria`, `Ko-fi`), and Bug Reporter + runtime telemetry (`Slint Native • Rust WinRT • DWM Mica`).

## System Tray & Auto-Terminating Daemon (`src/tray/`)
- On launch: activate tethering engine and register the tray icon showing active countdown. Interactive launches (`murup.exe` or `--ui`) open the flyout immediately, whereas Windows sign-in autostart (`--tray`, or `--autostart`/`--background`) stays hidden in the tray and exits cleanly after the configured timeout (e.g. 3 minutes) unless the interactive flyout is opened.
