# Analisa celah UX "See" (Opus, 2026-12-23)

Dasar: v0.7.0 (`proto-d2d/` dan `core/`), dibaca dari kode. App tidak dijalankan.
Singkatan path: `P/` = `proto-d2d/src/`, `F/` = `proto-d2d/src/features/`, `C/` = `core/src/`.
Tanda: **[Fakta]** terbaca di kode, **[Dugaan]** akibat yang disimpulkan dan belum dicoba.
Usaha: S = satu sesi kecil, M = beberapa sesi, L = satu fase.

## 1. Ringkasan

1. App ini daftar tugas yang bagus, tetapi belum menjadi *pengingat*: ia hanya bicara saat laptop bangun atau dibuka kuncinya. Tidak ada pengingat pada jam tertentu.
2. Tepat saat user paling mudah lupa (tenggelam di CAD, layar penuh, Mode Fokus), app diam dan tidak menyusulkan pengingat yang tertahan.
3. "Terlewat" cepat kehilangan arti: tugas tanpa tanggal otomatis jatuh tempo hari ini, lalu besok menjadi merah. Tidak ada cara membereskannya sekaligus.
4. Ada beberapa jalan yang bisa menghilangkan tulisan atau tugas user. Ini harus dibereskan sebelum fitur baru.
5. Urutan saran: perbaiki bug B1-B4, lalu pengingat berjam, susulan setelah fokus, dan ritual pagi/sore.

## 2. Batas Google Tasks (dicek di dokumentasi resmi, 2026-12-23)

- `due` hanya menyimpan tanggal. Jamnya dibuang, dan jam yang dipasang di HP tidak bisa dibaca lewat API.
- Tidak ada cara membuat atau mengatur tugas berulang lewat API.
- `notes` maksimal 8192 karakter. `updatedMin` tersedia untuk mengambil perubahan saja.
- Jadi jam dan pengulangan **harus disimpan lokal** di `cache.json`, dan tidak ikut muncul di HP.

## 3. Temuan, urut dampak

### 1. Tidak ada pengingat pada jam tertentu
- **Masalah:** app tahu tugasnya, tetapi tidak pernah berkata "sekarang waktunya".
- **Skenario:** jam 09.00 user mencatat "kirim gambar ke klien jam 14". Jam 14 ia sedang modeling. Tidak terjadi apa-apa.
- **Bukti [Fakta]:** notifikasi hanya dipanggil saat bangun/buka kunci (`P/app.rs:345-354`) dan saat ada versi baru (`P/app.rs:168-172`). "jam 10" tidak dikenali dan tertinggal di judul (`P/parse.rs:270-300`, tes di `P/parse.rs:493-496`).
- **Usul:** token "jam 14", "14.30", "30 menit lagi" di quick add dan Quick Capture; jam disimpan lokal per tugas; muncul sebagai kartu kecil di samping notch dengan tombol **Selesai** dan **Tunda**.
- **Usaha:** M. **Risiko:** jam hanya ada di laptop ini, jadi UI harus mengatakannya. App harus sedang berjalan (lihat no. 4).

### 2. Pengingat yang tertahan saat fokus hilang selamanya
- **Masalah:** Mode Fokus dan layar penuh membuang popup, bukan menundanya.
- **Skenario:** laptop dibuka pagi hari dan presentasi masih layar penuh. Popup tidak tampil, dan tidak muncul lagi setelah presentasi ditutup.
- **Bukti [Fakta]:** saat fokus aktif popup dilewati tanpa dicatat (`P/app.rs:345-354`). Fokus 1 jam berakhir diam-diam (`P/behavior.rs:174-181`).
- **Usul:** simpan satu tanda "ada yang tertahan". Saat fokus selesai, tampilkan satu ringkasan: "Selama fokus: 1 terlewat, 2 hari ini".
- **Usaha:** S. **Risiko:** kecil. Beri jeda sekitar 30 detik agar tidak muncul saat user hanya Alt+Tab.

### 3. Popup bangun terlalu sering dan isinya terlalu umum
- **Masalah:** pesan yang sama setiap kali akan diabaikan.
- **Skenario:** user mengunci laptop 8 kali sehari. Panel terbuka 15 detik setiap kali, juga saat tidak ada tugas.
- **Bukti [Fakta]:** panel dibuka tanpa memeriksa jumlah tugas, dan jeda pencegah ganda hanya 2 detik (`P/behavior.rs:6,195-203`; `P/app.rs:345-351`). Teksnya "N tugas terbuka, N terlewat", tanpa nama tugas (`P/app.rs:456-463`).
- **Usul:** buka panel hanya bila pertama kali hari itu, setelah pergi lebih dari sekitar 60 menit, atau ada tugas baru yang jatuh tempo. Selebihnya cukup notch. Sebut nama: "Kirim gambar A (terlewat) dan 2 lagi hari ini".
- **Usaha:** S. **Risiko:** ambang waktu perlu dicoba di pemakaian nyata.

### 4. App bisa tidak berjalan tanpa user sadar
- **Masalah:** pengingat yang tidak menyala sama dengan tidak ada.
- **Skenario:** pasang baru, laptop dinyalakan ulang, notch tidak ada. User baru sadar beberapa hari kemudian.
- **Bukti [Fakta]:** pasang baru tidak menyalakan autostart (keputusan, `DEVELOPMENT.md:350`), dan tombolnya hanya ada di menu tray (`P/tray.rs:229`), tidak di Pengaturan (`F/settings/mod.rs:35-68`). Setelah menyala, app hanya menampilkan notch tertutup (`P/main.rs:391-475`).
- **Usul:** keputusan lama tetap dihormati. Tanyakan sekali setelah login pertama: "Jalankan saat Windows mulai?". Tambahkan juga ke Pengaturan. Setelah menyala, tampilkan ringkasan pagi (no. 6).
- **Usaha:** S. **Risiko:** kecil.

### 5. "Terlewat" menjadi kebisingan
- **Masalah:** merah seharusnya berarti gawat, tetapi mudah menjadi keadaan normal.
- **Skenario:** Senin mencatat 6 ide tanpa tanggal. Selasa enam kartu merah dan angka notch merah. Minggu depan warna merah tidak dilihat lagi.
- **Bukti [Fakta]:** tugas tanpa tanggal diberi tanggal hari ini (`F/quickadd/mod.rs:692-695`, `F/capture/mod.rs:335-338`). Satu tugas terlewat cukup membuat notch merah (`P/data.rs:398-436`, `F/notch/mod.rs:62-66`). Tundaan hanya bisa satu per satu.
- **Usul:** (a) tombol "Pindahkan semua yang terlewat ke hari ini" dengan Urungkan; (b) pilihan di Pengaturan: tanpa tanggal = hari ini atau tetap tanpa tanggal; (c) label "Terlewat 3 hari" agar umur tugas terlihat.
- **Usaha:** S-M. **Risiko:** (b) mengubah aturan spec, perlu keputusan user. (a) menulis banyak tugas ke Google, jadi perlu antrean yang benar (B2).

### 6. Tidak ada pembuka dan penutup hari
- **Masalah:** user tidak pernah diajak memilih apa yang penting hari ini.
- **Skenario:** sore hari dua tugas belum selesai. App diam, dan besok keduanya hanya bertambah merah.
- **Bukti [Fakta]:** tidak ada pemicu berbasis jam (timer di `P/window.rs:59-64`). Bintang "Fokus hari ini" hanya daftar ID tanpa tanggal, sehingga bintang kemarin tetap tampil sebagai fokus "hari ini" (`F/focus/mod.rs:29-46`).
- **Usul:** pagi: "Pilih sampai 3 fokus", dengan bintang kemarin ditawarkan lagi. Sore: "2 belum selesai: besok, Senin, atau lepas". Satu layar, bisa dilewati, bisa dimatikan.
- **Usaha:** M. **Risiko:** terasa menggurui. Harus selesai dalam 20 detik.

### 7. Tidak ada tampilan "Hari ini"
- **Masalah:** pertanyaan utama user, "apa yang harus kukerjakan sekarang?", tidak punya tempat.
- **Skenario:** 25 tugas di Semua. Yang jatuh tempo hari ini ada di posisi ke-18, di bawah batas gulir.
- **Bukti [Fakta]:** tab hanya Semua, kategori, dan Selesai (`P/data.rs:361-367`). Urutannya manual, dengan kartu baru di atas, bukan berdasarkan tanggal (`F/cards/view.rs:124-147,336-356`).
- **Usul:** tab "Hari ini" berisi terlewat, hari ini, dan berbintang. Urutan manual di Semua tidak disentuh.
- **Usaha:** S-M. **Risiko:** baris tab lebih padat.

### 8. Angka notch tidak menjawab "seberapa gawat hari ini"
- **Skenario:** notch menulis 25 berwarna merah. Padahal hanya 1 terlewat, 24 lainnya untuk bulan depan.
- **Bukti [Fakta]:** angka = semua tugas induk terbuka (`P/data.rs:398-436`), sedangkan warnanya dari tugas paling mendesak (`F/notch/mod.rs:56-75`).
- **Usul:** angka = terlewat + hari ini. Bila nol, tampilkan centang tenang. Total tetap ada di panel.
- **Usaha:** S. **Risiko:** arti angka berubah, perlu disebut di catatan rilis.

### 9. Tugas dari HP atau agen AI masuk tanpa kabar
- **Masalah:** keunggulan app ini (diisi AI lewat MCP) tidak terasa di layar.
- **Skenario:** agen menambah 3 tugas saat user bekerja. Hanya angka notch yang naik dari 07 ke 10.
- **Bukti [Fakta]:** perubahan dari sync hanya diberi cincin 1,8 detik di kartu, saat panel terbuka (`F/cards/mod.rs:64,1370-1374`). Notch tidak menggambar tanda apa pun (`F/notch/mod.rs:22-90`).
- **Usul:** titik kecil di notch sampai panel dibuka, lalu baris "3 tugas baru dari luar" yang bisa diklik.
- **Usaha:** S. **Risiko:** kecil.

### 10. Tundaan terlalu kasar
- **Skenario:** klien belum membalas. User ingin "2 jam lagi", tetapi pilihannya hanya besok atau hari ini.
- **Bukti [Fakta]:** pilihannya Hari ini, Besok, Senin depan, Tanpa tanggal (`P/snooze.rs:5-18`).
- **Usul:** setelah no. 1 ada: "1 jam lagi", "Sore ini", dan "Besok pagi" memakai jam lokal.
- **Usaha:** S setelah no. 1. **Risiko:** menu kanan sudah panjang, jadi letakkan di kartu pengingat.

### 11. Kebiasaan berulang tidak bisa dicatat
- **Skenario:** "backup proyek tiap Jumat" harus diketik ulang setiap minggu, justru jenis tugas yang paling mudah lupa.
- **Bukti [Fakta]:** parser tidak mengenal "tiap" (`P/parse.rs:270-329`), dan API tidak menyediakannya (bagian 2).
- **Usul:** aturan lokal "tiap Jumat". Saat dicentang, app membuat tugas berikutnya.
- **Usaha:** M. **Risiko:** tugas ganda bila user juga memakai fitur berulang Google di HP, atau bila dicentang di HP saat app mati.

### 12. Login pertama dan login ulang gelap
- **Skenario:** user klik "Login ulang", menutup tab browser, lalu klik lagi. App tampak macet sampai 3 menit tanpa penjelasan.
- **Bukti [Fakta]:** login menahan satu-satunya pekerja sampai 180 detik (`C/google_auth.rs:31`, `P/sync.rs:567-599`), tidak mengirim status "menunggu browser", dan membuang isi pesan galat. File `credentials.json` yang hilang pun tidak disebut.
- **Usul:** status "Selesaikan login di browser" dengan tombol Batal, dan pesan galat yang jelas dengan tombol "Buka folder data".
- **Usaha:** S-M. **Risiko:** menyentuh login, jadi wajib lewat PR.

### 13. "Perubahan gagal" tidak bisa dipahami
- **Skenario:** bar merah berkata "2 perubahan gagal: Coba lagi / Buang". User tidak tahu apa yang akan terbuang.
- **Bukti [Fakta]:** alasan disimpan inti app, tetapi tidak dibaca UI. Bar hanya menampilkan jumlah (`F/header/mod.rs:351-360`). "Buang" langsung jalan tanpa konfirmasi dan tanpa Urungkan (`P/app.rs:710-711`). Kartu hanya diberi titik merah kecil (`F/cards/mod.rs:1303-1311`).
- **Usul:** klik bar membuka daftar: nama tugas, jenis perubahan, alasan. "Buang" per baris dan perlu klik kedua.
- **Usaha:** S-M. **Risiko:** kecil.

### 14. Menangkap tugas masih harus mengetik ulang
- **Skenario:** klien mengirim permintaan di WhatsApp. User harus menyalin, membuka bar, menempel, lalu merapikan.
- **Bukti [Fakta]:** Quick Capture hanya satu baris tanpa keterangan (`F/capture/mod.rs:345`). Bila bar tertutup karena klik ke luar, teksnya dibuang (`P/app.rs:406-408,440-448`).
- **Usul:** (a) simpan draf yang belum terkirim dan tampilkan lagi; (b) bila clipboard berisi teks atau path baru, tawarkan chip "Tempel sebagai keterangan", hanya saat bar dibuka.
- **Usaha:** S. **Risiko:** privasi. Clipboard hanya dibaca saat bar dibuka dan tidak pernah dipantau.

### 15. Hanya di monitor utama
- **Skenario:** CAD di monitor besar, notch di layar laptop yang jarang dilihat.
- **Bukti [Fakta]:** posisi selalu dari monitor utama (`P/window.rs:146-186,355-363`). Pemilih monitor sudah ditunda (`PROGRESS.md:21`).
- **Usul:** naikkan prioritasnya setelah pengingat berjam ada, karena pengingat di layar yang salah tidak terlihat.
- **Usaha:** M. **Risiko:** beda skala DPI, dan monitor yang dicabut.

## 4. Bug dan beda dari spec yang terasa user

| No | Gejala | Bukti | Status |
|---|---|---|---|
| **B1** | Tugas dibuat offline, dicentang, lalu "Urungkan": tugas hilang. Mencentangnya sendiri menghapusnya tanpa masuk Selesai (sudah dicatat di arsip sebagai perilaku lama) | `C/google_api.rs:1069-1074`, `C/google_api.rs:554-556`, `P/app.rs:935-938` | [Fakta] dari alur kode, belum dicoba |
| **B2** | Google sibuk (429/5xx): edit, centang, atau pindah tidak masuk antrean. Layar kembali ke versi lama dengan "Gagal sinkron" | `C/google_api.rs:249-252,1144`, `P/sync.rs:621-632` | [Fakta] |
| **B3** | Tab Selesai menulis "Auto-hapus 7 hari" dan sisa hari di kartu, tetapi sync native tidak menghapus. Penghapusan hanya jalan lewat "Coba lagi" | `P/sync.rs:538` (`false`), `C/google_api.rs:2316`, `F/cards/mod.rs:1811`; app lama memakai `true` (`src-tauri/src/commands.rs:68`) | [Fakta]. Tidak kutemukan keputusan tertulis soal ini. Tanya user dulu, karena menyalakannya menghapus permanen |
| **B4** | Tugas yang diketik saat pekerja sibuk hanya ada di memori. Windows dimatikan saat itu: bisa hilang | tidak ada penanganan akhir sesi Windows di `P/window.rs`; arsip juga mencatat shutdown tidak menunggu pekerja | Celah [Fakta], kehilangan [Dugaan] |
| **B5** | Lewat tengah malam saat offline atau belum login: "Hari ini", "Terlewat", dan kata "besok" bisa meleset sehari | `P/data.rs:244` hanya diisi bila ada cache baru; `P/sync.rs:562` mengirim kosong | [Fakta] |
| **B6** | Klik notifikasi Windows tidak membuka apa pun. Spec 10.4: membuka panel | `P/tray.rs:53-59`, `DEVELOPMENT.md:225` | [Fakta] |
| **B7** | Teks notifikasi berbeda dari spec ("2 terlewat, 3 hari ini") dan tetap muncul walau tidak ada yang mendesak | `P/app.rs:456-463` | [Fakta] |
| **B8** | Popup bangun tidak menampilkan hitung mundur dan tombol "Tahan" | spec `DEVELOPMENT.md:49`; header native hanya punya bar sesi, gagal, dan status (`F/header/mod.rs:346-367`) | [Fakta] |
| **B9** | Memindah kartu ke kategori lain tidak bisa diurungkan, padahal mudah salah lepas | `P/app.rs:732-739` | [Fakta] |
| **B10** | Pintasan `Alt+Shift+Y`, spec `Alt+Shift+T`. Y dulu dipakai karena app lama masih terpasang, dan alasan itu sudah lewat. Pintasan yang bentrok juga gagal tanpa pesan | `P/system.rs:125-136`, `P/main.rs:430-432`, arsip Fase 15.4 | [Fakta]. Pilih satu, lalu samakan |
| **B11** | Pesan versi baru menyuruh klik kanan tray, dan unduhan tidak menunjukkan kemajuan | `P/app.rs:170`, `P/update.rs:127-176` | [Fakta] |

Urutan perbaikan: B1, B2, B4 (menyangkut kehilangan data), lalu B5-B7 (menyangkut kepercayaan pada pengingat).

## 5. Tiga ide ambisius

**A. "Penjaga janji": pengingat yang tahu kapan boleh menyela.**
Pengingat berjam tidak langsung muncul bila user sedang mengetik atau layar penuh. App menunggu jeda alami (tangan berhenti beberapa detik, keluar dari layar penuh, kembali dari istirahat), dengan batas tunggu misalnya 10 menit. Bila diabaikan, notch berdenyut pelan, lalu bertanya lagi sekali. Windows menyediakan waktu input terakhir tanpa hook keyboard, jadi keputusan lama tetap aman. Fondasi: no. 1 dan 2. Usaha: L. Risiko: salah menilai jeda, jadi perlu tombol "Ingatkan tepat waktu" per tugas.

**B. "Tugas menempel ke pekerjaan".**
Tugas dikaitkan ke file atau program, misalnya "cek ukuran tangga" ke `rumah-A.skp`. Saat judul jendela depan memuat nama file itu, notch menampilkan "2 catatan untuk file ini". Ini mengingatkan di tempat yang tepat, bukan hanya waktu yang tepat, dan cocok untuk kerja CAD/3D. Semua lokal, tanpa AI. Usaha: L. Risiko: privasi judul jendela (tidak disimpan, bisa dimatikan) dan nama file yang berubah. Coba dulu dengan satu program.

**C. "Tinjauan mingguan 3 menit".**
Jumat sore, satu layar: selesai minggu ini, tugas yang sudah ditunda 3 kali atau lebih, dan yang tidak disentuh 2 minggu. Tiap tugas mendapat satu keputusan: kerjakan Senin, pecah menjadi subtask, atau lepaskan. Agen AI lewat MCP bisa membantu memecah tugas dari luar app, tanpa biaya API tambahan. Usaha: M-L. Perlu mencatat jumlah tundaan secara lokal, yang sekarang belum ada.

## 6. Yang sebaiknya TIDAK dibangun

- Swipe kartu dan screen reader: sudah ditolak user.
- Jam di dalam `due` Google: dibuang oleh server.
- Menulis jam ke judul tugas secara otomatis: mengotori tampilan di HP dan membingungkan agen AI.
- AI di dalam app: melanggar batas biaya. MCP dari luar sudah cukup.
- Suara keras atau popup yang merebut fokus: berbahaya saat user sedang memberi perintah di CAD.
- Poin, streak, dan grafik produktivitas: menambah rasa bersalah, tidak mengurangi lupa.
- Tampilan kalender penuh, prioritas 4 tingkat, label, dan proyek bertingkat: memakan ruang layar dan tidak tersimpan di Google Tasks.
- Lebih banyak ukuran kartu, warna, atau animasi: bagian ini sudah matang, sedangkan pengingatnya belum.

## 7. Batas analisa ini

- Tidak menjalankan build, tes, atau app, sehingga rasa animasi dan tata letak tidak dinilai.
- `cards`, `quickadd`, `capture`, `palette`, `header`, `notch`, `sync`, dan `google_api` dibaca bagian perilakunya. `gfx`, `paint`, `anim`, `fonts`, `icons`, dan `popover` (murni gambar) tidak dibaca. `tabs`, `category`, dan `editor` hanya sebagian.
- Angka seperti 60 menit, 30 detik, dan 10 menit adalah usulan awal, bukan hasil ukur.
