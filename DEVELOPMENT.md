# Spesifikasi & Peta Jalan Proyek: Windows Edge-Docked Task Sidebar

> **Status Terkini:** Fase 1–4 selesai; **Fase 5 (UI/UX Overhaul & Peek Workflow) siap dikerjakan** (lihat [`PROGRESS.md`](PROGRESS.md) untuk daftar centang detail).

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
  * Saat tertutup: **notch pill ramping hitam (`#16171a`) berukuran badan `22×116px`** (jendela Win32 `22×144px` untuk memberi ruang **ujung *concave fillet* `14px` atas & bawah** agar menyatu mulus ke tepi kanan monitor utama tanpa terpotong), menampilkan **ikon solid** + **angka jumlah task aktif** (`04`, hilang jika 0) berteks terang `#ecece8`. Saat sidebar terbuka, **notch disembunyikan**.
  * Saat terbuka (hover 300ms tanpa curi fokus, klik notch, atau `Alt+Shift+T`): drawer melebar ke **`368px`** dengan **gap mengambang `10px`** dari tepi kanan layar dan tinggi **~80% work-area layar** (*scroll* internal, tidak menabrak Taskbar).
  * Otomatis hitung ulang posisi saat monitor/resolusi/*DPI scaling* berubah. Tidak perlu deteksi aplikasi *fullscreen* khusus di versi awal.
* **Aturan Prioritas 4 Mode Buka/Tutup (Intip Tanpa Klik, Auto-Close & Pin):**
  1. **Hover notch (Peek):** membuka sidebar **tanpa mencuri fokus** (`focus_on_open = false`) sehingga bisa langsung melirik task tanpa mengklik apa pun; otomatis menutup lagi **~1.5 detik** setelah kursor keluar dari sidebar (dijeda saat mengetik).
  2. **Klik di dalam sidebar / Hotkey `Alt + Shift + T`:** mengambil fokus normal; menutup saat klik di luar (*blur*), mouse keluar 1.5 detik (kecuali mengetik), atau hotkey ditekan lagi.
  3. **Auto-Popup Wake/Unlock:** otomatis muncul **15 detik** setiap kali layar menyala dari *sleep* atau Windows di-*unlock* (`WM_POWERBROADCAST` / `SessionSwitch`). Timer dijeda selama kursor berada di atas sidebar atau pengguna sedang mengetik.
  4. **Mode Pin Aktif:** mengabaikan semua auto-close (*mouse leave*, *blur*, dan timer wake) sampai Pin dimatikan / klik Tutup / `Alt + Shift + T`.
* **System Tray Icon:** 4 menu minimal — *Buka/Tutup Sidebar*, *Sync Sekarang*, *Login Ulang Google*, dan *Quit*.

### B. Tampilan UI, Dark Bento Grid, Notes/To-Do & Completed Cleanup
* **Header Bento Ringkas & Ikon Solid Lingkaran:**
  * Baris atas memakai grid Bento 2 modul tanpa judul aplikasi (ukuran diperkecil agar hemat ruang): **kiri** (tanggal hari ini + indikator status sinkron/offline ringkas); **kanan** berisi **3 tombol ikon solid berbingkai lingkaran (`rounded-full`)** (`Refresh`, `Pin`, `Tutup`) lengkap dengan tooltip.
  * Slot banner ringkas di bawah header untuk **Wake 15s** (hitung mundur + tombol `Tahan`) dan **Sesi Google habis · Login ulang** (token OAuth 7 hari).
  * **Tanpa panel Calendar** di dalam sidebar agar fokus penuh pada Catatan & To-Do.
* **Baris Kategori Dinamis + Tab `Completed` Pipih:**
  * Menampilkan tile **`Semua`** diikuti setiap **Google Task List** secara dinamis, **teks saja tanpa ikon**; **semua kotak kategori diberi warna** *muted pastel* masing-masing (persisten di `projectColors` pada `cache.json`, dapat diubah lewat klik kanan kotak kategori).
  * Di paling kanan terdapat **kategori `Completed Task` berukuran pipih** yang hanya menampilkan **ikon centang** (tanpa teks).
* **Feed Bento Grid 2 Kolom (Checklist Catatan, Subtask & Right-Click Menu):**
  * **100% Google Tasks** sebagai *single source of truth*, dengan **warna setiap kartu mengikuti warna kategori/project-nya** agar langsung terbaca di tab `Semua`:
    * **Kartu Catatan (`Note`, `col-span-2`):** item dengan `notes`. Memiliki **tombol checklist** di kiri atas, label kategori, judul, isi catatan, **subtasks interaktif** (centang & tombol `×` hapus satuan saat hover/focus), serta tombol lingkaran solid `Copy` dan `Trash` saat hover/focus.
    * **Kartu To-Do (`Task`, `col-span-1`):** item tanpa `notes`. Memiliki checklist + judul + **subtasks interaktif** (centang & hapus satuan) + badge tanggal ringkas (`Hari ini`/`Terlewat`) + label kategori, serta tombol `Trash` saat hover/focus.
  * **Right-Click Context Menu & Inline Subtask:** klik kanan pada kartu mana pun membuka menu aksi cepat (*Tandai Selesai / Kembalikan*, *Tambah Subtask*, *Salin Teks*, *Hapus*). Klik *Tambah Subtask* memunculkan **input inline tipis di dalam kartu** (*auto-focus*, `Enter` langsung simpan & kosongkan input untuk tambah beruntun, `Esc` atau klik di luar untuk tutup).
  * **Auto-Delete 7 Hari & Manual Delete:** item di tab `Completed Task` otomatis dihapus permanen dari Google Tasks hanya jika memiliki timestamp `completed` valid > **7 hari** dan sedang online/terautentikasi; juga bisa dihapus manual kapan saja (+ banner **Undo 3 detik** untuk penghapusan item aktif).
  * **Complete dengan Overlay Ikon Undo 3 Detik di Kartu:** saat Catatan atau To-Do dicentang selesai di daftar aktif, kartu **tidak langsung hilang** — seluruh kartu diblok overlay gelap dengan **ikon Undo besar (tanpa teks, berwarna sesuai warna kartu)** selama **3 detik** (klik di mana saja pada kartu tersebut untuk membatalkan) sebelum dipindahkan ke `Completed Task` dan dikirim ke Google Tasks.
  * **Quick-Add Multi-Mode (`Catatan` / `To-Do`) + Multi-Baris & Indikator Target Project:**
    * Saat berada di tab kategori spesifik, otomatis masuk ke kategori tersebut; saat berada di tab `Semua`/`Completed`, tampil **pill target project berwarna** (klik untuk mengganti list tujuan, default ke list terakhir dipakai / `@default`).
    * **Mode To-Do:** 1 baris = To-Do biasa (*due date* hari ini); jika multi-baris (`Shift + Enter`), baris 1 = judul *parent task* dan baris ke-2 dst (otomatis *strip* awalan `"- "` / `"* "`) dibuat sebagai **subtasks** di Google Tasks.
    * **Mode Catatan:** `Enter` kirim, `Shift + Enter` buat baris baru (baris 1 = `title`, sisanya = `notes`; jika 1 baris: 4–5 kata pertama = `title` dan seluruh teks = `notes`, tanpa *due date*).
  * **Backend Google Tasks (`google_api.rs` & Offline Queue):** dukung parameter `parent` dan `notes` pada `create_task`, `showCompleted=true` + timestamp `completed` pada sync, serta auto-delete aman untuk item selesai > 7 hari.
  * **Animasi Smooth:** indikator hover halus di notch saat 300ms *charging*, transisi *cross-fade/glide* notch-ke-panel, serta animasi masuk bertahap (*staggered*) pada tiap kartu Bento hanya saat buka panel/ganti tab/tambah baru (`prefers-reduced-motion`-safe).

### C. Cache Lokal, Offline Write Queue & OAuth
* **Lokasi Data Runtime:** Semua file data disimpan di `%APPDATA%\SeeTaskReminder\` (`credentials.json`, `tokens.json`, `cache.json`) agar terpisah dari folder kode/Git.
* **Siklus Sync:**
  * Startup langsung membaca `cache.json` (tampil instan), lalu *sync* di latar belakang.
  * Auto-refresh setiap **2–3 menit** (**dijeda saat Windows *locked/sleep***, langsung *sync* otomatis saat *wake/unlock*).
  * Tersedia tombol ikon **Refresh** untuk *sync* manual kapan saja.
* **Offline Write Queue (FIFO):**
  * Mendukung **3 aksi** saat offline: **tambah tugas baru** (`createTask`), **centang selesai** (`completeTask`), dan **hapus permanen** (`deleteTask`).
  * Saat kembali online, antrean dikirim berurutan (*last-write-wins*; jika tugas yang dicentang/dihapus sudah hilang di server / 404, item antrean dilewati tanpa dialog konflik).
  * *Edge case:* jika tugas yang baru dibuat saat offline langsung dicentang selesai **atau dihapus** sebelum sempat *sync*, item langsung dibatalkan/dihapus dari antrean lokal.
* **Token OAuth Expired (7 Hari):** Saat token mode *Testing* kedaluwarsa, tampilkan banner kecil **"Sesi Google habis — Login ulang"** di bagian atas sidebar tanpa menghapus isi `cache.json` maupun antrean offline.

---

## 3. Arsitektur Modular (Meminimalkan Dampak Perubahan)
Struktur kode dibagi ketat per tanggung jawab agar saat menambah fitur atau memperbaiki bug, perubahan hanya menyentuh **1 file/modul** dan tidak merembet ke bagian lain:

```text
src-tauri/src/
├── lib.rs           # Wiring saja (register command, plugin, tray); tanpa logika bisnis
├── models.rs        # Kontrak tipe data internal (Project, TaskItem, CalendarEvent, OfflineOp, AppCache)
├── window_ctrl.rs   # Semua perilaku Win32/window: notch 20px↔350px, DPI, focus-optional expand, Pin, hotkey
├── power_watch.rs   # Deteksi sleep/wake/lock/unlock Windows -> trigger auto-popup & pause/resume sync
├── storage.rs       # Baca/tulis atomik cache.json & tokens.json di %APPDATA%, projectColors, plus Offline Queue
├── google_auth.rs   # Alur OAuth2 lokal (credentials.json), refresh token, deteksi sesi 7 hari expired
└── google_api.rs    # Klien tipis Google Tasks & Calendar API (termasuk create/complete/delete)

src/
├── types.ts         # Tipe TypeScript yang selaras dengan models.rs
├── lib/
│   └── tauriApi.ts  # Satu-satunya gerbang invoke()/listen() ke Tauri
├── components/
│   ├── ProjectList.tsx     # Kotak project berwarna + preset picker, daftar tugas, centang/hapus+Undo, animasi mikro
│   ├── QuickAdd.tsx        # Input 1 baris + pemilih project
│   ├── CalendarDrawer.tsx  # Panel Calendar hari ini (tertutup default, buka saat diklik, icon-first)
│   └── StatusBar.tsx       # Top-bar 1 baris icon-first (status ringkas + Refresh/Pin/Tutup) & banner OAuth/error
└── App.tsx          # Komposisi layout, notch+badge, Hybrid Liquid Morph, dan logika timer hover/auto-close/Pin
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
| **Perilaku Windows** | Resize fisik notch 20px↔350px + Hybrid CSS Liquid Morph + *opaque glass* CSS tanpa DWM Acrylic mencegah konflik klik CAD/3D dan menjaga beban GPU tetap nol. | *Update* Windows atau multi-monitor kompleks tetap berpotensi memengaruhi *event* wake/DPI. |
| **Maintenance** | Data tetap aman di Google + `cache.json` lokal sehingga tetap bisa dipakai saat offline. | *Offline write queue* menambah satu lapisan state lokal yang wajib diuji dengan baik. |

---

## 5. Peta Jalan Pengerjaan (7 Fase Bertahap)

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

### Fase 5: UI/UX Overhaul & Peek Workflow — *(Siap Dikerjakan)*
*Kerjakan satu sub-fitur per commit:*
1. **5.1 Notch, Peek Tanpa Curi Fokus, Auto-Close 1.5s & Pin** (`window_ctrl.rs`, `tauriApi.ts`, `App.tsx`): ganti strip `4px × 250px` menjadi notch `~20px × ~88px` + badge angka *overdue + hari ini*; dukung `expand_sidebar(focus)` agar hover tidak mencuri fokus; tambah auto-close 1.5 detik saat mouse keluar (jeda saat mengetik) dan mode Pin yang menahan semua auto-close.
2. **5.2 Opaque Glass, Hybrid Liquid Morph & Top-Bar Icon-First** (`package.json` `lucide-react`, `App.css`, `App.tsx`, `StatusBar.tsx`, `QuickAdd.tsx`, `CalendarDrawer.tsx`): hapus judul *"See Task"*, gabungkan header + status menjadi 1 baris tipis *icon-first* (Refresh, Pin, Tutup), terapkan *CSS Opaque/Smoked Glass*, dan animasi *Hybrid Snap + CSS Liquid Morph* dari titik tengah notch saat buka & tutup.
3. **5.3 Kotak Project Berwarna** (`models.rs`, `storage.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `ProjectList.tsx`): simpan `projectColors` di `cache.json` lewat command targeted `set_project_color`; ubah tiap section project menjadi kotakan/card berwarna dengan popover palet 6–8 warna preset dari titik warna di header kotak.
4. **5.4 Task Trash + Undo 3 Detik + Animasi Mikro** (`models.rs`, `storage.rs`, `google_api.rs`, `lib.rs`, `types.ts`, `tauriApi.ts`, `ProjectList.tsx`, `App.tsx`): tambah endpoint `DELETE` Google Tasks & operasi `deleteTask` di FIFO offline queue (termasuk pembatalan task offline yang langsung dihapus); tombol ikon tong sampah saat hover baris dengan 1-klik animasi buang + banner **Undo 3 detik** sebelum commit; serta animasi mikro halus untuk *add*, *done*, dan *trash*.

### Fase 6: Dark Bento Grid & Notes Overhaul — *(Siap Dikerjakan — Hasil `/grill-me`)*
*Kerjakan satu sub-fitur per commit:*
1. **6.1 Notch Hitam Ramping (`22×144` inkl. Concave Fillets) & Floating Gap `10px`** (`window_ctrl.rs`, `tauri.conf.json`, `tauriApi.ts`, `App.tsx`): ubah ukuran collapsed window menjadi `22×144` (`22×116` badan notch hitam `#16171a` + `14px` concave fillets atas-bawah, ikon solid + angka task aktif), sembunyikan notch saat panel terbuka, ubah expanded width menjadi `378px` (`368px` panel + `10px` gap mengambang), dan tambah animasi charging hover 300ms + glide transisi smooth.
2. **6.2 Dark Bento Layout, Checklist Catatan, Subtask, Right-Click Menu & Tab `Completed` (Auto-Delete 7 Hari)** (`models.rs`, `google_api.rs`, `storage.rs`, `App.css`, `App.tsx`, `StatusBar.tsx`, `ProjectList.tsx`): tema Dark Bento borderless/shadowless (`#16171a`, `gap-1.5`), header ringkas (hapus judul app + hilangkan Calendar), tombol ikon solid lingkaran, kategori teks-only berwarna + tab `Completed` pipih (ikon centang saja) di paling kanan, checklist di setiap catatan, subtask interaktif, right-click context menu, staggered card animations, dan auto-delete item selesai > 7 hari + hapus manual.
3. **6.3 Quick-Add Multi-Mode (`Note` vs `To-Do`), Inline Subtask & Multi-Line `Shift+Enter`** (`QuickAdd.tsx`, `ProjectList.tsx`, `App.tsx`, `google_api.rs`, `storage.rs`, `tauriApi.ts`): toggle mode Catatan/To-Do (tombol lingkaran solid), `Enter` kirim, `Shift+Enter` baris baru (Catatan: baris 1 = judul, sisanya = `notes` atau 4–5 kata pertama; To-Do: baris 1 = *parent task*, baris 2+ *strip* `"- "`/`"* "` = subtasks via `parent`), input inline subtask di dalam kartu (`Enter` beruntun, `Esc`/klik luar tutup), serta unit test parser & auto-delete 7 hari.

### Fase 7: Build Permanen & Startup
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
