# Murup — Evolution Ledger

## Session 1 — 2026-12-15: Architecture & Initial Build Bootstrap
- **Goal**: Bootstrap Murup v0.1.0 from `Murup Architecture & Engineering Specification.pdf` (WinRT Mobile Hotspot daemon, Win32 DWM Acrylic/Mica frameless Slint UI, 5-language i18n, system tray auto-exit countdown).
- **Environment Observation**: `rustup` had no default toolchain installed; initiated `rustup default stable` (`stable-x86_64-pc-windows-msvc` on VS 2022 Community).
- **Repository Setup**: Initialized Git repository with remote `https://github.com/Crlyzd/murup.git`, GPL-3.0 `LICENSE`, `.gitignore`, `AGENTS.md`, and workspace skills under `.agents/skills/`.
- **Modules Implemented**:
  - `src/config.rs`, `src/error.rs`, `src/single_instance.rs`, `src/main.rs`, `build.rs` — TOML configuration persistence, Windows autostart registration, typed `MurupError`, single-instance Win32 mutex/wake-event guard, Slint build script, and main event loop wiring.
  - `src/tethering/` (`mod.rs`, `manager.rs`, `adapters.rs`, `clients.rs`, `identity.rs`, `power_save.rs`) — COM MTA guard, WinRT `NetworkOperatorTetheringManager` lifecycle, upstream adapter enumeration/selection, connected client roster, Wi-Fi identity/band configuration, and `icssvc` power-saving override.
  - `src/dwm/` (`mod.rs`, `blur.rs`, `drag.rs`) — `HWND` extraction from Slint window, Win32 DWM Acrylic/Mica backdrop & rounded-corner styling, bottom-right work-area positioning, and `WM_NCLBUTTONDOWN(HTCAPTION)` frameless dragging.
  - `src/tray/` (`mod.rs`, `countdown.rs`) — `tray-icon` menu/tooltip management and pause/resume auto-exit countdown timer.
  - `src/ui/` (`mod.rs`, `types.rs`, `qr.rs`, `links.rs`) & `ui/` (`app.slint`, `theme.slint`, `hotspot_tab.slint`, `setelan_tab.slint`, `about_tab.slint`) — Frameless frosted-glass Slint UI, Wi-Fi QR SVG generation, 3-tab navigation (`Hotspot`, `Setelan`, `Babagan & Dhukungan`), and HTTPS `ShellExecuteW` launcher.
  - `src/i18n/` (`mod.rs`, `locales.rs`) — 5-language UI/tray localization (`en`, `id`, `jv-ngoko`, `jv-krama`, `jv-malangan`).
- **Compile & Clippy Resolutions**:
  - Resolved `windows 0.58` feature-gate gaps via dynamic `GetProcAddress` lookup for `DwmExtendFrameIntoClientArea` (`src/dwm/blur.rs`) and `kernel32` FFI declarations for `CreateMutexW`/`CreateEventW` (`src/single_instance.rs`).
  - Added `slint::Global` import for `MurupTheme::get` access in `src/ui/mod.rs` and fixed `HasWindowHandle` temporary borrow lifetime in `src/dwm/blur.rs`.
  - Deduplicated Wi-Fi QR payload formatting in `src/ui/qr.rs` and resolved clippy `manual_unwrap_or_default` and `needless_as_bytes` lints.
- **Phase 5 QA & Governance Audit Results**:
  - `cargo test`: **14 passed, 0 failed**.
  - `cargo clippy --all-targets -- -D warnings`: **0 warnings, 0 errors**.
  - `cargo build --release`: **Succeeded**; `target\release\murup.exe` verified at `11,088,896` bytes (`10.58 MB`).
  - **Production `.unwrap(` / `.expect(` audit**: **0 occurrences** across all `.rs` files under `src/` and `build.rs`.
  - **`unsafe` quarantine audit**: **22 `unsafe` blocks** across Win32/COM FFI helpers (`src/dwm/blur.rs`, `src/dwm/drag.rs`, `src/single_instance.rs`, `src/tethering/manager.rs`, `src/tethering/power_save.rs`, `src/ui/links.rs`), each preceded by an explicit `// SAFETY:` comment.
  - **250-Line Ceiling Audit (RESOLVED)**: Extracted `AppState` and event/snapshot handlers from `src/main.rs` (was 282 lines) into [src/app.rs](src/app.rs) (165 lines), bringing [src/main.rs](src/main.rs) down to 128 lines. All 28 source files (`.rs` and `.slint`) now satisfy the `<= 250` line hard ceiling.
  - **`git status` hygiene**: No temporary planning notes present in the working directory.

## Session 2 — 2026-12-15: Unified `build.ps1` Pipeline & Binary Size Optimization
- **Build Automation**: Created [build.ps1](build.ps1) (225 lines, 0 PowerShell parse errors) with interactive menu + CLI switches (`-Dev`, `-Live` file watcher, `-Check`, `-Build`, `-BuildX64`, `-BuildArm64`, `-BuildAll` / `-All`, `-Patch`/`-Minor`/`-Major`, `-Clean`, `-NoPause`).
- **Size Optimization**: Configured `Cargo.toml` with `slint` `default-features = false` (retaining `std`, `compat-1-2`, `backend-winit`, `renderer-femtovg`, `raw-window-handle-06`), `[profile.release]` (`opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`), `[profile.fast]`, and MSVC linker flags (`/OPT:REF`, `/OPT:ICF`) in `build.ps1`.
- **Verification**:
  - `.\build.ps1 -Check -NoPause`: **14/14 tests passed**, `cargo clippy --all-targets -- -D warnings` clean, governance line-count & zero-`unwrap` audit passed.
  - `.\build.ps1 -BuildX64 -NoPause`: `release\murup-v0.1.0-x64.exe` reduced from `10.58 MB` to **`7.93 MB`** (`SHA256: 7718aef55b2e28a23752bd2a72953d559ec6ddc390096fb83a4d48d7f926738c`).
  - `.\build.ps1 -BuildArm64 -NoPause`: Auto-installed `aarch64-pc-windows-msvc` and built `release\murup-v0.1.0-arm64.exe` at **`7.42 MB`** (`SHA256: 2f57735385ccad2a68a9c2de6017dcf1e01702c95445714384e174d269ac47cc`).

## [MISTAKE] / [CORRECTION] — 2026-12-15: Autonomous Grouped Git Commits
- **Context**: User asked `/architect wrote commit msg`.
- **User Correction**: Pointed to Bukaake and Cathet `AGENTS.md` commit workflows (*"please read the bukaake or cathet agents to know how to act when I asked wrote commit msg"*).
- **Root Cause**: Printed a single monolithic commit message in chat instead of categorizing files by logical subsystem, staging each group independently, and executing `git commit` directly.
- **Corrective Guardrail**: Updated `AGENTS.md` and `.agents/skills/murup-git-governance/SKILL.md` to enforce the Grouped & Staged Autonomous Git Commit Workflow, `[MISTAKE]`/`[CORRECTION]` logging, and the Compilation Invariant.

## Session 3 — 2026-12-15: UI Lifecycle & DWM Interactivity Fixes + QA Audit
- **Root Cause & Fixes**:
  - `--ui` previously invoked `show_flyout` before `slint::run_event_loop_until_quit()` had materialized the underlying `winit` `HWND`, causing early Win32 handle/backdrop setup to fail or be silently discarded.
  - Replaced silent error discards with proper propagation/logging, added Win32 `WS_EX_TRANSPARENT` / `WS_EX_NOACTIVATE` clearing and `SetForegroundWindow` guard in `src/dwm/drag.rs` (`ensure_interactive_window`), and switched client/adapter UI updates to 1s `VecModel` snapshot diffing to avoid unnecessary UI churn.
- **QA & Governance Audit Results**:
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean, `<= 250`-line ceiling and zero `.unwrap()`/`.expect()` audit passed.
  - `unsafe` audit: Verified all `unsafe` blocks in `src/dwm/drag.rs` (2 blocks) and `src/dwm/blur.rs` (7 blocks) have accurate `// SAFETY:` comments.

## Session 4 — 2026-12-15: Drag Release, Dropdown Overlay, Caption Strip & Embedded Icon + QA Audit
- **Root Cause & Fixes**:
  - **Drag pointer-grab release (`src/dwm/drag.rs`)**: `begin_window_drag` now posts a synthetic `WM_LBUTTONUP` via `PostMessageW` after `SendMessageW(WM_NCLBUTTONDOWN, HTCAPTION)` returns, releasing Slint's titlebar `TouchArea` pointer grab after Windows' modal drag loop consumes the hardware mouse-up.
  - **Dropdown z-order & bleed-through (`ui/setelan_tab.slint`, `ui/theme.slint`)**: Refactored `SetelanTab` dropdowns into a root-level `MurupDropdownPopup` (`z: 100`) backed by an opaque `dropdown-bg` surface so expanded menus render above sibling controls without bleed-through.
  - **Duplicate caption buttons (`src/dwm/drag.rs`, `src/dwm/blur.rs`)**: Added `strip_caption_buttons` (invoked from `apply_window_appearance`) to clear `WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX` and apply `SWP_FRAMECHANGED`, eliminating native `-`/`×` buttons behind the custom Slint titlebar.
  - **Embedded `.ico` & taskbar icon (`build.rs`, `src/dwm/drag.rs`)**: Added multi-size `.ico` generation and Windows Kits `rc.exe` resource embedding in `build.rs`, paired with `apply_window_icons` (`LoadImageW` + `WM_SETICON` for `ICON_SMALL` and `ICON_BIG`) in `src/dwm/drag.rs`.
- **QA & Governance Audit Results**:
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean, `<= 250`-line ceiling and zero `.unwrap()`/`.expect()` audit passed.
  - `unsafe` audit: Verified all `unsafe` blocks in `src/dwm/drag.rs` (4 blocks: `ensure_interactive_window`, `begin_window_drag`, `strip_caption_buttons`, `apply_window_icons`) and `src/dwm/blur.rs` (7 blocks) have accurate `// SAFETY:` comments.


