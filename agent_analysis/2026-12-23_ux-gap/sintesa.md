# Sintesa celah UX See (2026-12-23)

Sumber: `opus.md` (subagent Opus medium) dan `agy.md` (agy Gemini Neon medium), brief sama, tidak saling melihat. Diperiksa ulang oleh orkestrator dari kode; app tidak dijalankan. Belum ada keputusan user.

## Kesimpulan

See sudah jadi daftar tugas yang baik, tetapi belum jadi pengingat. Pemberitahuan tugas hanya muncul saat laptop bangun atau dibuka kuncinya (`proto-d2d/src/app.rs:345`), satu kalimat tanpa nama tugas (`app.rs:456`). Kerja berjam-jam tanpa mengunci laptop = tidak pernah diingatkan.

## Tahap 0: perbaiki dulu (menyangkut kepercayaan)

| Masalah | Bukti | Cek orkestrator |
| --- | --- | --- |
| Tugas dibuat saat offline, dicentang, lalu Urungkan: hilang | `core/src/google_api.rs:1069`, `core/src/storage.rs:564` | terbaca di kode |
| Google sibuk (429/5xx): centang/edit tidak masuk antrean, perubahan hilang | `core/src/google_api.rs` (`classify_http_error`, hanya Network/AuthExpired diantre) | terbaca di kode (dicek pada jalur centang) |
| Laptop dimatikan saat sync sibuk: ketikan bisa hilang | tidak ada penanganan akhir sesi Windows | celah nyata, kehilangan masih dugaan |
| "Auto-hapus 7 hari" tertulis, tidak pernah jalan | `proto-d2d/src/sync.rs:538` (`false`) | terbaca di kode; perlu keputusan user |
| Klik notifikasi Windows tidak membuka apa pun | `proto-d2d/src/tray.rs:53` | terbaca di kode |
| Lewat tengah malam saat offline, "Hari ini" bisa meleset | `proto-d2d/src/data.rs:244` | belum dicek ulang |

## Tahap 1: jadikan pengingat

1. Pengingat berjam ("jam 14"), disimpan lokal karena Google Tasks hanya menyimpan tanggal. Konsekuensi: tidak berbunyi di HP.
2. Pengingat yang tertahan Mode Fokus / layar penuh disusulkan sesudahnya, bukan dibuang.
3. Popup bangun lebih jarang dan menyebut nama tugas.
4. Tawaran autostart sekali, dan tombolnya ada di Pengaturan.
5. Angka notch = terlewat + hari ini (sekarang semua tugas terbuka); titik bila ada tugas baru dari HP/AI.

## Tahap 2: jadikan kebiasaan

Tampilan "Hari ini", "pindahkan semua yang terlewat", tugas berulang lokal, login pertama yang jelas, alasan "perubahan gagal" yang terbaca.

## Tahap 3: ambisius

1. Pengingat yang menunggu jeda (tidak memotong saat sedang mengetik / layar penuh).
2. Catatan menempel ke file CAD: muncul saat file itu dibuka.
3. Tinjauan mingguan 3 menit untuk tugas yang terus ditunda.

## Saran orkestrator (disimpan atas permintaan user)

Urutan: (1) perbaiki kehilangan data, (2) pengingat berjam dan susulan pengingat yang tertahan. Ritual pagi/sore dan tinjauan mingguan belakangan, karena mudah terasa cerewet. Ini saran, belum keputusan.

## Arah produk: See mau ke mana? (putaran 2)

Sumber: `arah-opus.md` (Opus low) dan `arah-agy.md` (agy Neon), brief sama, tidak saling membaca laporan putaran ini (keduanya membaca sintesa ini). Belum ada keputusan user.

**Sekarang:** keduanya sepakat See sedang menjadi daftar tugas yang makin rapi, padahal masalah asalnya lupa melihat daftar. Diteruskan begitu saja, hasilnya Todoist kecil untuk satu orang (dugaan).

### Pendekatan yang berbeda

| Pendekatan | Janji | Wujud paling jauh | Harga / risiko | Usul |
| --- | --- | --- | --- | --- |
| Penjaga Waktu | Yang punya jam tidak lewat | Tanpa panel: pita tipis "sekarang + berikutnya" | Jam hanya di laptop, HP diam; bisa cerewet | Opus, agy (pilihan agy) |
| Ingatan File | Buka file, langsung ingat sampai mana | Ingatan proyek: titik berhenti, permintaan klien, alasan keputusan | Nama file berubah; tugas tanpa file tidak tertangkap | Opus (pilihan Opus), agy |
| Satu Saja | Tidak perlu memilih | See hanya satu kalimat di tepi layar | Salah pilih terasa bodoh | Opus |
| Kurir AI | Bicara sekali ke AI, sisanya datang | See hanya mengantar hasil dan minta ya/tidak | Mati bila sesi AI tidak dibuka; memakai jatah langganan | Opus, agy |
| Jejak Kerja | See mengingat yang sudah dikerjakan | Riwayat jam per proyek, tanpa daftar tugas | Terasa diawasi; lepas dari Google Tasks | Opus |
| Meja Revisi Visual | Revisi, gambar, checklist di satu meja | Papan proyek lokal dengan gambar tempel | Kerja besar; bisa jadi PureRef/Notion mini | agy |
| Alarm lewat Google Calendar | Jam diketik di laptop, HP ikut bunyi | See jadi pintu cepat ke kalender | Perlu izin Calendar lagi, login ulang, verifikasi Google; scope baca baru dihapus di v0.7.0 | orkestrator, belum dikaji |

### Sejauh-jauhnya (usul orkestrator)

**See = ingatan kerja di tepi layar.** Ia tidak menunggu dibuka; tiga hal yang memanggilnya:

1. **Waktu:** jam tiba, disampaikan saat tangan berhenti, menyebut nama tugas.
2. **File:** gambar dibuka, catatan "sampai mana" dan revisi klien muncul.
3. **Tutup kerja:** file ditutup atau hari selesai, satu pertanyaan: "Lanjut dari mana besok?"

Di ujungnya panel daftar tinggal arsip, AI menyusun isinya lewat Google Tasks, dan membuka proyek setahun lalu masih memperlihatkan alasan tiap keputusan.

Argumen melawan: ini tiga produk sekaligus untuk satu pemakai dan satu perawat. Bangun satu pemicu dulu, yang lain menunggu bukti.

### Uji 5 hari sebelum membangun (tanpa kode)

Tiap tugas baru, catat dua hal: punya jam atau tidak, menyangkut file tertentu atau tidak. Sekali saja, lihat apakah judul jendela aplikasi CAD memuat nama file.

- Banyak yang punya jam: Penjaga Waktu dulu.
- Banyak yang menyangkut file dan nama file terbaca: Ingatan File dulu.
- Dua-duanya sedikit: jangan bangun keduanya; pertimbangkan Satu Saja.

Tetap berlaku apa pun arahnya: perbaiki kehilangan data (Tahap 0) lebih dulu.

Catatan cek: bahan Ingatan File ada di kode (`system.rs` `watch_foreground`, `features/cards/links.rs`, timer 2 detik di `window.rs`). Yang belum diuji: judul jendela CAD, ganti file di jendela yang sama, CAD yang jalan sebagai Administrator.

## Perlu keputusan user

- Auto-hapus 7 hari: nyalakan (hapus permanen) atau buang tulisannya.
- Tugas tanpa tanggal: tetap "hari ini" (cepat jadi merah) atau dibiarkan tanpa tanggal.
- Tombol pintas: `Alt+Shift+Y` (sekarang) atau `T` (spek).

## Jangan dibuat

Swipe, screen reader (sudah ditolak), AI di dalam app, popup yang merebut fokus, poin/streak, kalender penuh.
