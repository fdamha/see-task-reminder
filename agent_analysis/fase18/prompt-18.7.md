Fase 18.7 — Bunyi notifikasi

Kamu sesi EKSEKUSI bagian 18.7 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. `git fetch origin master`, buat branch `claude/fase18-7-bunyi` dari `origin/master`. Catat hash titik awalnya.
2. Gelombang 1 (18.1 notch, 18.2 klik kanan, 18.3 pengenalan file) harus sudah ada di `origin/master`. Belum ada: berhenti dan lapor.
3. Baca `AGENTS.md`, `PROGRESS.md`, `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18".

## Kamu berjalan di cloud (Linux)
Tidak ada layar Windows dan `proto-d2d` tidak bisa dijalankan. `cargo test --release` di `core/` bisa lokal; untuk `proto-d2d/` andalkan pemeriksaan otomatis Windows di PR (tunggu sampai lulus). Coba `cargo check --target x86_64-pc-windows-gnu` sebelum push bila bisa. RAM dan uji layar TIDAK dikerjakan: tulis terus terang sebagai "belum diuji".
18.4–18.7 berjalan bersamaan: ubah `app.rs` sesedikit mungkin; bentrok sesudah yang lain di-merge: gabungkan `origin/master`, push lagi.

## Yang dibangun
Bunyi "tetes" pilihan pemilik: pembuatnya `agent_analysis/2026-12-24_bunyi/buat.py` (karakter `B-tetes`). Buat tiga file WAV terpisah (catatan naik, tertinggal turun, deadline tiga nada), mono, sekecil mungkin, ditanam di exe, diputar lewat API Windows tanpa dependensi baru.
Aturan (disetujui): sekali saat notch mulai menyala, tidak berulang selama bernapas; diam saat fokus, terkunci, layar penuh; bisa dimatikan di Pengaturan; deadline memakai bunyi ini dan balon Windows dibuat tanpa bunyi bawaan.
Bunyi "tertinggal" dipakai 18.4; sediakan satu fungsi yang bisa dipanggil, jangan bangun pengingatnya.

## File
Boleh: file bunyi baru di `proto-d2d/`, `app.rs`, `tray.rs`, `gate.rs`, `settings.rs`, `features/settings/`, `proto-d2d/Cargo.toml`, `PROGRESS.md`.
Tidak boleh: `src/`, `src-tauri/`, nomor versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor bila skill dan subagent tersedia (subagent Haiku membaca, Sonnet logika rawan). `agy` tidak ada di cloud: bilang di laporan.
- Skill `ponytail` dan `antislop` bila tersedia. Kode sesedikit mungkin; kalau kode tidak cocok dengan prompt ini, berhenti dan lapor.

## Yang tidak boleh hilang
Tautan lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu", pengingat deadline, menu klik kanan lama.

## Bukti
Tes: kapan berbunyi dan kapan diam, sekali per nyala, setelan lama tanpa pilihan bunyi tetap terbaca.

## Penutup
Perbarui `PROGRESS.md` (tambah barismu saja), commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.** Laporan akhir: hash titik awal, tautan PR, apa yang berubah, keputusan sendiri, angka tes, apa yang belum diuji, apa yang perlu dicoba pemilik di laptop.
