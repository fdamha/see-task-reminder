# PROGRESS.md — Cross-Agent Handoff

Update this file at the end of every execution session so the next agent (Antigravity, Claude Code, Codex) resumes without re-discovering state.

## Current Status
- **Active Phase:** Phase 3 — UI Shell & Window Behavior (Dummy Data)
- **Next Action:** Scaffold Tauri v2 (React + TypeScript + Tailwind) + `tauri-plugin-single-instance` and verify `npm run tauri dev`.

## Environment Check (Last Verified)
- `git`: installed (`2.56.0`) — repo initialized with `.gitignore` and initial commit (`2bb4709`)
- `node`: installed (`v24.22.1`)
- WebView2 Runtime: installed (`158.0.4370.45`)
- `rustc` / `cargo`: installed (`1.100.1`)
- Microsoft C++ Build Tools: installed (`vswhere.exe` verified)

## Phase Checklist

### Phase 1 — Google Cloud & MCP
- [x] Create Google Cloud project, enable Calendar API & Tasks API
- [x] Configure OAuth Consent Screen (External + Test Users)
- [x] Create Desktop App OAuth Client ID & save `credentials.json` to `%APPDATA%\SeeTaskReminder\`
- [x] Connect Google Calendar & Tasks MCP Server to AI agent

### Phase 2 — Tauri Prerequisites
- [x] Git & Node.js installed
- [x] Install Microsoft C++ Build Tools (*Desktop development with C++*)
- [x] Install Rust (`rustup-init.exe`)
- [x] Restart Windows & verify `rustc --version` and `cargo --version`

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
- **2026-11-28:** Verified Phase 2 prerequisites (`rustc 1.100.1`, `cargo 1.100.1`, Microsoft C++ Build Tools, WebView2 `158.0.4370.45`). Ready to scaffold Tauri v2 (Phase 3).
- **2026-11-28:** Completed Phase 1: saved Google OAuth Desktop `credentials.json` to `%APPDATA%\SeeTaskReminder\`, installed Antigravity `gcalendar` plugin, and connected local stdio `google-tasks-mcp` (`mcp-token.json`), verified live with `list_tasklists`.
