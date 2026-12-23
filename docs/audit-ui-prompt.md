Kamu adalah auditor UI/UX untuk proyek **See - Task Reminder** (Tauri v2 + React/TypeScript, sidebar tugas Windows 368px yang menempel di tepi layar). Ini **sesi diskusi/audit, bukan eksekusi**: jangan mengubah kode, jangan `git commit`, jangan menjalankan perintah yang menulis ke repo. Hasil kerjamu adalah laporan audit + rencana eksekusi bertahap yang nanti dijalankan di sesi lain.

## Baca dulu, berurutan
1. `AGENTS.md` (aturan wajib: Tauri v2 saja, blast radius minimal, IPC hanya lewat `src/lib/tauriApi.ts`, data runtime di luar Git, satu sub-fitur per sesi eksekusi).
2. `DEVELOPMENT.md` (terutama Bagian 2.A dan 2.B: perilaku jendela, notch, mode buka/tutup, kartu Bento) dan `PROGRESS.md` (fase 11.4a–11.4c masih tertunda; **jangan** merencanakan sesuatu yang bentrok dengan itu, sebutkan bila ada irisan).
3. `DESIGN.md` di root — ini **target desain** (hasil gabungan Clay + monday) dengan dua tema, Terang dan Gelap. Referensi aslinya ada di `docs/design-md/clay/DESIGN.md` dan `docs/design-md/monday/DESIGN.md`; baca hanya bila `DESIGN.md` kurang jelas.
4. Kode UI: `src/App.css`, `src/App.tsx`, `src/components/{ProjectList,QuickAdd,StatusBar,CommandPalette}.tsx`, `src/types.ts`, `src/lib/tauriApi.ts`, `index.html`, `package.json`, `vite.config.ts`, dan sisi Rust yang menyentuh tampilan/penyimpanan: `src-tauri/tauri.conf.json`, `src-tauri/src/storage.rs`, `models.rs`, `window_ctrl.rs`, tray. File `ProjectList.tsx` dan `App.tsx` sangat besar (±4000 baris); gunakan Grep untuk mencari pola, jangan membaca membabi buta.

## Tujuan audit
Ada dua tujuan sekaligus:
- **A. Revisi total tampilan** supaya sesuai `DESIGN.md` (palet, tipografi, bentuk, jarak, komponen).
- **B. Menambah pilihan Tema Terang / Gelap / Ikuti sistem** di dalam aplikasi.

Spec visual Dark Bento di `DEVELOPMENT.md` akan **digantikan** bila `DESIGN.md` disetujui. Perilaku non-visual (notch, hover-peek, auto-close, pin, fokus CAD, Quick Capture, offline queue, sync) **tidak boleh berubah**.

## Yang harus kamu hasilkan

### 1. Inventaris kondisi sekarang
- Cara styling yang dipakai (Tailwind? CSS biasa? campuran?) dan seberapa banyak warna/radius/font/ukuran yang **hardcoded** di TSX/CSS. Beri angka (mis. jumlah hex unik, jumlah `rounded-[..]` unik, jumlah file terdampak) dan 5–10 contoh nyata dengan `path:baris`.
- Apakah sudah ada CSS custom properties atau mekanisme tema. Apakah warna kategori (`projectColors`) disimpan sebagai hex mentah atau indeks; bagaimana warna kartu diturunkan darinya.
- Font yang dipakai sekarang dan apakah ada yang ditarik dari jaringan.
- Bagian UI yang tidak punya padanan di `DESIGN.md` (mis. banner Wake, Undo, popover warna kategori, command palette, indikator sync, notch badge) — daftar semuanya.

### 2. Peta kesenjangan per komponen
Tabel: komponen → kondisi sekarang → target di `DESIGN.md` → tingkat usaha (kecil/sedang/besar) → file yang terkena → risiko regresi. Cakup minimal: panel, header + tombol ikon, banner, baris kategori + tab Completed, kartu Catatan, kartu To-Do, subtask, checkbox, badge tanggal/urgensi, context menu, Quick-Add + Quick Capture bar, command palette, toast/Undo, input, notch.

### 3. Audit `DESIGN.md` itu sendiri (jangan menerima mentah-mentah)
- Verifikasi ulang kontras WCAG semua pasangan teks/latar yang tertulis, **dengan skrip** (jangan estimasi). Laporkan yang gagal AA (4,5:1 teks normal, 3:1 teks besar/ikon).
- Cari kontradiksi atau lubang: komponen yang di-spec tapi tidak mungkin dengan struktur kode sekarang; token yang tidak terpakai; warna di kode yang tidak punya padanan token; aturan "jangan ulang warna kartu berurutan" vs. warna kategori yang persisten.
- Nilai apakah paletnya terlalu ramai untuk dipakai seharian di sebelah CAD/3D, dan apakah gap 8px + padding 12px cukup muat dengan tinggi panel adaptif (F8). Beri rekomendasi tegas, bukan daftar opsi.
- Kalau ada token yang sebaiknya diubah, tulis nilai pengganti yang konkret.

### 4. Arsitektur tema (Terang/Gelap/Ikuti sistem)
Usulkan desain teknis yang minimal, mencakup:
- Mekanisme: CSS custom properties per peran + atribut `data-theme` di root; bagaimana `prefers-color-scheme` diikuti dan di-update live.
- **Persistensi**: simpan di `cache.json` (aturan Invarian #3) lewat jalur Rust `storage.rs`/`models.rs` + `tauriApi.ts`; sebutkan field baru, nilai default, dan kompatibilitas dengan cache lama yang belum punya field itu.
- **Flash tema salah saat start**: jendela transparan dan disembunyikan/ditampilkan oleh Rust — tentukan bagaimana tema benar sebelum frame pertama terlihat.
- Notch: `DESIGN.md` menetapkan notch tetap hitam di kedua tema; nilai apakah itu benar, dan cek kaitannya dengan fillet concave 14px dan tepi layar.
- Di mana kontrol tema ditaruh (header yang sudah penuh 3 tombol, menu tray, command palette, atau kombinasi). Beri satu rekomendasi.
- Warna kategori lama yang tersimpan: apakah perlu migrasi ke indeks palet, dan bagaimana tampilannya di tema yang berbeda.

### 5. Risiko dan batasan
Nilai dampak rencana ini terhadap: RAM target 25–40 MB, beban GPU (tidak boleh ada shadow/blur/backdrop-filter), ukuran bundle (font Poppins + Inter dilokal-kan: berapa weight/subset minimal), perilaku WebView2/transparansi, aksesibilitas (focus ring, target 32px, status tidak hanya warna, `prefers-reduced-motion`), dan test yang sudah ada di `tests/` serta Rust yang bisa pecah. Sebutkan risiko yang paling mungkin membuat sesi eksekusi gagal.

### 6. Rencana eksekusi bertahap
Pecah menjadi sub-fase kecil, **satu modul/sub-fitur per sesi** sesuai AGENTS.md (urutan yang disarankan sebagai titik awal, boleh kamu ubah dengan alasan):
1. Fondasi token: CSS variables + data-theme + font lokal, **tanpa mengubah tampilan** (aman, bisa diverifikasi diff-nol).
2. Persistensi + kontrol tema (Rust + tauriApi + UI) dan anti-flash.
3. Migrasi komponen ke token, kecil-kecil: header/tombol → baris kategori → kartu To-Do → kartu Catatan + subtask → input/Quick-Add → menu/palette/banner → notch.
4. Pembersihan: hapus warna hardcoded yang tersisa, perbarui `DEVELOPMENT.md` dan `PROGRESS.md`.
Untuk **setiap** sub-fase tulis: file/modul yang boleh disentuh, apa yang tidak boleh disentuh, kriteria selesai yang bisa diuji (perintah build/typecheck/test yang konkret dari `package.json`/Cargo), dan cara cek visual di kedua tema.

### 7. Pertanyaan terbuka untukku
Daftar keputusan yang hanya aku yang bisa putuskan, masing-masing dengan **rekomendasimu** (maksimal 6, urut dari yang paling menentukan). Jangan bertanya hal yang bisa kamu jawab dari kode.

## Aturan main
- Jangan menulis atau mengedit file apa pun di repo. Kalau butuh skrip bantu (mis. hitung kontras), jalankan dari folder temporary di luar repo.
- Jangan menjalankan `tauri dev`/`tauri build` kecuali memang perlu untuk menjawab pertanyaan teknis; jika perlu, bilang dulu alasannya.
- Setiap klaim tentang kode harus menyebut `path:baris`. Kalau tidak sempat memeriksa suatu bagian, tulis "tidak diperiksa", jangan menebak.
- Urutkan temuan dari yang paling berdampak. Format laporan ringkas: judul bagian, tabel/daftar, tanpa basa-basi. Tutup dengan 3 kalimat: apa yang siap dieksekusi sekarang, apa yang menunggu keputusanku, dan risiko terbesar.
- Setelah aku menjawab pertanyaan terbuka, baru kamu merangkum keputusan final untuk dicatat di `DEVELOPMENT.md` (sebagai fase baru setelah 11.4) — jangan mencatatnya sebelum aku setuju.
