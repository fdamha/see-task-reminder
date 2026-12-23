# Arah See: mau ke mana? (Opus, 2026-12-23)

Bahan: `sintesa.md`, `DEVELOPMENT.md`, `PROGRESS.md`, sebagian `PROGRESS_ARCHIVE.md`, dan sebagian kode `proto-d2d/src` serta `core/src`. App tidak dijalankan. **[F]** = fakta dari file, **[D]** = dugaan.

## Jawaban singkat

See sekarang bergerak menjadi klien Google Tasks yang makin rapi. Itu jalan yang aman tetapi cepat mentok. Arah yang saya pilih: **See menjadi ingatan yang menempel pada file kerja**. Buka gambar, dan yang perlu diingat tentang gambar itu muncul. Tidak ada daftar yang harus diperiksa.

## 1. Arah yang tersirat sekarang

**Yang terbaca**
- [F] Tujuan awalnya "mengatasi kebiasaan lupa tugas harian" tanpa memakan ruang kerja (`DEVELOPMENT.md` bagian 1).
- [F] Fase 6, 9, 10, 11, 12, dan 13 sebagian besar soal kartu: bento, warna, ukuran kotak, urutan, animasi, tab. Fase 15 menulis ulang semuanya ke native dengan target setara app lama (`DEVELOPMENT.md` bagian 5).
- [F] Pemberitahuan tugas hanya muncul saat laptop bangun atau dibuka kuncinya, dan hanya berisi jumlah (`app.rs:345`, `app.rs:462`).
- [F] See sudah mencatat aplikasi lain yang terakhir dipakai, tetapi hanya untuk mengembalikan keyboard (`system.rs`, `watch_foreground`).
- [F] Catatan tugas sudah mengenali alamat file seperti `D:\...` (`features/cards/links.rs`).
- [F] Rencana sejak awal: AI menyusun tugas lewat MCP, See menampilkannya (`DEVELOPMENT.md` bagian 1).

**Bacaan saya**
- [D] Tenaga terbanyak masuk ke *cara daftar terlihat*, padahal masalah awalnya *lupa melihat daftar*. Daftar terindah pun kalah kalau tidak dibuka.
- [D] Modal paling khas See bukan kartunya, melainkan posisinya: selalu hidup, sangat ringan, dan tahu aplikasi apa yang sedang dipakai. HP dan situs Google Tasks tidak punya itu.

**Bila diteruskan begitu saja** [D]: v0.8 sampai v1.0 berisi tampilan Hari ini, tugas berulang, statistik, dan pengaturan. Hasilnya mirip Todoist versi kecil, dengan satu pemakai dan satu perawat. Setiap fitur menambah kerja rawat, tetapi pemakai tetap harus ingat membukanya.

## 2. Lima pendekatan yang berbeda

### A. Penjaga Waktu: See adalah alarm yang sopan
**Janji:** "Yang punya jam tidak akan lewat."

**Hari biasa:** Pagi, pemakai mengetik "telepon Pak Andi jam 14". Ia menggambar sampai siang tanpa melihat See. Pukul 13.55 ia masih menarik garis, jadi See menunggu tangannya berhenti. Sebuah baris kecil muncul: "Telepon Pak Andi, 5 menit lagi". Ia memilih "tunda 10 menit" dan See benar-benar kembali.

- **Wujud paling ekstrem:** tidak ada daftar, hanya garis waktu tipis di tepi layar dengan titik yang turun mendekati "sekarang".
- **Langkah pertama:** kenali "jam 14" di quick add, simpan lokal, munculkan satu pemberitahuan bernama tugas.
- **Dibuang:** kartu besar, tata letak, tab warna.
- **Risiko terbesar:** jam hanya ada di laptop ini, jadi HP tidak ikut berbunyi. Bila laptop tidur, alarm terlewat.
- **Batal bila:** dalam dua minggu, kurang dari 3 tugas per minggu benar-benar punya jam. Artinya kalender HP sudah cukup.

### B. Ingatan File: See menempel pada pekerjaan (bukan daftar)
**Janji:** "Buka filenya, dan kamu langsung ingat sampai mana."

**Hari biasa:** Pemakai membuka `rumah-andi.skp`. Di tepi layar muncul dua baris: "Kemarin berhenti di tangga" dan "Klien minta jendela dapur digeser". Ia mengerjakan keduanya dan mencentang. Saat pindah ke file lain, isinya ikut berganti. Sore, waktu file ditutup, See bertanya satu baris: "Lanjut dari mana besok?"

- **Wujud paling ekstrem:** panel daftar hilang. Setiap file punya ingatan sendiri: titik berhenti, permintaan klien, keputusan, riwayat revisi. File yang lama tak disentuh tetapi punya janji akan memanggil sendiri. Tugas tanpa file tinggal di satu file bayangan bernama "Umum".
- **Langkah pertama:** pakai alamat file yang sudah bisa ditulis di catatan tugas. Bila judul jendela depan memuat nama file itu, notch berganti warna dan menampilkan jumlah tugas file tersebut. Tanpa format data baru, dan ikatannya ikut tersimpan di Google Tasks.
- **Dibuang:** tab kategori sebagai pusat, atur tata letak, tampilan "Semua" sebagai halaman utama.
- **Risiko terbesar:** [D] judul jendela tiap aplikasi CAD berbeda, dan nama file sering berubah (`final`, `final2`). Ikatan salah atau putus akan merusak kepercayaan.
- **Batal bila:** dalam lima hari kerja, kurang dari sepertiga tugas menyangkut file tertentu, atau nama file tidak terbaca dari judul jendela aplikasi utamanya.

### C. Satu Saja: See hanya punya satu tugas
**Janji:** "Tidak perlu memilih. Ini yang sekarang."

**Hari biasa:** Pagi, See mengajukan satu tugas, dan pemakai setuju atau meminta yang lain. Sepanjang hari tepi layar hanya memuat satu kalimat itu. Selesai, kalimat berikutnya datang. Bila tugas yang sama tiga kali dilewati, See bertanya: "Pecah, pindahkan, atau lepaskan?"

- **Wujud paling ekstrem:** tidak ada cara melihat daftar dari See. Daftar lengkap hanya ada di Google Tasks.
- **Langkah pertama:** ganti angka di notch dengan judul satu tugas berbintang, lebar secukupnya. Bintang sudah ada, maksimal 3.
- **Dibuang:** hampir seluruh panel, pencarian, kategori, tata letak.
- **Risiko terbesar:** See memilih tugas yang salah tanpa AI. Aturan sederhana (terlewat dulu, lalu bintang) mudah terasa bodoh.
- **Batal bila:** pemakai membuka Google Tasks atau meminta "yang lain" lebih dari tiga kali sehari.

### D. Kurir: See tidak pernah dibuka, AI yang mengurus
**Janji:** "Bicara sekali ke AI, sisanya datang sendiri."

**Hari biasa:** Senin, pemakai bercerita ke Claude: tiga proyek, dua tenggat, satu klien rewel. AI menyusun tugasnya di Google Tasks. Tugas yang bisa dikerjakan AI (draf pesan, ringkasan, daftar bahan) dikerjakan AI. See hanya mengantar hasil: "Draf balasan Pak Andi siap, lihat?" Pemakai menjawab ya atau tidak.

- **Wujud paling ekstrem:** See tanpa layar sama sekali. Isinya hanya pintu antar dan tombol setuju, sedangkan pekerjaannya terjadi di tempat lain.
- **Langkah pertama:** satu kategori Google Tasks bernama "Dari AI". Tugas baru di sana muncul sebagai satu pemberitahuan berisi judulnya. Pengenal perubahan dari luar sudah menjadi spesifikasi F7, tetapi [F] menurut `sintesa.md` titiknya belum ada di native.
- **Dibuang:** semua pengeditan di See.
- **Risiko terbesar:** bergantung pada langganan dan batas pemakaian AI. Bila AI berhenti, See kosong. Tidak menambah biaya API selama lewat langganan yang ada, tetapi jatahnya terpakai.
- **Batal bila:** dalam dua minggu pemakai tidak memulai percakapan rencana lebih dari sekali tanpa diingatkan.

### E. Jejak Kerja: See mencatat yang terjadi, bukan yang harus terjadi
**Janji:** "Kamu bekerja, See yang mengingat apa saja yang sudah dikerjakan."

**Hari biasa:** Pemakai tidak menulis tugas. See mencatat diam-diam file apa yang aktif dan berapa lama. Sore tersaji: "Rumah Andi 3 jam 10 menit, Kios 40 menit". Klien bertanya "sudah berapa lama revisinya?", dan jawabannya ada. File yang ditinggal seminggu disebut sebagai pekerjaan yang mungkin menggantung.

- **Wujud paling ekstrem:** daftar tugas hilang, diganti riwayat. Rencana ditebak dari pola, dan tagihan klien keluar dari catatan itu.
- **Langkah pertama:** catat judul jendela depan dan durasinya ke satu file lokal selama seminggu, lalu tampilkan ringkasannya sekali.
- **Dibuang:** Google Tasks sebagai pusat data.
- **Risiko terbesar:** terasa seperti diawasi. Catatannya sensitif, harus tetap di laptop dan mudah dihapus.
- **Batal bila:** setelah seminggu, ringkasannya tidak mengubah satu keputusan pun.

## 3. Perbandingan

| | A. Penjaga Waktu | B. Ingatan File | C. Satu Saja | D. Kurir | E. Jejak Kerja |
| --- | --- | --- | --- | --- | --- |
| Inti | jam | file | satu pilihan | percakapan AI | riwayat |
| Asumsi yang dibalik | harus dibuka dulu | tugas itu daftar | semua harus terlihat | See tempat bekerja | rencana dulu |
| Yang memicu | waktu | file dibuka | tugas selesai | AI selesai | tidak ada |
| Khas di laptop CAD | rendah | sangat tinggi | sedang | rendah | tinggi |
| Bahan yang sudah ada | sebagian | paling banyak | banyak | sebagian | sebagian |
| Google Tasks | tetap, jam lokal | tetap penuh | tetap penuh | tetap penuh | ditinggalkan |
| Batasan dilanggar | tidak | tidak | tidak | jatah AI | sumber data |
| Usaha [D] | kecil | sedang | kecil | sedang | sedang |

RAM: [F] pengukuran data palsu di arsip menunjukkan commit idle sekitar 12 MB; akun asli belum diukur. [D] Kelima arah muat di bawah 60 MB karena tidak ada yang butuh komponen berat.

## 4. Pilihan saya: B, Ingatan File

**Alasan**
1. **Menjawab masalah aslinya.** Orang lupa melihat daftar, tetapi tidak lupa membuka file yang dikerjakan. Pengingatnya menumpang pada kebiasaan yang sudah ada.
2. **Sulit ditiru HP.** Google Tasks, Todoist, dan kalender tidak tahu file apa yang sedang terbuka. See berada di tempat yang tepat.
3. **Bahannya sudah ada.** Pelacak jendela depan, alamat file di catatan, dan notch sudah berjalan. Yang kurang adalah menyambungkannya.
4. **Tidak melanggar batasan.** Alamat file tersimpan di catatan Google Tasks, jadi AI lewat MCP pun bisa membuat tugas yang menempel ke file.

**Sejauh apa bisa dibawa** [D]
1. *Mengenali:* notch berubah saat file yang punya tugas dibuka.
2. *Mengingat:* catatan "sampai mana" saat file ditutup, muncul lagi saat dibuka.
3. *Mengumpulkan:* satu proyek terdiri dari beberapa file (CAD, PDF, folder), semuanya berbagi satu ingatan.
4. *Memanggil:* file dengan tenggat yang lama tak disentuh muncul sendiri. Di sini A masuk sebagai pelengkap.
5. *Mewariskan:* buka proyek setahun lalu, dan alasan setiap keputusan masih ada. Pada titik ini See bukan lagi aplikasi tugas, tetapi ingatan proyek.

**Urutan yang saya sarankan**
1. Perbaiki dulu jalur kehilangan data di Tahap 0 `sintesa.md`. Ingatan yang bisa hilang lebih buruk daripada tidak ada.
2. Uji B tanpa kode: selama lima hari, beri tanda pada setiap tugas, "menyangkut file" atau "tidak". Sekalian lihat apakah judul jendela CAD memuat nama file.
3. Bila lolos, kerjakan langkah pertama B. Bila gagal, pindah ke A.

**Yang belum pasti secara teknis:** [F] pelacak sekarang hanya bereaksi saat pindah jendela. [D] Membuka file lain di jendela CAD yang sama mungkin tidak terdeteksi. Pemeriksaan rutin tiap 2 detik yang sudah ada (`window.rs:305`) bisa dipakai untuk membaca judulnya. CAD yang dijalankan sebagai Administrator juga perlu dicoba.

**Argumen terkuat melawan pilihan saya**

Tugas yang paling sering terlupa justru mungkin yang *tidak* punya file: menelepon, membayar, membalas pesan, membeli bahan. Untuk pekerjaan di dalam file, gambar itu sendiri sudah mengingatkan. Kalau benar, B mengingatkan hal yang tidak akan terlupa dan diam tentang hal yang terlupa. A lebih membosankan, tetapi lebih kecil, lebih pasti, dan langsung menutup celah yang sudah terbukti di kode.

Saya tetap memilih B karena A bisa menjadi bagian dari B, sedangkan A sendirian bersaing langsung dengan alarm HP yang sudah gratis. Tetapi keyakinan ini bergantung pada uji lima hari di atas, bukan pada kode.

## Pertanyaan untuk pemilik

Dari lima hal terakhir yang terlupa, berapa yang menyangkut file tertentu dan berapa yang tidak? Jawaban itu lebih menentukan daripada seluruh laporan ini.
