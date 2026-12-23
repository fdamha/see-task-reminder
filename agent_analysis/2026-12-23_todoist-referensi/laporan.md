# Referensi Todoist untuk halaman See (2026-12-23)

Gabungan analisa Opus (low) dan Agy Neon. Data ukur: `fakta-terukur.md`. Belum ada yang diubah di halaman See.

## Susunan Todoist
- **Statistik:** dua kolom. Kiri teks diam (judul, paragraf abu-abu, tautan). Kanan jendela berisi kartu yang berjalan, tepinya memudar. Kartunya tanpa kotak: gambar, angka tebal, keterangan.
- **Retakan:** satu kolom di tengah. Dari belakang ke depan: bukit, benda diam, ikon melayang, retakan. Retakan di depan ikon, jadi ikon tampak bisa masuk ke celah.

## Animasi
| Gerakan | Terukur | Dugaan |
|---|---|---|
| Kartu berjalan | 4 kartu diulang 3x, 30 detik per putaran, CSS saja | Cara memudarkan tepi |
| Ikon melayang | Naik-turun kecil, miring -4° ke 4°, 4,1-6,3 detik, mulainya diacak | Gerak bolak-balik |
| Ikon jatuh lalu berbaris saat scroll | Ada tanda adegan "dipaku" | Geraknya tidak berhasil diamati |

Di layar sempit (959px ke bawah) atau mode "kurangi gerak", adegan retakan diganti gambar diam.

## Usulan untuk See
1. **Adegan "celah"** (didahulukan): antara cerita dan bagian notch. Kartu tugas kecil See ("Bayar listrik", "Beli galon") melayang di sela balok logo. Contoh judul: "Yang kecil-kecil biasanya hilang di sela-sela."
2. **Bagian fakta:** tata letak statistik, isinya fakta nyata: 0 server milikku, 1 izin Google, 0 iklan dan analitik, maksimal 3 tugas di Fokus hari ini. Jangan mengarang angka unduhan atau pengguna.

Keduanya cukup CSS, tanpa script dan tanpa gambar atau font baru.

## Beda pendapat
- **Kartu fakta:** Agy menyarankan berjalan terus seperti Todoist. Opus menyarankan bergeser mengikuti scroll, sehingga pengunjung yang mengendalikan.
- **Aturan antislop (menurut Opus):** gerakan lebih dari 5 detik butuh tombol jeda, dan putaran tanpa akhir ditolak. Ikon melayang jadi pengecualian kalau kamu tetap mau.

## Jangan disalin
Ilustrasi, kalimat, file gambar, kode, dan font Graphik milik Todoist. Pola susunan dan gaya gerak aman sebagai inspirasi (penilaian praktis, bukan nasihat hukum).

## Urutan pengerjaan
1. Adegan celah versi diam (desktop, HP, terang, gelap).
2. Tambah gerak melayang, tombol jeda, mode kurangi gerak.
3. Bagian fakta.
4. Cek lebar 360, 820, 1440.

## Tambahan: layout (diukur di lebar 1600px)
- **Todoist:** isi selalu di tengah dengan tepi kiri-kanan seimbang (sekitar 150-250px). Yang menyentuh tepi layar hanya hiasan (deret kartu berjalan, latar ilustrasi). Bagian fitur berbentuk teks dan gambar berdampingan (153 sampai 1428); judul besar di tengah.
- **See:** kiri selalu mulai di 217px, tapi kanan berakhir berbeda-beda: hero dan notch 1585, bagian lain 1365-1369, catat cepat hanya 953. Ini sebabnya terasa berat sebelah.

## Usulan layout (belum dikerjakan)
1. Satu lebar isi yang sama (sekitar 1280px) di tengah; warna latar tiap bagian tetap penuh sampai tepi.
2. Hero rata tengah: judul dan tombol di tengah, panel See di bawahnya, kartu tugas kecil melayang di kiri dan kanan.
3. Notch: judul di tengah, lalu dua notch besar dengan keterangan, berdampingan.
4. Fitur selang-seling: teks kiri gambar kanan, lalu sebaliknya.
5. Catat cepat: bar besar di tengah, empat penjelasan dalam 4 kolom.

## Ide animasi (CSS saja)
- Kartu tugas melayang di hero.
- Deret kartu tugas berjalan selebar layar sebagai pemisah bagian.
- Kartu tercentang lalu menghilang.
- Bar catat cepat mengetik sendiri, lalu kartunya muncul.
- Angka notch berganti dari kuning ke merah.
