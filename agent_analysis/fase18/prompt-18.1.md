Fase 18.1 — Gangguan notch

Kamu sesi EKSEKUSI bagian 18.1 dari See v0.8.1. Kerjakan hanya bagian ini. Balas pemilik dalam bahasa Indonesia tanpa istilah teknis (pemilik tidak menulis kode).

## Persiapan
1. Kamu bekerja di worktree sendiri. `git fetch origin master`, buat branch `claude/fase18-1-notch` dari `origin/master`. Catat hash titik awalnya; laporkan di akhir (sesi induk mereview terhadap titik itu).
2. Baca `AGENTS.md`, `PROGRESS.md`, dan `DEVELOPMENT.md` bagian "Fase 17" dan "Fase 18" (termasuk kontrak penyimpanan tautan dan tabel hasil uji judul).

## Sesi lain berjalan bersamaan
18.1 (notch), 18.2 (klik kanan) dan 18.3 (pengenalan file) dikerjakan serentak; urutan merge: 18.1, 18.2, 18.3.
- `proto-d2d/src/app.rs` disentuh ketiganya: ubah sesedikit mungkin, hanya bagianmu, tanpa merapikan.
- Kalau PR-mu bentrok sesudah yang lain di-merge, gabungkan `origin/master` ke branch-mu, tes ulang, push.
- See hanya boleh berjalan satu (kunci satu instance). Sebelum menjalankan atau mengukur, cek proses `See`; kalau ada yang bukan kamu yang menjalankan, minta pemilik menutupnya atau tunggu. Jangan hentikan proses yang bukan milikmu.
- `PROGRESS.md`: tambahkan barismu sendiri, jangan tulis ulang baris lain.

## Dua gangguan yang diperbaiki
Posisi baris per 2026-12-24; cocokkan dulu dengan kode.

**A. Cahaya di sekeliling notch menyerap klik.**
- Sekarang: selagi panel tertutup dan ada kartu (`has_card()`), `App::set_notch_region` (`proto-d2d/src/app.rs`, sekitar baris 184) memakai `ui::card_region` (`proto-d2d/src/ui.rs`, sekitar baris 70). Daerah itu melebar `PANEL_PAD` (10 px) di kiri, atas, dan bawah notch supaya cahaya (`features/notch/card.rs`, `shape`) tidak terpotong. `SetWindowRgn` (`window.rs`, `set_region`) menentukan sekaligus yang digambar dan yang menerima klik, jadi klik di pinggir itu tidak sampai ke aplikasi di belakangnya.
- Diharapkan: klik di bagian yang hanya cahaya diterima aplikasi di belakang. Klik di tab dan di kartu tetap diterima See. Cahaya tetap tampil utuh, tidak terpotong (keputusan pemilik di Fase 17).
- Jebakan: jendela dibuat dengan `WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOPMOST` (`window.rs`, sekitar baris 225). `HTTRANSPARENT` dari `WM_NCHITTEST` hanya meneruskan klik ke jendela pada thread yang sama, jadi bukan jawabannya. Mengecilkan daerah saja memotong cahaya. Tab yang diam tidak menjalankan timer pantau; jangan menambah timer yang berjalan terus. Cek dokumentasi resmi Windows, lalu buktikan cara yang dipilih di jendela sungguhan sebelum mengerjakan sisanya.
- Juga periksa keadaan kartu terbuka (`peek.wide()` membuat daerah selebar jendela) dan laporkan apakah ada bagian kosong yang ikut menyerap klik.
- Kalau tidak ada cara tanpa memotong cahaya atau tanpa timer terus-menerus: berhenti, jelaskan pilihannya ke pemilik.

**B. Ketukan touchpad singkat di luar kartu terkunci terlewat.**
- Sekarang: cabang `window::Event::Tick if self.card_ready()` di `app.rs` (sekitar baris 448–468) menutup kartu terkunci lewat `self.peek.pinned() && !over && window::left_down()`. `left_down` (`window.rs`, sekitar baris 399) membaca `GetAsyncKeyState` tiap 30 ms; ketukan yang turun dan naik di antara dua pembacaan hilang.
- Diharapkan: ketukan atau klik sesingkat apa pun di luar kartu terkunci menutupnya. Klik di dalam kartu tidak menutupnya. Geser dari dalam kartu ke luar tetap jalan.
- Jebakan: jendela tertutup tidak pernah punya fokus keyboard. Bit terendah `GetAsyncKeyState` tidak bisa diandalkan menurut dokumentasi Microsoft. Pasang pendengar masukan hanya selama kartu terkunci, lepas sesudahnya. `left_down` juga dipakai `app.rs` sekitar baris 743 (geser notch): jangan rusak.
- Periksa juga `pointer_state` (panel terbuka) dan `escape_down`; kalau punya celah yang sama, cukup laporkan, jangan diperbaiki di sini.

## File
Boleh: `proto-d2d/src/window.rs`, `ui.rs`, `app.rs`, `peek.rs`, `features/notch/*`, `proto-d2d/Cargo.toml` (hanya menambah fitur crate `windows`), `PROGRESS.md`.
Tidak boleh: `core/`, `src/`, `src-tauri/`, `filemem.rs`, `recent.rs`, `reminder.rs`, nomor versi, workflow, installer, updater.

## Cara kerja
- Orkestrator-eksekutor (skill `orkestrator-eksekutor`). Orkestrator: rencana, perintah shell, tes, git, pemeriksaan. Instruksi untuk eksekutor ditulis oleh subagent Opus. Eksekutor: subagent Haiku (hanya membaca dan menelusuri), subagent Sonnet (logika rawan), agy `gemini-helium-medium` (perubahan kecil dan tes; dilarang menjalankan shell). Satu file satu penulis.
- Pakai skill `ponytail` (kode sesedikit mungkin) dan `antislop` (tampilan dan teks). Skill atau agy tidak tersedia: bilang, jangan diganti diam-diam.
- Tiap instruksi eksekutor memuat: tujuan, perilaku sekarang (file, fungsi, baris), perilaku yang diharapkan, file yang boleh dan tidak boleh disentuh, langkah, kasus tepi, jebakan, nama tes, kriteria selesai, format laporan, dan "kalau kode tidak cocok, berhenti dan lapor".

## Yang tidak boleh hilang
Tautan file lama tetap terbaca, 📎, napas notch, "Sudah tahu", "Nanti", "Set waktu" (tahan dan geser, klik dua kali), pengingat deadline, menu klik kanan lama, geser notch naik turun, klik notch membuka panel, buka kartu saat diarahkan (jeda 250 ms), klik untuk mengunci, Esc menutup, mode fokus meredupkan.

## Kasus tepi yang harus dicoba
Skala layar selain 100% dan setelan zoom See; notch di ujung atas dan ujung bawah layar; kartu deadline + catatan file sekaligus; hanya catatan file; mode fokus; klik di taskbar saat kartu terkunci; ganti monitor atau DPI (kalau tidak bisa dicoba, tulis "tidak dicoba").

## Bukti
- `cargo test --release` di `core/` dan `proto-d2d/` sebelum dan sesudah; laporkan angkanya.
- Tes baru untuk bagian yang bisa diuji tanpa jendela (hitungan daerah, aturan tutup di `peek.rs`), gagal sebelum perbaikan.
- Kedua gangguan dicoba di jendela sungguhan dengan data palsu: tunjukkan gangguannya ada sebelum dan hilang sesudah. Jangan memakai data asli pemilik. Kalau ketukan touchpad tidak bisa ditiru, tiru dengan tekan-lepas lebih cepat dari 30 ms dan minta pemilik mencoba dengan touchpad asli.
- RAM sebelum dan sesudah (`proto-d2d/ukur.ps1`); batas 40 MB.

## Penutup
Perbarui `PROGRESS.md`, commit, push, buka PR, tunggu CI. **Jangan merge, jangan naikkan versi.**
Laporan akhir: hash titik awal branch, tautan PR, apa yang berubah, cara yang dipilih dan alasannya, hasil tes dan RAM sebelum/sesudah, apa yang tidak diuji, apa yang perlu dicoba pemilik. Sesudah itu pemilik membawanya ke sesi induk "Fase 18 — Induk" untuk direview; perbaikan dari review dikerjakan di sesi ini.
