# Analisa Celah UX — See (Task Reminder)

## 1. Ringkasan Eksekutif
See native (`proto-d2d/` + `core/`, v0.7.0) sudah sangat ringan (~12–18 MB RAM idle) dan ergonomis untuk pengguna CAD/3D: tidak mencuri fokus, punya Quick Capture, Bento grid, dan antrean offline yang solid.
Namun, sebagai alat **pencegah lupa tugas**, aplikasinya masih terlalu pasif sepanjang hari kerja: setelah bangun pagi tidak ada pengingat aktif, tugas mendesak tenggelam di tab `Semua`, dan celah Google Tasks API (tanpa jam & tanpa pengulangan) belum dijembatani.
Beberapa alur krusial—pemasangan pertama, multi-monitor, penanganan error sinkronisasi, dan pembaruan aplikasi—masih menyembunyikan informasi atau memutus alur kerja pengguna non-coding.
Selain itu, ditemukan **6 bug/ketidaksesuaian spek nyata** di kode rilis (termasuk auto-hapus 7 hari yang tidak pernah berjalan dan klik notifikasi Windows yang mati).
Laporan ini memisahkan temuan UX terverifikasi (urut dampak), bug spek, 3 lompatan ambisius, serta hal yang sebaiknya tidak dibuat.

---

## 2. Temuan Celah UX (Urut Dampak)

1. **Pasif sepanjang hari kerja (pengingat hanya muncul saat Wake/Unlock)**
   - **Masalah:** Jika pengguna bekerja 4–6 jam nonstop di CAD tanpa mengunci laptop, See tidak pernah mengingatkan tugas "Hari ini" atau "Terlewat". Angka kecil di notch mudah diabaikan (*banner blindness*).
   - **Skenario:** Pagi pukul 08:30 laptop dibuka (panel muncul 15 dtk lalu tutup). Pukul 14:00 ada tenggat kirim revisi, tetapi karena laptop tidak pernah sleep, pengguna lupa sampai sore.
   - **Bukti:** `proto-d2d/src/app.rs:344-354` (auto-popup hanya di `Power::Resume`); `proto-d2d/src/features/notch/mod.rs:56-75` (angka statis tanpa pengingat berkala).
   - **Usulan:** Tambah pengingat waktu lokal opsional (mis. 09:00, 13:00, 16:30) atau *nudge* setelah X jam tidak membuka panel bila masih ada tugas Hari ini/Terlewat (hanya notifikasi/denyut notch, hormati Mode Fokus).
   - **Usaha:** M | **Risiko:** Terasa cerewet jika default terlalu sering; wajib mati saat Mode Fokus/fullscreen.

2. **Tidak ada tampilan "Hari Ini & Terlewat" — tugas mendesak tenggelam di tab `Semua`**
   - **Masalah:** Tab `Semua` mencampur tugas terlewat, hari ini, minggu depan, dan catatan tanpa tanggal berdasarkan urutan manual (`all_tab_order`). Tugas yang datang dari HP atau AI agent (MCP) mudah terkubur.
   - **Skenario:** Ada 14 kartu di tab `Semua`; 2 tugas terlewat berada di bagian bawah sehingga tidak terlihat saat mengintip panel singkat.
   - **Bukti:** `proto-d2d/src/features/cards/view.rs:120-131` (`all` hanya menyaring `!completed`, tanpa filter/pengelompokan urgensi).
   - **Usulan:** Tambah filter cepat atau tab pintar **Hari ini** (khusus `Terlewat` + `Hari ini`, paling mendesak di atas) atau opsi otomatis naikkan tugas `Terlewat` ke baris teratas tab `Semua`.
   - **Usaha:** S–M | **Risiko:** Menambah satu item di baris tab yang sempit (atasi dengan chip filter tipis).

3. **Pemasangan pertama & kondisi belum login membingungkan (tanpa onboarding)**
   - **Masalah:** Saat pertama jalan tanpa `tokens.json`, notch tampil hitam kosong tanpa angka (mudah tak terlihat). Saat dibuka, muncul bar merah `"Sesi Google berakhir"` + `"Login ulang"` dan kotak `"Belum ada tugas aktif"`, padahal pengguna belum pernah login.
   - **Skenario:** Pengguna pasang `See_0.7.0_x64-setup.exe`, bingung apakah aplikasi sudah jalan, lalu kaget melihat pesan merah seolah-olah rusak.
   - **Bukti:** `proto-d2d/src/features/header/mod.rs:350-353` (label selalu `"Sesi Google berakhir"`); `proto-d2d/src/features/cards/mod.rs:1975,2026-2055`; `proto-d2d/src/autostart.rs` (autostart mati saat pasang baru tanpa tawaran).
   - **Usulan:** Bedakan status belum pernah login (`!has_tokens`) vs sesi habis. Saat pertama jalan tanpa token, buka panel sekali dengan kartu sambutan: tombol besar **Masuk dengan Google**, ringkasan 3 pintasan utama, dan opsi centang Autostart.
   - **Usaha:** M | **Risiko:** Pastikan tidak muncul berulang jika file token sedang terkunci sementara.

4. **Tidak ada tombol "Pindah Semua Terlewat ke Hari Ini" (mencegah *alarm fatigue*)**
   - **Masalah:** Tugas terlewat dari kemarin harus di-snooze satu per satu. Pengguna yang sibuk akhirnya membiarkan 5 kartu tetap merah berhari-hari sampai kebal terhadap warna merah.
   - **Skenario:** Senin pagi ada 6 tugas terlewat dari Jumat. Merapikannya satu-satu butuh 12+ klik sehingga dilewati begitu saja.
   - **Bukti:** `proto-d2d/src/snooze.rs` & `proto-d2d/src/features/ctxmenu/mod.rs` hanya mendukung snooze per 1 kartu.
   - **Usulan:** Saat ada ≥2 tugas terlewat, tampilkan strip 1 baris (26px) di atas feed: `"N terlewat · Pindah ke Hari ini"` (1 klik, dengan Undo 4 dtk).
   - **Usaha:** M | **Risiko:** Menambah 1 baris tinggi overhead saat ada tugas terlewat.

5. **Terkunci di tepi kanan monitor utama (friksi di setup multi-monitor CAD)**
   - **Masalah:** Notch selalu ditempel ke monitor utama. Jika monitor kedua ada di kanan monitor utama, kursor sering kebablasan menyeberang monitor saat mencoba mengklik notch 22px.
   - **Skenario:** Pengguna CAD memakai 2 monitor (kiri = CAD utama, kanan = referensi). Notch terjepit di perbatasan tengah antar-layar, sulit dibidik.
   - **Bukti:** `proto-d2d/src/window.rs:151-169` (`MonitorFromPoint(0,0, MONITOR_DEFAULTTOPRIMARY)` & `SPI_GETWORKAREA`); `PROGRESS.md:20` (masih ditunda).
   - **Usulan:** Tambah pilihan **Monitor** (daftar monitor aktif via `EnumDisplayMonitors`) dan **Tepi (Kanan/Kiri)** di Pengaturan agar notch selalu di tepi terluar (*infinite edge*).
   - **Usaha:** M | **Risiko:** Harus fallback mulus ke monitor utama saat monitor eksternal dicabut.

6. **Quick Capture (`Alt+Shift+N`) tertinggal jauh dari Quick-Add panel**
   - **Masalah:** Tidak bisa ganti ke mode Catatan, tidak mendukung multi-baris (`Shift+Enter` diratakan jadi spasi), tidak ada saran `#kategori`, chip tanggal/bintang tidak bisa diklik untuk dibatalkan, dan jika belum login/belum ada kategori, jendela menutup diam-diam tanpa pesan.
   - **Skenario:** Di tengah CAD, pengguna tekan `Alt+Shift+N` untuk mencatat 3 poin revisi klien, tapi Enter/paste memadatkan semua baris jadi satu kalimat panjang dan selalu masuk sebagai To-Do hari ini.
   - **Bukti:** `proto-d2d/src/features/capture/mod.rs:47-53` (`normalize_line`), `124-126` (return `None` diam-diam), `253-286` (tanpa `f.hit` untuk chip tanggal/bintang).
   - **Usulan:** Tambah toggle To-Do/Catatan di baris bawah Quick Capture, buat chip tanggal/bintang bisa diklik untuk batal, dan tampilkan pesan jika belum login.
   - **Usaha:** S–M | **Risiko:** Menjaga Quick Capture tetap ringkas agar tidak menjadi duplikat panel penuh.

7. **Mode Fokus tidak terlihat statusnya saat panel terbuka**
   - **Masalah:** Pengguna mudah lupa bahwa Mode Fokus manual ("Sampai dimatikan" atau "1 jam") masih menyala, sehingga Wake popup tidak muncul berhari-hari. Mematikannya tersembunyi di tray atau `Ctrl+K`.
   - **Skenario:** Pengguna nyalakan Mode Fokus saat presentasi klien, lalu lupa mematikannya sampai besok.
   - **Bukti:** `proto-d2d/src/features/header/mod.rs` & `settings/mod.rs` tidak menampilkan status `data.dim`; hanya `notch/mod.rs:39` yang meredupkan opacity `0.45`.
   - **Usulan:** Tampilkan banner tipis saat Mode Fokus manual aktif (`"Mode Fokus aktif (sisa 42 mnt) · [Matikan]"`).
   - **Usaha:** S | **Risiko:** Nol (hanya muncul saat Mode Fokus manual menyala).

8. **Error sinkronisasi & login terlalu buram (alasan kegagalan disembunyikan)**
   - **Masalah:** Banner hanya menyebut `"1 perubahan gagal"` dan kartu hanya menampilkan titik merah 3px tanpa tooltip. Padahal `FailedOp.reason` sudah disimpan. Gagal login juga hanya menampilkan `"Gagal masuk"` tanpa penyebab (mis. timeout atau ditolak).
   - **Skenario:** Pengguna melihat `"1 perubahan gagal"`, bingung harus tekan *Coba lagi* atau *Buang* karena tidak tahu apa yang salah.
   - **Bukti:** `proto-d2d/src/features/header/mod.rs:354-362`; `cards/mod.rs:1321-1327` (titik merah tanpa `f.tip`); `sync.rs:519-527` (membuang pesan error `google_auth`).
   - **Usulan:** Tampilkan alasan singkat (diterjemahkan ke bahasa awam) di tooltip titik merah kartu/banner gagal, serta toast penyebab saat login gagal.
   - **Usaha:** S | **Risiko:** Pesan mentah Google API perlu dipetakan agar tidak penuh istilah teknis.

9. **Pencarian (`Ctrl+K`) mengabaikan subtask & tidak punya aksi langsung**
   - **Masalah:** Subtask tidak ikut dicari di `Ctrl+K`, padahal detail penting (nama file, item belanja, poin revisi) sering ada di subtask. Hasil pencarian juga hanya bisa lompat ke kartu, belum bisa langsung centang.
   - **Skenario:** Pengguna cari `"kusen"` (tersimpan di subtask kartu `"Revisi Rumah A"`), hasil `Ctrl+K` kosong `"Tidak ada tugas yang cocok"`.
   - **Bukti:** `proto-d2d/src/features/palette/mod.rs:75-81` (menyaring keluar semua `parent_id`), `95` (hanya `Action::ShowTask`).
   - **Usulan:** Cocokkan query juga ke judul subtask milik kartu induk (tampilkan teks subtask cocok di baris kedua hasil), plus `Shift+Enter` untuk langsung tandai selesai.
   - **Usaha:** S | **Risiko:** Rendah (tetap dibatasi 12 hasil).

10. **Pengaturan sistem penting tersembunyi di menu tray (tidak ada di halaman Pengaturan)**
    - **Masalah:** Di Windows 11, ikon tray sering masuk panah overflow `^`. Pengguna non-coding mencari opsi Autostart, Cek Update, Reset Notch, dan Login Ulang di tombol gerigi **Pengaturan**, tapi di sana hanya ada 4 opsi tampilan.
    - **Skenario:** Setelah update ke v0.7.0, pengguna buka Pengaturan untuk cek versi & menyalakan autostart, tidak menemukannya.
    - **Bukti:** `proto-d2d/src/features/settings/mod.rs:54-69` (hanya Tema, Buka panel, Animasi, Zoom) vs `tray.rs:212-227`.
    - **Usulan:** Tambah kartu kedua/ketiga di Pengaturan: toggle Autostart, tombol *Cek Update (vX.Y.Z)*, *Reset posisi notch*, dan *Login ulang Google*.
    - **Usaha:** S | **Risiko:** Halaman pengaturan sedikit lebih panjang (sudah bisa di-scroll).

11. **Alur update pakai `MessageBoxW` yang mencuri fokus, tanpa progres unduh, & tanpa cek draf**
    - **Masalah:** Klik *Cek Update* memunculkan kotak dialog Win32 klasik `MB_TOPMOST | MB_SETFOREGROUND`, saat mengunduh (hingga 50 MB) tidak ada indikator progres, dan saat pemasangan dimulai (`UpdateNote::Quit`) app langsung tutup tanpa menyimpan/memperingatkan draf yang sedang diketik.
    - **Skenario:** Pengguna klik "Ya" untuk update, layar diam beberapa detik tanpa progres (mengira macet), lalu app menutup saat masih ada draf di Quick-Add.
    - **Bukti:** `proto-d2d/src/update.rs:141-178` (`MessageBoxW`, `BUSY` diam-diam return); `app.rs:161-165` (`Quit` tidak memanggil `finish_edit`).
    - **Usulan:** Pindahkan status & tombol update ke banner in-panel (tersedia → mengunduh → siap restart) dan tahan/simpan draf sebelum keluar.
    - **Usaha:** M | **Risiko:** Pastikan notifikasi tray tetap bisa membuka panel untuk memicu update.

12. **Statistik & review mingguan terlalu tipis (pil `✓ N` di header statis)**
    - **Masalah:** Header hanya menampilkan `✓ N` (selesai hari ini) tanpa tooltip dan tanpa hitungan 7 hari terakhir, padahal data `completed_at` 7 hari sudah ada di `cache.tasks`.
    - **Skenario:** Jumat sore pengguna ingin melihat progres seminggu sebelum evaluasi bersama AI agent; tidak ada ringkasan cepat selain menghitung manual di tab Selesai.
    - **Bukti:** `proto-d2d/src/features/header/mod.rs:176-195` (tanpa `f.hit`/`f.tip`); `data.rs:422-455` (hanya `done_today`).
    - **Usulan:** Tambah tooltip pada pil `✓ N` (`"N selesai hari ini · M selesai 7 hari terakhir · K terlewat"`) dan klik pil langsung membuka tab `Selesai`.
    - **Usaha:** S | **Risiko:** Nol.

13. **Subtask baru tidak tampil instan & bintang Quick-Add menggusur bintang lama secara diam-diam**
    - **Masalah:** Menambah subtask lewat menu kartu menunggu respons Google API dulu (0.5–1.5 dtk), membuat pengguna mengira Enter tidak masuk. Selain itu, mengetik `!` di Quick-Add saat sudah ada 3 bintang langsung menggusur bintang terlama tanpa pemberitahuan atau Undo.
    - **Skenario:** Pengguna tambah subtask saat internet lambat → tak muncul → tekan Enter lagi → jadi dobel. Atau tugas penting di Fokus hari ini hilang tanpa sadar.
    - **Bukti:** `proto-d2d/src/main.rs:212-243` (tanpa optimistik lokal); `sync.rs:289-307` (`ids.drain(..drop)` di worker tanpa toast/Undo; tercatat juga di `PROGRESS.md:20`).
    - **Usulan:** Tampilkan subtask baru secara optimistik (seperti `add_pending`) dan beri toast Undo saat `!` menggusur bintang lama.
    - **Usaha:** S | **Risiko:** Perlu pemetaan ID sementara saat sync tiba.

---

## 3. Bug & Ketidaksesuaian Spek yang Terasa Pengguna

1. **Auto-hapus 7 hari di tab Selesai TIDAK PERNAH BERJALAN:** `proto-d2d/src/sync.rs:479` selalu memanggil `google_api::sync_google_data(false)` (`prune_completed = false`), padahal UI menulis `"Auto-hapus 7 hari setelah selesai"` (`cards/mod.rs:1825`) dan menampilkan badge `{days}h` (`cards/mod.rs:880-895`). Tugas selesai menumpuk selamanya di Google Tasks.
2. **Klik notifikasi Windows (Wake & Update) tidak melakukan apa-apa:** `proto-d2d/src/tray.rs:51-56` hanya menangani `WM_LBUTTONUP`/`WM_RBUTTONUP` dan mengabaikan `NIN_BALLOONUSERCLICK` (`0x0405`), sehingga klik toast Wake tidak membuka panel (melanggar spek Fase 10.4) dan klik toast Update tidak memulai cek update.
3. **Titik perubahan eksternal (F7) & banner hitung mundur Wake 15 dtk + tombol "Tahan" hilang di native:** `data.rs:193-210` sudah menghitung `data.changed`, tapi `notch/mod.rs:23-90` tidak pernah menggambar titiknya. Begitu juga saat Wake (`app.rs:344-354`), `header/mod.rs` tidak menampilkan hitung mundur 15 dtk atau tombol `Tahan`.
4. **Hotkey buka panel tidak konsisten dengan spek:** `proto-d2d/src/system.rs:119-128`, `tray.rs:212`, dan `settings/mod.rs:38` memakai `Alt+Shift+Y`, sedangkan `DEVELOPMENT.md` (Bagian 2.A & Fase 15) menyebut `Alt+Shift+T`.
5. **Notifikasi update harian tidak menghormati Mode Fokus manual:** `proto-d2d/src/update.rs:192` hanya mengecek `!system::fullscreen_busy()`, bukan `behavior.focus_active`, sehingga balon update tetap muncul saat Mode Fokus manual aktif.
6. **Batas karakter judul subtask terpotong 256 & sisa nama "See Task":** `proto-d2d/src/editor.rs:35` membatasi `Mode::Single` ke 256 karakter (spek & `main.rs:64`: 1024); halaman browser setelah login di `core/src/google_auth.rs:340-346` masih menyebut `"See Task"` (bukan `"See"`).

---

## 4. 3 Ide Ambisius (Mencegah Lupa Tugas Tanpa Beban RAM/Biaya AI)

1. **Pengingat Jam & Tugas Berulang Lokal (Menjembatani Batas Google Tasks API)**
   Google Tasks API v1 membuang jam dari `due` (`core/src/google_api.rs:213-227`) dan tidak punya fitur pengulangan. See bisa mengenali token jam alami di judul/catatan (mis. `@14:00` atau `jam 14:00`, tetap terbaca normal di HP) dan aturan pengulangan lokal (`tiap hari`, `tiap Senin`, disimpan di `cache.json`). Saat jam tiba (di luar fullscreen/Mode Fokus), notch berdenyut lembut + notifikasi Windows 1 klik (*Selesai / Tunda 30 mnt*). Saat tugas rutin dicentang, See otomatis membuatkan tugas berikutnya di Google Tasks. *Beban RAM: ~0 MB (hanya 1 timer 1 menit di Win32).*
2. **Ritual Pagi/Tutup Hari + Tautan Konteks File CAD Otomatis**
   - **Pagi (unlock pertama hari itu):** tampilan ringkas 10 detik untuk memilih maks. 3 **Fokus Hari Ini** dari tugas Terlewat + Hari Ini.
   - **Tutup Hari (jam pulang yang dipilih):** satu kartu ringkasan `"✓ X selesai · Y tersisa — pindahkan ke besok?"` agar esok hari dimulai bersih.
   - **Khusus CAD/3D:** di Quick Capture (`Alt+Shift+N`), tombol 1-klik **"Sematkan nama jendela aktif"** (baca judul jendela `capture_prev` via `GetWindowTextW`) agar catatan revisi langsung memuat nama file proyek CAD tanpa mengetik ulang.
3. **Notch Kontekstual (*Ambient Awareness* Tanpa Buka Panel)**
   Notch 22px adalah satu-satunya elemen yang selalu terlihat saat kerja CAD. Tambah mikro-sinyal tenang: (a) titik penanda saat AI agent (MCP) atau HP menambah/mengubah tugas (F7); (b) 3 titik mini progres **Fokus Hari Ini** di bawah angka; dan (c) *preview tooltip* 1 baris saat kursor diam sebentar di notch (mis. `"Fokus: Kirim denah lt.2 · 2 terlewat"`) sehingga pengguna bisa mengingat prioritas tanpa membuka panel 368px.

---

## 5. Yang Sebaiknya TIDAK Dibuat

- **Swipe kartu & screen reader:** sudah resmi ditolak pemilik (`DEVELOPMENT.md` & `PROGRESS_ARCHIVE.md`).
- **Panel Google Calendar di dalam sidebar:** sudah sengaja dihapus (Fase 6.2 & v0.7.0) agar fokus penuh pada tugas dan lingkup izin Google OAuth tetap minimal.
- **Fitur AI chat / ringkasan AI berbayar di dalam app:** melanggar batas nol biaya API; perencanaan mingguan sudah efektif lewat AI agent + MCP langsung ke Google Tasks.
- **Editor rich-text / markdown / lampiran gambar:** Google Tasks hanya mendukung `notes` teks polos; format tambahan merusak tampilan di HP dan membebani RAM.
- **Hack metadata JSON di dalam `notes` untuk sinkronisasi urutan/warna lintas perangkat:** mengotori catatan yang dibuka di HP/browser; simpan metadata UI tetap lokal di `cache.json`.
