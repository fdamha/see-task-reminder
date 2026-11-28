# PROGRESS.md — Cross-Agent Handoff

Update this file at the end of every execution session so the next agent (Antigravity, Claude Code, Codex) resumes without re-discovering state.

## Current Status
- **Active Phase:** Phase 1 & Phase 2 (Manual Setup)
- **Next Action:** User installs Microsoft C++ Build Tools + Rust (`rustup-init.exe`), restarts Windows, and prepares Google Cloud `credentials.json`.

## Environment Check (Last Verified)
- `git`: installed (`2.56.0`) — repo initialized with `.gitignore`
- `node`: installed (`v24.22.1`)
- WebView2 Runtime: installed (`158.0.4370.45`)
- `rustc` / `cargo`: **not installed yet**
- Microsoft C++ Build Tools: **not installed yet**

## Phase Checklist

### Phase 1 — Google Cloud & MCP
- [ ] Create Google Cloud project, enable Calendar API & Tasks API
- [ ] Configure OAuth Consent Screen (External + Test Users)
- [ ] Create Desktop App OAuth Client ID & save `credentials.json` to `%APPDATA%\SeeTaskReminder\`
- [ ] Connect Google Calendar & Tasks MCP Server to AI agent

### Phase 2 — Tauri Prerequisites
- [x] Git & Node.js installed
- [ ] Install Microsoft C++ Build Tools (*Desktop development with C++*)
- [ ] Install Rust (`rustup-init.exe`)
- [ ] Restart Windows & verify `rustc --version` and `cargo --version`

### Phase 3 — UI Shell & Window Behavior (Dummy Data, 2–3 day timebox)
- [x] `git init` + `.gitignore` + initial commit
- [ ] Scaffold Tauri v2 (React + TypeScript + Tailwind) + `tauri-plugin-single-instance`
- [ ] `window_ctrl.rs`: frameless, transparent, always-on-top, hidden from Taskbar, System Tray (4 menus), physical resize `4px ↔ 350px` (mid-right), 300ms hover, `Alt+Shift+T` hotkey
- [ ] `power_watch.rs`: Windows wake/unlock/lock listener + 15s auto-popup (paused on hover/typing)
- [ ] UI (`ProjectList`, `QuickAdd`, `CalendarDrawer`, `StatusBar`) via `lib/tauriApi.ts` dummy + `storage.rs` (`cache.json`)

### Phase 4 — Live Google Integration & Offline Queue
- [ ] `google_auth.rs`: local OAuth2 flow, `tokens.json`, 7-day expiry banner
- [ ] `google_api.rs`: fetch all Task Lists (1 list = 1 project) + `primary` Calendar today
- [ ] Auto-refresh 2–3 min (paused on lock/sleep, immediate on wake/unlock) + manual Refresh button
- [ ] `storage.rs`: FIFO offline write queue (create + complete, cancel offline-created tasks completed before sync)

### Phase 5 — Build & Startup
- [ ] `npm run tauri build`
- [ ] Add `.exe` shortcut to `shell:startup`

## Handoff Log
- **2026-11-28:** Locked full specification via `/grill-me`, documented modular architecture in `rangkuman diskusi.md`, and created cross-agent docs (`AGENTS.md`, `CLAUDE.md`, `PROGRESS.md`).
