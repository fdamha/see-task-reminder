# Eksplorasi 3 Arah Gaya "Gradient UI" — Sidebar Tugas Windows (368px)

Konteks: Panel sidebar gelap lebar `368px` di tepi kanan layar Windows, dipakai berdampingan dengan software CAD. Struktur tetap: header (tanggal, status sinkron, 3 tombol bulat), baris tab kategori berwarna (`Semua`, `RS TUV`, `General`, `Waduk Sari`, `✓`), grid bento 2 kolom berisi kartu tugas + subtask, dan input quick-add di bawah.

Prinsip teknis semua arah:
- **Ringan GPU**: murni CSS `linear-gradient` / `radial-gradient` statis (di-rasterisasi sekali), tanpa `backdrop-filter: blur()`, tanpa acrylic/Mica, tanpa animasi glow berat.
- **Kontras teks ≥ 4.5:1 (WCAG AA)** untuk teks utama maupun subtask.

---

## Arah 1: Obsidian Rim-Light (Gradasi Tepian Halus)

Permukaan kartu gelap dengan kemiringan cahaya halus (`145deg`) dan garis tepi (`border`) bergradasi 1px berwarna kategori yang diredam. Menjaga tampilan tetap tenang di sebelah viewport CAD.

![Mockup arah 1](arah-1.jpg)
- **Palet Hex**:
  - Panel BG: `#17191E` → `#111317`
  - Kartu RS TUV (Amber gelap): `#2A241E` → `#1E1B1A` | Rim: `#D99B52`
  - Kartu Waduk Sari (Teal gelap): `#1C292B` → `#182024` | Rim: `#4FB3BF`
  - Kartu General (Indigo gelap): `#222430` → `#1B1C25` | Rim: `#8A94D6`
  - Teks Utama: `#F1F3F7` (kontras ~13.5:1 vs `#2A241E`)
  - Teks Subtask: `#B4BCC8` (kontras ~7.7:1 vs `#2A241E`)
  - Teks Header/Status: `#95A0B2` (kontras ~6.5:1 vs `#17191E`)
- **Resep CSS Gradient**:
  ```css
  .sidebar {
    background: linear-gradient(180deg, #17191E 0%, #111317 100%);
  }
  .card-rs-tuv {
    border: 1px solid transparent;
    background:
      linear-gradient(145deg, #2A241E 0%, #1E1B1A 100%) padding-box,
      linear-gradient(145deg, rgba(217, 155, 82, 0.55) 0%, rgba(255, 255, 255, 0.06) 65%) border-box;
  }
  .quick-add {
    background: linear-gradient(180deg, #1F222A 0%, #181A20 100%);
  }
  ```
- **Plus**:
  - Paling tidak menyilaukan saat dipakai berjam-jam di sebelah layar CAD gelap.
  - Terasa rapi dan presisi seperti antarmuka workstation/hardware.
  - Kontras teks sangat nyaman baik untuk judul maupun subtask.
- **Minus**:
  - Pembedaan warna antar-kategori (`RS TUV`, `General`, `Waduk Sari`) lebih halus dibanding kartu pastel terang, sehingga butuh sepersekian detik lebih lama untuk pindai cepat.
  - Perubahan visual paling jauh dari gaya kartu pastel saat ini.

---

## Arah 2: Soft Pastel Wash (Gradasi Pastel Dua-Nada)

Evolusi langsung dari Dark Bento `#16171a` + kartu pastel saat ini. Warna kartu solid diganti dengan gradasi diagonal pastel dua-nada di atas panel gelap bergradasi vertikal halus.

![Mockup arah 2](arah-2.jpg)
- **Palet Hex**:
  - Panel BG: `#181A1F` → `#121316`
  - Kartu RS TUV (Sand → Apricot): `#F4DFC8` → `#E8C9AE`
  - Kartu Waduk Sari (Mint → Seafoam): `#D5EFEA` → `#BFE0DA`
  - Kartu General (Periwinkle → Lilac): `#DDE3F6` → `#CBD3EE`
  - Kartu Netral/Selesai: `#E5E7EB` → `#D4D8DF`
  - Teks Utama di Kartu: `#171A21` (kontras ~11.0:1 vs `#E8C9AE`)
  - Teks Subtask di Kartu: `#2E3440` (kontras ~7.8:1 vs `#E8C9AE`)
  - Teks Header/Quick-Add: `#EEF0F4` (utama) & `#9AA3B2` (sekunder, ~6.8:1)
- **Resep CSS Gradient**:
  ```css
  .sidebar {
    background: linear-gradient(180deg, #181A1F 0%, #121316 100%);
  }
  .card-rs-tuv {
    background: linear-gradient(135deg, #F4DFC8 0%, #E8C9AE 100%);
    color: #171A21;
  }
  .tab-active {
    background: linear-gradient(90deg, #F4DFC8 0%, #E8C9AE 100%);
    color: #171A21;
  }
  ```
- **Plus**:
  - Paling cepat dibaca sekilas: warna proyek langsung terlihat dari sudut mata tanpa membaca label.
  - Migrasi CSS paling minimal dari desain Dark Bento + pastel yang sudah ada.
  - Gradasi lembut membuat kartu tidak terlihat datar/mentah seperti blok solid.
- **Minus**:
  - Area terang kartu cukup dominan di tepi kanan; pada ruangan gelap di sebelah viewport CAD gelap bisa terasa sedikit kontras/mencolok.
  - Risiko kontras turun jika suatu saat pengguna menambah warna kategori pastel yang terlalu jenuh.

---

## Arah 3: Blueprint Ambient Glow (Radial Halus + Pita Gradasi Kategori)

Latar panel memakai satu `radial-gradient` statis redup di sudut kanan-atas untuk kedalaman ruang, sementara setiap kartu gelap diberi pita warna bergradasi setebal `3px` di tepi atas sebagai penanda kategori yang tegas namun tidak silau.

![Mockup arah 3](arah-3.jpg)
- **Palet Hex**:
  - Panel BG: `#13161C` dengan radial highlight `#1E2A3A`
  - Kartu Surface: `#1B1F27` → `#161920`
  - Pita RS TUV (Amber → Coral): `#E5A95C` → `#D97B54`
  - Pita Waduk Sari (Cyan → Emerald): `#4EC5D4` → `#49B58C`
  - Pita General (Sky → Periwinkle): `#6CA6F0` → `#8B82E8`
  - Teks Utama: `#F3F6FA` (kontras ~15.4:1 vs `#1B1F27`)
  - Teks Subtask: `#AEB8C7` (kontras ~8.2:1 vs `#1B1F27`)
  - Tab Aktif: latar `#6CA6F0`, teks `#0F131A` (kontras ~7.5:1)
- **Resep CSS Gradient**:
  ```css
  .sidebar {
    background: radial-gradient(120% 45% at 100% 0%, #1E2A3A 0%, #13161C 62%);
  }
  .card-waduk {
    background:
      linear-gradient(90deg, #4EC5D4 0%, #49B58C 100%) top / 100% 3px no-repeat,
      linear-gradient(180deg, #1B1F27 0%, #161920 100%);
  }
  ```
- **Plus**:
  - Titik tengah terbaik antara ketenangan visual (permukaan gelap) dan keterbacaan kategori (pita warna cerah di atas tiap kartu).
  - Kontras teks tertinggi (~15.4:1) dan konsisten untuk semua kategori karena permukaan kartu seragam gelap.
  - Skalabel jika jumlah kategori bertambah tanpa perlu menyetel ulang warna teks tiap kartu.
- **Minus**:
  - Lebih terasa "teknis/dashboard" dibanding kehangatan kartu pastel.
  - Jika kartu sangat pendek atau terlalu banyak tumpukan di layar kecil, pita 3px perlu jarak vertikal yang rapi agar tidak terasa sesak.

---

## Ringkasan Perbandingan Cepat

| Aspek | Arah 1: Obsidian Rim-Light | Arah 2: Soft Pastel Wash | Arah 3: Blueprint Ambient Glow |
| :--- | :--- | :--- | :--- |
| Kenyamanan di sebelah CAD gelap | Sangat tinggi | Sedang | Sangat tinggi |
| Kecepatan pindai kategori | Sedang | Sangat tinggi | Tinggi |
| Kedekatan dengan desain sekarang | Berubah total (gelap) | Evolusi langsung | Transisi moderat |
| Kompleksitas CSS | Rendah (2-layer background) | Sangat rendah | Rendah (2-layer background) |
