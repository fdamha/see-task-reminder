# PROGRESS.md — Cross-Agent Handoff

Update this file at the end of every execution session so the next agent (Antigravity, Claude Code, Codex) resumes without re-discovering state.

## Current Status
- **Active Phase:** Phase 6 — Dark Bento Grid & Notes Overhaul (6.1 complete; 6.2 next)
- **Next Action:** Execute Phase 6.2 (Dark Bento Layout, Checklist on Notes, Subtasks, Right-Click Menu, Completed Tab + Safe 7-Day Auto-Delete).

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
- [x] Scaffold Tauri v2 (React + TypeScript + Tailwind) + `tauri-plugin-single-instance`
- [x] `window_ctrl.rs`: frameless, transparent, always-on-top, hidden from Taskbar, System Tray (4 menus), physical resize `4px ↔ 350px` (mid-right), 300ms hover, `Alt+Shift+T` hotkey
- [x] `power_watch.rs`: Windows wake/unlock/lock listener + 15s auto-popup (paused on hover/typing)
- [x] UI (`ProjectList`, `QuickAdd`, `CalendarDrawer`, `StatusBar`) via `lib/tauriApi.ts` dummy + `storage.rs` (`cache.json`)

### Phase 4 — Live Google Integration & Offline Queue
- [x] `google_auth.rs`: local OAuth2 flow, `tokens.json`, 7-day expiry banner
- [x] `google_api.rs`: fetch all Task Lists (1 list = 1 project) + `primary` Calendar today
- [x] Auto-refresh 2–3 min (paused on lock/sleep, immediate on wake/unlock) + manual Refresh button
- [x] `storage.rs`: FIFO offline write queue (create + complete, cancel offline-created tasks completed before sync)

### Phase 5 — UI/UX Overhaul & Peek Workflow
- [x] 5.1 Notch (`20×88` + overdue/today badge), Peek without stealing focus (`expand_sidebar(focus)`), 1.5s auto-close (paused on typing), and Pin mode
- [x] 5.2 Opaque Glass, Hybrid Liquid Morph & Icon-First Top-Bar (`lucide-react`)
- [x] 5.3 Colored Project Cards + `projectColors` preset palette (`set_project_color`)
- [x] 5.4 Task Trash + 3s Undo + Micro-animations + `deleteTask` FIFO offline queue

### Phase 6 — Dark Bento Grid & Notes Overhaul (`/grill-me`)
- [x] 6.1 Black Slim Notch (`22×144` incl. concave fillets + active count), `10px` floating gap (`378px` expanded), hover-charge & smooth glide
- [ ] 6.2 Dark Bento layout (`gap-1.5`), solid circular icons, colored text-only categories + slim `Completed` tab, card color = project color, Note checklist + 3s blocky Undo overlay, subtasks, right-click menu, safe 7-day auto-delete
- [ ] 6.3 Quick-Add Note vs To-Do toggle + target project pill + `Shift+Enter` multi-line Note & To-Do subtasks + inline subtask input + unit tests

### Phase 7 — Build & Startup
- [ ] `npm run tauri build`
- [ ] Add `.exe` shortcut to `shell:startup`

## Handoff Log
- **2026-11-28:** Locked full specification via `/grill-me`, documented modular architecture in `rangkuman diskusi.md`, and created cross-agent docs (`AGENTS.md`, `CLAUDE.md`, `PROGRESS.md`).
- **2026-11-28:** Verified Phase 2 prerequisites (`rustc 1.100.1`, `cargo 1.100.1`, Microsoft C++ Build Tools, WebView2 `158.0.4370.45`). Ready to scaffold Tauri v2 (Phase 3).
- **2026-11-28:** Completed Phase 1: saved Google OAuth Desktop `credentials.json` to `%APPDATA%\SeeTaskReminder\`, installed Antigravity `gcalendar` plugin, and connected local stdio `google-tasks-mcp` (`mcp-token.json`), verified live with `list_tasklists`.
- **2026-11-28:** Completed Phase 3.1: scaffolded Tauri v2 (React 19 + TypeScript + Vite 8 + Tailwind CSS v4) with `tauri-plugin-single-instance` in `src-tauri/src/lib.rs` (wiring-only) and Section 3 folder structure (`src/types.ts`, `src/lib/tauriApi.ts`, `src/components/`, `src/App.tsx`). Verified `npm run build` (`tsc && vite build`), `cargo check`, and `npm run tauri dev` (`Running target\debug\see-task-reminder.exe`) with zero errors.
- **2026-11-28:** Completed Phase 3.2: implemented `src-tauri/src/window_ctrl.rs` with frameless/transparent/always-on-top/skipTaskbar window config, DPI-aware mid-right physical docking (`4px ↔ 350px`, `ScaleFactorChanged` re-docking, `Focused(false)` auto-collapse), 4-item System Tray (`Buka/Tutup Sidebar`, `Sync Sekarang`, `Login Ulang Google`, `Quit`), `Alt+Shift+T` global hotkey (`tauri-plugin-global-shortcut` v2), `tauriApi.ts` IPC/event wrappers, and 300ms hover strip in `src/App.tsx`. Verified `npm run build`, `cargo check`, and `cargo test` (4/4 geometry/DPI tests passing) with zero errors/warnings.
- **2026-11-28:** Completed Phase 3.3: implemented `src-tauri/src/power_watch.rs` (hidden top-level Win32 window for `WM_POWERBROADCAST` suspend/resume + `WTSRegisterSessionNotification` lock/unlock, 2s wake deduplication, emits `power-sync-pause`/`power-sync-resume`/`power-auto-popup`, expands sidebar without stealing focus), wired startup in `src-tauri/src/lib.rs`, exposed event wrappers in `src/lib/tauriApi.ts`, and added the 15s auto-popup countdown (paused on hover/typing, cancelled on collapse) in `src/App.tsx`. Verified `npm run build`, `cargo check`, and `cargo test` (9/9 tests passing) with zero errors/warnings.
- **2026-11-28:** Completed Phase 3.4: implemented `src-tauri/src/models.rs` and `src-tauri/src/storage.rs` (atomic `%APPDATA%\SeeTaskReminder\cache.json` read/write via temp file + rename, corrupt/missing fallback, FIFO offline queue helpers with offline-create-then-complete cancellation), wired `load_cache`/`save_cache` in `src-tauri/src/lib.rs`, added 1:1 `src/types.ts` and Phase 3 dummy data gateway in `src/lib/tauriApi.ts`, and built `ProjectList`, `QuickAdd`, `CalendarDrawer`, `StatusBar`, and `App.tsx`/`App.css` while preserving 4px/300ms hover expand and 15s auto-popup pause. Verified `npm run build`, `cargo check --offline`, and `cargo test --offline` (13/13 tests passing) with zero errors/warnings.
- **2026-11-28:** Phase 3 review fixes: flushed pending task completions on `ProjectList` unmount and held `completingIds` until settle; serialized `saveCache` IPC calls with optimistic updates + error rollback/reload in `App.tsx` (plus `onPowerSyncResume` refresh and 4px strip click-to-expand) and guarded `save_cache_to_dir` with `CACHE_WRITE_LOCK` while propagating non-`NotFound` IO errors in `storage.rs`; preserved `QuickAdd` input when save fails; fixed tray blur-collapse bounce-open, `set_sidebar_open` state desync, expand/collapse move-resize order, lazy monitor lookup, and exposed `redock_current` in `window_ctrl.rs`; removed `PBT_APMRESUMEAUTOMATIC` wake false-positives and added `WM_DISPLAYCHANGE`/`SPI_SETWORKAREA` re-docking in `power_watch.rs`.
- **2026-11-28:** Completed Phase 4.1: implemented `src-tauri/src/google_auth.rs` (Google Desktop OAuth2 PKCE S256 + state + `127.0.0.1:0` loopback with 180s timeout, concurrent login guard, atomic `%APPDATA%\SeeTaskReminder\tokens.json` save/load, serialized `get_valid_access_token` auto-refresh with 60s skew, `invalid_grant` 7-day expiry detection marking `auth_expired = true` without wiping `cache.json`/`offline_queue`), added `update_cache_auth_expired_in_dir` in `storage.rs`, wired `google_login`/`get_auth_status` in `lib.rs`, `src/types.ts`, `src/lib/tauriApi.ts`, and `src/App.tsx`. Verified `npm run build`, `cargo check`, and `cargo test` (20/20 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 4.2: implemented `src-tauri/src/google_api.rs` (single Google JSON boundary for Tasks & Calendar with `nextPageToken` pagination, local-timezone today calendar window + exclusive all-day end-date filtering, `create_task_remote`/`complete_task_remote` with 404-as-success, structured `AUTH_EXPIRED:`/`NETWORK_ERROR:`/`API_ERROR:` classification, and single 401 force-refresh retry via `google_auth::force_refresh_access_token`), added atomic `update_cache_in_dir` in `storage.rs`, wired `sync_google_data`/`create_task`/`complete_task` in `lib.rs`, removed Phase 3 dummy cache from `src/lib/tauriApi.ts`, and connected live handlers in `src/App.tsx`. Verified `npm run build`, `cargo check`, and `cargo test` (24/24 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 4.3: added `isNetworkError`, `coalescePendingSync`, and `shouldRunSync` in `src/lib/tauriApi.ts` and implemented the power-aware sync lifecycle in `src/App.tsx` (instant `cache.json` startup followed by background sync, 150s periodic auto-refresh paused on `onPowerSyncPause` and resumed with immediate sync on `onPowerSyncResume`, `online` recovery sync, post-relogin immediate sync, single-flight anti-overlap runner with single coalesced follow-up shared by `StatusBar` Refresh and tray `Sync Sekarang`, and distinct `AUTH_EXPIRED:`/`NETWORK_ERROR:` handling without wiping cached data). Verified `npm run build`, Node sync-lifecycle assertions, `cargo check`, and `cargo test` (24/24 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 4.4: implemented live FIFO offline write queue across `src-tauri/src/models.rs` (`WriteResult`), `src-tauri/src/storage.rs` (live `enqueue_create`/`enqueue_complete`, `has_pending_offline_create`, `remove_offline_op`, atomic `cancel_offline_create_in_dir`, and `apply_pending_offline_ops`), `src-tauri/src/google_api.rs` (offline/`AuthExpired` write fallbacks in `create_task`/`complete_task`, local cancellation of offline-created tasks before remote calls, serialized `SYNC_LOCK` + atomic per-op FIFO `flush_offline_queue_with` before pulling Google data with 404 skipping), and `src/types.ts`, `src/lib/tauriApi.ts`, and `src/App.tsx`. Verified `npm run build`, `cargo check`, and `cargo test` (31/31 tests passing) with zero warnings/errors.
- **2026-11-28:** Phase 4 review fixes: serialized `create_task`/`complete_task` with `sync_lock()` in `google_api.rs` (and merged duplicate offline-enqueue arms); swapped `temp_id` to the real Google `TaskItem` ID atomically during `flush_offline_queue_with` (and removed orphaned `temp_id` on 404); replaced full-cache `saveCache` in `toggleProjectExpanded` with targeted `storage::set_project_expanded` (`lib.rs`, `tauriApi.ts`); fixed `get_valid_access_token` so corrupt `tokens.json` marks `auth_expired = true` and held `REFRESH_LOCK` when committing fresh login tokens in `google_auth.rs`; awaited `loadCache()` in `App.tsx` `runSync` error handlers. Verified `npm run build`, `cargo check`, and `cargo test` (33/33 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 5.1: replaced the `4×250` edge strip with a `20×88` mid-right notch + overdue/today badge (`window_ctrl.rs`, `tauri.conf.json`, `App.tsx`), added focus-optional `expand_sidebar(focus)` using Win32 `SW_SHOWNOACTIVATE` for hover Peek, added 1.5s mouse-leave auto-close paused while typing (`tauriApi.ts`, `App.tsx`), and added Pin mode (`set_pinned`/`get_pinned` in `window_ctrl.rs`, `lib.rs`, `tauriApi.ts`, `App.tsx`) blocking blur/mouse-leave/wake auto-close until unpinned or explicitly closed. Verified `npm run build`, `cargo check`, and `cargo test` (34/34 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 5.2: installed `lucide-react`, replaced the `"See Task"` header with a single icon-first top bar (sync/offline status + Refresh/Pin/Close icon buttons, OAuth/error banners below) in `StatusBar.tsx`, applied CSS Opaque/Smoked Glass (`.opaque-glass-panel` and `.opaque-glass-notch` without DWM Acrylic) and Hybrid Snap + 240ms CSS Liquid Morph (`MorphPhase` state machine with `prefers-reduced-motion` support and race-safe cancellation) in `App.css`/`App.tsx`, and aligned `QuickAdd.tsx` and `CalendarDrawer.tsx` to Opaque Glass + `lucide-react` icons. Verified `npm run build`, `cargo check`, and `cargo test` (34/34 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 5.3: added backward-compatible `projectColors` to `AppCache` (`models.rs`, `types.ts`), added targeted atomic `set_project_color` command (`storage.rs`, `lib.rs`, `tauriApi.ts`, `App.tsx`) preserving tasks/queue, and upgraded `ProjectList.tsx` into colored opaque-glass cards with a 7-color preset popover (`Escape`/outside-click close, WCAG AA contrast, `lucide-react` icons). Verified `npm run build`, `cargo check`, and `cargo test` (36/36 tests passing) with zero warnings/errors.
- **2026-11-28:** Completed Phase 5.4: added `OfflineOp::DeleteTask` and `delete_task` end-to-end (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`) with FIFO offline queueing, local cancellation of offline-created tasks, and 404-as-success; added 1-click hover/focus-visible trash button with 3s Undo banner (pauses auto-close, flushes on timeout/next-delete/close/unmount) and `prefers-reduced-motion`-safe add/done/trash micro-animations (`ProjectList.tsx`, `App.tsx`, `App.css`). Verified `npm run build`, `cargo check`, and `cargo test` (41/41 tests passing) with zero warnings/errors.
- **2026-11-28:** Phase 5 review fixes (`code-review` since `9d1f847` + `ponytail-review`): deferred/coalesced `runSync` while the 3s Undo delete banner is active to prevent `offline-*` ID swaps during Undo; cleared `hoverTimerRef` on `onSidebarStateChanged` to prevent stale hover re-opens; started 1.5s mouse-leave close after focus-free `expandSidebar(false)` so fast cursor flicks cannot stick Peek open; cancelled wake auto-popup interval when Pin is enabled; unified `startMouseLeaveClose`/`startAutoPopup` into `startPausableCollapse` and deduplicated `prefersReducedMotion` in `tauriApi.ts`; removed dead `_project_id` param from `cancel_offline_create_in_dir` and restricted `is_valid_project_color` to UI preset IDs (`blue`, `sage`, `amber`, `coral`, `plum`, `teal`) in `storage.rs`; added `tests/frontend-helpers.test.ts` (`npm test` via `node --test`). Verified `npm run build`, `npm test` (4/4), `cargo check`, and `cargo test` (41/41) with zero warnings/errors.
- **2026-11-29:** Completed Phase 6.1: updated Win32 collapsed bounds to `22×144` (`22×116` black `#16171a` notch + `14px` top/bottom concave screen-edge fillets) and expanded width to `378px` (`368px` drawer + `10px` right floating gap) in `window_ctrl.rs` and `tauri.conf.json`; hid notch while open, added `countActiveTasks` helper + test, hover-charge indicator (`.notch-charging::after`), and smoother glide transitions in `App.tsx`, `App.css`, `tauriApi.ts`, and `tests/frontend-helpers.test.ts`. Verified `npm run build`, `npm test` (5/5), `cargo check`, and `cargo test` (41/41) with zero warnings/errors.
