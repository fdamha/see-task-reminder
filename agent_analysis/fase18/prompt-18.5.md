Fase 18.5 — Tombol "Sedang kerjakan ini"

Kamu sesi EKSEKUSI bagian 18.5 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. `git fetch origin master`, buat branch `claude/fase18-5-sedang-kerjakan` dari `origin/master`. Catat hash titik awalnya.
2. Gelombang 1 (18.1 notch, 18.2 klik kanan, 18.3 pengenalan file) harus sudah ada di `origin/master`. Belum ada: berhenti dan lapor.
3. Baca `AGENTS.md`, `PROGRESS.md`, `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18".

## Kamu berjalan di cloud (Linux)
Tidak ada layar Windows dan `proto-d2d` tidak bisa dijalankan. `cargo test --release` di `core/` bisa lokal; untuk `proto-d2d/` andalkan pemeriksaan otomatis Windows di PR (tunggu sampai lulus). Coba `cargo check --target x86_64-pc-windows-gnu` sebelum push bila bisa. RAM dan uji layar TIDAK dikerjakan: tulis terus terang sebagai "belum diuji".
18.4–18.7 berjalan bersamaan: ubah `app.rs` sesedikit mungkin; bentrok sesudah yang lain di-merge: gabungkan `origin/master`, push lagi.

## Yang dibangun
Tombol di panel untuk memilih sendiri file yang sedang dikerjakan, dipakai bila See tidak bisa mengenalinya (Photoshop, Illustrator, CorelDRAW, gambar belum terbukti). Pilihannya: file tertaut yang ada, atau "Pilih file…" (dialog yang dibuat 18.2). Pilihan manual menang atas pengenalan otomatis sampai dimatikan pemilik atau See ditutup. Tampil jelas bahwa sedang manual, dengan satu klik untuk berhenti. Folder proyek bukan bagianmu (18.6).

## File
Boleh: `features/filebox/`, `features/header/`, `features/mod.rs`, `app.rs`, `filemem.rs`, `PROGRESS.md`.
Tidak boleh: `src/`, `src-tauri/`, nomor versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor bila skill dan subagent tersedia (subagent Haiku membaca, Sonnet logika rawan). `agy` tidak ada di cloud: bilang di laporan.
- Skill `ponytail` dan `antislop` bila tersedia. Kode sesedikit mungkin; kalau kode tidak cocok dengan prompt ini, berhenti dan lapor.

## Yang tidak boleh hilang
Tautan lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu", pengingat deadline, menu klik kanan lama.

## Bukti
Tes: pilihan manual menang, berhenti mengembalikan otomatis, catatan yang benar muncul.

## Penutup
Perbarui `PROGRESS.md` (tambah barismu saja), commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.** Laporan akhir: hash titik awal, tautan PR, apa yang berubah, keputusan sendiri, angka tes, apa yang belum diuji, apa yang perlu dicoba pemilik di laptop.
