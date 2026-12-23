# 5 Alternatif Desain UI Sidebar Tugas Windows (368px)
n![Mockup kelima alternatif](mockup.png)

Dokumen ini merangkum 5 alternatif desain visual sidebar tugas Windows selebar **368px** yang menempel di tepi kanan layar, tepat di samping software CAD gelap.

## Aturan Desain & Spesifikasi Bersama

- **Latar Panel**: Gelap matte dengan gradient linear sangat halus (nyaris tidak mengganggu viewport CAD), **tanpa blur, tanpa acrylic, tanpa animasi**.
- **Kartu Tugas**: Bergradient **mesh / tricolor berani** yang disimulasikan dengan tumpukan `radial-gradient` + `linear-gradient` CSS statis.
- **Konsistensi Kategori**: Setiap kategori (**RS TUV**, **General**, **Waduk Sari**) memiliki satu keluarga warna yang konsisten antara kartu tugas dan tab kategorinya.
- **Tata Letak Wajib**:
  - **Header**: `JUM 4 DES` + status `Tersinkron` + 3 tombol bulat (*refresh*, *pin*, `X`).
  - **Tab**: `Semua`, `RS TUV`, `General`, `Waduk Sari`, dan ikon centang (`✓`).
  - **Grid Bento**: 2 kolom + 1 kartu lebar penuh (`grid-column: 1 / -1`); setiap kartu memiliki **checkbox bulat**, daftar **subtask**, serta **label kategori** dan **pil hitungan** di bagian bawah.
  - **Quick-Add**: Bar input di bagian bawah dengan **tombol mode bulat** dan tombol `+`.
- **Aksesibilitas Kontras**: Seluruh teks pada kartu dijamin memiliki kontras **≥ 4.5:1 (WCAG AA)** pada titik terburuk gradient (dihitung pada stop paling terang untuk teks putih, atau stop paling gelap untuk teks tinta gelap).

---

## Alternatif 1 — Neon Prism Dark

Konsep *deep jewel mesh* di atas panel obsidian-indigo sangat gelap. Kartu tampil jenuh dan mewah dengan teks putih tajam (`#FFFFFF`), tetap nyaman dilihat berjam-jam di sebelah layar CAD gelap.

### Palet Hex per Kategori
- **Latar Panel**: `#0B0D14` → `#121521` (gradient vertikal halus)
- **Teks Kartu**: `#FFFFFF` (utama), `rgba(255, 255, 255, 0.88)` (subtask)
- **RS TUV** *(Magenta–Orchid–Plum, ref `#F40076`–`#DF98FA`)*: `#5B0B48`, `#B8005A`, `#8E24AA`, `#C81D77` — Tab: `#C81D77` *(titik terburuk `#C81D77`, kontras ≈ **5.38:1**)*
- **General** *(Violet–Indigo–Teal, ref `#9055FF`–`#13E2DA`)*: `#1D1B5E`, `#5B2CE0`, `#0D7A7E`, `#6C3CE9` — Tab: `#6C3CE9` *(titik terburuk `#0D7A7E`, kontras ≈ **5.12:1**)*
- **Waduk Sari** *(Electric Blue–Ocean–Emerald, ref `#2F80ED`–`#B2FFDA`)*: `#0B2E52`, `#1B5FD6`, `#0B7A5C`, `#1E6EE0` — Tab: `#1E6EE0` *(titik terburuk `#1E6EE0`, kontras ≈ **4.79:1**)*

### Resep CSS
```css
.sidebar-panel {
  width: 368px;
  background: linear-gradient(180deg, #0B0D14 0%, #121521 100%);
  border-left: 1px solid rgba(255, 255, 255, 0.08);
}

.card {
  border-radius: 16px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  color: #FFFFFF;
}

.card--rs-tuv {
  background:
    radial-gradient(120% 95% at 10% 0%, #C81D77 0%, rgba(200, 29, 119, 0) 62%),
    radial-gradient(110% 100% at 95% 15%, #8E24AA 0%, rgba(142, 36, 170, 0) 65%),
    radial-gradient(100% 90% at 65% 100%, #B8005A 0%, rgba(184, 0, 90, 0) 68%),
    #5B0B48;
}

.card--general {
  background:
    radial-gradient(120% 95% at 8% 5%, #6C3CE9 0%, rgba(108, 60, 233, 0) 62%),
    radial-gradient(110% 100% at 95% 85%, #0D7A7E 0%, rgba(13, 122, 126, 0) 65%),
    radial-gradient(95% 95% at 50% 45%, #5B2CE0 0%, rgba(91, 44, 224, 0) 68%),
    #1D1B5E;
}

.card--waduk-sari {
  background:
    radial-gradient(120% 95% at 10% 0%, #1E6EE0 0%, rgba(30, 110, 224, 0) 62%),
    radial-gradient(110% 100% at 95% 90%, #0B7A5C 0%, rgba(11, 122, 92, 0) 65%),
    radial-gradient(95% 90% at 60% 35%, #1B5FD6 0%, rgba(27, 95, 214, 0) 68%),
    #0B2E52;
}

.tab--rs-tuv   { background: #C81D77; color: #FFFFFF; }
.tab--general  { background: #6C3CE9; color: #FFFFFF; }
.tab--waduk    { background: #1E6EE0; color: #FFFFFF; }
```

### Plus
- Kontras silau rendah terhadap viewport CAD gelap sehingga tidak memecah fokus gambar teknik.
- Identitas warna kategori langsung terbaca dalam sekali lirik tanpa kehilangan kesan profesional.
- Teks putih konsisten dengan header, tab, dan elemen sistem Windows dark mode.

### Minus
- Nuansa *highlight* pastel asli dari referensi (`#DF98FA`, `#B2FFDA`) harus digelapkan agar teks putih aman ≥ 4.5:1.
- Di ruangan sangat terang (siang hari dekat jendela), kartu terasa lebih redup dibanding gaya pastel-terang.

---

## Alternatif 2 — Luminous Sorbet

Pendekatan berkebalikan dari Alt 1: panel sangat gelap (`#0E0E12`), tetapi kartu menggunakan mesh **pastel-vivid cerah** bergaya *sorbet* dengan teks tinta gelap pekat (`#11131C`). Hasilnya sangat *pop*, energik, dan mempertahankan kilau pastel referensi secara penuh.

### Palet Hex per Kategori
- **Latar Panel**: `#0E0E12` → `#17161E` (gradient diagonal sangat halus)
- **Teks Kartu**: `#11131C` (utama), `#242838` (subtask)
- **RS TUV** *(Tangerine–Apricot–Peach, ref `#FF6B00`–`#FAD6A6`)*: `#FF7A29`, `#FF9B54`, `#FFB56B`, `#FAD6A6` — Tab: `#FF9B54` *(titik terburuk `#FF7A29`, kontras ≈ **7.21:1**)*
- **General** *(Periwinkle–Lavender–Blush, ref `#737DFE`–`#FFCAC9`)*: `#858EFF`, `#9BA4FF`, `#C8B6FF`, `#FFCAC9` — Tab: `#9BA4FF` *(titik terburuk `#858EFF`, kontras ≈ **6.52:1**)*
- **Waduk Sari** *(Sky–Aqua–Mint, ref `#2F80ED`–`#B2FFDA`)*: `#5BA8F7`, `#66C7F4`, `#7BE3D0`, `#B2FFDA` — Tab: `#7BE3D0` *(titik terburuk `#5BA8F7`, kontras ≈ **7.48:1**)*

### Resep CSS
```css
.sidebar-panel {
  width: 368px;
  background: linear-gradient(165deg, #0E0E12 0%, #17161E 100%);
  border-left: 1px solid rgba(255, 255, 255, 0.07);
}

.card {
  border-radius: 18px;
  border: 1px solid rgba(255, 255, 255, 0.22);
  color: #11131C;
}

.card--rs-tuv {
  background:
    radial-gradient(115% 95% at 5% 0%, #FF7A29 0%, rgba(255, 122, 41, 0) 60%),
    radial-gradient(110% 100% at 95% 100%, #FAD6A6 0%, rgba(250, 214, 166, 0) 68%),
    radial-gradient(90% 90% at 85% 15%, #FFB56B 0%, rgba(255, 181, 107, 0) 65%),
    #FF9B54;
}

.card--general {
  background:
    radial-gradient(115% 95% at 8% 0%, #858EFF 0%, rgba(133, 142, 255, 0) 60%),
    radial-gradient(115% 100% at 95% 95%, #FFCAC9 0%, rgba(255, 202, 201, 0) 68%),
    radial-gradient(90% 90% at 80% 15%, #C8B6FF 0%, rgba(200, 182, 255, 0) 65%),
    #9BA4FF;
}

.card--waduk-sari {
  background:
    radial-gradient(115% 95% at 10% 0%, #5BA8F7 0%, rgba(91, 168, 247, 0) 60%),
    radial-gradient(115% 100% at 95% 95%, #B2FFDA 0%, rgba(178, 255, 218, 0) 68%),
    radial-gradient(90% 90% at 85% 20%, #7BE3D0 0%, rgba(123, 227, 208, 0) 65%),
    #66C7F4;
}

.tab--rs-tuv   { background: #FF9B54; color: #11131C; }
.tab--general  { background: #9BA4FF; color: #11131C; }
.tab--waduk    { background: #7BE3D0; color: #11131C; }
```

### Plus
- Keterbacaan teks paling tinggi (6.5:1 – 7.4:1), terasa seperti catatan tempel digital premium yang sangat jelas.
- Warna pastel-terang referensi (`#FAD6A6`, `#FFCAC9`, `#B2FFDA`) tampil utuh dan segar tanpa perlu diredam.
- Pemisahan visual antara area kerja CAD (gelap) dan daftar tugas (cerah di dalam bingkai gelap) sangat tegas.

### Minus
- Saat bekerja larut malam dengan lampu ruangan mati, kartu yang sangat terang bisa terasa agak mencolok di penglihatan tepi (*peripheral vision*).
- Memerlukan pergantian polaritas teks (putih di header/panel, hitam di kartu & tab kategori).

---

## Alternatif 3 — Cyber Botanical

Gaya *moody* dan tajam berkarakter arsitektural. Panel arang-hijau gelap (`#0B1012` → `#12191C`) dipasangkan dengan kartu mesh kaya warna yang dilapisi `linear-gradient` scrim statis tipis sehingga kilau neon tetap terasa namun teks putih selalu terkunci ≥ 5.6:1.

### Palet Hex per Kategori
- **Latar Panel**: `#0B1012` → `#12191C` (gradient vertikal halus)
- **Teks Kartu**: `#FFFFFF` (utama), `rgba(255, 255, 255, 0.86)` (subtask)
- **RS TUV** *(Coral–Crimson–Amber Dusk, ref `#FFC200`–`#FF785E`)*: `#9E2A3B`, `#C84B28`, `#B86B00` + scrim `rgba(14,12,18,0.22–0.44)` — Tab: `#C84B28` *(kontras terburuk ≈ **5.8:1**)*
- **General** *(Deep Purple–Electric Cyan, ref `#00F0FF`–`#8000FF`)*: `#2D1B69`, `#6E00D9`, `#008B9E` + scrim `rgba(10,12,24,0.28–0.46)` — Tab: `#6E00D9` *(kontras terburuk ≈ **6.5:1**)*
- **Waduk Sari** *(Deep Plum–Teal–Emerald, ref `#402662`–`#30BE96`)*: `#402662`, `#1A6B63`, `#279E7B` + scrim `rgba(10,16,18,0.28–0.44)` — Tab: `#1E8768` *(kontras terburuk ≈ **5.6:1**)*

### Resep CSS
```css
.sidebar-panel {
  width: 368px;
  background: linear-gradient(180deg, #0B1012 0%, #12191C 100%);
  border-left: 1px solid rgba(255, 255, 255, 0.09);
}

.card {
  border-radius: 14px;
  border: 1px solid rgba(255, 255, 255, 0.14);
  color: #FFFFFF;
}

.card--rs-tuv {
  background:
    linear-gradient(160deg, rgba(14, 12, 18, 0.22) 0%, rgba(14, 12, 18, 0.44) 100%),
    radial-gradient(110% 90% at 92% 8%, #B86B00 0%, rgba(184, 107, 0, 0) 62%),
    radial-gradient(120% 100% at 10% 95%, #C84B28 0%, rgba(200, 75, 40, 0) 68%),
    #9E2A3B;
}

.card--general {
  background:
    linear-gradient(160deg, rgba(10, 12, 24, 0.28) 0%, rgba(10, 12, 24, 0.46) 100%),
    radial-gradient(115% 95% at 95% 5%, #008B9E 0%, rgba(0, 139, 158, 0) 62%),
    radial-gradient(120% 100% at 12% 90%, #6E00D9 0%, rgba(110, 0, 217, 0) 68%),
    #2D1B69;
}

.card--waduk-sari {
  background:
    linear-gradient(160deg, rgba(10, 16, 18, 0.28) 0%, rgba(10, 16, 18, 0.44) 100%),
    radial-gradient(115% 95% at 92% 10%, #279E7B 0%, rgba(39, 158, 123, 0) 62%),
    radial-gradient(115% 100% at 15% 90%, #1A6B63 0%, rgba(26, 107, 99, 0) 68%),
    #402662;
}

.tab--rs-tuv   { background: #C84B28; color: #FFFFFF; }
.tab--general  { background: #6E00D9; color: #FFFFFF; }
.tab--waduk    { background: #1E8768; color: #FFFFFF; }
```

### Plus
- Lapisan scrim linear statis membuat kontras teks sangat konsisten di seluruh permukaan kartu tanpa perlu *blur*.
- Sudut `14px` yang lebih tegas terasa sangat selaras dengan antarmuka CAD teknis (AutoCAD, Revit, Civil 3D).
- Palet `#402662`–`#30BE96` pada kategori Waduk Sari tampil sangat organik dan unik.

### Minus
- Lapisan scrim gelap sedikit mengurangi saturasi puncak warna dibanding Alt 1 atau Alt 4.
- Pada monitor dengan gamut warna sempit (sRGB murah), gradasi gelap-ke-gelap bisa terlihat kurang dramatis.

---

## Alternatif 4 — Solaris Warm

Panel grafit hangat (`#141214` → `#1C181B`) yang ramah mata dikombinasikan dengan kartu bento membulat lembut (`20px`) bergaya tricolor cerah-hangat (`#FFC200`–`#FF785E`, `#F40076`–`#DF98FA`, `#9055FF`–`#13E2DA`) dan teks tinta arang `#141016`.

### Palet Hex per Kategori
- **Latar Panel**: `#141214` → `#1C181B` (gradient grafit hangat halus)
- **Teks Kartu**: `#141016` (utama), `#2B2330` (subtask)
- **RS TUV** *(Gold–Coral–Warm Rose, ref `#FFC200`–`#FF785E`)*: `#FFC200`, `#FFAA4C`, `#FF9671`, `#FF785E` — Tab: `#FFAA4C` *(titik terburuk `#FF785E`, kontras ≈ **7.30:1**)*
- **General** *(Orchid–Pink–Lilac, ref `#F40076`–`#DF98FA`)*: `#FF66B2`, `#E38DF5`, `#DF98FA`, `#F5A8D6` — Tab: `#E38DF5` *(titik terburuk `#FF66B2`, kontras ≈ **7.03:1**)*
- **Waduk Sari** *(Turquoise–Mint–Soft Violet, ref `#9055FF`–`#13E2DA`)*: `#13E2DA`, `#52E0D6`, `#7EE8DF`, `#A78BFA` — Tab: `#52E0D6` *(titik terburuk `#A78BFA`, kontras ≈ **6.95:1**)*

### Resep CSS
```css
.sidebar-panel {
  width: 368px;
  background: linear-gradient(180deg, #141214 0%, #1C181B 100%);
  border-left: 1px solid rgba(255, 240, 235, 0.08);
}

.card {
  border-radius: 20px;
  border: 1px solid rgba(255, 255, 255, 0.25);
  color: #141016;
}

.card--rs-tuv {
  background:
    radial-gradient(115% 95% at 10% 0%, #FFC200 0%, rgba(255, 194, 0, 0) 62%),
    radial-gradient(115% 100% at 95% 95%, #FF785E 0%, rgba(255, 120, 94, 0) 65%),
    radial-gradient(95% 95% at 80% 15%, #FF9671 0%, rgba(255, 150, 113, 0) 65%),
    #FFAA4C;
}

.card--general {
  background:
    radial-gradient(115% 95% at 8% 5%, #FF66B2 0%, rgba(255, 102, 178, 0) 62%),
    radial-gradient(115% 100% at 95% 92%, #DF98FA 0%, rgba(223, 152, 250, 0) 65%),
    radial-gradient(95% 95% at 85% 18%, #F5A8D6 0%, rgba(245, 168, 214, 0) 65%),
    #E38DF5;
}

.card--waduk-sari {
  background:
    radial-gradient(115% 95% at 10% 0%, #13E2DA 0%, rgba(19, 226, 218, 0) 62%),
    radial-gradient(115% 100% at 95% 95%, #A78BFA 0%, rgba(167, 139, 250, 0) 65%),
    radial-gradient(95% 95% at 75% 20%, #7EE8DF 0%, rgba(126, 232, 223, 0) 65%),
    #52E0D6;
}

.tab--rs-tuv   { background: #FFAA4C; color: #141016; }
.tab--general  { background: #E38DF5; color: #141016; }
.tab--waduk    { background: #52E0D6; color: #141016; }
```

### Plus
- Paling ekspresif dan modern; cocok bagi pengguna yang ingin daftar tugas terasa hidup dan memicu motivasi.
- Kontras teks ≥ 6.95:1 di semua kategori—sangat mudah dipindai cepat tanpa menyipitkan mata.
- Panel grafit hangat mengurangi kontras biru-dingin yang kaku.

### Minus
- Sudut `20px` dan warna sangat cerah terasa lebih *lifestyle/creative* daripada *technical CAD instrument*.
- Bisa terasa terlalu ramai jika pengguna membuka banyak sekali kartu tugas sekaligus.

---

## Alternatif 5 — Precision Dual-Tone

Dirancang khusus sebagai *companion HUD* untuk software CAD. Panel biru-slate dingin (`#0D1117` → `#131A24`) dengan kartu bersudut presisi `12px`, mesh 3-titik tajam di area atas-tengah, dan jangkar gelap di area bawah sehingga label kategori dan pil hitungan tampil rapi seperti instrumen teknik.

### Palet Hex per Kategori
- **Latar Panel**: `#0D1117` → `#131A24` (gradient slate-navy sangat halus)
- **Teks Kartu**: `#FFFFFF` (utama), `rgba(255, 255, 255, 0.88)` (subtask)
- **RS TUV** *(Burnt Orange–Amber–Rust, ref `#FF6B00`–`#FAD6A6` dark-tuned)*: `#C84B00`, `#B85D19`, `#9E3310`, `#4A1A08` — Tab: `#C84B00` *(titik terburuk dengan scrim 12%, kontras ≈ **5.5:1**)*
- **General** *(Electric Violet–Cyan–Royal, ref `#00F0FF`–`#8000FF` dark-tuned)*: `#5E17EB`, `#007C91`, `#283593`, `#160C42` — Tab: `#5E17EB` *(titik terburuk dengan scrim 12%, kontras ≈ **5.8:1**)*
- **Waduk Sari** *(Emerald–Teal–Plum, ref `#402662`–`#30BE96` dark-tuned)*: `#147D64`, `#0F6B7A`, `#402662`, `#1D1336` — Tab: `#147D64` *(titik terburuk dengan scrim 12%, kontras ≈ **6.0:1**)*

### Resep CSS
```css
.sidebar-panel {
  width: 368px;
  background: linear-gradient(180deg, #0D1117 0%, #131A24 100%);
  border-left: 1px solid rgba(255, 255, 255, 0.10);
}

.card {
  border-radius: 12px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  color: #FFFFFF;
}

.card--rs-tuv {
  background:
    linear-gradient(180deg, rgba(10, 12, 20, 0.12) 0%, rgba(18, 8, 5, 0.52) 100%),
    radial-gradient(115% 90% at 88% 8%, #B85D19 0%, rgba(184, 93, 25, 0) 62%),
    radial-gradient(115% 95% at 10% 25%, #C84B00 0%, rgba(200, 75, 0, 0) 66%),
    #4A1A08;
}

.card--general {
  background:
    linear-gradient(180deg, rgba(10, 12, 20, 0.12) 0%, rgba(10, 8, 28, 0.52) 100%),
    radial-gradient(115% 90% at 92% 8%, #007C91 0%, rgba(0, 124, 145, 0) 62%),
    radial-gradient(115% 95% at 10% 25%, #5E17EB 0%, rgba(94, 23, 235, 0) 66%),
    #160C42;
}

.card--waduk-sari {
  background:
    linear-gradient(180deg, rgba(10, 12, 20, 0.12) 0%, rgba(12, 16, 24, 0.50) 100%),
    radial-gradient(115% 90% at 90% 10%, #147D64 0%, rgba(20, 125, 100, 0) 62%),
    radial-gradient(115% 95% at 12% 25%, #0F6B7A 0%, rgba(15, 107, 122, 0) 66%),
    #1D1336;
}

.tab--rs-tuv   { background: #C84B00; color: #FFFFFF; }
.tab--general  { background: #5E17EB; color: #FFFFFF; }
.tab--waduk    { background: #147D64; color: #FFFFFF; }
```

### Plus
- Paling menyatu dengan lingkungan kerja CAD/teknik berkat sudut `12px`, border presisi, dan jangkar gelap di bagian bawah kartu.
- Area bawah kartu (label kategori + pil hitungan) selalu sangat kontras dan terstruktur.
- Zero silau pada pemakaian 8+ jam di ruang gelap maupun terang.

### Minus
- Efek mesh terasa lebih terkendali/struktural dan kurang "bebas" dibanding Alt 2 atau Alt 4.
- Nuansa oranye-karat pada RS TUV sedikit lebih kalem daripada oranye neon murni (`#FF6B00`).

---

## Ringkasan Perbandingan Cepat

| Alternatif | Polaritas Teks | Kontras Min. | Radius Kartu | Karakter Visual | Paling Cocok Untuk |
| :--- | :--- | :---: | :---: | :--- | :--- |
| **1. Neon Prism Dark** | Putih (`#FFFFFF`) | 4.79:1 | `16px` | Jewel neon mewah di atas obsidian | Keseimbangan warna berani & nyaman di mata |
| **2. Luminous Sorbet** | Gelap (`#11131C`) | 6.52:1 | `18px` | Pastel-vivid cerah di atas gelap | Keterbacaan maksimal & warna referensi utuh |
| **3. Cyber Botanical** | Putih (`#FFFFFF`) | 5.60:1 | `14px` | Moody, arsitektural, scrim halus | Kerja malam / suasana CAD gelap fokus tinggi |
| **4. Solaris Warm** | Gelap (`#141016`) | 6.95:1 | `20px` | Hangat, ekspresif, editorial bento | Pengguna yang ingin UI segar & energik |
| **5. Precision Dual-Tone** | Putih (`#FFFFFF`) | 5.50:1 | `12px` | HUD teknik, jangkar gelap bawah | Paling menyatu dengan estetika software CAD |
