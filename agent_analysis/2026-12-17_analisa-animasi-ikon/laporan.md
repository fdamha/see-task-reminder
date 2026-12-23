# Analisa Animasi, Blur-Collapse, dan UI Berbasis Ikon (See - Task Reminder)

Mode: analisa read-only (tanpa shell, tanpa ubah kode, tanpa git).  
Rujukan: `AGENTS.md`, `DEVELOPMENT.md` (2.A/2.B), `DESIGN.md`, `agent_analysis/2026-12-17_audit-ui/laporan.md`, `package.json`, `src/App.css`, `src/App.tsx`, `src/lib/tauriApi.ts`, `src/components/{StatusBar,QuickAdd,CommandPalette,ProjectList}.tsx`, `src-tauri/src/{window_ctrl,lib,power_watch}.rs`.  
Tidak diperiksa: `src-tauri/src/{models,storage,google_auth,google_api}.rs`, isi detail test di `tests/frontend-helpers.test.ts` baris 101-2079 (baris 1-100 diperiksa untuk konfirmasi tipe test).

---

## A. ANIMASI: Inventaris, Diagnosa, dan Rencana Smooth

### A.1 Inventaris Semua Animasi & Transisi

#### 1. CSS Keyframes & Transisi Kustom (`src/App.css`)

| Nama | Pemicu | Durasi | Easing | Properti Dianimasikan | Risiko Patah / Jank | Path:Baris |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `.notch-button::before` | Hover notch | `200ms` | `ease` | `opacity` | Rendah | `src/App.css:52-70` |
| `notch-hover-sheen` | Hover notch (non-Fokus, non-drag) | `2400ms` infinite | `ease-in-out` | `background-position` | **Sedang**: non-composited paint tiap frame (melanggar batas hanya `transform+opacity`) | `src/App.css:40-50, 72-78` |
| `.notch-focus-mode` | Toggle Mode Fokus / hover notch | `180ms` | `ease` | `opacity` | Rendah | `src/App.css:80-88` |
| `notch-dot-pulse` | Perubahan eksternal saat notch tutup | `1800ms` infinite | `ease-in-out` | `opacity`, `transform: scale` | Rendah (composited), tetap hentikan di Mode Fokus & reduced-motion | `src/App.css:95-113` |
| `bentoItemHighlight` | Task berubah dari luar / jump dari `Ctrl+K` | `1800ms` | `ease-out` | **`box-shadow`** (`inset`) | **Tinggi**: melanggar batas tanpa `box-shadow`, memicu paint CPU tiap frame | `src/App.css:115-126` |
| `sidebar-morph-open` | `morphPhase === "open"` / Quick Capture buka | `240ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translate3d, scale` | **Sedang**: bentrok dengan reflow `set_panel_height` & `--row-unit` di tengah jalan | `src/App.css:128-137, 150-154` |
| `sidebar-morph-close` | `morphPhase === "closing"` | `240ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translate3d, scale` | **Sedang**: kurva decel terasa lamban saat keluar; dilewati pada jalur blur/hotkey | `src/App.css:139-148, 156-160` |
| `bentoItemIn` | Panel buka, ganti tab, tambah task baru | `260ms` (+ stagger s.d. `168ms`) | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translateY, scale` | **Sedang**: durasi `260ms` > target `240ms`, total stagger `428ms`; `scale` bisa blur teks subpixel | `src/App.css:162-175`, `src/components/ProjectList.tsx:3192-3193` |
| `bento-wiggle` | Mode Atur Layout aktif | `260ms` infinite alternate | `ease-in-out` | `transform: rotate(±0.6deg)` | Rendah-Sedang (banyak kartu berputar serentak, tapi composited; mati di Mode Fokus/reduced-motion) | `src/App.css:177-194`, `src/components/ProjectList.tsx:3351-3367` |
| `undoToastIn` | Muncul toast Undo 4s | `180ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translateY` | Rendah | `src/App.css:196-209` |
| `undoCountdown` | Bar hitung mundur Undo | `4000ms` | `linear` | `transform: scaleX` | Rendah (composited) | `src/App.css:211-228` |
| `subtaskRingPop` | Subtask terakhir selesai | `260ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: scale` | Rendah (durasi `260ms` > `240ms`) | `src/App.css:230-247` |
| `chipFadeIn` | Muncul chip `"Selesaikan induk?"` | `180ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translateY` | Rendah | `src/App.css:249-262` |
| `popoverIn` (`.palette-in`, `.datepicker-in`) | Buka `Ctrl+K` / Date Picker | `160ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `opacity`, `transform: translateY, scale` | Rendah (catatan: Context Menu, Color, Create, Move menu belum pakai ini) | `src/App.css:264-278` |
| `allDoneCheck` | Task aktif terakhir selesai | `280ms` | `ease-out` | `opacity`, `transform: scale` | Rendah (durasi `280ms` > `240ms`) | `src/App.css:280-297` |
| `.swipe-card-snap` | Lepas swipe di bawah ambang 40% / snooze | `220ms` | `cubic-bezier(0.22, 1, 0.36, 1)` | `transform` | Rendah | `src/App.css:299-301` |
| `skeletonPulse` | Loading awal tanpa cache | `1500ms` infinite | `ease-in-out` | `opacity` | Rendah | `src/App.css:303-315` |
| `syncRingSpin` | `isSyncing === true` | `900ms` infinite | `linear` | `transform: rotate` | Rendah | `src/App.css:317-328` |
| `prefers-reduced-motion` | OS reduced motion | `0.01ms` | - | Semua `animation`/`transition` | Aman (tetapi timer JS `CLOSE_MORPH_DURATION_MS` dicek terpisah via `prefersReducedMotion()`) | `src/App.css:362-391` |

#### 2. Kelas Tailwind `transition` di TSX

| Nama / Kelas | Pemicu | Durasi | Easing | Properti | Risiko | Path:Baris |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `transition` (default Tailwind) | Hover/active tombol, menu, chip, tab, swatch | `150ms` | `cubic-bezier(0.4, 0, 0.2, 1)` | `color`, `background-color`, `border-color`, `opacity`, `box-shadow`, `transform`, dll | Rendah, namun mencakup `box-shadow` & properti tak perlu | `StatusBar.tsx:182,199,221,244,294,313,345,366,375,394`; `QuickAdd.tsx:392,421,434,449,462,507,571`; `CommandPalette.tsx:198,236,286`; `App.tsx:3374,3390,3432,3633,3710`; `ProjectList.tsx` (36+ tombol) |
| `transition-transform duration-200` | Toggle ikon Pin (`-rotate-20`) | `200ms` | default | `transform` | Rendah | `src/components/StatusBar.tsx:228-229` |
| `transition-colors` | Hover/active notch & 2 SVG concave fillet | `150ms` | default | `color`, `background-color` | Rendah | `src/App.tsx:3492, 3497, 3544` |
| `transition-opacity` | Overlay aksi kartu & chip `"Selesaikan induk?"` | `150ms` | default | `opacity` | Rendah | `src/components/ProjectList.tsx:2015, 2024, 2139` |

#### 3. Animasi & Penjadwalan JS/React

| Nama | Pemicu | Durasi | Easing | Mekanisme | Risiko | Path:Baris |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `MorphPhase` (`transitionMorphPhase` + `requestAnimatedCollapse`) | Tutup via tombol, `Esc`, gap, mouse-leave, Wake timeout | `240ms` (`CLOSE_MORPH_DURATION_MS`) | CSS `sidebar-morph-close` | `setTimeout` 240ms -> `collapseSidebar()` | **Sedang**: timer tidak sinkron dengan `animationend`/vsync; dilewati saat blur/hotkey | `src/lib/tauriApi.ts:650-673`, `src/App.tsx:110, 347-411` |
| FLIP kartu | Sync eksternal, ubah layout, live-reorder tab `Semua` | `240ms` (cleanup `280ms`) | `cubic-bezier(0.22, 1, 0.36, 1)` | `useLayoutEffect` + `getBoundingClientRect` + forced reflow `scrollEl.offsetHeight` + inline `style.transform` | Rendah-Sedang (forced reflow 1x per perubahan, aman bila tidak tabrakan dengan stagger) | `src/components/ProjectList.tsx:144-145, 977-1110` |
| Stagger reset | `panelOpenSeq` / `activeCategory` berubah | `460ms` (`STAGGER_RESET_MS`) | - | `setTimeout` -> `setIsStaggerActive(false)` | **Sedang**: memicu 1 re-render penuh `ProjectList` di `t=460ms` | `src/components/ProjectList.tsx:142, 816-826` |
| Swipe drag & snap-back | Pointer drag horizontal pada kartu | `0ms` (drag) / `220ms` (snap) | `cubic-bezier(0.22, 1, 0.36, 1)` | React state `swipeDx` -> inline `translate3d` + `setTimeout` `220ms` | Rendah-Sedang (re-render React tiap `pointermove`) | `src/components/ProjectList.tsx:143, 1485-1511, 1618-1637, 3416-3418` |
| Scroll adaptif & `--row-unit` | Panel buka / ganti tab / ubah layout | 1 `rAF` | - | `rAF` -> baca `offsetHeight` -> `setPanelHeight` (IPC) & `--row-unit` | **Tinggi**: mengubah tinggi jendela fisik & tinggi kartu `rowSpan=2` tepat saat animasi buka berjalan | `src/App.tsx:3034-3067`, `src/components/ProjectList.tsx:1114-1137` |
| `scrollIntoView({ behavior: "smooth" })` | Pilih task di `Ctrl+K` / klik strip Fokus | Native browser | Native | Double `rAF` -> `scrollIntoView` | Rendah | `src/App.tsx:2788-2804` |

#### 4. Animasi Sisi Rust (`src-tauri/src/window_ctrl.rs`)

| Nama | Pemicu | Durasi | Easing | Properti / API | Risiko Patah / Jank | Path:Baris |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `apply_dock_geometry` | Buka/tutup panel, `set_panel_height`, DPI change, `redock_current` | `0ms` (instan, **tanpa langkah/easing**) | Tidak ada | **2 panggilan terpisah**: `window.set_position(pos)` lalu `window.set_size(size)` (buka); sebaliknya (tutup) | **Tinggi**: bukan `SetWindowPos` atomik -> 1 frame jendela pindah posisi dulu baru berubah ukuran (*flicker*); dipanggil 2x saat buka (expand lalu `set_panel_height`) | `src-tauri/src/window_ctrl.rs:532-558, 645, 1768` |
| `apply_quick_capture_geometry` | Hotkey `Alt+Shift+N` | `0ms` (instan) | Tidak ada | `set_position` lalu `set_size` | Sedang (2 panggilan terpisah) | `src-tauri/src/window_ctrl.rs:592-608, 727` |
| `move_notch_to_cursor` | Drag vertikal notch | Per `pointermove` (in-flight throttled) | Tidak ada | `window.set_position(pos)` | Rendah | `src-tauri/src/window_ctrl.rs:1726-1753`, `src/App.tsx:2583-2598` |

---

### A.2 Diagnosa: Mengapa Terasa Kurang Smooth

#### (a) Panel Muncul / Expand
1. **Rust (non-atomic Win32 resize):** `apply_dock_geometry` (`window_ctrl.rs:550-552`) memanggil `set_position` lalu `set_size` terpisah. Antara dua panggilan itu DWM dapat merender jendela di posisi baru dengan ukuran lama (`22×144` terlempar ke kiri `378px`) sebelum membesar.
2. **Rust + Frontend (double-resize jump):** `set_sidebar_open_inner` (`window_ctrl.rs:645-651`) langsung membuka jendela dengan `expanded_height_logical` (buka pertama = `None` -> 80% layar; buka berikutnya = tinggi tab lama). Satu frame kemudian `App.tsx:3034-3058` mengukur konten dan memanggil `set_panel_height` (`window_ctrl.rs:1756-1775`) yang memanggil `apply_dock_geometry` **kedua** tepat saat `sidebar-morph-open` (240ms) sedang berjalan -> tinggi & posisi Y jendela melompat di tengah slide-in.
3. **React/IPC (1-frame notch flash):** Rust mengubah ukuran jendela dulu (`window_ctrl.rs:645`), baru emit `sidebar-state-changed` (`window_ctrl.rs:707`). Selama jeda IPC, React masih merender DOM notch (`App.tsx:3449-3553`) di jendela `378×H`, lalu tiba-tiba menggantinya dengan `<main className="sidebar-morph-open">`.
4. **React/CSS (tabrakan morph + reflow):** Di `t=0`, panel menjalankan `sidebar-morph-open` (`translate3d + scale`), kartu menjalankan `bentoItemIn` (`translateY + scale`), dan `ProjectList.tsx:1123-1129` menulis `--row-unit` setelah `rAF` (mengubah `minHeight` kartu `rowSpan=2`). Hasilnya: layout reflow terjadi di tengah animasi GPU.

#### (b) Kartu Muncul (Card Appear)
1. **Durasi & stagger kebablasan:** `bentoItemIn` berdurasi `260ms` (`App.css:174`) dengan `delayMs = Math.min(idx, 6) * 28` (`ProjectList.tsx:3193`). Kartu ke-7 baru selesai di `428ms` (hampir 2x durasi panel), membuat feed terasa "tertinggal".
2. **Double-scale blur:** Kartu memakai `scale(0.975)` di dalam panel yang juga `scale(0.96)` -> transformasi bersarang membuat teks tipis WebView2 terlihat *re-rasterize* (sedikit berkedip tajam-buram-tajam).
3. **Re-render penutup stagger:** `setTimeout(460ms)` memanggil `setIsStaggerActive(false)` (`ProjectList.tsx:822-824`) yang me-render ulang seluruh grid kartu.
4. **Highlight melanggar batasan:** `bentoItemHighlight` (`App.css:115-126`) menganimasikan `box-shadow` selama `1.8s` -> repaint terus-menerus tanpa akselerasi compositor.

#### (c) Panel Keluar / Collapse
1. **Jalur blur / klik luar / hotkey melewati animasi total:** `window_ctrl.rs:645, 781, 831` langsung menciutkan jendela fisik ke `22×144` sebelum frontend sempat masuk fase `"closing"` (detail di Bagian B).
2. **Timer jitter vs `animationend`:** Di jalur yang beranimasi (`App.tsx:397-410`), `setTimeout(240ms)` + overhead IPC membuat panel diam tak terlihat (`opacity: 0`) selama ~15-40ms sebelum jendela fisik menciut, lalu `set_size` + `set_position` terpisah (`window_ctrl.rs:554-555`) membuat notch berkedip muncul.
3. **Kurva easing keluar salah arah:** `sidebar-morph-close` memakai `cubic-bezier(0.22, 1, 0.36, 1)` (decelerate) yang lamban di akhir, bukan kurva accelerate yang cepat dan bersih.

---

### A.3 Usulan Konkret (Hanya `transform + opacity`, `<= 240ms`, Hemat GPU)

#### 1. Token Motion (`src/App.css`)
Selaras dengan `DESIGN.md:108-114`:
- `--motion-fast: 120ms` (micro-interaction, hover, toggle Pin)
- `--motion-base: 180ms` (popover, toast, chip)
- `--motion-panel-open: 210ms` (panel masuk)
- `--motion-panel-close: 160ms` (panel keluar, lebih cepat dari masuk agar kembali ke CAD terasa instan)
- `--motion-card-in: 160ms` (kartu masuk)
- `--ease-enter: cubic-bezier(0.2, 0, 0, 1)`
- `--ease-exit: cubic-bezier(0.4, 0, 1, 1)`

#### 2. Koreografi Muncul & Keluar
- **Muncul (Expand):**
  1. `t = 0ms` (Rust): 1 panggilan atomik `SetWindowPos` ke `(x, y, 378, cached_tab_height)` dengan `SWP_NOACTIVATE | SWP_NOZORDER`.
  2. `t = 0-210ms` (CSS): `.sidebar-morph-open` hanya `translate3d(12px, 0, 0) -> translate3d(0, 0, 0)` dan `opacity: 0 -> 1` (hapus `scale(0.96)` agar teks WebView2 tidak *re-rasterize*).
  3. `t = 20-230ms` (CSS): `.bento-item-in` hanya `translate3d(0, 6px, 0) -> translate3d(0, 0, 0)` + `opacity: 0 -> 1`, durasi `160ms`, stagger **maks 5 kartu pertama** (`idx < 5 ? idx * 14 : 0` ms; kartu indeks >= 5 masuk serentak di `56ms`, bukan tertunda). Total selesai di `216ms` (selaras dengan panel).
- **Keluar (Collapse):**
  1. `t = 0ms`: tutup semua popover/menu/palette, set `morphPhase = "closing"`.
  2. `t = 0-160ms` (CSS): `.sidebar-morph-close` pakai `--ease-exit` (`translate3d(0) -> translate3d(10px, 0, 0)`, `opacity: 1 -> 0`).
  3. `t = 160ms` (event `onAnimationEnd` pada `<main>`, fallback `180ms` JS): panggil Rust untuk `SetWindowPos` atomik ke `22×144`.

#### 3. Tabel Perubahan Konkret

| Usulan | File Disentuh | Risiko | Cara Uji |
| :--- | :--- | :--- | :--- |
| 1. Pakai `SetWindowPos` atomik di Windows pada `apply_dock_geometry` & `apply_quick_capture_geometry` | `src-tauri/src/window_ctrl.rs` | Salah flag `SWP_*` bisa mengubah z-order atau mencuri fokus | `cargo test`; buka/tutup cepat 20x di sebelah CAD, pastikan tidak ada *flash* jendela di kiri dan fokus CAD tidak tercuri |
| 2. Simpan `tab_heights` terakhir per `activeCategory` (memori) & kirim saat `expandSidebar` / tahan `set_panel_height` jika delta < 8px | `src-tauri/src/window_ctrl.rs`, `src/lib/tauriApi.ts`, `src/App.tsx` | Tinggi konten berubah saat sync background -> perlu tetap ukur ulang jika selisih >= 8px | Buka tab `Semua`, tutup, buka lagi -> nol lompatan tinggi di tengah animasi |
| 3. Terapkan token motion (`<= 210ms`), hapus `scale` dari morph & `bentoItemIn`, batasi stagger maks 5 kartu (`14ms` step), ubah `sidebar-morph-close` ke `--ease-exit` `160ms` | `src/App.css`, `src/components/ProjectList.tsx`, `src/App.tsx` | Perubahan `CLOSE_MORPH_DURATION_MS` harus serasi dengan CSS `160ms` | Uji buka/tutup, ganti tab, dan `prefers-reduced-motion: reduce` (harus 0ms) |
| 4. Ganti `bentoItemHighlight` (`box-shadow`) -> pseudo-element `outline`/`border` + `opacity` fade; ganti `notch-hover-sheen` (`background-position`) -> `transform: translate3d` + `opacity` | `src/App.css` | Pseudo-element di kartu butuh `pointer-events: none` & `rounded-xl` agar tidak blok klik | Inspect DevTools Performance/Layers: pastikan 0 paint pada animasi sheen & highlight |
| 5. Ganti `setTimeout(240ms)` penutupan dengan `onAnimationEnd` (+ fallback `180ms`) & sembunyikan notch saat `isExpanding` | `src/App.tsx` | Jika `animationend` tidak terpicu saat tab/webview ter-throttle -> fallback `180ms` wajib ada | Tutup panel berulang kali lewat tombol Tutup, `Esc`, mouse-leave; verifikasi tidak ada jeda kosong sebelum notch muncul |
| 6. Persempit kelas Tailwind `transition` pada tombol menjadi `transition-colors` atau `transition-[background-color,opacity,transform]` | `StatusBar.tsx`, `QuickAdd.tsx`, `ProjectList.tsx`, `CommandPalette.tsx`, `App.tsx` | Minor (hanya refactor kelas) | `npm run build` + hover/focus tiap tombol |

---

## B. ANIMASI TUTUP SAAT KLIK WINDOW LAIN (Blur / Focus-Loss)

### B.1 Alur Persis Saat Ini & Akar Penyebab

1. **Pemicu 1 (Panel punya fokus -> user klik window lain):**
   `window.on_window_event` menerima `WindowEvent::Focused(false)` (`src-tauri/src/window_ctrl.rs:851-856`) -> memanggil `schedule_blur_collapse(&app_handle)` (`window_ctrl.rs:798-818`).
2. **Pemicu 2 (Panel terbuka tanpa fokus, mis. klik notch `focus=false` atau Wake 15s -> user klik window lain):**
   Thread `outside-click-poll` 30ms (`window_ctrl.rs:2041-2082`) mendeteksi klik di luar rect jendela (`window_ctrl.rs:2065-2075`) -> memanggil `schedule_blur_collapse(&app)` (`window_ctrl.rs:2074`).
3. **Pemicu 3 (Hotkey `Alt+Shift+T` / klik kiri Tray saat panel terbuka):**
   `toggle_sidebar_inner` (`window_ctrl.rs:820-832`) -> langsung memanggil `set_sidebar_open(app, false, false)` (`window_ctrl.rs:831`).
4. **Eksekusi yang melewati morph:**
   - `schedule_blur_collapse` -> `dispatch_on_main_thread` -> `collapse_if_unpinned_or_qc` (`window_ctrl.rs:776-783`).
   - Untuk panel biasa, ia memanggil `set_sidebar_open_inner(app, false, false, false)` (`window_ctrl.rs:631-713`).
   - **Baris 645 (`window_ctrl.rs:645`) langsung memanggil `apply_dock_geometry(&window, false, ...)`** yang menciutkan jendela Win32 dari `378×H` ke `22×144` secara instan, **sebelum** baris 707 meng-emit `EVENT_SIDEBAR_STATE_CHANGED` (`false`).
   - Di frontend, `onSidebarStateChanged(false)` (`src/App.tsx:2370-2395`) memanggil `applyMorphEvent("rustClosed")` (`App.tsx:2377`), dan `transitionMorphPhase("open", "rustClosed")` (`src/lib/tauriApi.ts:665-666`) langsung melompat `"open" -> "closed"`. Fase `"closing"` (`sidebar-morph-close`) **dilewati 100%**.
   - Untuk Quick Capture, `close_quick_capture_inner` (`window_ctrl.rs:747-774`) juga langsung memanggil `apply_dock_geometry(..., false, ...)` di baris 752.

### B.2 Rancangan Perbaikan (Handshake `sidebar-will-close` + Fallback Timeout Rust)

**Prinsip (Ponytail):** Cukup tambah **1 event** (`sidebar-will-close`), **1 state terpadu** di `WindowCtrlState` (`close_seq: AtomicU64` + `pending_close: Mutex<Option<PendingClose>>`), dan **2 command kecil** (`confirm_animated_collapse(seq)` & `cancel_animated_collapse(seq)`).

```rust
// Di WindowCtrlState (src-tauri/src/window_ctrl.rs)
struct PendingClose {
    seq: u64,
    restore_focus: bool,
}
// Payload event "sidebar-will-close"
struct SidebarWillClosePayload {
    seq: u64,
    reason: &'static str, // "blur" | "outside-click" | "toggle"
}
```

#### Pseudo-Flow

```text
[Rust: Focused(false) / outside_click_poll / toggle_sidebar_inner(open->close)]
  1. Cek state:
     - Jika is_quick_capture(): tutup instan via close_quick_capture_inner(app, restore_focus).
       (Alasan: bar 88px tidak punya kartu; fokus harus segera bersih tanpa delay di atas CAD.)
     - Jika !is_open() || is_pinned(): return (no-op).
     - Jika pending_close sudah Some: return (idempoten, cegah double-emit saat blur + outside-click beriringan).
  2. Jika reason == "blur" || "outside-click": state.record_blur_collapse() SEGERA (debounce tray 250ms tetap utuh).
  3. seq = close_seq.fetch_add(1) + 1
     pending_close = Some(PendingClose { seq, restore_focus })
  4. app.emit("sidebar-will-close", { seq, reason })
  5. Spawn fallback task (260ms = 160ms animasi + 100ms margin):
       sleep(260ms)
       dispatch_on_main_thread:
         if pending_close.is_some_and(|p| p.seq == seq) && is_open() && !is_pinned():
             pending_close = None
             set_sidebar_open_inner(app, false, false, restore_focus)

[Frontend: onSidebarWillClose({ seq, reason }) di src/App.tsx]
  1. Simpan activeCloseSeqRef.current = seq; activeCloseReasonRef.current = reason.
  2. Bersihkan state sementara:
     - commitActiveUndoToastRef.current()
     - cancelMouseLeaveClose()
     - cancelAutoPopup()
     - setIsCommandPaletteOpen(false)
     - setCloseOverlaysSignal(n => n + 1) // tutup menu/popover, batal drag/resize/swipe
  3. Jika prefersReducedMotion():
       confirmAnimatedCollapse(seq) // langsung panggil Rust (0ms)
       return
  4. applyMorphEvent("startClosing") // pasang .sidebar-morph-close (160ms, --ease-exit)
  5. Tunggu onAnimationEnd(<main>) ATAU fallback JS setTimeout(180ms):
       jika morphPhaseRef.current === "closing" && activeCloseSeqRef.current === seq:
           confirmAnimatedCollapse(seq)

[Rust: confirm_animated_collapse(seq)]
  - Ambil pending_close; HANYA jika Some(p) && p.seq == seq && is_open() && !is_pinned():
      pending_close = None
      set_sidebar_open_inner(app, false, false, p.restore_focus)

[Pembatalan Aman di Rust]
  - set_pinned(true) -> pending_close = None; close_seq.fetch_add(1)
  - set_sidebar_open_inner(..., open=true, ...) -> pending_close = None; close_seq.fetch_add(1)
  - open_quick_capture_inner(...) -> pending_close = None; close_seq.fetch_add(1)
  - cancel_animated_collapse(seq) -> jika pending_close.seq == seq: pending_close = None; close_seq.fetch_add(1)
```

### B.3 Penanganan Race Condition

| Skenario Race | Penanganan |
| :--- | :--- |
| **Hover masuk kembali saat animasi keluar** | Bedakan asal penutupan via `activeCloseReasonRef`: jika `"mouse-leave"`, `onMouseEnter`/`onMouseMove` membatalkan morph seperti sekarang (`App.tsx:3562`). Jika `"blur"` / `"outside-click"` / `"toggle"`, hover lewat **diabaikan** agar panel tidak memantul terbuka saat user menggeser mouse ke CAD; hanya **klik eksplisit** di dalam `<main>` (`onPointerDownCapture`) saat `closing` yang memanggil `cancelAnimatedCollapse(seq)` + `cancelClosingMorph()`. |
| **Mode Pin** | `should_collapse_on_blur()` sudah menolak saat `is_pinned`. Jika user mengklik Pin tepat di tengah 160ms animasi keluar, `set_pinned(true)` di Rust membatalkan `pending_close` & menaikkan `close_seq`, dan `handleTogglePin` di frontend memanggil `cancelClosingMorph()`. |
| **Quick Capture (`Alt+Shift+N`)** | Menekan `Alt+Shift+N` saat `closing` membatalkan `pending_close` di `open_quick_capture_inner` lalu langsung membuka QC. Saat QC blur, tutup instan (tanpa handshake) agar tidak ada jendela transparan menahan klik di atas CAD. |
| **Mengetik / fokus input (Quick-Add & inline edit)** | Draft Quick-Add & `editingDraft` sudah diangkat ke `App.tsx` (F1). Saat blur, `onBlur` textarea inline edit (`ProjectList.tsx:3540, 3646`) berjalan sinkron dan sempat memanggil `commitInlineEdit` sebelum panel unmount 160ms kemudian. Draft Quick-Add tetap utuh di memori saat panel dibuka kembali. |
| **Popover terbuka (Context Menu, Date Picker, Color, Create, Move, `#` Autocomplete, `Ctrl+K`)** | `onSidebarWillClose` langsung memicu `setCloseOverlaysSignal` + `setIsCommandPaletteOpen(false)` di `t=0` sebelum/bersamaan dengan `startClosing`, sehingga tidak ada popover `fixed` yang mengambang di luar panel yang menyusut. |
| **Drag aktif (kartu, resize sudut, swipe, notch)** | `window` blur listener (`ProjectList.tsx:217`) dan `setCloseOverlaysSignal` (`ProjectList.tsx:724-726`) langsung membatalkan drag/resize/swipe dan menghapus class `is-dragging-card`. Drag notch hanya terjadi saat `is_open == false`, sehingga tidak terpicu. |
| **Wake-popup 15 detik** | Wake membuka panel dengan `focus = false` (`power_watch.rs:200`). Jika user klik window lain saat Wake aktif, `outside_click_poll` memicu `sidebar-will-close`, frontend memanggil `cancelAutoPopup()`, animasi keluar 160ms berjalan, lalu Rust collapse. Jika Wake datang tepat saat `closing`, `set_sidebar_open(true, false)` membatalkan `pending_close`. |
| **Tray left-click anti-bounce** | `record_blur_collapse()` tetap dipanggil **segera** saat `schedule_blur_collapse` (sebelum animasi 160ms). Naikkan `TRAY_BLUR_DEBOUNCE` dari `250ms` (`window_ctrl.rs:31`) ke `320ms` agar lebih besar dari `160ms` animasi + jitter. |
| **WebView2 hang / throttled / event hilang** | Fallback timer Rust `260ms` (dengan verifikasi `seq`) memaksa `set_sidebar_open_inner(false)` sehingga jendela **tidak pernah** tersangkut di ukuran `378px`. |

### B.4 Daftar Kasus Uji (Bagian B)
1. Buka panel (klik notch `focus=false`), klik area kosong desktop/CAD -> panel animasi slide-out 160ms, lalu notch muncul, fokus tetap di CAD.
2. Buka panel (`Alt+Shift+T`, `focus=true`), klik window lain -> animasi slide-out 160ms, lalu notch muncul, fokus tetap di window yang diklik (tidak ditarik balik ke CAD).
3. Buka panel -> aktifkan Pin -> klik window lain -> panel tetap terbuka, nol animasi tutup.
4. Buka panel -> klik window lain -> di tengah 160ms geser kursor lewat panel (tanpa klik) -> panel **tetap** selesai menutup.
5. Buka panel -> klik window lain -> di tengah 160ms klik Pin -> animasi batal, panel tetap terbuka dan ter-Pin.
6. Buka panel -> mouse-leave 1.5s mulai animasi keluar -> geser kursor kembali ke panel -> animasi keluar batal, panel tetap terbuka.
7. Buka panel -> klik kanan kartu (context menu terbuka) / buka `Ctrl+K` -> klik window lain -> overlay langsung hilang, panel animasi keluar bersih.
8. Buka panel -> sedang edit inline catatan -> klik window lain -> perubahan tersimpan (`commitInlineEdit`), panel animasi keluar bersih.
9. Buka panel -> tekan `Alt+Shift+T` saat terbuka -> animasi keluar 160ms lalu fokus kembali ke CAD (`restore_focus = true`).
10. Buka panel -> klik kiri ikon System Tray -> animasi keluar 160ms dan tidak memantul terbuka lagi.
11. Aktifkan `prefers-reduced-motion: reduce` di Windows -> klik window lain -> panel langsung menutup tanpa delay 160ms.
12. Simulasi frontend tidak merespons `confirm_animated_collapse` (unit test Rust) -> setelah `260ms`, fallback timer menutup jendela secara paksa.

---

## C. UI LEBIH BERBASIS IKON

> **Fakta penting codebase:** `lucide-react` **TIDAK terpasang** di `package.json:13-28` (sempat dipasang di Fase 5.2 lalu dihapus saat pembersihan Fase 6, `PROGRESS.md:122`). Seluruh ikon saat ini adalah inline `<svg>` solid (`fill="currentColor"`). Tabel di bawah tetap mencantumkan nama ikon `lucide-react` yang padan sesuai permintaan; saat eksekusi, pilih salah satu: pasang `lucide-react` dan seragamkan seluruh ikon ke stroke `2px`, atau gambar padanan inline SVG kecil (nol dependensi baru, selaras `ponytail`).

### C.1 Inventaris Label Teks UI & Kelayakan Ikon

| Lokasi | Teks Sekarang | Path:Baris | Bisa Jadi Ikon? | Ikon `lucide-react` Cocok | Tooltip / `aria-label` Wajib | Risiko Ambigu / Alasan Keputusan |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Header** | `SEN 17 DES` (tanggal) | `StatusBar.tsx:161-163` | **Tidak** | - | - | Data utama header |
| **Header** | `Sinkron...` / `Offline` / `Offline (N)` / `Antrean (N)` / `Tersinkron` / `Lokal` | `StatusBar.tsx:93-103, 167` | **Ya** | `RefreshCw` / `CloudOff` / `CloudUpload` / `CloudCheck` / `HardDrive` (+ angka `N` bila ada antrean) | Ya: `"Tersinkron · HH:MM"`, `"Offline (N antrean)"` | Rendah; menghemat ~55px di header 368px dan memenuhi `DESIGN.md:193` (status bukan warna saja) |
| **Header** | `✓ N hari ini` | `StatusBar.tsx:169-175` | **Ya (ringkas)** | `CheckCheck` (atau `Check`) + angka `N` saja (hapus `"hari ini"`) | Ya: `"N selesai hari ini · M minggu ini"` | Rendah; menghemat ~38px di header |
| **Banner** | `Mengunduh update vX...` | `StatusBar.tsx:268-271` | **Tidak** | `Download` (pelengkap) | - | Pesan progres jarang muncul |
| **Banner** | `Update vX siap · Restart sekarang` + tombol `Restart sekarang` | `StatusBar.tsx:281-297` | **Tidak** (ringkas tombol jadi `Restart`) | `RotateCw` (pelengkap) | - | Aksi restart app berisiko; ikon-only terlalu berbahaya |
| **Banner** | `Sesi Google habis` + `Login ulang` | `StatusBar.tsx:306-316` | **Tidak** | `LogIn` (pelengkap) | - | Aksi jarang & kritikal |
| **Banner** | `Waktunya cek tugas · {N}s` + `Tahan` | `StatusBar.tsx:337-348` | **Parsial** | `Bell` + `{N}s` + tombol `Tahan` (pertahankan teks tombol) | Ya pada tombol | Timer 15s cepat; tombol `Tahan` harus langsung terbaca tanpa hover tooltip |
| **Banner** | `{N} perubahan gagal` + `Coba lagi` + `Buang` | `StatusBar.tsx:357-379` | **Parsial**: `Coba lagi` -> Ya; `Buang` -> **Tidak** | `RotateCcw` (`Coba lagi`) | Ya: `"Coba lagi sinkronkan perubahan gagal"` | **`Buang` destruktif** (menghapus perubahan offline) -> wajib tetap teks |
| **Tab Kategori** | `Semua`, `{project.title}` | `ProjectList.tsx:2794, 2845` | **Tidak** | - | - | Data dinamis + `DESIGN.md:158` menetapkan chip kategori teks-only |
| **Tab Kategori** | `+` (teks karakter) | `ProjectList.tsx:2875` | **Ya** (ganti teks `+` ke SVG) | `Plus` | Sudah ada (`Buat kategori baru`) | Nol risiko; alignment optis lebih rapi |
| **Strip Fokus** | `Fokus hari ini` + `{N}/3` | `ProjectList.tsx:2914-2927` | **Tidak** | `Star` (sudah ada) | - | Label bagian |
| **Bar Completed** | `Auto-hapus 7 hari setelah selesai` + `Bersihkan Semua` | `ProjectList.tsx:2985, 2993` | **Tidak** | `Trash2` (pelengkap) | - | Kebijakan retensi & **aksi destruktif massal** -> wajib teks |
| **Bar Mode Atur** | `Mode Atur · Esc selesai` + `Reset` + `Selesai` | `ProjectList.tsx:3005-3020` | **Parsial**: `Reset` -> Ya; `Selesai` -> Tidak | `RotateCcw` (`Reset`) | Ya: `"Reset ukuran & urutan tab"` | `Reset` punya Undo 4s; `Selesai` tetap teks agar pintu keluar mode jelas |
| **Kartu** | Chip ukuran `1×1` / `2×1` / `1×2` / `2×2` | `ProjectList.tsx:2669` | **Ya** | Custom SVG mini grid (Bagian D) | Ya: `"Ukuran 2×1 · Klik untuk ganti"` | Rendah (bentuk kotak langsung mewakili proporsi kartu) |
| **Kartu** | Badge tanggal (`Terlewat`, `Hari ini`, `Besok`, `15 Des`) | `ProjectList.tsx:2089, 2106` | **Tidak** | `AlertCircle` / `Calendar` (pelengkap kecil) | - | Tanggal spesifik tidak bisa diwakili ikon saja |
| **Kartu** | `+ Tanggal` (hover) | `ProjectList.tsx:2119` | **Ya** | `CalendarPlus` | Ya: `"Tambah tanggal"` | Rendah; jauh lebih hemat tempat di kartu `1×1` |
| **Kartu** | `Auto-hapus {N}h lagi` / `{N}h` | `ProjectList.tsx:3486, 3713` | **Ya (ringkas)** | `Clock` + `{N}h` | Ya: `"Auto-hapus {N} hari lagi"` | Rendah; seragamkan Note & To-Do ke `Clock` + `{N}h` |
| **Kartu** | `Gagal sinkron` | `ProjectList.tsx:1846, 3492, 3718` | **Ya** (di subtask & kartu `1×1`) | `CloudAlert` / `AlertTriangle` | Ya: `"Gagal sinkron ke Google Tasks"` | Rendah; di kartu `1×1` teks `"Gagal sinkron"` memotong footer |
| **Kartu** | `Selesaikan induk?` | `ProjectList.tsx:2151` | **Tidak** | `Check` (sudah ada) | - | Ambigu jika hanya ikon centang (subtask vs induk) |
| **Kartu (Swipe)** | `Selesai` / `Besok` | `ProjectList.tsx:3396, 3400` | **Tidak** | `Check` / `Clock` (sudah ada) | - | Hanya muncul saat swipe, teks mempertegas aksi |
| **Empty/Loading** | `Memuat tugas...`, `Semua beres`, `Tambah task`, `Coba lagi` | `ProjectList.tsx:3061,3116,3121,3165,3179`; `App.tsx:3629,3635` | **Tidak** | - | - | Syarat `antislop` R-27 (harus jelaskan sebab & aksi berikutnya) |
| **Context Menu** | `Tandai Selesai`, `Edit`, `Tambah Subtask`, `Snooze` (4 opsi), `Salin Teks`, `Hapus`, `Atur layout...` | `ProjectList.tsx:3767-3972` | **Tidak** | Ikon pelengkap (`Check`, `Pencil`, `ListPlus`, `Copy`, `Trash2`, `LayoutGrid`) | - | Menu vertikal butuh teks agar tidak ambigu & aman untuk `Hapus` |
| **Context Menu** | `Ukuran Kotak`: `1×1`..`2×2` + `Reset` | `ProjectList.tsx:3906-3948` | **Ya** | Custom SVG mini grid (4 tombol) + `RotateCcw` (`Reset`) | Ya per tombol | Rendah; label grup `"Ukuran Kotak"` tetap ada sebagai konteks |
| **Date Picker** | Chip (`Hari ini`..`Tanpa tanggal`), `<` & `>` | `ProjectList.tsx:4009, 4035, 4059` | Chip: **Tidak**; `<`/`>`: **Ya** | `ChevronLeft`, `ChevronRight` | Sudah ada (`Bulan sebelumnya/berikutnya`) | Ganti teks `&lt;`/`&gt;` ke SVG chevron |
| **Popover Kategori** | `Kategori baru`, `Batal`, `Buat`, `Hapus kategori`, `Yakin hapus?` | `ProjectList.tsx:4123-4269` | **Tidak** | - | - | Form & **aksi destruktif online-only tanpa Undo** -> wajib teks |
| **Move Menu** | `Geser naik`, `Geser turun`, `Pindah ke kategori` | `ProjectList.tsx:4324-4352` | **Tidak** | `ArrowUp`, `ArrowDown` (sudah ada) | - | Daftar teks kategori tujuan |
| **Quick-Add** | `Shift+Enter baris baru` | `QuickAdd.tsx:482` | **Hapus / pindah** | - | - | Duplikat dengan placeholder `QuickAdd.tsx:559`; memakan baris chip |
| **Quick-Add & QC** | Chip `#kategori ×`, `tanggal ×`, `Fokus ×`, `+ {project}`, `Enter · Esc` | `QuickAdd.tsx:423-474`, `App.tsx:3376-3408` | **Parsial**: ganti karakter `×` ke SVG | `X`, `Star` | Sudah ada | Teks nilai chip wajib tetap; hanya ganti glyph `×` |
| **Command Palette** | `Esc`, daftar aksi (`>Atur Layout`, dll), `Ketik > untuk mode aksi`, `Panah · Enter` | `CommandPalette.tsx:200,299,317-320`, `App.tsx:3118-3212` | **Tidak** (tambah ikon pelengkap di kiri aksi) | `LayoutGrid`, `Pin`, `Moon`, `RefreshCw`, `FolderOpen`, `Download` | - | Palette pencarian berbasis teks |
| **Toast / Undo** | `{label}` + `Urungkan`; toast pesan singkat | `App.tsx:3705, 3712, 3754` | **Tidak** | `Undo2` (pelengkap di tombol `Urungkan`) | - | Jendela 4 detik terlalu singkat untuk menebak ikon-only |

---

### C.2 Panduan `DESIGN.md` Terkait Ikon & Bentrok di Ruang 368px

**Panduan `DESIGN.md` yang relevan:**
- **Tombol ikon (`DESIGN.md:132-137`):** bentuk bulat penuh (`rounded.pill`), ukuran & target klik minimal **`32px`**, latar `{surface-strong}`, ikon `{ink}`; state Pin aktif memakai `{primary}` + `{on-primary}`.
- **Checkbox (`DESIGN.md:180-183`):** lingkaran visual `20px`, border `2px {ink}`, area klik diperluas ke **`32px`**.
- **Focus ring (`DESIGN.md:119, 264`):** `2px solid {primary}, offset 2px` wajib pada semua kontrol interaktif.
- **Status bukan hanya warna (`DESIGN.md:193, 282`):** setiap status wajib membawa ikon atau teks.
- **Kategori vs Completed (`DESIGN.md:158, 162`):** chip kategori **teks saja tanpa ikon**; tab `Completed` **ikon centang saja** menempel di ujung kanan.
- **Tanpa shadow (`DESIGN.md:117, 268`):** tidak ada `box-shadow` di tombol, kartu, maupun popover.
- **Aksesibilitas ikon (`antislop` R-04, R-39):** ikon-only wajib punya `aria-label`, SVG `aria-hidden="true"`, `cursor: pointer`, dan gaya stroke/fill seragam.

**Titik bentrok dengan arah "icon-first" & lebar 368px:**
1. **Header `StatusBar` (`col-span-8` vs `col-span-4` di `StatusBar.tsx:122, 192`):**
   - Lebar dalam panel = `368px - 20px (padding) = 348px`. `col-span-4` hanya ~`112px`. Tiga tombol ikon `32px` + `gap-1` (`4px`×2) + `p-1` (`4px`×2) = tepat `112px` (nol margin; tombol ke-4 mustahil masuk).
   - `col-span-8` (~`230px`): jika memakai `display: 20px` (`DESIGN.md:84`) untuk `"SEN 17 DES"`, teks status (`"Tersinkron"`) + `"✓ 3 hari ini"` akan terpotong. Mengubah status & statistik selesai menjadi **ikon + angka** justru menyelesaikan bentrok ini.
2. **Target `32px` di kartu `1×1` (~`168px` lebar):**
   - Overlay aksi kanan atas (`grip` + `trash` + `star` di `ProjectList.tsx:2014-2071`) jika masing-masing `32px` akan memakan `96px+` (> 60% lebar kartu `1×1`), menutupi judul saat hover.
   - Checkbox hit-area `32px` (`DESIGN.md:183`) di kartu `1×1` rawan bertabrakan dengan klik area kartu untuk expand subtask/keterangan (`ProjectList.tsx:1696-1733`).
   - Keputusan ruang: pertahankan `32px` hit-area di header (visual `28px` + `p-0.5` / `32px` full dengan `col-span-5` bila kiri sudah ringkas), dan batasi tombol overlay kartu `1×1` di `22-24px`.
3. **Aturan kategori tanpa ikon (`DESIGN.md:158`):**
   - Arah "icon-first" tidak boleh diterapkan ke chip kategori (`Semua` & daftar proyek) karena bertentangan dengan `DESIGN.md:158` dan daftar proyek bersifat dinamis.
4. **Konsistensi gaya ikon (`fill` solid vs `lucide-react` stroke):**
   - Seluruh SVG saat ini bertipe *solid fill* (`StatusBar.tsx:204`, `QuickAdd.tsx:513`, `ProjectList.tsx:2039`). Jika menambah `lucide-react` hanya untuk ikon baru, UI akan belang (*mixed solid + thin-stroke*). Harus seragamkan seluruh ikon dalam satu sistem.

---

### C.3 Masukan UI Keseluruhan (Urut Dampak, Tegas)

1. **Ringkas status sync & statistik selesai di `StatusBar` menjadi ikon+angka.**  
   *Alasan:* Membebaskan ~90px di header 368px sehingga tanggal tidak terpotong dan area tombol kanan bisa naik dari `24px` ke `28-32px` tanpa menambah baris. *Usaha: Kecil.*
2. **Ganti resize jendela Rust ke `SetWindowPos` atomik dan cegah double-resize F8 saat buka panel.**  
   *Alasan:* Menghilangkan sumber jank terbesar yang tidak bisa diperbaiki lewat CSS semata (flicker posisi & lompatan tinggi di tengah morph). *Usaha: Sedang.*
3. **Terapkan handshake `sidebar-will-close` + fallback 260ms untuk blur/klik-luar/hotkey.**  
   *Alasan:* Klik ke CAD adalah cara tutup paling sering; animasi keluar 160ms yang konsisten membuat aplikasi terasa native dan selesai. *Usaha: Sedang.*
4. **Ganti kontrol ukuran kartu (`1×1`..`2×2`) menjadi glyph mini-grid SVG di Mode Atur & Context Menu.**  
   *Alasan:* Rasio `1×2` vs `2×1` jauh lebih cepat dipindai sebagai bentuk visual daripada membaca angka kecil `9.5px`. *Usaha: Kecil.*
5. **Perketat seluruh durasi animasi ke `<= 210ms`, batasi stagger ke 5 kartu pertama, hapus `scale` pada morph/kartu, dan buang `box-shadow`/`background-position` animasi.**  
   *Alasan:* Menghilangkan blur subpixel teks WebView2, memotong ekor stagger 428ms, dan menjamin 100% animasi berjalan di compositor GPU tanpa beban ke CAD. *Usaha: Kecil.*
6. **Ganti `+ Tanggal` hover dan badge `Gagal sinkron` / `Auto-hapus Xh lagi` yang panjang di kartu menjadi ikon+angka ringkas.**  
   *Alasan:* Kartu `1×1` (~168px) sangat sempit; teks panjang di footer memotong nama proyek dan mendorong tinggi baris Bento (`--row-unit`). *Usaha: Kecil.*
7. **Hapus hint `"Shift+Enter baris baru"` dari baris chip `QuickAdd` dan ganti karakter teks (`+`, `<`, `>`, `×`) menjadi SVG tajam.**  
   *Alasan:* Hint sudah ada di placeholder (`QuickAdd.tsx:559`); karakter ASCII terlihat tidak sejajar secara vertikal pada DPI 125%/150%. *Usaha: Kecil.*
8. **Seragamkan gaya semua ikon (tetap inline SVG solid ringan, tanpa menambah dependensi `lucide-react`).**  
   *Alasan:* Mengikuti `ponytail` (nol dependensi baru, bundle tetap kecil) dan `antislop` R-04 (menghindari tampilan generik thin-stroke default), sekaligus konsisten dengan 20+ ikon solid yang sudah ada di codebase. *Usaha: Kecil.*
9. **Tambahkan `popoverIn` (`160ms`) ke Context Menu, Move Menu, Color Popover, dan Create Category Popover.**  
   *Alasan:* Saat ini hanya `CommandPalette` dan `DatePicker` yang punya animasi masuk (`App.css:275-278`), sementara 4 popover lainnya muncul mendadak. *Usaha: Kecil.*

---

## D. PILIHAN UKURAN KARTU (1×1, 2×1, 1×2, 2×2) BERBENTUK IKON

### D.1 Lokasi Kode Saat Ini
- **Definisi preset & rotasi:** `CARD_LAYOUT_PRESETS` & `getNextCardLayoutPreset` di `src/lib/tauriApi.ts:1047-1059`.
- **Chip sudut kartu (Mode Atur Layout):** `renderArrangeControls` di `src/components/ProjectList.tsx:2646-2670` (`data-size-chip`, menampilkan teks `{effectiveLayout.colSpan}×{effectiveLayout.rowSpan}`).
- **Grid 4 tombol di Context Menu:** `src/components/ProjectList.tsx:3888-3951` (`grid grid-cols-4 gap-1`, menampilkan teks `{preset.colSpan}×{preset.rowSpan}`).
- **Handle drag resize sudut kanan-bawah:** `src/components/ProjectList.tsx:2672-2733` (`data-resize-handle`, sudah berupa ikon garis diagonal SVG).

### D.2 Desain Glyph Mini-Grid SVG (`CardSizeGlyph`)
- **Geometri:** Grid `2×2` dalam `viewBox="0 0 16 16"`, 4 sel dasar `6×6` (`rx="1.5"`) pada koordinat `(1,1)`, `(9,1)`, `(1,9)`, `(9,9)` dengan `opacity="0.24"` sebagai kerangka grid, lalu 1 `<rect>` solid (`opacity="1"`) menandai ukuran aktif:
  - `1×1`: `width=6, height=6` (kiri atas)
  - `2×1`: `width=14, height=6` (penuh 1 baris atas)
  - `1×2`: `width=6, height=14` (penuh 1 kolom kiri)
  - `2×2`: `width=14, height=14` (penuh 4 sel)
- **Keadaan aktif / tidak aktif:**
  - **Context Menu (4 tombol):** aktif memakai latar aksen (`bg-[#f4d18c] text-[#1e1f22]` atau nanti `var(--primary)` + `var(--on-primary)`) + `aria-pressed="true"`; tidak aktif memakai `bg-[#353840]/70 text-[#ecece8]` dengan hover `bg-[#444854]`.
  - **Chip sudut kartu (Mode Atur):** idle memakai `border-[#1e1f22]/25 bg-white/65 text-[#1e1f22]`; saat drag-resize (`isResizing`) membalik kontras menjadi `border-[#1e1f22] bg-[#1e1f22] text-[#ecece8]` sambil live-update bentuk glyph mengikuti `resizingPreview.layout`.
- **Tooltip & `aria-label`:**
  - Context menu: `title={`Ukuran ${p.colSpan}×${p.rowSpan} (${SIZE_DESC})`}` (`1×1`: kecil, `2×1`: lebar, `1×2`: tinggi, `2×2`: besar), `aria-label` sama, `aria-pressed={isActivePreset}`, `<svg aria-hidden="true">`.
  - Chip Mode Atur: `title={`Ukuran ${c}×${r} · Klik untuk ganti`}`, `aria-label={`Ubah ukuran kotak ${task.title}, saat ini ${c}×${r}`}`.
- **Target klik `>= 32px`:**
  - **Context Menu:** lebar 4 kolom pada `min-w-[168px]` = ~`38px`/tombol -> pakai `h-8` (`32px`), target klik **`38×32px`** (memenuhi `>= 32px`).
  - **Chip sudut kartu (Mode Atur):** visual `24×24px` (`h-6 w-6`) agar tidak menimpa teks judul kartu `1×1` (ruang kanan `pr-9` = `36px` di `ProjectList.tsx:3433, 3572`), ditambah pseudo-element hit-area `after:content-[''] after:absolute after:-inset-1` -> target klik efektif **`32×32px`**.

### D.3 Contoh Markup SVG/JSX Singkat (Hanya Referensi Laporan)

```tsx
const SIZE_LABELS: Record<string, string> = {
  "1x1": "1×1 (kecil)",
  "2x1": "2×1 (lebar)",
  "1x2": "1×2 (tinggi)",
  "2x2": "2×2 (besar)",
};

function CardSizeGlyph({ colSpan, rowSpan }: CardLayout) {
  return (
    <svg
      className="h-3.5 w-3.5 shrink-0"
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
    >
      <rect x="1" y="1" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="9" y="1" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="1" y="9" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="9" y="9" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect
        x="1"
        y="1"
        width={colSpan === 2 ? 14 : 6}
        height={rowSpan === 2 ? 14 : 6}
        rx="1.5"
      />
    </svg>
  );
}

// Pemakaian di Context Menu (target klik ~38x32px):
<button
  type="button"
  role="menuitem"
  aria-pressed={isActivePreset}
  aria-label={`Ukuran ${SIZE_LABELS[`${preset.colSpan}x${preset.rowSpan}`]}`}
  title={`Ukuran ${SIZE_LABELS[`${preset.colSpan}x${preset.rowSpan}`]}`}
  className={`flex h-8 items-center justify-center rounded-lg transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
    isActivePreset
      ? "bg-[#f4d18c] text-[#1e1f22]"
      : "bg-[#353840]/70 text-[#ecece8] hover:bg-[#444854]"
  }`}
>
  <CardSizeGlyph colSpan={preset.colSpan} rowSpan={preset.rowSpan} />
</button>

// Pemakaian di Chip Mode Atur (visual 24x24px, hit-area 32x32px):
<button
  type="button"
  data-no-expand
  data-size-chip
  aria-label={`Ubah ukuran kotak ${task.title}, saat ini ${effectiveLayout.colSpan}×${effectiveLayout.rowSpan}`}
  title={`Ukuran ${SIZE_LABELS[`${effectiveLayout.colSpan}x${effectiveLayout.rowSpan}`]} · Klik untuk ganti`}
  className="relative flex h-6 w-6 items-center justify-center rounded-md border after:absolute after:-inset-1 after:content-[''] ..."
>
  <CardSizeGlyph colSpan={effectiveLayout.colSpan} rowSpan={effectiveLayout.rowSpan} />
</button>
```

### D.4 File Disentuh & Risiko
- **File disentuh:** `src/components/ProjectList.tsx` saja (komponen helper lokal `CardSizeGlyph` + ganti isi tombol di baris `2652-2670` dan `3921-3950`).
- **Risiko:**
  1. **Unit test:** `tests/frontend-helpers.test.ts` hanya menguji fungsi murni tanpa DOM (`package.json:9`, `tests/frontend-helpers.test.ts:1-59`), sehingga **nol test pecah**.
  2. **Konflik edit paralel:** sesi lain sedang mengerjakan `ProjectList.tsx` -> wajib tunggu sesi tersebut commit sebelum menyentuh file ini.
  3. **Hit-area `after:-inset-1` di Mode Atur:** pastikan `data-size-chip` tetap diblokir di `handleCardPointerDown` (`ProjectList.tsx:1528`, `event.target.closest("[data-resize-handle], [data-size-chip]")`) agar klik di pinggir hit-area tidak memicu drag kartu (aman karena pseudo-element bagian dari target `<button>`).

---

## Ringkasan Eksekutif & Sub-Fase Eksekusi

Token animasi CSS, `SetWindowPos` atomik di Rust, dan handshake `sidebar-will-close` siap dieksekusi langsung tanpa konflik dengan sesi paralel di `ProjectList.tsx`. Yang butuh keputusanmu sebelum mulai adalah: (1) tetap memakai inline SVG seragam tanpa dependensi baru atau memasang ulang `lucide-react` untuk seluruh ikon, dan (2) apakah perubahan ikon `StatusBar`/`ProjectList` dikerjakan sekarang atau digabung ke Fase 13 (migrasi `DESIGN.md`). Risiko terbesar adalah regresi race condition fokus CAD / tray anti-bounce pada handshake `sidebar-will-close` serta konflik merge di `ProjectList.tsx` (4.420 baris) bila dikerjakan sebelum sesi paralel selesai.

### Daftar Sub-Fase Eksekusi Disarankan (1 Sub-Fitur per Sesi)

| Sub-Fase | Ruang Lingkup | File Boleh Disentuh | Kriteria Selesai |
| :--- | :--- | :--- | :--- |
| **M1. Rust `SetWindowPos` Atomik & Anti Double-Resize** | Ganti `set_position`+`set_size` ke `SetWindowPos` atomik di Windows; cache tinggi terakhir per tab + ambang delta 8px di `set_panel_height` | `src-tauri/src/window_ctrl.rs`, `src/lib/tauriApi.ts`, `src/App.tsx` | `cargo test`, `npm run build`, `npm test` lulus; buka/tutup 20x tanpa flicker posisi atau lompatan tinggi |
| **M2. Handshake `sidebar-will-close` (Animasi Tutup Blur/Klik Luar/Hotkey)** | Tambah `PendingClose`/`close_seq`, event `sidebar-will-close`, command `confirm_animated_collapse` & `cancel_animated_collapse`, fallback timer 260ms, naikkan `TRAY_BLUR_DEBOUNCE` ke 320ms | `src-tauri/src/window_ctrl.rs`, `src-tauri/src/lib.rs`, `src/lib/tauriApi.ts`, `src/App.tsx`, `tests/frontend-helpers.test.ts` | `cargo test` (termasuk unit test fallback & cancel `seq`), `npm test`, `npm run build` lulus; seluruh 12 kasus uji Bagian B lolos |
| **M3. Koreografi Motion & Pembersihan Non-Composited** | Token motion `<= 210ms`, hapus `scale` morph/kartu, stagger maks 5 kartu (`14ms`), `--ease-exit` `160ms`, `onAnimationEnd`, hapus `box-shadow` di `bentoItemHighlight` & `background-position` di `notch-hover-sheen`, tambah `popoverIn` ke semua popover | `src/App.css`, `src/App.tsx`, `src/components/ProjectList.tsx` *(tunggu sesi paralel)* | `npm run build`, `npm test` lulus; `prefers-reduced-motion: reduce` = 0ms; nol animasi `box-shadow` / `background-position` |
| **M4. Header Icon-First & Perbaikan Target Klik `StatusBar`** | Ubah status sync & statistik `"✓ N hari ini"` jadi ikon+angka ringkas + tooltip lengkap; naikkan tombol header ke `28px` visual (`32px` hit-area); ubah `Coba lagi` banner gagal bila dipilih | `src/components/StatusBar.tsx` | `npm run build` lulus; tanggal, status, statistik, dan 3 tombol muat rapi di `368px` tanpa terpotong |
| **M5. Glyph Ukuran Kartu (`CardSizeGlyph`) & Ikon Mikro Kartu/Quick-Add** | Ganti chip & preset context menu `1×1`..`2×2` ke `CardSizeGlyph` SVG (`32px` hit-area), ganti `+ Tanggal` ke ikon `CalendarPlus`, ringkas badge `Auto-hapus` & `Gagal sinkron`, ganti karakter `+`/`<`/`>`/`×` ke SVG, hapus hint duplikat di `QuickAdd` | `src/components/ProjectList.tsx` *(tunggu sesi paralel)*, `src/components/QuickAdd.tsx`, `src/App.tsx` | `npm run build`, `npm test` lulus; semua kontrol ikon punya `aria-label`, tooltip, focus ring, dan `aria-hidden="true"` pada SVG |
