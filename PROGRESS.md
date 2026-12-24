# PROGRESS.md — Cross-Agent Handoff

Keep this file short (status + next step). Move finished history to [`PROGRESS_ARCHIVE.md`](PROGRESS_ARCHIVE.md).

## Current Status

- **Rilis terbaru: v0.8.0** (2026-12-24, terbit; PR #4–#9): perbaikan kehilangan data, pengingat deadline di notch, Ingatan File. Tes: app 145 (1 diabaikan), core 109. Uji jalan dengan data palsu lolos. **Belum dicoba:** pasang/update dari v0.7.0, klik di kartu notch, SketchUp/PDF-XChange asli, kunci/tidur laptop, banyak monitor.
- Rilis sebelumnya: v0.7.0 (native, 2026-12-22, PR #3): nama "See" + ikon baru, scope `calendar.readonly` dihapus, exe `See.exe`, installer `See_<versi>_x64-setup.exe`. `cargo test --release` lulus (core 88, native 85, 1 diabaikan).
- **Fase aktif:** Phase 15 (native Direct2D), 15.1–15.7 dirilis; Fase 16 (nama + ikon) masuk v0.7.0. App Tauri berhenti di v0.5.0.
- **Halaman beranda + privasi:** live di https://fdamha.github.io/see-task-reminder/ (branch `gh-pages`, desain ulang commit d9b8efc). Meta tag Search Console jangan dihapus. Sumber: `agent_analysis/2026-12-23_todoist-referensi/contoh.py` (`--publish`); `build.py` lama hanya untuk `privacy.html`. Sumber halaman belum di-commit.

## Next

- [ ] v0.8.1: `DEVELOPMENT.md` Fase 18 **disahkan user 2026-12-24**. Sesi induk menulis prompt satu per satu di `agent_analysis/fase18/`. Gelombang 1 (PR #10, #11, #12) **di-merge 2026-12-24 (disetujui user), belum dirilis; 18.2 dan 18.3 belum dicoba di layar**. Gelombang 2 (PR #13–#16) **di-merge 2026-12-24** (#14 oleh user dari sesi cloud, lainnya disetujui user); digabung: app 201 tes (1 diabaikan), core 115. **Belum:** uji layar 18.2–18.7 dan ukur RAM. Sesudah semua: tanya soal rilis v0.8.1.
- [ ] Fase 18.2 (klik kanan untuk menautkan): di-merge (PR #12). Tes sebelum digabung 18.1/18.3: app 154 (1 diabaikan), core 114; RAM tanpa data sama dengan v0.8.0 (terbuka ~11 MB). **Belum:** uji jendela sungguhan dan RAM sesudah dialog file dibuka. Tautan aplikasi sudah tersimpan tetapi belum menyalakan notch (18.4).
- [ ] User: perbarui ke v0.8.0 lalu coba: tugas berjam "jam 14" (arahkan ke notch merah: Selesai/Nanti/Sudah tahu); 📎 di SketchUp dan PDF-XChange, termasuk dua file bernama sama di folder berbeda; offline → buat, centang, Urungkan.
- [ ] **Ingatkan user soal v0.8.1** (tautan berlapis: file mirip dan seluruh proyek).
- [ ] v0.8.1, sisa kecil review notch (sesudah PR 18.1): `window.rs` pakai `VK_ESCAPE` ganti `0x1B`.
- [ ] Aplikasi ketiga untuk Ingatan File belum disebut dan belum diuji.
- [ ] Uji sukses 2 minggu Ingatan File (DEVELOPMENT.md Fase 17).
- [ ] Hapus teks Calendar di halaman `gh-pages` dan scope Calendar di Data Access Google Cloud.
- [ ] Verifikasi branding Google: **diajukan ulang 2026-12-24 ~01:00, masih ditolak** dengan satu masalah: `The website of your home page URL "https://fdamha.github.io/see-task-reminder/" is not registered to you.` (keluhan privacy policy sudah tidak muncul). Search Console: akun yang sama sudah "verified owner" (HTML tag) untuk properti `/see-task-reminder/`. Dugaan, belum terbukti: Google minta akar `https://fdamha.github.io/` (sekarang 404) terverifikasi. Keputusan user: buat halaman di akar (repo publik `fdamha.github.io`) atau pakai domain sendiri. Sebagian laporan forum Google: github.io memang sering ditolak. Verifikasi data access belum diajukan.
  - 2026-12-24 (disetujui user): repo publik `fdamha/fdamha.github.io` dibuat (halaman akar + meta tag, jangan dihapus) dan `https://fdamha.github.io/` sudah **verified** di Search Console. **Berikutnya: ajukan ulang branding sesudah 24 jam (paling cepat 2026-12-25 ~01:30).** Dijadwalkan: tugas `see-verifikasi-branding-ulang`, 2026-12-25 01:45.

## Keputusan agen (cek pemilik)

- 2026-12-24: PR #6–#9 di-merge dan v0.8.0 diterbitkan tanpa uji pasang manual, berdasar target "sampai rilis" + "Terbitkan langsung". Temuan review langsung diperbaiki sebelum rilis.
- 2026-12-24: pengingat yang tidak dijawab berhenti tampil di banner dan notch setelah hari titik terakhirnya (sehari sesudah tanggal tugas); tugasnya tetap ada.
- 2026-12-24: memindahkan tugas yang centang/edit-nya masih antre tetap langsung dikirim, teks dan centang di laptop yang dipertahankan.
- Dicatat, tidak dikerjakan (review Fase 17): app Tauri v0.5.0 menghapus jam bila dibuka; `step_time` ganda; `follow_new_ids` menebak dari judul.

## Masih terbuka

- Belum dipastikan: update dari dalam app sampai hidup lagi, notifikasi versi baru, SmartScreen, autostart setelah restart.
- Belum dicek visual: menu tray/autostart, Quick Capture, animasi pindah tab, popover snooze, Atur Tata Letak, setelan "Klik" buka panel.
- Temuan review 2026-12-22 "dilaporkan, belum diubah" (lihat arsip); kedipan saat Urungkan bertabrakan dengan sync; bintang dari quick add belum bisa diurungkan; ganti nama kategori belum dicoba ke Google asli; IME belum diuji; pemilih monitor ditunda.
- Halaman browser setelah login masih menyebut "See Task" (`core/src/google_auth.rs`).
- Ukur memori harian dengan akun asli (user).
- Ditemukan saat 17.1, belum dikerjakan:
  - Hapus, buat, pindah, dan subtugas saat Google 429/5xx masih gagal (tidak masuk antrean); teks subtugas yang gagal hilang.
  - 403 `rateLimitExceeded` masuk daftar gagal, bukan antrean.
  - Tugas yang pembuatannya ditolak Google lalu dicentang terhapus lokal.
  - Urungkan/edit memakai id sementara sesudah antrean terkirim bisa tidak berpengaruh (`run_sync` yang gagal mengirim `cache: None`).
  - Satu op antrean yang terus dijawab 5xx/409 menahan seluruh antrean.
  - Status "Offline · N antre" juga muncul saat Google hanya sibuk.

## Handoff Log

Tambahkan entri pendek di atas; yang lama pindah ke arsip.

- **2026-12-24 (eksekusi 18.7, branch `claude/fase18-7-bunyi`):** bunyi "tetes" (`proto-d2d/src/sound.rs`, `proto-d2d/sounds/`, pilihan di Pengaturan, bawaan nyala). Berbunyi saat notch mulai bernapas dan saat titik deadline; diam saat fokus, layar penuh, terkunci; balon deadline tanpa bunyi Windows. **Keputusan agen (cek pemilik):** catatan yang sama tidak berbunyi lagi bila notch padam kurang dari 5 menit (bolak-balik jendela); bunyi catatan tidak memotong bunyi deadline; saat panel terbuka, bunyi catatan menunggu panel ditutup; 22 kHz, ekor dipendekkan. Untuk 18.4: panggil `App::ring(sound::Sound::Left)` (hapus `#[allow(dead_code)]`). **Belum diuji:** didengar di Windows, layar penuh/kunci sungguhan, RAM.
- **2026-12-24 (eksekusi 18.6, branch `claude/fase18-6-folder-proyek`, titik awal `241d9ee`, belum di-merge):** tautan folder proyek: menu "Pilih folder proyek…" (`cache.task_folders`), 📎 mati → file → proyek, catatan proyek muncul untuk file kerja di folder itu dan subfoldernya (gambar tidak; folder tebakan diam), di bawah catatan file. **Keputusan agen (cek pemilik):** lampu proyek = satu kunjungan per hari per folder (lihat sebentar ke jendela lain ≤10 menit masih kunjungan yang sama; disimpan di `projects.json`), hanya "Nanti"/"Set waktu" yang menyalakannya lagi, "nyala lagi tiap jam" tidak berlaku; 📎 proyek hanya muncul bila folder pasti; dialog folder ditaruh di `features/ctxmenu` agar `system.rs` tidak tersentuh. Tes core 115; app diperiksa CI Windows. **Belum diuji:** jendela sungguhan, dialog folder, RAM. `agy`, `ponytail`, `antislop`, subagent tidak dipakai.
- **2026-12-24 (eksekusi 18.4, branch `claude/fase18-4-jendela-aplikasi`, belum di-merge):** "Masih terbuka" di panel (semua jendela), pemberitahuan sekali saat file ditutup dengan catatan belum beres, nyala dari daftar Recent, nyala untuk aplikasi tertaut. Keputusan agen: (1) "ditutup" = hilang dua kali cek (±4 detik); di PDF/CAD/gambar, ganti tab tidak dihitung; (2) sekali per catatan per hari, ditahan selama mode fokus, lewat notifikasi tray; (3) nyala dari Recent hanya bila tak ada judul jendela yang memuat namanya, paling lama 10 menit; (4) `data.rs` ditambah dua isian (`app`, `open`) supaya 📎 tidak menautkan nama aplikasi. Untuk 18.7: bunyi "tertinggal" dipasang di `app.rs` `watch_windows`. (5) review induk: tab Start/Untitled bukan "ditutup"; aplikasi hanya menyala bila jendelanya benar di depan. Bunyi "tertinggal" 18.7 sudah dipasang pada pemberitahuan ditutup. **Batas:** satu tab PDF/CAD yang ditutup sementara jendelanya masih berisi tab lain tidak diingatkan sampai jendela itu ditutup. **Belum:** uji layar, RAM; tab yang tidak di depan tidak terlihat.

- **2026-12-24 (eksekusi 18.5, branch `claude/fase18-5-sedang-kerjakan`, belum di-merge):** tombol "Sedang kerjakan ini" di kotak file panel (daftar file tertaut, maks 5, + "Pilih file…"; tanda MANUAL + "Berhenti"; "Ganti" bila tebakan salah). Pilihan hanya di ingatan, hilang saat See ditutup. Keputusan agen: baris kecil selalu ada bila tak ada file dikenali; tanda MANUAL hanya di panel, tidak di notch. `cargo test --release` core 114 lulus; tes app lewat CI. **RAM dan tampilan belum diuji.**
- **2026-12-24 (eksekusi 18.1, branch `claude/fase18-1-notch`):** klik di pinggir cahaya notch diteruskan ke aplikasi di belakang (`window::click_through`); ketukan singkat di luar kartu terkunci menutupnya (pendengar mouse hanya selama terkunci). Tes app 147 (1 diabaikan), core 109. Diuji di jendela sungguhan dengan data palsu (mouse tiruan): kedua gangguan ada di versi lama, hilang di versi baru; cahaya sama persis; zoom 130%, notch di atas, catatan file saja lolos. RAM sama (puncak 14,5 MB). **Belum:** touchpad asli, ganti monitor/DPI, mode fokus, klik taskbar saat terkunci, geser notch, Set waktu; di posisi paling bawah satu uji (klik strip kiri kartu) tidak diteruskan, penyebab belum dipastikan. Celah serupa, belum diperbaiki: tutup-otomatis panel (`pointer_state`) dan Esc (`escape_down`) masih dibaca tiap 30 ms.
- **2026-12-24 (eksekusi 18.3, branch `claude/fase18-3-kenali-file`, belum di-merge):** See mengenali file kerja apa pun di jendela depan (`filemem.rs`, `recent.rs`, `sketchup.rs` baru, `features/filebox`). PDF ikut SketchUp/AutoCAD; folder dari judul, Recent, daftar SketchUp, ingatan (`folders.json`), lalu tanya sekali di panel. Tes app 171 (1 diabaikan), core 109. **RAM belum diukur** (See milik pemilik sedang jalan); belum dicek di layar; Photoshop/Illustrator/CorelDRAW/gambar belum terbukti.
- **2026-12-24 (temuan review notch 17.2, di PR #8):** kartu ditutup sesudah dijawab dan klik kedua diabaikan; Esc menahan kartu sampai kursor keluar; mode Fokus menahan hover; region benar saat ganti layar; animasi kartu jalan. Sesudah gabung PR #7: app 138 lulus (1 diabaikan), core 109. Belum dicek di layar.
- **2026-12-24 (eksekusi 17.3):** Ingatan File di app native (`filemem.rs`, `recent.rs`, `features/filebox`, `features/notch/file.rs`, tombol 📎 di ketik cepat dan Quick Capture). Sudah direview (PR #8) dan temuannya diperbaiki. Tes lulus (app 145, 1 diabaikan; core 109). **Belum dicek di layar sama sekali**, belum dicoba dengan SketchUp/PDF-XChange asli.

## Keputusan agen (cek pemilik)

- Folder dibaca dari pintasan `Recent` Windows (hanya dibaca), diingat per jendela dan per file, dicek tiap 2 detik. Folder dianggap **pasti** hanya bila pintasannya ditulis < 2 menit; kalau tidak pasti (atau folder itu tak punya catatan, mis. folder dipindah), catatan bernama sama di folder lain ikut tampil dengan nama folder dan proyeknya. Pil 📎 menulis "nama · folder" supaya tebakan yang salah kelihatan.
- PDF di satu tingkat subfolder model (mis. coretan klien) ikut menempel ke modelnya; subfolder lain tidak.
- Kata yang diabaikan selain versi: coretan, klien, client, markup, koreksi, komentar.
- Napas berhenti setelah 60 detik tanpa mouse/keyboard, saat mode fokus, atau efek animasi mati.
- Set waktu: "Tahan dan Geser" (6 px per 15 menit) atau dua kali klik; tanpa jalur keyboard dan tanpa batal lewat Esc.
- Saat deadline aktif, baris catatan file ada di bagian bawah kartu (tinggi kartu tidak ditambah).
- Tidak ada tombol lepas tautan: catatan hilang dari file saat dicentang atau dihapus. Menjawab hanya dari notch, bukan dari panel.
- "Sudah tahu"/"Nanti"/"Set waktu" berlaku per catatan (bukan per judul jendela).
- Setelah cahaya mati dan tak ada deadline, notch biasa lagi (klik membuka panel, tanpa kartu saat disorot); catatan tetap ada di panel.
- Huruf "v" yang berdiri sendiri tidak lagi dianggap versi ("Lantai V", "Blok V 3"); "v2", "v3" tetap diabaikan.
- **Belum diuji:** aplikasi ketiga, SketchUp/PDF-XChange asli, dan tampilan 17.3 di layar. PDF-XChange bisa saja menampilkan judul dokumen, bukan nama file.

- **2026-12-23 (eksekusi 17.2):** pengingat deadline di app native (`proto-d2d/src/reminder.rs`, banner di panel, notch, jam di ketik cepat/kalender/Pengaturan; jam disimpan lokal di `cache.json`, status pengingat di `reminders.json`). `cargo test --release` lulus (core 107, native 114, 1 diabaikan). Dicek visual dengan salinan uji berdata palsu: notch, banner, "Sudah tahu", Pengaturan, kalender. Belum dicek: notifikasi Windows saat diklik, sleep/kunci layar sungguhan, akun Google asli. Batas yang diketahui: "jam 2" dibaca 02.00; jam bisa hilang bila hapus gagal lalu dibuang atau tugas berulang.
- **2026-12-23 (permintaan user):** mulai 17.2, maksimalkan agent paralel (satu penulis per file; yang berbagi file berurutan).
- **2026-12-23 (eksekusi 17.1):** dua jalur kehilangan data diperbaiki di `core/`: tugas offline yang dicentang tetap di antrean (bisa diurungkan); 429/5xx pada centang, urungkan, edit, dan refresh token masuk antrean; tulisan baru antre di belakang op lama tugas yang sama. `cargo test --release` lulus (core 102, native 85, 1 diabaikan). Belum dicoba di app terpasang atau akun Google asli.
- **2026-12-23:** rancangan v0.8.0 (`DEVELOPMENT.md` Fase 17) disahkan user. **Tugas berikutnya: 17.1 perbaikan kehilangan data.**
- **2026-12-23 (grilling v0.8.0):** keputusan di `DEVELOPMENT.md` Fase 17. Urutan kerja: kehilangan data → pengingat deadline → Ingatan File (didahului uji judul jendela). **Sesudah v0.8.0 rilis: ingatkan user soal v0.8.1 (tautan berlapis: file sejenis + seluruh proyek).**
- **2026-12-23 (diskusi, Ingatan File):** dicatat sebagai Fase 17 di `DEVELOPMENT.md` + mockup interaktif. Berikutnya: user menilai mockup, lalu uji judul jendela di laptop. Belum ada kode; Tahap 0 (kehilangan data) belum dikerjakan.
- **2026-12-23 (diskusi):** Analisa celah UX (Opus + agy Neon), ringkasan di `agent_analysis/2026-12-23_ux-gap/sintesa.md`. Temuan utama: belum ada pengingat selain saat laptop bangun/dibuka; ada jalur kehilangan perubahan (Urungkan tugas offline, error 429/5xx tidak diantre); auto-hapus 7 hari tidak jalan di native. Belum ada keputusan, tidak ada perubahan kode. Putaran 2 (arah produk, `arah-opus.md` + `arah-agy.md`): pendekatan berbeda dan uji 5 hari (tugas punya jam vs menyangkut file) ditambahkan ke sintesa.md.
- **2026-12-23:** Audit instruksi: `AGENTS.md` aturan 1 diperbarui (app native yang dirilis, Tauri berhenti di v0.5.0). Tidak ada perubahan kode.
- **2026-12-23:** Merapikan catatan: riwayat dipindah ke `PROGRESS_ARCHIVE.md`, `AGENTS.md`/`CLAUDE.md` diperbarui. Tidak ada perubahan kode.
- **2026-12-23:** Catatan dan analisa di-commit lokal (belum diunggah). Repo publik: nama proyek asli jangan ditulis di file yang di-commit; pakai samaran "RS TUV" / "Waduk Sari". Gambar yang memuat nama asli hanya disimpan lokal.
