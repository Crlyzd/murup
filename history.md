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

## Session 7 — 2026-12-15: Compact `460×520` Layout Refactor, Password Eye Toggle, About Telemetry Footnote & QA Audit
- **Compact `460×520` Window & Tab Compaction ([ui/app.slint](ui/app.slint), [ui/hotspot_tab.slint](ui/hotspot_tab.slint), [ui/setelan_tab.slint](ui/setelan_tab.slint), [ui/settings_rows.slint](ui/settings_rows.slint), [src/ui/mod.rs](src/ui/mod.rs))**:
  - Reduced `MainWindow` height (`ui/app.slint`, 191 lines) and `DEFAULT_HEIGHT_PX` (`src/ui/mod.rs`, 248 lines) from `610` to `520` (`460×520` compact flyout), tightening outer padding/spacing (`12px` / `10px`), titlebar/tab-bar heights (`36px`), `SetelanTab` (`206` lines) / `settings_rows.slint` (`100` lines) row heights (`MurupToggleRow` `55px`, `MurupSelectRow` `50px`, `c-appearance` top row `68px`), and `HotspotTab` (`237` lines) card/QR proportions (`60px` master card, `188px` identity/QR card, `126px` QR container).
  - Removed `telemetry_text()` from `src/ui/types.rs` (100 lines) and `set_telemetry_label` from `src/ui/mod.rs` now that runtime telemetry is rendered solely inside `AboutTab` via `backdrop-index`.
- **Password Reveal Toggle ([ui/hotspot_tab.slint](ui/hotspot_tab.slint))**:
  - Added `show-pass` state and an inline `22×28px` vector `Path` eye / eye-off `TouchArea` toggle inside the read-only password field (`HotspotTab`), switching between masked `"••••••••••••"` and plaintext `root.password`.
- **About Hero & Borderless Chip/Droplet Footnote ([ui/about_tab.slint](ui/about_tab.slint))**:
  - Compacted `AboutTab` (239 lines) hero/link/support cards (`54×54px` accent-bordered flame badge, `50px` repo/docs card, `114px` support card) and replaced the global/card footer with an About-only borderless `20px` telemetry footnote row featuring vector chip (`Slint Native • Rust WinRT`) and droplet (`DWM Acrylic` / `DWM Mica`) icons.
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **29** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy the `<= 250`-line hard ceiling (`0` files over 250; max: `src/ui/mod.rs` `248`, `src/i18n/locales.rs` `247`, `src/tethering/mod.rs` `244`, `ui/about_tab.slint` `239`, `ui/hotspot_tab.slint` `237`, `ui/theme.slint` `236`, `ui/setelan_tab.slint` `206`, `ui/app.slint` `191`, `src/ui/types.rs` `100`, `ui/settings_rows.slint` `100`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls across all **23** `.rs` files (`build.rs` + `src/`); all **25** `unsafe` blocks (`src/dwm/blur.rs`: `7`, `src/dwm/drag.rs`: `4`, `src/single_instance.rs`: `10`, `src/tethering/manager.rs`: `2`, `src/tethering/power_save.rs`: `1`, `src/ui/links.rs`: `1`) have explicit `// SAFETY:` comments (plus `2` `unsafe extern "system" fn` type aliases in `src/dwm/blur.rs`). `git status` shows only the 7 modified UI/controller files (no temporary planning notes).
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy` clean (`0` warnings, `0` errors), and `[Check 3/3]` line-count & zero-`unwrap`/`expect` governance audit passed.

## Session 8 — 2026-12-15: Equal-Width Tab Bar, 42/30/28 Client Roster, Crisp Eye Toggle, Bukaake About & Heart Sprout + QA Audit
- **Equal-Width Tab Bar ([ui/app.slint](ui/app.slint))**:
  - Updated the 3-tab selector inside the `36px` bar (`padding: 3px`, `spacing: 4px`) to `width: (parent.width - 14px) / 3` with `overflow: elide` so `Hotspot`, `Setelan`, and `Babagan & Dhukungan` share equal `1/3` widths regardless of localized string length.
- **Proportional `42/30/28` Client Roster & Crisp `16px` Dot-Pupil Eye Toggle ([ui/hotspot_tab.slint](ui/hotspot_tab.slint))**:
  - Replaced fixed column spacing with proportional `(parent.width - 24px) * 0.42` (Hostname), `0.30` (IP), and `0.28` (MAC, right-aligned) widths matching the `padding-left: 6px; padding-right: 6px; spacing: 6px` formula across both the header `HorizontalLayout` and the `Flickable` client rows (`Rectangle` row `width` bound to `content-width` = `flickable.width`, zero binding loops verified in generated `app.rs`).
  - Refined the password reveal toggle (`eye-ta`, `22×28px`) to a crisp `16×16px` vector almond eye (`stroke-width: 1.3px`, `M4 4 L20 20` slash when visible) with a centered `4×4px` circular dot pupil (`border-radius: 2px`) when masked.
- **Bukaake-Style Unboxed About Hero, Divided Action Card & Cubic-Out `MiniHeart` Sprout ([ui/about_tab.slint](ui/about_tab.slint))**:
  - Adopted an unboxed Bukaake-style hero (`vertical-stretch: 1`, `46×46px` circular accent-soft flame badge, `Murup` + vertically centered `84×20px` `v0.1.0 (x64)` pill using default sans with `letter-spacing: 0.3px` so `v` and `0` never collide, `340px` wrapped description, and `heart-btn` attribution row) paired with a consolidated `156px` divided `MurupCard` (`54px` Support Dev + Saweria/Ko-fi, `1px` `MurupDivider`, `50px` equal-width `50/50` GitHub/Docs pills, `1px` `MurupDivider`, `50px` Bug Report), `10px` spacer, and `20px` borderless telemetry footnote (`404px` total tab height budget inside `460×520` `MainWindow`).
  - Updated `MiniHeart` particle physics to Bukaake cubic-out easing (`age = 1.0 - life`, `ease = 1.0 - (1.0 - age)^3`, scale `0.6 + 0.75 * ease`, smooth fade `opacity`) emitting 2 hearts per click in round-robin pairs from `heart-btn` center `(parent.width / 2, parent.height / 2)` (`z: 90`).
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **29** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy the `<= 250`-line hard ceiling (`0` files over 250; max: `src/ui/mod.rs` `248`, `src/i18n/locales.rs` `247`, `ui/hotspot_tab.slint` `245`, `src/tethering/mod.rs` `244`, `ui/theme.slint` `239`, `src/dwm/blur.rs` `232`, `ui/about_tab.slint` `228`, `ui/setelan_tab.slint` `206`, `ui/app.slint` `191`, `build.rs` `190`, `src/dwm/mod.rs` `8`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls across all **23** `.rs` files (`build.rs` + `src/`); all **25** `unsafe` blocks (`src/dwm/blur.rs`: `7`, `src/dwm/drag.rs`: `4`, `src/single_instance.rs`: `10`, `src/tethering/manager.rs`: `2`, `src/tethering/power_save.rs`: `1`, `src/ui/links.rs`: `1`) have explicit `// SAFETY:` comments (plus `2` `unsafe extern "system" fn` type aliases in `src/dwm/blur.rs`). `git status` shows only modified tracked files (`history.md`, `src/dwm/{blur,mod}.rs`, `src/ui/{mod,types}.rs`, `ui/{about_tab,app,hotspot_tab,setelan_tab,settings_rows,theme}.slint`) with zero temporary planning files.
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy` clean (`0` warnings/errors), and `[Check 3/3]` line-count & zero-`unwrap`/`expect` governance audit passed.

## Session 9 — 2026-12-15: Theme/Backdrop Pill Flash & `SetelanTab` Text-Shift Fix
- **Root Cause & Fixes ([ui/theme.slint](ui/theme.slint), [ui/setelan_tab.slint](ui/setelan_tab.slint), [src/dwm/blur.rs](src/dwm/blur.rs), [src/dwm/mod.rs](src/dwm/mod.rs), [src/ui/mod.rs](src/ui/mod.rs))**:
  - **Pill white/black flash on theme/backdrop switch**: Removed `animate background { duration: 120ms; }` on `MurupPillButton` (`ui/theme.slint`) so background and text colors switch atomically without interpolating across translucent dark/light tints, and split `update_window_appearance` (`src/dwm/blur.rs`, `src/dwm/mod.rs`) from `apply_window_appearance` so `refresh_appearance` / re-show (`src/ui/mod.rs`) updates only `DWMWA_USE_IMMERSIVE_DARK_MODE` and `DWMWA_SYSTEMBACKDROP_TYPE` without re-calling `DwmExtendFrameIntoClientArea` or `strip_caption_buttons`.
  - **`Dark`/`Light` text shift on backdrop toggle**: Replaced `horizontal-stretch: 1` with deterministic `50/50` widths (`(parent.width - 36px) / 2` columns and `(parent.width - 6px) / 2` pills) in `SetelanTab` (`ui/setelan_tab.slint`) and locked `MurupPillButton` `Text` to constant `font-weight: 600` inside `x: 6px; width: parent.width - 12px; height: parent.height;` (`ui/theme.slint`) so switching `Acrylic` ↔ `Mica` never redistributes sibling pill widths or shifts text baselines.
- **Verification**: `.\build.ps1 -Check -NoPause` exited `0` (**14 passed, 0 failed** in `cargo test`, **0** clippy warnings, **29/29** files `<= 250` lines, **0** `.unwrap()`/`.expect()`).

## Session 10 — 2026-12-15: See-Through Acrylic, Mica Alt (`4`), Cancel Edit & Javanese Locale Split + QA Audit
- **See-Through Acrylic & Mica Alt Calibration ([src/config.rs](src/config.rs), [src/dwm/blur.rs](src/dwm/blur.rs), [src/ui/mod.rs](src/ui/mod.rs), [ui/theme.slint](ui/theme.slint), [ui/setelan_tab.slint](ui/setelan_tab.slint), [ui/about_tab.slint](ui/about_tab.slint))**:
  - Replaced `BackdropMode::Mica` with `BackdropMode::MicaAlt` (`#[serde(alias = "mica")]` for backwards-compatible `config.toml` deserialization) in `src/config.rs` (`139` lines), mapped to `DWM_BACKDROP_MICA_ALT = 4` (`DWMSBT_TABBEDWINDOW`) in `src/dwm/blur.rs` (`232` lines), and lowered `apply_win10_acrylic_fallback` `gradient_color` alpha to `0x4816_161C` (Dark) / `0x55F2_F2F7` (Light).
  - Updated Settings pill label (`ui/setelan_tab.slint`, `206` lines) to `"Mica Alt"` and About telemetry label (`ui/about_tab.slint`, `228` lines) to `"DWM Mica Alt"`.
  - Added `MurupTheme.is-acrylic` (`ui/theme.slint`, `241` lines) synced via `UiController::sync_theme` (`src/ui/mod.rs`, `244` lines) across `refresh_appearance`, `show_flyout`, and `apply_snapshot`, calibrating translucent `window-tint`, `window-border`, `card-bg`, `card-border`, and `input-bg` tokens for Acrylic vs. Mica Alt while keeping `dropdown-bg` and the QR `#ffffff` backing opaque.
- **Cancel Edit Flow & Javanese Locale Split ([ui/hotspot_tab.slint](ui/hotspot_tab.slint), [src/i18n/mod.rs](src/i18n/mod.rs), [src/i18n/locales.rs](src/i18n/locales.rs), [src/i18n/locales_jv.rs](src/i18n/locales_jv.rs), [src/ui/types.rs](src/ui/types.rs))**:
  - Split `JV_NGOKO`, `JV_KRAMA`, and `JV_MALANGAN` out of `src/i18n/locales.rs` (`109` lines) into `src/i18n/locales_jv.rs` (`145` lines) to preserve the 250-line ceiling while adding `cancel_label` across all 5 languages (`"Cancel"` for EN; `"Batal"` for ID, JV Ngoko, JV Krama, JV Malangan) in `src/i18n/mod.rs` (`107` lines, with `!t.cancel_label.is_empty()` test assertion) and `src/ui/types.rs` (`101` lines).
  - Added the `Cancel` `MurupPillButton` (`58×24px`) beside `Save` (`56×24px`) in `ui/hotspot_tab.slint` (`246` lines) during `root.editing`, resetting `root.editing = false` without invoking the WinRT backend.
- **About Hero Version Pill Alignment ([ui/about_tab.slint](ui/about_tab.slint))**:
  - Removed the `VerticalLayout { alignment: center; }` wrapper around the `v0.1.0 (x64)` pill inside the `24px` hero `HorizontalLayout` (`ui/about_tab.slint`, `225` lines) and positioned the `20px` pill directly at `y: 3px` so its centerline aligns cleanly with the `"Murup"` wordmark.
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **30** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy the `<= 250`-line hard ceiling (`0` files over 250; changed/new files: `ui/hotspot_tab.slint` `246`, `src/ui/mod.rs` `244`, `ui/theme.slint` `241`, `src/dwm/blur.rs` `232`, `ui/about_tab.slint` `225`, `ui/setelan_tab.slint` `206`, `src/i18n/locales_jv.rs` `145`, `src/config.rs` `139`, `src/i18n/locales.rs` `109`, `src/i18n/mod.rs` `107`, `src/ui/types.rs` `101`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls in production code; every `unsafe` block across `src/` has an explicit `// SAFETY:` comment; no temporary planning files in `d:\murup`.
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean (`0` warnings/errors), and `[Check 3/3]` line-count & zero-`unwrap`/`expect` governance audit passed.

## Session 11 — 2026-12-15: Synchronized Light/Dark & DWM Backdrop Switching + QA Audit
- **Root Causes Diagnosed**:
  1. **0–150 ms Split-Brain Desync**: `ui/setelan_tab.slint` mutated `MurupTheme.is-dark` directly inside button `clicked` handlers while `src/main.rs` queued `UiAction` over an `mpsc::channel` drained only every 150 ms by `poll_timer`, causing Slint to render translucent frames with the new palette over the old DWM backdrop.
  2. **Redundant `DWMWA_SYSTEMBACKDROP_TYPE` Re-Application**: `update_window_appearance` (`src/dwm/blur.rs`) unconditionally re-applied `DWMWA_SYSTEMBACKDROP_TYPE` on theme-only switches and window re-shows even when `BackdropMode` had not changed.
  3. **Synchronous Config Save Before Visual Update & Missing No-Op Guards**: `handle_ui_action` (`src/app.rs`) persisted `config.toml` before calling `refresh_appearance` and did not short-circuit repeated clicks on the already-active theme or backdrop.
- **Fixes Applied**:
  - **[ui/setelan_tab.slint](ui/setelan_tab.slint)** (`200` lines): Removed direct `MurupTheme.is-dark = true/false;` mutations in `strings.theme-dark` / `strings.theme-light` `clicked` handlers so Rust updates Slint palette and DWM attributes together.
  - **[src/main.rs](src/main.rs)** (`142` lines): Wired `ui.wire_callbacks` directly to `Rc<RefCell<AppState>>` using `try_borrow_mut()` to dispatch `handle_ui_action` synchronously on the UI thread at `t = 0 ms`, keeping `action_tx` / `action_rx` in `poll_timer` as a re-entrant borrow fallback.
  - **[src/dwm/blur.rs](src/dwm/blur.rs)** (`248` lines) & **[src/dwm/mod.rs](src/dwm/mod.rs)** (`8` lines): Added `update_window_appearance_delta` and `SYSTEM_BACKDROP_SUPPORTED: AtomicBool` so theme-only toggles skip `DWMWA_SYSTEMBACKDROP_TYPE` on Windows 11 while still refreshing `apply_win10_acrylic_fallback` on Windows 10; removed unused `update_window_appearance` re-export and `#[allow(unused_imports)]` from `src/dwm/mod.rs`.
  - **[src/ui/mod.rs](src/ui/mod.rs)** (`244` lines): Added `last_dwm_appearance: Option<(BackdropMode, bool)>` and `apply_dwm_delta` in `UiController` (populated in `ensure_window_configured`, checked in `refresh_appearance` and `show_flyout`), plus `self.window.window().request_redraw()` in `refresh_appearance`.
  - **[src/app.rs](src/app.rs)** (`181` lines): Added early-return no-op guards to `UiAction::SelectBackdrop` and `UiAction::SelectTheme`, and moved `st.cfg.save()` after `refresh_appearance` and `sync_ui_snapshot`.
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **30** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) are `<= 250` lines (`0` violations; max: `src/dwm/blur.rs` `248`, `ui/hotspot_tab.slint` `246`, `src/ui/mod.rs` `244`, `src/tethering/mod.rs` `244`, `ui/theme.slint` `241`, `ui/about_tab.slint` `225`, `ui/setelan_tab.slint` `200`, `src/app.rs` `181`, `src/main.rs` `142`, `src/dwm/mod.rs` `8`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls across all `.rs` files (`src/` + `build.rs`); all **25** `unsafe` blocks (`src/single_instance.rs`: `10`, `src/dwm/blur.rs`: `7`, `src/dwm/drag.rs`: `4`, `src/tethering/manager.rs`: `2`, `src/tethering/power_save.rs`: `1`, `src/ui/links.rs`: `1`) have explicit `// SAFETY:` comments (plus `2` `unsafe extern "system" fn` type aliases in `src/dwm/blur.rs`). `git status` shows only tracked modified files with zero temporary planning files.
  - `.\build.ps1 -Check -NoPause`: Exited `0` (**14 passed, 0 failed** in `cargo test`, `cargo clippy --all-targets -- -D warnings` clean with `0` warnings/errors, and `[Check 3/3]` governance audit passed).

## Session 12 — 2026-12-15: `build.ps1` Dev Mode & Live Watch Pipeline Fixes + QA Audit
- **Root Causes Diagnosed**:
  1. **Live Watch (`Invoke-LiveWatch`) PowerShell Scope Isolation**: `Register-ObjectEvent ... -Action { $script:dirty = $true }` ran inside a dynamic module scope isolated from `build.ps1`, leaving `$dirty` permanently `False` on Windows PowerShell 5.1; watchers also omitted `Renamed`/`Deleted` events (atomic editor saves) and root `build.rs` / `Cargo.toml`.
  2. **Dev Mode (`Invoke-DevMode`) Blocking on Tray-Resident Process**: `cargo run -- --ui` blocked synchronously while closing (`×`) Murup hid the window to the system tray instead of exiting, trapping the terminal and colliding with `SingleInstanceGuard` (`Local\Murup_SingleInstance_Mutex`) on secondary launches.
  3. **Process Lock Race (`Stop-ActiveProcesses`)**: `Stop-Process -Force` returned immediately without waiting for `murup.exe` exit/file-handle release before `cargo build` linked `target\debug\murup.exe`.
- **Fixes Applied ([build.ps1](build.ps1))**:
  - Updated `Stop-ActiveProcesses` to call `$p.WaitForExit(3000)` after `Stop-Process -Force`, and extracted shared `Start-MurupDebug` (`Start-Process -NoNewWindow -PassThru`).
  - Refactored `Invoke-LiveWatch` (plus `Clear-LiveWatchEvents`) to use `Register-ObjectEvent` without `-Action` across `src\` (`*.rs`), `ui\` (`*.slint`), `build.rs`, and `Cargo.toml` (`Changed`/`Created`/`Renamed`/`Deleted`, `NotifyFilter = FileName, LastWrite, Size`), draining queued `MurupLive_*` events via `Get-Event`/`Remove-Event` with 400 ms debounce, `[Q]`/`[Escape]` menu exit, ordered watcher enable/disable, and `finally` handle/process cleanup.
  - Refactored `Invoke-DevMode` into a non-blocking debug loop with `[Console]::IsInputRedirected`-guarded `[R]` rebuild/relaunch (draining buffered keys and handling build failures via `$waitingForRetry`), `[Q]`/`[Escape]`/`Ctrl+C` handle/process cleanup, and natural process exit detection.
- **Verification**:
  - PowerShell 5.1 AST parse (`Parser::ParseFile` on `build.ps1`): **0** syntax errors (`321` lines).
  - Live Watch end-to-end test (`.\build.ps1 -Live -NoPause`): Initial build (`PID 9964`) -> `LastWriteTime` update on `src\error.rs` -> detected change, rebuilt, and relaunched (`PID 28084`) with exit `0`.
  - Dev Mode startup test (`.\build.ps1 -Dev -NoPause` with redirected stdin): Built and launched (`PID 27856`, `DEV_ALIVE=True`) without console-input errors.
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean (`0` warnings/errors), and `[Check 3/3]` line-ceiling & zero-`unwrap`/`expect` audit passed.

## Session 13 — 2026-12-15: About Footnote Processor Icon & Typography Crispness Fix
- **Root Cause**:
  - In `ui/about_tab.slint`, the `12×12px` CPU chip `Path` (`24×24` viewbox, pins at `9` and `15`) rasterized on half-pixel coordinates with `0.9px` effective stroke, visually merging the pins into the body.
  - The `"Slint Native • Rust WinRT"` and `"DWM Mica Alt"`/`"DWM Acrylic"` labels used `font-family: "Consolas"; font-size: 10.5px;`, causing thin strokes (`DWM`, `Mica`, `Slint`) to smear/merge in Slint's `femtovg` renderer.
- **Fixes Applied ([ui/about_tab.slint](ui/about_tab.slint))**:
  - Replaced the chip `Path` with a `14×14px` pixel-grid-aligned `14×14` viewbox (`stroke-width: 1.1px`, `y: 4px`, `spacing: 3px`) and tightened the droplet `Path` to a `10×14px` (`10×14` viewbox, `stroke-width: 1.1px`, `y: 4px`, `spacing: 3px`) teardrop so both footnote icons align vertically with cap height and sit tightly beside their labels.
  - Switched both footnote labels from `Consolas` `10.5px` to default UI sans at `font-size: 11px; font-weight: 500;`.
  - Enlarged the interactive author heart from `14px` to `16px` inside `heart-btn` (`width: 16px`, row `spacing: 3px`) to tighten horizontal spacing with `made-with` / `made-by`.
- **Verification**:
  - `.\build.ps1 -Check -NoPause`: **14 passed, 0 failed** (`cargo test`), `cargo clippy --all-targets -- -D warnings` clean (`0` warnings/errors), and `[Check 3/3]` `<= 250`-line (`ui/about_tab.slint`: `225` lines) & zero-`unwrap`/`expect` audit passed.

## Session 14 — 2026-12-15: Unified Flame Tray/App Icon, Lazy `MainWindow` RAM Trim, Snapshot Diffing & Modular Split + QA Audit
- **Unified Rounded-Square Flame Icon ([src/tray/icon.rs](src/tray/icon.rs), [src/tray/mod.rs](src/tray/mod.rs), [build.rs](build.rs))**:
  - Extracted shared 4x4-supersampled rounded-square flame badge rasterizer into `src/tray/icon.rs` (`146` lines), sampling the exact `ui/app.slint` / `ui/about_tab.slint` SVG cubic Bézier path (`build_flame_polygon`) inside an upright `24×24` viewBox (`CORNER_RATIO = 7/26`, `#1E1612` badge, `#FF7A1A` flame).
  - Reused `render_badge_rgba` from both `src/tray/mod.rs` (`120` lines, `create_flame_icon` at `32×32`) and `build.rs` (`171` lines, `build_multi_size_ico(&[16, 32, 48, 256])` with `dim = 0` for `256` and bottom-up 32-bit BGRA BMP DIBs), removing duplicated flame rendering code from `build.rs`.
- **Lazy `MainWindow`, Working-Set Trim & Modular UI/DWM Split ([src/ui/mod.rs](src/ui/mod.rs), [src/ui/snapshot.rs](src/ui/snapshot.rs), [src/ui/callbacks.rs](src/ui/callbacks.rs), [src/ui/qr.rs](src/ui/qr.rs), [src/dwm/mod.rs](src/dwm/mod.rs), [src/dwm/blur.rs](src/dwm/blur.rs), [src/dwm/position.rs](src/dwm/position.rs), [src/dwm/memory.rs](src/dwm/memory.rs), [src/app.rs](src/app.rs), [src/main.rs](src/main.rs))**:
  - Deferred `MainWindow::new()` until `open_flyout` / `show_flyout` (`ensure_window_created`), keeping `pending_lang` and `on_action` buffered until window instantiation, computing pre-show `set_position` via `compute_bottom_right_coords`, and running `ensure_window_configured` on materialization.
  - Extracted `src/ui/snapshot.rs` (`89` lines, field-level `UiSnapshot` diffing + `last_qr_creds`-gated `qr::render_wifi_qr_image`) and `src/ui/callbacks.rs` (`61` lines), bringing `src/ui/mod.rs` down to `224` lines (`update_countdown` fast-path updates only `status_countdown` when visible and syncs `last_snapshot` so reopen stays consistent).
  - Extracted `src/dwm/position.rs` (`60` lines) and `src/dwm/memory.rs` (`10` lines, `trim_working_set()` via `SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX)` invoked on `hide_flyout`) out of `src/dwm/blur.rs` (`198` lines) and re-exported them in `src/dwm/mod.rs` (`11` lines).
  - Tightened `src/ui/qr.rs` (`94` lines) to direct `SharedPixelBuffer::<Rgb8Pixel>` integer-scaled rasterization (`QUIET_ZONE_MODULES = 2`, `TARGET_MIN_PX = 140`, `.max(3)`), and updated `src/tethering/mod.rs` (`249` lines) with `emit_if_changed` snapshot deduplication alongside `src/app.rs` (`195` lines) and `src/main.rs` (`144` lines).
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **35** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy `<= 250` lines (`0` violations; max: `src/tethering/mod.rs` `249`, `ui/hotspot_tab.slint` `246`, `ui/theme.slint` `241`, `ui/about_tab.slint` `225`, `src/ui/mod.rs` `224`, `src/dwm/blur.rs` `198`, `src/app.rs` `195`, `ui/app.slint` `191`, `build.rs` `171`, `src/tray/icon.rs` `146`, `src/main.rs` `144`, `src/tray/mod.rs` `120`, `src/ui/qr.rs` `94`, `src/ui/snapshot.rs` `89`, `src/ui/callbacks.rs` `61`, `src/dwm/position.rs` `60`, `src/dwm/mod.rs` `11`, `src/dwm/memory.rs` `10`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls across all `.rs` files (`build.rs` + `src/`); all **26** `unsafe` blocks (`src/single_instance.rs`: `10`, `src/dwm/blur.rs`: `5`, `src/dwm/drag.rs`: `4`, `src/dwm/position.rs`: `2`, `src/tethering/manager.rs`: `2`, `src/dwm/memory.rs`: `1`, `src/tethering/power_save.rs`: `1`, `src/ui/links.rs`: `1`) have explicit `// SAFETY:` comments (plus `2` `unsafe extern "system" fn` type aliases in `src/dwm/blur.rs`).
  - `.\build.ps1 -Check -NoPause`: Exited `0` (**15 passed, 0 failed** in `cargo test`, `cargo clippy` clean with `0` warnings/errors, and `[Check 3/3]` line-count & zero-`unwrap`/`expect` governance audit passed).
  - **Pending Manual Verification**: Release build (`.\build.ps1 -BuildX64`) and runtime Task Manager idle/tray-hidden RAM measurement remain for manual verification.

## Session 15 — 2026-12-15: Active Pill, Author Link & About Hero Hover States
- **UI Hover Refinements ([ui/theme.slint](ui/theme.slint), [ui/about_tab.slint](ui/about_tab.slint))**:
  - Updated `MurupPillButton` (`ui/theme.slint`) so active buttons (e.g. `Saweria`, active toggles) transition to `MurupTheme.accent-hover` (`#ff923f`) on `ta.has-hover`.
  - Added `author-ta` hover feedback on the `Kaleksanan Bagus` attribution link (`ui/about_tab.slint`), switching text to `MurupTheme.accent-hover` with a `1px` bottom underline on hover.
  - Added `hero-ta` hover feedback on the `46×46px` About hero flame badge (`ui/about_tab.slint`), animating a subtle `1.12×` flame scale, `MurupTheme.accent-hover` fill, `#ff7a1a42` badge tint, and `1px` `MurupTheme.accent` border.
- **Verification**:
  - `.\build.ps1 -Check -NoPause`: Exited `0` (**15 passed, 0 failed** in `cargo test`, `cargo clippy` clean with `0` warnings/errors, and `[Check 3/3]` `<= 250`-line & zero-`unwrap`/`expect` governance audit passed).

## Session 16 — 2026-12-15: Hotspot Toggle Spam Protection & State Sync + QA Audit
- **Root Causes Diagnosed**:
  1. **Optimistic Switch Flip & Unbounded Queue Buildup**: `HotspotTab`'s `MurupSwitch` mutated `root.checked` immediately on every click and dispatched unsequenced `TetheringCommand::Start`/`Stop` requests (`src/app.rs`), allowing rapid clicks (or tray toggles) to queue redundant WinRT `StartTetheringAsync`/`StopTetheringAsync` calls and desync the UI switch from actual Windows Mobile Hotspot operational state.
  2. **Stale Snapshot Overwrite**: In-flight startup or periodic snapshots lacked a monotonic toggle sequence acknowledgement, risking premature UI state flips before the WinRT worker processed the user's request.
- **Fixes Applied**:
  - **Monotonic `ToggleGate` & Dispatch Guard ([src/app.rs](src/app.rs), [src/main.rs](src/main.rs))**: Added `ToggleGate` (`begin`, `ack`, `is_busy`) in `src/app.rs` (`248` lines) and `request_hotspot_toggle` (shared by `TrayAction::ToggleHotspot` and `UiAction::ToggleHotspot`, also extracting `apply_appearance`), blocking concurrent toggles while `pending_seq.is_some()` and releasing `pending_seq` on `tethering.send(...)` error. `src/main.rs` (`147` lines) calls `st.toggle_gate.ack(snap.ack_toggle_seq)` before syncing snapshots.
  - **Worker Split & Command Coalescing ([src/tethering/mod.rs](src/tethering/mod.rs), [src/tethering/worker.rs](src/tethering/worker.rs))**: Extracted the MTA worker loop into `src/tethering/worker.rs` (`247` lines), keeping `src/tethering/mod.rs` at `102` lines. Added `TetheringCommand::SetHotspot { active, seq }` and `TetheringSnapshot.ack_toggle_seq`, `coalesce_commands` (collapses queued `SetHotspot` commands to the latest `active` intent with `max(seq)`, deduplicates `Refresh`, preserves ordering around `SelectAdapter`/`SetMedium`, and returns `None` on `Shutdown`), and ensured `ack_toggle_seq = ack_toggle_seq.max(seq)` updates on both WinRT success and failure.
  - **Non-Optimistic Busy Switch & UI Types Split ([ui/types.slint](ui/types.slint), [ui/theme.slint](ui/theme.slint), [ui/hotspot_tab.slint](ui/hotspot_tab.slint), [ui/app.slint](ui/app.slint), [src/ui/types.rs](src/ui/types.rs), [src/ui/snapshot.rs](src/ui/snapshot.rs))**: Extracted `UiStrings` and `ClientRow` into `ui/types.slint` (`50` lines) to keep `ui/theme.slint` (`206` lines) concise; added `enabled` (`opacity: 0.6` when disabled) and `auto-toggle` properties to `MurupSwitch`; wired `hotspot-busy` through `UiSnapshot` (`src/ui/types.rs` `102`, `src/ui/snapshot.rs` `90`), `ui/app.slint` (`193`), and `ui/hotspot_tab.slint` (`249`, with `enabled: !root.hotspot-busy; auto-toggle: false;` so `hotspot-active` updates solely from backend snapshots).
- **QA & Governance Audit Results**:
  - **Line-ceiling audit**: All **37** `.rs` and `.slint` files (`build.rs` + `src/` + `ui/`) satisfy `<= 250` lines (`0` violations; touched/created files: `ui/hotspot_tab.slint` `249`, `src/app.rs` `248`, `src/tethering/worker.rs` `247`, `ui/theme.slint` `206`, `ui/app.slint` `193`, `src/main.rs` `147`, `src/tethering/mod.rs` `102`, `src/ui/types.rs` `102`, `src/ui/snapshot.rs` `90`, `ui/types.slint` `50`).
  - **Code safety & `git status` audit**: **0** `.unwrap()` / `.expect()` calls across all `.rs` files (`build.rs` + `src/`); **0** new `unsafe` blocks introduced (all **26** existing `unsafe` blocks across `src/` retain explicit `// SAFETY:` comments, plus `2` `unsafe extern "system" fn` type aliases in `src/dwm/blur.rs`). `git status` shows only the 8 modified tracked files and 2 new source files (`src/tethering/worker.rs`, `ui/types.slint`) with no temporary planning files.
  - `.\build.ps1 -Check -NoPause`: Exited `0` (**19 passed, 0 failed** in `cargo test` including `toggle_gate_blocks_duplicates_and_ignores_stale_acks` and 3 `worker::tests`, `cargo clippy --all-targets -- -D warnings` clean with `0` warnings/errors, and `[Check 3/3]` line-count & zero-`unwrap`/`expect` governance audit passed).

