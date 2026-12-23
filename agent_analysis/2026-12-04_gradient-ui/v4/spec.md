# Spesifikasi Sistem UI Gradient Interaktif (Sidebar Tugas 368px)

Dokumen ini menetapkan sistem visual, pola gradient, kontrol tombol, dan mekanisme interaksi untuk sidebar tugas Windows selebar `368px` yang menempel di tepi kanan layar, berdampingan dengan perangkat lunak CAD bertema gelap. Seluruh warna bersumber langsung dari 8 pasangan gradient pada `referensi.webp`.

---

## A. Aturan Satu Gaya

Agar elemen dengan pola gradient berbeda tetap terbaca sebagai satu produk yang utuh (bukan tempelan gaya acak), setiap komponen wajib mematuhi tujuh aturan dasar berikut:

1. **Kanvas Navy-Ungu Gelap sebagai Bidang Penenang**
   Seluruh latar sidebar menggunakan permukaan gelap `#0B091A` dengan lapisan elevasi `#120E2A` (bukan hitam pekat `#000000`). Tujuannya agar warna gradient yang jenuh tidak menyilaukan mata pengguna yang sedang bekerja di viewport CAD gelap.
2. **Duotone Murni dari 8 Pasangan Referensi**
   Setiap permukaan gradient hanya boleh memakai tepat satu pasangan dua warna (`--g-a` dan `--g-b`) dari `referensi.webp`. Tidak ada pencampuran lintas pasangan, tidak ada gradient pelangi 3+ warna, dan tidak ada warna aksen tambahan di luar daftar 8 pasangan.
3. **Orientasi Cahaya Bersama (Kiri-Atas ke Kanan-Bawah)**
   Arah default seluruh sistem adalah `135deg` (seperti ke-8 swatch pada referensi). Saat pola berubah (radial, konik, atau split), titik terang tetap berakar di kuadran kiri-atas kecuali sedang merespons posisi kursor.
4. **Siluet Squircle Berjenjang (Bukan Serba Pil)**
   Bentuk mengikuti hierarki ukuran, bukan radius seragam:
   - Kartu tugas utama: `border-radius: 18px`
   - Panel chip baca (scrim) & toast Undo: `border-radius: 12px`
   - Tab kategori & input quick-add: `border-radius: 10px`
   - Badge tanggal: `border-radius: 7px`
   - Tombol aksi bulat (header, checkbox, mode, `+`): `border-radius: 9999px`
5. **Chip Kaca Tanpa Blur GPU**
   Chip kaca pada bagian bawah swatch referensi diterjemahkan menjadi lapisan semi-transparan solid dengan tepi atas `1px solid rgba(255, 255, 255, 0.24)` dan bayangan dalam halus `inset 0 1px 0 rgba(255, 255, 255, 0.22)`. Tidak menggunakan `backdrop-filter` maupun `filter: blur()`. Efek "kaca" tetap terasa karena gradient asli muncul utuh di sekeliling bingkai dan tepi kartu.
6. **Anggaran Performa GPU Ketat**
   - Dilarang memakai `backdrop-filter`, `filter: blur()`, atau `box-shadow` menyebar besar di semua kartu.
   - Saat diam (idle), tidak ada animasi CSS atau `requestAnimationFrame` yang berjalan (0% beban GPU).
   - Perubahan visual hanya memodifikasi CSS custom properties (`--mx`, `--my`, `--ang`, `--p`) yang sudah ter-throttle per frame saat pointer aktif, atau properti kompositor (`transform`, `opacity`, `background-position`).
   - Seluruh transisi gerakan wajib tunduk pada `@media (prefers-reduced-motion: reduce)`.
7. **Jaminan Kontras Teks Minimal 4.5:1 (WCAG AA) di Seluruh Bidang Gradient**
   Karena sebagian pasangan berpindah dari warna terang ke gelap, teks tidak boleh langsung diletakkan di atas gradient mentah tanpa aturan pasangan. Ke-8 pasangan dibagi menjadi dua kelompok keterbacaan:

### Tabel Kontras & Scrim untuk 8 Pasangan Warna

| ID | Pasangan Warna (`--g-a` + `--g-b`) | Karakter Luminansi | Strategi Keterbacaan | Warna Teks Utama | Warna Teks Sekunder | Kontras Minimum Terukur |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **P1** | `#007CBE` + `#FFF7AE` | Silang (sedang ke sangat terang) | Wajib **Scrim Chip Gelap** `rgba(11, 9, 26, 0.76)` di area teks | `#F7F8FC` | `#C9CDE0` | >= 9.4:1 (di atas `#FFF7AE` + scrim) |
| **P2** | `#E57A44` + `#251351` | Silang (hangat ke sangat gelap) | Wajib **Scrim Chip Gelap** `rgba(14, 10, 32, 0.70)` di area teks | `#F7F8FC` | `#D4CBE6` | >= 10.2:1 (di atas `#E57A44` + scrim) |
| **P3** | `#F1FEC6` + `#A882DD` | Terang menyeluruh | **Tinta Gelap Langsung** (tanpa scrim gelap); chip terang `rgba(255, 255, 255, 0.28)` opsional | `#0E0A24` | `#231B47` | >= 6.3:1 (di atas `#A882DD`) |
| **P4** | `#DB5375` + `#B3FFB3` | Terang-sedang menyeluruh | **Tinta Gelap Langsung**; untuk teks sekunder pakai chip terang `rgba(255, 255, 255, 0.34)` | `#0E0A24` | `#1A1230` | >= 5.1:1 (di atas `#DB5375`) |
| **P5** | `#02C3BD` + `#4E148C` | Silang (teal terang ke ungu gelap) | Wajib **Scrim Chip Gelap** `rgba(11, 9, 26, 0.74)` di area teks | `#F7F8FC` | `#C7D6E4` | >= 9.2:1 (di atas `#02C3BD` + scrim) |
| **P6** | `#629460` + `#F4D35E` | Terang-sedang menyeluruh | **Tinta Gelap Langsung**; chip terang `rgba(255, 255, 255, 0.26)` opsional | `#0E0A24` | `#1C2418` | >= 5.4:1 (di atas `#629460`) |
| **P7** | `#414288` + `#B0DB43` | Silang (indigo gelap ke chartreuse terang) | Wajib **Scrim Chip Gelap** `rgba(11, 9, 26, 0.76)` di area teks | `#F7F8FC` | `#D2D9C4` | >= 9.6:1 (di atas `#B0DB43` + scrim) |
| **P8** | `#FFC145` + `#EC368D` | Terang-sedang menyeluruh | **Tinta Gelap Langsung**; teks sekunder memakai chip terang `rgba(255, 255, 255, 0.32)` | `#0E0A24` | `#2B0D24` | >= 5.0:1 (di atas `#EC368D`) |

### Token CSS Dasar

```css
:root {
  --canvas-bg: #0B091A;
  --surface-deep: #120E2A;
  --rim-specular: rgba(255, 255, 255, 0.22);
  --scrim-dark: rgba(11, 9, 26, 0.76);
  --scrim-light: rgba(255, 255, 255, 0.32);
  --ink-light: #F7F8FC;
  --ink-light-muted: #C9CDE0;
  --ink-dark: #0E0A24;
  --ink-dark-muted: #231B47;

  /* 8 Pasangan Warna Referensi */
  --p1-a: #007CBE; --p1-b: #FFF7AE;
  --p2-a: #E57A44; --p2-b: #251351;
  --p3-a: #F1FEC6; --p3-b: #A882DD;
  --p4-a: #DB5375; --p4-b: #B3FFB3;
  --p5-a: #02C3BD; --p5-b: #4E148C;
  --p6-a: #629460; --p6-b: #F4D35E;
  --p7-a: #414288; --p7-b: #B0DB43;
  --p8-a: #FFC145; --p8-b: #EC368D;

  /* Variabel Kursor Default (diam di kiri-atas) */
  --mx: 22%;
  --my: 18%;
  --ang: 135deg;
  --p: 0%;
}

button, [role="tab"], [role="checkbox"], a[href], label[for] {
  cursor: pointer;
}

button:disabled, [aria-disabled="true"] {
  cursor: not-allowed;
  opacity: 0.45;
}
```

---

## B. 7 Keluarga Pola Gradient & Pemetaan Warna

Setiap jenis elemen memakai **keluarga pola** yang berbeda secara geometri agar hierarki langsung terbaca tanpa harus membaca label, namun seluruhnya menggunakan pasangan warna dan tepi specular yang sama.

### 1. Pola Diagonal Penuh (`pat-diagonal`)
- **Peran**: Kartu tugas berbintang (prioritas tinggi) atau kartu lebar 2 kolom di grid bento.
- **Karakter**: Paling dekat dengan swatch `referensi.webp`, diagonal `135deg` penuh dengan chip baca di bagian isi.

```css
.pat-diagonal {
  background: linear-gradient(var(--ang, 135deg), var(--g-a) 0%, var(--g-b) 100%);
  border: 1px solid var(--rim-specular);
  border-radius: 18px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24);
}
.pat-diagonal[data-scrim="dark"] .card-body {
  background: var(--scrim-dark);
  color: var(--ink-light);
  border-radius: 12px;
  border: 1px solid rgba(255, 255, 255, 0.14);
}
.pat-diagonal[data-scrim="none"] .card-body {
  color: var(--ink-dark);
}
```

### 2. Pola Lensa Radial Pojok (`pat-radial-lens`)
- **Peran**: Kartu tugas reguler 1 kolom di grid bento.
- **Karakter**: Warna A memancar dari satu pojok (atau posisi kursor saat hover) dan melebur ke warna B, memberi kesan ruang yang lebih tenang dibanding diagonal penuh.

```css
.pat-radial-lens {
  background: radial-gradient(
    130% 115% at var(--mx, 18%) var(--my, 16%),
    var(--g-a) 0%,
    var(--g-b) 92%
  );
  border: 1px solid var(--rim-specular);
  border-radius: 18px;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.20);
}
```

### 3. Pola Bingkai Konik Berongga (`pat-conic-rim`)
- **Peran**: Kartu selesai, kotak input quick-add, dan tab kategori tidak aktif.
- **Karakter**: Bagian dalam tetap navy gelap (`#120E2A`) agar tidak menyaingi kartu aktif, sementara bingkai `1.5px` di sekelilingnya membawa gradient pasangan warna yang bisa berputar mengikuti sudut kursor.

```css
.pat-conic-rim {
  background:
    linear-gradient(var(--surface-deep), var(--surface-deep)) padding-box,
    conic-gradient(from var(--ang, 135deg), var(--g-a), var(--g-b), var(--g-a)) border-box;
  border: 1.5px solid transparent;
  border-radius: 12px;
  color: var(--ink-light);
}
```

### 4. Pola Pita Terbelah Progres (`pat-split-fill`)
- **Peran**: Kartu tugas dengan daftar subtask dan Toast Undo.
- **Karakter**: Gradient dipotong menjadi dua zona berdasarkan variabel `--p` (persentase selesai atau sisa waktu). Sisi kiri penuh warna, sisi kanan meredup ke navy gelap dengan sisa tint warna B.

```css
.pat-split-fill {
  background:
    linear-gradient(
      90deg,
      var(--g-a) 0%,
      var(--g-b) var(--p, 40%),
      rgba(18, 14, 42, 0.92) calc(var(--p, 40%) + 1%),
      var(--surface-deep) 100%
    );
  border: 1px solid var(--rim-specular);
  border-radius: 18px;
}
```

### 5. Pola Sapuan Tepi Atas (`pat-crown-sweep`)
- **Peran**: Header sidebar dan tab kategori aktif.
- **Karakter**: Lapisan dasar diagonal lembut dikunci oleh pita kilau tipis 3px di tepi atas (mahkota), menandakan kontrol navigasi tingkat atas.

```css
.pat-crown-sweep {
  background:
    linear-gradient(90deg, var(--g-a) 0%, var(--g-b) 100%) top / 100% 3px no-repeat,
    linear-gradient(150deg, color-mix(in srgb, var(--g-a) 28%, var(--surface-deep)),
                            color-mix(in srgb, var(--g-b) 22%, var(--surface-deep)));
  border: 1px solid var(--rim-specular);
  border-radius: 10px;
  color: var(--ink-light);
}
```

### 6. Pola Cincin Konik Terukur (`pat-conic-ring`)
- **Peran**: Progress ring subtask dan pinggiran checkbox bulat.
- **Karakter**: Cincin melingkar murni CSS tanpa elemen SVG yang kompleks. Busur terisi memakai gradient dua warna; sisa busur memakai jalur gelap transparan.

```css
.pat-conic-ring {
  width: 24px;
  height: 24px;
  border-radius: 9999px;
  background: conic-gradient(
    from -90deg,
    var(--g-a) 0%,
    var(--g-b) var(--p, 0%),
    rgba(255, 255, 255, 0.14) var(--p, 0%) 100%
  );
  -webkit-mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2.5px));
          mask: radial-gradient(farthest-side, transparent calc(100% - 3px), #000 calc(100% - 2.5px));
}
```

### 7. Pola Kapsul Cakrawala (`pat-horizon-pill`)
- **Peran**: Tombol aksi primer (`+`, `Undo`), badge tanggal jatuh tempo, dan tombol hapus.
- **Karakter**: Gradient horizontal tajam (`90deg`) dengan ukuran latar `180% 100%` agar saat hover dapat digeser mulus lewat `background-position` tanpa memicu repaint berat.

```css
.pat-horizon-pill {
  background-image: linear-gradient(90deg, var(--g-a) 0%, var(--g-b) 55%, var(--g-a) 100%);
  background-size: 180% 100%;
  background-position: 0% 50%;
  border: 1px solid rgba(255, 255, 255, 0.26);
  border-radius: 9999px;
  transition: background-position 220ms cubic-bezier(0.22, 1, 0.36, 1), transform 120ms ease;
}
.pat-horizon-pill:hover {
  background-position: 100% 50%;
}
```

---

### Pemetaan 8 Pasangan Warna ke Kategori, Kartu, dan Kontrol Sistem

Karena daftar kategori dapat bertambah secara dinamis oleh pengguna, 4 pasangan didedikasikan untuk tab/kategori awal, 2 pasangan untuk status sistem dan prioritas, dan 2 pasangan dicadangkan untuk kategori tambahan pertama sebelum memasuki rotasi deterministik.

| Slot / Elemen | Pasangan Warna | Hex (`--g-a` + `--g-b`) | Pola Default | Alasan Desain |
| :--- | :--- | :--- | :--- | :--- |
| **Tab "Semua" & Header** | **P5** | `#02C3BD` + `#4E148C` | `pat-crown-sweep` | Teal ke ungu gelap menyatu alami dengan kanvas navy-ungu sebagai jangkar identitas utama. |
| **Kategori: Proyek A** | **P1** | `#007CBE` + `#FFF7AE` | `pat-radial-lens` (kartu) / `pat-crown-sweep` (tab) | Biru teknis ke krem terang memberi kesan presisi gambar kerja / CAD. |
| **Kategori: General** | **P3** | `#F1FEC6` + `#A882DD` | `pat-radial-lens` (kartu) / `pat-crown-sweep` (tab) | Pastel limau-lavender terasa ringan untuk tugas administrasi harian. |
| **Kategori: Proyek B** | **P6** | `#629460` + `#F4D35E` | `pat-radial-lens` (kartu) / `pat-crown-sweep` (tab) | Hijau zaitun ke kuning hangat kontras jelas dengan Proyek A agar tidak tertukar saat scan cepat. |
| **Tab Centang (Selesai)** | **P7** | `#414288` + `#B0DB43` | `pat-conic-rim` (kartu selesai) | Indigo tenang dengan aksen chartreuse segar menandai pekerjaan tuntas tanpa mencolok. |
| **Prioritas / Bintang & Tombol `+`** | **P8** | `#FFC145` + `#EC368D` | `pat-diagonal` (kartu bintang) / `pat-horizon-pill` (`+`) | Emas ke magenta memiliki daya tarik visual tertinggi untuk tugas mendesak dan aksi tambah. |
| **Peringatan Terlewat & Hapus** | **P2** | `#E57A44` + `#251351` | `pat-horizon-pill` (hapus/overdue) | Terakota ke indigo gelap memberi sinyal bahaya yang matang, tidak menyengat seperti merah neon. |
| **Kategori Tambahan #1 (mis. Proyek C) & Toast Undo** | **P4** | `#DB5375` + `#B3FFB3` | `pat-split-fill` (Undo) / `pat-radial-lens` (kartu) | Kontras koral-mint langsung memisahkan notifikasi sementara atau proyek baru dari proyek lama. |

**Aturan Skalabilitas Kategori Dinamis (> 4 kategori):**
Kategori baru ke-`n` mengambil pasangan warna secara deterministik berdasarkan urutan indeks `(n % 6)` dari daftar kategori `[P1, P3, P6, P4, P8, P2]` (P5 dikunci untuk "Semua", P7 dikunci untuk "Selesai"). Jika jumlah kategori melebihi 6 sehingga warna mulai berulang, kategori putaran kedua otomatis mengganti **pola kartu** dari `pat-radial-lens` menjadi `pat-conic-rim` dengan pita atas `3px`, sehingga dua kategori dengan warna sama tetap mudah dibedakan secara visual.

---

## C. Gradient untuk Tiap Jenis Tombol dan Kontrol

Aturan mutlak: **tidak ada satu pun tombol flat abu-abu atau tombol polos tanpa gradient**. Perbedaan fungsi dikomunikasikan melalui **pola gradient** dan **intensitas isi** (penuh vs bingkai konik).

| Kontrol | Pola Gradient | Pasangan Warna | Keadaan Diam (Default) | Hover | Active / Ditekan | Focus-Visible (Keyboard) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Header: Refresh** (bulat `30px`) | `pat-conic-rim` | P5 (`#02C3BD` + `#4E148C`) | Isi `#120E2A`, bingkai konik 1.5px | Sudut konik mengikuti kursor; isi naik ke tint teal 18% | Skala `0.94`, isi penuh diagonal P5 | Ring luar `2px solid #FFF7AE`, `outline-offset: 2px` |
| **Header: Pin** (bulat `30px`, toggle) | `pat-conic-rim` (off) / `pat-diagonal` (on) | P1 (`#007CBE` + `#FFF7AE`) | Off: bingkai konik P1. On: isi penuh diagonal P1 + ikon gelap `#0E0A24` | Off: bingkai menebal visual lewat tint isi 20%. On: geser sudut `165deg` | Skala `0.92` | Ring luar `2px solid #FFF7AE`, `outline-offset: 2px` |
| **Header: Tutup** (bulat `30px`) | `pat-conic-rim` | P2 (`#E57A44` + `#251351`) | Isi `#120E2A`, bingkai konik halus P2 | Isi penuh `pat-diagonal` P2 + scrim gelap tipis, ikon `#F7F8FC` | Skala `0.92`, gelap 10% | Ring luar `2px solid #FFC145`, `outline-offset: 2px` |
| **Tab Kategori** (tinggi `30px`) | `pat-conic-rim` (idle) / `pat-crown-sweep` (aktif) | Sesuai warna kategori | Idle: teks `#C9CDE0`, bingkai konik 1px warna kategori. Aktif: `pat-crown-sweep` + teks `#F7F8FC` | Idle: radial tint 16% mengikuti `--mx`. Aktif: mahkota atas bergeser | Skala `0.97` | Ring `2px solid var(--g-b)` (atau `#FFF7AE` jika gelap) |
| **Checkbox Bulat** (`20px`, area klik `32px`) | `pat-conic-ring` (unchecked) / `pat-diagonal` (checked) | Warna kartu induk | Unchecked: cincin konik 2px penuh, tengah transparan gelap. Checked: isi penuh gradient + tanda centang kontras tinggi | Cincin menebal + sorot radial kecil di tengah | Skala `0.88` (kompresi pegas) | Ring `2px solid #F7F8FC`, `outline-offset: 2px` |
| **Tombol Bintang** (`24px`, toggle) | `pat-conic-rim` (off) / `pat-diagonal` (on) | P8 (`#FFC145` + `#EC368D`) | Off: bingkai konik tipis P8, ikon garis `#C9CDE0`. On: isi penuh diagonal P8, ikon solid `#0E0A24` | Off: isi tint 24% P8. On: sudut berputar ke `180deg` | Skala `0.86` | Ring `2px solid #FFC145`, `outline-offset: 2px` |
| **Tombol Hapus** (muncul saat hover kartu, `26px`) | `pat-horizon-pill` | P2 (`#E57A44` + `#251351`) | Tersembunyi (`opacity: 0`, tetap fokusabel lewat keyboard) | Muncul `opacity: 1`; saat tombol di-hover, gradient bergeser ke ujung terakota terang + ikon `#F7F8FC` | Skala `0.90`, rim putih terang | `opacity: 1` otomatis saat fokus + ring `2px solid #FFC145` |
| **Badge Tanggal** (kapsul `22px`) | `pat-horizon-pill` (jatuh tempo) / chip kaca (normal) | Normal: warna kartu. Hari ini: P8. Terlewat: P2 | Normal: chip gelap `rgba(11,9,26,0.72)` + border gradient 1px. Hari ini: P8 + teks `#0E0A24`. Terlewat: P2 + scrim gelap + teks `#F7F8FC` | Geser `background-position` 100% | N/A (atau buka pemilih tanggal dengan skala `0.96`) | Ring `2px solid #FFF7AE` jika interaktif |
| **Progress Ring Subtask** (`24px`) | `pat-conic-ring` | Warna kartu induk (100%: P7) | Busur terisi sesuai `--p` (`0%` hingga `100%`), angka di tengah (mis. `2/4`) memakai kontras 4.5:1 | Busur berotasi halus +15deg saat kartu di-hover | N/A | N/A (indikator status dengan `aria-label`) |
| **Quick-Add: Tombol Mode Bulat** (`34px`) | `pat-radial-lens` | Warna kategori aktif (default P5) | Lingkaran radial lensa dengan ikon mode (tugas / tanggal / proyek) berkontras >= 4.5:1 | Pusat radial mengikuti kursor | Skala `0.90`, rotasi ikon 90deg | Ring `2px solid #FFF7AE`, `outline-offset: 2px` |
| **Quick-Add: Input Teks** (tinggi `36px`) | `pat-conic-rim` | Warna kategori aktif | Isi `#120E2A`, bingkai konik 1px redup (opacity warna 45%), placeholder `#9FA5C0` (>= 5.2:1) | Bingkai naik kecerahan 80% | Saat fokus: bingkai penuh 1.5px + sudut `--ang` bergeser mengikuti posisi ketik | Ring luar tipis `1px` + bingkai konik terang (tanpa `outline: none` polos) |
| **Quick-Add: Tombol `+`** (`34px` bulat) | `pat-horizon-pill` | P8 (`#FFC145` + `#EC368D`) | Isi penuh gradient emas-magenta, ikon `+` tebal `#0E0A24` (kontras >= 8:1) | Sapuan cakrawala bergeser ke sisi magenta + angkat `translateY(-1px)` | Skala `0.90`, inset gelap halus | Ring `2px solid #F1FEC6`, `outline-offset: 2px` |
| **Toast Undo: Tombol `Undo`** (tinggi `28px`) | `pat-horizon-pill` | P4 (`#DB5375` + `#B3FFB3`) | Kapsul penuh koral-mint, label `Urungkan` berwarna `#0E0A24` (kontras >= 5.1:1) | Sapuan gradient bergeser penuh ke ujung mint | Skala `0.94` | Ring `2px solid #F7F8FC`, `outline-offset: 2px` |

### Contoh Resep CSS Siap Pakai: Tombol Bulat Header & Tombol `+`

```css
/* Tombol bulat header (Refresh / Pin / Tutup) */
.hdr-btn {
  width: 30px;
  height: 30px;
  border-radius: 9999px;
  display: grid;
  place-items: center;
  background:
    linear-gradient(var(--surface-deep), var(--surface-deep)) padding-box,
    conic-gradient(from var(--ang, 135deg), var(--g-a), var(--g-b), var(--g-a)) border-box;
  border: 1.5px solid transparent;
  color: var(--ink-light);
  transition: transform 140ms ease, background-color 180ms ease;
}
.hdr-btn:hover {
  background:
    linear-gradient(135deg, color-mix(in srgb, var(--g-a) 32%, var(--surface-deep)),
                            color-mix(in srgb, var(--g-b) 24%, var(--surface-deep))) padding-box,
    conic-gradient(from var(--ang, 135deg), var(--g-a), var(--g-b), var(--g-a)) border-box;
}
.hdr-btn[aria-pressed="true"] {
  background: linear-gradient(135deg, var(--g-a), var(--g-b));
  border-color: var(--rim-specular);
  color: var(--ink-dark);
}
.hdr-btn:active { transform: scale(0.92); }
.hdr-btn:focus-visible {
  outline: 2px solid #FFF7AE;
  outline-offset: 2px;
}

/* Tombol Quick-Add (+) */
.qa-add-btn {
  width: 34px;
  height: 34px;
  border-radius: 9999px;
  display: grid;
  place-items: center;
  --g-a: var(--p8-a);
  --g-b: var(--p8-b);
  background-image: linear-gradient(90deg, var(--g-a) 0%, var(--g-b) 55%, var(--g-a) 100%);
  background-size: 180% 100%;
  background-position: 0% 50%;
  border: 1px solid rgba(255, 255, 255, 0.30);
  color: var(--ink-dark);
  transition: background-position 220ms cubic-bezier(0.22, 1, 0.36, 1), transform 120ms ease;
}
.qa-add-btn:hover { background-position: 100% 50%; transform: translateY(-1px); }
.qa-add-btn:active { transform: scale(0.90); }
.qa-add-btn:focus-visible { outline: 2px solid #F1FEC6; outline-offset: 2px; }
```

---

## D. Sistem Interaksi Berbasis Gradient (14 Ide)

Seluruh interaksi kursor dijalankan oleh **satu listener terdelegasi** pada kontainer sidebar dengan penguncian `requestAnimationFrame` (hanya aktif saat pointer bergerak di dalam jendela sidebar; berhenti total saat kursor keluar atau diam).

### Mesin Pelacak Kursor Ringkas (Shared JS Core)

```js
// Dipasang sekali pada elemen .sidebar-root
let rafId = 0;
const root = document.querySelector('.sidebar-root');

root.addEventListener('pointermove', (e) => {
  const el = e.target.closest('[data-grad-track]');
  if (!el || rafId) return;
  rafId = requestAnimationFrame(() => {
    rafId = 0;
    const r = el.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * 100;
    const y = ((e.clientY - r.top) / r.height) * 100;
    const ang = Math.atan2(y - 50, x - 50) * (180 / Math.PI) + 90;
    el.style.setProperty('--mx', `${x.toFixed(1)}%`);
    el.style.setProperty('--my', `${y.toFixed(1)}%`);
    el.style.setProperty('--ang', `${ang.toFixed(1)}deg`);
  });
}, { passive: true });
```

Berikut 14 ide interaksi gradient yang mencakup seluruh pemicu (hover, click, press-and-hold, selesai/centang, drag, fokus keyboard, dan kondisi data):

---

### 1. Lensa Senter Kursor (Cursor Lens Tracking)
- **Pemicu**: Hover (`pointermove`) di atas kartu tugas.
- **Perilaku**: Titik pusat gradient radial (`--mx`, `--my`) mengikuti ujung kursor dengan halus di balik chip baca, sehingga warna `--g-a` seolah "mengintip" di bawah posisi pointer. Saat pointer keluar, titik kembali ke `18% 16%`.
- **Resep CSS/JS ringkas**:
  ```css
  .task-card {
    background: radial-gradient(125% 110% at var(--mx, 18%) var(--my, 16%), var(--g-a) 0%, var(--g-b) 95%);
  }
  ```
  (Menggunakan shared JS core di atas; pada `pointerleave`, hapus inline `--mx`/`--my`.)
- **Kegunaan nyata**: Memberi kepastian target kartu mana yang sedang ditunjuk di grid bento 2 kolom yang padat (`368px`) tanpa membesarkan kartu atau mengganggu layout tetangga.
- **Biaya performa**: Rendah.

### 2. Kompas Bingkai Konik (Conic Rim Compass)
- **Pemicu**: Hover (`pointermove`) di atas tombol bulat header, tab tidak aktif, dan kartu selesai.
- **Perilaku**: Sudut gradient pada bingkai `1.5px` (`--ang`) berputar menghadap posisi kursor, sehingga sisi bingkai yang paling dekat dengan kursor menyala dengan warna `--g-a` yang lebih cerah.
- **Resep CSS/JS ringkas**:
  ```css
  .pat-conic-rim:hover {
    background:
      linear-gradient(var(--surface-deep), var(--surface-deep)) padding-box,
      conic-gradient(from var(--ang, 135deg), var(--g-a) 0deg, var(--g-b) 180deg, var(--g-a) 360deg) border-box;
  }
  ```
- **Kegunaan nyata**: Memberi umpan balik taktil pada tombol kecil `30px` di tepi layar sehingga pengguna CAD tidak salah klik antara Refresh, Pin, dan Tutup.
- **Biaya performa**: Rendah.

### 3. Riak Kilau Titik Klik (Click Specular Pulse)
- **Pemicu**: Click (`pointerdown`) pada tombol aksi (`+`, tab kategori, tombol header, tombol Undo).
- **Perilaku**: Tepat pada koordinat klik (`--cx`, `--cy`), lapisan radial tipis sewarna `--g-b` mengembang sekali selama `260ms` lalu menghilang, sementara tombol sedikit memadat (`scale(0.94)`). Tidak pernah berulang.
- **Resep CSS/JS ringkas**:
  ```css
  .btn-click-ripple {
    background-image:
      radial-gradient(circle at var(--cx, 50%) var(--cy, 50%), rgba(255,255,255,0.42) 0%, transparent 60%),
      linear-gradient(135deg, var(--g-a), var(--g-b));
    background-size: 0% 0%, 100% 100%;
    background-repeat: no-repeat;
  }
  .btn-click-ripple.is-pulsing {
    animation: grad-pulse 260ms ease-out 1;
  }
  @keyframes grad-pulse {
    from { background-size: 10% 10%, 100% 100%; }
    to   { background-size: 220% 220%, 100% 100%; }
  }
  ```
  JS: saat `pointerdown`, set `--cx`/`--cy` lalu tambah class `.is-pulsing` dan lepas di `animationend`.
- **Kegunaan nyata**: Konfirmasi instan bahwa klik benar-benar diterima di jendela sidebar (sering kali klik pertama di Windows hanya memindahkan fokus dari jendela CAD ke sidebar).
- **Biaya performa**: Rendah.

### 4. Balik Polaritas Klik (Polarity Flip on Toggle)
- **Pemicu**: Click pada kontrol toggle (Tombol Pin, Tombol Bintang, Tombol Mode Quick-Add).
- **Perilaku**: Saat status berpindah dari nonaktif ke aktif, pola melompat dari `pat-conic-rim` (bingkai tipis berongga) menjadi `pat-diagonal` (isi penuh), sekaligus membalik arah warna dari `135deg` ke `315deg`.
- **Resep CSS/JS ringkas**:
  ```css
  .toggle-btn[aria-pressed="false"] {
    background: linear-gradient(var(--surface-deep), var(--surface-deep)) padding-box,
                conic-gradient(from 135deg, var(--g-a), var(--g-b), var(--g-a)) border-box;
    color: var(--ink-light);
  }
  .toggle-btn[aria-pressed="true"] {
    background: linear-gradient(315deg, var(--g-a), var(--g-b));
    color: var(--ink-dark);
  }
  ```
- **Kegunaan nyata**: Status aktif/nonaktif (misalnya sidebar sedang "Pinned Always-on-Top" atau tidak) langsung terbaca dari penglihatan tepi (peripheral vision) tanpa menoleh penuh dari viewport CAD.
- **Biaya performa**: Rendah.

### 5. Isi Tahan-Tekan untuk Hapus Aman (Press-and-Hold Charge to Delete)
- **Pemicu**: Press-and-hold (`pointerdown` selama `600ms`) pada tombol Hapus di kartu tugas (atau tahan tombol untuk menghapus permanen tugas berbintang).
- **Perilaku**: Saat tombol ditekan dan ditahan, gradient P2 (`#E57A44` + `#251351`) menyapu dari kiri ke kanan mengisi tombol dari `0%` ke `100%` lewat `background-position`. Jika dilepas sebelum penuh, sapuan langsung memantul mundur dan penghapusan batal.
- **Resep CSS/JS ringkas**:
  ```css
  .del-btn {
    background-image: linear-gradient(90deg, var(--p2-a) 0%, var(--p2-b) 50%, var(--surface-deep) 50%);
    background-size: 200% 100%;
    background-position: 100% 50%;
    transition: background-position 150ms ease;
  }
  .del-btn.is-holding {
    background-position: 0% 50%;
    transition: background-position 600ms linear;
  }
  ```
  JS: `pointerdown` memulai `setTimeout(600)` + class `.is-holding`; `pointerup`/`pointerleave` membatalkan timer dan melepas class.
- **Kegunaan nyata**: Mencegah salah hapus tugas penting di ruang kartu yang sempit, tanpa perlu memunculkan dialog konfirmasi modal yang menghalangi tampilan.
- **Biaya performa**: Rendah.

### 6. Pengisian Cepat Tahan-Tekan Mode Quick-Add (Hold-to-Cycle Mode Ring)
- **Pemicu**: Press-and-hold (`pointerdown` > `350ms`) pada tombol mode bulat di quick-add.
- **Perilaku**: Klik biasa mengganti mode satu langkah; menahan tombol mengisi cincin konik di tepi tombol (`--p` dari `0%` ke `100%`) lalu membuka pilihan cepat kategori/tanggal langsung di atas bilah quick-add dengan warna pasangan kategori tujuan.
- **Resep CSS/JS ringkas**:
  ```css
  .mode-btn::before {
    content: "";
    position: absolute; inset: -3px; border-radius: 9999px;
    background: conic-gradient(var(--g-a) var(--hold, 0%), transparent 0%);
    -webkit-mask: radial-gradient(farthest-side, transparent calc(100% - 2px), #000 0);
            mask: radial-gradient(farthest-side, transparent calc(100% - 2px), #000 0);
  }
  ```
- **Kegunaan nyata**: Memungkinkan alur satu tangan yang cepat di bilah bawah `368px` tanpa menambah banyak tombol kecil baru.
- **Biaya performa**: Rendah.

### 7. Sapuan Tuntas & Pengempisan ke Bingkai (Completion Sweep-to-Rim)
- **Pemicu**: Click pada checkbox bulat untuk menandai tugas selesai.
- **Perilaku**: Saat dicentang, tirai diagonal P7 (`#414288` + `#B0DB43`) menyapu melintasi kartu selama `280ms`, lalu isi kartu meluruh menjadi gelap (`#120E2A`) menyisakan pola `pat-conic-rim` tipis P7 dan teks dicoret redup (kontras tetap >= 4.5:1 dengan `#A9B0C8`).
- **Resep CSS/JS ringkas**:
  ```css
  .task-card.is-completing {
    background-image: linear-gradient(135deg, var(--p7-a), var(--p7-b), var(--surface-deep));
    background-size: 220% 220%;
    animation: complete-sweep 280ms cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }
  @keyframes complete-sweep {
    0%   { background-position: 0% 0%; }
    100% { background-position: 100% 100%; }
  }
  .task-card.is-done {
    background: linear-gradient(var(--surface-deep), var(--surface-deep)) padding-box,
                conic-gradient(from 135deg, var(--p7-a), var(--p7-b), var(--p7-a)) border-box;
    border: 1px solid transparent;
  }
  ```
- **Kegunaan nyata**: Memberi kepuasan visual sesaat saat tugas selesai, lalu langsung menurunkan bobot visual kartu agar mata kembali fokus ke tugas yang masih terbuka.
- **Biaya performa**: Rendah.

### 8. Pita Slot Jatuh & Gravitasi Seret (Drag Target Gradient Seam)
- **Pemicu**: Drag kartu tugas untuk mengurutkan ulang atau memindahkan ke tab kategori lain.
- **Perilaku**: Kartu yang diseret meningkatkan sudut kontrasnya (`--ang: 165deg`) dengan tepi putih `1.5px` dan bayangan elevasi tunggal. Sementara itu, celah target (drop slot) atau tab kategori tujuan menyalakan garis pita horizontal `pat-horizon-pill` yang mengambil pasangan warna kartu yang sedang diseret.
- **Resep CSS/JS ringkas**:
  ```css
  .drop-slot.is-over {
    height: 6px;
    border-radius: 9999px;
    background: linear-gradient(90deg, var(--drag-a), var(--drag-b));
  }
  .tab-btn.is-drop-target {
    background: linear-gradient(135deg, var(--drag-a), var(--drag-b));
    color: var(--drag-ink);
  }
  ```
- **Kegunaan nyata**: Pengguna langsung melihat pratinjau warna kategori tujuan dan posisi tepat jatuhnya kartu di grid 2 kolom sebelum melepas mouse.
- **Biaya performa**: Sedang (memperbarui posisi kartu saat drag via `transform: translate3d()`).

### 9. Suar Fokus Keyboard Berjalan (Keyboard Focus Beacon)
- **Pemicu**: Navigasi `Tab` / `Shift+Tab` (`:focus-visible`) pada kartu, tombol, tab, atau input.
- **Perilaku**: Alih-alih outline biru standar browser yang bentrok dengan 8 pasangan warna, elemen yang difokus menampilkan cincin ganda kontras tinggi: bingkai konik elemen naik ke opasitas penuh + outline luar `2px solid #FFF7AE` (dengan `outline-offset: 2px`) yang memiliki kontras > 16:1 terhadap kanvas `#0B091A`.
- **Resep CSS/JS ringkas**:
  ```css
  .sidebar-root :focus-visible {
    outline: 2px solid #FFF7AE;
    outline-offset: 2px;
  }
  .task-card:focus-visible .card-body {
    border-color: rgba(255, 247, 174, 0.65);
  }
  ```
- **Kegunaan nyata**: Memenuhi aksesibilitas keyboard penuh (Tab, Enter, Space, Escape) sehingga pengguna yang mengetik cepat lewat quick-add atau pintasan tidak pernah kehilangan posisi kursor fokus.
- **Biaya performa**: Rendah.

### 10. Laju Gradient Subtask Hidup (Live Subtask Progress Fill)
- **Pemicu**: Kondisi data: perubahan rasio subtask selesai (`done / total`, misalnya `1/4` -> `2/4`).
- **Perilaku**: Dua elemen bergerak sinkron secara deterministik (bukan loop): (a) cincin `pat-conic-ring` di sudut kartu bertambah sudut busurnya sesuai `--p`, dan (b) pita bawah kartu `pat-split-fill` meluas dari kiri ke kanan. Ketika mencapai `100%`, pasangan warna cincin otomatis berganti ke P7 (`#414288` + `#B0DB43`).
- **Resep CSS/JS ringkas**:
  ```css
  .subtask-bar {
    height: 4px;
    border-radius: 9999px;
    background: linear-gradient(90deg, var(--g-a) 0%, var(--g-b) var(--p), rgba(255,255,255,0.12) var(--p));
    transition: --p 240ms ease; /* atau update width inner bar dengan transform: scaleX() */
  }
  ```
  *Catatan GPU*: Untuk kompatibilitas penuh tanpa `@property` repaint, gunakan elemen bar dalam `transform: scaleX(var(--ratio))` dengan `transform-origin: left`.
- **Kegunaan nyata**: Di grid 2 kolom yang sempit, pengguna dapat membaca kemajuan proyek hanya dalam sepersekian detik tanpa membuka detail kartu.
- **Biaya performa**: Rendah.

### 11. Pergeseran Suhu Jatuh Tempo (Due-Date Thermal Shift)
- **Pemicu**: Kondisi data: waktu mendekati jatuh tempo (Hari Ini) atau sudah terlewat (Overdue).
- **Perilaku**: Kartu tidak berkedip (tidak ada animasi diam). Sebagai gantinya, badge tanggal dan tepi atas kartu berganti pola dan warna secara statis namun tegas:
  - **Hari Ini**: Badge memakai `pat-horizon-pill` P8 (`#FFC145` + `#EC368D`, teks `#0E0A24`).
  - **Terlewat**: Badge memakai P2 (`#E57A44` + `#251351` + scrim gelap, teks `#F7F8FC`) dan kartu mendapat pita tepi atas `3px` berwarna P2.
- **Resep CSS/JS ringkas**:
  ```css
  .task-card[data-due="overdue"] {
    background-image:
      linear-gradient(90deg, var(--p2-a), var(--p2-b)),
      radial-gradient(130% 115% at var(--mx, 18%) var(--my, 16%), var(--g-a) 0%, var(--g-b) 92%);
    background-size: 100% 3px, 100% 100%;
    background-repeat: no-repeat;
  }
  ```
- **Kegunaan nyata**: Tugas yang terlewat langsung menonjol di tengah proyek lain tanpa mengganggu konsentrasi kerja dengan kedipan yang melelahkan mata.
- **Biaya performa**: Rendah.

### 12. Sapuan Satu Kali Sinkronisasi Header (One-Shot Sync Sweep)
- **Pemicu**: Kondisi data: proses sinkronisasi dimulai (manual klik Refresh atau sinkronisasi otomatis) dan saat selesai/gagal.
- **Perilaku**: Saat sinkronisasi berjalan, garis tipis `2px` di dasar header menyapu sekali melintasi lebar `368px` memakai P5 (`#02C3BD` + `#4E148C`). Begitu sinkron selesai, garis langsung berhenti dan memudar ke diam (0 FPS). Jika gagal/offline, garis tetap statis (tidak beranimasi) dengan warna P2 (`#E57A44` + `#251351`) disertai teks status "Sinkron gagal, klik Refresh".
- **Resep CSS/JS ringkas**:
  ```css
  .header-sync-line {
    height: 2px;
    background: linear-gradient(90deg, transparent 0%, var(--p5-a) 45%, var(--p5-b) 55%, transparent 100%);
    transform: translateX(-100%);
  }
  .header-sync-line[data-state="syncing"] {
    animation: sync-pass 900ms cubic-bezier(0.4, 0, 0.2, 1) 1;
  }
  .header-sync-line[data-state="error"] {
    background: linear-gradient(90deg, var(--p2-a), var(--p2-b));
    transform: translateX(0);
  }
  @keyframes sync-pass {
    from { transform: translateX(-100%); }
    to   { transform: translateX(100%); }
  }
  ```
- **Kegunaan nyata**: Memberi status jaringan yang jujur (loading, sukses, error) tepat di tepi header tanpa memutar ikon terus-menerus yang memboroskan GPU dan mengalihkan perhatian.
- **Biaya performa**: Rendah.

### 13. Detak Ketik pada Bingkai Quick-Add (Typing Cadence Rim)
- **Pemicu**: Input teks pada kotak quick-add (saat pengguna mengetik judul tugas baru).
- **Perilaku**: Setiap karakter yang diketik menggeser sudut bingkai konik input (`--ang`) sebesar `+14deg` secara halus, dan segera setelah input tidak kosong (`length > 0`), tombol `+` di sebelah kanan berpindah dari posisi gradient redup ke posisi penuh P8 yang siap diklik.
- **Resep CSS/JS ringkas**:
  ```js
  input.addEventListener('input', () => {
    const len = input.value.trim().length;
    inputWrap.style.setProperty('--ang', `${135 + (len * 14) % 360}deg`);
    addBtn.disabled = len === 0;
  });
  ```
- **Kegunaan nyata**: Menghubungkan secara visual antara aksi mengetik dan kesiapan tombol `+` (mengurangi kebingungan apakah input sudah bisa dikirim dengan Enter atau klik).
- **Biaya performa**: Rendah.

### 14. Susut Pita Toast Undo (Undo Countdown Gradient Bar)
- **Pemicu**: Tugas baru saja dihapus atau diselesaikan (munculnya Toast Undo selama 5 detik).
- **Perilaku**: Toast Undo menggunakan latar `#120E2A` dengan bingkai P4 (`#DB5375` + `#B3FFB3`). Di tepi bawah toast terdapat pita gradient `3px` P4 yang menyusut mulus dari `scaleX(1)` ke `scaleX(0)` selama `5000ms`. Saat kursor hover di atas toast, penyusutan dijeda (`animation-play-state: paused`) sehingga pengguna tidak perlu panik mengejar tombol `Urungkan`.
- **Resep CSS/JS ringkas**:
  ```css
  .toast-bar {
    height: 3px;
    background: linear-gradient(90deg, var(--p4-a), var(--p4-b));
    transform-origin: left;
    animation: toast-drain 5000ms linear forwards;
  }
  .toast-undo:hover .toast-bar,
  .toast-undo:focus-within .toast-bar {
    animation-play-state: paused;
  }
  @keyframes toast-drain {
    from { transform: scaleX(1); }
    to   { transform: scaleX(0); }
  }
  ```
- **Kegunaan nyata**: Pengguna tahu persis berapa detik tersisa untuk membatalkan penghapusan, dan jeda saat hover mencegah toast hilang tepat sebelum tombol diklik.
- **Biaya performa**: Rendah (murni `transform: scaleX()`).

### Aturan Wajib `prefers-reduced-motion`

```css
@media (prefers-reduced-motion: reduce) {
  .pat-horizon-pill,
  .hdr-btn,
  .qa-add-btn,
  .del-btn,
  .task-card {
    transition-duration: 0.01ms !important;
  }
  .btn-click-ripple.is-pulsing,
  .task-card.is-completing,
  .header-sync-line[data-state="syncing"] {
    animation: none !important;
  }
  /* Toast tetap menunjukkan sisa waktu secara statis tanpa gerakan menerus;
     atau pakai transisi instan saat selesai */
  .toast-bar {
    animation: none !important;
    transform: scaleX(1);
  }
}
```
Pada mode `prefers-reduced-motion: reduce`, seluruh umpan balik tetap bekerja melalui perubahan warna/pola secara instan (misalnya balik polaritas bingkai ke isi penuh, pergantian warna P7 saat selesai, dan cincin fokus keyboard `#FFF7AE`).

---

## E. 5 Ide yang Paling Direkomendasikan

Jika harus memprioritaskan implementasi tahap pertama agar sidebar `368px` langsung terasa hidup, terukur, dan nyaman dipakai berjam-jam di sebelah software CAD gelap, lima interaksi berikut membentuk paket yang paling kuat dan saling melengkapi:

1. **#1 Lensa Senter Kursor (Cursor Lens Tracking)**
   *Alasan*: Ini adalah jembatan paling langsung antara estetika swatch `referensi.webp` dan interaksi mouse yang diminta user. Biaya GPU-nya sangat rendah (hanya menggeser titik pusat radial saat kursor bergerak di dalam satu kartu) dan langsung memperjelas target pada grid bento 2 kolom yang padat.
2. **#2 Kompas Bingkai Konik (Conic Rim Compass) + #4 Balik Polaritas Klik (Polarity Flip on Toggle)**
   *Alasan*: Keduanya menyelesaikan syarat "SEMUA tombol ikut bergradient" tanpa membuat layar penuh warna yang melelahkan mata. Tombol nonaktif tampil tenang dengan bingkai tipis yang merespons arah mouse, lalu langsung terisi penuh saat diklik/aktif (sangat krusial untuk tombol Pin dan Bintang).
3. **#5 Isi Tahan-Tekan untuk Hapus Aman (Press-and-Hold Charge to Delete)**
   *Alasan*: Di lebar `368px`, tombol hapus berdekatan dengan judul dan checkbox. Sapuan gradient P2 saat ditekan menggantikan dialog konfirmasi pop-up yang mengganggu, memberi rasa kontrol fisik, dan tetap menyatu dengan bahasa visual gradient.
4. **#7 Sapuan Tuntas & Pengempisan ke Bingkai (Completion Sweep-to-Rim)**
   *Alasan*: Memberikan hadiah visual singkat saat mencentang tugas, lalu secara otomatis mengembalikan fokus mata ke tugas yang belum selesai dengan mengubah kartu tuntas menjadi bingkai konik gelap yang tenang.
5. **#10 Laju Gradient Subtask Hidup (Live Subtask Progress Fill) + #11 Pergeseran Suhu Jatuh Tempo (Due-Date Thermal Shift)**
   *Alasan*: Mengubah gradient dari sekadar hiasan menjadi pembawa informasi nyata (data-driven). Tanpa animasi idle apa pun, pengguna CAD cukup melirik sekilas ke tepi kanan layar untuk mengetahui progres subtask dan tugas mana yang sudah melewati tenggat.
