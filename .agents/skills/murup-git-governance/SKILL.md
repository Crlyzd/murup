---
name: murup-git-governance
description: >-
  Enforces Murup's repository hygiene, history.md Evolution Ledger, Two-Tier Commit Message
  Protocol, Standardized Release Notes schema, and code quality audit rules.
---

# Murup Git & Engineering Governance Skill

## 1. Evolution Ledger (`history.md`)
- Maintain `history.md` at the repository root.
- Record every engineering session, mistake, compile error, root-cause deduction, and resolution chronologically.
- **Mistake Logging (`[MISTAKE]` / `[CORRECTION]`)**: Whenever corrected by the user, immediately record Context, User Correction, Root Cause, and Corrective Guardrail in `history.md`.

## 2. Pre-Commit Quality Audit
Before staging or committing code, verify:
- Every `.rs` and `.slint` file is **<= 250 lines**.
- Zero `.unwrap()` or `.expect()` calls in non-test production code.
- Every `unsafe` block is inside `src/dwm/` (or quarantined FFI modules) with a `// SAFETY:` comment.
- No temporary planning files exist in the Git working directory (plans belong in Antigravity Artifacts).
- `cargo clippy --all-targets` and `cargo test` pass cleanly.

## 3. Grouped & Staged Autonomous Git Commit Workflow
When the user asks for commit messages or to commit changes (`"wrote commit msg"`, etc.):
1. Inspect modified and untracked files using `git status` and `git diff`.
2. Categorize and group files by logical subsystem (governance/docs, build/pipeline, core/i18n, tethering, DWM/tray, UI/app).
3. Stage each group independently via `git add <files>`.
4. Compose a Two-Tier structured commit message for each group:
   ```text
   <type>(<scope>): <short description> # General Summary: - <summary item 1> - <summary item 2> # Per-File Breakdown: - <file_path>: <what changed>
   ```
5. Execute `git commit` directly via tool call for each group so the user does not have to run commits manually.

## 4. Strict Release Notes Protocol
When asked to generate or draft release notes:
1. **Strict Artifact Placement**: Write exclusively inside `<appDataDir>\brain\<conversation-id>\release_notes_v<version>.md` (never inside the repository directory).
2. **Zero Blockquotes & Zero Download Links**: Never use `>` markdown quote blocks and never include download links or asset/checksum tables.
3. **Zero Repetition**: Strictly cover novel changes since the previous release tag (`git log <prev_tag>..HEAD --oneline`).
4. **Mandatory 4-Part Structure & Dual-Audience Tone**:
   - **Title**: `# Murup vX.Y.Z Release Notes`
   - **Target**: Project, baseline range, platform, and scope (factual, zero emojis).
   - **Summary**: Casual, plain-language README-style bullets with feature icons (`🔄`, `🔔`, `🛡️`, etc.), free of internal file paths or engineering jargon.
   - **Detailed Changes**: Strictly objective, emoji-free technical breakdown (APIs, Win32/WinRT mechanics, UI behavior, build pipeline) plus `### Covered Commits (<prev_tag>..HEAD)`.
