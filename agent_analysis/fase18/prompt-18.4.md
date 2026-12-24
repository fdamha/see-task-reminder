Fase 18.4 — Semua jendela, Recent, dan nyala untuk aplikasi

Kamu sesi EKSEKUSI bagian 18.4 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. `git fetch origin master`, buat branch `claude/fase18-4-jendela-aplikasi` dari `origin/master`. Catat hash titik awalnya.
2. Gelombang 1 (18.1 notch, 18.2 klik kanan, 18.3 pengenalan file) harus sudah ada di `origin/master`. Belum ada: berhenti dan lapor.
3. Baca `AGENTS.md`, `PROGRESS.md`, `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18".

## Kamu berjalan di cloud (Linux)
Tidak ada layar Windows dan `proto-d2d` tidak bisa dijalankan. `cargo test --release` di `core/` bisa lokal; untuk `proto-d2d/` andalkan pemeriksaan otomatis Windows di PR (tunggu sampai lulus). Coba `cargo check --target x86_64-pc-windows-gnu` sebelum push bila bisa. RAM dan uji layar TIDAK dikerjakan: tulis terus terang sebagai "belum diuji".
18.4–18.7 berjalan bersamaan: ubah `app.rs` sesedikit mungkin; bentrok sesudah yang lain di-merge: gabungkan `origin/master`, push lagi.

## Yang dibangun
1. **Semua jendela terbuka** (bukan hanya depan): panel menampilkan "Masih terbuka" berisi file tertaut yang terbuka, tanpa napas; ingatkan sekali bila file ditutup dengan catatan belum beres. Diperkecil bukan ditutup.
2. **Daftar Recent**: file tertaut yang baru dibuka menyalakan notch walau judul jendela tidak memuat namanya.
3. **Aplikasi tertaut** (`cache.task_apps`, dibuat 18.2): notch bernapas saat aplikasinya dibawa ke depan (bukan berjalan di belakang). "Sudah tahu"/"Nanti"/"Set waktu" sama seperti catatan file.
4. Urutan bila bersamaan: deadline → file → aplikasi → proyek.
Jangan menambah pemeriksaan yang boros: pakai timer 2 detik yang ada.

## File
Boleh: `system.rs`, `filemem.rs`, `recent.rs`, `app.rs`, `features/filebox/`, `features/notch/`, `features/mod.rs`, file baru, `PROGRESS.md`.
Tidak boleh: `src/`, `src-tauri/`, nomor versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor bila skill dan subagent tersedia (subagent Haiku membaca, Sonnet logika rawan). `agy` tidak ada di cloud: bilang di laporan.
- Skill `ponytail` dan `antislop` bila tersedia. Kode sesedikit mungkin; kalau kode tidak cocok dengan prompt ini, berhenti dan lapor.

## Yang tidak boleh hilang
Tautan lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu", pengingat deadline, menu klik kanan lama.

## Bukti
Tes aturan: tutup lawan perkecil, pengingat hanya sekali, urutan, aplikasi lewat `key` yang sama dengan 18.2.

## Penutup
Perbarui `PROGRESS.md` (tambah barismu saja), commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.** Laporan akhir: hash titik awal, tautan PR, apa yang berubah, keputusan sendiri, angka tes, apa yang belum diuji, apa yang perlu dicoba pemilik di laptop.
