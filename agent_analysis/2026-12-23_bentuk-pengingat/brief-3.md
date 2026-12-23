# Brief putaran 3: cantilever-v3.html

Dasar: cantilever-v2.html (pertahankan bahasa bentuk, cahaya mengikuti kontur, hover melebar). Jangan ubah v2; tulis file baru cantilever-v3.html.

Keputusan pemilik (wajib):
1. SATU lebar. Tidak ada lagi undakan atau tepi kiri berkelok (kurva S). Bentuk hanya bertambah tinggi; tepi kirinya satu garis lurus. Lengkung hanya di sudut kiri dan sambungan cekung ke tepi layar.
2. Gabungan deadline + catatan file: TETAP DUA WARNA (merah deadline di atas, warna proyek biru untuk catatan file di bawah), di dalam satu bentuk. Peralihan warna harus rapi.
3. Dalam satu waktu hanya SATU set tombol. Saat deadline aktif, hanya deadline yang bertombol; catatan file cukup satu baris ikon klip + jumlah + panah, tanpa tombol. Klik baris itu: isi bertukar (catatan file terbuka dengan tombolnya, deadline mengecil jadi satu baris). Sesudah deadline dijawab: bentuk yang sama berganti isi ke catatan file.
4. Catatan file: aksinya tiga: Sudah tahu, Nanti, Set waktu. "Set waktu" membuka pilihan waktu berupa chip di baris yang sama (misal 30 mnt, 1 jam, Sore 16.00, Besok 09.00, jam lain), bukan jendela baru.
5. IKON DULU, teks seminimal mungkin, terutama di tombol. Tombol berupa ikon saja (SVG garis yang konsisten): Selesai=centang, Nanti=jam dengan panah/snooze, Sudah tahu=mata, Set waktu=kalender+jam. Tiap tombol punya aria-label dan tooltip kecil saat hover/fokus (teks muncul hanya di situ). Area klik minimal 36x36, ada keadaan hover, tekan, fokus keyboard. Label status teks seperti "Waktunya" diganti isyarat warna/ikon bila bisa.
6. Semua keadaan tertutup (termasuk catatan file) melebar saat kursor diarahkan, jeda masuk 250 ms, jeda keluar 280 ms; klik menahan; Esc / klik luar menutup.
