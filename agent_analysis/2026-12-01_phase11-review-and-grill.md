# Fase 11 (v0.4.0) — Second Opinion & `/grill-me` Arrange Bento

> Sesi diskusi, 2026-12-01. Tidak ada kode, `DEVELOPMENT.md`, atau `PROGRESS.md` yang diubah.
> Basis: commit `c27c40c` (v0.3.0). Nomor baris merujuk ke kondisi file saat itu.
> Status keputusan `/grill-me`: **SELESAI** 2026-12-01 (lihat Bagian 4, tabel keputusan + implikasi). Bagian 1–3 ditulis sebelum grill; bila bertentangan, tabel keputusan yang berlaku (mis. `rowSpan` maks 2, `cardLayouts` per tab).

---

## 1. Metode Pengerjaan & Kode yang Harus Di-fix

### 1.1 Koreksi diagnosis 11.1 (penting)

#### Bug A — Panel menutup ~1,5s setelah klik notch
Rencana: `onMouseMove` di `<main>` + cek `:hover` setelah mount. **Fix itu kurang, karena ada akar masalah kedua.**

- `handleNotchClick` (`src/App.tsx:2250-2265`) memanggil `startMouseLeaveClose()` jika `!isSidebarHoveredRef.current` setelah `expandSidebar` resolve.
- Handler hover hanya ada di `<main>` (`src/App.tsx:3062-3072`). Wrapper luar punya `pr-[10px]` (`src/App.tsx:3050`), jadi **10px paling kanan window adalah gap, bukan `<main>`**.
- Notch lebarnya 22px di tepi kanan layar. Waktu panel *snap* terbuka, kursor yang diam di posisi klik notch punya peluang ±45% (10/22) jatuh **di gap**. Di situ `:hover` pada `<main>` bernilai `false` dan `mousemove` di `<main>` tidak pernah terpicu, sehingga timer 1,5s menutup panel dengan "benar" menurut kode, tapi salah menurut persepsi pengguna.
- Akar masalah pertama tetap berlaku: Chromium/WebView2 tidak mengirim `mouseenter` ke elemen yang baru di-mount di bawah kursor diam (dan resize window Win32 tidak memicu *hit-test* ulang) sampai kursor bergerak.

**Fix yang disarankan (paling kecil, menutup dua akar masalah):**
1. Jadikan zona hover = seluruh window: pindahkan `onMouseEnter`/`onMouseLeave` dari `<main>` ke `<div>` wrapper (`src/App.tsx:3048`). `mouseleave` wrapper baru terpicu saat kursor benar-benar keluar window. Klik gap tetap menutup panel lewat `onClick` wrapper yang sudah ada, jadi perilaku ini tidak berubah.
2. Tambah `onMouseMove` di wrapper yang sama: `if (!isSidebarHoveredRef.current) { isSidebarHoveredRef.current = true; cancelMouseLeaveClose(); cancelClosingMorph(); }`. Ini murah karena hanya menulis ref (bukan `setState`) dan menutup kasus mount-di-bawah-kursor.
3. Cek `:hover` setelah mount **tidak perlu** (tidak andal di WebView2 tanpa gerakan mouse). Kalau mau dipertahankan, cek di wrapper, bukan di `panelMainRef`.

Yang tidak berubah: `startPausableCollapse` dengan `cancelWhenActive=true` (`src/App.tsx:1695-1702`) tetap membatalkan timer begitu ref hover `true`.

#### Bug B — "Cek Update" dari tray tanpa feedback
Rencana: toast Windows saat panel tertutup. **Arahnya benar**, tapi ada empat lubang di kode aktual:

| # | Lokasi | Masalah |
|---|---|---|
| B1 | `src/App.tsx:2070-2083` | Feedback hanya `showToast` React, padahal panel tertutup ⇒ toast ini tidak pernah terlihat. Di jalur `error`, `next.message` dibuang (`"Gagal cek update"` saja). |
| B2 | `window_ctrl.rs:1011` `app.updater().map_err(...)?` | Error ini keluar **tanpa** `set_update_status`, jadi tidak ada event sama sekali, termasuk saat panel terbuka. |
| B3 | `window_ctrl.rs:989-998` (`UpdateOpGuard` sibuk) | Klik tray saat cek background berjalan langsung return status lama secara diam-diam. |
| B4 | `window_ctrl.rs:1276-1279` | Klik tray saat `available` langsung mengunduh tanpa feedback. Selesai unduh menjadi `ready`, tapi panel tertutup sehingga tidak ada yang melihat. |

**Fix yang disarankan:** keputusan toast di **Rust**, di cabang `TRAY_UPDATE_ID` (`window_ctrl.rs:1261`). Di dalam `spawn`, tunggu hasil `check_for_update_inner`/`download_update_inner`, lalu **jika panel tertutup** panggil helper kecil `show_update_toast(app, &payload_or_err)` dengan pola `show_wake_summary_toast` (`power_watch.rs:150-168`). Frontend tidak ikut campur, jadi tidak ada toast ganda saat panel terbuka.
- B2: ubah menjadi `match app.updater() { Err(e) => { set_update_status(error, msg) ; return Err } }`.
- B1 (panel terbuka): `showToast(\`Gagal cek update: ${shorten(next.message)}\`)`. Potong pesan ke ±80 karakter karena pesan error reqwest bisa panjang.
- B3: dari tray, kembalikan toast "Sedang memeriksa update…".
- **Jebakan:** `register_notification_action_handler` (`power_watch.rs:134-137`) memakai `performed.notification().is_none_or(|n| n.id() == WAKE_TOAST_ID)`. Di Windows, `notification()` kemungkinan besar `None` (lihat komentar shortcut di baris 130), jadi **klik toast update akan dianggap toast Wake**: panel terbuka, tab pindah ke `Semua`, timer Wake dibatalkan. Efeknya tidak berbahaya, tapi bisa membingungkan. Mitigasi paling sederhana: terima perilaku ini (klik toast = buka panel, wajar). Tulis di spesifikasi dan jangan coba membedakannya di handler.

#### Bug C — NSIS `installMode: "currentUser"`
- `tauri.conf.json` saat ini **tidak punya** `bundle.windows.nsis` sama sekali. Default Tauri v2 NSIS **sudah** `currentUser`, jadi menambahkannya eksplisit aman (dokumentasi/kunci), tapi **kemungkinan besar bukan penyebab** instalasi ke `C:\Program Files`.
- Kemungkinan penyebab sebenarnya: (1) instalasi v0.2.x lama dibuat per-machine (mis. dijalankan "Run as administrator"), dan installer NSIS membaca ulang direktori instalasi lama dari registry; atau (2) pengguna memilih path manual.
- `plugins.updater.windows.installMode: "passive"` adalah **mode UI**, tidak berhubungan dengan scope. Jangan dibingungkan dengan `bundle.windows.nsis.installMode`.
- **Langkah verifikasi sebelum menutup bug:** cek `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\*` vs `HKLM\...` untuk "See Task Reminder". Jika ada entri HKLM, minta pengguna uninstall manual satu kali. Fix config saja tidak memindahkan instalasi lama.

#### Bug D — Judul To-Do sempit (tombol `opacity-0` makan lebar)
Lokasi: `ProjectList.tsx:2726-2749` (`flex shrink-0` berisi `renderDragHandle`, `renderStarButton`, trash).
- Rencana *floating overlay* `absolute` sudah benar. Tiga hal yang terlewat:
  1. **Bintang aktif selalu terlihat** (`renderStarButton`, `ProjectList.tsx:1505+`, `isStarred` ⇒ tidak `opacity-0`). Overlay akan menutup ujung judul kartu berbintang. Solusi: bila `isStarred`, beri judul `pr-5`, atau tampilkan bintang aktif sebagai ikon kecil inline di depan judul dan sisanya overlay.
  2. **Grip = satu-satunya pemicu drag** (`handleDragPointerDown`, `ProjectList.tsx:1676`, `stopPropagation` + `setPointerCapture`). Overlay harus tetap `pointer-events-auto` dan menerima fokus keyboard (`group-focus-within:opacity-100` sudah ada, pertahankan).
  3. Latar overlay: gunakan warna/shade kartu yang sama (variabel shade 9.2) + `rounded-full`. Jangan pakai `box-shadow` (aturan nol-shadow).
- Kartu **Catatan** (`ProjectList.tsx:2492-2580`) punya pola yang sama. Putuskan apakah ikut diubah. Saran: **ya, dalam commit yang sama**, karena satu pola harus menghasilkan satu perilaku.

#### Bug E — Celah judul↔subtask & `truncate`
- Penyebab celah tepat: `justify-between gap-1.5` di kontainer To-Do (`ProjectList.tsx:2485`). Fix: hapus `justify-between`, beri `mt-auto` pada footer (`ProjectList.tsx:2755`).
- Garis pemisah ada di `renderSubtasks` (`ProjectList.tsx:1295`: `mt-1.5 ... pt-1.5`). **Fungsi ini dipakai bersama oleh kartu Catatan**, jadi mengubah spacing/`truncate` di sana (`ProjectList.tsx:1387`) ikut mengubah kartu Catatan. Lakukan dengan sadar: tambah parameter `compact` hanya jika memang perlu beda. Saran: **samakan saja untuk keduanya** agar tidak perlu parameter.
- `line-clamp-2` → `whitespace-normal break-words line-clamp-2`. Pastikan *single-click expand* tetap bisa menghapus clamp (`isExpanded` ⇒ tanpa `line-clamp`).

### 1.2 Koreksi 11.2 (state lokal)

Fondasinya sudah ada dan teruji, yaitu **pola `starred_task_ids`**. Tiru pola itu, jangan buat jalur baru.

| Kebutuhan | Pola yang ditiru | Lokasi |
|---|---|---|
| Field backward-compatible | `#[serde(default)] starred_task_ids` | `models.rs:115-116` |
| Remap `temp_id → real_id` | `remap_starred_task_id` dipanggil dari **satu** tempat | `google_api.rs:735-748` (`remap_task_id_across_cache`) |
| Prune | `prune_starred_task_ids` | **11 call site** (`google_api.rs:864, 981, 998, 1027, 1118, 1131, 1155, 1274, 1598, 1872`; `storage.rs:655, 749, 817`) |
| Command atomik | `set_starred_task_ids_in_dir` | `storage.rs:859-870`, `lib.rs:61` |

**Rekomendasi kunci:** buat satu fungsi `storage::prune_local_ui_state(cache: &mut AppCache)` yang memanggil prune starred + layout + order, lalu **ganti ke-11 call site** sekaligus. Kalau field baru ditambal satu per satu, hampir pasti ada satu jalur sync yang terlewat.

Saran penyederhanaan:
- **2 command cukup**, bukan 3: `set_card_layout(task_id, layout | null)` (null = reset satu kartu) dan `set_bento_layout_state({ cardLayouts?, allTabOrder? })` untuk order + reset massal (kirim `{}`/`[]`). `reset_bento_layout` = panggilan kedua dengan nilai kosong.
- **Jangan** buat `OfflineOp` baru. Layout murni lokal dan tidak pernah dikirim ke Google.
- **Prune layout hanya saat task hilang dari `cache.tasks`, bukan saat `completed`.** Alasannya: tombol "Kembalikan" dari tab Completed (dan uncomplete via sync luar) akan kehilangan ukuran kartu. Biaya simpannya kecil karena auto-delete 7 hari akan memprune-nya kemudian. `allTabOrder` boleh tetap memakai aturan yang sama (id selesai disembunyikan oleh filter, tidak perlu dibuang).
- Layout **hanya untuk task top-level** (`parent_id == None`). Clamp di Rust: `col_span ∈ {1,2}`, `row_span ∈ {1,2,3}`. Validasi di batas IPC.
- Helper murni frontend (`tauriApi.ts` + `tests/frontend-helpers.test.ts`): `clampCardLayout`, `mergeAllTabOrder(order, visibleIds, defaultSorted)`, `snapResize(startSpan, dx, dy, colWidth, rowUnit)`.

### 1.3 Urutan eksekusi yang disarankan

Pecah 11.1 menjadi beberapa commit kecil, karena modulnya berbeda (sesuai AGENTS.md invariant 4):
1. **11.1a** Hover zona window (`App.tsx` saja). Uji: klik notch, diamkan kursor di gap dan di panel, panel harus tetap terbuka.
2. **11.1b** Feedback update (`window_ctrl.rs` + 1 baris `App.tsx`). Uji: jalankan offline + panel tertutup ⇒ toast "Gagal cek update: …".
3. **11.1c** NSIS config + verifikasi registry (`tauri.conf.json`).
4. **11.1d** Kartu To-Do/Catatan: overlay + spacing + clamp (`ProjectList.tsx`).
5. **11.2** State + helper + test (Rust & TS, tanpa UI).
6. **11.3a** Render grid dari `cardLayouts` + menu klik kanan "Ukuran Kotak" (tanpa drag). Bagian ini sudah memberi 80% nilai fitur dengan risiko terkecil.
7. **11.3b** Mode Atur Layout + drag sudut resize.
8. **11.3c** Reorder bebas tab `Semua` + Undo. Ini paling berisiko, jadi dikerjakan terakhir.
9. Bump `0.4.0`.

### 1.4 Titik kode 11.3
- Kelas kartu: `ProjectList.tsx:2399-2400` (`hasNotes ? "col-span-2" : "col-span-1"`) diganti dengan `col-span-{n} row-span-{m}` dari `cardLayouts[task.id]` ?? default lama. Pakai kelas literal lengkap (`row-span-2`, `row-span-3`) supaya tidak terpotong oleh Tailwind purge.
- Grid: `ProjectList.tsx:2166` (`grid grid-cols-2 auto-rows-min ...`). Tambah `grid-flow-dense` (lihat G1) dan `auto-rows-[minmax(var(--row-unit),auto)]`.
- Tinggi panel: efek di `App.tsx:2561-2587` hanya bergantung pada `[morphPhase, panelOpenSeq, activeCategory, hasLoadedCache]`. **Tambahkan `layoutVersion`** (counter naik saat layout/order commit) ke deps. Pengukuran `max(offsetTop+offsetHeight)` sudah benar untuk grid dense.
- FLIP: kunci FLIP (`ProjectList.tsx:700-705`, `externalSyncSeq/activeCategory/panelOpenSeq`) **tidak** mencakup perubahan layout. Tambahkan `layoutVersion` jika ingin kartu "meluncur" saat resize/reorder di-commit.
- Drag existing: `handleDragPointerDown` (`ProjectList.tsx:1676`) + indikator `cardDropEdge` before/after (`ProjectList.tsx:2410-2430`) memakai garis horizontal atas/bawah, yang hanya bermakna di daftar 1 dimensi.

---

## 2. Area Sensitif (Jangan Disentuh / Wajib Dijaga)

| Area | Lokasi | Batasan untuk Fase 11 |
|---|---|---|
| Ergonomi fokus CAD (`SetWinEventHook`, restore `SetForegroundWindow`) | `window_ctrl.rs` | **Jangan disentuh** di 11.1–11.3. Tidak ada fix Fase 11 yang membutuhkannya. |
| Polling klik-luar 30ms (`GetAsyncKeyState`) | `window_ctrl.rs` | Jangan ubah. Risiko di 11.3: drag/resize yang dilepas **di luar** window bisa terbaca sebagai klik luar (lihat M5). |
| Notch klik `focus=false` | `expandSidebar(false, true)` di `App.tsx:2254` | Fix Bug A **tidak boleh** memanggil `focus()` atau mengambil fokus. Cukup set ref. |
| Tray `WndProc` non-blocking | `handle_tray_menu_event` (`window_ctrl.rs:1193+`) | Semua kerja update tetap di `tauri::async_runtime::spawn`. Toast ditampilkan **dari dalam task async**, bukan dari handler tray. |
| Offline FIFO + `sync_lock()` | `storage.rs`, `google_api.rs` | Layout/order **tidak** masuk antrean. Command layout hanya load→mutate→save cache. Jika command lain menulis cache sambil memegang `sync_lock()`, command layout juga harus memegang lock yang sama (cek cara `set_starred_task_ids` melakukannya dan ikuti persis), agar tidak terjadi *lost update* dengan sync. |
| Remap `temp_id` | `remap_task_id_across_cache` (`google_api.rs:735`) | Tambah remap layout/order **hanya di sini**. |
| Esc bertingkat | `App.tsx` handler pusat, `ProjectList.tsx:2416` | Mode Atur Layout = **Lapis 1** (sebelum blur Quick-Add). Jangan tambah listener `keydown` kedua. |
| Auto-close + draft memori | `shouldPauseAutoClose`, `hasActiveDraftOrTyping` (`App.tsx:1704-1728`) | Tambah satu flag `isArranging` ke `hasOpenMenu` (atau field baru). Jangan ubah `TYPING_GRACE_MS`/1,5s. |
| FLIP | `ProjectList.tsx:690-800` | Hanya tambah key. Jangan jalankan FLIP selama gesture resize masih aktif (lihat M3). |
| Swipe / drag / single-click expand / dblclick edit | `handleCardPointerDown/Move/Up` (`ProjectList.tsx:1103-1250`), `canSwipeCard` (`2355`) | Di mode normal **tidak boleh berubah**. Mode Atur Layout cukup mematikannya lewat kondisi `canSwipeCard && !isArranging`, `canExpandSubtasks && !isArranging`, dan guard dblclick. |
| Kontras & shade | 9.2 helper + test kontras | Badge ukuran/handle sudut memakai `#1e1f22` di atas shade kartu. Test kontras yang ada tetap harus hijau. |

---

## 3. Mitigasi Bug yang Mungkin Terjadi

**M1 — Konflik gesture (resize sudut vs drag vs swipe vs click expand vs seleksi teks).**
Aturan paling sederhana: **mode-based, bukan gesture-based.**
- Mode normal: perilaku v0.3.0 dipertahankan 100%, ditambah **tidak ada** handle resize. Ukuran hanya diubah lewat klik kanan "Ukuran Kotak".
- Mode Atur Layout: swipe, expand, dblclick-edit, checkbox, dan seleksi teks (`select-none` di grid) mati. Pointerdown di handle sudut (`stopPropagation` + `setPointerCapture`, pola `handleDragPointerDown`) = resize. Pointerdown di bagian lain kartu = drag reorder (pakai ulang `dragGestureRef` dengan ambang gerak >4px).
- Dengan aturan ini, empat gesture tidak pernah bersaing di satu mode.

**M2 — `grid-flow-dense` ⇒ urutan visual ≠ urutan DOM.**
Dense mengisi lubang dengan menarik kartu 1×1 berikutnya ke atas. Akibatnya: (a) indikator "before/after" berupa garis bisa menunjuk posisi yang tidak terjadi setelah drop; (b) setelah resize, kartu lain "loncat"; (c) urutan Tab/screen-reader berbeda dari visual.
Mitigasi: saat drag reorder di mode Atur, **lakukan reorder langsung pada array sementara** (preview live, kartu lain bergeser) dan jangan menggambar garis indikator. Yang dilihat pengguna = hasil akhirnya. Commit ke `allTabOrder` saat pointerup. Lihat G1 untuk opsi tanpa dense.

**M3 — FLIP vs resize.**
Jangan picu FLIP di setiap `pointermove` resize. Selama gesture berjalan, ubah span **sementara** di state lokal ProjectList (tanpa IPC, tanpa FLIP). Saat pointerup: kirim satu IPC `set_card_layout`, naikkan `layoutVersion`, lalu FLIP + `set_panel_height` sekali.

**M4 — `set_panel_height` saat resize.**
Jika panel diperpendek di tengah gesture, kursor bisa keluar window ⇒ `mouseleave` ⇒ timer auto-close berjalan. Mitigasi: (1) tinggi panel hanya dihitung ulang saat commit (M3); (2) `isArranging` menjeda auto-close; (3) `setPointerCapture` mempertahankan event pointer walau kursor keluar elemen.

**M5 — Polling klik-luar Rust saat drag dilepas di luar window.**
Polling 30ms bisa menganggap pelepasan/klik di luar = tutup. Saat drag dari dalam ke luar window, tombol ditekan di dalam, jadi seharusnya aman jika poll hanya bereaksi pada transisi *down* di luar. **Verifikasi manual** di 11.3b: drag sudut cepat ke kiri melewati tepi panel, lalu lepas di atas CAD. Jika panel tertutup, opsi termurah: saat Mode Atur aktif, panggil `setPinned(true)` secara internal tanpa mengubah ikon Pin (butuh flag terpisah). Atau lebih murah lagi: clamp delta resize sehingga kursor tidak perlu keluar panel.

**M6 — Mode Atur vs Pin vs bintang vs auto-close.**
- Masuk Mode Atur: jeda auto-close (M4), tutup context menu/popover, batalkan inline edit **hanya jika draft kosong**. Jika ada draft, tolak masuk mode dengan toast "Selesaikan edit dulu" agar draft tidak hilang.
- Pin tidak berubah. Keluar Mode Atur: kembalikan timer mouse-leave hanya bila kursor di luar.
- Tombol bintang/grip/trash disembunyikan di Mode Atur (mengurangi target salah klik di 368px).
- Panel ditutup (hotkey/tray) saat Mode Atur aktif ⇒ keluar mode otomatis (reset via `panelOpenSeq`, pola yang sudah ada di `ProjectList.tsx:530`).

**M7 — `temp_id` & task baru di `allTabOrder`.**
- Task baru (online maupun offline) **tidak** ditulis ke `allTabOrder` saat dibuat. `mergeAllTabOrder` menempatkan id yang tidak dikenal di **atas** (konsisten dengan highlight `recentAddedTaskId`), lalu id yang dikenal sesuai urutan tersimpan, dan id usang diabaikan.
- Remap terjadi di `remap_task_id_across_cache`. Jika `temp_id` dan `real_id` sama-sama ada di order (balapan sync), buang duplikat dan pertahankan posisi pertama. Tiru dedup `remap_starred_task_id`.
- Test: (a) remap mempertahankan posisi; (b) task baru masuk di atas; (c) task terhapus diabaikan; (d) order kosong = urutan default (perilaku v0.3.0).

**M8 — Reorder lintas kategori di `Semua` tidak boleh memanggil `move_task`.**
Handler drop saat ini memanggil Google `move` (10.6). Tambah cabang eksplisit `activeCategory === "all"` ⇒ hanya `allTabOrder` (+ Undo). Drop ke **tile kategori** tetap memakai `move_task`. Test helper: drop di `all` tidak menghasilkan `MoveTask` op.

**M9 — Tinggi baris "melar" mengganggu tetangga.**
Dengan `grid-auto-rows: minmax(U, auto)`, satu kartu yang panjang ikut meninggikan seluruh baris track, sehingga kartu 1×1 di sebelahnya ikut tinggi (ruang kosong). Ini perilaku CSS Grid yang wajar. Terima saja; tidak perlu solusi masonry JS.

**M10 — `Ctrl+K` bentrok.** `Ctrl+K` sudah membuka Command Palette (10.2). Bacaan yang benar dari rencana: aksi **di dalam** palette (`>Atur Layout`), bukan pintasan baru. Tulis eksplisit di `DEVELOPMENT.md`.

---

## 4. `/grill-me` — UI Arrange Bento (panel 368px)

Lebar konten ±348px ⇒ kolom ±171px. Kartu 1×1 sudah sempit, sehingga semua keputusan di bawah berangkat dari batasan itu.

**G1. Pakai `grid-flow-dense` atau tidak?**
- (a) Dense: tanpa lubang, tapi urutan visual ≠ urutan simpan dan kartu bisa "loncat" setelah resize.
- (b) Tanpa dense: urutan selalu jujur, tapi lubang muncul bila 2×N berada setelah 1×N ganjil.
- (c) Dense hanya di mode normal, tanpa dense di Mode Atur.
- **Rekomendasi: (a)** dengan preview live (M2). Di panel sempit, lubang terasa lebih buruk daripada sedikit perubahan urutan.

**G2. Apakah drag sudut perlu ada di v0.4.0?**
- (a) Ya, di Mode Atur saja.
- (b) Tidak: cukup klik kanan "Ukuran Kotak" + chip ukuran di Mode Atur.
- (c) Ya, di mode normal juga.
- **Rekomendasi: (b) untuk 11.3a, (a) sebagai 11.3b opsional.** Pilihannya hanya 6 ukuran, jadi preset 1 klik lebih cepat daripada menarik target sudut 10px. Opsi (c) ditolak karena bertabrakan dengan swipe.

**G3. Apakah `rowSpan: 3` perlu?**
- (a) Ya, `1×3`/`2×3`.
- (b) Maks `rowSpan 2`.
- **Rekomendasi: (b).** Panel maksimal 80% work-area. Kartu 3 baris + konten melar akan memenuhi satu layar penuh, padahal kartu sudah melar mengikuti konten. Dua ukuran tinggi cukup sebagai "minimal tinggi".

**G4. Berapa unit tinggi baris (`--row-unit`)?**
- (a) 56px (≈ tinggi To-Do 1 baris sekarang).
- (b) 72px.
- (c) Dihitung otomatis dari kartu terkecil.
- **Rekomendasi: (a).** Dengan begitu `1×1` tidak berubah dari v0.3.0 (nol regresi visual bagi yang tidak memakai fitur).

**G5. Apa default ukuran kartu tanpa entri `cardLayouts`?**
- (a) Tetap aturan lama: Catatan `2×1`, To-Do `1×1`.
- (b) Semua `1×1`.
- **Rekomendasi: (a).** Tanpa migrasi, dan cache lama tetap tampil identik.

**G6. Ukuran berlaku per-task di semua tab, atau per-tab?**
- (a) Per task, sama di `Semua` dan tab kategori.
- (b) Per (tab, task).
- **Rekomendasi: (a).** Model datanya satu map, dan pengguna mengenali kartu dari bentuknya.

**G7. Bagaimana masuk Mode Atur Layout?**
- (a) Ikon grid di header (`StatusBar`) + `>Atur Layout` di palette.
- (b) Long-press kartu.
- (c) Hanya palette.
- **Rekomendasi: (a)**, tapi taruh ikon di **header kanan** sebagai tombol ke-4? Header kanan sudah berisi Refresh/Pin/Tutup (36px × 3), sehingga ruang 368px makin padat. Alternatif: masukkan ke **menu klik kanan kartu** ("Atur layout…") + palette, tanpa ikon header. **Keputusan dibutuhkan.**

**G8. Apa feedback visual Mode Atur?**
- (a) Kartu sedikit bergoyang (wiggle ala iOS).
- (b) Outline putus-putus + chip ukuran di sudut + banner "Mode Atur · Esc selesai · Reset".
- (c) Hanya banner.
- **Rekomendasi: (b).** Opsi (a) melanggar "animasi hemat GPU di sebelah CAD" dan reduced-motion.

**G9. Bagaimana Undo reorder?**
- (a) Toast Undo 4s untuk setiap drop.
- (b) Satu Undo untuk seluruh sesi Mode Atur ("Kembalikan layout sebelum diatur") saat keluar mode.
- **Rekomendasi: (b).** Lebih sedikit toast, dan satu snapshot sebelum masuk mode sudah cukup. Toast 4s per drop akan menumpuk dan menahan auto-close (`hasPendingUndo`).

**G10. Bisakah reorder bebas dilakukan di luar tab `Semua` atau di luar Mode Atur?**
- (a) Grip existing (10.6) tetap reorder Google di tab kategori; di `Semua`, grip menyimpan `allTabOrder`.
- (b) Di `Semua`, reorder **hanya** lewat Mode Atur; grip di `Semua` disembunyikan.
- **Rekomendasi: (b).** Menghindari dua makna untuk grip yang sama di dua tab (sekarang di `Semua` grip memanggil Google `move`, dan itu akan berubah diam-diam).

**G11. Bagaimana mode Atur menangani task `Completed` dan subtask?**
- **Rekomendasi:** Mode Atur dinonaktifkan di tab `Completed`. Subtask tidak punya layout sendiri.

**G12. Seperti apa "Reset layout"?**
- (a) Reset semua (ukuran + urutan).
- (b) Dua tombol terpisah.
- **Rekomendasi: (a)** + Undo 4s (satu toast, aman karena hanya satu kali).

### Tabel Keputusan (hasil sesi `/grill-me`, 2026-12-01)

| ID | Keputusan | Sesuai rekomendasi? |
|---|---|---|
| G1 | `grid-flow-dense` + preview reorder live (tanpa garis before/after di grid) | Ya |
| G2 | 11.3a = preset (klik kanan "Ukuran Kotak" + chip di Mode Atur); drag sudut = 11.3b opsional | Ya |
| G3 | `rowSpan` maks **2** ⇒ ukuran: `1×1`, `2×1`, `1×2`, `2×2` | Ya |
| G4 | `--row-unit` **otomatis** | **Tidak** (rekomendasi 56px) |
| G5 | Default tanpa entri = aturan lama (Catatan `2×1`, To-Do `1×1`) | Ya |
| G6 | Ukuran **per tab**; pindah kategori ⇒ entri ukuran ikut ke kunci kategori baru | **Tidak** (rekomendasi per task) |
| G7 | Masuk Mode Atur via klik kanan kartu "Atur layout…" + `>Atur Layout` di palette; **tanpa ikon header** | Ya |
| G8 | Kartu **bergoyang** (rotate ±0,6°, CSS `transform` saja); fallback outline putus-putus diam saat Mode Fokus / `prefers-reduced-motion` | **Tidak** (rekomendasi outline + chip) |
| G9 | Satu Undo per sesi Mode Atur (snapshot saat masuk, toast saat keluar) | Ya |
| G10 | Grip di tab `Semua` menyimpan urutan lokal (`allTabOrder`), bukan Google `move` | **Tidak** (rekomendasi hanya via Mode Atur) |
| G11 | Mode Atur mati di `Completed`; subtask tanpa layout | Ya |
| G12 | Satu tombol Reset (ukuran + urutan tab aktif) + Undo 4s | Ya |

### Implikasi keputusan yang menyimpang dari rekomendasi

**G4 — row unit otomatis.** Risiko utamanya *feedback loop*: kartu `rowSpan 2` diberi `min-height` dari unit, lalu unit diukur dari kartu. Cara aman:
- Ukur hanya kartu `1×1`/`2×1` (yang **tidak** diberi `min-height`), ambil tinggi terkecil, clamp **48–80px**, lalu tulis ke `--row-unit` di elemen grid.
- Hitung ulang hanya saat `panelOpenSeq`, ganti tab, atau `layoutVersion` naik (bukan `ResizeObserver` per frame). Ini satu `requestAnimationFrame` di efek yang sama dengan pengukuran tinggi panel (`App.tsx:2561`) atau di ProjectList.
- Jika tidak ada kartu `x×1`, fallback 56px. Tambah unit test helper `computeRowUnit(heights)`.

**G6 — per tab.** Model data berubah dari rencana 11.2:
- Rust: `card_layouts: HashMap<String /*tabKey: "all" | projectId*/, HashMap<String /*taskId*/, CardLayout>>`, `#[serde(default)]`.
- Remap `temp_id`: iterasi semua map dalam di `remap_task_id_across_cache` (`google_api.rs:735`).
- Prune: buang task yang hilang dari `cache.tasks` di semua map; buang **kunci tab** saat proyek dihapus (`storage.rs:804-817`, jalur yang sama dengan hapus proyek).
- Pindah kategori (10.6 `move_task` dengan `destinationTasklist`, juga jalur offline `OfflineOp::MoveTask`): pindahkan entri `[oldProjectId][taskId]` → `[newProjectId][taskId]`. Lakukan di **Rust** saat mutasi lokal `move_task` diterapkan, bukan di frontend, agar jalur offline dan sinkronisasi luar konsisten. Perpindahan dari luar (task pindah list di Google web) memunculkan id baru di list lain; ukuran kembali default (terima).
- Command: `set_card_layout(tabKey, taskId, layout | null)`. Reset (G12) = hapus `card_layouts[tabKey]` + (bila `tabKey == "all"`) kosongkan `allTabOrder`.
- Tes tambahan: pindah kategori memindahkan entri; hapus proyek membuang kunci; remap di semua map.

**G8 — goyangan.** Wajib:
- `@keyframes` hanya `transform: rotate()`, durasi ≤300ms per siklus (aturan Fase 10), `animation-delay` acak berbasis hash `task.id` agar tidak serempak.
- Mati saat Mode Fokus / `prefers-reduced-motion` ⇒ outline putus-putus diam.
- **Hentikan goyangan pada kartu yang sedang di-drag**, dan jangan jalankan FLIP saat kartu sedang bergoyang. FLIP memakai `transform` inline di elemen yang sama, jadi goyangan harus ditaruh di elemen **anak** (lapisan konten), bukan di elemen yang diukur FLIP (`getBoundingClientRect` di `ProjectList.tsx:731`). Kalau tidak, rect terukur miring dan FLIP melompat.
- Hit-test drag/drop memakai rect elemen luar (tidak berputar), jadi aman.

**G10 — grip di `Semua` = urutan lokal.**
- Ini mengubah perilaku 10.6: grip di `Semua` sekarang memanggil Google `move`. Cabang eksplisit `activeCategory === "all"` ⇒ `set_all_tab_order` saja (M8 tetap berlaku). Di tab kategori grip tetap Google `move`. Drop ke tile kategori tetap memindahkan kategori.
- Drop via grip **di luar** Mode Atur tidak punya Undo sesi (G9), jadi pakai toast Undo 4s seperti rencana awal (satu toast per drop, mengembalikan array order sebelumnya).
- Grip di `Semua` memakai indikator before/after lama, padahal grid dense membuatnya ambigu (M2). Saran: grip di `Semua` juga memakai preview live yang sama dengan Mode Atur, agar ada satu logika reorder.
- Perlu catatan di `DEVELOPMENT.md`: "urutan di `Semua` adalah lokal, tidak disinkronkan ke Google".
