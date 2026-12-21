# Murup Project — AI Agent Operating Charter & Governance

This file defines mandatory rules for all AI agents working in the **Murup** repository, derived from `Murup Architecture & Engineering Specification.pdf`.

## 1. Architectural & Code Mandates

- **Anti-Monolithic Ceiling**: Hard ceiling of **250 lines per source file** (`.rs`, `.slint`). Never generate monolithic scripts. Decouple logic cleanly into dedicated modules:
  - `src/tethering/` — WinRT Mobile Hotspot engine, adapter/medium selection, power-saving override, client roster, network identity.
  - `src/tray/` — System tray icon, active countdown display, flyout toggle, context menu.
  - `src/dwm/` — Win32 DWM blur injection (`Acrylic`/`Mica`), rounded corners, `HWND` extraction, `WM_NCLBUTTONDOWN` dragging.
  - `src/ui/` & `ui/` — Slint UI bindings, QR vector generation, `Setelan` & `Babagan & Dhukungan` views.
- **Code Writing Ethics**:
  - **Zero `unwrap()` or `expect()`** in production runtime paths.
  - Propagate all WinRT and Win32 errors via idiomatic `Result<T, E>` (e.g., `anyhow::Result` or typed `thiserror` errors).
  - **`unsafe` blocks** are strictly quarantined to Win32 FFI bindings (`src/dwm/`, Win32 tray/drag helpers) and **must** have a `// SAFETY: ...` comment documenting all invariants.

## 2. Hygiene, Planning & Documentation Mandates

- **Evolution Ledger (`history.md`)**: Maintain `history.md` at the repository root. Every engineering session, mistake, compile error, root-cause deduction, and resolution must be recorded chronologically.
- **Mistake & Correction Logging (`[MISTAKE]` / `[CORRECTION]`)**: Whenever corrected by the user, immediately record Context, User Correction, Root Cause, and Corrective Guardrail in `history.md`.
- **Artifact Planning Rule**: All implementation plans, architecture drafts, and refactoring strategies must be drafted inside **Antigravity Artifacts** (`<appDataDir>/brain/<conversation-id>/`). Never leave temporary planning notes in the Git working directory.
- **Grouped & Staged Autonomous Git Commit Workflow**: Whenever the user asks for commit messages or to commit changes (`"wrote commit msg"`, etc.):
  1. Inspect modified and untracked files using `git status` and `git diff`.
  2. Categorize and group files by logical subsystem (governance/docs, build/pipeline, core/i18n, tethering, DWM/tray, UI/app).
  3. Stage each group independently via `git add <files>`.
  4. Compose a Two-Tier structured commit message for each group:
     ```text
     <type>(<scope>): <concise summary> # General Summary: - <bullet 1> - <bullet 2> # Per-File Breakdown: - <path>: <change summary>
     ```
  5. Execute `git commit` directly via tool call for each group so the user does not have to run commits manually (do not `git push` unless asked).
- **Compilation Invariant**: Never run `cargo build --release` autonomously after routine edits unless explicitly requested or invoked via `build.ps1`.
- **Strict Release Notes Protocol**: Whenever the user asks to generate or draft release notes:
  1. **Strict Artifact Placement**: Write exclusively inside `<appDataDir>/brain/<conversation-id>/release_notes_v<version>.md` (never inside the repository working tree).
  2. **Zero Blockquotes & Zero Download Links**: Never use `>` markdown quote blocks and never include download links or asset/checksum tables.
  3. **Zero Repetition**: Document only novel changes since the previous release tag (`git log <prev_tag>..HEAD --oneline`).
  4. **Mandatory 4-Part Structure & Dual-Audience Tone**:
     - **Title**: `# Murup vX.Y.Z Release Notes`
     - **Target**: Project, baseline commit/tag range, platform, scope (strictly factual, zero emojis).
     - **Summary**: Casual, non-pro README-style bullet points with feature icons (`🔄`, `🔔`, `🛡️`, etc.) highlighting everyday user benefits without internal file paths or code jargon.
     - **Detailed Changes**: Strictly professional, factual, objective technical breakdown (APIs, Win32/WinRT mechanics, UI layout/state, build pipeline) with zero emojis, followed by `### Covered Commits (<prev_tag>..HEAD)`.

## 3. Recommended Subagent Roles (`define_subagent` / `invoke_subagent`)

When delegating implementation work, define and invoke specialized subagents:

| Role Name | Responsibility | Skills to Load |
| :--- | :--- | :--- |
| `winrt-tethering-engineer` | WinRT `NetworkOperatorTetheringManager`, adapter enumeration, power-saving override, client roster | `murup-winrt-tethering` |
| `slint-dwm-ui-engineer` | Slint frameless UI (`Setelan`, `Babagan & Dhukungan`), QR vector rendering, DWM Acrylic/Mica blur, tray countdown | `murup-slint-dwm` |
| `murup-qa-auditor` | Verify 250-line ceiling, zero `unwrap()`/`expect()`, `unsafe` safety comments, `cargo clippy`, `history.md` updates | `murup-git-governance` |
