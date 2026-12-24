Fase 18.2 — Klik kanan untuk menautkan

Kamu sesi EKSEKUSI bagian 18.2 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. Kamu bekerja di worktree sendiri. `git fetch origin master`, buat branch `claude/fase18-2-klik-kanan` dari `origin/master`. Catat hash titik awalnya; laporkan di akhir (sesi induk mereview terhadap titik itu).
2. Baca `AGENTS.md`, `PROGRESS.md`, dan `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18" (termasuk kontrak penyimpanan tautan dan tabel hasil uji judul).

## Sesi lain berjalan bersamaan
18.1 (notch), 18.2 (klik kanan) dan 18.3 (pengenalan file) dikerjakan serentak; urutan merge: 18.1, 18.2, 18.3.
- `proto-d2d/src/app.rs` disentuh ketiganya: ubah sesedikit mungkin, hanya bagianmu, tanpa merapikan.
- Kalau PR-mu bentrok sesudah yang lain di-merge, gabungkan `origin/master` ke branch-mu, tes ulang, push.
- See hanya boleh berjalan satu (kunci satu instance). Sebelum menjalankan atau mengukur, cek proses `See`; kalau ada yang bukan kamu yang menjalankan, minta pemilik menutupnya atau tunggu. Jangan hentikan proses yang bukan milikmu.
- `PROGRESS.md`: tambahkan barismu sendiri, jangan tulis ulang baris lain.

## Yang dibangun
Di menu klik kanan kartu tugas/catatan:
1. **"Tautkan ke <nama file>"**: file yang sedang dikenali (`data.file`), simpan `data.file.id` apa adanya. Tidak tampil bila tidak ada file dikenali.
2. **"Pilih file…"**: dialog buka file Windows; simpan alamat lengkap. Saring ke akhiran yang dikenal (lihat kontrak), dengan pilihan "Semua file".
3. **"Tautkan ke aplikasi yang terbuka saat ini"** (tampilkan nama aplikasinya): jendela terdepan terakhir selain See (`system::last_app()`). Simpan `{key, name}` sesuai kontrak.
4. **"Lepas tautan"**: hanya bila tugas punya tautan; menghapus tautan file dan aplikasi tugas itu.
Satu tugas boleh punya tautan file dan aplikasi sekaligus; menautkan lagi mengganti yang sejenis.

**Tidak termasuk:** nyala notch untuk aplikasi (18.4), folder proyek dan perubahan 📎 (18.6), pengenalan jenis file baru (18.3). Di laporan, katakan terus terang ke pemilik bahwa tautan aplikasi sudah tersimpan tetapi belum menyalakan notch.

## Perilaku sekarang (per 2026-12-24; cocokkan dulu)
- Menu kartu: `features/ctxmenu/mod.rs` (`Item`, `to_ab`/`from_ab`, `focus_items`, `menu_height`, `open_menu` sekitar baris 227). Diisi dari `MenuRequest` (`features/mod.rs` sekitar baris 189; dibuat di `features/cards/mod.rs` sekitar baris 2605). Pilihan: `enum Pick` (`features/mod.rs` sekitar baris 169), dijalankan `App::on_pick` (`app.rs` sekitar baris 849).
- Tautan file: `AppCache.task_files` (`core/src/models.rs` sekitar baris 160); `set_task_file` (`core/src/storage.rs` sekitar baris 1156 dan 1278); dipangkas di `prune_local_ui_state` (±969) dan dipindah saat id tugas berganti di `remap_local_ui_state_task_id` (±978). Belum ada fungsi lepas tautan.
- Judul dan jendela aplikasi depan: `system.rs` (`last_app`, `last_app_title`, sekitar baris 70).

## Jebakan
- `task_apps` baru harus ikut dipangkas dan dipindah id-nya seperti `task_files`, kalau tidak tautan hilang saat tugas offline tersinkron. `cache.json` lama tanpa kolom ini harus tetap terbaca (`#[serde(default)]`).
- Jendela See tidak mengambil fokus; dialog file harus muncul di depan, panel tidak boleh tertutup sendiri selagi dialog terbuka, dan fokus kembali ke aplikasi semula (lihat pola `tray_menu` di `app.rs`). Selagi dialog terbuka, "aplikasi terdepan" tidak boleh berubah jadi See.
- AppUserModelID: `SHGetPropertyStoreForWindow`; contoh yang sudah terbukti jalan di laptop ini ada di `agent_analysis/2026-12-24_uji-judul/pencatat-judul.ps1`. Hasil uji: Basecamp = `msedge` dengan AppUserModelID `3.basecamp.com-…!App`; WhatsApp = proses `WhatsApp.Root` tanpa AppUserModelID. Nama tampilan untuk menu tidak boleh berupa ID mentah.
- Desktop, taskbar, dan See sendiri tidak boleh bisa ditautkan.
- Menu bertambah tinggi: harus tetap muat di panel pada zoom dan tinggi layar terkecil (tes penjepitan sudah ada di `ctxmenu`). Navigasi keyboard menu harus mencakup butir baru.

## File
Boleh: `features/ctxmenu/`, `features/cards/mod.rs` (hanya `MenuRequest`), `features/mod.rs`, `app.rs`, `data.rs`, `sync.rs` (bila perintah simpan lewat sana), `system.rs`, `proto-d2d/Cargo.toml` (hanya fitur crate `windows`), `core/src/models.rs`, `core/src/storage.rs`, `PROGRESS.md`.
Tidak boleh: `window.rs`, `ui.rs`, `peek.rs`, `features/notch/`, `filemem.rs`, `recent.rs`, `reminder.rs`, `src/`, `src-tauri/`, versi, workflow, installer, updater.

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
- Tes baru: cache lama terbaca; `task_apps` dipangkas dan ikut pindah id; lepas tautan; butir menu yang tampil pada tiap keadaan; aturan `key` aplikasi.

## Penutup
Perbarui `PROGRESS.md`, commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.**
Laporan akhir: hash titik awal branch, tautan PR, apa yang berubah, keputusan yang kamu ambil sendiri, hasil tes dan RAM sebelum/sesudah, apa yang tidak diuji, apa yang perlu dicoba pemilik. Perbaikan dari review sesi induk "Fase 18 — Induk" dikerjakan di sesi ini.
