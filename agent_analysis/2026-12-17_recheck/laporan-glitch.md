# Analisis Glitch Visual: Notch Terbang ke Kiri-Atas & Tampilan Ter-Reset Saat Klik Task

Tanggal: 2026-12-17  
Ruang lingkup: analisis statis (read-only) atas `src-tauri/src/window_ctrl.rs`, `src-tauri/tauri.conf.json`, `src/App.tsx`, `src/components/ProjectList.tsx`, `src/lib/tauriApi.ts`, dan `src/App.css`.

---

## 1. Jawaban Singkat per Pertanyaan Analisis

### (1) Urutan Buka Panel & Mengapa Notch Terbang ke Kiri-Atas
Urutan aktual saat notch diklik:
1. `handleNotchClick()` (`src/App.tsx:2818-2836`) memanggil `expandSidebar(false, true)` (`src/App.tsx:2824`) sementara `morphPhase` masih `"closed"` (DOM masih merender tombol notch di `src/App.tsx:3565-3670`).
2. `expand_sidebar` (`src-tauri/src/window_ctrl.rs:1864-1877`) -> `set_sidebar_open` (`772-774`) -> `set_sidebar_open_inner` (`776-859`).
3. **Di dalam `set_sidebar_open_inner`, jendela dibesarkan DULUAN sebelum event dikirim ke frontend:**
   - `apply_dock_geometry(&window, true, ...)` (`window_ctrl.rs:791-797`) menghitung rect baru (`compute_expanded_rect`, `566-595`): `x` lompat ke **kiri** sebesar `(378 - 22) * scale = 356 * scale` px, `y` lompat ke **atas** (mis. dari `448` ke `104` pada 1080p @100% DPI), dan ukuran berubah dari `22×144` menjadi `378×832`.
   - `apply_physical_rect` (`667-678`) memanggil `win32::set_window_rect_atomic` (`2087-2109`) yang memanggil Win32 `SetWindowPos(hwnd, null, rect.x, rect.y, width, height, SWP_NOACTIVATE | SWP_NOZORDER)`.
   - `ShowWindow(SW_SHOWNOACTIVATE)` dipanggil (`815-818`).
   - **Baru di baris `853`**, `app.emit(EVENT_SIDEBAR_STATE_CHANGED, true)` dikirim secara asinkron ke WebView2.
4. Frontend menerima event di `onSidebarStateChanged` (`src/App.tsx:2434-2443`) -> `applyMorphEvent("rustOpen")` (`354-370`) -> `setMorphPhase("open")` (`359`) -> React me-render `<main className="... sidebar-morph-open">` (`3735-3737`).
5. **Mengapa notch muncul di KIRI-ATAS `(0, 0)` jendela baru selama beberapa frame?**
   - Koordinat fisik vs DPI sudah konsisten (`compute_collapsed_rect` dan `compute_expanded_rect` sama-sama mengalikan logical px dengan `monitor.scale_factor()`).
   - Penyebab posisi kiri-atas adalah **surface/bitmap lama `22×144` milik WebView2 (out-of-process DirectComposition) dan client bits Win32 tetap berjangkar di origin `(0, 0)` (kiri-atas) dari `HWND` yang sudah pindah ke `(rect.x, rect.y)` dan membesar ke `378×832`**, selama beberapa frame sebelum WebView2 selesai memproses `WM_SIZE` (`put_Bounds`), menerima IPC `sidebar-state-changed`, me-render React `morphPhase === "open"`, dan men-commit frame compositor baru.
   - Setelah `morphPhase === "open"`, `useEffect` di `src/App.tsx:3149-3183` menjalankan `rAF` -> `setPanelHeight(desiredHeight)` yang memanggil `SetWindowPos` **kedua** (`window_ctrl.rs:1995-2001`) bila tinggi konten berbeda `>= 4px` dari tinggi sebelumnya.

### (2) Peran `set_panel_height`, `ResizeObserver`, `isStaggerActive`, dan Remount Saat Klik Task
- **`ResizeObserver`**: **Tidak ada** `ResizeObserver` di `src/App.tsx` maupun `src/components/ProjectList.tsx`.
- **`setPanelHeight`**: Hanya dipanggil di satu `useEffect` (`src/App.tsx:3149-3183`) dengan dependency `[morphPhase, panelOpenSeq, activeCategory, hasLoadedCache, layoutVersion, isArranging, cache?.starredTaskIds?.length]`.
  - Klik tunggal badan kartu (`handleCardSingleClick`, `src/components/ProjectList.tsx:1758-1795`) hanya mengubah state lokal `expandedSubtaskIds` (setelah `DOUBLE_CLICK_DEFER_MS = 300ms`) — **tidak** memanggil `setPanelHeight`, **tidak** mengubah `panelOpenSeq` / `layoutVersion`, dan **tidak** me-remount kartu (`key={task.id}` stabil di `ProjectList.tsx:3337`, `CardTag` `"article" | "div"` tidak berubah saat klik biasa).
  - Namun klik pada **tombol Star** (`ProjectList.tsx:2040-2044`) mengubah `cache.starredTaskIds.length` -> memicu `setPanelHeight` (`App.tsx:3182`) -> `SetWindowPos` mengubah `y` dan `height`.
  - Klik task di panel **"Fokus hari ini"** (`ProjectList.tsx:2898-2905` -> `handlePaletteSelectTask`, `App.tsx:2895-2922`) saat tab aktif berbeda memanggil `handleSelectCategory` -> mengubah `activeCategory` -> memicu **baik** `setIsStaggerActive(true)` (memutar ulang `.bento-item-in` pada semua kartu selama `STAGGER_RESET_MS = 260ms`, `ProjectList.tsx:847-857, 3268, 3397`) **maupun** `setPanelHeight`.
- **`panelOpenSeq`**: Hanya naik saat transisi `prev === "closed" && next === "open"` (`App.tsx:360-362`). Tidak dipicu oleh klik task biasa.

### (3) Peran Perubahan M2 (`pending_close`, `cancel_pending_close`, `onPointerDownCapture`)
Ini adalah **temuan paling kuat untuk gejala "klik task -> tampilan seperti ter-reset"**:
1. Di `src/App.tsx:3735-3737`:
   ```tsx
   className={`dark-bento-panel ... ${
     morphPhase === "closing" ? "sidebar-morph-closing" : "sidebar-morph-open"
   }`}
   ```
   Ketika `morphPhase` sempat masuk `"closing"` lalu dibatalkan oleh `onPointerDownCapture` pada `<main>` (`src/App.tsx:3707-3711`) -> `cancelClosingMorph()` (`429-440`) -> `applyMorphEvent("cancelClosing")`, kelas `<main>` berubah dari `sidebar-morph-closing` kembali ke **`sidebar-morph-open`**.
2. Di CSS (`src/App.css:150-159, 172-175`), memasang kembali `.sidebar-morph-open` **memutar ulang `@keyframes sidebar-morph-open` dari `opacity: 0; translate3d(12px, 0, 0)`**, sehingga seluruh panel berkedip hilang lalu masuk ulang seperti baru dibuka ("ter-reset").
3. Selain itu, transisi `morphPhase: "closing" -> "open"` ikut memicu ulang `useEffect` `setPanelHeight` (`src/App.tsx:3149-3183`, dependency `morphPhase` di baris `3176`).
4. Di `onSidebarWillClose` (`src/App.tsx:2469-2481`), sebelum klik sempat membatalkan close, handler **sudah lebih dulu** menjalankan `commitActiveUndoToastRef.current()`, `setIsCommandPaletteOpen(false)`, `exitArrangeModeRef.current(...)`, dan `setCloseOverlaysSignal((n) => n + 1)` — mereset seluruh menu/popover/mode aktif.
5. **Pemicu masuk `"closing"` sebelum klik task**:
   - `handleNotchClick` (`App.tsx:2824-2833`) memanggil `expandSidebar(false, true)`. Karena `isSidebarHoveredRef.current` masih `false` saat wrapper panel baru mount, `startMouseLeaveClose()` langsung berjalan (1500ms) jika kursor tidak memicu `onMouseEnter`/`onMouseMove`.
   - `WindowEvent::Focused(false)` (`window_ctrl.rs:1055-1060`) atau `outside_click_poll` (`window_ctrl.rs:2316-2326`) mengirim `EVENT_SIDEBAR_WILL_CLOSE` -> `morphPhase = "closing"`. *(Tidak pasti tanpa log `tray-debug.log` seberapa sering `Focused(false)` terpancar saat interaksi internal WebView2 pada Windows target user.)*

### (4) Peran Perubahan M1 (`SetWindowPos`)
- `win32::set_window_rect_atomic` (`src-tauri/src/window_ctrl.rs:2087-2109`) memanggil `SetWindowPos` dengan flag `SWP_NOACTIVATE | SWP_NOZORDER` — **tanpa `SWP_NOCOPYBITS` dan tanpa `SWP_NOREDRAW`**.
- Tanpa `SWP_NOCOPYBITS`, Win32 mempertahankan bit client lama di `(0, 0)` saat jendela bergeser ke kiri-atas dan membesar. Pada jendela `transparent: true, decorations: false` (`src-tauri/tauri.conf.json:19-20`), ini langsung memperlihatkan isi frame lama (notch `22×144`) di sudut kiri-atas jendela baru sampai WebView2 menyelesaikan frame baru.
- `apply_physical_rect` (`window_ctrl.rs:673-678`) langsung `return Ok(())` setelah `set_window_rect_atomic`, sehingga `window.set_size(...)` fallback (`683-689`) **tidak dipanggil** setelah `SetWindowPos`. `tao`/`wry` bergantung pada `WM_SIZE` dari `SetWindowPos` untuk mengupdate bounds WebView2; proses `msedgewebview2.exe` tetap merender secara asinkron. *(Tidak pasti tanpa uji runtime apakah `wry` pada Tauri v2 melewatkan atau menunda `ICoreWebView2Controller::put_Bounds` saat `SetWindowPos` dipanggil langsung vs `window.set_size`.)*

---

## 2. Hipotesis Terurut (Paling Mungkin -> Kurang Mungkin) & Perbaikan Minimal

### Hipotesis 1 (Sangat Tinggi — Menjelaskan Glitch #1: Notch Terbang ke Kiri-Atas)
**Akar masalah**: `set_sidebar_open_inner` (`window_ctrl.rs:791-855`) mengekspansi `HWND` lewat `SetWindowPos` (tanpa `SWP_NOCOPYBITS`) **sebelum** frontend menyembunyikan notch dan sebelum WebView2 merender frame `378×832`. Surface lama `22×144` (berisi notch) tertahan di origin `(0, 0)` = kiri-atas `HWND` yang baru selama beberapa frame.

**Bukti**:
- `src-tauri/src/window_ctrl.rs:791-797, 851-855` (`apply_dock_geometry` sebelum `emit(EVENT_SIDEBAR_STATE_CHANGED)`).
- `src-tauri/src/window_ctrl.rs:2099-2107` (`SetWindowPos` hanya `SWP_NOACTIVATE | SWP_NOZORDER`, tanpa `SWP_NOCOPYBITS`).
- `src/App.tsx:2818-2824, 3565-3670` (notch tetap terlihat di DOM saat `expandSidebar` dipanggil).
- `src-tauri/tauri.conf.json:19-20` (`decorations: false, transparent: true`).

**Perbaikan konkret minimal**:
1. `src-tauri/src/window_ctrl.rs` — fungsi `win32::set_window_rect_atomic` (`2087-2109`):
   - Tambahkan flag `SWP_NOCOPYBITS` pada `SetWindowPos`: `SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOCOPYBITS` (import `SWP_NOCOPYBITS` di `2071-2076`).
2. `src/App.tsx` — fungsi `handleNotchClick` (`2818-2836`) + render notch (`3565-3670`):
   - Tambahkan state/flag ringan `isExpandingFromNotch` (atau sembunyikan notch dengan `opacity-0` + tunggu 1 `requestAnimationFrame` sebelum memanggil `expandSidebar(false, true)`, lalu reset di `onSidebarStateChanged` / `.catch`). Dengan begitu, surface WebView2 sudah transparan (kosong) **sebelum** `SetWindowPos` memindahkan & membesarkan `HWND`, sehingga tidak ada gambar notch yang bisa muncul di kiri-atas.

---

### Hipotesis 2 (Tinggi — Menjelaskan Glitch #2: Klik Task Membuat Tampilan Seperti Ter-Reset)
**Akar masalah**: `<main>` (`src/App.tsx:3735-3737`) selalu mengikat kelas `.sidebar-morph-open` setiap kali `morphPhase !== "closing"`. Ketika panel sempat masuk `"closing"` (via `mouse-leave` dari `handleNotchClick`, atau M2 `sidebar-will-close` dari `blur`/`outside-click`) lalu dibatalkan oleh `onPointerDownCapture` (`3707-3711`) -> `cancelClosingMorph()`, kelas `.sidebar-morph-open` dipasang ulang dan **memutar ulang animasi masuk seluruh panel** (`opacity: 0` + geser `12px`), sekaligus memicu ulang `useEffect` `setPanelHeight` (`3149-3183`). Selain itu, `onSidebarWillClose` (`2473-2481`) langsung mereset overlay/menu/arrange mode sebelum close benar-benar terjadi.

**Bukti**:
- `src/App.tsx:3707-3711, 3735-3737` (`onPointerDownCapture` -> `cancelClosingMorph()` -> toggle balik ke `.sidebar-morph-open`).
- `src/App.css:150-159, 172-175` (`.sidebar-morph-open` memulai dari `opacity: 0; translate3d(12px, 0, 0)`).
- `src/App.tsx:3149-3183` (`morphPhase` masuk dependency `setPanelHeight`).
- `src/App.tsx:2473-2481` (`onSidebarWillClose` langsung memanggil `setCloseOverlaysSignal` & `exitArrangeModeRef`).
- `src/App.tsx:2824-2833` (`handleNotchClick` memanggil `startMouseLeaveClose()` saat `isSidebarHoveredRef.current` masih `false`).

**Perbaikan konkret minimal**:
1. `src/App.tsx` + `src/lib/tauriApi.ts`:
   - Pisahkan fase `"opening"` (atau flag `hasCompletedOpenMorph` / `shouldPlayOpenMorph` yang hanya `true` saat transisi `closed -> open` dan menjadi `false` setelah `sidebar-morph-open` selesai atau saat `cancelClosing`), sehingga `closing -> open` (`cancelClosingMorph`) **tidak** memasang ulang `.sidebar-morph-open` (cukup kembali ke keadaan statis `opacity: 1; transform: none`).
2. `src/App.tsx` — `useEffect` `setPanelHeight` (`3149-3183`):
   - Ganti guard agar tidak menembak ulang `setPanelHeight` hanya karena `closing -> open` (cukup bergantung pada `panelOpenSeq`, `activeCategory`, `hasLoadedCache`, `layoutVersion`, `isArranging`, `cache?.starredTaskIds?.length`, dengan pengecekan `morphPhaseRef.current === "open"`).
3. `src/App.tsx` — `onSidebarWillClose` (`2469-2481`):
   - Tunda `setCloseOverlaysSignal` / `exitArrangeModeRef` sampai close benar-benar terkonfirmasi (`onSidebarStateChanged(false)`), agar pembatalan close tidak mereset state UI.

---

### Hipotesis 3 (Sedang — Kontributor Glitch #2 pada Klik Task Tertentu: Fokus Hari Ini / Star / Edit Notes)
**Akar masalah**: Beberapa interaksi klik pada task secara langsung memicu animasi stagger ulang atau `SetWindowPos` ulang:
- Klik task di bagian **"Fokus hari ini"** (`ProjectList.tsx:2898-2905` -> `handlePaletteSelectTask`, `App.tsx:2895-2901`) yang berada di kategori lain memanggil `handleSelectCategory` -> memicu `isStaggerActive = true` (semua kartu memutar `.bento-item-in` dari `opacity: 0`, `ProjectList.tsx:847-857, 3397`) dan `setPanelHeight` (`SetWindowPos`).
- Klik tombol **Star** pada kartu (`ProjectList.tsx:2040-2044`) mengubah `cache.starredTaskIds.length` -> memicu `setPanelHeight` (`App.tsx:3182`) -> `SetWindowPos` mengubah tinggi & posisi `y` jendela tanpa `SWP_NOCOPYBITS`.

**Bukti**:
- `src/components/ProjectList.tsx:847-857, 3268, 3397` (`activeCategory` memicu `isStaggerActive` -> `.bento-item-in`).
- `src/App.tsx:2895-2901` (`handlePaletteSelectTask` mengubah `activeCategory`).
- `src/App.tsx:3149-3183` (`cache?.starredTaskIds?.length` dan `layoutVersion` memicu `setPanelHeight`).

**Perbaikan konkret minimal**:
- Tambahkan `SWP_NOCOPYBITS` pada `set_window_rect_atomic` (seperti Hipotesis 1) untuk menghilangkan artefak geser saat `set_panel_height` mengubah `y` + `height`.
- Di `src/App.tsx:2895-2901` / `ProjectList.tsx:847-857`: opsional lewati stagger (`bento-item-in`) ketika perpindahan kategori dipicu oleh lompatan dari "Fokus hari ini" / Command Palette (agar kartu target langsung terlihat dan ter-highlight tanpa seluruh grid fade-in ulang).

---

### Hipotesis 4 (Rendah / Perlu Verifikasi — Kemungkinan Interaksi `SetWindowPos` Langsung dengan `wry` WebView2 Bounds)
**Akar masalah (belum pasti)**: Commit M1 (`apply_physical_rect`, `window_ctrl.rs:673-678`) mengganti `window.set_position` + `window.set_size` dengan `SetWindowPos` langsung dan langsung `return Ok(())`. Pada Tauri v2 (`tao`/`wry`), `WM_SIZE` dari `SetWindowPos` seharusnya memperbarui bounds WebView2, tetapi jika ada perbedaan antara path internal `window.set_size` (yang juga memperbarui state internal `tao`) dan `SetWindowPos` langsung pada jendela `resizable: false, transparent: true`, ukuran WebView2 dapat tertinggal atau memicu re-layout tambahan saat fokus/klik pertama.

**Bukti & ketidakpastian**:
- Bukti kode: `src-tauri/src/window_ctrl.rs:673-678` (early return tanpa `set_size`), `src-tauri/tauri.conf.json:19-24` (`resizable: false, transparent: true, decorations: false`).
- **Tidak pasti** tanpa memeriksa implementasi crate `tao`/`wry` yang terpasang atau menjalankan inspeksi runtime/log `WM_SIZE` dan `window.innerWidth`/`innerHeight`.

**Perbaikan konkret minimal (jika terbukti terjadi)**:
- Pertahankan `SetWindowPos` dengan `SWP_NOCOPYBITS`, lalu cek apakah `window.inner_size()` sesuai `rect`; hanya bila `wry` terbukti tidak memperbarui bounds WebView2, sinkronkan lewat API Tauri setelahnya.

---

## 3. Cara Memverifikasi Tanpa Menjalankan App

1. **Audit statis alur state & kelas CSS (Hipotesis 2)**:
   - Pastikan tidak ada path `closing -> open` (`cancelClosing`) yang memasang ulang kelas `.sidebar-morph-open` di `src/App.tsx:3735-3737`.
   - Tambahkan unit test Vitest di `src/lib/tauriApi.test.ts` (atau test helper `transitionMorphPhase`) yang memverifikasi state transisi `closed -> opening -> open -> closing -> open` tidak mengembalikan fase ke `"opening"` saat `cancelClosing`.
   - Verifikasi dependency `useEffect` `setPanelHeight` (`src/App.tsx:3175-3183`) tidak lagi menyertakan `morphPhase` sebagai pemicu ulang saat `closing -> open`.
2. **Audit statis urutan buka & flag Win32 (Hipotesis 1 & 4)**:
   - Periksa `src-tauri/src/window_ctrl.rs:2087-2109`: pastikan `SWP_NOCOPYBITS` ada dalam bitmask `SetWindowPos`.
   - Periksa `src/App.tsx:2818-2836` & `3565-3670`: pastikan notch disembunyikan (`opacity-0` + 1 frame `rAF`) sebelum `expandSidebar` dipanggil, dan selalu di-reset pada `onSidebarStateChanged` maupun `.catch` (agar notch tidak pernah macet tak terlihat bila IPC gagal).
3. **Verifikasi build & test (oleh agen eksekutor)**:
   - `npm test` (unit test state machine `transitionMorphPhase` & `ProjectList`), `npx tsc --noEmit`, dan `cargo test --manifest-path src-tauri/Cargo.toml` untuk memastikan tidak ada regresi tipe maupun logika Rust.
