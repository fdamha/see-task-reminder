# Ide tombol Kantilever Tepi (dasar: cantilever-v3.html)

## Diagnosis: kenapa terasa besar dan generik
- **Kotaknya yang besar, bukan ikonnya.** Ikon 16px duduk di kotak 44x36 dan 40x36. Area klik ikut digambar, padahal cukup terasa.
- **Barisnya memakan tinggi.** Tombol + jarak = 50 dari 124px bagian deadline (40%), dan 58 dari 150px catatan file. Judul kalah berat dari tombol krem.
- **Bentuknya asing.** Badan punya satu kontur, tepi layar, dan lengkung cekung. Tombolnya kotak bulat radius 10 yang bisa milik aplikasi apa saja, jadi terbaca "ditempel".
- **Letaknya tanpa alasan.** Tiga kotak berkumpul di kiri bawah (336-476), kanan bawahnya kosong, dan tidak memanfaatkan tepi layar.

## Aturan bersama (berlaku untuk keempat ide)
- Lebar tetap 368: x 312 sampai 680. Semua y di bawah dihitung dari **atas bagian terbuka** (`s`): `s = y1`, kecuali catatan file di gabungan `s = y1 + 46`. `H` = tinggi bagian itu.
- Tinggi bentuk: deadline `H + 112` (antrean), catatan file `H`, gabungan deadline aktif `H + 48` (baris file), gabungan catatan aktif `46 + H`. `split` warna = `H` pada deadline aktif, 46 pada catatan aktif. `vQueue`, `vFileRow`, dan `sep` digeser `H - 124`.
- Ikon v3 dipakai ulang, 16px, garis 1.5. Area klik transparan, minimal 32x32, tidak saling tumpuk.
- **Tidak ada tooltip kotak.** Saat hover/fokus, nama aksi (11px, 600, warna ikon) menggantikan teks meta kanan di baris pertama, rata kanan. Teks hanya muncul saat itu dan tidak menutupi isi. `aria-label` tetap.
- Warna: utama deadline `#f5f1e8`, utama file `#b6d4f7`, ikon di atas isian utama `#111214`, ikon lain `#ecece8`.
- Isi pilihan waktu: `30m`, `1j`, `16.00`, `bsk 9`, dan ikon jam (jam lain); 11px, 600, angka tabular. Nama lengkap ("Besok 09.00") muncul saat hover. Esc = kembali.
- "Jam lain" memakai form v3 (lebar sekitar 230) pada posisi yang disebut tiap ide.
- Gerak memakai pegas v3 (omega 15). Tekan = isi mengecil ke 92% selama 80 ms. `prefers-reduced-motion`: langsung ke keadaan akhir. Fokus keyboard: lingkar 2px `#f5f1e8`, r 17.

## Ide 1: Ayunan Pintu
**Gambaran.** Simbol bukaan pintu di denah. Tepi layar = dinding, engselnya di tepi, dan busur tipis membuka ke kiri. Tiga aksi duduk di sepanjang ayunan itu. "Set waktu" membuka pintu lebih lebar.

**Ukuran (H = 124, deadline dan catatan file).**
- Engsel `C = (680, 62)`. Busur R 58: `M680 4 A58 58 0 0 0 680 120`. Isian putih 5%, garis 1px putih 16%.
- Pusat ikon pada jari-jari 40, sudut -54, 0, +54 derajat: atas `(656.5, 29.6)`, tengah `(640, 62)`, bawah `(656.5, 94.4)`. Area klik lingkaran r 18 (jarak antarpusat 36.3).
- Utama selalu di **tengah**, paling dekat dengan kursor yang datang dari kiri: lingkaran isi r 14. Dua lainnya ikon polos.
- Deadline: atas Nanti, tengah Selesai, bawah Sudah tahu. File: atas Nanti, tengah Sudah tahu, bawah Set waktu.
- Teks deadline: baris meta y 50 (ikon jam y 37), hitung mundur pindah ke x 462 rata kiri, judul y 78. Teks file: 38, 66, 86 (ikon klip y 26). Teks berhenti di x 606; judul lebih panjang turun jadi dua baris (y 70 dan 91, meta naik ke 42).
- Tinggi: deadline 236, file 124, gabungan deadline 172, gabungan catatan 170.

**Set waktu (H = 184).** Engsel `(680, 92)`, R 58 menjadi 86. Lima pilihan pada jari-jari 64, sudut -72, -36, 0, 36, 72: `(660.2, 31.1) (628.2, 54.4) (616, 92) (628.2, 129.6) (660.2, 152.9)`, area klik r 18, urut atas ke bawah. Di engsel ada panah kembali: ikon di `(664, 92)`, area 32x32 (x 648-680). Form jam lain: x 336, y 120. Gabungan catatan menjadi 230. Bentuk tumbuh 30px ke atas dan ke bawah, jadi **engsel tidak bergeser di layar** dan kursor tetap di tempat.

**Perilaku.**
- Buka: busur menyapu dari 0 ke R 58 dalam 220 ms sesudah badan hampir selesai melebar; ikon muncul searah sapuan, selang 30 ms.
- Hover: potongan busur di depan ikon (sudut ikon +/-27, atau +/-18 pada mode waktu) menebal ke 2.5px warna utama; ikon bergeser 2px keluar searah jari-jari.
- Klik: busur menutup kembali ke engsel (160 ms), lalu badan berganti isi. Selesai: busur berubah hijau `#9ec97f` lebih dulu.

**Untung:** punya arti di dunia arsitek, bulat, menempel tepi, dan ruang teks utuh. Set waktu adalah gerak yang sama diperbesar. **Rugi:** lebar judul berkurang 56px; perlu hitungan sudut; sisi kanan harus dijaga tetap sepi.

## Ide 2: Rel Tepi
**Gambaran.** Tiga ikon berdiri di jalur tegak yang menempel tepi layar, tanpa kotak. Seperti rel yang ditanam di dinding; yang bergerak hanya satu penanda cahaya.

**Ukuran (H = 116).**
- Jalur x 640-680, tanpa isian dan tanpa garis pembatas. Pusat ikon x 660, y 22, 58, 94. Area klik 40x36, menyentuh piksel terakhir layar: kursor bisa dilempar ke kanan.
- Penanda: batang 3x20, radius 1.5, x 677-680, setinggi ikon utama, warna utama. Ikon utama berwarna utama, lainnya `#ecece8` 80%.
- Urutan atas ke bawah: utama, Nanti, lalu Sudah tahu (deadline) atau Set waktu (file).
- Teks deadline y 48 dan 76; file 36, 64, 84; batas kanan x 628.
- Tinggi: deadline 228, file 116, gabungan deadline 164, gabungan catatan 162.

**Set waktu (H = 200).** Isi rel berganti menjadi 6 baris 40x32, pusat y 20, 52, 84, 116, 148, 180: lima waktu lalu panah kembali. Form jam lain: x 336, y 112. Gabungan catatan 246.

**Perilaku.** Hover: penanda **meluncur** ke ikon yang ditunjuk (140 ms) dan memanjang ke 28; saat kursor pergi, ia kembali ke utama. Tekan: penanda melebar ke 6px. Ganti ke waktu: ikon lama naik 8px dan pudar, waktu masuk dari bawah.

**Untung:** paling tenang, paling hemat tinggi, paling mudah dibuat, target tercepat. **Rugi:** paling dekat ke bilah alat biasa; keuntungan tepi hilang bila ada monitor kedua di kanan; mode waktu cukup tinggi.

## Ide 3: Kuncup Kontur
**Gambaran.** Tombol adalah konturnya sendiri. Saat diam, tepi kiri tetap satu garis lurus dengan tiga ikon di baliknya. Ketika kursor mendekat, garis dan cahayanya menggembung memeluk ikon itu.

**Pengecualian tepi lurus.** Garis hanya melengkung di bawah kursor, satu kuncup pada satu waktu, lalu lurus lagi. Lengkung di sini berarti "ini yang akan ditekan", bukan bentuk tetap.

**Ukuran (H deadline 124, H file 144).**
- Pusat ikon x 332, y 38, 72, 106. Area klik x 302-346, tinggi 34. Urutan: utama, Nanti, aksi ketiga. Ikon utama berwarna utama.
- Kuncup setinggi 40, menonjol 10, pada pusat `yc`: `(312,yc-20) C(312,yc-9)(302,yc-9)(302,yc) C(302,yc+9)(312,yc+9)(312,yc+20)`. Disisipkan ke path kontur, jadi badan, garis, dan cahaya ikut.
- Teks mulai x 360 sampai 662. Deadline y 52 dan 80; file 50, 78, 98. Baris terlipat: ikon berpusat x 332, teks x 360.
- Tinggi: deadline 236, file 144, gabungan deadline 172, gabungan catatan 190.

**Set waktu (H = 236).** Enam titik di tepi kiri, pusat y 38, 70, 102, 134, 166, 198 (area tinggi 32): lima waktu lalu kembali. Teks waktu berpusat x 334. Kuncup bisa diseret menyusuri tepi dan berhenti di tiap titik; klik biasa tetap berlaku. Form jam lain: x 360, y 116. Gabungan catatan 282.

**Perilaku.** Kuncup tumbuh 160 ms, **mengalir** ke ikon tetangga (yc ikut pegas), surut 200 ms. Tekan: tonjolan 10 menjadi 5. Klik: kuncup melesat ke kanan sebagai cahaya, lalu badan berganti isi.

**Untung:** paling menyatu dengan "satu kontur" dan paling dekat dengan arah datang kursor. **Rugi:** mengusik tepi lurus yang sudah diputuskan pemilik; kontur, cahaya, dan area klik dihitung ulang tiap bingkai; mode waktu sangat tinggi.

## Ide 4: Garis As
**Gambaran.** Garis as dengan bulatan di gambar kerja. Garis pemisah yang sudah ada menjadi sumbu, dan aksi adalah simpul bulat kecil yang tertusuk di atasnya. Saat memilih waktu, sumbu yang sama menjadi garis waktu.

**Ukuran.**
- Deadline H 100, sumbu y 88. File H 128, sumbu y 104. Garis 1px putih 18%, x 336-680, menyentuh tepi layar.
- Simpul diameter 24 di x 572, 612, 652; area klik 36x36; ikon diskala 0.8. Utama di paling kanan (652), berisi warna utama; lainnya berisi warna badan dengan garis 1px putih 30%. Garis terputus di balik simpul.
- Urutan kiri ke kanan: aksi ketiga, Nanti, utama. Teks tetap di posisi v3 (deadline 29 dan 57; file 28, 55, 75), batas kanan 662.
- Garis `sep` v3 dihapus pada mode deadline karena sumbu menggantikannya; `split` warna = 88.
- Tinggi: deadline 212, file 128, gabungan deadline 148, gabungan catatan 174.

**Set waktu (H tetap 128).** Simpul kalender meluncur ke x 348 dan menjadi titik "sekarang" (klik = kembali). Lima waktu di x 408, 466, 524, 582, 640: titik diameter 8 pada sumbu, label berpusat di y 94, area klik 56x36 (y 80-116). Form jam lain: x 376, y 88, menggantikan titik.

**Perilaku.** Hover aksi: simpul 24 menjadi 28, garis di kirinya menyala sampai simpul. Hover waktu: garis terisi biru dari "sekarang" sampai titik itu, jadi lamanya terlihat. Tekan: simpul mengecil ke 22. Klik: cahaya berlari di sumbu ke tepi layar (180 ms).

**Untung:** bentuk paling pendek di gabungan, Set waktu paling bermakna, dan tidak menambah tinggi. **Rugi:** susunan masih mendatar; jarak waktu tidak berskala (berurutan saja); simpul 24px kecil di layar beresolusi tinggi, jadi skala DPI wajib benar.

## Rekomendasi
1. **Ayunan Pintu** untuk dibuat lebih dulu. Paling menjawab "bulat, vertikal, sesuai tema, jangan generik" sekaligus, tepi kiri tetap lurus, dan engsel diam saat Set waktu dibuka.
2. **Garis As** sebagai pembanding, karena logikanya berlawanan (mendatar, sangat tipis).
3. Rel Tepi adalah cadangan aman. Kuncup Kontur paling berani, tetapi pilih hanya bila pemilik rela tepi kirinya bergerak.

Urutan uji di prototipe: (a) jarak kursor dari tab ke aksi utama, (b) ikon terbaca tanpa hover, (c) judul panjang dua baris. Koordinat di atas hasil hitungan, belum dilihat di layar; lebar huruf Poppins perlu dicek saat dibuat.
