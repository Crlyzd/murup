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

## Session 5 — 2026-12-15: Cross-PC Build Portability, `sccache` Integration & Home PC Toolchain Audit
- **Context & `sccache` / `yoke-derive` Diagnosis**:
  - `D:\BuildTools\Rust\.cargo\config.toml` configures `rustc-wrapper = "sccache"` (`0.10.0`, `SCCACHE_DIR = "D:\\BuildTools\\Rust\\sccache"`, `SCCACHE_CACHE_SIZE = "10G"`, `SCCACHE_SERVER_PORT = "35422"`), while `Cargo.lock` includes `yoke-derive 0.8.4` (proc-macro dependency). Added `-NoSccache` bypass in `build.ps1` (`--config 'build.rustc-wrapper=\"\"'` + clearing `$env:RUSTC_WRAPPER`) so builds can isolate or bypass `sccache` cleanly when wrapper/proc-macro compilation issues occur (`sccache --show-stats` recorded `4` prior compilation failures).
- **Cross-PC Portability Updates (`build.ps1`, `build.rs`)**:
  - **[build.ps1](build.ps1)** (244 lines, 0 PowerShell parse errors): When `D:\BuildTools\Rust\.cargo` exists, sets `CARGO_HOME`, `RUSTUP_HOME`, `SCCACHE_DIR`, and `SCCACHE_SERVER_PORT = "35422"`, redirects `TEMP`/`TMP` to `D:\BuildTools\Rust\.tmp` if not on `D:\`, and prepends/deduplicates `D:\BuildTools\Rust\.cargo\bin` at the front of `PATH`. Added `Invoke-Cargo` helper and `-NoSccache` switch while leaving non-`D:\BuildTools` machines unaffected.
  - **[build.rs](build.rs)** (190 lines): Extended `find_rc_exe` with `WindowsSdkVerBinPath` and `WindowsSdkDir` probing (`find_rc_in_kits_bin`) ahead of the `ProgramFiles(x86)\Windows Kits\10\bin` fallback and `PATH` lookup (`which_rc`) for cross-PC Windows SDK discovery.
- **Home PC `C:` -> `D:\BuildTools` Toolchain & Cache Audit**:
  - Verified stale `C:\Users\kalek` paths do not exist (`Exists=False`): `.cargo`, `AppData\Local\Programs\Python`, `.android`, `.nuget`, `AppData\Local\Android`, `AppData\Local\uv`, `AppData\Local\npm-cache`, `.keras`, `.matplotlib`.
  - Verified User env vars (`CARGO_HOME`, `RUSTUP_HOME`, `SCCACHE_DIR`, `SCCACHE_SERVER_PORT=35422`).
  - Reconstructed fresh `User + Machine` `PATH` and tested `where.exe`:
    - `cargo`, `rustc`, `rustup`, `sccache` -> `D:\BuildTools\Rust\.cargo\bin\*.exe` (0 `C:\` matches).
    - `java` -> `D:\BuildTools\Java\jdk-21.0.13.21-hotspot\bin\java.exe` (0 `C:\` matches).
    - `python` -> Reordered User `Path` so `D:\BuildTools\Python\Python310` and `Scripts` precede `C:\Users\kalek\AppData\Local\Microsoft\WindowsApps`; `where.exe python` now resolves `D:\BuildTools\Python\Python310\python.exe` first (followed only by the Windows built-in `WindowsApps\python.exe` Store alias).
- **QA & Verification Results**:
  - PowerShell syntax check (`Parser::ParseFile` on `build.ps1`): **244 lines**, **0 parse errors**.
  - Line-ceiling & zero-`unwrap`/`expect` audit: All **28** `.rs`/`.slint` files (`build.rs` + `src/` + `ui/`) are `<= 250` lines (max: `ui/setelan_tab.slint` at 250, `src/ui/mod.rs` at 249, `build.rs` at 190); **0** `.unwrap()`/`.expect()` calls across all **23** `.rs` files.
  - `.\build.ps1 -Check -NoPause` (default `sccache` enabled): **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean, governance audit passed.
  - `.\build.ps1 -Check -NoSccache -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean, governance audit passed.
  - `sccache --show-stats` (`SCCACHE_SERVER_PORT=35422`): `sccache 0.10.0` responding at `D:\BuildTools\Rust\sccache` (`777` compile requests, `41` cache hits, `594` cache misses, `6.46 %` hit rate, `8 GiB / 10 GiB` cache size).

## Session 6 — 2026-12-15: Settings Dropdown Redesign, About Heart-Sprout Fix & QA Audit
- **Settings Layout & Dropdown Redesign ([ui/settings_rows.slint](ui/settings_rows.slint), [ui/setelan_tab.slint](ui/setelan_tab.slint), [ui/theme.slint](ui/theme.slint))**:
  - Extracted reusable `MurupDivider`, `MurupToggleRow`, and `MurupSelectRow` primitives into `ui/settings_rows.slint` (100 lines), consolidating Settings into 3 grouped `MurupCard` sections (`c-network`, `c-behavior`, `c-appearance`) in `ui/setelan_tab.slint` (206 lines, down from 250).
  - Updated `MurupSelect` chevron `y` in `ui/theme.slint` (236 lines) to `(parent.height - self.height) / 2` for vertical centering across `30px` row triggers and `32px` standalone selects.
  - Right-aligned `MurupDropdownPopup` (`z: 100`, above `z: 50` dismiss `TouchArea`) using `c-*` + `r-*` + `trigger-y` + `trigger-height` coordinates (downward for Adapter/Medium/Timeout, upward for Language; `280px` popup width for Adapter and `156px` for others).
- **About Tab Heart-Sprout Origin Fix ([ui/about_tab.slint](ui/about_tab.slint))**:
  - Relocated the 8-particle `MiniHeart` pool inside `heart-btn` at `(parent.width / 2, parent.height / 2)` (`z: 90`) so particles emit from the exact geometric center of the vector heart regardless of i18n text width or card wrapping, and tightened the fade-in window (`life > 0.92`) for snappier appearance.
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **29** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy the `<= 250`-line hard ceiling (max: `src/ui/mod.rs` at 249; touched/created UI files: `ui/theme.slint` 236, `ui/about_tab.slint` 212, `ui/setelan_tab.slint` 206, `ui/settings_rows.slint` 100).
  - **Code safety audit**: **0** `.unwrap()`/`.expect()` calls in production `.rs` code; all `unsafe` blocks have explicit `// SAFETY:` comments. No temporary planning notes in `d:\murup` (noted empty untracked directory `d:\murup\35422`).
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean, and line-count/unwrap governance audit passed.

