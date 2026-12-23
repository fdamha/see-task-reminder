# AGENTS.md — Cross-Agent Rules (See - Task Reminder)

Single entrypoint for all coding agents (Antigravity, Claude Code, Codex, etc.). Keep this file lean; push detailed specs to pointers below.

## Context Pointers

- **Product spec, UI behavior, module boundaries & roadmap** → [`DEVELOPMENT.md`](DEVELOPMENT.md). It is long: before designing or changing behavior, find and read only the sections that cover the task.
- **Current phase, completed work & next task** → read [`PROGRESS.md`](PROGRESS.md) at the start of every execution session, and update it before committing. Older history is in [`PROGRESS_ARCHIVE.md`](PROGRESS_ARCHIVE.md); search it only when needed.
- **Tests** → `cargo test --release` in `core/` and in `proto-d2d/`. Tauri app fixes: `package.json` scripts.

## Hard Invariants

1. **Native Direct2D is the shipping app (since v0.6.0)**: new UI work goes into the native Rust crate (`proto-d2d/`, `windows` crate, no web view), following `DEVELOPMENT.md` Phase 15. The Tauri app (`src/`, `src-tauri/`) stopped at v0.5.0 and is kept as the behavior reference: bug fixes only, using Tauri v2 APIs, plugins and config schema exclusively.
2. **Minimal blast radius**: Scope each change to the single responsible module (Tauri app: `DEVELOPMENT.md` Section 3; native crate: one file per concern in `proto-d2d/src/`). In the Tauri app, keep `src-tauri/src/lib.rs` wiring-only and route all frontend IPC exclusively through `src/lib/tauriApi.ts`.
3. **Runtime data stays outside Git**: Store `credentials.json`, `tokens.json`, and `cache.json` under `%APPDATA%\SeeTaskReminder\`. Keep secrets and user data out of the repository.
4. **One sub-feature or bug fix per session**: Execute only the requested scope. Leave unrelated modules untouched.
5. **Discussion vs. Execution split**:
   - *Discussion session*: decide architecture/specs and record outcomes in `DEVELOPMENT.md`.
   - *Execution session*: implement one scoped task, verify it builds/runs, update `PROGRESS.md`, and `git commit`.

## Pull Request Rule (decided 2026-12-22)

The owner does not code: the agent decides whether a change needs a PR, without asking.

- **Use a PR**: any change to app code, installer, updater, login, task data, or CI/release workflows. Work on a branch, open the PR yourself, wait for CI.
- **No PR**: docs and notes only (`*.md`).
- **Unsure**: use a PR.
- **Never merge without the owner's yes.** Report in plain Indonesian, no jargon: what changed, whether the checks passed, what to try, then ask whether to install it (merge).

## Execution Completion Criteria

Before finishing an execution task, confirm every item:
- Target behavior works (build/typecheck/test passes with zero new errors).
- Edits stay within the intended module(s) (Tauri app fixes also stay Tauri v2 compatible).
- `PROGRESS.md` reflects what was completed and what comes next.
- Changes are committed with a clear message (or ready for commit if the user asked to review first).
