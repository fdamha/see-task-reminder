# Ide Set waktu untuk Kuncup Kontur (dasar: tombol.html, ide "kuncup")

## Diagnosis: kenapa Set waktu versi Kuncup kurang sreg
- Kuncup berarti "tombol ini akan ditekan". Sebagai penunjuk waktu artinya kabur: bentuknya sama untuk 30 menit dan besok pagi.
- Pilihannya teks semua (`30m`, `1j`, `bsk 9`), jadi harus dibaca satu per satu.
- **Arah baru:** klik kalender, empat **gambar** waktu langsung muncul, satu klik lagi selesai. Bentuk gambarnya sudah berbeda sebelum angkanya dibaca.

## Aturan bersama (semua ide)
**Kerangka.** Lebar 368, x 312-680. Semua y dihitung dari `s`: catatan file `s = y1`, gabungan `s = y1 + 46`. Isi catatan tetap di y 50, 78, 98 (x 360-662).
- **Atas bentuk diam, hanya bawah yang turun.** Selama Set waktu `y1` dikunci (panggung 500: file 178, gabungan 155), bukan `YC - h/2`. Di aplikasi asli, bila bawah layar tidak cukup, seluruh bentuk naik secukupnya.
- Mata `(332, 38)` dan Nanti `(332, 72)` tetap di tempat dan berfungsi; mata menjadi `#ecece8` supaya biru hanya menandai waktu.
- Kalender `(332, 106)` menjadi simpul **kembali**: lingkaran r 12, isi `#26303d`, garis 1.2 `#b6d4f7`, ikon skala 0.8, area x 314-350, y 89-123.
- Gabungan: tinggi `46 + H`, `split` tetap 46: merah di atas, biru di bawah.

**Empat gambar waktu** (kotak 24, garis 1.5, ujung bulat; "isi" = diwarnai penuh). Warna diam `#ecece8`, hover `#b6d4f7`.
- `gSetengah` (30 menit), jam terisi separuh: lingkaran `(12,12)` r 9 garis; isi `M12 3A9 9 0 0 1 12 21Z`.
- `gSejam` (1 jam), jam terisi penuh: lingkaran `(12,12)` r 9 isi; jarum `M12 12V5.5` warna badan `#26303d`, 1.8px.
- `gSore` (16.00), matahari tenggelam: `M2 17H22`; isi `M7 17A5 5 0 0 1 17 17Z`; panah turun `M12 3V8.2M9.8 6L12 8.2L14.2 6`.
- `gBesok` (besok 09.00), malam lalu matahari: sabit isi `M8 4A4.5 4.5 0 1 0 9.8 10.6A5.5 5.5 0 0 1 8 4Z`; matahari isi `(16.5,12)` r 3.5; sinar `M16.5 5.6V7M21.4 7.1L20.4 8.1M23 12H21.6`; `M2 19H22`.
- **Angka kecil** 11px, 600, tabular menemani tiap gambar: `30`, `1`, `16`, `9`. Hanya itu teksnya. Gambar memberi jenisnya, angka memberi kepastian.

**Baris pertama saat Set waktu.** "RS TUV" diganti dua hal; nama file dipotong elipsis di x 540:
- **Angka hasil** x 626 rata kanan, y 50, 15px, 700, `#b6d4f7`, kosong saat diam. Hover/fokus menulis jam pastinya: `14.40`, `15.10`, `16.00`, `bsk 09.00`.
- **Jam bebas:** ikon `iJamBebas` di `(650, 45)`, area 32x32: `iClock` dengan plus kecil `M13 1V5M11 3H15` di kanan atas.

**Memilih jam bebas** (sama di semua ide). Klik ikon itu; baris pertama menjadi penyetel, nama file dipotong di x 484, gambar waktu meredup 40% tetapi tetap bisa diklik:
- panah kiri pusat x 508 (kurang 15 menit), jam x 562 rata tengah 16px 700, panah kanan x 616 (tambah 15 menit), centang x 650. Pusat y 45, area 32x32, area jam x 526-598.
- Nilai awal = satu jam lagi, dibulatkan ke 15 menit. Tahan panah = berulang. Roda mouse atau seret tegak pada jam (8px) = 15 menit. Langsung mengetik `1530` atau `930` juga berlaku.
- Jam yang sudah lewat menjadi besok; `bsk` 10px muncul di atas jam (y 30). Ketikan tidak sah: angka `#f87171`, centang mati.

**Keyboard dan batal.** Panah = pindah gambar, Enter = pasang, mulai mengetik angka = jam bebas. Esc mundur satu langkah: jam bebas, lalu Set waktu, lalu tutup. `aria-label` nama lengkap. Fokus: lingkar 2px `#f5f1e8`.
**Isi contoh.** Sekarang = 14.10. Bila 16.00 sudah lewat, atau kurang dari 10 menit dari pilihan 30m/1j, ia diganti besok 13.00: gambar `gBesok` tanpa sabit, angka `13`, urutan sesudah besok 9.
**Gerak.** Pegas omega 15 yang ada. `prefers-reduced-motion`: langsung ke keadaan akhir. Form `customTimeForm` tidak dipakai lagi.

## Ide 0: As Tegak (pembanding, permintaan awal pemilik)
**Gambaran.** Kalender menjadi bulatan as; garis as turun lurus di kolom ikon yang sama, empat waktu duduk di sepanjangnya.

**Ukuran (H 260, gabungan 306).**
- Sumbu x 332, y 118-236, 1px putih 18%. Titik diameter 8 di y 140, 172, 204, 236. Area klik x 314-668, tinggi 32.
- Gambar waktu 20px, pusat x 370. Jam pasti di x 392, garis dasar titik + 5, 14px, 600: `14.40`, `15.10`, `16.00`, `09.00` (menggantikan angka kecil).
- Simbol potongan gambar kerja sebelum titik besok = malam dilompati: `M332 214L332 217L328 219L336 222L332 224L332 227`.

**Jam bebas.** Penyetel bersama. **Gerak.** Garis turun 220 ms, titik muncul saat dilewati. Hover: sumbu terisi biru 2px dari kalender sampai titik, titik menjadi 12. Tepi kiri tidak menguncup di area waktu.
**Untung:** jam terbaca seperti tabel, area klik terbesar, tenang. **Rugi:** paling tinggi (+116px), kanan bawah kosong, paling banyak angka.

## Ide 1: Kuncup Mekar
**Gambaran.** Kuncup yang tadi memeluk ikon kalender kini mekar. Empat kelopak bulat lepas dari tepi dan berhenti melengkung di sisi kiri, tiap kelopak satu gambar waktu. Bentuk utamanya tidak berubah tinggi.

**Ukuran (H tetap 144, gabungan tetap 190).**
- Pusat busur `(312, 72)`, jari-jari 72, sudut -52.5, -17.5, 17.5, 52.5. Kelopak r 20 di `(268.2, 14.9)`, `(243.3, 50.3)`, `(243.3, 93.7)`, `(268.2, 129.1)`. Urut atas ke bawah: 30m, 1j, 16, besok. Area klik lingkaran r 21.
- Isi `#26303d` pekat, garis 1.5 `#b6d4f7` alfa 0.72, cahaya melingkar penuh: radial r 20 sampai 34, alfa 0.3 ke 0. Tidak ada cahaya terpotong karena tiap kelopak punya kontur tertutup.
- Gambar 20px di pusat y - 5; angka 10px, garis dasar pusat y + 14.

**Jam bebas.** Penyetel bersama; kelopak meredup 40%.
**Gerak.** Buka: kuncup kalender menggembung ke 14, lalu empat kelopak keluar dari `(312, 106)` ke tempatnya, 240 ms, selang 30 ms, membesar dari r 6. Selama 80 ms pertama ada leher tipis ke tepi (dua kurva Bezier), lalu putus. Hover: kelopak r 20 menjadi 23, isi `#b6d4f7`, gambar `#111214`. Pasang: kelopak terpilih kembali masuk ke tepi, tiga lainnya pudar 140 ms.

**Untung:** lanjutan langsung dari Kuncup Kontur, sekali klik langsung penuh gambar, catatan tidak tersentuh, jarak kursor pendek. **Rugi:** menutup sekitar 90px layar kerja selama memilih; di gabungan kelopak teratas sejajar baris merah; jendela asli harus melebar 105px dan ruang di antara kelopak harus tembus klik. Kursor di celah tidak menutup karena mode ini ditahan oleh klik.

## Ide 2: Langit Berjalan
**Gambaran.** Bagian bawah bentuk menjadi satu pemandangan langit, dari siang ke malam ke pagi. Empat benda langit adalah pilihannya. Tidak ada tombol: yang diklik adalah mataharinya.

**Ukuran (H 204, gabungan 250).**
- Langit selebar bentuk (x 312-680), y 122 sampai H, dipotong kontur. Gradasi mendatar: `#2c3a4b` (x 312), `#26303d` (500), `#171b22` (581, malam), `#2f4052` (680). Tepi atas pudar 16px ke warna badan.
- Cakrawala y 176, x 312-680, 1px putih 24%. Tanah di bawahnya `#1b2129`.
- 30m: lingkaran `(377, 144)` r 14 garis 1.5, separuh kanan terisi. 1j: `(458, 144)` r 14 terisi penuh dengan jarum r 9.
- 16: `(540, 176)` r 17, hanya setengah atas terlihat, dipotong cakrawala. Pantulan di tanah: garis 1.5px y 180, lebar 20, alfa 0.4.
- Malam: sabit r 5 di `(581, 136)`, alfa 0.6, bukan tombol; menandai bahwa hari berganti.
- Besok: `(621, 157)` r 13 terisi, lima sinar 4px pada jarak 17, sudut 180, 225, 270, 315, 360 (270 = atas).
- Angka di y 194, x 377, 458, 540, 621. Area klik 80x78 (y 122-200).

**Jam bebas.** Penyetel bersama; sabit dan benda langit meredup.
**Gerak.** Buka: langit turun bersama tepi bawah, matahari muncul dari cakrawala 260 ms, selang 35 ms. Hover: benda membesar 12%, menjadi `#f5f1e8`, dan cahaya radial 30px menyala di belakangnya. Pasang: langit bergeser sampai benda terpilih di tengah, lalu menutup 240 ms.

**Untung:** paling berkesan, paling sedikit terbaca sebagai tombol, "besok" sangat jelas karena ada malam di antaranya. **Rugi:** perlu pengaturan warna yang hati-hati agar tetap tenang; +60px; kontras langit harus dicek.

## Ide 3: Jam Dibelah
**Gambaran.** Satu jam besar yang dibelah dua. Belahan kanan = setengah jam. Belahan kiri menggenapkannya menjadi satu jam. Di sebelahnya dua matahari besar untuk sore dan besok.

**Ukuran (H 230, gabungan 276).**
- Jam: pusat `(398, 172)`, R 44, garis 1.5 `#ecece8`. Celah tegak 3px di tengah. Belahan kanan isi `#b6d4f7` alfa 0.32, kiri alfa 0.12. Garis pendek 4px di 12, 3, 6, 9.
- Angka `30` di `(420, 177)`, `1` di `(376, 177)`, rata tengah, 14px, 700. Area klik = belahannya sendiri, 44x88.
- `gSore` dan `gBesok` diperbesar ke 48px (garis tetap 1.5), pusat `(524, 166)` dan `(616, 166)`; angka di y 212. Area klik 84x96 (y 124-220).

**Jam bebas.** Penyetel bersama; jarum pada jam besar ikut menunjuk jam yang disetel.
**Gerak.** Buka: jam tersapu dari arah jam 12 searah jarum, 260 ms. Hover kanan: separuh terisi alfa 1. Hover kiri: **sapuan berlanjut dari separuh menjadi penuh**, jadi satu jam terlihat sebagai dua kali setengah jam. Pasang: jam berputar 30 derajat lalu menutup.

**Untung:** lama waktu benar-benar terlihat, target besar, bidangnya kuat dan sederhana. **Rugi:** +86px; belahan kiri baru jelas artinya sesudah hover, dibantu angka `1`.

## Ide 4: Ritme Hari
**Gambaran.** Waktu diucapkan lewat kebiasaan. Secangkir kopi = sebentar lagi. Jam pasir = satu jam. Rumah = sebelum pulang. Bulan dan matahari = besok.

**Ukuran (H 164, gabungan 210).** Satu baris, pusat y 134, x 377, 458, 540, 621, area 80x40. Gambar 24px di pusat x - 10, angka di x + 10 rata kiri, garis dasar y 138. Tanpa garis pemisah dan tanpa kotak.
- `gKopi`: `M4 10H16V15A4 4 0 0 1 12 19H8A4 4 0 0 1 4 15ZM16 11.5H18A2.5 2.5 0 0 1 18 16.5H16M8 3V6.5M12 3V6.5`
- `gPasir`: `M6 3H18M6 21H18M7.5 3V6.5L12 12L16.5 6.5V3M7.5 21V17.5L12 12L16.5 17.5V21`
- `gPulang`: `M11 11L17 5.5L23 11M12.5 10V20H21.5V10M2 14H9M6.5 11.5L9 14L6.5 16.5`; keempat: `gBesok`.

**Jam bebas.** Penyetel bersama.
**Gerak.** Buka: gambar naik 8px dan muncul, selang 30 ms. Hover: **tepi bawah menguncup** 8px di bawah gambar (kurva kuncup yang sama, diputar), gambar menjadi biru. Gerak kecil sekali saja: uap kopi naik 2px, pasir turun, panah maju 2px. Pasang: kuncup melesat ke kanan seperti pada tombol aksi.

**Untung:** paling manusiawi, tambahan tinggi hanya 20px, paling mudah dibuat, bahasa kuncup terpakai lagi sebagai "akan ditekan". **Rugi:** artinya perlu dipelajari sekali (dibantu angka); bila pemilik mengganti jam pulang, angka ikut berubah.

## Rekomendasi
1. **Kuncup Mekar** dibuat lebih dulu. Paling sesuai permintaan: sekali klik, gambar langsung muncul, dan lahir dari bentuk yang sudah dipilih. Risikonya hanya ruang 90px di kiri.
2. **Langit Berjalan** sebagai penantang. Paling berjati diri, dan seluruhnya tetap di dalam bentuk.
3. **Ritme Hari** bila pemilik ingin yang paling ringkas. Gambarnya juga bisa dipakai di dalam Kuncup Mekar.
4. **Jam Dibelah** kuat tetapi lebih berat. **As Tegak** tetap sebagai pembanding.

Uji di prototipe: (a) empat gambar dibedakan tanpa membaca pada 20px, (b) kalender tidak bergeser saat dibuka, (c) gabungan tetap merah lalu biru, (d) seluruh alur bisa dengan keyboard. Bila catatan lebih dari dua baris, tambah semua y area waktu di bawah catatan dan `H` sebesar kelebihannya. Koordinat hasil hitungan, belum dilihat di layar.
