# Eksplorasi Ulang Gaya Visual Sidebar Tugas Windows (368px) — Mesh & Tricolor Gradient

Dokumen ini berisi **5 alternatif desain** yang benar-benar berbeda untuk sidebar tugas Windows berukuran **368px** di tepi kanan layar (mendampingi software CAD seperti AutoCAD, Revit, Civil 3D, atau SketchUp).

Seluruh alternatif mematuhi aturan desain dan teknis berikut:
- **Gaya berani & jelas terlihat**: kombinasi **Mesh Gradient** (multi-titik warna melebur) dan **Tricolor Gradient** (3 titik warna tegas ala swatch Dribbble). Tidak ada gradasi dua nada pucat.
- **Tata letak identik dengan aslinya**:
  - **Header**: tanggal `JUM 4 DES` + indikator status `Tersinkron`, serta 3 tombol bulat kanan (refresh, pin, X tutup).
  - **Tab**: `Semua`, `RS TUV`, `General`, `Waduk Sari`, dan ikon centang (`✓`).
  - **Grid Bento 2 Kolom**: kartu dengan **checkbox bulat**, daftar **subtask**, **label kategori**, dan **pil hitungan** (`2/4`, dst.) di bagian bawah kartu.
  - **Kartu Lebar Penuh**: 1 kartu bento melintang 2 kolom.
  - **Quick-Add**: kolom input bawah + tombol mode bulat + tombol `+`.
- **Teknis CSS ringan**: mesh ditiru murni dengan tumpukan `radial-gradient()` statis — **tanpa `backdrop-filter`, tanpa blur/acrylic, dan tanpa animasi**.
- **Aksesibilitas kontras ≥ 4.5:1 (WCAG AA)**: setiap area teks dilindungi oleh *scrim* semi-transparan atau permukaan kartu padat yang terukur kontrasnya bahkan di atas titik warna paling terang.

---

## Ringkasan Perbandingan

| No | Nama Alternatif | Jenis Gradien | Nuansa & Permukaan Kartu | Gambar |
| :--- | :--- | :--- | :--- | :--- |
| 1 | **Neon Aurora Mesh** | Mesh Gradient (4 titik) | Gelap neon, kartu *dark scrim* | [alt_1](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_1_v2_1796398782631.jpg) |
| 2 | **Fuchsia Tangerine Pulse** | Tricolor Gradient (diagonal) | Sangat kontras, kartu putih bersih | [alt_2](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_2_1796398759792.jpg) |
| 3 | **Solar Citrus Mesh** | Mesh Gradient (4 titik) | Hangat cerah, kartu *ivory scrim* | [alt_3](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_3_1796398755736.jpg) |
| 4 | **Emerald Plum Drift** | Tricolor Gradient (vertikal-diagonal) | Gelap-teknis ramah CAD, kartu *slate scrim* | [alt_4](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_4_1796398778031.jpg) |
| 5 | **Periwinkle Peach Prism** | Mesh Gradient (4 titik) | Prisma segar, kartu putih terang | [alt_5](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_5_1796398754967.jpg) |

---

## Alternatif 1 — Neon Aurora Mesh

![Alternatif 1 — Neon Aurora Mesh](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_1_v2_1796398782631.jpg)

- **Jenis**: Mesh Gradient (4 titik `radial-gradient` statis di atas dasar gelap)
- **Palet Hex**:
  - Dasar kanvas: `#0F0C29` (Deep Midnight)
  - Titik mesh 1: `#9055FF` (Electric Violet)
  - Titik mesh 2: `#1E5198` (Cobalt Blue)
  - Titik mesh 3: `#00F0FF` (Neon Cyan)
  - Titik mesh 4: `#13E2DA` (Vibrant Teal)
  - Scrim kartu: `rgba(11, 10, 28, 0.78)`
  - Teks utama / sekunder: `#F8FAFC` / `#CBD5E1` (kontras efektif > 10:1 dan > 7.5:1)

### Resep CSS

```css
.sidebar-alt-1 {
  width: 368px;
  background-color: #0F0C29;
  background-image:
    radial-gradient(circle at 12% 10%, rgba(144, 85, 255, 0.92) 0%, rgba(144, 85, 255, 0) 56%),
    radial-gradient(circle at 88% 36%, rgba(30, 81, 152, 0.95) 0%, rgba(30, 81, 152, 0) 58%),
    radial-gradient(circle at 14% 78%, rgba(0, 240, 255, 0.80) 0%, rgba(0, 240, 255, 0) 54%),
    radial-gradient(circle at 86% 92%, rgba(19, 226, 218, 0.85) 0%, rgba(19, 226, 218, 0) 52%);
  color: #F8FAFC;
}

.sidebar-alt-1 .header-scrim {
  background: rgba(11, 10, 28, 0.72);
  border-bottom: 1px solid rgba(0, 240, 255, 0.22);
}

.sidebar-alt-1 .bento-card {
  background: rgba(11, 10, 28, 0.78);
  border: 1px solid rgba(144, 85, 255, 0.35);
  color: #F8FAFC;
}

.sidebar-alt-1 .text-muted {
  color: #CBD5E1;
}

.sidebar-alt-1 .pill-count {
  background: rgba(19, 226, 218, 0.18);
  color: #B2FFDA;
  border: 1px solid rgba(19, 226, 218, 0.45);
}
```

- **Plus**:
  - Sangat menyatu dengan viewport CAD mode gelap tanpa menghasilkan silau putih di tepi kanan layar.
  - Mesh neon ungu–biru–cyan terlihat sangat tegas di sela-sela grid bento dan tepi jendela.
  - Kontras teks putih di atas scrim gelap sangat tinggi (> 10:1) sehingga daftar subtask kecil tetap mudah dipindai.
- **Minus**:
  - Nuansa "cyber/neon" terasa cukup agresif bagi pengguna yang menyukai tampilan kerja kasual atau netral.
  - Jika layar monitor kurang terkalibrasi, aksen cyan `#00F0FF` bisa terasa sedikit mencolok di sudut mata saat fokus menggambar garis tipis CAD.

---

## Alternatif 2 — Fuchsia Tangerine Pulse

![Alternatif 2 — Fuchsia Tangerine Pulse](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_2_1796398759792.jpg)

- **Jenis**: Tricolor Gradient (diagonal 3-stop tegas)
- **Palet Hex**:
  - Stop 1 (0%): `#F40076` (Hot Magenta)
  - Stop 2 (48%): `#E233FF` (Neon Violet)
  - Stop 3 (100%): `#FF6B00` (Tangerine Orange)
  - Scrim header: `rgba(22, 8, 28, 0.62)` dengan teks `#FFFFFF` (kontras > 10:1)
  - Kartu bento: `#FFFFFF` (solid putih) dengan teks `#1A1025` / `#5B4666` (kontras > 14:1 / 7.8:1)

### Resep CSS

```css
.sidebar-alt-2 {
  width: 368px;
  background-color: #F40076;
  background-image: linear-gradient(155deg, #F40076 0%, #E233FF 48%, #FF6B00 100%);
  color: #FFFFFF;
}

.sidebar-alt-2 .header-scrim {
  background: rgba(22, 8, 28, 0.62);
  border-bottom: 1px solid rgba(255, 255, 255, 0.18);
}

.sidebar-alt-2 .bento-card {
  background: #FFFFFF;
  border: 1px solid rgba(26, 16, 37, 0.10);
  color: #1A1025;
}

.sidebar-alt-2 .text-muted {
  color: #5B4666;
}

.sidebar-alt-2 .pill-count {
  background: #FCE4F0;
  color: #9A004B;
}
```

- **Plus**:
  - Efek visual paling "pop" dan ekspresif ala Dribbble; batas antara kartu putih dan gradien tricolor di celah bento sangat tajam.
  - Kartu putih solid menjamin keterbacaan maksimum untuk tugas padat, subtask, dan label proyek (`RS TUV`, `Waduk Sari`).
  - Memisahkan secara instan antara area kerja CAD (gelap/netral) dan daftar tugas (enerjik & segera terlihat).
- **Minus**:
  - Kombinasi kartu putih + gradien magenta-oranye cukup terang jika digunakan di ruangan redup pada malam hari.
  - Tingkat saturasi tinggi dapat terasa "ramai" bila daftar tugas sedang sangat penuh.

---

## Alternatif 3 — Solar Citrus Mesh

![Alternatif 3 — Solar Citrus Mesh](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_3_1796398755736.jpg)

- **Jenis**: Mesh Gradient (4 titik `radial-gradient` statis bernuansa hangat)
- **Palet Hex**:
  - Dasar kanvas: `#FAD6A6` (Warm Apricot)
  - Titik mesh 1: `#FFC200` (Solar Yellow)
  - Titik mesh 2: `#FF785E` (Vivid Coral)
  - Titik mesh 3: `#FF6B00` (Bright Orange)
  - Titik mesh 4: `#F40076` (Rose Magenta)
  - Scrim header / kartu: `rgba(255, 250, 242, 0.80)` / `rgba(255, 252, 247, 0.88)`
  - Teks utama / sekunder: `#1E130C` (Espresso) / `#5C4033` (kontras > 11:1 dan > 7:1)

### Resep CSS

```css
.sidebar-alt-3 {
  width: 368px;
  background-color: #FAD6A6;
  background-image:
    radial-gradient(circle at 15% 12%, rgba(255, 194, 0, 0.95) 0%, rgba(255, 194, 0, 0) 55%),
    radial-gradient(circle at 88% 30%, rgba(255, 120, 94, 0.90) 0%, rgba(255, 120, 94, 0) 56%),
    radial-gradient(circle at 22% 72%, rgba(255, 107, 0, 0.85) 0%, rgba(255, 107, 0, 0) 54%),
    radial-gradient(circle at 86% 90%, rgba(244, 0, 118, 0.72) 0%, rgba(244, 0, 118, 0) 52%);
  color: #1E130C;
}

.sidebar-alt-3 .header-scrim {
  background: rgba(255, 250, 242, 0.80);
  border-bottom: 1px solid rgba(30, 19, 12, 0.12);
}

.sidebar-alt-3 .bento-card {
  background: rgba(255, 252, 247, 0.88);
  border: 1px solid rgba(255, 107, 0, 0.24);
  color: #1E130C;
}

.sidebar-alt-3 .text-muted {
  color: #5C4033;
}

.sidebar-alt-3 .pill-count {
  background: #FFE5D6;
  color: #8F2D00;
}
```

- **Plus**:
  - Nuansa hangat dan optimis (seperti catatan tempel editorial modern), sangat kontras secara psikologis dari layar CAD yang dingin dan mekanis.
  - Permukaan *ivory* hangat lebih ramah mata dibanding putih murni `#FFFFFF` saat siang hari.
  - Perpaduan kuning, koral, oranye, dan semburat magenta di sudut bawah memberi kedalaman mesh yang kaya.
- **Minus**:
  - Luminansi keseluruhan cukup tinggi sehingga kurang ideal untuk sesi lembur malam di samping viewport CAD hitam pekat.
  - Indikator status hijau `Tersinkron` perlu nada hijau agak tua (`#0F7B45`) agar tidak kalah mencolok dengan kuning-oranye.

---

## Alternatif 4 — Emerald Plum Drift

![Alternatif 4 — Emerald Plum Drift](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_4_1796398778031.jpg)

- **Jenis**: Tricolor Gradient (vertikal-diagonal 3-stop tegas)
- **Palet Hex**:
  - Stop 1 (0%): `#402662` (Deep Royal Plum)
  - Stop 2 (52%): `#2F80ED` (Cobalt Azure)
  - Stop 3 (100%): `#30BE96` (Emerald Teal)
  - Aksen tab aktif & tombol `+`: `#B2FFDA` (Electric Mint) dengan teks `#0B191C` (kontras 15:1)
  - Scrim header / kartu: `rgba(12, 18, 30, 0.58)` / `rgba(10, 18, 28, 0.74)`
  - Teks utama / sekunder: `#F4FBF8` / `#C7E0D8` (kontras > 10:1 dan > 7.5:1)

### Resep CSS

```css
.sidebar-alt-4 {
  width: 368px;
  background-color: #402662;
  background-image: linear-gradient(170deg, #402662 0%, #2F80ED 52%, #30BE96 100%);
  color: #F4FBF8;
}

.sidebar-alt-4 .header-scrim {
  background: rgba(12, 18, 30, 0.58);
  border-bottom: 1px solid rgba(178, 255, 218, 0.22);
}

.sidebar-alt-4 .bento-card {
  background: rgba(10, 18, 28, 0.74);
  border: 1px solid rgba(178, 255, 218, 0.24);
  color: #F4FBF8;
}

.sidebar-alt-4 .text-muted {
  color: #C7E0D8;
}

.sidebar-alt-4 .tab-active,
.sidebar-alt-4 .btn-add {
  background: #B2FFDA;
  color: #0B191C;
}
```

- **Plus**:
  - **Paling seimbang untuk kerja CAD jangka panjang**: tetap punya tricolor gradient berani (plum → biru kobalt → zamrud) tapi intensitas cahayanya nyaman di samping layar teknis.
  - Aliran warna vertikal secara alami memandu mata dari header (plum tenang) ke daftar tugas (biru) hingga area *quick-add* (zamrud segar).
  - Tombol `+` dan tab aktif `#B2FFDA` langsung terbaca sebagai titik aksi utama.
- **Minus**:
  - Karena memakai *dark scrim* pada kartu, sebagian kecerahan gradasi biru-zamrud hanya terlihat penuh di sela-sela bento dan tepi jendela.
  - Lebih tenang dibanding Alternatif 2, sehingga kurang cocok jika user menginginkan nuansa "pop cerah".

---

## Alternatif 5 — Periwinkle Peach Prism

![Alternatif 5 — Periwinkle Peach Prism](file:///C:/Users/DMH/.gemini/antigravity-cli/brain/4b9b7128-e520-42b4-8f12-cf2b75f268f8/alt_5_1796398754967.jpg)

- **Jenis**: Mesh Gradient (4 titik `radial-gradient` statis bergaya prisma jenuh)
- **Palet Hex**:
  - Dasar kanvas: `#FFCAC9` (Coral Peach)
  - Titik mesh 1: `#737DFE` (Vivid Periwinkle)
  - Titik mesh 2: `#DF98FA` (Luminous Lilac)
  - Titik mesh 3: `#2F80ED` (Cobalt Blue)
  - Titik mesh 4: `#B2FFDA` (Electric Mint)
  - Scrim header / kartu: `rgba(255, 255, 255, 0.74)` / `rgba(255, 255, 255, 0.90)`
  - Teks utama / sekunder: `#14122E` (Deep Indigo) / `#49466B` (kontras > 13:1 dan > 7.5:1)

### Resep CSS

```css
.sidebar-alt-5 {
  width: 368px;
  background-color: #FFCAC9;
  background-image:
    radial-gradient(circle at 10% 8%, rgba(115, 125, 254, 0.95) 0%, rgba(115, 125, 254, 0) 56%),
    radial-gradient(circle at 86% 24%, rgba(255, 202, 201, 0.95) 0%, rgba(255, 202, 201, 0) 54%),
    radial-gradient(circle at 18% 58%, rgba(223, 152, 250, 0.92) 0%, rgba(223, 152, 250, 0) 56%),
    radial-gradient(circle at 22% 94%, rgba(47, 128, 237, 0.88) 0%, rgba(47, 128, 237, 0) 54%),
    radial-gradient(circle at 88% 86%, rgba(178, 255, 218, 0.95) 0%, rgba(178, 255, 218, 0) 56%);
  color: #14122E;
}

.sidebar-alt-5 .header-scrim {
  background: rgba(255, 255, 255, 0.74);
  border-bottom: 1px solid rgba(20, 18, 46, 0.12);
}

.sidebar-alt-5 .bento-card {
  background: rgba(255, 255, 255, 0.90);
  border: 1px solid rgba(115, 125, 254, 0.28);
  color: #14122E;
}

.sidebar-alt-5 .text-muted {
  color: #49466B;
}

.sidebar-alt-5 .pill-count {
  background: #ECEEFF;
  color: #2A3194;
}
```

- **Plus**:
  - Tampilan paling modern dan "segar" ala produk produktivitas kontemporer — memadukan warna dingin (periwinkle, kobalt, mint) dan hangat (peach, lilac) dalam satu mesh yang seimbang.
  - Teks indigo tua `#14122E` di atas kartu putih 90% terasa sangat tajam, bersih, dan profesional tanpa terlihat kaku.
  - Warna mesh tetap jelas berbeda di tiap sudut sidebar sehingga terasa hidup meski tanpa animasi.
- **Minus**:
  - Karena kartu berlatar terang, kontras tepi kiri sidebar terhadap layar CAD gelap terasa cukup tegas (seperti jendela terang menempel di kanvas gelap).
  - Membutuhkan *gap* bento yang cukup (minimal `10px–12px`) agar peleburan 5 titik warna mesh tetap terlihat jelas di antara kartu.

---

## Rekomendasi Cepat Berdasarkan Skenario Pemakaian

- **Paling nyaman di samping CAD gelap seharian**: **Alternatif 4 (Emerald Plum Drift)** atau **Alternatif 1 (Neon Aurora Mesh)**.
- **Paling berani & mencolok ala Dribbble**: **Alternatif 2 (Fuchsia Tangerine Pulse)**.
- **Paling segar untuk tema terang**: **Alternatif 5 (Periwinkle Peach Prism)** (seimbang dingin-hangat) atau **Alternatif 3 (Solar Citrus Mesh)** (hangat penuh).
