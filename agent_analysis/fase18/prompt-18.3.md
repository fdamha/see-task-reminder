Fase 18.3 — Pengenalan semua jenis file

Kamu sesi EKSEKUSI bagian 18.3 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. Kamu bekerja di worktree sendiri. `git fetch origin master`, buat branch `claude/fase18-3-kenali-file` dari `origin/master`. Catat hash titik awalnya; laporkan di akhir (sesi induk mereview terhadap titik itu).
2. Baca `AGENTS.md`, `PROGRESS.md`, dan `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18" (termasuk kontrak penyimpanan tautan dan tabel hasil uji judul).

## Sesi lain berjalan bersamaan
18.1 (notch), 18.2 (klik kanan) dan 18.3 (pengenalan file) dikerjakan serentak; urutan merge: 18.1, 18.2, 18.3.
- `proto-d2d/src/app.rs` disentuh ketiganya: ubah sesedikit mungkin, hanya bagianmu, tanpa merapikan.
- Kalau PR-mu bentrok sesudah yang lain di-merge, gabungkan `origin/master` ke branch-mu, tes ulang, push.
- See hanya boleh berjalan satu (kunci satu instance). Sebelum menjalankan atau mengukur, cek proses `See`; kalau ada yang bukan kamu yang menjalankan, minta pemilik menutupnya atau tunggu. Jangan hentikan proses yang bukan milikmu.
- `PROGRESS.md`: tambahkan barismu sendiri, jangan tulis ulang baris lain.

## Yang dibangun
1. See mengenali file kerja apa pun di jendela depan, bukan hanya SketchUp dan PDF-XChange, dan memunculkan catatan yang tertaut (`cache.task_files`).
2. Nama sama beda jenis dianggap satu pekerjaan **hanya** untuk PDF ↔ SketchUp dan PDF ↔ AutoCAD (dwg/dxf). Selain itu dibedakan.
3. Nama pendek atau umum hanya cocok bila akhirannya tampil di judul atau file itu baru tercatat di Recent; nama harus utuh. Batas "pendek/umum" kamu tentukan (daftar kecil dan jelas) dan laporkan.
4. Folder diketahui berurutan: daftar Recent → alamat lengkap di judul bila ada → untuk SketchUp, `%LOCALAPPDATA%\SketchUp\SketchUp <versi>\SketchUp\PrivatePreferences.json` (**hanya baca**) → yang sudah pernah diketahui (disimpan, bertahan sesudah See ditutup) → tanya sekali di panel "File ini dari folder mana?" bila ada lebih dari satu calon.

**Tidak termasuk:** menu klik kanan (18.2), tautan aplikasi, memeriksa semua jendela (18.4), folder proyek (18.6).

## Perilaku sekarang (per 2026-12-24; cocokkan dulu)
- `filemem.rs`: `parse_title` (±baris 25) hanya menerima judul "… - SketchUp…" dan "… - PDF-XChange…"; `key` (±43) membuang penanda versi dan mempertahankan nomor lantai; `identity` (±75) menganggap nilai tanpa `\` sebagai nama **tanpa** akhiran; `same_file` (±87); `Memory::resolve`/`look`/`view` (±160–235) dengan `folders` per jendela, hanya di memori.
- `recent.rs`: `find`/`candidates`/`pick`. `app.rs`: `find_folder` (±107, dari timer 2 detik) dan `poll_file` (±114). Kotak di panel: `features/filebox/mod.rs`.

## Bukti nyata dari laptop pemilik (jangan menambah aturan dari tebakan)
| Aplikasi | Judul | Alamat lengkap |
| Excel / PowerPoint | `nama.xlsx - Excel`, `nama.pptx - PowerPoint` | Recent |
| PDF-XChange | `nama - PDF-XChange Editor` | Recent |
| AutoCAD | `Autodesk AutoCAD 2024 - [nama.dxf]` (juga `- [Start]`, dan jendela `AutoCAD`, `Layer`, `Properties`, `Save Drawing As`, `AutoCAD Alert`) | Recent |
| SketchUp | `nama - SketchUp 2026`, `nama* - …`, `Untitled - …`, `Welcome to SketchUp` | **tidak** di Recent bila dibuka dari dalam; ada di `PrivatePreferences.json` |
`PrivatePreferences.json` berisi pasangan "alamat": waktu-buka (detik Unix) dan kunci `path`; pelajari bentuknya dari file itu sendiri (jangan salin isinya ke repo, repo ini publik). Photoshop, Illustrator, CorelDRAW, penampil gambar **belum diuji**: pakai aturan umum (nama berakhiran dikenal di judul) dan tandai "belum terbukti" di laporan.

## Jebakan dan kasus tepi
- Nilai lama tanpa akhiran harus tetap cocok. Nilai `nama.ext` (tanpa folder) tidak boleh ikut jadi bagian nama. `RS v2.1` atau `denah.rev2` bukan akhiran.
- `view.id` dipakai 📎 dan 18.2 untuk menyimpan tautan: harus mengikuti kontrak (alamat lengkap, atau `nama.ext`).
- Jendela dialog/palet biasanya diwakili jendela pemiliknya (`GA_ROOTOWNER` di `system.rs`); periksa dengan AutoCAD. Jendela "(Not Responding)" tidak boleh membuat catatan hilang.
- Judul File Explorer, browser, chat tidak boleh dianggap file hanya karena memuat titik; halaman web berjudul `x.pdf` di browser: putuskan dan laporkan.
- Satu nama file hanya punya satu pintasan Recent; nama kembar saling menimpa.
- Preferensi SketchUp hilang, rusak, sedang ditulis, atau versi lain: diam, lanjut ke cara berikutnya. Baca hanya saat perlu (bukan tiap 2 detik bila file tidak berubah).
- Jawaban "tanya sekali" tidak boleh ditanyakan lagi untuk file itu; panel kecil harus tetap muat.

## File
Boleh: `filemem.rs`, `recent.rs`, `features/filebox/`, `features/mod.rs` (hanya `Action` baru untuk jawaban folder), `app.rs`, `system.rs` (hanya bila perlu nama proses), `PROGRESS.md`, file baru untuk pembaca preferensi SketchUp.
Tidak boleh: `core/`, `features/ctxmenu/`, `features/cards/`, `features/notch/`, `window.rs`, `ui.rs`, `peek.rs`, `reminder.rs`, `src/`, `src-tauri/`, versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor (skill `orkestrator-eksekutor`). Orkestrator: rencana, perintah shell, tes, git, pemeriksaan. Instruksi untuk eksekutor ditulis oleh subagent Opus. Eksekutor: subagent Haiku (hanya membaca dan menelusuri), subagent Sonnet (logika rawan), agy `gemini-helium-medium` (perubahan kecil dan tes; dilarang menjalankan shell). Satu file satu penulis.
- Pakai skill `ponytail` (kode sesedikit mungkin) dan `antislop` (tampilan dan teks). Skill atau agy tidak tersedia: bilang, jangan diganti diam-diam.
- Tiap instruksi eksekutor memuat: tujuan, perilaku sekarang (file, fungsi, baris), perilaku yang diharapkan, file yang boleh dan tidak boleh disentuh, langkah, kasus tepi, jebakan, nama tes, kriteria selesai, format laporan, dan "kalau kode tidak cocok, berhenti dan lapor".

## Yang tidak boleh hilang
Tautan file lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu" (tahan dan geser, klik dua kali), pengingat deadline, menu klik kanan lama, geser notch naik turun, klik notch membuka panel, buka kartu saat diarahkan (jeda 250 ms), klik untuk mengunci, Esc menutup, mode fokus meredupkan.

## Bukti
- `cargo test --release` di `core/` dan `proto-d2d/` sebelum dan sesudah; laporkan angkanya.
- RAM sebelum dan sesudah (`proto-d2d/ukur.ps1`); batas 40 MB.
- Uji di jendela sungguhan hanya dengan data palsu (`APPDATA` sementara untuk proses uji; ingat `recent.rs` juga membaca `APPDATA`). Jangan memakai atau mengubah data asli pemilik.
- Tes baru dengan judul persis dari tabel di atas (nama disamarkan), nilai tautan lama, aturan lintas jenis, nama pendek/umum, pembaca preferensi SketchUp dengan contoh buatan.

## Penutup
Perbarui `PROGRESS.md`, commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.**
Laporan akhir: hash titik awal branch, tautan PR, apa yang berubah, keputusan yang kamu ambil sendiri, hasil tes dan RAM sebelum/sesudah, apa yang tidak diuji, apa yang perlu dicoba pemilik. Perbaikan dari review sesi induk "Fase 18 — Induk" dikerjakan di sesi ini.
