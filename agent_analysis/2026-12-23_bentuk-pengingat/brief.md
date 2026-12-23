# Brief: bentuk pengingat deadline di See (eksplorasi desain)

## Konteks
See = daftar tugas Windows. Panel tersembunyi di tepi KANAN layar; yang tampak hanya "notch": tonjolan hitam ~28 x 120 px menempel di tepi. Saat ada pengingat deadline, sekarang nama tugas ditulis miring dan terpotong di notch itu. Pemilik (arsitek, tidak coding) tidak suka: terasa dimampatkan. Minta arah yang EKSPLORATIF, AMBISIUS, RADIKAL: notch/node boleh berubah bentuk, elemen atau node baru boleh muncul, apa saja.

## Kritik pemilik atas prototipe sebelumnya
Penyajian visualnya (prototipe bergerak dengan tombol tahap) disukai, tetapi KOMPOSISINYA belum masuk. Prototipe itu: "tetesan" keluar dari tepi menjadi kartu 300x116 yang melayang jauh dari tepi dengan leher cairan yang lemah. Masalah komposisi yang terlihat: kartu terasa lepas dan mengambang di ruang kosong, hierarki lemah, tiga tombol sama berat, bola-bola tugas lain berserakan tanpa hubungan. JANGAN mengulang konsep tetesan-menjadi-kartu.

Komposisi yang diharapkan: berjangkar jelas ke tepi layar, proporsi dan grid rapi, satu hal jadi pusat perhatian, jarak konsisten, setiap bentuk punya alasan, enak dilihat di SETIAP tahap dan selama transisi.

## Tahap yang wajib diperagakan
1. Tenang (tidak ada pengingat)
2. Waktunya (judul penuh "Kirim gambar kerja lantai 2", jam 14.00, proyek "RS TUV", 3 tugas lain menunggu; aksi: Selesai, Nanti, Sudah tahu)
3. Diabaikan (mengecil, tetap terlihat, hampir tidak menutupi kerja; bisa diklik untuk membuka lagi)
4. Mendesak (kurang dari 1 jam, hitung mundur)
5. Selesai (rasa tuntas, kembali tenang)
Tugas lain contoh: "Cek RAB struktur" (Waduk Sari), "Revisi denah toilet" (RS TUV), "Rapat koordinasi" (Waduk Sari). Jangan pakai nama proyek lain.

## Batas teknis (app Rust Direct2D)
Jendela transparan di tepi kanan; bisa menggambar path apa pun; hanya bentuk yang tergambar yang menangkap klik. Teks harus mendatar. Tanpa blur. Hormati prefers-reduced-motion. Tidak mencuri fokus, tidak memotong kerja.
Warna: hitam #111214, permukaan #1c1d22, teks #fff / #a7a9b2, amber #facc15, merah muda mendesak #fb7185, hijau #4ade80, warna proyek pastel #f0c873 #b6d4f7 #d9e3ac #c4b5fd.

## Format file (satu file HTML per arah)
- HTML mandiri, tanpa sumber luar, lebar maksimal 680px, CSS+SVG/JS inline, ringkas (target < 200 baris).
- Baris tombol: "1 Tenang" "2 Waktunya" "3 Diabaikan" "4 Mendesak" "5 Selesai" "Putar semua". Saat dibuka langsung di tahap 2.
- Panggung 680x380: desktop tiruan (jendela kerja samar di kiri, tepi layar di kanan). Latar panggung gelap tetap (#2a2c33); halaman di luarnya transparan/netral.
- Aksi di dalam bentuk bisa diklik dan berpindah tahap. Transisi halus antar tahap (interpolasi bentuk, bukan lompat).
- Satu kalimat keterangan per tahap di bawah panggung.
- Di komentar HTML paling atas: nama arah, ide (3 baris), kekuatan, kelemahan.
Periksa sendiri koordinat: tidak ada teks keluar dari bentuknya atau saling tumpuk di tahap mana pun.
