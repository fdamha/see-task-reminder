# Arah Produk See — Diskusi Strategis (2026-12-23)

*Catatan: **Fakta** merujuk langsung ke file di repo. **Dugaan** adalah penilaian atau skenario yang belum diuji ke pemakai.*

## 1. Arah Tersirat Saat Ini & Risiko Jika Diteruskan

**Fakta dari dokumen dan kode:**
- Tujuan awal See adalah mengatasi lupa tugas harian tanpa memakan layar kerja CAD, dengan RAM target ~25–40 MB dan 0 biaya API AI (`DEVELOPMENT.md`, Bagian 1).
- Namun sejak Fase 6 hingga v0.7.0, sebagian besar tenaga habis untuk **tampilan dan pengelolaan daftar**: Bento grid 2 kolom, ukuran kartu `1×1..2×2`, Mode Atur Tata Letak, gradasi warna kartu, animasi pegas, migrasi ke Direct2D native (prototipe 10–13 MB), hingga rebranding "See" + halaman publik (`DEVELOPMENT.md` Fase 6–16; `PROGRESS.md`).
- Sementara itu, kemampuan **mengingatkan** justru jalan di tempat: pengingat hanya muncul saat laptop bangun atau dibuka kuncinya (`proto-d2d/src/app.rs:345`), dengan teks generik tanpa nama tugas (`app.rs:456`). Scope kalender malah baru dihapus di v0.7.0 (`PROGRESS.md:8`), dan Google Tasks memang hanya menyimpan tanggal tanpa jam maupun pengulangan (`core/src/models.rs:25`).
- Aset besar yang sudah ada di kode tetapi belum dimanfaatkan untuk produk: See sudah memantau perpindahan jendela aktif Windows (`proto-d2d/src/system.rs:43`) dan status layar penuh (`app.rs:339`).

**Dugaan — ke mana See bergerak jika diteruskan begitu saja:**
See sedang bergerak menjadi **papan catatan/to-do desktop tercepat dan tercantik di Windows**, bukan *pengingat*. Masalahnya: papan catatan menuntut pemakai *ingat untuk membukanya*. Saat kerja CAD berjam-jam tanpa mengunci laptop, See diam seribu bahasa (`sintesa.md`). Di sisi lain, menambah terus fitur papan daftar di Direct2D (semua digambar manual tanpa web view) membuat beban perawatan makin berat, sementara halaman publik + verifikasi Google (`PROGRESS.md:10,14`) diam-diam menarik See jadi aplikasi umum — padahal kekuatan utamanya justru dibuat khusus untuk satu pekerja CAD.

---

## 2. Empat Arah Produk yang Berbeda Total

### A. Penjaga Konteks *(membalik asumsi: See tidak perlu dibuka & pemicu bukan waktu)*
- **Janji:** Tugas tidak menunggumu membuka daftar; tugas muncul sendiri tepat saat kamu membuka file CAD, folder proyek, atau aplikasi yang bersangkutan.
- **Hari biasa:** Pagi buka laptop, kamu langsung kerja tanpa membuka See. Siang kamu membuka `Dapur_Budi_Rev3.skp`; di tepi layar langsung muncul 1 kartu tenang tanpa mencuri fokus: *"Revisi tinggi island +2cm (WA Pak Budi)"*. Selesai diubah, kamu centang dan kartu menghilang. Sore saat membuka browser/WA untuk kirim hasil, muncul kartu lain: *"Kirim tagihan DP ke Pak Budi"*. Sepanjang hari daftar besar hampir tak pernah dibuka.
- **Wujud paling ekstrem:** Lapisan memori sadar-konteks untuk seluruh Windows. Notch bukan tombol buka-daftar, melainkan radar pasif yang membaca judul jendela/file aktif, menunggu jeda gerak mouse, lalu membisikkan 1 catatan relevan saja. Panel penuh turun pangkat jadi arsip.
- **Langkah pertama (1 sesi):** Baca judul jendela aktif di hook `on_foreground` yang sudah ada (`proto-d2d/src/system.rs:43`), cocokkan kata kunci di `notes` tugas (misal `[Budi]`), lalu tampilkan strip 1 kartu di tepi layar saat cocok.
- **Dikorbankan:** Bento grid custom (`1×1..2×2`), Mode Atur Tata Letak, dan tampilan banyak kolom.
- **Risiko terbesar:** Salah tebak konteks (muncul terus padahal tidak relevan → mengganggu) atau pemakai lupa memberi penanda konteks saat mencatat cepat.
- **Bukti pembatal:** Setelah 1 minggu kerja CAD asli, mayoritas tugas harian ternyata tidak terikat file/aplikasi tertentu (misal bayar tagihan, telepon tukang) sehingga tetap terlewat.
- **Batasan nyata:** Semua terpenuhi (RAM < 60 MB, tanpa web view, 0 API AI, tetap pakai Google Tasks).

### B. Pita Ritme & Pengingat Jeda *(membalik asumsi: See berbentuk panel daftar)*
- **Janji:** Kamu tidak akan pernah lupa jadwal atau tugas penting saat tenggelam 6 jam di CAD — tanpa perlu sekali pun membuka panel.
- **Hari biasa:** Di tepi layar hanya ada pita tipis permanen menampilkan 1 tugas aktif sekarang dan hitung mundur halus ke pengingat berikutnya (*"14:00 Telepon vendor"*). Saat jam 14:00 tiba tapi kamu sedang aktif menggeser kamera 3D/mengetik, See menahan diri hingga ada jeda 3–5 detik, lalu menyodorkan 1 kartu pengingat bernama tugas + tombol *Selesai / Tunda 15m*. Klik sekali, fokus langsung balik ke CAD, pita lanjut ke tugas berikutnya.
- **Wujud paling ekstrem:** Kopilot ritme harian tanpa panel daftar. Konsep "30 kartu bersaing" dibunuh; See hanya memelihara *"1 hal sekarang + 1 hal berikutnya"*, pengingat berjam & berulang lokal, dan deteksi jeda kerja nyata. Input hanya lewat Quick Capture (`Alt+Shift+N`).
- **Langkah pertama (1 sesi):** Tambah field jam pengingat lokal di `cache.json` + timer yang mengecek jeda input Windows dan status layar penuh sebelum memunculkan kartu pengingat 1 tugas.
- **Dikorbankan:** Panel Bento 2 kolom dan manajemen kategori rumit. **Pelanggaran batasan nyata:** mematahkan aturan "100% Google Tasks" karena jam & pengulangan disimpan lokal (tidak bunyi di HP).
- **Risiko terbesar:** Pengingat terasa cerewet lalu dimatikan, atau pengingat berjam gagal berguna saat pemakai sedang di luar/hanya pegang HP.
- **Bukti pembatal:** Setelah 2 minggu, pemakai ternyata jarang punya tugas berjam ketat di depan laptop, atau lebih sering butuh pengingat di HP saat di lapangan.

### C. Kokpit Eksekusi AI *(membalik asumsi: pemakai yang menata daftarnya sendiri)*
- **Janji:** Kamu cukup menumpahkan pikiran berantakan di mana saja, lalu AI yang memilah dan menaruh hanya 3 prioritas terjelas hari ini di tepi layarmu.
- **Hari biasa:** Pagi kamu ngobrol 2 menit dengan asisten AI yang sudah kamu pakai (Antigravity/Claude lewat MCP, `DEVELOPMENT.md` Bagian 1). AI membaca tugas berantakan, membuang yang tak penting, memecah tugas macet, lalu menuliskan 3 fokus hari ini ke See. Sepanjang hari di depan CAD, See hanya jadi layar bisu untuk melihat 3 kartu itu dan mencentangnya. Besok AI membaca apa yang terus tertunda dan menanyakan apakah mau dipecah atau dibuang.
- **Wujud paling ekstrem:** See berhenti menjadi aplikasi manajemen tugas dan menjadi "layar fisik super ringan (<15 MB)" milik agen AI. Tidak ada editor panjang, drag-reorder, atau Atur Tata Letak — hanya 3 kartu prioritas, 1 pengingat berikutnya, dan 1 pertanyaan keputusan singkat dari AI.
- **Langkah pertama (1 sesi):** Buat 1 file kontrak lokal (misal `today.json` di `%APPDATA%\SeeTaskReminder\`) yang ditulis agen/MCP, lalu tampilkan strip "3 Fokus dari AI" di atas panel See.
- **Dikorbankan:** Kemandirian See sebagai pengelola tugas penuh; fitur organisasi manual (Atur Tata Letak, warna, urut kartu).
- **Risiko terbesar:** Sangat bergantung pada disiplin membuka sesi AI tiap pagi/minggu; kalau malas beberapa hari, isi See basi.
- **Bukti pembatal:** Dalam 2 minggu pemakai menjalankan sesi perencanaan AI kurang dari 2×/minggu, atau merasa lebih cepat merapikan langsung di See.
- **Batasan nyata:** Tetap 0 biaya API AI tambahan (pakai langganan agen/MCP yang sudah ada), RAM < 60 MB, tanpa web view.

### D. Meja Revisi Visual CAD *(membalik asumsi: Google Tasks & teks polos sebagai sumber tunggal)*
- **Janji:** Semua catatan revisi klien, tangkapan layar bagian 3D yang salah, tautan folder proyek, dan checklist hidup dalam satu meja tempel cepat di tepi layar.
- **Hari biasa:** Klien kirim revisi lewat WA → kamu lempar cepat ke Google Tasks di HP. Di laptop, See menariknya masuk kotak masuk; kamu pindahkan ke kartu proyek *"Rumah Pak Budi"*, lalu tempel 1 screenshot sudut dapur (`Ctrl+V` langsung jadi gambar mini di kartu) dan tautan foldernya. Saat revisi di CAD, sekali klik notch semua referensi visual + checklist tampil di tepi layar; klik path langsung membuka Explorer.
- **Wujud paling ekstrem:** Papan proyek *local-first* khusus pekerja visual/CAD di atas Direct2D (yang jauh lebih ringan merender gambar daripada browser), lengkap dengan gambar tempel, jam pengingat, dan pengulangan. Google Tasks diturunkan jadi sekadar *kotak masuk satu arah dari HP*.
- **Langkah pertama (1 sesi):** Dukung tempel 1 gambar dari clipboard ke kartu sebagai PNG kecil di `%APPDATA%\SeeTaskReminder\attachments\` dan tampilkan thumbnail-nya di Direct2D.
- **Dikorbankan:** Kesederhanaan "100% sinkron ke Google Tasks". **Pelanggaran batasan nyata:** mematahkan Google Tasks sebagai sumber tunggal (gambar/jam tidak ikut ke HP) dan **berisiko mendekati batas RAM 60 MB** jika ukuran thumbnail tidak dibatasi ketat.
- **Risiko terbesar:** Scope meledak jadi PureRef/Notion mini dan data lokal berisiko hilang bila laptop rusak tanpa backup.
- **Bukti pembatal:** Setelah 2 minggu, pemakai tetap lebih nyaman memakai PureRef/Explorer/WA Web untuk gambar referensi dan hanya butuh teks singkat di See.

---

## 3. Perbandingan Singkat

| Dimensi | A. Penjaga Konteks | B. Pita Ritme & Jeda | C. Kokpit AI | D. Meja Visual CAD |
| --- | --- | --- | --- | --- |
| Asumsi yang dibalik | Harus dibuka sendiri | Bentuk panel daftar | Manusia menata daftar | Google Tasks teks polos |
| Kekuatan utama | Tepat saat butuh, nol klik | Mustahil terlewat saat fokus | Nol beban mikir & pilah | Paling cocok untuk kerja 3D |
| Kelemahan utama | Gagal untuk tugas umum | Jam lokal tak bunyi di HP | Mati gaya jika lupa buka AI | Berat di RAM & butuh backup |
| Melanggar batasan? | Tidak | Ya (jam lokal, bukan Google) | Tidak | Ya (lokal + risiko RAM) |
| Biaya ubah kode | Kecil (hook sudah ada) | Sedang | Kecil | Besar |

---

## 4. Pilihan & Argumen Terkuat Melawannya

**Pilihan saya: Pendekatan B (Pita Ritme & Pengingat Jeda)** — *setelah lubang kehilangan data di Tahap 0 `sintesa.md` ditutup dulu.*

**Alasan:**
1. **Paling jujur pada masalah asal.** See dibuat agar tidak lupa tugas harian saat tenggelam di CAD (`DEVELOPMENT.md` Bagian 1), dan celah terbesar yang sudah terbukti di kode adalah tidak adanya pengingat selama laptop menyala (`sintesa.md`).
2. **Memakai kekuatan unik Direct2D.** Membangun ulang papan daftar di Direct2D tanpa web view sebenarnya mahal; tetapi membangun pita tepi ultra-tipis + pengingat sadar-jeda yang selalu siaga di bawah 20 MB adalah sesuatu yang *hanya* aplikasi native seperti See bisa lakukan dengan mulus di sebelah software CAD.
3. **Memaksa penyederhanaan.** Begitu identitas See adalah "pengingat sadar-jeda", godaan menambah fitur estetika papan daftar berhenti dengan sendirinya. Setelah B hidup, pemicu konteks ringan dari A bisa dipasang sebagai pelengkap tanpa mengganti identitas.

**Argumen terkuat MELAWAN pilihan ini (dugaan):**
1. **Perangkap "HP vs Laptop":** Pekerja CAD/proyek tidak selalu di depan laptop. Pengingat berjam yang hanya tersimpan lokal di Windows tidak akan berbunyi di HP — justru saat pemakai di luar ruangan atau di lapangan, sistem terasa "bohong" karena tidak mengingatkan.
2. **Garis tipis menuju cerewet:** Orang yang sedang fokus 3D sangat membenci gangguan. Jika deteksi jeda meleset atau pengingat terlalu sering menyela, pemakai akan menyalakan Mode Fokus terus-menerus — dan See kembali mati suri seperti sekarang.
3. **Belum tentu tugasnya memang berjam:** Bisa jadi sebagian besar tugas pemakai memang tidak punya jam pasti (hanya "kerjakan hari ini kalau sempat"). Jika begitu, Pendekatan **A (Penjaga Konteks)** atau **D (Meja Visual CAD)** jauh lebih berguna daripada alarm berjam.
