# Spesifikasi Desain Ulang Gradient UI (Non-Neon, Menyatu)

Dokumen ini mendiagnosis secara jujur kegagalan visual pada prototipe sebelumnya (`demo.html` / `ditolak.jpg`), merumuskan prinsip gradient kontemporer yang menyatu untuk sidebar tugas 368px di samping software CAD gelap, lalu menyajikan 4 arah desain berbeda beserta rekomendasi.

---

## 1. Diagnosis Jujur: Kenapa Demo Lama Nabrak dan Terasa Neon

Acuan awal (`referensi.webp`) adalah galeri 8 swatch gradient yang berdiri sendiri di atas ruang kosong gelap. Masalah muncul ketika 8 pasangan itu disalin mentah-mentah ke dalam ruang kerja padat selebar 368px.

1. **Hue (rona) saling bertabrakan dalam satu bidang sempit**
   Setiap pasangan di referensi menyatukan dua rona yang berjauhan di roda warna (komplementer atau hampir komplementer), seperti biru-cyan `#007CBE` ke kuning `#FFF7AE` (jarak sekitar 138 derajat), pink `#DB5375` ke hijau mint `#B3FFB3` (sekitar 150 derajat), serta indigo `#414288` ke hijau lime `#B0DB43`. Di ruang interpolasi sRGB, dua warna yang berseberangan melewati zona abu-abu keruh di tengah, lalu melompat tajam ke warna neon di ujungnya.
2. **Terlalu banyak warna aktif sekaligus**
   Dalam satu layar 368px tampil 8 pasangan warna penuh secara serentak: header cyan-ungu, 5 tab dengan bingkai berbeda, 7 kartu dengan palet dingin dan hangat bercampur acak, badge oranye dan kuning-pink, serta tombol tambah oranye-magenta. Di samping viewport CAD gelap (yang sudah padat oleh garis layer berwarna), sidebar ini berebut perhatian dan melelahkan mata.
3. **Chroma (saturasi) berlebihan di atas latar sangat gelap**
   Warna seperti `#02C3BD`, `#B3FFB3`, `#B0DB43`, `#EC368D`, dan `#FFC145` berada di chroma OKLCH 0.16 hingga 0.24. Diletakkan di atas kanvas hampir hitam `#0B091A`, efek kontras simultan membuat warna-warna tersebut memancar seperti lampu neon toko.
4. **Lightness (kecerahan) melompat-lompat antar kartu dan di dalam satu kartu**
   Di dalam satu kartu, `p1` melompat dari biru sedang (`#007CBE`, L sekitar 0.57) ke kuning nyaris putih (`#FFF7AE`, L sekitar 0.96). Antar kartu yang bersebelahan, "Koridor tipikal" tampak gelap karena scrim sementara "Rapat mingguan" di sebelahnya menyala terang hampir putih. Hasilnya adalah pola papan catur terang-gelap yang mematahkan ritme baca.
5. **Kotak scrim di dalam kartu (`.scrim .body` dan `.k-split .body`)**
   Karena lightness kedua ujung gradient tidak seragam, demo lama menambal keterbacaan teks dengan menaruh kotak gelap `rgba(11,9,26,.76)` berbingkai tipis di dalam kartu. Secara visual ini menciptakan "kartu di dalam kartu" (double-bezel) yang canggung: gradient terasa hanya jadi bingkai tebal tempelan, bukan permukaan kartu yang utuh.
6. **Pola `.k-split` membelah kartu secara kasar**
   Transisi tajam dari warna terang ke `#120E2A` tepat di titik `var(--p)` membelah kartu subtask menjadi dua potongan kontras (setengah menyala, setengah hitam pekat). Alih-alih terasa halus, kartu berubah menjadi batang progres raksasa yang memotong komposisi.
7. **Bingkai `.rim` dan kontrol terasa seperti stiker tempelan**
   `conic-gradient` dua warna kontras tinggi pada garis tipis 1.5px di tombol kecil (24px sampai 30px) menimbulkan kesan garis RGB gaming. Tombol bintang nonaktif berupa lingkaran hitam di atas kartu terang tampak seperti lubang, sedangkan badge `Terlewat` harus mengandalkan `text-shadow` hitam karena kontras aslinya tidak mencukupi.

---

## 2. Tren Gradient Kontemporer (Non-Neon)

Gradient modern pada perangkat lunak kreatif dan produktivitas (seperti permukaan gelap macOS Sequoia, Linear, Raycast, Arc, dan sistem editorial kontemporer) tidak lagi memakai dua warna ekstrem yang saling berteriak. Ada empat karakter utama yang membuatnya terlihat kekinian sekaligus tenang:

1. **Analogous Atmospheric Sheen (Kilau Atmosferik Berdekatan)**
   Gradient dibangun dari dua rona yang berjarak dekat (20 hingga 45 derajat di OKLCH). Perpindahannya terasa seperti cahaya alami yang menyapu permukaan, bukan dua cat berbeda yang dicampur paksa.
2. **Tinted Dark Metal & Graphite (Permukaan Gelap Terwarnai)**
   Untuk pendamping software kerja gelap (CAD, IDE, DAW), warna diturunkan ke zona gelap-menengah dengan chroma terkendali. Kategori tetap mudah dibedakan sekilas, tetapi tidak pernah menyilaukan mata saat berpindah dari kanvas CAD ke sidebar.
3. **Mineral & Architectural Pigment (Pigmen Matte Alami)**
   Jika memakai permukaan terang, warnanya digeser ke pigmen mineral dan kertas matte (batu, sage, mist blue, tanah liat, oker lembut) dengan saturasi rendah-menengah dan kecerahan seragam. Teks gelap tinta arang langsung tajam tanpa perlu kotak scrim.
4. **Tekstur Mikro Statis (Anti-Banding)**
   Sedikit tekstur grain statis (opacity 2% sampai 4%, tanpa animasi) pada tema gelap-menengah atau kertas memecah garis patah 8-bit dan memberi kesan material nyata (aluminium bead-blasted, kertas katun, atau keramik matte).

---

## 3. Prinsip Seamless Berbasis OKLCH

Agar seluruh elemen terasa satu gaya, bebas neon, dan lolos aksesibilitas tanpa tambalan:

1. **Koridor Lightness (L) seragam**
   - Dalam satu pasangan (`--a` ke `--b`): selisih ΔL dijaga ≤ 0.05.
   - Antar 8 pasangan (`p1` sampai `p8`): seluruhnya berada di koridor kecerahan yang sama (baik koridor gelap untuk tema gelap, maupun koridor terang matte untuk tema terang).
   - Dampaknya: satu warna teks (terang atau gelap) otomatis mencapai kontras ≥ 4.5:1 di kedua ujung maupun titik tengah gradient, sehingga **kotak scrim di dalam kartu dihapus total**.
2. **Chroma (C) terkendali dan merata**
   - Rentang chroma dijaga di 0.04 hingga 0.11 (tidak pernah melewati 0.14). Kategori terasa setara secara visual; hanya sinyal status mendesak (`p2` Terlewat dan `p8` Hari ini/Bintang) yang diberi sedikit dorongan rona hangat agar terbaca lebih dulu.
3. **Jarak Hue (H) berdekatan per pasangan**
   - Jarak hue antara `--a` dan `--b` dibatasi 20 hingga 45 derajat. Interpolasi sRGB tetap bersih dan halus tanpa pita abu-abu keruh di tengah.
4. **Progres subtask tanpa membelah kartu**
   - Kartu `.k-split` tetap mempertahankan permukaan gradient penuh yang utuh. Progres `var(--p)` hadir sebagai elemen halus yang menyatu (garis tepi bawah tipis 2px sampai 3px, atau sapuan tint super lembut dengan batas halus), didampingi indikator cincin `.ring`.
5. **Kontrol mengikuti polaritas permukaan**
   - Semua tombol (header, tab, checkbox, bintang, hapus, mode, tambah, toast) tetap bergradient dan merespons `--mx`, `--my`, serta `--ang`, tetapi pinggirannya memakai campuran warna yang halus (`color-mix` / transparansi terkendali) tanpa efek RGB tajam dan tanpa `text-shadow` penambal.

---

## 4. Empat Arah Desain

Seluruh nilai warna di bawah ditulis dalam format HEX (hasil pemetaan dari koridor OKLCH yang seragam) dan telah dihitung rasio kontras WCAG 2.x minimal 4.5:1 pada kedua ujung `--a` dan `--b` untuk teks utama maupun subteks.

---

### Arah 1 (`t1`): Anodized Dusk
**Rasa:** Aluminium anodized kelas studio dan instrumen presisi (seperti bodi kamera gelap atau perangkat keras audio). Sangat tenang di samping CAD gelap, tanpa silau, dengan kilau logam halus yang mengikuti gerakan kursor.
**Polaritas:** Cangkang sangat gelap `#101216`, kartu logam gelap-menengah (`L_bg` 0.029 sampai 0.054), teks utama `#F2F4F8` (kontras 9.2:1 hingga 12.1:1), subteks `#D2D7E3` (kontras 7.0:1 hingga 9.2:1).

| Kelas | Peran | `--a` | `--b` | Karakter Rona |
| :--- | :--- | :---: | :---: | :--- |
| `.p1` | Proyek A | `#1F3B4D` | `#2A3552` | Steel Teal ke Slate Blue |
| `.p2` | Hapus / Terlewat | `#5A2828` | `#47233B` | Burnt Terracotta ke Plum Rust |
| `.p3` | General | `#37344A` | `#453348` | Warm Slate ke Smoked Mauve |
| `.p4` | Proyek C / Undo | `#4E2C3E` | `#3F2C4C` | Dusty Rose ke Warm Berry |
| `.p5` | Header / Semua | `#223A42` | `#28364A` | Deep Petrol ke Mineral Slate |
| `.p6` | Proyek B | `#2A3F33` | `#3A3D28` | Deep Moss ke Olive Pine |
| `.p7` | Selesai | `#283938` | `#263442` | Sage Slate ke Cool Teal |
| `.p8` | Bintang / Tambah | `#573C1E` | `#5C2F2A` | Burnished Amber ke Copper Ochre |

**Pola:**
- `.k-lens`: kilau specular radial halus (`rgba(255,255,255,.09)`) yang mengikuti `--mx, --my` di atas lapisan linear `--a` ke `--b`.
- `.k-diag`: sapuan logam miring yang sudutnya berputar mengikuti `--ang`.
- `.k-split`: kartu tetap utuh dengan gradient linear penuh; progres `var(--p)` muncul sebagai bilah presisi tipis 3px di tepi bawah bergradasi terang.
- `.rim` & `.tab`: bingkai hairline 1.5px bergradasi logam yang sudut kilaunya berputar mengikuti `--ang` saat hover.
- `.pill`: permukaan anodized penuh yang bergeser halus saat hover.

**Plus:** Paling nyaman untuk sesi kerja CAD berjam-jam; nol silau; kontras teks tertinggi (AAA); menyatu alami dengan antarmuka CAD gelap.
**Minus:** Perbedaan antar kategori lebih halus dan tidak seceria swatch terang pada `referensi.webp`.

---

### Arah 2 (`t2`): Mineral Mist
**Rasa:** Keramik matte dan kertas katun berpigmen mineral (sage, mist blue, pasir hangat, tanah liat lembut) yang tersusun rapi di dalam cangkang sidebar gelap. Ini adalah tafsir ulang paling dekat dengan spirit swatch terang di `referensi.webp`, tetapi seluruh sifat neonnya dibuang dan kecerahannya diseragamkan.
**Polaritas:** Cangkang gelap arang `#15171C` dengan header/tab gelap bertinted (teks `#F3F5F9`), sedangkan kartu dan tombol kapsul memakai permukaan mineral matte terang (`L_bg` 0.456 sampai 0.629) dengan tinta gelap `#16181F` (kontras 8.4:1 hingga 11.2:1) dan subteks `#323642` (kontras 5.8:1 hingga 7.7:1).

| Kelas | Peran | `--a` | `--b` | Karakter Rona |
| :--- | :--- | :---: | :---: | :--- |
| `.p1` | Proyek A | `#AFC9D8` | `#BDC4DF` | Glacier Mist ke Periwinkle Fog |
| `.p2` | Hapus / Terlewat | `#DFAEA0` | `#D9A7B2` | Soft Terracotta ke Dusty Coral |
| `.p3` | General | `#D3CED8` | `#C8C2DC` | Warm Linen ke Lilac Stone |
| `.p4` | Proyek C / Undo | `#D8B5BE` | `#CBB7D4` | Clay Blush ke Dusty Mauve |
| `.p5` | Header / Semua | `#B2CFCB` | `#B7C7D8` | Mineral Teal ke Slate Mist |
| `.p6` | Proyek B | `#B9CEB8` | `#CFD1AE` | Eucalyptus Sage ke Warm Moss |
| `.p7` | Selesai | `#B9CCC5` | `#BCC7D1` | Celadon ke Cool Mist |
| `.p8` | Bintang / Tambah | `#E2C89F` | `#E0B6A2` | Warm Sand ke Soft Apricot |

**Pola:**
- `.k-lens`: pendar cahaya lembut (`radial-gradient` lebar mengikuti `--mx, --my`) di atas sapuan mineral linear.
- `.k-diag`: sapuan diagonal lembut dengan sudut `--ang`.
- `.k-split`: kartu tetap terang utuh; progres `var(--p)` berupa pita tinta gelap semi-transparan tipis 3px di dasar kartu yang bersih.
- `.rim` & `.tab`: cangkang gelap dengan tepi bergradasi mineral halus (tanpa kilau neon) yang mengikuti `--ang`.
- Kontrol dalam kartu (`.cb`, `.star`, `.badge.plain`): beradaptasi ke tinta gelap sehingga tidak ada bulatan hitam yang bolong di atas kartu terang.

**Plus:** Kategori proyek paling cepat dibedakan sekilas; segar dan kekinian; tidak butuh scrim sama sekali; paling setia pada ide kartu berwarna cerah di `referensi.webp` tanpa menjadi neon.
**Minus:** Area kartu cukup terang sehingga di ruangan sangat gelap sedikit lebih mencolok dibanding tema serba gelap.

---

### Arah 3 (`t3`): Velvet Twilight
**Rasa:** Atmosfer senja editorial yang kaya pigmen (biru Prusia, plum asap, pinus dalam, amber hangat) di atas kanvas obsidian hangat `#121016`. Lebih hidup dan berkarakter dibanding `t1`, tetapi tetap jauh dari neon berkat saturasi terkendali dan tekstur grain statis super halus (3%).
**Polaritas:** Cangkang obsidian hangat `#121016`, kartu pigmen gelap-menengah (`L_bg` 0.048 sampai 0.098), teks utama putih gading `#FAF7F2` (kontras 6.6:1 hingga 10.1:1), subteks `#DDD6CE` (kontras 4.9:1 hingga 7.5:1).

| Kelas | Peran | `--a` | `--b` | Karakter Rona |
| :--- | :--- | :---: | :---: | :--- |
| `.p1` | Proyek A | `#244868` | `#383B73` | Prussian Blue ke Dusk Indigo |
| `.p2` | Hapus / Terlewat | `#7A3232` | `#612B49` | Deep Vermilion ke Smoked Burgundy |
| `.p3` | General | `#4E3E6B` | `#633B62` | Smoked Amethyst ke Dusk Plum |
| `.p4` | Proyek C / Undo | `#703753` | `#533B6E` | Mulberry Rose ke Fig Violet |
| `.p5` | Header / Semua | `#24515C` | `#34446B` | Deep Aegean ke Twilight Slate |
| `.p6` | Proyek B | `#2F5643` | `#4B5330` | Pine Forest ke Deep Olive |
| `.p7` | Selesai | `#2B4E4A` | `#2E445A` | Deep Jade ke Storm Teal |
| `.p8` | Bintang / Tambah | `#785020` | `#7C3D32` | Warm Amber ke Terracotta Gold |

**Pola:**
- `.k-lens`: dua lapis gradient (kabut radial lebar mengikuti `--mx, --my` dipadukan dengan gradasi linear lembut) memberi kedalaman seperti beludru.
- `.k-diag`: sapuan warna miring berputar mengikuti `--ang` dengan kilau tepi atas sangat halus.
- `.k-split`: kartu tetap utuh; progres `var(--p)` digambarkan lewat sapuan cahaya lembut yang memudar halus di bagian kiri ditambah garis progres 2.5px di tepi bawah.
- Tekstur grain SVG statis 3% di lapisan `.side::after` (tanpa animasi, `pointer-events: none`) menghilangkan banding dan mengikat semua kartu ke satu permukaan material.

**Plus:** Keseimbangan terbaik antara ekspresi warna yang kaya dan kenyamanan mata di samping CAD gelap; warna kategori langsung terbaca jelas tanpa terasa menyala seperti neon; punya kedalaman material yang modern.
**Minus:** Sedikit lebih kaya warna dibanding `t1` jika pengguna menginginkan sidebar yang hampir menghilang di tepi layar.

---

### Arah 4 (`t4`): Warm Draftsman
**Rasa:** Meja gambar arsitek, kertas kalkir batu hangat, dan spidol Copic bernuansa bumi (warm stone, sandstone, lichen moss, blueprint slate, ochre). Seluruh sidebar menggunakan palet terang-hangat rendah silau (bukan putih menyilaukan) sehingga terasa seperti buku catatan fisik yang diletakkan di sebelah monitor CAD gelap.
**Polaritas:** Cangkang batu hangat `#D8D1C7`, kartu pigmen kertas bumi (`L_bg` 0.416 sampai 0.660), teks utama tinta espresso `#1E1A16` (kontras 7.6:1 hingga 11.6:1), subteks umber `#3E362F` (kontras 5.2:1 hingga 7.9:1).

| Kelas | Peran | `--a` | `--b` | Karakter Rona |
| :--- | :--- | :---: | :---: | :--- |
| `.p1` | Proyek A | `#B5C2C9` | `#C2C4BA` | Blueprint Slate ke Mist Denim |
| `.p2` | Hapus / Terlewat | `#D9A896` | `#CFA29E` | Terracotta Clay ke Burnt Rose |
| `.p3` | General | `#DDD3C5` | `#CFC4B4` | Warm Parchment ke Sandstone |
| `.p4` | Proyek C / Undo | `#D4B5AE` | `#C8B4BC` | Warm Clay ke Muted Plum Stone |
| `.p5` | Header / Semua | `#CEC7BC` | `#C2C1B8` | Warm Putty ke Pebble Grey |
| `.p6` | Proyek B | `#BFC9B4` | `#CCC7A8` | Lichen Moss ke Dry Olive |
| `.p7` | Selesai | `#C2C8BE` | `#C7C3B9` | Dry Sage ke Warm Ash |
| `.p8` | Bintang / Tambah | `#DFC295` | `#D9B293` | Ochre Paper ke Warm Apricot |

**Pola:**
- Geometri lebih arsitektural: radius kartu `14px`, tab/header `8px`, garis tepi tinta halus `rgba(30,26,22,.16)` menggantikan kesan plastik mengilap.
- `.k-lens`: sorotan cahaya kertas hangat mengikuti `--mx, --my`.
- `.k-diag`: sapuan cat air/spidol miring mengikuti `--ang`.
- `.k-split`: kartu tetap utuh; progres `var(--p)` tampil sebagai mistar ukur tipis 3px di tepi bawah dengan skala kontras tinta espresso.
- `.rim` & `.tab`: bingkai kertas berlapis dengan tepi gradient lembut yang mengikuti `--ang`.

**Plus:** Identitas paling unik dan langsung relevan dengan pengguna CAD/arsitektur; mustahil terlihat neon atau generik AI; kontras baca paling alami seperti kertas cetak di ruang kerja terang.
**Minus:** Cangkang terang tetap lebih kontras terhadap viewport CAD gelap di ruangan remang-remang; warna antar proyek lebih kalem (monokromatik hangat).

---

## 5. Rekomendasi

**Rekomendasi utama: Arah 3 (`t3` Velvet Twilight)** sebagai tampilan bawaan (default), dengan **Arah 1 (`t1` Anodized Dusk)** sebagai opsi paling tenang atau **Arah 2 (`t2` Mineral Mist)** jika pengguna tetap menyukai kartu berwarna terang di dalam cangkang gelap.

Alasan memilih **Velvet Twilight (`t3`)** sebagai rekomendasi utama:
1. **Menyatu dengan CAD gelap tanpa menjadi suram.** Kanvas obsidian dan kartu gelap-menengah menjaga fokus tetap di viewport kerja, tetapi pigmennya cukup kaya sehingga perbedaan antar proyek langsung tertangkap oleh penglihatan tepi.
2. **Menjawab "kekinian tapi bukan neon" secara tepat.** Gradient dua lapis berdekatan dengan grain mikro statis memberi nuansa material kontemporer yang matang, bebas dari kotak scrim dan bebas dari patahan `.k-split`.
3. **Skalabilitas tinggi untuk tugas nyata.** Semua status (Terlewat, Hari ini, Bintang, Selesai, Progres subtask) terbaca jelas dengan satu polaritas teks terang yang konsisten di setiap kartu.
