# Analisa Objektif: Usulan Sistem Tab Kategori, Efek Sambung-Fade & Posisi Strip Fokus

Cakupan pemeriksaan: `AGENTS.md`, `DESIGN.md`, `DEVELOPMENT.md` (2.A/2.B), `agent_analysis/2026-12-17_audit-ui-neon/laporan.md`, `src/components/ProjectList.tsx` (baris 1-170, 1150-1210, 1375-1435, 2150-2400, 2730-3030, 4100-4280), `src/App.css` (baris 1-425), `src/lib/tauriApi.ts` (baris 550-650), `src/App.tsx` (baris 200-300, 2450-2800, 3000-3100, 3200-3350), `src/types.ts` (baris 1-100).
Tidak diperiksa: `src-tauri/src/*`, `src/components/StatusBar.tsx`, `src/components/QuickAdd.tsx`, `tests/frontend-helpers.test.ts` (tidak dibutuhkan untuk analisa baris kategori & strip Fokus).
Batasan sesi: read-only, tanpa shell/terminal, tanpa ubah kode atau git.

---

## Ringkasan Eksekutif & Kesimpulan

**Apakah usulan user intuitif secara objektif? Jawaban singkat: Campuran (1 ya, 1 bersyarat, 1 tidak).**

| Butir Usulan | Putusan Objektif | Alasan Inti |
| :--- | :--- | :--- |
| **1. Tab singkatan 2 huruf** (`RS TUV` -> `RT`, `Waduk Sari` -> `WS`) | **Tidak intuitif** | Mengubah *recognition* (langsung kenali) menjadi *recall* (hafal kode). Gagal pada kata tunggal (`General`), rentan tabrakan inisial, dan mengecilkan target drag-drop. |
| **2. Tab aktif sambung & fade ke area kartu** | **Intuitif bersyarat** | Metafora tab map jelas memisahkan tab aktif vs non-aktif, tetapi **berkonflik teknis** dengan `overflow-x-auto` + `.fade-x`, terputus oleh banner `Mode Atur`/`Completed`, dan warna fade penuh menelan tepi atas kartu borderless. |
| **3. Pindah strip "Fokus hari ini" ke atas kategori** | **Sangat intuitif (Direkomendasikan)** | Strip Fokus bersifat **lintas kategori** (`ProjectList.tsx:1150-1165`), bukan isi tab aktif. Menaruhnya di atas tab memperbaiki kesalahan hirarki informasi yang ada sekarang. |

**Rekomendasi Tegas: Pilih Varian V3** (chip/tab nama penuh dengan scroll horizontal adaptif + kontras aktif/non-aktif sesuai `DESIGN.md:158` + strip Fokus dipindah ke atas kategori). Jika metafora "tab map sambung" tetap diinginkan, terapkan **hanya versi datar-ringan** (tanpa *concave fillet*, tint tipis 12-16% di atas feed) di atas V3, **tanpa** mengubah label menjadi singkatan 2 huruf.

---

## A. Penilaian Intuitif per Butir Usulan

### 1. Baris Kategori Menjadi Tab Singkatan 2 Huruf (`Semua` Penuh, Lainnya Inisial 2 Kata)

**Kelebihan nyata:**
- Memaksimalkan kepadatan horizontal pada sidebar `368px`: tanpa scroll, bisa menampung `Semua` + 5 kategori sekaligus (lihat hitungan budget di bawah).
- Mengurangi pemotongan teks acak seperti kondisi sekarang saat `projects.length <= 3` (`ProjectList.tsx:2749, 2783, 2821` memakai `flex-1` sehingga ruang teks sempit).

**Kekurangan serius (alasan dinilai kurang intuitif):**
1. **Recognition vs Recall:** Sidebar ini dipakai *sekilas* (1-2 detik) di sebelah software CAD/3D. Membaca `"Waduk Sari"` adalah *recognition* (instan); menerjemahkan `"WS"` kembali menjadi `"Waduk Sari"` adalah *recall* (beban memori). Saat user tidak membuka suatu proyek beberapa hari, singkatan 2 huruf berubah jadi tebakan.
2. **Edge cases & tabrakan singkatan yang tidak terhindarkan:**

| Kasus Nyata | Contoh | Masalah pada Aturan "Inisial 2 Kata" |
| :--- | :--- | :--- |
| **Tabrakan inisial** | `"RS TUV"` vs `"Rapat Tim"` | Keduanya menjadi **`RT`**. User wajib membedakan hanya lewat warna atau urutan (melanggar `DESIGN.md:282` dan `antislop-human`: tidak boleh mengandalkan warna saja). |
| **Kategori 1 kata** | `"General"`, `"Pribadi"`, `"CAD"` | Tidak punya kata kedua. Jadi 1 huruf (`"G"`)? Atau 2 huruf awal (`"GE"`)? Keduanya inkonsisten dengan `"RT"`/`"WS"`. |
| **Awalan angka/simbol/emoji** | `"2026 Proyek"`, `"#urgent"`, `"📐 CAD"`, `"kerja"` | Inisial menjadi `"2P"`, `"#"`/`"U"`, emoji terpotong surrogate pair jika pakai `str[0]`, atau kapitalisasi tidak seragam. |
| **Nama sangat panjang** | `"Revisi Struktur Jembatan Utara"` | `"RS"` bentrok dengan `"RS TUV"` dan kehilangan kata kunci paling penting (`Jembatan`). |
| **Kategori banyak (>6-8)** | 8-12 Google Task Lists | Tetap butuh scroll horizontal, tetapi sekarang user harus men-scroll daftar kode 2 huruf yang sulit dipindai. |

3. **Kecepatan pindah tab & target klik:** Pintasan keyboard `1-9` sudah tersedia (`App.tsx:3243, 3285-3291`). Untuk mouse, tombol sempit `32-36px` menurunkan kecepatan bidik (Hukum Fitts) dan memperbesar salah klik dibanding chip `64-90px`. Target minimum `>= 32px` (`DESIGN.md:136, 264`) masih bisa dipenuhi secara tinggi/lebar (`min-w-[36px] min-h-[32px]`), tetapi margin kesalahannya tipis.
4. **Kaitan warna kategori saat tab non-aktif netral:** Di `DESIGN.md:158`, chip aktif memakai `{card.<warna>}` penuh, sedangkan non-aktif memakai `{surface-strong}` + teks `{muted}`. Jika tab non-aktif **netral tanpa titik warna** DAN teksnya **singkatan 2 huruf**, maka kedua petunjuk identitas (nama penuh + warna kategori kartu) sama-sama hilang. User kehilangan jembatan mental antara warna kartu di tab `Semua` dengan tab kategorinya.
5. **Aksesibilitas & Kontras:**
   - Saat ini baris kategori memakai `<nav>` + `aria-pressed` (`ProjectList.tsx:2769-2780, 2818, 2873`), bukan pola tab penuh (`role="tablist"`, `role="tab"`, `aria-selected`, `aria-controls`, navigasi panah Kiri/Kanan + `Home`/`End` dengan roving `tabindex`).
   - Pada tab singkatan, `aria-label={project.title}` dan `title={project.title}` wajib ada (`antislop-human` R-39), tetapi tooltip `title` baru muncul setelah hover ~500-700ms (lambat untuk penggunaan cepat) dan tidak tampil saat *keyboard focus*.
   - **Kontras tema Terang & Gelap:** Pada `DESIGN.md:12-73`, teks `{ink}` di atas kartu pastel `>= 6:1` (lulus AA), dan `{muted}` di atas `{canvas}`/`{surface-strong}` juga aman (`#595959` di `#fffaf0` = 6,7:1; `#a8b0ae` di `#0f1a1a` = 8,0:1; di `#f5f0e0` / `#243636` sedikit lebih rendah tetapi tetap di atas 4,5:1). Namun pembeda **aktif vs non-aktif** wajib tidak hanya warna: perlu bentuk/ketinggian, ketebalan font, atau indikator garis/sambungan yang kontras non-teks `>= 3:1` (WCAG 1.4.11).

**Hitungan Budget Lebar `348px` (Bersih Saat Ini) vs `344px` (`DESIGN.md`):**
- Panel `368px` - padding `2×10px` (`App.tsx:3595` via audit) = **`348px`** sekarang (atau `368 - 2×12` = **`344px`** di `DESIGN.md:125`).
- Dikurangi tombol kanan sticky: `+` (`w-7` = 28px di `ProjectList.tsx:2861`, atau `32px` di `DESIGN.md:136`) + `Completed` (`w-8` = 32px di `ProjectList.tsx:2877`) + 2 gap `6px` = `72px` (sekarang) atau `76px` (`DESIGN.md`).
- **Sisa ruang scroll kategori:** **`276px`** (sekarang) / **`268px`** (`DESIGN.md`).

| Varian | Lebar Estimasi per Item (font 12-13px, gap 6px) | Jumlah Muat Tanpa Scroll di `268-276px` | Contoh Nyata (`Semua`, `RS TUV`, `General`, `Waduk Sari`) |
| :--- | :--- | :---: | :--- |
| **V1 (Singkatan 2 huruf)** | `Semua` ~58px; tiap singkatan (`RT`, `WS`, `GE`) ~36px (`min-w-[36px]`) | **`Semua` + 5 kategori** (total 6 tab: 58 + 5×42 = 268px) | Muat semua 4 tab + sisa ~90px |
| **V2 (Aktif penuh, non-aktif dot+singkatan)** | Aktif ~68-94px; `Semua` ~58px; non-aktif `[• RT]` ~48px | **4 tab** saat `Waduk Sari` aktif (58 + 94 + 2×48 + 3×6 = 266px) | Muat semua 4 tab, tapi **bergeser horizontal** tiap ganti tab |
| **V3 (Chip nama penuh adaptif)** | `Semua` ~56px; `RS TUV` ~68px; `General` ~68px; `Waduk Sari` ~88px | **3 tab penuh** + tepi tab ke-4 (56 + 68 + 68 + 2×6 = 204px; +88px = 298px -> scroll tipis 22-30px) | 3 tab muat utuh, tab ke-4 terintip jelas (affordance scroll) |

### 2. Tab Aktif Sambung ke Area Kartu lalu Memudar (Fade)

**Kelebihan:**
- Metafora folder/map sangat jelas menyatakan status aktif **berdasarkan bentuk dan koneksi spasial**, bukan warna saja (lolos `DESIGN.md:282` dan `antislop-human`).
- Memberi identitas visual khas yang menyatu dengan warna kategori kartu di bawahnya.

**Kekurangan:**
- **Konflik komponen antara tab dan feed:** Saat ini ada 2 bar kontekstual yang muncul tepat di antara baris kategori dan feed: info bar `Completed` (`ProjectList.tsx:2975-2988`) dan banner `Mode Atur` (`ProjectList.tsx:2990-3016`). Jika tab aktif menyambung ke feed, munculnya kedua bar ini memotong sambungan map secara fisik atau memaksa bar masuk ke dalam area berwarna tab aktif.
- **Tepi atas kartu menghilang:** Di `DESIGN.md:169, 268`, kartu tidak punya border dan tidak punya shadow. Di tab kategori spesifik (mis. `RS TUV` berwarna coral), jika area atas feed juga memudar dari coral penuh (100%), kartu pertama berwarna coral akan **menyatu tanpa batas** dengan latar fade di belakangnya.
- **Konflik CSS dengan scroll horizontal (`.fade-x`):** Dijelaskan detail di Bagian C.

### 3. Strip "Fokus Hari Ini" Dipindah ke Atas Baris Kategori

**Penilaian objektif: Ini bagian paling kuat dari usulan user.**
- Secara data, `starredTasks` (`ProjectList.tsx:1150-1165`) mengambil maksimal 3 tugas aktif berbintang dari **seluruh proyek**, bukan hanya `activeCategory`.
- Di kondisi sekarang (`ProjectList.tsx:2769-2973`), strip Fokus berada **di bawah** baris kategori, sehingga secara visual seolah-olah ia adalah isi dari tab yang dipilih (bahkan tetap muncul saat user membuka tab `Completed`!).
- Memindahkannya ke atas baris kategori menyelaraskan hirarki visual dengan hirarki data: **Global (Header -> Fokus Hari Ini) -> Filter (Baris Kategori) -> Isi Terfilter (Feed Kartu)**.

---

## B. Dampak pada Fitur yang Ada

| Fitur & Lokasi Kode | Dampak Usulan User (V1 + Sambung-Fade + Fokus di Atas) | Dampak Varian Rekomendasi (V3 + Fokus di Atas) |
| :--- | :--- | :--- |
| **Drag kartu ke kategori** (`ProjectList.tsx:2157-2185, 2323-2333, 2806-2829`) | **Tinggi (Negatif):** Target drop `[data-drop-category-id]` menyusut jadi `~36px`. Saat menyeret kartu ke atas, user harus menebak inisial 2 huruf + membidik kotak sempit. Auto-scroll tepi `22px` (`L2327-2330`) mudah salah picu saat membidik tab paling kiri/kanan. | **Positif:** Target drop lebar `68-90px` dengan nama terbaca jelas. Saat drag aktif, tab non-aktif bisa menampilkan warna kategori penuh + outline putus-putus (`L2823`). |
| **Klik kanan kategori (warna & hapus)** (`ProjectList.tsx:1375-1387, 2817, 4176-4266`) | **Sedang (Negatif):** Di popover hapus (`L4191`), user bisa salah klik kanan kategori bertabrakan inisial (`RT` mana yang dihapus?). Perlu menampilkan nama kategori di judul popover agar aman. | **Aman:** Nama penuh selalu terlihat sebelum klik kanan; tetap disarankan menampilkan judul kategori di popover warna/hapus. |
| **Tombol `+` buat kategori** (`ProjectList.tsx:1389-1420, 2850-2868`) | **Rendah:** Tetap sticky di kanan luar scroll. Koordinat `openCreateCategoryPopover` (`L1404-1419`) memakai `rect.bottom + 4`, tetap akurat walau baris kategori turun ke bawah strip Fokus. | **Nol dampak** pada logika; cukup naikkan lebar dari `w-7` (28px) ke `32px` (`DESIGN.md:136`). |
| **Tab `Completed`** (`DESIGN.md:159-162`, `ProjectList.tsx:2870-2897`) | **Sedang:** Berada di luar `.category-scroll`. Jika tab aktif harus "sambung ke feed", `Completed` yang di luar scroll juga harus bisa menyambung ke feed (dan menampung info bar `"Auto-hapus 7 hari"` di `L2975` di dalam zona sambungannya). | **Nol konflik:** Tetap tombol pil ikon centang `32px` di ujung kanan luar scroll sesuai `DESIGN.md:159-162`. |
| **Mode `Atur Layout`** (`ProjectList.tsx:2990-3016`) | **Sedang:** Banner `"Mode Atur · Esc selesai"` muncul antara tab dan `.bento-scroll`. Pada tab sambung, banner ini harus diletakkan *di dalam* wadah feed berwarna/fade agar sambungan tab tidak putus. | **Nol konflik:** Banner `Mode Atur` tetap duduk rapi di antara baris kategori dan `.bento-scroll`. |
| **Tinggi panel adaptif F8** (`App.tsx:3034-3067`) | **Rendah-Sedang:** Rumus `overhead = mainEl.clientHeight - scrollEl.clientHeight` (`L3047`) otomatis mencakup strip Fokus baik di atas maupun di bawah kategori. **Namun**, `useEffect` (`L3060-3067`) hanya bergantung pada `morphPhase, panelOpenSeq, activeCategory, hasLoadedCache, layoutVersion, isArranging` **tanpa `starredTaskIds.length`**! Jika jumlah item Fokus berubah (0->1 atau 1->3) saat panel terbuka, tinggi adaptif baru menyesuaikan saat ganti tab/buka ulang (sudah terjadi sekarang, tidak memburuk, tapi perlu dicatat). | Sama seperti V1; tidak menambah dependensi berbahaya pada F8. |
| **Strip Fokus lintas kategori** (`ProjectList.tsx:1150-1165, 2900-2973`) | **Positif:** Pindah ke atas tab kategori menyamakan posisi visual dengan cakupan globalnya. | **Positif:** Sama. |
| **Persisten `activeCategory`** (`App.tsx:226`, `src/types.ts:76-90`) | **Nol perubahan skema:** `activeCategory` saat ini hanya state sesi React (`useState("all")`, tidak disimpan di `cache.json`). Tetap bekerja identik dengan `1-9` (`App.tsx:3243, 3285`) dan `handlePaletteSelectTask` (`App.tsx:2780-2786`). | **Nol perubahan skema.** |

---

## C. Kelayakan Teknis: "Tab Aktif Sambung lalu Fade ke Kartu"

### Kendala Keras yang Wajib Dipatuhi
1. `DESIGN.md:109, 117, 268`: Dilarang `box-shadow`, `backdrop-filter`, `filter: blur`. Hanya boleh `transform`, `opacity`, warna/gradient datar, dan `mask-image`.
2. `src/App.css:373-386`: `.category-scroll` memakai `overflow-x: auto` dan `.fade-x` memakai `animation-timeline: scroll(self inline)` dengan `mask-image: linear-gradient(to right, #000 calc(100% - 20px), transparent)`.

### Bug CSS Kritis jika Memaksakan Concave Fillet di Dalam `.category-scroll`
- Menurut spesifikasi CSS Overflow, menetapkan `overflow-x: auto` otomatis mengubah `overflow-y: visible` menjadi `overflow-y: auto`/`clip`. Akibatnya, pseudo-element `::before`/`::after` (*concave fillet* melengkung keluar di dasar tab aktif) dan ekstensi bawah tab akan **terpotong** di batas bawah `.category-scroll` (dan tertutup scrollbar tipis 3px di `App.css:349-351`).
- Jika tab aktif berada di dekat tepi kanan scroll, `.fade-x` (`mask-image` horizontal) akan **ikut memudarkan sebagian tab aktif dan fillet-nya**, membuat sambungan ke panel di bawahnya tampak retak.
- Saat user men-scroll baris kategori secara horizontal, tab aktif ikut bergeser sementara area kartu di bawahnya diam: sambungan tab bisa terpotong sebagian di tepi kiri/kanan viewport scroll.

### Perilaku Saat Scroll Feed & Tema Terang/Gelap
- **Saat scroll feed:** Lapisan fade **harus statis menempel di atas feed** (bukan ikut scroll ke atas bersama kartu), jika tidak, metafora tab map langsung putus saat user scroll 10px. Agar kartu yang lewat di bawah lapisan fade tidak terpotong tajam, beri `mask-image: linear-gradient(to bottom, transparent 0, #000 10px, #000 100%)` tipis pada `.bento-scroll` hanya saat `scrollTop > 0` (atau padding atas `8px` di dalam feed).
- **Tema Terang & Gelap (masalah kartu borderless):** Jangan pernah membuat fade dari `100%` warna kartu ke `--canvas`, karena kartu baris pertama (yang berwarna sama dengan tab aktif dan tanpa border) akan kehilangan batas atasnya. Lapisan fade di bawah tab harus berupa **tint 14-18%** (`color-mix(in srgb, var(--active-tab-bg) 16%, transparent)` -> `transparent`), sementara sambungan di kepala tab berupa bilah tipis `2-3px` berwarna solid `--active-tab-bg` agar batas antara tab dan kartu pertama tetap tegas di kedua tema.
- **Biaya GPU:** `linear-gradient` dan `radial-gradient` statis di-raster sekali di CPU/tile cache (biaya GPU nyaris nol, jauh di bawah `backdrop-filter`/`box-shadow`). `mask-image` pada kontainer scroll menambah 1 compositing layer ringan di WebView2 (sudah dipakai saat ini oleh `.fade-x` di `App.css:383-386`).

### 1 Teknik yang Direkomendasikan (Jika Tetap Ingin "Tab Sambung + Fade")
**Flat-Base Connected Tab + Top Tint Scrim (Tanpa Concave Fillet):**
1. Hapus `border-b` (`ProjectList.tsx:2771`) dan `pb-1.5` pada `<nav>`; beri `pb-0` dan pindahkan scrollbar `.category-scroll` ke *hidden* (`scrollbar-width: none`, andalkan `onWheel` + indikator `.fade-x`) agar tidak ada celah 3px di bawah tab aktif.
2. Tab aktif memakai `rounded-t-xl rounded-b-none` (`border-radius: 12px 12px 0 0`) dengan latar `{card.<warna>}` (atau `{surface-strong}` untuk `Semua`/`Completed`), duduk rata di tepi bawah baris tab.
3. Tepat di bawah baris tab, bungkus area feed dengan kontainer `relative` yang memiliki lapisan latar atas `pointer-events-none h-7` berisi `border-top: 2px solid var(--active-tab-bg)` + `background: linear-gradient(to bottom, color-mix(in srgb, var(--active-tab-bg) 16%, transparent) 0%, transparent 100%)`.
4. **Mengapa ini menang:** Nol `box-shadow`, nol `blur`, nol kliping `overflow-y` karena tidak ada *concave fillet* yang menonjol keluar, aman terhadap `.fade-x`, dan kartu borderless baris pertama tetap punya pemisah kontras di kedua tema.

### 1 Alternatif Lebih Murah (Nol Layer Mask/Gradient Tambahan)
**Pill Chip `DESIGN.md` + Garis Aksen Tipis:**
Pertahankan bentuk pil (`rounded-full`) sesuai `DESIGN.md:156` untuk semua chip (aktif = `{card.<warna>}` penuh + teks `{ink}` + penanda underline/pill; non-aktif = `{surface-strong}` + titik warna 8px + teks `{muted}`), tanpa jembatan warna ke feed. Biaya GPU paling rendah, nol risiko kliping `overflow-x`, nol konflik dengan banner `Mode Atur`/`Completed`, dan 100% sesuai `DESIGN.md`.

---

## D. Perbandingan 3 Varian, Sketsa ASCII `368px` & Rekomendasi Tegas

### Sketsa ASCII (Lebar Panel `368px`, Contoh Nyata: `Semua`, `RS TUV`, `General`, `Waduk Sari`)

#### V1: Usulan User Apa Adanya (Singkatan 2 Huruf + Tab Sambung Fade + Fokus di Atas)
```text
+--------------------------------------------+  <- 368px ({canvas})
| [●] Kam 17 Des  ✓ 3        [↻] [📌] [✕]   |  <- Header
+--------------------------------------------+
| ★ FOKUS HARI INI                       2/3 |  <- Strip Fokus di atas (global)
|   ○ • Revisi denah lantai 2             ★  |
|   ○ • Cek BOM struktur baja             ★  |
+--------------------------------------------+
| [Semua] / RT \  [GE]  [WS]          [+][✓] |  <- "RT" aktif, menyambung ke bawah
|========/======\============================|  <- Garis + fade warna RT (16%->0%)
| +------------------+  +------------------+ |     (GE & WS: recall! rentan tabrakan)
| | ○  Cek MEP Lt.3  |  | ○  Kirim RAB     | |
| +------------------+  +------------------+ |
```

#### V2: Hybrid Dinamis (Aktif Penuh, Non-Aktif Titik Warna + Singkatan + Fokus di Atas)
```text
+--------------------------------------------+  <- 368px ({canvas})
| [●] Kam 17 Des  ✓ 3        [↻] [📌] [✕]   |  <- Header
+--------------------------------------------+
| ★ FOKUS HARI INI                       2/3 |  <- Strip Fokus di atas (global)
|   ○ • Revisi denah lantai 2             ★  |
+--------------------------------------------+
| [Semua] [ RS TUV ] [• Ge] [• Wa]    [+][✓] |  <- Tab aktif melebar penuh;
|========[==========]========================|     non-aktif: dot warna + 2 huruf.
| +------------------+  +------------------+ |     Minus: tombol kanan geser tiap klik!
| | ○  Cek MEP Lt.3  |  | ○  Kirim RAB     | |
| +------------------+  +------------------+ |
```

#### V3 (DIREKOMENDASIKAN): Chip Nama Penuh Adaptif (`DESIGN.md`) + Fokus di Atas
```text
+--------------------------------------------+  <- 368px ({canvas})
| [●] Kam 17 Des  ✓ 3        [↻] [📌] [✕]   |  <- Header
+--------------------------------------------+
| ★ FOKUS HARI INI                       2/3 |  <- Strip Fokus di atas (global)
|   ○ • Revisi denah lantai 2             ★  |
+--------------------------------------------+
| (Semua) (RS TUV) (• General) (• Wad..[+][✓]|  <- Aktif={card}, non-aktif={surface-strong}
|         (aktif)   scroll wheel ->          |     + dot warna 8px; semua nama utuh!
+--------------------------------------------+  <- (Opsional: tint 12% warna aktif)
| +------------------+  +------------------+ |
| | ○  Cek MEP Lt.3  |  | ○  Kirim RAB     | |
| +------------------+  +------------------+ |
```

### Tabel Skor Objektif (Skala 1-5, 5 = Terbaik)

| Kriteria | V1 (Usulan User) | V2 (Hybrid Dinamis) | V3 (Chip Penuh + Fokus Atas) | Catatan Penilaian |
| :--- | :---: | :---: | :---: | :--- |
| **Recognition (langsung kenali tanpa hafal)** | 1 | 3 | **5** | V1 memaksa recall 2 huruf; V2 masih recall untuk tab non-aktif. |
| **Ketahanan tabrakan & edge case nama** | 1 | 3 | **5** | V1 gagal di kata tunggal, angka, emoji, inisial kembar. |
| **Kepadatan tanpa scroll (`348px`)** | **5** | 4 | 3 | V1 muat 6 tab; V2 muat 4; V3 muat 3 penuh + scroll wheel cepat. |
| **Stabilitas posisi & kecepatan klik (Fitts)** | 3 | 2 | **4** | V2 memicu *layout shift* tiap pindah tab (merusak *muscle memory*). |
| **Target drag-drop kartu ke kategori** | 2 | 3 | **5** | V3 memberi drop target lebar `68-90px` dengan nama utuh. |
| **Kaitan warna kategori <-> kartu** | 2 | 4 | **5** | V3/V2 menjaga titik warna kategori pada tab non-aktif netral. |
| **Aksesibilitas (a11y, keyboard, non-warna)** | 2 | 3 | **5** | V3 tidak bergantung tooltip untuk membaca label tab. |
| **Kesederhanaan teknis & bebas bug CSS (`ponytail`)** | 2 | 2 | **5** | V3 nol algoritma singkatan, nol konflik `overflow-x` / `.fade-x`. |
| **Kesesuaian `DESIGN.md` & biaya GPU CAD/3D** | 3 | 3 | **5** | V3 100% selaras `DESIGN.md:152-162` dan nol layer ekstra. |
| **TOTAL (Maks 45)** | **21** | **27** | **42** | **V3 unggul jauh (+15 dari V2, +21 dari V1).** |

### Rekomendasi Tegas
**Gunakan V3.** Sidebar tugas di sebelah CAD/3D menuntut *zero-friction glanceability* (baca sekali lirik langsung paham). Mengorbankan kejelasan nama kategori demi menghemat 1 gerakan *mouse wheel* (padahal `onWheel` horizontal sudah ada di `ProjectList.tsx:2756-2762` dan pintasan `1-9` sudah ada di `App.tsx:3285-3291`) adalah pertukaran yang merugikan.
- **Tambahan opsional yang aman di atas V3:** Jika user tetap menyukai rasa "tab map menyambung" dari butir #2, gunakan teknik **Flat-Base Connected Tab + Top Tint Scrim 14%** (Bagian C) **di atas V3** sehingga nama tetap penuh tetapi tab aktif menyatu secara visual ke area kartu.

### Jika User Tetap Memilih Singkatan (Aturan Perbaikan untuk V2)
Apabila user bersikeras memakai mode ringkas agar 4-5 kategori muat tanpa scroll, **jangan** pakai aturan "inisial 2 kata" mentah. Gunakan aturan deterministik ini:
1. **Normalisasi:** Ambil segmen huruf/angka (`/\p{L}|\p{N}/u`), abaikan simbol/emoji di awal; jika hasil kosong, fallback ke 2 grafem pertama.
2. **Aturan dasar:**
   - 1 kata -> **2-3 huruf awal Title Case** (`General` -> `Gen`, `CAD` -> `CAD`) bukan 1 huruf.
   - 2+ kata -> **inisial 2 kata awal huruf kapital** (`RS TUV` -> `RT`, `Waduk Sari` -> `WS`).
3. **Penanganan tabrakan otomatis:** Jika 2 proyek menghasilkan kode sama (`RS TUV` & `Rapat Tim` -> `RT`), otomatis naikkan keduanya ke format `Kata1[0..1]+Kata2[0]` (`RsT` vs `RaT`) atau tambahkan angka urutan (`RT1`, `RT2`).
4. **Penanda wajib:** Setiap tab non-aktif wajib punya **titik warna kategori 8px**, `aria-label={project.title}`, dan `title={project.title}`; tab aktif **selalu melebar ke nama penuh** (V2) agar user selalu mendapat konfirmasi konteks.

---

## E. Analisis Khusus: Strip "Fokus Hari Ini" di Atas Baris Kategori

| Aspek | Kondisi Sekarang (Di Bawah Kategori, `ProjectList.tsx:2900-2973`) | Usulan (Di Atas Kategori) |
| :--- | :--- | :--- |
| **Hirarki informasi** | **Keliru:** Terlihat seperti isi dari tab aktif, padahal datanya lintas semua kategori (`L1150-1165`). Ikut tampil di tab `Completed` dan mendorong info bar `Completed` ke bawah. | **Benar:** Posisi global di atas filter tab. Konsisten di semua tab (`Semua`, proyek spesifik, `Completed`). |
| **Ruang vertikal** | Memakan tinggi yang persis sama (~28px header + ~26px per item, maks ~110px untuk 3 item). | Tinggi total identik (0px tambahan); justru memisahkan zona prioritas harian dari zona jelajah proyek. |
| **Saat 0 item (kosong)** | Tidak dirender (`starredTasks.length > 0` di `L2900`), nol ruang terbuang. | **Pertahankan tidak dirender saat 0 item.** Jangan tampilkan box kosong `"Belum ada fokus"` karena memboroskan 36-48px ruang vertikal berharga. |
| **Stabilitas posisi tab kategori** | Tab kategori selalu tepat di bawah Header (posisi Y tetap). | **Satu-satunya kekurangan:** Saat jumlah item Fokus berubah (0 -> 1 -> 3), baris kategori turun 56-110px. Dampak kecil karena perubahan bintang jarang terjadi dan user melihat langsung pergeserannya saat membintangi. |
| **Interaksi dengan `Completed` & `Atur Layout`** | Strip Fokus memisahkan tab `Completed`/kategori dari banner `Mode Atur` dan feed-nya. | Baris kategori menempel langsung di atas banner `Mode Atur` / `Completed` / Feed. Jauh lebih bersih dan memungkinkan efek tab-ke-feed jika diinginkan. |

**Rekomendasi:** **Ya, pindahkan strip "Fokus hari ini" ke atas baris kategori.** Opsional di sesi terpisah: sembunyikan strip Fokus saat `activeCategory === "completed"` atau `isArranging` jika ingin ruang penuh saat membersihkan arsip/mengatur layout, atau biarkan tampil karena sifatnya global (lebih sederhana / `ponytail`).

---

## F. Rencana Eksekusi Singkat (Varian Rekomendasi: V3)

Mengikuti `AGENTS.md` (1 sub-fitur per sesi, blast radius minimal):

| Sub-Fase | Ruang Lingkup | File Disentuh | Risiko Utama |
| :--- | :--- | :--- | :--- |
| **Sesi 1: Hirarki Fokus & Perbaikan Baris Kategori (V3)** | Pindahkan blok `starredTasks` (`ProjectList.tsx:2900-2973`) ke atas `<nav>` kategori; ubah batas scroll kategori dari `projects.length > 3` (`L2749`) menjadi selalu adaptif (`shrink-0 px-3`, tanpa `flex-1` yang memotong teks); terapkan kontras aktif (`{card.<warna>}`) vs non-aktif (`surface-strong` + titik warna 8px) dan target klik `>= 32px` untuk `+` & `Completed`; tampilkan judul kategori di popover klik kanan (`L4191`). | `src/components/ProjectList.tsx`, `src/App.css` | Regresi deteksi auto-scroll saat drag kartu ke kategori (`ProjectList.tsx:2324` yang saat ini dicek lewat `isScrollableCategories` -> wajib diganti cek `el.scrollWidth > el.clientWidth`). |
| **Sesi 2: Aksesibilitas Tablist & Keyboard Panah** | Ubah `<nav>` kategori menjadi `role="tablist"` + `role="tab"` + `aria-selected` + roving `tabindex` + navigasi panah Kiri/Kanan/`Home`/`End` (jaga agar tombol `+` tetap di luar `tablist` atau tidak mengganggu `aria-selected`); pastikan `set_panel_height` (`App.tsx:3060`) juga memicu ukur ulang saat `starredTaskIds.length` berubah. | `src/components/ProjectList.tsx`, `src/App.tsx` | Bentrok keydown panah saat fokus sedang di dalam input Quick-Add atau inline edit (harus dipasang hanya pada `onKeyDown` elemen `tablist`). |
| **Sesi 3 (Opsional): Sambungan Tab Datar + Tint Fade** | Hanya jika user memutuskan ingin efek tab map: terapkan teknik *Flat-Base Connected Tab + Top Tint Scrim 14%* di atas V3, uji di tema Terang & Gelap (setelah token tema `DESIGN.md` aktif). | `src/components/ProjectList.tsx`, `src/App.css` | Celah 1px pada scaling DPI Windows (125%/150%) antara dasar tab dan garis atas feed. |

### Kriteria Selesai yang Dapat Diuji (Untuk Sesi Eksekusi Nanti)
- `npx tsc --noEmit` lulus nol error.
- `npm test` lulus (termasuk unit test frontend helpers).
- `npm run build` lulus tanpa warning/error baru.
- QA manual di panel `368px`: (1) 2, 3, 4, dan 8 kategori tidak ada teks terpotong; (2) `onWheel` + auto-scroll drag kartu ke kategori bekerja walau `projects.length <= 3`; (3) klik kanan warna/hapus akurat; (4) strip Fokus tampil di atas kategori saat `>= 1` bintang dan hilang total saat `0`; (5) panah Kiri/Kanan memindahkan fokus tab dan `focus-visible` terlihat; (6) tinggi adaptif F8 tepat saat panel dibuka/ganti tab/tambah bintang.

### Pertanyaan Terbuka (Maksimal 4)
1. **Terima V3 (nama penuh adaptif) atau tetap ingin V2 (aktif penuh, non-aktif singkatan)?**
   - *Rekomendasi:* V3 (nol beban hafal, nol tabrakan inisial, target drag-drop lebar).
2. **Apakah efek "tab aktif sambung + fade" (Bagian C) tetap ingin diterapkan di atas V3, atau cukup pil `DESIGN.md:156`?**
   - *Rekomendasi:* Cukup pil `DESIGN.md` dulu pada Sesi 1 (lebih bersih dan selaras token), lalu evaluasi apakah efek sambung-fade masih dibutuhkan di Sesi 3.
3. **Apakah strip "Fokus hari ini" di atas kategori tetap tampil saat membuka tab `Completed` dan `Mode Atur`?**
   - *Rekomendasi:* Tetap tampil saat `Completed` (karena global) tetapi sembunyikan sementara saat `Mode Atur` agar ruang atur grid Bento lebih lega.
4. **Apakah tombol `+` dan `Completed` langsung dinaikkan ke target `32px` sekarang atau menunggu migrasi token `DESIGN.md`?**
   - *Rekomendasi:* Langsung `32px` di Sesi 1 (perubahan 2 kelas Tailwind, langsung memenuhi target klik `DESIGN.md:136`).

---

Pemindahan strip "Fokus hari ini" ke atas baris kategori dan perbaikan baris kategori V3 (scroll adaptif + kontras aktif/non-aktif + titik warna) sudah siap dieksekusi di Sesi 1. Pilihan final antara V3 vs V2 serta keputusan apakah efek "tab sambung + fade" tetap dipasang atau cukup pil `DESIGN.md` masih membutuhkan keputusan user dari 4 pertanyaan terbuka di atas. Risiko terbesar adalah regresi auto-scroll drag kartu ke kategori (`isScrollableCategories` di `ProjectList.tsx:2324, 2749`) dan kliping CSS `overflow-x-auto` / `.fade-x` apabila efek sambung-fade dipaksakan memakai *concave fillet*.
