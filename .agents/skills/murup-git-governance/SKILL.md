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

## 4. Standardized Release Notes Schema
When asked to generate release notes, output exactly these four sections:
1. **Summary**
2. **Key Features Added**
3. **Bug Fixes & Stability**
4. **Technical Assets/Checksums**
