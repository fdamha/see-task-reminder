# AGENTS.md — Cross-Agent Rules (See - Task Reminder)

Single entrypoint for all coding agents (Antigravity, Claude Code, Codex, etc.). Keep this file lean; push detailed specs to pointers below.

## Context Pointers

- **Product spec, UI behavior, module boundaries & 5-phase roadmap** → read [`DEVELOPMENT.md`](DEVELOPMENT.md) before designing, adding features, or changing behavior.
- **Current phase, completed work & next task** → read [`PROGRESS.md`](PROGRESS.md) at the start of every execution session, and update it before committing.

## Hard Invariants

1. **Native Direct2D is the target (decided 2026-12-20)**: new UI work goes into the native Rust crate (`proto-d2d/`, `windows` crate, no web view), following `DEVELOPMENT.md` Phase 15. The Tauri app (`src/`, `src-tauri/`) stays the shipping app until parity: bug fixes only, using Tauri v2 APIs, plugins and config schema exclusively.
2. **Minimal blast radius**: Scope each change to the single responsible module (Tauri app: `DEVELOPMENT.md` Section 3; native crate: one file per concern in `proto-d2d/src/`). In the Tauri app, keep `src-tauri/src/lib.rs` wiring-only and route all frontend IPC exclusively through `src/lib/tauriApi.ts`.
3. **Runtime data stays outside Git**: Store `credentials.json`, `tokens.json`, and `cache.json` under `%APPDATA%\SeeTaskReminder\`. Keep secrets and user data out of the repository.
4. **One sub-feature or bug fix per session**: Execute only the requested scope. Leave unrelated modules untouched.
5. **Discussion vs. Execution split**:
   - *Discussion session*: decide architecture/specs and record outcomes in `DEVELOPMENT.md`.
   - *Execution session*: implement one scoped task, verify it builds/runs, update `PROGRESS.md`, and `git commit`.

## Execution Completion Criteria

Before finishing an execution task, confirm every item:
- Target behavior works (build/typecheck/test passes with zero new errors).
- Edits stay within the intended module(s) and preserve Tauri v2 compatibility.
- `PROGRESS.md` reflects what was completed and what comes next.
- Changes are committed with a clear message (or ready for commit if the user asked to review first).
