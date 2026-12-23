# Brief putaran 2: "Kantilever Tepi" untuk seluruh keadaan notch

Pemilik memilih arah agy-3.html (Kantilever Tepi: notch melebar menjadi panel yang menyatu ke tepi kanan). Ia ingin melihat arah itu dipakai untuk SEMUA keadaan, semirip mungkin dengan aplikasi yang sudah ada, karena nanti aplikasi yang ada akan diubah.

## Aplikasi yang sudah ada (WAJIB ditiru; lihat juga panel-asli.png)
- Notch: tonjolan 22px lebar, badan 116px, dua lengkung cekung 14px di atas dan bawah (total 144px), sudut kiri radius 14, hitam (#0a0a0a kecuali diberi tahu lain di kode proto-d2d/src/ui.rs). Isi: ikon catatan di atas, angka jumlah tugas 2 digit (merah #f87171 bila terlewat, kuning #facc15 bila hari ini), pil kecil di bawah. Kode: proto-d2d/src/features/notch/mod.rs.
- Panel: lebar 368, radius 24, gelap, menyatu ke tepi dengan lengkung yang sama. Isinya: header, kotak "Pengingat", "Fokus hari ini", tab kategori, kartu pastel, baris tambah cepat. Lihat panel-asli.png.
- Huruf: Poppins/Inter atau Segoe UI.

## Keadaan yang harus diperlihatkan
A. Pengingat deadline (fase 17.2, sudah ada kodenya): Tenang, Waktunya, Diabaikan, Mendesak, Selesai.
B. Ingatan File (fase 17.3, belum dibuat; spesifikasi di DEVELOPMENT.md bagian "17.3"; mockup lama: notch diberi GARIS 3-4px warna proyek di sisi kiri dan CAHAYA warna proyek di belakangnya yang bernapas 2 detik):
  1. Buka file yang punya catatan, notch tertutup: bernapas (breathing glow) + garis warna proyek.
  2. Diklik: kantilever terbuka berisi catatan file, tombol berikon "Sudah tahu" dan "Nanti (30 menit)". Klik notch saja tidak dihitung sebagai tanggapan.
  3. Sesudah ditanggapi: menyala diam (tanpa napas) 5 menit, lalu mati.
  4. Buka file tanpa catatan / bukan file kerja: notch hitam biasa.
C. Gabungan: deadline dan catatan file sekaligus. Aturan: di notch deadline MENANG (ikon jam + nama tugas); catatan file tetap ada di panel.

## Pertanyaan pemilik
"Ada yang notchnya ada garisnya ketika kita buka file, itu gimana?" Jawab secara visual: bagaimana garis dan cahaya hidup di bahasa Kantilever Tepi, dan bagaimana bedanya terbaca sekilas dari pengingat deadline.
