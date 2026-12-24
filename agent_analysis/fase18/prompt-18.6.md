Fase 18.6 — Tautan folder proyek

Kamu sesi EKSEKUSI bagian 18.6 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. `git fetch origin master`, buat branch `claude/fase18-6-folder-proyek` dari `origin/master`. Catat hash titik awalnya.
2. Gelombang 1 (18.1 notch, 18.2 klik kanan, 18.3 pengenalan file) harus sudah ada di `origin/master`. Belum ada: berhenti dan lapor.
3. Baca `AGENTS.md`, `PROGRESS.md`, `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18".

## Kamu berjalan di cloud (Linux)
Tidak ada layar Windows dan `proto-d2d` tidak bisa dijalankan. `cargo test --release` di `core/` bisa lokal; untuk `proto-d2d/` andalkan pemeriksaan otomatis Windows di PR (tunggu sampai lulus). Coba `cargo check --target x86_64-pc-windows-gnu` sebelum push bila bisa. RAM dan uji layar TIDAK dikerjakan: tulis terus terang sebagai "belum diuji".
18.4–18.7 berjalan bersamaan: ubah `app.rs` sesedikit mungkin; bentrok sesudah yang lain di-merge: gabungkan `origin/master`, push lagi.

## Yang dibangun
1. Menu klik kanan: "Pilih folder proyek…"; simpan di `cache.task_folders` (tugas → folder), terpisah dari `task_files`; ikut dipangkas dan pindah id; "Lepas tautan" menghapusnya juga.
2. 📎 di ketik cepat dan Quick Capture: mati → file → proyek.
3. Catatan proyek muncul saat file kerja di folder itu (termasuk subfolder) dikenali. Jenis pemicu tetap: skp dwg dxf pdf xlsx xls docx doc pptx ppt psd ai cdr; gambar tidak; tanpa halaman centang.
4. Folder yang hanya tebakan: catatan proyek diam.
5. Catatan file tampil di atas catatan proyek. Notch untuk catatan proyek menyala sekali sehari per proyek.
Jangan memindai isi folder bila cukup membandingkan alamat file dengan alamat folder.

## File
Boleh: `core/src/models.rs`, `core/src/storage.rs`, `filemem.rs`, `app.rs`, `data.rs`, `sync.rs`, `features/ctxmenu/`, `features/quickadd/`, `features/capture/`, `features/filebox/`, `features/notch/`, `features/mod.rs`, `PROGRESS.md`.
Tidak boleh: `src/`, `src-tauri/`, nomor versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor bila skill dan subagent tersedia (subagent Haiku membaca, Sonnet logika rawan). `agy` tidak ada di cloud: bilang di laporan.
- Skill `ponytail` dan `antislop` bila tersedia. Kode sesedikit mungkin; kalau kode tidak cocok dengan prompt ini, berhenti dan lapor.

## Yang tidak boleh hilang
Tautan lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu", pengingat deadline, menu klik kanan lama.

## Bukti
Tes: cache lama terbaca; subfolder cocok, folder bernama mirip tidak; tebakan diam; sekali sehari; siklus 📎.

## Penutup
Perbarui `PROGRESS.md` (tambah barismu saja), commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.** Laporan akhir: hash titik awal, tautan PR, apa yang berubah, keputusan sendiri, angka tes, apa yang belum diuji, apa yang perlu dicoba pemilik di laptop.
