# Spesifikasi & Peta Jalan Proyek: Windows Edge-Docked Task Sidebar

> **Status Terkini:** Fase 1–11 selesai, versi saat ini `v0.5.0`. Fase 12 (subtask & keterangan) dan Fase 13 (relayout, tema, animasi) selesai — lihat [`PROGRESS.md`](PROGRESS.md) untuk daftar centang detail & catatan langkah manual opsional.
>
> **Keputusan 2026-12-20:** UI pindah dari Tauri/WebView2 ke native Direct2D (lihat Fase 15). Bagian 1–4 masih menggambarkan app Tauri dan tetap menjadi acuan perilaku yang harus ditiru.

## 1. Ringkasan Konsep & Arsitektur
* **Tujuan Utama:** Aplikasi pendamping di Windows yang tersembunyi di tepi layar (*edge-docked sidebar*) untuk mengatasi kebiasaan lupa tugas harian tanpa memakan ruang layar kerja.
* **Target Performa:** Konsumsi RAM ~25–40 MB (aman dijalankan bersamaan dengan software CAD/3D berat).
* **Single Source of Truth:** Google Tasks & Google Calendar (1 akun Google) yang dapat diisi lewat 3 jalur:
  1. **Quick-Add manual** langsung dari dock/sidebar (khusus Google Tasks).
  2. **AI Agent (Claude Code / Antigravity + MCP):** perencanaan mingguan, pemilahan prioritas, dan penjadwalan massal via *Google Calendar & Tasks MCP Server* (nol biaya API AI tambahan).
  3. **Langsung di Google Tasks & Calendar** (HP / browser).
* **Cache Lokal & Offline:** Menggunakan 1 file `cache.json` lokal + *offline write queue* agar startup instan dan tetap bisa dipakai mencentang/menambah tugas saat internet mati.

---

## 2. Spesifikasi Final (Hasil Diskusi & `/grill-me`)

### A. Perilaku Window Windows (Win32 + Tauri v2)
* **Tampilan Jendela:** *frameless*, transparan, *always-on-top*, tersembunyi dari Taskbar, dan dilindungi **single-instance lock** (`tauri-plugin-single-instance`) agar tidak pernah terbuka 2 kali.
* **Gaya Visual Dark Bento (Borderless & Shadowless):** Panel mengambang gelap solid/hampir-solid (`#16171a`, `rounded-[24px]`) dengan kartu-kartu Bento warna *pastel muted* berteks gelap kontras tinggi (`#1e1f22`) serta **jarak antar-kotak rapat** (`gap: 6px`) agar ruang vertikal tidak terbuang. Tanpa DWM Acrylic maupun *drop-shadow* berat agar nol beban GPU di sebelah software CAD/3D.
* **Mekanisme Buka/Tutup (Resize Fisik + Hybrid CSS Liquid Morph):**
  * Menggunakan **resize fisik `22px ↔ 378px`** (`368px` drawer + `10px` jarak mengambang dari tepi kanan layar) agar tidak pernah mengunci klik di area kerja CAD/3D.
  * **Hybrid Snap + CSS Liquid Morph:** Saat buka, jendela transparan Win32 langsung *snap* ke ukuran penuh lalu panel UI di dalamnya mengembang halus (*cubic-bezier* GPU) dari tepi kanan; saat tutup, animasi CSS menyusut dulu (~240ms) baru jendela Win32 menciut.
* **Notch & Trigger:**
  * Saat tertutup: **notch pill ramping hitam (`#16171a`) berukuran badan `22×116px`** (jendela Win32 `22×144px` untuk memberi ruang **ujung *concave fillet* `14px` atas & bawah** agar menyatu mulus ke tepi kanan monitor utama tanpa terpotong), menampilkan **ikon solid** + **angka jumlah task aktif** (`04`, hilang jika 0). Saat sidebar terbuka, **notch disembunyikan**.
  * **Badge Urgensi & Titik Perubahan (F7):** warna angka mengikuti urgensi (**merah** = ada terlewat, **kuning** = ada due hari ini, **netral** `#ecece8` = lainnya). Tambah **titik kecil berdenyut** di sudut angka saat sync membawa task baru atau perubahan `title`/`notes`/`due`/`completed` dari luar (deteksi selisih snapshot sebelum/sesudah sync; perubahan dari app sendiri & penghapusan dari luar tidak memicu). Titik hilang saat panel dibuka (termasuk Peek) dan kartu yang berubah disorot singkat (`recentAddedTaskId`); titik tampil diam saat `prefers-reduced-motion` atau **Mode Fokus**.
  * **Posisi Notch Vertikal Bebas & Tinggi Panel Adaptif (F8):** notch dapat digeser bebas vertikal dengan **tahan klik kiri ±400ms** (membatalkan hover-timer, tampilkan grip → drag; hover-peek & Mode Fokus diabaikan selama drag), dibatasi **15% dari atas & bawah work-area**, disimpan sebagai rasio `0–1` di `cache.json` saat mouse dilepas (menu tray: *Reset posisi notch*). Saat panel terbuka, posisi vertikal **mengikuti pusat notch (`notchYRatio`) dengan *clamp* di dalam work-area** dan **tinggi adaptif mengikuti isi** (`min 320px`, `maks 80%` work-area, scroll internal di atasnya), dihitung ulang saat buka panel & ganti tab (frontend ukur konten → `set_panel_height` via `tauriApi.ts`, Rust menegakkan batas).
  * Saat terbuka (hover 300ms tanpa curi fokus, klik notch, atau `Alt+Shift+T`): drawer melebar ke **`368px`** dengan **gap mengambang `10px`** dari tepi kanan layar.
  * Otomatis hitung ulang posisi saat monitor/resolusi/*DPI scaling* berubah.
* **Aturan Prioritas 4 Mode Buka/Tutup (Intip Tanpa Klik, Auto-Close & Pin):**
  1. **Hover notch (Peek):** membuka sidebar **tanpa mencuri fokus** (`focus_on_open = false`) sehingga bisa langsung melirik task tanpa mengklik apa pun; otomatis menutup lagi **~1.5 detik** setelah kursor keluar dari sidebar (dijeda saat mengetik `< 1.5s` / ada *draft*).
  2. **Klik di dalam sidebar / Hotkey `Alt + Shift + T`:** mengambil fokus normal; menutup saat klik di luar (*blur*), mouse keluar 1.5 detik (kecuali mengetik / ada *draft*), atau hotkey ditekan lagi.
  3. **Auto-Popup Wake/Unlock:** otomatis muncul **15 detik** setiap kali layar menyala dari *sleep* atau Windows di-*unlock* (`WM_POWERBROADCAST` / `SessionSwitch`). Timer dijeda selama kursor berada di atas sidebar atau pengguna sedang mengetik / ada *draft*.
  4. **Mode Pin Aktif:** mengabaikan semua auto-close (*mouse leave*, *blur*, klik luar, `Esc` panel, dan timer wake) sampai Pin dimatikan / klik Tutup / `Alt + Shift + T`.
* **Ergonomi "Kembali Fokus Kerja" (CAD/3D) & Draft Memori (F1):**
  * **Pelacakan & Pemulihan Fokus CAD:** gunakan `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)` di `window_ctrl.rs` (bukan input hook, tanpa polling; abaikan window shell/taskbar) untuk selalu mencatat HWND asing terakhir. Saat panel menutup lewat `Esc`, Tutup, `Alt+Shift+T`, klik gap, atau auto-close, panggil `SetForegroundWindow(prev)` **hanya jika** foreground masih milik sidebar dan `IsWindow(prev)`, setelah `is_open = false` (jalur *blur* tidak me-restore; tidak memakai `SW_HIDE -> SW_SHOWNOACTIVATE`).
  * **Klik di Luar Panel Saat Unfocused + Gap 10px:** saat `is_open && !is_pinned`, `window_ctrl.rs` menjalankan polling Win32 ringan **30ms** (`GetAsyncKeyState` + `GetCursorPos` tanpa mengandalkan bit LSB; 0% CPU saat tertutup/di-Pin, tanpa `WH_MOUSE_LL`). Kecualikan area taskbar/tray (atau tunda debounce sampai tombol mouse dilepas agar klik tray tidak memantul), cegah `contextmenu` bawaan WebView2 / cek pemilik window di bawah kursor untuk popup IME. Klik di area gap transparan `10px` di `App.tsx` juga menutup panel dan me-restore fokus (catatan: klik di gap 10px tetap mengenai window sidebar; jika CAD berjalan *as Administrator*, UIPI dapat membatasi `GetAsyncKeyState` — jangan jalankan sidebar sebagai Admin).
  * **Draft di Memori & Anti Fokus Tersangkut (F1):** angkat state teks **Quick-Add** dan **inline edit** (`taskId` + teks) ke `App.tsx` (hanya memori, bukan input subtask; jika task inline edit hilang setelah sync → buang draft + toast). Auto-close hanya ditahan jika ketikan terakhir `< 1.5s` (`TYPING_GRACE_MS`) **atau** draft non-kosong (fokus di input kosong tidak lagi menahan auto-close).
  * **Tombol `Escape` Bertingkat:** gunakan satu handler pusat (atau fase *capture* + `stopPropagation`, abaikan `isComposing` & `repeat`): Lapis 1 tutup menu/popover/inline-subtask/inline-edit → Lapis 2 blur Quick-Add → Lapis 3 tutup panel (kecuali di-Pin).
* **Mode Fokus (F9):** dapat diaktifkan manual dari tray (*1 jam* / *Sampai dimatikan*) dan **otomatis aktif saat fullscreen/presentasi** (`SHQueryUserNotificationState`), disimpan sebagai `AtomicBool` di `WindowCtrlState`. Saat aktif: hover-peek & popup Wake mati, notch redup, titik perubahan diam; hotkey & klik notch tetap berfungsi.
* **Quick Capture + Clipboard (F2 + F3):** hotkey global **`Alt + Shift + N`** (gagal register tidak menghentikan startup) membuka bar 1 baris lebar **`368px`** sejajar Y notch (digeser masuk work-area bila perlu), default mode **To-Do** ke `lastUsedProjectId`. Membaca clipboard **hanya saat hotkey ditekan** dan prefill jika teks ≤ **500 karakter** (langsung terseleksi). `Enter` kirim, `Esc` batal — keduanya me-restore fokus ke aplikasi sebelumnya.
* **System Tray Icon:** *Buka/Tutup Sidebar*, *Mode Fokus (1 jam / Sampai dimatikan)*, *Reset posisi notch*, *Sync Sekarang*, *Login Ulang Google*, dan *Quit*.

### B. Tampilan UI, Dark Bento Grid, Notes/To-Do & Completed Cleanup
* **Header Bento Ringkas & Ikon Solid Lingkaran:**
  * Baris atas memakai grid Bento 2 modul tanpa judul aplikasi (ukuran diperkecil agar hemat ruang): **kiri** (tanggal hari ini + indikator status sinkron/offline ringkas); **kanan** berisi **3 tombol ikon solid berbingkai lingkaran (`rounded-full`)** (`Refresh`, `Pin`, `Tutup`) lengkap dengan tooltip.
  * Slot banner ringkas di bawah header untuk **Wake 15s** (hitung mundur + tombol `Tahan`) dan **Sesi Google habis · Login ulang** (token OAuth 7 hari).
  * **Tanpa panel Calendar** di dalam sidebar agar fokus penuh pada Catatan & To-Do.
* **Baris Kategori Dinamis + Tab `Completed` Pipih:**
  * Menampilkan tile **`Semua`** diikuti setiap **Google Task List** secara dinamis, **teks saja tanpa ikon**; **semua kotak kategori diberi warna** *muted pastel* masing-masing (persisten di `projectColors` pada `cache.json`, dapat diubah lewat klik kanan kotak kategori).
  * Jika jumlah Google Task Lists **> 3**, baris kategori mendukung **scroll horizontal nyaman** (`overflow-x-auto` + konversi *mouse wheel* vertikal `onWheel` ke `scrollLeft += deltaY`), sedangkan **tombol pipih `Completed Task` (ikon centang saja) tetap di luar area scroll / menempel di ujung kanan**.
* **Feed Bento Grid 2 Kolom (Checklist Catatan, Subtask, Inline Edit, Snooze & Auto-Link):**
  * **100% Google Tasks** sebagai *single source of truth*, dengan **warna setiap kartu mengikuti warna kategori/project-nya** agar langsung terbaca di tab `Semua`:
    * **Kartu Catatan (`Note`, `col-span-2`):** item dengan `notes` **dan tanpa `dueDate`** (aturan klasifikasi diubah di Fase 12, lihat 12.0). Memiliki **tombol checklist** di kiri atas, label kategori, judul, isi catatan dengan **Auto-Link URL** (`https://`/`http://`, strip tanda baca ujung, buka di browser default via `tauri-plugin-opener` melalui `tauriApi.ts`) serta **Path File Link (F6)** (`X:\...` dan `\\server\...`, path berspasi hanya jika dikutip; aksi **hanya *reveal* di Explorer** lewat `revealItemInDir`, tidak pernah membuka/menjalankan file), **subtasks interaktif** (lingkaran = toggle selesai, teks judul = double-click edit, tombol `×` hapus satuan saat hover/focus), serta tombol lingkaran solid `Copy` dan `Trash` saat hover/focus.
    * **Kartu To-Do (`Task`, `col-span-1`):** item tanpa `notes`, **atau dengan `notes` tetapi punya `dueDate`** (keterangan tampil 2 baris, bisa di-expand; Fase 12). Memiliki checklist + judul + **subtasks interaktif** + badge tanggal ringkas (`Hari ini`/`Terlewat`) + label kategori, serta tombol `Trash` saat hover/focus.
  * **Right-Click Context Menu, Snooze (F4), Inline Subtask & Inline Edit Cepat:**
    * Klik kanan pada kartu membuka menu aksi cepat (*Tandai Selesai / Kembalikan*, *Edit*, **Snooze**: *Hari ini* / *Besok* / *Senin depan* / *Tanpa tanggal* khusus kartu Catatan & To-Do bukan subtask via `update_task.due`, *Tambah Subtask*, *Salin Teks*, *Hapus*).
    * **Inline Edit Cepat:** *double-click* pada kartu Catatan, To-Do, atau judul Subtask (handler `dblclick` mengabaikan target `a, button, input, textarea`) atau klik kanan → *Edit* membuka editor inline. Catatan **dan To-Do top-level (Fase 12)** memakai **1 `<textarea>` menyatu** (baris 1 = judul, sisanya = `notes` — **jangan** pakai `parseNoteQuickAdd`), `Enter` simpan, `Shift+Enter` baris baru, *blur* simpan jika berubah, hanya `Esc` yang membuang. Semantik `notes`: `None` = jangan sentuh, `""` = hapus (Note → To-Do); jangan kirim `status`; tunda sync selama editor terbuka; 404 saat edit online → hapus lokal + beri tahu. Batas input `maxLength`: judul **1024**, notes **8192**.
    * **Inline Subtask:** klik *Tambah Subtask* memunculkan input inline tipis (*auto-focus*, `Enter` simpan & kosongkan untuk tambah beruntun, `Esc`/klik luar tutup).
  * **Auto-Delete 7 Hari & Manual Delete:** item di tab `Completed Task` otomatis dihapus permanen dari Google Tasks hanya jika memiliki timestamp `completed` valid > **7 hari** dan sedang online/terautentikasi; juga bisa dihapus manual kapan saja (+ banner **Undo 3 detik** untuk penghapusan item aktif).
  * **Complete dengan Overlay Ikon Undo 3 Detik di Kartu:** saat Catatan atau To-Do dicentang selesai di daftar aktif, kartu **tidak langsung hilang** — seluruh kartu diblok overlay gelap dengan **ikon Undo besar (tanpa teks, berwarna sesuai warna kartu)** selama **3 detik** (klik di mana saja pada kartu tersebut untuk membatalkan) sebelum dipindahkan ke `Completed Task` dan dikirim ke Google Tasks.
  * **Quick-Add Multi-Mode (`Catatan` / `To-Do`) + Multi-Baris, Token Tanggal (F5) & Target Project:**
    * Saat berada di tab kategori spesifik, otomatis masuk ke kategori tersebut; saat berada di tab `Semua`/`Completed`, tampil **pill target project berwarna** (klik untuk mengganti list tujuan, default ke list terakhir dipakai / `@default`).
    * **Mode To-Do + Token Tanggal (F5):** 1 baris = To-Do biasa (*due date* hari ini); jika multi-baris (`Shift + Enter`), baris 1 = judul dan baris ke-2 dst jadi **keterangan** (`notes`); hanya baris berawalan `"- "` / `"* "` yang dibuat sebagai **subtasks** (sejak v0.6.2, hanya app native). Token tanggal dikenali di **akhir baris pertama** (`hari ini`, `besok`, `lusa`, `+N`, `senin`–`minggu`, `tgl N`) dan menampilkan **pill tanggal** sebelum dikirim (klik pill untuk membatalkan token; parser murni di `tauriApi.ts` + unit test).
    * **Mode Catatan:** `Enter` kirim, `Shift + Enter` buat baris baru (baris 1 = `title`, sisanya = `notes`; jika 1 baris: 4–5 kata pertama = `title` dan seluruh teks = `notes`, tanpa *due date*). Batas `maxLength` judul 1024 / notes 8192.
  * **Backend Google Tasks (`google_api.rs` & Offline Queue):** dukung `parent` & `notes` pada `create_task`, `PATCH` `update_task` dengan field opsional `{ title?, notes?, due? }` (memegang `sync_lock()`), `showCompleted=true` + timestamp `completed` pada sync, serta auto-delete aman untuk item selesai > 7 hari.
  * **Animasi Smooth:** indikator hover halus di notch saat 300ms *charging*, transisi *cross-fade/glide* notch-ke-panel, serta animasi masuk bertahap (*staggered*) pada tiap kartu Bento hanya saat buka panel/ganti tab/tambah baru (`prefers-reduced-motion`-safe).

### C. Cache Lokal, Offline Write Queue & OAuth
* **Lokasi Data Runtime:** Semua file data disimpan di `%APPDATA%\SeeTaskReminder\` (`credentials.json`, `tokens.json`, `cache.json`) agar terpisah dari folder kode/Git.
* **Siklus Sync:**
  * Startup langsung membaca `cache.json` (tampil instan), lalu *sync* di latar belakang.
  * Auto-refresh setiap **2–3 menit** (**dijeda saat Windows *locked/sleep***, langsung *sync* otomatis saat *wake/unlock*).
  * Tersedia tombol ikon **Refresh** untuk *sync* manual kapan saja.
* **Offline Write Queue (FIFO) & Antrean Gagal (`failed_ops`, F10):**
  * Mendukung aksi saat offline: **tambah tugas baru** (`createTask`), **ubah judul/catatan/due** (`updateTask { title?, notes?, due? }`, memegang `sync_lock()`), **centang selesai / kembalikan** (`completeTask` / `uncompleteTask`), dan **hapus permanen** (`deleteTask`).
  * Saat kembali online, antrean dikirim berurutan (*last-write-wins* + remap `temp_id -> real_id` mencakup `UpdateTask` pada `flush_offline_queue_with`, `enqueue_delete`, `remap_offline_op_ids`, dan `apply_pending_offline_ops`; jika 404, item antrean dilewati tanpa dialog konflik).
  * **Antrean Gagal (F10):** error server permanen HTTP **`400` / `403` / `413` / `422`** (bukan auth/404/network) memindahkan op tersebut ke `failed_ops` di `cache.json` agar antrean berikutnya tetap lanjut. `StatusBar` menampilkan banner **"N perubahan gagal"** dengan aksi **Coba lagi** / **Buang** (tanpa layar detail per-op); item lokal (termasuk dari Quick Capture) tetap tampil dengan tanda *"gagal sinkron"* sampai diputuskan.
  * *Edge case:* jika tugas yang baru dibuat saat offline langsung dicentang selesai **atau dihapus** sebelum sempat *sync*, item (beserta antrean `updateTask`/subtask turunannya bila dihapus) dibatalkan/dihapus dari antrean lokal.
* **Token OAuth:** Mode *Testing* kedaluwarsa setiap 7 hari (tampil banner **"Sesi Google habis — Login ulang"** tanpa menghapus `cache.json`/antrean). Sebelum Fase 8, pengguna mengubah OAuth Consent Screen ke ***In production*** (pemakaian pribadi) agar token tidak lagi kedaluwarsa tiap 7 hari (layar *"unverified app"* hanya muncul sekali saat login).

---

## 3. Arsitektur Modular (Meminimalkan Dampak Perubahan)
Struktur kode dibagi ketat per tanggung jawab agar saat menambah fitur atau memperbaiki bug, perubahan hanya menyentuh **1 file/modul** dan tidak merembet ke bagian lain:

```text
src-tauri/src/
├── lib.rs           # Wiring saja (register command, plugin, tray); tanpa logika bisnis
├── models.rs        # Kontrak tipe data internal (Project, TaskItem, OfflineOp, FailedOp, AppCache)
├── window_ctrl.rs   # Win32/window: notch 22×144↔378px (drag Y + tinggi adaptif), SetWinEventHook + restore fokus CAD, poll klik luar 30ms, Mode Fokus, Pin, hotkey Alt+Shift+T & Alt+Shift+N
├── power_watch.rs   # Deteksi sleep/wake/lock/unlock Windows -> trigger auto-popup & pause/resume sync
├── storage.rs       # Baca/tulis atomik cache.json & tokens.json di %APPDATA%, projectColors, notchYRatio, Offline Queue & failed_ops
├── google_auth.rs   # Alur OAuth2 lokal (credentials.json), refresh token, deteksi sesi expired
└── google_api.rs    # Klien tipis Google Tasks API (sync, create, update PATCH {title?,notes?,due?}, complete/uncomplete, delete, prune 7 hari)

src/
├── types.ts         # Tipe TypeScript yang selaras dengan models.rs
├── lib/
│   └── tauriApi.ts  # Satu-satunya gerbang invoke()/listen()/openUrl()/revealItemInDir() ke Tauri + helper frontend (parser tanggal, URL/path, `isNoteTask`, `createDeferredAction`)
├── components/
│   ├── ProjectList.tsx     # Kategori scroll horizontal (`>3`) + Completed, Bento Note/To-Do cards, inline edit, Snooze, auto-link & path link, subtasks, context menu
│   ├── QuickAdd.tsx        # Input multi-mode Note/To-Do, Shift+Enter, token tanggal + pill, target project pill (draft di App.tsx)
│   └── StatusBar.tsx       # Header Bento ringkas (tanggal + status + 3 ikon solid) & banner Wake/OAuth/failed_ops/error
└── App.tsx          # Komposisi layout, notch (urgensi+titik perubahan+drag), Quick Capture bar, draft state, Esc pusat, & timer hover/auto-close/Pin
```

**Keuntungan batas modul ini:**
* Transisi Fase 3 (data *dummy*) ke Fase 4 (Google API asli) cukup mengganti isi `lib/tauriApi.ts` dan menyambungkan command Rust—komponen UI tidak perlu dirombak.
* Bug jendela/DPI/hover terisolasi di `window_ctrl.rs`; bug sleep/unlock di `power_watch.rs`; bug sync/offline di `storage.rs` & `google_api.rs`.

---

## 4. Evaluasi Objektif (Plus vs Minus)

| Aspek | Kelebihan (Plus) | Risiko & Kekurangan (Minus) |
| :--- | :--- | :--- |
| **Performa & Biaya** | Ringan & **nol biaya API AI** (memanfaatkan langganan AI via MCP). OAuth *In production* menghapus batas login ulang 7 hari. | Proses WebView2 dapat melebihi target ideal 25–40 MB; wajib ukur RAM pada build release sebelum Fase 8 (opsi: `MemoryUsageTargetLevel = Low` saat collapsed). |
| **Proses Vibecoding** | Struktur modular membatasi *blast radius* saat AI mengedit kode. | *Compiler* Rust sangat ketat; AI rentan mencampur sintaks Tauri v1 vs v2 sehingga berisiko terjebak *error loop*. |
| **Perilaku Windows** | Resize fisik notch 20px↔350px + Hybrid CSS Liquid Morph + *opaque glass* CSS tanpa DWM Acrylic mencegah konflik klik CAD/3D dan menjaga beban GPU tetap nol. | *Update* Windows atau multi-monitor kompleks tetap berpotensi memengaruhi *event* wake/DPI. |
| **Maintenance** | Data tetap aman di Google + `cache.json` lokal sehingga tetap bisa dipakai saat offline. | *Offline write queue* menambah satu lapisan state lokal yang wajib diuji dengan baik. |

---

## 5. Peta Jalan Pengerjaan (Fase Bertahap)

### Fase 1: Google Cloud & MCP Server (Tanpa Coding) — *(Selesai)*
1. Buat proyek baru di `console.cloud.google.com`.
2. Aktifkan **Google Calendar API** dan **Google Tasks API**.
3. Atur *OAuth Consent Screen* ke **External** dan daftarkan email pribadi di **Test Users**.
4. Buat *OAuth Client ID* tipe **Desktop App**, unduh `credentials.json`, simpan di `%APPDATA%\SeeTaskReminder\`.
5. Pasang *Google Calendar & Tasks MCP Server* di Claude Code / Antigravity menggunakan `credentials.json`.

### Fase 2: Instalasi Pondasi Tauri (Urutan Wajib) — *(Selesai)*
1. *(Sudah terpasang)* Git & Node.js.
2. Install **Microsoft C++ Build Tools** (centang *Desktop development with C++*).
3. Install **Rust** (`rustup-init.exe` konfigurasi *default*).
4. **Restart Windows** agar `rustc` dan `cargo` terbaca di PATH.

### Fase 3: Bangun Cangkang UI & Perilaku Window (Data Dummy) — *(Selesai)*
*Kerjakan satu sub-fitur per commit:*
1. Inisiasi proyek **Tauri v2** (React + TypeScript + Tailwind CSS) + `tauri-plugin-single-instance` dan tes `npm run tauri dev`.
2. Implementasi `window_ctrl.rs`: *frameless*, transparan, *always-on-top*, sembunyi dari Taskbar, System Tray (4 menu), resize fisik `4px ↔ 350px` di tengah-kanan, *hover* 300ms, dan hotkey `Alt + Shift + T`.
3. Implementasi `power_watch.rs`: deteksi *wake/unlock/lock* Windows + *auto-popup* 15 detik (dijeda saat hover/mengetik).
4. Implementasi UI (`ProjectList`, `QuickAdd`, `CalendarDrawer`, `StatusBar`) memakai data *dummy* lewat `lib/tauriApi.ts` + baca/tulis `cache.json` lokal di `storage.rs`.

### Fase 4: Integrasi Data Google Asli & Offline Queue — *(Selesai)*
1. Implementasi `google_auth.rs`: alur OAuth2 lokal dari `%APPDATA%\SeeTaskReminder\credentials.json`, simpan `tokens.json`, deteksi token 7 hari expired -> tampilkan banner login ulang.
2. Implementasi `google_api.rs`: tarik semua Google Task Lists + Calendar `primary` hari ini, lalu sambungkan ke `lib/tauriApi.ts`.
3. Aktifkan *auto-refresh* 2–3 menit (jeda saat *locked/sleep*, *sync* otomatis saat *wake/unlock*) + tombol Refresh manual.
4. Aktifkan *offline write queue* (FIFO untuk tambah & centang selesai, termasuk pembatalan tugas offline yang langsung dicentang).

### Fase 5: UI/UX Overhaul & Peek Workflow — *(Selesai)*
*Kerjakan satu sub-fitur per commit:*
1. **5.1 Notch, Peek Tanpa Curi Fokus, Auto-Close 1.5s & Pin** (`window_ctrl.rs`, `tauriApi.ts`, `App.tsx`): ganti strip `4px × 250px` menjadi notch `~20px × ~88px` + badge angka *overdue + hari ini*; dukung `expand_sidebar(focus)` agar hover tidak mencuri fokus; tambah auto-close 1.5 detik saat mouse keluar (jeda saat mengetik) dan mode Pin yang menahan semua auto-close.
2. **5.2 Opaque Glass, Hybrid Liquid Morph & Top-Bar Icon-First** (`package.json` `lucide-react`, `App.css`, `App.tsx`, `StatusBar.tsx`, `QuickAdd.tsx`, `CalendarDrawer.tsx`): hapus judul *"See Task"*, gabungkan header + status menjadi 1 baris tipis *icon-first* (Refresh, Pin, Tutup), terapkan *CSS Opaque/Smoked Glass*, dan animasi *Hybrid Snap + CSS Liquid Morph* dari titik tengah notch saat buka & tutup.
3. **5.3 Kotak Project Berwarna** (`models.rs`, `storage.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `ProjectList.tsx`): simpan `projectColors` di `cache.json` lewat command targeted `set_project_color`; ubah tiap section project menjadi kotakan/card berwarna dengan popover palet 6–8 warna preset dari titik warna di header kotak.
4. **5.4 Task Trash + Undo 3 Detik + Animasi Mikro** (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `ProjectList.tsx`, `App.tsx`): tambah endpoint `DELETE` Google Tasks & operasi `deleteTask` di FIFO offline queue (termasuk pembatalan task offline yang langsung dihapus); tombol ikon tong sampah saat hover baris dengan 1-klik animasi buang + banner **Undo 3 detik** sebelum commit; serta animasi mikro halus untuk *add*, *done*, dan *trash*.

### Fase 6: Dark Bento Grid & Notes Overhaul — *(Selesai)*
*Kerjakan satu sub-fitur per commit:*
1. **6.1 Notch Hitam Ramping (`22×144` inkl. Concave Fillets) & Floating Gap `10px`** (`window_ctrl.rs`, `tauri.conf.json`, `tauriApi.ts`, `App.tsx`): ubah ukuran collapsed window menjadi `22×144` (`22×116` badan notch hitam `#16171a` + `14px` concave fillets atas-bawah, ikon solid + angka task aktif), sembunyikan notch saat panel terbuka, ubah expanded width menjadi `378px` (`368px` panel + `10px` gap mengambang), dan tambah animasi charging hover 300ms + glide transisi smooth.
2. **6.2 Dark Bento Layout, Checklist Catatan, Subtask, Right-Click Menu & Tab `Completed` (Auto-Delete 7 Hari)** (`models.rs`, `google_api.rs`, `storage.rs`, `App.css`, `App.tsx`, `StatusBar.tsx`, `ProjectList.tsx`): tema Dark Bento borderless/shadowless (`#16171a`, `gap-1.5`), header ringkas (hapus judul app + hilangkan Calendar), tombol ikon solid lingkaran, kategori teks-only berwarna + tab `Completed` pipih (ikon centang saja) di paling kanan, checklist di setiap catatan, subtask interaktif, right-click context menu, staggered card animations, dan auto-delete item selesai > 7 hari + hapus manual.
3. **6.3 Quick-Add Multi-Mode (`Note` vs `To-Do`), Inline Subtask & Multi-Line `Shift+Enter`** (`QuickAdd.tsx`, `ProjectList.tsx`, `App.tsx`, `google_api.rs`, `storage.rs`, `tauriApi.ts`): toggle mode Catatan/To-Do (tombol lingkaran solid), `Enter` kirim, `Shift+Enter` baris baru (Catatan: baris 1 = judul, sisanya = `notes` atau 4–5 kata pertama; To-Do: baris 1 = *parent task*, baris 2+ *strip* `"- "`/`"* "` = subtasks via `parent`), input inline subtask di dalam kartu (`Enter` beruntun, `Esc`/klik luar tutup), serta unit test parser & auto-delete 7 hari.

### Fase 7: CAD Focus Ergonomics, Quick Capture & Polish — *(Selesai)*
*Kerjakan satu sub-fitur per commit secara berurutan (7.1 → 7.5):*
1. **7.1 Focus CAD, Klik Luar 30ms, Esc Pusat, F1 Draft & F9 Mode Fokus** (`window_ctrl.rs`, `Cargo.toml`, `tauriApi.ts`, `App.tsx`, `QuickAdd.tsx`, `ProjectList.tsx`):
   - `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)` mencatat HWND asing terakhir (abaikan shell/taskbar); `SetForegroundWindow(prev)` saat collapse non-blur hanya jika foreground masih sidebar & `IsWindow(prev)`, setelah `is_open = false`.
   - Polling Win32 ringan **30ms** (`GetAsyncKeyState` + `GetCursorPos` tanpa bit LSB, aktif hanya saat `is_open && !is_pinned`, kecualikan taskbar/tray / tunggu mouse-up, cegah `contextmenu` bawaan WebView2) + handler klik gap `10px` (ikut restore fokus).
   - **F1 Draft di Memori:** angkat draft Quick-Add & inline edit (`taskId` + teks) ke `App.tsx` (bukan subtask); auto-close hanya ditahan jika ketikan `< 1.5s` atau draft non-kosong.
   - **Esc Bertingkat Pusat** (abaikan `isComposing` & `repeat`, `stopPropagation`).
   - **F9 Mode Fokus:** menu tray (*1 jam* / *Sampai dimatikan*) + deteksi fullscreen/presentasi (`SHQueryUserNotificationState`), `AtomicBool` di `WindowCtrlState` (matikan hover-peek & Wake popup, redupkan notch, hotkey & klik notch tetap jalan).
2. **7.2 Inline Edit (`UpdateTask`), F4 Snooze, Auto-Link URL, F6 Path Link & Scroll Kategori** (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `ProjectList.tsx`, `App.tsx`):
   - `update_task` (`PATCH` Google Tasks) + `OfflineOp::UpdateTask { title?, notes?, due? }` memegang `sync_lock()`, termasuk remap/hapus di `flush_offline_queue_with`, `enqueue_delete`, `remap_offline_op_ids`, dan `apply_pending_offline_ops`; tunda sync selama editor terbuka; 404 saat edit online → hapus lokal + beri tahu.
   - Inline edit double-click / klik kanan → *Edit* untuk Catatan (1 `<textarea>`, baris 1 = judul, sisanya = `notes`; blur simpan jika berubah, `Esc` batal), To-Do, & Subtask (pisahkan lingkaran toggle vs judul edit; `dblclick` abaikan `a, button, input, textarea`).
   - **F4 Snooze** di menu klik kanan (*Hari ini*, *Besok*, *Senin depan*, *Tanpa tanggal*) untuk Catatan & To-Do via `update_task.due`.
   - **Auto-Link URL** (`https://`/`http://`) via `openUrl` & **F6 Path File Link** (`X:\...`, `\\server\...`, dikutip jika berspasi) via `revealItemInDir` (`tauri-plugin-opener` melalui `tauriApi.ts`) + unit test parser.
   - **Scroll horizontal kategori** (`> 3`) dengan `onWheel` (`scrollLeft += deltaY`), `Completed` tetap di luar area scroll.
3. **7.3 F10 Antrean Gagal (`failed_ops`) & `maxLength`** (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `StatusBar.tsx`, `QuickAdd.tsx`, `ProjectList.tsx`, `App.tsx`):
   - HTTP `400/403/413/422` memindahkan op ke `failed_ops` di `cache.json` agar antrean lanjut; banner `StatusBar` ("N perubahan gagal" → *Coba lagi* / *Buang*); item lokal (termasuk Quick Capture) tetap tampil bertanda *"gagal sinkron"* sampai diputuskan; terapkan `maxLength` (judul 1024, notes 8192) + unit test Rust.
4. **7.4 F2+F3 Quick Capture (`Alt+Shift+N`) + Clipboard & F5 Token Tanggal** (`window_ctrl.rs`, `lib.rs`, `tauriApi.ts`, `QuickAdd.tsx`, `App.tsx`, `tests/frontend-helpers.test.ts`):
   - Hotkey `Alt+Shift+N` membuka bar 1 baris `368px` sejajar Y notch (masuk work-area), default To-Do ke `lastUsedProjectId`, prefill clipboard (dibaca hanya saat hotkey ditekan, ≤ 500 karakter, terseleksi), `Enter` kirim / `Esc` batal + restore fokus CAD.
   - **F5 Token Tanggal** mode To-Do di akhir baris 1 (`hari ini`, `besok`, `lusa`, `+N`, `senin`–`minggu`, `tgl N`) dengan pill pratinjau klik-untuk-batal + unit test parser murni.
5. **7.5 F7 Badge Urgensi + Titik Perubahan & F8 Geser Notch + Tinggi Panel Adaptif** (`models.rs`, `storage.rs`, `window_ctrl.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `App.tsx`, `App.css`):
   - **F7:** warna angka urgensi (merah/kuning/netral) + titik berdenyut perubahan eksternal (selisih snapshot sync; hilang saat panel dibuka/Peek + sorot singkat kartu berubah; diam saat Mode Fokus / `prefers-reduced-motion`).
   - **F8:** tahan klik kiri ±400ms → drag vertikal notch (batas 15% atas/bawah work-area, simpan rasio 0–1 di `cache.json`, tray *Reset posisi notch*) + tinggi panel adaptif (`min 320px`, `maks 80%` work-area, mengikuti pusat notch yang di-*clamp* di dalam work-area, dihitung ulang saat buka & ganti tab via `set_panel_height`).
6. **7.6 Subtask di Quick-Add Catatan & Hapus Kategori** (`storage.rs`, `google_api.rs`, `lib.rs`, `tauriApi.ts`, `ProjectList.tsx`, `App.tsx`, `tests/frontend-helpers.test.ts`):
   - `parseNoteQuickAdd` + `handleAddNote`: baris 2+ diawali `- ` / `* ` diekstrak menjadi subtasks (sisa baris tetap jadi `notes`).
   - `delete_project` (`DELETE /users/@me/lists/{tasklist}`, online-only, pegang `sync_lock()`, tolak daftar utama Google dengan pesan jelas) + tombol **Hapus kategori** dengan konfirmasi 2-klik (*"Yakin hapus (+ N item)?"*) di popover klik kanan kategori.

### Langkah Manual Sebelum Fase 8
* Ubah Google Cloud OAuth Consent Screen ke ***In production*** (pemakaian pribadi) agar token tidak lagi kedaluwarsa setiap 7 hari.
* Uji manual pada CAD (*elevated* vs normal) dan ukur konsumsi RAM pada build release.

### Fase 8: Build Permanen & Startup — *(Selesai)*
1. Jalankan `npm run tauri build` untuk mengompilasi `.exe` mandiri.
2. Tekan `Win + R` -> ketik `shell:startup` -> letakkan *shortcut* `.exe` di folder tersebut agar otomatis berjalan saat Windows menyala.

### Fase 9: v0.2.0 — Notch Klik-Saja, UI Polish & GitHub Auto-Updater (`/grill-me` + Second Opinion) — *(Selesai)*
*Kerjakan satu sub-fitur per commit secara berurutan (9.1 → 9.3):*
1. **9.1 Notch Klik-Saja (Tanpa Curi Fokus CAD) & Animasi Hover Gradient** (`App.tsx`, `App.css`, `window_ctrl.rs`, `tauriApi.ts`):
   - Hapus hover-peek 300ms (`isNotchCharging`, `hoverTimerRef`, `HOVER_EXPAND_DELAY_MS`, `.notch-charging::after`); notch hanya terbuka saat **klik kiri singkat** dengan **`focus=false`** (tidak mencuri fokus CAD; fokus baru diambil saat pengguna mengklik di dalam panel), sementara **tahan klik kiri ±400ms** (atau gerak >4px sebelum 400ms membatalkan klik) tetap untuk drag vertikal notch.
   - Setelah klik-buka, panggil `startMouseLeaveClose()` (pertahankan **mouse-leave auto-close 1.5s**) dan abaikan klik gap `10px` selama ~350ms (`openedAtRef`) agar klik ganda tidak langsung menutup panel.
   - Tambah **animasi gradient / shimmer halus** lewat CSS `:hover` murni (`background-position`/`opacity` pada pseudo-element `22×116`, tanpa `filter`/`box-shadow`, mati saat `prefers-reduced-motion` atau **Mode Fokus**).
   - **Mode Fokus (F9):** Wake 15s popup mati, notch redup & animasi hover gradient mati; klik notch eksplisit (`user_initiated`) & `Alt+Shift+T` tetap berfungsi normal (kecualikan guard `focus=false` di `window_ctrl.rs` untuk klik eksplisit).
2. **9.2 UI Polish: Proporsi Zona, Expand Subtask Penuh & Shades Warna Kartu** (`App.tsx`, `App.css`, `ProjectList.tsx`, `StatusBar.tsx`, `tauriApi.ts`, `tests/frontend-helpers.test.ts`):
   - **Proporsi Zona:** ritme spasi bertingkat (`12px–14px` antar Header → Kategori → Feed → Quick-Add) + pemisah *hairline* tipis (tanpa `margin` bawah di anak terakhir `.bento-scroll`); jarak antar kartu di dalam Feed tetap rapat `6px`.
   - **Expand Subtask Penuh:** *single-click* pada area non-interaktif kartu (Catatan & To-Do yang punya subtask) men-toggle tampilan subtask penuh multi-baris secara langsung pada `e.detail === 1` tanpa timer (abaikan bila ada seleksi teks, kartu sedang inline edit, atau `isPendingComplete`; `dblclick` tetap membuka inline edit; reset semua via `panelOpenSeq`/`morphPhase === "closed"`). Tanpa tombol ekstra, `cursor-pointer` halus.
   - **Shades Warna Kartu:** 3–4 *shade* pastel terkurasi per warna kategori dengan variasi **lightness saja** (tanpa ubah hue, maks. −10% gelap atau ke arah terang), dipetakan lewat **hash murni dari `task.id`** (tanpa tie-breaker posisi agar tidak flicker), diterapkan **hanya pada kartu di Feed** (tile Kategori & palet klik kanan tetap memakai warna dasar) + unit test kontras ≥ 4.5:1 untuk `#1e1f22` dan label `/75`.
3. **9.3 GitHub In-App Auto-Updater, Autostart & Release Workflow (`v0.2.0`)** (`Cargo.toml`, `tauri.conf.json`, `lib.rs`, `window_ctrl.rs`, `tauriApi.ts`, `StatusBar.tsx`, `App.tsx`, `package.json`, `.github/workflows/release.yml`):
   - **Langkah Manual Wajib Sebelum 9.3:** generate Tauri signing key (`npx tauri signer generate`), simpan *private key* + password di GitHub Repository Secrets (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) & backup di luar laptop, pastikan repo `fdamha/see-task-reminder` **public**, dan hapus shortcut lama di `shell:startup` setelah instalasi NSIS `v0.2.0`.
   - Pasang `tauri-plugin-updater` & `tauri-plugin-autostart` (tidak perlu `tauri-plugin-process`; semua IPC lewat `tauriApi.ts`). Set `bundle.createUpdaterArtifacts: true`, `bundle.targets: ["nsis"]`, `plugins.updater` (`pubkey`, endpoint `releases/latest/download/latest.json`, `windows.installMode: "passive"`), dan sinkronkan versi `0.2.0` di `tauri.conf.json`, `Cargo.toml`, `package.json`.
   - **System Tray:** tambah label versi *disabled* (`v0.2.0`), toggle **"Jalankan saat Windows mulai"** (`tauri-plugin-autostart`, default aktif setelah instalasi NSIS), dan **"Cek Update"** (cek diam-diam saat startup + tiap 24 jam tanpa unduh; jika ada versi baru tampilkan item tray **"Unduh Update vX.Y.Z"** + titik kecil di **header panel**).
   - **Alur Update Windows (Non-Blocking):** `check()` & `download()` berjalan async di background (`Vec<u8>` disimpan di state Rust) → selesai unduh tampilkan banner **"Update vX.Y.Z siap · Restart sekarang"** (tolak/konfirmasi bila ada draft aktif) → klik memanggil command Rust `install_update` → `update.install(bytes)` keluar dari app & NSIS passive memasang lalu menjalankan ulang app.
   - Tambah `.github/workflows/release.yml` (trigger tag `v*`, `releaseDraft: false`, `includeUpdaterJson: true`, guard tag == versi `tauri.conf.json`).

### Fase 10: v0.3.0 — Interaksi Modern & Produktivitas (`/grill-me`) — *(Selesai)*
*Animasi dibatasi ke `transform`/`opacity` ≤ 300ms, mati di Mode Fokus & `prefers-reduced-motion`, tanpa confetti:*
1. **10.1 Toast Undo Terpadu, Progress Ring, Empty State & Statistik Mini:** satu toast Undo 4 detik dengan bar hitung mundur (menggantikan overlay Undo kartu & banner hapus), progress ring `x/y` subtask + chip *"Selesaikan induk?"* (4 detik, tidak otomatis), empty state SVG statis + tombol Quick-Add, dan statistik *"✓ N hari ini"* di header kiri (mingguan di tooltip).
2. **10.2 Date Picker Mini, Command Palette (`Ctrl+K`), Pintasan & Buka Folder Data:** klik badge tanggal → popover chip cepat + kalender 1 bulan; `Ctrl+K` (filter judul+notes & awalan `>` untuk aksi); pintasan `1–9`/`N`/`Space` (nonaktif saat mengetik); *"Buka folder data"* via `revealItemInDir`.
3. **10.3 Quick-Add Chip (`#kategori`, `!` Bintang) & Strip "Fokus Hari Ini":** token baris pertama `#nama` & `!` tampil sebagai chip klik-untuk-batal; bintang maks. 3 disimpan lokal di `cache.json`, lepas otomatis saat selesai, bintang ke-4 melepas terlama (dengan toast Undo).
4. **10.4 Toast Windows saat Wake:** satu toast ringkasan (*"2 terlewat · 3 hari ini"*) bersamaan dengan Wake popup bila ada task terlewat/hari ini (mati di Mode Fokus); klik membuka panel dengan fokus ke tab `Semua` & membatalkan timer Wake 15s.
5. **10.5 Swipe Kartu + Skeleton & FLIP:** swipe kanan = selesai, kiri = snooze besok (ambang ~40%, hanya kartu induk, tidak aktif di `Completed`); skeleton loading saat tanpa cache, transisi FLIP saat berubah dari luar, dan indikator sync ring tipis.
6. **10.6 Move & Reorder Backend:** drag kartu ke tile kategori (`destinationTasklist`) & drag-reorder (`previous`) via Google Tasks `move` + `OfflineOp::MoveTask` (`storage.rs`, `google_api.rs`).

### Fase 11: v0.4.0 — Bugfix Polish & Custom Bento Layout (`/grill-me` + Second Opinion) — *(Selesai)*
*Kerjakan satu sub-fitur per commit secara berurutan (11.1a → 11.1d → 11.2 → 11.3a → 11.3b → 11.3c → 11.4a → 11.4b → 11.4c), lalu bump `0.4.0`. Rujukan analisis lengkap: `agent_analysis/2026-12-01_phase11-review-and-grill.md` & `agent_analysis/2026-12-01_phase11-4-review.md`.*
1. **11.1a Bugfix Notch Click Auto-Close** (`App.tsx`):
   - Pindahkan `onMouseEnter`/`onMouseLeave` dari `<main>` ke `<div>` wrapper luar (`pr-[10px]`) agar zona hover mencakup seluruh window (termasuk gap `10px` kanan) + tambah `onMouseMove` di wrapper yang sama (`if (!isSidebarHoveredRef.current) { isSidebarHoveredRef.current = true; cancelMouseLeaveClose(); cancelClosingMorph(); }`). Jangan memanggil `focus()` (pertahankan `focus=false`).
2. **11.1b Bugfix Feedback "Cek Update" dari Tray** (`window_ctrl.rs`, `App.tsx`):
   - Tangani error `app.updater()` agar tetap memanggil `set_update_status("error", msg)`.
   - Di cabang `TRAY_UPDATE_ID` (dalam `tauri::async_runtime::spawn`), setelah `check_for_update_inner`/`download_update_inner` selesai — dan saat `UpdateOpGuard` sedang sibuk — tampilkan Windows toast (`tauri-plugin-notification`) **hanya bila panel tertutup** (`!state.is_open()`). Terima perilaku klik toast = buka panel (sejalan dengan `register_notification_action_handler`).
   - Saat panel terbuka (`App.tsx`), tampilkan ringkasan error terpotong ±80 karakter (`Gagal cek update: ...`) dan toast saat `available` ditemukan dari cek manual.
3. **11.1c NSIS `installMode: "currentUser"`** (`src-tauri/tauri.conf.json`):
   - Kunci eksplisit `bundle.windows.nsis.installMode: "currentUser"` (terpisah dari `plugins.updater.windows.installMode: "passive"`).
4. **11.1d Bugfix Kartu To-Do & Catatan: Judul Fill ke Kanan & Subtask Rapat** (`ProjectList.tsx`):
   - Ubah grup tombol aksi kanan atas (`grip`, `star`, `trash`, plus `copy` di Catatan) menjadi *floating overlay* `position: absolute` (latar warna/shade kartu yang sama + `rounded-full`, tanpa `box-shadow`, tetap `pointer-events-auto` & keyboard-focusable) agar saat idle judul mengisi 100% lebar kartu; beri `pr-5` (atau ikon bintang inline) bila `isStarred` agar tidak menimpa ujung judul.
   - Hapus `justify-between` di kontainer To-Do dan pindahkan `mt-auto` hanya ke footer bawah agar judul + garis pemisah + subtask rapat di atas; ubah teks subtask di `renderSubtasks` dari `truncate` menjadi `whitespace-normal break-words line-clamp-2` (hapus `line-clamp-2` saat `isExpanded`).
5. **11.2 State Lokal Bento Layout & Urutan Tab `Semua`** (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `tests/frontend-helpers.test.ts`):
   - Tambah `card_layouts: HashMap<String /*tabKey: "all" | projectId*/, HashMap<String /*taskId*/, CardLayout>>` (`col_span: 1 | 2`, `row_span: 1 | 2`, `#[serde(default)]`) dan `all_tab_order: Vec<String>` (`#[serde(default)]`) di `AppCache` (`cache.json`); murni lokal (tanpa `OfflineOp` baru).
   - Konsolidasikan semua call site `prune_starred_task_ids` menjadi satu helper `storage::prune_local_ui_state(cache)` (prune `card_layouts`/`all_tab_order` **hanya saat task hilang dari `cache.tasks`**, bukan saat `completed`; hapus `card_layouts[projectId]` saat proyek dihapus).
   - Remap `temp_id -> real_id` pada semua map `card_layouts` & `all_tab_order` (dengan dedup) di `remap_task_id_across_cache` (`google_api.rs`); saat `move_task` pindah kategori di Rust, pindahkan entri `card_layouts[oldProjectId][taskId]` → `card_layouts[newProjectId][taskId]`.
   - 2 command atomik (ikuti pola lock `set_starred_task_ids`): `set_card_layout(tab_key, task_id, layout: Option<CardLayout>)` dan `set_bento_layout_state(tab_key, card_layouts, all_tab_order)` (untuk order & reset per tab).
   - Pure helpers + unit test Rust & TS: `clampCardLayout`, `mergeAllTabOrder` (task baru muncul di atas), `computeRowUnit` (clamp `48–80px`, fallback `56px`), dan `snapResize`.
6. **11.3a Render Grid Bento, Preset Klik Kanan & Mode "Atur Layout"** (`ProjectList.tsx`, `App.tsx`, `App.css`):
   - Grid `grid-cols-2 auto-rows-auto` (tanpa `grid-flow-dense`, sehingga satu baris boleh berisi 1 kotak `1×1` saja dan urutan visual selalu jujur mengikuti drag); ukuran kartu `1×1`, `2×1`, `1×2`, `2×2` (default tanpa entri: Catatan `2×1`, To-Do `1×1`), tinggi kartu `rowSpan=2` diberi `minHeight: calc(var(--row-unit) * 2 + 6px)` dan tetap melar mengikuti isi (nol scroll dalam kartu, nol overlap), `--row-unit` otomatis dari tinggi minimum kartu `x×1` (clamp `48–80px`, fallback `56px`, dihitung ulang hanya saat `panelOpenSeq`/ganti tab/`layoutVersion`).
   - Klik kanan kartu: menu **Ukuran Kotak** (`1×1`, `2×1`, `1×2`, `2×2`, `Reset`) dan **"Atur layout..."**; tambah aksi `>Atur Layout` di Command Palette `Ctrl+K` (tanpa menambah ikon di header `StatusBar`).
   - Mode **"Atur Layout"** (nonaktif di tab `Completed`; ditolak dengan toast bila ada inline edit draft aktif; `Esc` Lapis 1 keluar mode; reset otomatis saat panel ditutup): banner *"Mode Atur · Esc selesai · Reset"*, chip ukuran di sudut kartu, tombol Reset 1-klik (ukuran + urutan tab aktif + Undo 4s), jeda auto-close, matikan swipe/expand/dblclick/checkbox/seleksi teks, animasi goyang halus (`rotate ±0.6deg` di **elemen anak**, berhenti saat drag, fallback outline putus-putus diam di Mode Fokus/`prefers-reduced-motion`, tanpa FLIP selama bergoyang), serta **1 Undo sesi** saat keluar Mode Atur.
   - Naikkan `layoutVersion` saat commit agar `set_panel_height` (dan FLIP di luar mode goyang) ikut terbarui.
7. **11.3b Drag Sudut Kanan-Bawah (Snap Grid) di Mode Atur** (`ProjectList.tsx`, `App.tsx`):
   - Handle sudut kanan-bawah hanya di Mode Atur (`stopPropagation` + `setPointerCapture`), ubah span sementara di state lokal selama `pointermove` (tanpa IPC/FLIP/`set_panel_height` di tengah drag) dengan badge pratinjau ukuran, lalu commit 1× `set_card_layout` saat `pointerup`.
8. **11.3c Reorder Bebas Tab `Semua` (Lokal) + Preview Live** (`ProjectList.tsx`, `App.tsx`):
   - Catatan spesifikasi: **urutan di tab `Semua` adalah lokal (`allTabOrder`), tidak disinkronkan ke Google**.
   - Di tab `Semua`, drag-reorder (baik lewat Mode Atur maupun grip di mode normal) memakai **preview reorder live** (tanpa garis indikator before/after yang ambigu di `grid-flow-dense`) dan menyimpan ke `allTabOrder` (tidak memanggil `move_task`); grip di mode normal memakai Undo 4s per drop, sedangkan di Mode Atur masuk Undo sesi. Drop ke **tile kategori** tetap memindahkan kategori via Google `move_task`. Di tab Kategori spesifik, reorder tetap sinkron ke Google `move_task`.
9. **11.4a Fix Drag Reorder & Corner Resize (Anti-Putus, Kebal FLIP & Edge Indeks)** — *(Selesai)* (`ProjectList.tsx`, `tests/frontend-helpers.test.ts`; rujukan `agent_analysis/2026-12-01_phase11-4-review.md`):
   - Pindahkan pelacakan pointer drag-reorder & corner resize dari `setPointerCapture` pada elemen kartu/handle ke `window` pointer listeners (`pointermove`/`pointerup`/`pointercancel`, filter `pointerId` & `isPrimary`, pertahankan `setPointerCapture` khusus swipe kartu) + cleanup `detach()` di unmount/blur/Esc/exit-Arrange/ganti-tab; jeda auto-close selama `dragState || resizingPreview`; cegah klik hantu pasca-drop dengan capture-phase `click` `once: true`.
   - Hit-test kebal FLIP: lewati elemen kartu yang memiliki `style.transform` non-kosong di loop reorder & `resolveCardDropTarget`.
   - Edge berbasis indeks: di `resolveCardDropTarget` ganti `clientY` dengan `indexOf(cardId) > indexOf(dragged) ? "after" : "before"` agar drag ke kanan, ke bawah, dan melewati Catatan `2×1` tidak pernah no-op (+ unit test `computeMoveTargetForCardDrop`).
10. **11.4b Undo Hapus Subtask + Pintasan `Ctrl+Z`** — *(Selesai)* (`App.tsx`, `tauriApi.ts`, `google_api.rs`, `tests/frontend-helpers.test.ts`):
    - Arahkan `handleDeleteSubtask` ke unified 4s Undo toast (`"Subtask dihapus"`, `deferredTask: subtask`, `onCommit: () => commitDeleteTask(subtask)`) — verifikasi `delete_task_in_dir_with` memperlakukan 404 = OK (M8/V1).
    - Tambah aksi `{ type: "undo" }` pada `resolvePanelShortcut` (`Ctrl+Z` tanpa `Shift`/`Alt`, nonaktif saat `isTypingTarget`/`isCommandPaletteOpen`/`isQuickCaptureOpen`/`isArranging`/`repeat`), dan hanya panggil `preventDefault()` bila `activeUndoToastRef.current !== null`.
11. **11.4c Tambah Kategori Baru + Google Tasks API** — *(Selesai)* (`google_api.rs`, `storage.rs`, `lib.rs`, `tauriApi.ts`, `ProjectList.tsx`, `App.tsx`):
    - Tambah `create_project(title)` (`POST /users/@me/lists`, online-only, pegang `sync_lock()`, validasi `trim()` tidak kosong & `chars().count() <= 100`, append di akhir `cache.projects` via `add_project_to_cache_in_dir` + unit test Rust).
    - Tambah tombol `+` di luar `categoryScrollRef` (sebelum tombol pipih `Completed`, disabled saat `isOffline`) → popover clamp `368px` (masuk `hasOpenOverlay` untuk Esc Lapis 1, disable saat `isCreating`, pertahankan input bila gagal, panggil `handleSelectCategory(newId)` setelah `applyCache`).

### Fase 12: v0.5.0 — Subtask & Keterangan (`/grill-me`) — *(Berjalan)*
*Kerjakan satu sub-fitur per commit: 12.0 → 12.1 → 12.2. Versi tidak dibump sampai user memutuskan.*
1. **12.0 Spesifikasi (dokumen saja).** Keputusan:
   - **Klasifikasi baru:** `isNoteTask(task) = notes tidak kosong (trim) && !dueDate`. To-Do Quick-Add selalu punya `dueDate`, Note Quick-Add tidak, jadi pembeda ini tidak butuh field baru di Google Tasks. To-Do yang punya keterangan tetap kartu To-Do (`col-span-1` default), keterangan tampil **2 baris (`line-clamp-2`)** dan bisa di-expand lewat klik kartu yang sudah ada. Satu helper murni di `tauriApi.ts` dipakai `getEffectiveCardLayout` dan `ProjectList.tsx` (tidak ada lagi `hasNotes` lokal).
   - **Ukuran kartu dikunci saat keterangan ditambah/dihapus lewat edit:** jika kartu belum punya layout tersimpan dan perubahan `notes` akan mengubah `colSpan` default (To-Do <-> Catatan), layout lama disimpan dulu (`getLayoutToLockOnNotesChange`) sebelum `update_task`; "Reset" di *Ukuran Kotak* tetap kembali ke default. Tab `completed` dikecualikan.
   - **Batasan diketahui:** To-Do tanpa tanggal yang diberi keterangan (atau di-Snooze *Tanpa tanggal* saat sudah punya keterangan) akan tampil sebagai Catatan, karena Google Tasks tidak menyimpan jenis kartu.
   - **Edit keterangan saat offline** diperbolehkan, last-write-wins lewat `OfflineOp::UpdateTask` seperti edit judul. Batas `MAX_NOTES_LENGTH` (8192) dan edit diblokir selama Arrange Mode.
   - **Ditunda (tidak dikerjakan di Fase 12):** urut ulang subtask dan pindah induk subtask, karena risiko sinkron offline (urutan `previous`/`parent` pada antrean FIFO).
2. **12.1 Bugfix double-click subtask membuka edit judul** (`ProjectList.tsx`, `tests/frontend-helpers.test.ts`): handler `onDoubleClick` + `startInlineEdit` pada span subtask sudah ada tetapi tidak pernah berhasil. Diagnosis akar masalah dulu (reproduksi dengan tes), perbaiki akar, tanpa ikon baru, tambah tes regresi.
3. **12.2 Keterangan pada kartu To-Do** (`ProjectList.tsx`, `tauriApi.ts`, `tests/frontend-helpers.test.ts`): tambah/ubah `notes` To-Do tanpa ikon baru, memakai interaksi kartu yang sudah ada; backend `PATCH` notes sudah ada. Tambah tes untuk `isNoteTask`.

### Fase 13: Relayout UI, Animasi & Tema (`/grill-me` + audit agy) — *(Berjalan)*
*Satu sub-fitur per commit, urutan di bawah. Versi tidak dibump. Rujukan: `DESIGN.md`, `agent_analysis/2026-12-17_konsolidasi/` (laporan + rencana).*
1. **Keputusan terkunci (grill 2026-12-17):**
   - **Baris kategori:** TANPA singkatan; chip tetap nama penuh pastel (non-aktif tidak berubah). Tab aktif "sambung": dasar dengan lengkung cekung 12px (fillet, hilang di tepi Semua/Completed), tanpa ring/underline, di bawahnya zona tint statis 88px (solid warna tab di tepi atas, memudar; `--tab-tint-alpha` 64% Gelap / 55% Terang) di atas dasar area feed berwarna kategori (`--feed-base-alpha` 14% Gelap / 12% Terang di atas `--canvas`); chip `px-3`, feed `pt-4` di dalam pembungkus feed; banner Completed/Mode Atur masuk pembungkus feed. Tab aktif otomatis digulir ke tampak. Deteksi overflow nyata (bukan `projects.length > 3`).
   - **Strip "Fokus hari ini"** di ATAS baris kategori; tampil di semua tab kecuali Mode Atur; kosong = tidak dirender; F8 dihitung ulang saat jumlah bintang berubah.
   - **Header:** indikator sync berbentuk ikon (klik = Refresh), pil `✓ N`; tombol kanan Cari (`Ctrl+K`), Pin, Tutup. **Overlay kartu 1×1:** ★ + `⋯`. Ukuran kartu berbentuk glyph mini-grid SVG. Ikon: inline SVG solid, tanpa `lucide-react`.
   - **Animasi tutup saat blur/klik-luar/hotkey:** handshake `sidebar-will-close` (Rust emit, frontend animasi, `confirm/cancel_animated_collapse(seq)`, fallback 260ms, debounce tray 320ms). Quick Capture tetap tutup instan. Lalu resize jendela atomik (urutan pindah/ubah ukuran dijaga agar tak melebar ke monitor kanan) dan koreografi motion `<=210ms` hanya `transform`+`opacity`.
   - **Default Fase 13:** 6 ID warna kategori (`teal` jadi pastel), dark `primary` `#5244e5`, jarak `DESIGN.md` (8/12px) dulu lalu QA visual F8, input Quick Capture 32px (jendela tetap 88px), kontrol tema di `Ctrl+K` + tray, ikon solid.
2. **Urutan:** M2 animasi tutup → M1 resize atomik → K1 tab sambung + Fokus atas → 4a header → 4b glyph ukuran + overlay kartu → M3 koreografi motion → 13.1 token CSS + font lokal → 13.2 tema + persistensi → 13.3 migrasi komponen → 13.4 pembersihan.
3. **Ditolak/ditunda:** saturasi kartu -15% (tanpa dasar ukur), `gap 6px/padding 10px` (kembali ke `DESIGN.md` dulu), 8 warna kategori Clay (sesi terpisah bila 6 warna kurang).
4. **Rekomendasi audit yang sengaja TIDAK diadopsi (keputusan 2026-12-17):** turunkan saturasi pastel 15% (tanpa dasar ukur), `spacing.xs` 6px (tetap `DESIGN.md`), target klik 32px (panel padat; ikon tetap), `teal` jadi pastel (sudah pastel di default Fase 13), label tab 10,5px vs 14px di `DESIGN.md` (10,5px dipertahankan demi muat di lebar 378px). Diadopsi: `--faint` naik ke kontras AA (Gelap `#8a8f9b`, Terang `#6b6b6b`).

---

### Fase 14: v0.5.1 — Fokus Saat Edit (redup + blur) — *(Direncanakan)*
*Keputusan diskusi 2026-12-20. Rujukan ide: depth of field (yang diedit tajam, sisanya mundur).*
1. **Pemicu:** hanya selama inline edit aktif (judul kartu, judul subtask, keterangan). Selesai atau batal edit = kembali normal. Tidak aktif saat diam.
2. **Efek:** kartu selain yang diedit `opacity` sekitar 45% dan `filter: blur(1.5px)`. Untuk edit subtask, kartu induknya yang tetap tajam.
3. **Tidak ikut diredupkan:** banner error, toast/Undo, status sinkron di header.
4. **Performa (target RAM ~25–40 MB, dipakai bersama CAD/3D):** transisi hanya pada `opacity` (120–160ms), `blur` dipasang/dilepas tanpa animasi; `prefers-reduced-motion` mematikan transisi. Tanpa dependensi baru.
5. **Kriteria selesai:** tes + build hijau; ukur RAM build release (See + semua proses WebView2) pada tiga kondisi: diam, edit redup saja, edit redup + blur; catat angkanya di `PROGRESS.md`. Bila blur memberatkan GPU/RAM, user memutuskan apakah blur dibuang.
6. **Di luar scope:** blur pada Command Palette, menu, popover, drag, dan Mode Atur.

---

### Fase 15: Pindah ke Native Direct2D — *(Diputuskan 2026-12-20; dirilis sejak v0.6.0, terbaru v0.6.2)*
*Alasan: commit memori idle app Tauri 152 MB (hampir semua WebView2). Prototipe `proto-d2d/` (20 kartu, centang, scroll, edit judul) terukur commit 10–13 MB dan CPU 0 saat diam; angka itu lantai, bukan perkiraan app lengkap.*

**Keputusan:**
1. Rust + crate `windows`, Direct2D + DirectWrite + DirectComposition. Tanpa web view dan tanpa toolkit UI.
2. Input teks memakai RichEdit di popup kecil yang bisa fokus, bukan editor buatan sendiri.
3. Tampilan meniru versi WebView sedekat mungkin; identik per piksel tidak dijanjikan.
4. Sejak v0.6.0 (2026-12-22) app native yang dirilis; app Tauri berhenti di v0.5.0 dan jalur rilisnya dihapus.
5. Logika Google, penyimpanan, dan antrean offline di `src-tauri/src/` dipakai ulang dengan melepas ketergantungan `tauri::`. Lokasi data tetap `%APPDATA%\SeeTaskReminder\`.

**Urutan (usulan, boleh diubah di sesi diskusi):**
* **15.1** Struktur crate dan inti yang dipakai ulang (models, storage, auth, API).
* **15.2** Data Google asli + antrean offline pada UI sederhana.
* **15.3** Tampilan meniru app: notch + fillet, bento, ikon, warna kartu, tema gelap/terang.
* **15.4** Perilaku jendela: hover-peek, pin, auto-close, hotkey, tray, single instance, fokus CAD, sleep/unlock, Mode Fokus, DPI dan multi-monitor.
* **15.4a** Struktur per fitur (wajib sebelum 15.5, setelah 15.3 selesai; lihat di bawah). Tidak mengubah perilaku.
* **15.5** Interaksi: Quick-Add, Quick Capture, subtask, keterangan, snooze, hapus/Undo, menu konteks, atur tata letak, animasi.
* **15.6** Installer dan jalur update dari v0.5.0 (auto-updater Tauri).
* **15.7** Perbaikan v0.6.1 (diputuskan 2026-12-22): notch dibuka dengan klik (hover hanya bila dipilih di Pengaturan "Arahkan"); jendela selalu di dalam area kerja monitor, sehingga di posisi atas/bawah notch yang bergeser di dalam jendela dan panel tidak terpotong.
* **15.8** Perbaikan v0.6.2 (diputuskan 2026-12-22): bar quick add ikut meninggi mengikuti draf (maks. 8 baris, lalu tergulung). Mode To-Do: baris ke-2 dan seterusnya menjadi keterangan; hanya baris berawalan `- ` / `* ` yang menjadi subtask.

**Struktur per fitur (diputuskan 2026-12-20):** tujuannya menambah atau mengubah satu fitur tanpa menyentuh fitur lain.
* **Induk:** jendela, render, data bersama (`core/`), dan daftar fitur.
* **Satu fitur satu folder** di `proto-d2d/src/features/<nama>/`: keadaan, gambar, klik, dan logikanya sendiri. Fitur yang sudah ada dipindahkan ke pola ini.
* Fitur tidak memanggil isi fitur lain; hubungannya lewat induk dan data bersama.
* Fitur baru = satu folder baru + satu baris pendaftaran di induk. Perubahan data bersama tetap bisa memengaruhi fitur lain dan dijaga dengan test.

**Selesai bila:** fitur setara dengan app Tauri, commit idle < 60 MB pada build release, dan pengguna v0.5.0 bisa pindah tanpa kehilangan data.

**Keputusan UX native (diputuskan 2026-12-22):** klik di dalam panel mengambil keyboard (hover tidak); satu klik meluaskan kartu, klik ganda mengedit; subtask tersimpan saat klik di luar (`Esc` membatalkan); Urungkan berlaku juga untuk edit teks dan bintang; urutan kartu tetap lokal.

**Animasi & akses (diputuskan 2026-12-20):**
* Pengguna See adalah pemilik proyek saja. Dukungan screen reader **tidak dibuat**.
* Kesetaraan dengan app Tauri (15.4, 15.5) didahulukan; fitur tambahan sesudahnya. Pengecualian, masuk 15.4: ikuti setelan "Efek animasi" Windows, dan tutup lebih cepat daripada buka.
* Animasi hanya pelengkap: bila bentrok dengan RAM/GPU saat CAD, animasi yang dikorbankan. Commit idle < 60 MB, tanpa blur.
* Buka panel memakai pegas dengan pantulan sekitar 1,5%, tutup tanpa pantulan. Ditulis sendiri di `anim.rs`, tanpa dependensi.
* Tombol hanya diterima saat panel fokus, selain hotkey `Alt+Shift+T`. Tanpa hook keyboard global.
* Panel mengambil fokus bila diklik, dibuka lewat `Alt+Shift+T`, atau saat mengedit teks (bukan lewat hover); `Esc` mengembalikan fokus ke jendela sebelumnya.
* Tombol: panah pindah kartu, `Spasi` centang, `Enter` edit, `Esc` tutup, `Ctrl+Z` urungkan hapus. Tanpa baris petunjuk di layar.
* Buka ±0,25 dtk, tutup ±0,18 dtk, tanpa setelan Normal/Fast. Tutup otomatis tetap 1,5 dtk.
* "Efek animasi" Windows mati: panel muncul dan hilang langsung, tanpa fade.

**Installer & update (15.6, v0.6.0):**
* Installer NSIS per-user (`proto-d2d/installer.nsi`, dibuat `package.ps1`), memakai folder dan entri uninstall yang sama dengan app Tauri. Data `%APPDATA%\SeeTaskReminder\` tidak disentuh, juga saat uninstall.
* Ditandatangani kunci minisign yang sama dengan app Tauri dan diumumkan lewat `latest.json`, sehingga updater v0.5.0 bisa memasangnya sendiri.
* Autostart dipindahkan installer (`SeeTaskReminder.exe --migrate-autostart`): yang aktif pindah ke exe baru, yang dimatikan tetap mati, pemasangan baru tidak menyalakannya.
* Updater native (`update.rs`): cek otomatis harian (hanya notifikasi tray), "Cek Update" di tray dan palet, tanda tangan + versi yang ditandatangani diperiksa sebelum installer dijalankan.
* Tag `v*` membuat rilis **draft**; publikasi manual.

**Belum diputuskan:** IME (belum diuji), nasib Fase 14.3.

### Fase 16: Nama "See" + Ikon Baru (`/grill-me`) — *(Diputuskan 2026-12-22, dikerjakan 2026-12-22; uji installer menunggu CI)*
* **Nama tampilan:** `See` (Start Menu, shortcut, tooltip tray, dialog, daftar uninstall, installer, notifikasi).
* **Nama file (diubah user 2026-12-22):** exe `See.exe`, installer `See_<versi>_x64-setup.exe`; `SeeTaskReminder.exe` lama dihentikan dan dihapus saat update, autostart dipindahkan.
* **Tetap (internal & distribusi):** `%APPDATA%\SeeTaskReminder\`, folder instalasi dan kunci registry `See Task Reminder`, repo `see-task-reminder`, alamat updater. Di `installer.nsi`, nama tampilan dipisah dari `PRODUCT` yang dipakai sebagai kunci; shortcut lama dihapus saat update.
* **Ikon:** persis Konsep #10 (`agent_analysis/2026-12-22_fase16-ikon/referensi-konsep-10.jpg`): tiga blok (kuning berlubang, biru, oranye; diganti user dari pink/mint/peach) dengan warna pekat yang dikalemkan (saturasi 0,78; disetujui user), membentuk "S", tanpa kotak gelap, latar transparan. Gambar dibuat lewat AGY Gemini Neon (`gemini-neon-kbo.jpg`, hasil transparan `see.ico`). Ikon tray tetap, tanpa penanda status.
* **Teknis:** `.ico` berisi 16, 20, 24, 32, 40, 48, 64, 256 px; ikon ditanam ke exe; tray memuat ukuran sesuai DPI. Diuji di 16 px pada taskbar gelap dan terang sebelum disetujui.

### Fase 17: v0.8.0 — Pengingat Deadline + Ingatan File (`/grill-me`) — *(Disahkan user 2026-12-23; dirilis di v0.8.0, 2026-12-24)*

Konsep See sekarang dipertahankan; ini tambahan. **Tanpa AI dan tanpa API berbayar.**

**Urutan kerja (satu bagian per sesi):** 17.1 data → 17.2 deadline → 17.3 Ingatan File. Dirilis bersama sebagai v0.8.0 (tidak ada v0.7.1).

**17.1 Kehilangan data** (rincian: `agent_analysis/2026-12-23_ux-gap/sintesa.md`, Tahap 0)
* Tugas dibuat offline, dicentang, lalu Urungkan: tidak boleh hilang.
* Google sibuk (429/5xx): centang/edit masuk antrean, tidak hilang.

**17.2 Pengingat deadline saat sedang bekerja**
* Jam boleh diisi, tidak wajib. Jam disimpan lokal (Google Tasks hanya tanggal).
* Yang punya tanggal: mulai H-1, lagi pagi hari H; yang punya jam ditambah 1 jam sebelumnya.
* Tanpa jam, titik waktu **default, bisa diubah di Pengaturan** (tidak di-hardcode):

| Dibuat | Diingatkan | Snooze berikutnya |
| --- | --- | --- |
| Pagi (< 11.00) | 12.30 | 16.00 → 19.30 → 00.00 |
| Siang (11.00–15.00) | 16.00 | 19.30 → 00.00 |
| Sore (15.00–18.30) | 19.30 | 00.00 → 09.00 |

* 00.00 hanya bila laptop menyala; selain itu 09.00. Snooze di 00.00 → 09.00. Dibuat malam: 00.00, lalu 09.00. Di 00.00 tanggal sudah ganti: tugas "hari ini" tadi belum boleh dianggap terlewat oleh pengingat ini.
* Titik waktu hanya untuk tugas bertanggal hari itu; tanpa tanggal tidak diingatkan.
* Tugas di titik yang sama digabung; bila laptop mati, muncul sekali saat dinyalakan. "Nanti" menunda semua; "Sudah tahu" per tugas dari panel.
* Di notch, deadline menang atas catatan file (ikon jam + nama tugas); catatan file tetap di panel.
* **Keputusan pemilik (2026-12-23):** tanggal masih nanti: H-1 jam 16.00, hari H jam 09.00, keduanya bisa diubah di Pengaturan. Pengingat yang tidak ditanggapi muncul lagi di titik berikutnya sampai "Sudah tahu", tugas dicentang, atau titik terakhir (09.00 besoknya).
* **Penerapan:** tugas berjam mendapat titik yang sama dengan tugas tanpa jam, ditambah 1 jam sebelumnya (jadi tetap muncul sesudah jamnya lewat sampai dijawab). "Sudah tahu" mendiamkan semua titik kecuali "1 jam sebelumnya". Jam yang diisi kurang dari 1 jam ke depan langsung diingatkan.

* **Keputusan pemilik (2026-12-24), bentuk notch (bagian deadline sudah dibangun):** arah "Kantilever Tepi" (notch melebar menyatu ke tepi). Saat deadline tiba: tab kecil dengan cahaya merah; melebar saat kursor diarahkan. Cahaya dan warna proyek mengikuti seluruh kontur bentuk, tidak terpotong. Prototipe: `agent_analysis/2026-12-23_bentuk-pengingat/`.
* **Bentuk terbuka (2026-12-24, prototipe `cantilever-v3.html`; bagian deadline sudah dibangun, catatan file menunggu 17.3):** satu lebar, tepi kiri lurus; deadline + catatan file tetap dua warna; hanya satu set tombol dalam satu waktu (catatan file jadi satu baris saat deadline aktif); tombol berupa ikon; aksi catatan file: Sudah tahu, Nanti, Set waktu; melebar saat kursor diarahkan (jeda 250 ms).
* **Tombol dan Set waktu (2026-12-24; tombol deadline sudah dibangun, Set waktu menunggu 17.3):** tombol memakai "Kuncup Kontur" (ikon di tepi kiri, kontur menggembung saat didekati; prototipe `tombol.html`). Set waktu memakai "Tahan dan Geser" tanpa menambah tempat (`hemat.html`): klik dua kali = 2 jam lagi; geser ke atas atau ke bawah, makin jauh makin lama (per 15 menit); lewat tengah malam loncat ke besok 09.00; kembali ke titik awal = batal.

**17.3 Ingatan File**
* **Gerbang:** sebelum membangun, uji di laptop user 3 aplikasi utama dengan file asli, termasuk ganti file tanpa menutup aplikasi: apakah nama file (dan folder) bisa diketahui. Aplikasi utama gagal → 17.3 tidak dibangun, v0.8.0 rilis dengan 17.1 + 17.2.
* Catatan menempel ke **satu file**, hanya bila user memilih (ikon 📎, default mati). Tautan hanya ke file, bukan aplikasi.
* Tautan disimpan **hanya lokal** di See (tidak ke Google Tasks).
* Folder dipakai untuk membedakan nama kembar. Folder tidak terbaca dan nama kembar: catatan tetap tampil dengan label nama proyek.
* Notch bernapas warna proyek sampai ditanggapi lewat **tombol berikon** (klik notch saja tidak dihitung): "Sudah tahu" (diam sampai besok atau ada catatan baru), "Nanti" (30 menit).
* Sesudah ditanggapi: menyala diam **5 menit lalu mati**. Opsi "nyala lagi tiap jam", default mati.
* PDF diperlakukan sama dengan model. Panel menampilkan nama file yang dikenali walau belum ada catatan.
* Detail yang belum dikonfirmasi (tanyakan saat mengerjakan): abaikan versi (`V2`, `rev3`, `final`) tetapi pertahankan nomor lantai; catatan dari PDF coretan klien menempel ke modelnya; kedip ±1x per 2 detik; jeda saat mouse/keyboard diam.

**Uji keberhasilan 17.3 (2 minggu pakai):** berhasil bila minimal 3 kali mengingatkan hal yang memang lupa; dirombak bila salah file lebih dari 2 kali atau catatan file kurang dari 5.

**v0.8.1 (nanti):** tautan berlapis: semua file sejenis dan seluruh proyek. **Agen: sesudah v0.8.0 rilis, ingatkan user.**

**Catatan kode:** `system.rs` `watch_foreground` hanya bereaksi saat pindah jendela (judul perlu dibaca di timer 2 detik `window.rs`); `capture/mod.rs` memberi tanggal hari ini otomatis; `snooze.rs` sekarang berarti memindah tanggal; `features/cards/links.rs` memotong path tanpa tanda kutip di spasi pertama.

**Gambaran (mockup, sebagian perilakunya sudah usang; teks di atas yang berlaku):** https://claude.ai/artifact/36EykMn6S8gvNA1aAxtBtp dan https://claude.ai/artifact/7sUQs6auEVJSeXnWdqVxDH

### Fase 18: v0.8.1 — Tautan untuk semua file dan proyek — *(Disahkan user 2026-12-24; belum dikerjakan)*

Semua fitur v0.8.0 tetap ada; ini hanya menambah. Tanpa AI/API.

**Diputuskan user:**
* Klik kanan pada tugas/catatan yang sudah ada untuk menautkannya ke file.
* Pengenalan berdasarkan **file** dan berdasarkan **folder**, untuk jenis file apa pun (bukan hanya SketchUp/PDF).
* Tiga jalan memutar masuk v0.8.1:
  1. Periksa semua jendela terbuka, bukan hanya yang di depan: panel "Masih terbuka", tanpa napas; ingatkan sekali bila ditutup dengan catatan belum beres.
  2. Pantau daftar "Recent" Windows: file tertaut yang baru dibuka menyalakan notch, walau judul jendela tidak memuat namanya.
  3. Tombol "Sedang kerjakan ini" (pilih file/proyek manual).

**Diputuskan user (tanya-jawab 2026-12-24, disahkan):**
* Cocokkan judul jendela dengan nama file tertaut atau isi folder tertaut (termasuk subfolder); aturan SketchUp/PDF-XChange lama dipertahankan.
* Menu klik kanan: file yang sedang dibuka, "Pilih file…", "Pilih folder proyek…", "Lepas tautan". 📎: mati → file → proyek.
* Nama pendek/umum hanya cocok bila ekstensinya tampil **atau file itu baru tercatat di Recent**; kata utuh.
* Catatan file di atas catatan proyek. Notch catatan proyek menyala sekali sehari per proyek.
* Jenis pemicu catatan proyek tetap, tanpa halaman centang: SketchUp, AutoCAD, Office, PDF, Photoshop, Illustrator, CorelDRAW. Gambar tidak ikut.
* Folder tidak pasti: catatan proyek diam, dan cari cara agar See tahu foldernya.
* Ikut dikerjakan: cahaya notch menyerap klik, ketukan touchpad terlewat.
* Tidak masuk: tingkat "semua file sejenis", tautan di Google, sambungan khusus per aplikasi.

* PDF ikut catatan SketchUp dan AutoCAD yang namanya sama; jenis lain dibedakan.
* Cara mengetahui folder, berurutan: daftar Recent → path di judul bila ada → ingat yang sudah pernah diketahui → tanya sekali di panel.
* **Tambahan:** tautan ke aplikasi (terutama chat: WhatsApp, Basecamp); membuka aplikasinya menyalakan glow notch. Ini membatalkan "tautan ke aplikasi" di daftar tidak masuk.

* **Folder SketchUp:** See boleh membaca (hanya baca) daftar file terakhir di `PrivatePreferences.json` SketchUp. Satu-satunya pengecualian dari "tanpa sambungan khusus per aplikasi".
* Photoshop, Illustrator, CorelDRAW, gambar: dibangun dengan aturan umum, user mencoba sesudah jadi.

**Urutan sesi (diubah user 2026-12-24: dua gelombang, sesi dibuka oleh sesi induk):**
* Gelombang 1, barengan: 18.1 gangguan notch; 18.2 klik kanan (tautkan file, pilih file, tautkan aplikasi, lepas) + penyimpanan; 18.3 pengenalan semua file + folder (SketchUp, tanya sekali).
* Gelombang 2, sesudah gelombang 1 di-merge: 18.4 semua jendela, Recent, **dan nyala notch untuk aplikasi tertaut**; 18.5 "Sedang kerjakan ini"; 18.6 folder proyek (📎 mati → file → proyek, "Pilih folder proyek…").
* Prompt: `agent_analysis/fase18/`.

* **18.7 bunyi notifikasi (permintaan user 2026-12-24, gelombang 2):** bunyi minimalis untuk tiap notifikasi Fase 18, cukup menarik perhatian tanpa mengganggu, selaras dengan kotak panel dan notch (tenang, hangat). **Dipilih user: "B, tetes"** (`agent_analysis/2026-12-24_bunyi/B-tetes.wav`, isinya berurutan catatan / tertinggal / deadline; pembuatnya `buat.py`). Aturan (disetujui user 2026-12-24): sekali saat notch mulai menyala; diam saat fokus, terkunci, layar penuh; bisa dimatikan di Pengaturan; deadline ikut memakai bunyi ini (mengganti bunyi bawaan balon Windows).

**Kontrak penyimpanan tautan (keputusan agen, dipakai 18.2 dan 18.3):**
* `cache.task_files` (tugas → file): alamat lengkap, atau `nama.ext` bila folder tak diketahui. Nilai lama tanpa akhiran (dari v0.8.0, hanya SketchUp/PDF) tetap sah. Akhiran yang dikenal: skp dwg dxf pdf xlsx xls docx doc pptx ppt psd ai cdr jpg jpeg png; titik lain adalah bagian nama.
* `cache.task_apps` (tugas → `{key, name}`): `key` = AppUserModelID jendela bila ada, selain itu nama file exe huruf kecil. Baru, dibuat 18.2.
* `cache.task_folders` (tugas → folder): dibuat 18.6, terpisah dari `task_files`.

**Tautan aplikasi:**
* "Tautkan ke aplikasi yang terbuka saat ini": diambil dari jendela terdepan (selain See sendiri).
* Basecamp hanya aplikasi terpasang, bukan tab browser.
* Notch bernapas saat aplikasinya dibawa ke depan, bukan saat berjalan di belakang; "Sudah tahu"/"Nanti" sama seperti catatan file.
* Urutan: deadline → file → aplikasi → proyek. 📎 tidak berubah; tautan aplikasi hanya lewat klik kanan.

**Teknis (keputusan agen):** tautan proyek disimpan terpisah dari tautan file lama, supaya tautan lama tetap terbaca.

**Hasil uji judul (2026-12-24, laptop user):**

| Aplikasi | Judul jendela | Daftar Recent (alamat lengkap) |
| --- | --- | --- |
| Excel, PowerPoint | `nama.ext - Excel` / `- PowerPoint` | Ada |
| PDF-XChange | `nama - PDF-XChange Editor` (tanpa `.pdf`) | Ada (buka, simpan sebagai) |
| AutoCAD | `Autodesk AutoCAD 2024 - [nama.ext]` (tanpa folder; `.dxf` juga) | Ada (buka, simpan sebagai) |
| SketchUp | `nama - SketchUp 2026` | **Tidak ada** bila dibuka dari dalam SketchUp; alamatnya tercatat di `%LOCALAPPDATA%\SketchUp\SketchUp 2026\SketchUp\PrivatePreferences.json` |
| WhatsApp | proses `WhatsApp.Root`, jendela juga `msedgewebview2`; tanpa AppUserModelID | — |
| Basecamp | proses `msedge`, AppUserModelID `3.basecamp.com-…!App` | — |

* Satu nama file = satu pintasan Recent; nama kembar saling menimpa, yang terakhir dibuka yang tercatat.
* Jendela dialog/palet (Save As, Opening, Properties, AutoCAD Alert, "Not Responding") mengganti judul sesaat: file terakhir yang dikenali harus dipertahankan.
* Belum diuji: Photoshop, Illustrator, CorelDRAW, penampil gambar, PDF-XChange dibuka dari dalam aplikasi.
* Ukur RAM sebelum dan sesudah; batas 40 MB; batasi jumlah file per folder.

---

## 6. Aturan Main Full Vibecoding
* **Pisahkan Chat Diskusi vs Chat Eksekusi:**
  * **Chat Diskusi:** khusus membahas ide, `/grill-me`, arsitektur, dan pemecahan masalah. Setiap keputusan final wajib dicatat ke `DEVELOPMENT.md` sebagai *source of truth*. Jangan menumpuk log *build/error* di chat ini.
  * **Chat Eksekusi (1 Chat = 1 Sub-Fitur / 1 Bug):** selalu mulai chat baru yang bersih per tugas. Awali dengan instruksi singkat:
    > *"Baca `DEVELOPMENT.md`. Ikuti aturan `AGENTS.md`. Kerjakan HANYA [nama sub-fitur/bug] pada modul [nama file]. Jangan ubah modul lain kecuali diperlukan."*
* **Wajib Git Commit per Sub-Fitur:** Lakukan `git commit` segera setelah satu sub-fitur berjalan agar bisa langsung *rollback* jika AI merusak kode di langkah berikutnya.
* **Satu Fitur per Prompt:** Jangan menggabungkan urusan UI, Win32 window, dan Google API dalam satu instruksi sekaligus.
* **Kunci Versi:** untuk perbaikan di app Tauri, tegaskan **Tauri v2** di awal chat eksekusi.
