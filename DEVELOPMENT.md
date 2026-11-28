# Spesifikasi & Peta Jalan Proyek: Windows Edge-Docked Task Sidebar

> **Status Terkini:** Fase 1 & 2 selesai; **Fase 3 sedang berjalan** (lihat [`PROGRESS.md`](PROGRESS.md) untuk daftar centang detail).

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
* **Mekanisme Buka/Tutup (Resize Fisik):** Menggunakan **resize fisik `4px ↔ 350px`** (bukan *transparent click-through*) agar tidak pernah mengunci klik di area kerja CAD/3D.
* **Posisi & Trigger:**
  * Saat tertutup: strip tipis **4px** di **tengah-kanan monitor utama** (tinggi ~250px, bukan *full-height* agar tidak bentrok dengan *scrollbar* / pojok layar).
  * Saat terbuka (*hover* 300ms): melebar ke **350px** dengan tinggi **~80% work-area layar** (*scroll* internal, tidak menabrak Taskbar).
  * Otomatis hitung ulang posisi saat monitor/resolusi/*DPI scaling* berubah. Tidak perlu deteksi aplikasi *fullscreen* khusus di versi awal.
* **Auto-Popup Wake/Unlock:** Otomatis muncul **15 detik** setiap kali layar menyala dari *sleep* atau Windows di-*unlock* (`WM_POWERBROADCAST` / `SessionSwitch`). Timer dijeda selama kursor berada di atas sidebar atau pengguna sedang mengetik.
* **Global Hotkey Cadangan:** `Alt + Shift + T` (menutup kembali saat ditekan lagi atau saat klik di luar sidebar).
* **System Tray Icon:** 4 menu minimal — *Buka/Tutup Sidebar*, *Sync Sekarang*, *Login Ulang Google*, dan *Quit*.

### B. Tampilan UI, Tasks per Project & Calendar
* **Prioritas Utama — Tasks per Project:**
  * Model data: **1 Google Task List = 1 Project** (tarik semua Task Lists di akun Google).
  * Ditampilkan sebagai **dropdown/accordion per project**; kondisi buka/tutup masing-masing project disimpan di `cache.json`.
  * Menampilkan semua tugas yang belum selesai (urutan: *overdue* & hari ini di atas, tanpa tanggal di bawah).
  * Tiap baris menampilkan **Judul + badge tanggal** (dan *subtasks* menjorok jika ada); *notes* tersembunyi dan tampil saat item diklik.
  * Umpan balik centang selesai: tugas **tercoret ~1 detik** lalu hilang dari daftar aktif.
* **Quick-Add Manual (1 Baris):**
  * Input 1 baris + pemilih project kecil (default ke project terakhir dipakai / `@default`).
  * Tekan `Enter` otomatis membuat tugas dengan *due date* **hari ini**.
* **Google Calendar (On-Demand):**
  * Menggunakan kalender utama (`primary`) untuk jadwal hari ini.
  * Tetap ikut di-*sync* di latar belakang ke `cache.json`, tetapi **tertutup secara default** dan hanya tampil saat diklik.

### C. Cache Lokal, Offline Write Queue & OAuth
* **Lokasi Data Runtime:** Semua file data disimpan di `%APPDATA%\SeeTaskReminder\` (`credentials.json`, `tokens.json`, `cache.json`) agar terpisah dari folder kode/Git.
* **Siklus Sync:**
  * Startup langsung membaca `cache.json` (tampil instan), lalu *sync* di latar belakang.
  * Auto-refresh setiap **2–3 menit** (**dijeda saat Windows *locked/sleep***, langsung *sync* otomatis saat *wake/unlock*).
  * Tersedia tombol kecil **Refresh** untuk *sync* manual kapan saja.
* **Offline Write Queue (FIFO):**
  * Mendukung 2 aksi saat offline: **tambah tugas baru** dan **centang selesai**.
  * Saat kembali online, antrean dikirim berurutan (*last-write-wins*; jika tugas yang dicentang sudah dihapus di server, item antrean dilewati tanpa dialog konflik).
  * *Edge case:* jika tugas yang baru dibuat saat offline langsung dicentang selesai sebelum sempat *sync*, item langsung dibatalkan/dihapus dari antrean.
* **Token OAuth Expired (7 Hari):** Saat token mode *Testing* kedaluwarsa, tampilkan banner kecil **"Sesi Google habis — Login ulang"** di bagian atas sidebar tanpa menghapus isi `cache.json` maupun antrean offline.

---

## 3. Arsitektur Modular (Meminimalkan Dampak Perubahan)
Struktur kode dibagi ketat per tanggung jawab agar saat menambah fitur atau memperbaiki bug, perubahan hanya menyentuh **1 file/modul** dan tidak merembet ke bagian lain:

```text
src-tauri/src/
├── lib.rs           # Wiring saja (register command, plugin, tray); tanpa logika bisnis
├── models.rs        # Kontrak tipe data internal (Project, TaskItem, CalendarEvent, OfflineOp, AppCache)
├── window_ctrl.rs   # Semua perilaku Win32/window: posisi tepi kanan, resize 4px↔350px, DPI, hotkey
├── power_watch.rs   # Deteksi sleep/wake/lock/unlock Windows -> trigger auto-popup & pause/resume sync
├── storage.rs       # Baca/tulis atomik cache.json & tokens.json di %APPDATA%, plus logika Offline Queue
├── google_auth.rs   # Alur OAuth2 lokal (credentials.json), refresh token, deteksi sesi 7 hari expired
└── google_api.rs    # Klien tipis Google Tasks & Calendar API (satu-satunya tempat yang tahu JSON Google)

src/
├── types.ts         # Tipe TypeScript yang selaras dengan models.rs
├── lib/
│   └── tauriApi.ts  # Satu-satunya gerbang invoke()/listen() ke Tauri (Fase 3: dummy, Fase 4: live API)
├── components/
│   ├── ProjectList.tsx     # Dropdown per project, daftar tugas, centang 1 detik, expand notes
│   ├── QuickAdd.tsx        # Input 1 baris + pemilih project
│   ├── CalendarDrawer.tsx  # Panel Calendar hari ini (tertutup default, buka saat diklik)
│   └── StatusBar.tsx       # Banner login ulang OAuth, indikator offline/antrean, tombol Refresh
└── App.tsx          # Komposisi layout & logika timer hover/auto-hide
```

**Keuntungan batas modul ini:**
* Transisi Fase 3 (data *dummy*) ke Fase 4 (Google API asli) cukup mengganti isi `lib/tauriApi.ts` dan menyambungkan command Rust—komponen UI tidak perlu dirombak.
* Bug jendela/DPI/hover terisolasi di `window_ctrl.rs`; bug sleep/unlock di `power_watch.rs`; bug sync/offline di `storage.rs` & `google_api.rs`.

---

## 4. Evaluasi Objektif (Plus vs Minus)

| Aspek | Kelebihan (Plus) | Risiko & Kekurangan (Minus) |
| :--- | :--- | :--- |
| **Performa & Biaya** | Sangat ringan di RAM; **nol biaya API AI** karena memanfaatkan langganan Claude/Antigravity via MCP. | Token login Google Cloud mode *Testing* otomatis kedaluwarsa setiap **7 hari** (wajib klik login ulang via banner). |
| **Proses Vibecoding** | Struktur modular membatasi *blast radius* saat AI mengedit kode. | *Compiler* Rust sangat ketat; AI rentan mencampur sintaks Tauri v1 vs v2 sehingga berisiko terjebak *error loop*. |
| **Perilaku Windows** | Resize fisik 4px↔350px + trigger tengah-kanan mencegah konflik klik di CAD/3D dan scrollbar. | *Update* Windows atau multi-monitor kompleks tetap berpotensi memengaruhi *event* wake/DPI. |
| **Maintenance** | Data tetap aman di Google + `cache.json` lokal sehingga tetap bisa dipakai saat offline. | *Offline write queue* menambah satu lapisan state lokal yang wajib diuji dengan baik. |

---

## 5. Peta Jalan Pengerjaan (5 Fase Bertahap)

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

### Fase 3: Bangun Cangkang UI & Perilaku Window (Data Dummy) — *(Sedang Berjalan)*
*Kerjakan satu sub-fitur per commit:*
1. Inisiasi proyek **Tauri v2** (React + TypeScript + Tailwind CSS) + `tauri-plugin-single-instance` dan tes `npm run tauri dev`.
2. Implementasi `window_ctrl.rs`: *frameless*, transparan, *always-on-top*, sembunyi dari Taskbar, System Tray (4 menu), resize fisik `4px ↔ 350px` di tengah-kanan, *hover* 300ms, dan hotkey `Alt + Shift + T`.
3. Implementasi `power_watch.rs`: deteksi *wake/unlock/lock* Windows + *auto-popup* 15 detik (dijeda saat hover/mengetik).
4. Implementasi UI (`ProjectList`, `QuickAdd`, `CalendarDrawer`, `StatusBar`) memakai data *dummy* lewat `lib/tauriApi.ts` + baca/tulis `cache.json` lokal di `storage.rs`.
* **Exit Strategy:** Batas waktu **2–3 hari** di Fase 3. Jika *error* kompilasi Rust/Tauri terlalu menghambat, migrasi konsep yang sama ke **Python (PySide6)**.

### Fase 4: Integrasi Data Google Asli & Offline Queue
1. Implementasi `google_auth.rs`: alur OAuth2 lokal dari `%APPDATA%\SeeTaskReminder\credentials.json`, simpan `tokens.json`, deteksi token 7 hari expired -> tampilkan banner login ulang.
2. Implementasi `google_api.rs`: tarik semua Google Task Lists + Calendar `primary` hari ini, lalu sambungkan ke `lib/tauriApi.ts`.
3. Aktifkan *auto-refresh* 2–3 menit (jeda saat *locked/sleep*, *sync* otomatis saat *wake/unlock*) + tombol Refresh manual.
4. Aktifkan *offline write queue* (FIFO untuk tambah & centang selesai, termasuk pembatalan tugas offline yang langsung dicentang).

### Fase 5: Build Permanen & Startup
1. Jalankan `npm run tauri build` untuk mengompilasi `.exe` mandiri.
2. Tekan `Win + R` -> ketik `shell:startup` -> letakkan *shortcut* `.exe` di folder tersebut agar otomatis berjalan saat Windows menyala.

---

## 6. Aturan Main Full Vibecoding
* **Pisahkan Chat Diskusi vs Chat Eksekusi:**
  * **Chat Diskusi:** khusus membahas ide, `/grill-me`, arsitektur, dan pemecahan masalah. Setiap keputusan final wajib dicatat ke `DEVELOPMENT.md` sebagai *source of truth*. Jangan menumpuk log *build/error* di chat ini.
  * **Chat Eksekusi (1 Chat = 1 Sub-Fitur / 1 Bug):** selalu mulai chat baru yang bersih per tugas. Awali dengan instruksi singkat:
    > *"Baca `DEVELOPMENT.md`. Gunakan Tauri v2. Kerjakan HANYA [nama sub-fitur/bug] pada modul [nama file]. Jangan ubah modul lain kecuali diperlukan."*
* **Wajib Git Commit per Sub-Fitur:** Lakukan `git commit` segera setelah satu sub-fitur berjalan agar bisa langsung *rollback* jika AI merusak kode di langkah berikutnya.
* **Satu Fitur per Prompt:** Jangan menggabungkan urusan UI, Win32 window, dan Google API dalam satu instruksi sekaligus.
* **Kunci Versi:** Selalu tegaskan penggunaan **Tauri v2** di awal setiap chat eksekusi.
