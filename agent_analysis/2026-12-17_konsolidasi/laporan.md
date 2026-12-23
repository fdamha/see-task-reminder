# Laporan Analisa Obyektif & Konsolidasi UI/UX: See - Task Reminder

Mode: analisa read-only (tanpa shell, tanpa ubah kode, tanpa git).  
Sumber dikonsolidasi:
1. Laporan #1 (`agent_analysis/2026-12-17_audit-ui/laporan.md`, termasuk **Validasi Orkestrator** yang mengoreksi isi di atasnya).
2. Laporan #2 (`agent_analysis/2026-12-17_audit-ui-neon/laporan.md`).
3. Laporan #3 (`agent_analysis/2026-12-17_analisa-animasi-ikon/laporan.md`).
4. Laporan #4 (`agent_analysis/2026-12-17_analisa-tab-kategori/laporan.md`).
Verifikasi kode terkini (pasca commit `c76163c`): `DESIGN.md`, `AGENTS.md`, `PROGRESS.md`, `src/App.css:1-425`, `src/components/ProjectList.tsx:2730-3030`, `src/App.tsx:340-430`, `src/lib/tauriApi.ts:550-630`.  
Tidak diperiksa langsung di sesi ini: `src-tauri/src/*`, `src/components/StatusBar.tsx`, `src/components/QuickAdd.tsx`, `src/components/CommandPalette.tsx`, `tests/frontend-helpers.test.ts` (klaim terkait file tersebut dikutip dari 4 laporan dan Validasi Orkestrator).

---

## Ringkasan Eksekutif & Kesimpulan

1. **Verdict Keputusan (c) Tab Sambung + Zona Tint-Fade: LAYAK DENGAN PERUBAHAN.**
   - **Syarat wajib:** (1) gunakan dasar tab **datar** (`rounded-t-xl rounded-b-none`) tanpa *concave fillet* agar tidak terpotong `overflow-x-auto` dan `.fade-x` (`src/App.css:383-386`, `src/components/ProjectList.tsx:2775`); (2) jaga alpha zona tint-fade di **12%-16%** (jangan 24%: pada tema Gelap `#0f1a1a`, alpha 24% membuat teks `muted` `#a8b0ae` **GAGAL WCAG AA** di 4,34:1 untuk Amber dan 4,37:1 untuk Blue); (3) tambahkan **garis jangkar solid 2px** di tepi atas zona fade + padding atas `8px` agar kartu borderless baris pertama tidak melebur pada tema Terang `#fffaf0` (kontras kartu Amber vs tint cuma 1,30:1-1,35:1); (4) tempatkan zona tint-fade sebagai elemen **statis saudara di bawah `<nav>`** yang melapisi bagian atas wadah feed.
2. **Penilaian Dampak Keputusan Final User (a) & (b):**
   - **(a) Singkatan 2 huruf (`Semua` penuh, lainnya inisial 2 kata):** *Kelebihan:* muat `Semua` + 5 kategori tanpa scroll di sisa lebar `268-276px`, posisi tab stabil. *Kekurangan serius yang harus dimitigasi:* mengubah *recognition* menjadi *recall*, tabrakan inisial (`RS TUV` vs `Rapat Tim` -> `RT`), inkonsistensi kata tunggal (`General`), target drag-drop menyusut ke ~36px, dan risiko salah hapus saat klik kanan. **Mitigasi wajib:** pakai aturan deterministik (kata tunggal = 2-3 huruf awal `Gen`/`CAD`; tabrakan = `RsT`/`RaT` atau `RT1`/`RT2`), tampilkan **titik warna kategori 8px** pada tab non-aktif netral, pasang `title` + `aria-label` nama penuh, dan tampilkan nama penuh di header popover klik kanan.
   - **(b) Strip "Fokus hari ini" pindah ke atas baris kategori:** *Kelebihan:* menyelaraskan hirarki visual dengan data global (`starredTasks` lintas proyek) dan membuat baris kategori menempel langsung ke feed sehingga tab sambung (c) secara fisik memungkinkan. *Kekurangan:* perubahan jumlah bintang (0 -> 1 -> 3) menggeser posisi Y baris kategori 56-110px, dan `set_panel_height` (`src/App.tsx:3060-3067` via Laporan #4) belum menyertakan `starredTaskIds.length` di dependency array.
3. **Prioritas Eksekusi:** Jalur Rust animasi (M1 `SetWindowPos` atomik, M2 handshake `sidebar-will-close`) dan fondasi token CSS diff-nol (13.1) **aman dijalankan paralel sekarang** tanpa menunggu review Fase 12. Seluruh perubahan `ProjectList.tsx` **wajib berurutan** setelah review Fase 12 selesai.

---

## A. Analisa Obyektif: Tab Sambung + Zona Tint-Fade (Keputusan c)

### A.1 Keterbacaan & Masalah Kartu Borderless
- **Metafora visual:** Tab aktif (`RS TUV`, kuning-krem) menyambung ke zona tint selebar penuh panel (`50-60px`) yang memudar ke kanvas adalah penanda status aktif berbasis **bentuk + area spasial** (bukan warna saja, memenuhi `DESIGN.md:282` dan `antislop-human` C-4).
- **Risiko kartu borderless menyatu:** `DESIGN.md:169, 268` menetapkan kartu tanpa border dan tanpa shadow. Pada tab kategori spesifik (`RS TUV`), kartu baris pertama memiliki hue yang sama dengan tint di belakangnya.
  - **Di tema Gelap (`#0f1a1a`):** Kartu tetap terang (`L = 0,34-0,67`) sedangkan tint 12%-16% tetap sangat gelap (`L = 0,02-0,04`), sehingga kontras tepi kartu vs tint sangat tinggi (**5,28:1 s/d 9,24:1**). Tepi kartu **aman dan tegas**.
  - **Di tema Terang (`#fffaf0`):** Kanvas dan kartu pastel sama-sama terang. Kontras kartu Amber (`#f4d18c`) terhadap tint hanya **1,35:1** (12%), **1,33:1** (16%), hingga **1,30:1** (24%). Jika alpha tint terlalu tinggi (>= 20%) atau kartu menempel di `y = 0` tanpa jarak, **tepi atas kartu borderless akan tampak melebur**. Mitigasi wajib: alpha <= 14% di tema Terang + garis jangkar `2px solid` warna tab + padding atas `8px` sebelum kartu pertama.

### A.2 Perhitungan Manual Kontras WCAG 2.x (3 Warna × 3 Alpha × 2 Kanvas)

**Rumus WCAG 2.x & Alpha Compositing sRGB:**
1. Komposisi sRGB (`alpha` `a`, warna depan `F`, latar `B`): `C_out = a * F + (1 - a) * B`, lalu normalisasi `c = C_out / 255`.
2. Linearisasi tiap kanal: jika `c <= 0.03928` maka `c_lin = c / 12.92`; selain itu `c_lin = ((c + 0.055) / 1.055)^2.4`.
3. Luminance relatif: `L = 0.2126 * R_lin + 0.7152 * G_lin + 0.0722 * B_lin`.
4. Rasio kontras: `CR = (L1 + 0.05) / (L2 + 0.05)` (`L1 >= L2`). Ambang AA teks normal: **>= 4,5:1**; batas komponen non-teks: **>= 3,0:1**.

**Luminance Warna Acuan (dihitung dari hex `DESIGN.md:13-50` & `src/lib/tauriApi.ts:575-576`):**
- Canvas Gelap `#0f1a1a` (15,26,26): `R_lin=0.00478, G_lin=0.01033, B_lin=0.01033` -> **`L = 0.00915`**
- Canvas Terang `#fffaf0` (255,250,240): `R_lin=1.00000, G_lin=0.95597, B_lin=0.87137` -> **`L = 0.95922`**
- Dark `ink` `#f5f1e8`: **`L = 0.88149`** | Dark `muted` `#a8b0ae`: **`L = 0.42431`**
- Light `ink` `#0a0a0a`: **`L = 0.00304`** | Light `muted` `#595959`: **`L = 0.09990`**
- Kartu Amber `#f4d18c` (`tauriApi.ts:575`): **`L = 0.66727`**
- Kartu Blue `#b7d4f6` (`tauriApi.ts:576`): **`L = 0.63808`**
- Kartu Pink `#ff6b9d` (`DESIGN.md:26`): **`L = 0.34210`**

**Contoh Langkah Hitung Lengkap (Amber `#f4d18c` 24% di Canvas Gelap `#0f1a1a`):**
- `R = 0.24*244 + 0.76*15 = 69.96` (`c=0.27435`, `((0.27435+0.055)/1.055)^2.4 = 0.06118`)
- `G = 0.24*209 + 0.76*26 = 69.92` (`c=0.27420`, `G_lin = 0.06110`)
- `B = 0.24*140 + 0.76*26 = 53.36` (`c=0.20925`, `B_lin = 0.03606`) -> hasil ~`#464635`
- `L_tint = 0.2126(0.06118) + 0.7152(0.06110) + 0.0722(0.03606) = 0.01301 + 0.04370 + 0.00260 = 0.05931`
- `CR(ink)` = `(0.88149 + 0.05) / (0.05931 + 0.05) = 0.93149 / 0.10931 = 8.52:1` (PASS)
- `CR(muted)` = `(0.42431 + 0.05) / (0.05931 + 0.05) = 0.47431 / 0.10931 = 4.34:1` (**FAIL AA < 4,5:1**)
- `CR(kartu Amber vs tint)` = `(0.66727 + 0.05) / (0.05931 + 0.05) = 0.71727 / 0.10931 = 6.56:1` (PASS >= 3:1)

**Tabel Lengkap Hasil Hitung Manual:**

| Tema & Canvas | Warna & Alpha | Hasil RGB (~Hex) | `L_tint` | CR `ink` (AA 4,5) | CR `muted` (AA 4,5) | CR Tepi Kartu vs Tint (3,0) |
| :--- | :--- | :--- | :---: | :---: | :---: | :---: |
| **Gelap** `#0f1a1a` | Amber `#f4d18c` 12% | `42,48,40` (`#2a3028`) | `0.0276` | **12,00** PASS | **6,11** PASS | **9,24** PASS |
| **Gelap** `#0f1a1a` | Amber `#f4d18c` 16% | `52,55,44` (`#34372c`) | `0.0366` | **10,75** PASS | **5,48** PASS | **8,28** PASS |
| **Gelap** `#0f1a1a` | Amber `#f4d18c` 24% | `70,70,53` (`#464635`) | `0.0593` | **8,52** PASS | **4,34 FAIL** | **6,56** PASS |
| **Gelap** `#0f1a1a` | Blue `#b7d4f6` 12% | `35,48,52` (`#233034`) | `0.0275` | **12,02** PASS | **6,12** PASS | **8,88** PASS |
| **Gelap** `#0f1a1a` | Blue `#b7d4f6` 16% | `42,56,61` (`#2a383d`) | `0.0363` | **10,79** PASS | **5,49** PASS | **7,97** PASS |
| **Gelap** `#0f1a1a` | Blue `#b7d4f6` 24% | `55,71,79` (`#37474f`) | `0.0584` | **8,59** PASS | **4,37 FAIL** | **6,35** PASS |
| **Gelap** `#0f1a1a` | Pink `#ff6b9d` 12% | `44,36,42` (`#2c242a`) | `0.0194` | **13,42** PASS | **6,83** PASS | **5,65** PASS |
| **Gelap** `#0f1a1a` | Pink `#ff6b9d` 16% | `53,39,47` (`#35272f`) | `0.0242` | **12,55** PASS | **6,39** PASS | **5,28** PASS |
| **Gelap** `#0f1a1a` | Pink `#ff6b9d` 24% | `73,45,57` (`#492d39`) | `0.0361` | **10,82** PASS | **5,51** PASS | **4,55** PASS |
| **Terang** `#fffaf0` | Amber `#f4d18c` 12% | `254,245,228` (`#fef5e4`) | `0.9197` | **18,28** PASS | **6,47** PASS | **1,35** (rendah) |
| **Terang** `#fffaf0` | Amber `#f4d18c` 16% | `253,243,224` (`#fdf3e0`) | `0.9068` | **18,04** PASS | **6,38** PASS | **1,33** (rendah) |
| **Terang** `#fffaf0` | Amber `#f4d18c` 24% | `252,240,216` (`#fcf0d8`) | `0.8813` | **17,56** PASS | **6,21** PASS | **1,30** (rendah) |
| **Terang** `#fffaf0` | Blue `#b7d4f6` 12% | `246,245,241` (`#f6f5f1`) | `0.9156` | **18,21** PASS | **6,44** PASS | **1,40** (rendah) |
| **Terang** `#fffaf0` | Blue `#b7d4f6` 16% | `243,244,241` (`#f3f4f1`) | `0.9014` | **17,94** PASS | **6,35** PASS | **1,38** (rendah) |
| **Terang** `#fffaf0` | Blue `#b7d4f6` 24% | `238,241,241` (`#eef1f1`) | `0.8735` | **17,41** PASS | **6,16** PASS | **1,34** (rendah) |
| **Terang** `#fffaf0` | Pink `#ff6b9d` 12% | `255,233,230` (`#ffe9e6`) | `0.8516` | **17,00** PASS | **6,01** PASS | **2,30** (rendah) |
| **Terang** `#fffaf0` | Pink `#ff6b9d` 16% | `255,227,227` (`#ffe3e3`) | `0.8180` | **16,37** PASS | **5,79** PASS | **2,21** (rendah) |
| **Terang** `#fffaf0` | Pink `#ff6b9d` 24% | `255,216,220` (`#ffd8dc`) | `0.7538` | **15,16** PASS | **5,36** PASS | **2,05** (rendah) |

**Kesimpulan angka WCAG:** Batas aman universal adalah **alpha 16% di Gelap** (`muted` >= 5,48:1) dan **alpha 12%-14% di Terang** (teks aman >= 6:1 sambil mencegah kartu borderless melebur). Alpha 24% ditolak untuk Gelap (gagal AA pada `muted` yang dipakai di empty state/banner).

### A.3 Perilaku Scroll, Tab Netral, Banner, F8, GPU & Clipping
- **Perilaku saat feed di-scroll:** Zona tint-fade (`52-56px`) harus **statis di lapisan latar belakang (`position: absolute; inset: 0 0 auto 0; z-index: 0`)** pada kontainer pembungkus feed, sementara `.bento-scroll` (`z-index: 1`) menggulir kartu di atasnya. Jika zona tint ikut scroll ke atas, sambungan dengan tab aktif langsung terputus begitu user scroll 10px.
- **Tab `Semua` & `Completed` (warna netral):** Pakai `--surface-strong` (atau `ALL_CATEGORY_FILL` / `COMPLETED_CATEGORY_FILL` sebelum Fase 13) sebagai `--active-tab-bg`. Karena `Semua` dan `Completed` menampilkan kartu aneka warna, tint netral menjaga agar tab tetap terasa menyambung tanpa memihak satu warna kategori.
- **Banner `Mode Atur` (`ProjectList.tsx:2990-3016`) & info bar `Completed` (`ProjectList.tsx:2975-2988`):** Wajib dipindahkan **ke dalam** kontainer pembungkus feed (di atas `.bento-scroll`, `z-index: 1`) agar duduk *di atas* zona tint-fade, bukan memotong sambungan antara `<nav>` dan feed. Karena banner sudah punya latar solid (`--surface-strong` / `#202226`), keterbacaan teks banner tidak terpengaruh tint di belakangnya.
- **Tinggi panel adaptif F8 (`App.tsx:3034-3067` via Laporan #4):** Karena zona tint-fade memakai `position: absolute` (tidak memakan tinggi layout) dan hanya menambah padding atas `pt-2` (8px) di pembungkus feed, rumus `overhead = mainEl.clientHeight - scrollEl.clientHeight` tetap akurat tanpa ubah logika Rust.
- **Biaya GPU:** Murni 1 `linear-gradient` statis + `border-top: 2px solid` (di-raster sekali saat ganti tab). Nol `box-shadow`, nol `backdrop-filter`, nol `filter: blur`, nol animasi kontinu -> ramah GPU di sebelah CAD/3D.
- **Sudut penyambung (Datar vs Concave Fillet) & Clipping `overflow-x-auto`:**
  - `.category-scroll` (`src/components/ProjectList.tsx:2775`) memakai `overflow-x-auto` + `.fade-x` (`src/App.css:383-386`). Dalam CSS, `overflow-x: auto` memaksa `overflow-y` menjadi `auto/clip`, sehingga *concave fillet* `::before`/`::after` yang menonjol ke luar/bawah tab aktif **pasti terpotong** dan bisa pudar oleh `.fade-x` di tepi kanan.
  - **Solusi struktur DOM aman:** Gunakan tab **dasar datar** (`rounded-t-xl rounded-b-none`, duduk tepat di batas bawah `<nav>` dengan `pb-0` dan sembunyikan scrollbar 3px `.category-scroll` via `scrollbar-width: none` agar tidak ada celah 3px), lalu letakkan zona tint-fade sebagai **elemen saudara di dalam wrapper feed di bawah `<nav>`**. Tidak ada elemen yang menonjol keluar dari scroller sehingga 100% bebas clipping.

### A.4 Cara Teknis Paling Sederhana (1 Teknik Utama + 1 Alternatif Murah)

**Teknik Utama (Direkomendasikan): Flat-Base Connected Tab + Static Top Tint-Fade Scrim**
```css
/* src/App.css (contoh konsep, bukan edit kode) */
.category-scroll-connected {
  scrollbar-width: none; /* hapus celah 3px di bawah tab aktif */
}
.category-scroll-connected::-webkit-scrollbar {
  display: none;
}
.feed-tint-backdrop {
  position: absolute;
  inset: 0 0 auto 0;
  height: 56px;
  pointer-events: none;
  border-top: 2px solid var(--active-tab-bg);
  background: linear-gradient(
    to bottom,
    color-mix(in srgb, var(--active-tab-bg) var(--tab-tint-alpha, 16%), transparent) 0%,
    transparent 100%
  );
}
:root[data-theme="light"] { --tab-tint-alpha: 13%; }
:root[data-theme="dark"]  { --tab-tint-alpha: 16%; }
```
```tsx
{/* Struktur DOM aman di ProjectList.tsx (contoh konsep) */}
{/* 1. Strip Fokus di ATAS nav */}
{starredTasks.length > 0 && <section aria-label="Fokus hari ini">...</section>}

{/* 2. Baris kategori: pb-0 agar dasar tab aktif menempel ke feed-wrapper */}
<nav aria-label="Kategori proyek" className="mt-1.5 flex shrink-0 items-end gap-1.5 pb-0">
  <div ref={categoryScrollRef} className="category-scroll-connected fade-x flex min-w-0 flex-1 items-end gap-1.5 overflow-x-auto pr-5">
    {/* Tab aktif: rounded-t-xl rounded-b-none, latar = activeTabHex */}
    {/* Tab non-aktif: rounded-xl mb-1, latar = surface-strong + dot warna 8px */}
  </div>
  {/* Tombol [+] (mb-1) dan [Completed] (rounded-t-xl rounded-b-none saat aktif) */}
</nav>

{/* 3. Elemen saudara pembungkus feed: zona tint statis + banner + scroller */}
<div
  className="relative flex min-h-0 flex-1 flex-col pt-2"
  style={{ "--active-tab-bg": activeTabHex } as React.CSSProperties}
>
  <div aria-hidden="true" className="feed-tint-backdrop" />
  {/* Banner Completed / Mode Atur di sini (relative z-10) agar tidak memutus sambungan */}
  <div ref={bentoScrollRef} className="bento-scroll relative z-10 min-h-0 flex-1 overflow-y-auto ...">
    {/* Kartu tugas */}
  </div>
</div>
```

**Alternatif Lebih Murah (Nol `color-mix`, Nol Layer Latar Tambahan):**  
Gunakan gaya referensi **"text rectangle + underline"** yang juga disukai user: semua tab tetap pil (`rounded-xl`), hanya tab aktif diberi warna kategori + `2px` bilah sambung datar di bawah `<nav>` (`border-top: 2px solid var(--active-tab-bg)`) tanpa gradien 56px. Nol risiko kontras teks di atas tint, nol isu tepi kartu borderless di tema Terang, dan 100% bebas celah DPI 125%/150%.

### A.5 Verdict & Kekurangan yang Harus Diterima User
**Verdict: LAYAK DENGAN PERUBAHAN** (pakai Teknik Utama di atas: datar tanpa fillet, alpha 13% Terang / 16% Gelap, garis jangkar 2px, banner di dalam wrapper feed).  
**Kekurangan nyata yang tersisa:**
1. **Celah subpixel 1px pada scaling DPI Windows 125%/150%:** Antara dasar `<nav>` dan `border-top` wrapper feed kadang muncul garis rambut 1px (mitigasi: `margin-top: -1px` pada wrapper feed).
2. **Saat tab aktif di-scroll keluar layar** (ketika kategori > 6), zona tint tetap berwarna kategori aktif meski tabnya tak terlihat di viewport.
3. **Di tema Terang, zona tint 13% sangat halus** (nyaris krem hangat untuk Amber); menaikkannya ke 24% akan mengaburkan tepi atas kartu borderless.

---

## B. Konsolidasi Temuan & Keputusan (4 Laporan)

### B.1 Tabel Master Temuan & Keputusan

| ID | Topik | Sumber | Status | Sub-Fase |
| :--- | :--- | :--- | :--- | :--- |
| **T01** | Fade teks & scroll horizontal (`.fade-text`, `.fade-x`), ring chip, chip `min-w-max flex-1` | Prompt / `App.css:362-394`, `ProjectList.tsx:2775-2821` | **Sudah dikerjakan di commit (`c76163c`)** | - |
| **T02** | Tab kategori singkatan 2 huruf (`Semua` penuh; lain inisial 2 kata + aturan tabrakan/kata tunggal) | Lap #4 + Keputusan User (a) | **Disetujui user** (dengan mitigasi wajib) | **K1** |
| **T03** | Pindah strip `"Fokus hari ini"` ke atas baris kategori | Lap #4 + Keputusan User (b) | **Disetujui user** | **K1** |
| **T04** | Tab aktif sambung datar + zona tint-fade 56px (`13%` Terang / `16%` Gelap) | Lap #4 + Keputusan User (c) | **Disetujui user** (layak dgn perubahan) | **K1** |
| **T05** | Bug `isScrollableCategories` (`projects.length > 3`) untuk wheel & drag auto-scroll | Lap #2, #4 (`ProjectList.tsx:2749`) | **Usulan (bug nyata)** | **K1** |
| **T06** | Aksesibilitas `role="tablist"`/`tab`, `aria-selected`, roving `tabindex`, panah Kiri/Kanan + `starredTaskIds.length` di F8 | Lap #4 | **Usulan** | **K2** |
| **T07** | Rust `SetWindowPos` atomik + cegah double-resize F8 (cache tinggi per tab + ambang 8px) | Lap #3 | **Usulan (dampak tinggi)** | **M1** |
| **T08** | Animasi tutup saat blur/klik-luar/hotkey (`sidebar-will-close` + fallback 260ms + debounce tray 320ms) | Lap #3 | **Usulan (dampak tinggi)** | **M2** |
| **T09** | Koreografi motion (`<= 210ms`, hapus `scale` morph/kartu, stagger maks 5 kartu, `--ease-exit` 160ms, `onAnimationEnd`, hapus `box-shadow`/`background-position` animasi, `popoverIn` ke semua popover) | Lap #2, #3 (`App.css:40-175`) | **Usulan** | **M3** |
| **T10** | Sapu teks terpotong nyata: toast tanpa `max-w` (`App.tsx:3752`), banner konfirmasi restart, Quick Capture baris atas, hasil `Ctrl+K` tanpa `max-w` | Lap #2 | **Usulan (bug nyata)** | **M4 / 13.3e** |
| **T11** | Header `StatusBar` icon-first: ubah `grid-cols-12` ke `flex`, ringkas status sync & `✓ N` ke ikon+angka, tombol `28-32px` | Lap #1 (Val), #2, #3 | **Usulan (konflik tombol kanan -> Q5)** | **M4 / 13.3a** |
| **T12** | Pilihan ukuran kartu (`1×1`-`2×2`) berbentuk glyph mini-grid SVG `CardSizeGlyph` (`32px` hit-area) | Lap #3 | **Usulan** | **M5** |
| **T13** | Ikon mikro kartu & Quick-Add (`+ Tanggal` -> ikon, `Auto-hapus`/`Gagal sinkron` ringkas, ganti `+`/`<`/`>`/`×` ASCII ke SVG, hapus hint duplikat Quick-Add, sembunyikan `projectLabel` di tab spesifik) | Lap #2, #3 | **Usulan** | **M5** |
| **T14** | Perbaikan overlay kartu `1×1` (maks 2 tombol `★` + `⋯` agar tidak tutupi judul) + indikator chevron expand | Lap #2 | **Usulan** | **M5 / 13.3c** |
| **T15** | Quick-Add mode berlabel (`To-Do`/`Catatan`) + tombol bantu `#`/`★` + aksi langsung di Empty/Error state | Lap #2 | **Usulan** | **13.3d / 13.3c** |
| **T16** | Fondasi token CSS (`DESIGN.md`, 66 hex -> CSS vars), font lokal Poppins+Inter `.woff2` (80-120 KB), zero-visual-diff | Lap #1 (Val), #2 | **Usulan (fondasi Fase 13)** | **13.1** |
| **T17** | Persistensi `ThemeMode` (`system`/`light`/`dark`) di `cache.json`, live `matchMedia`, anti-flash boot hint | Lap #1, #2 | **Usulan** | **13.2** |
| **T18** | Lokasi kontrol tema (`Ctrl+K` + System Tray vs Header) | Lap #1, #2 | **Usulan (butuh keputusan user -> Q6)** | **13.2** |
| **T19** | Pemetaan 6 ID kategori lama (`storage.rs:771`) ke 8 warna `DESIGN.md` + nasib kartu `teal` gelap | Lap #1 (Val), #2 | **Usulan (pemblokir 13.3b/c -> Q1)** | **13.3b / 13.3c** |
| **T20** | Dark `primary` `#6161ff` (4,504:1 nol margin) -> ganti `#5244e5` (6,33:1) | Lap #1 (Val), #2 | **Usulan (butuh keputusan user -> Q2)** | **13.1 / 13.3a** |
| **T21** | Quick Capture `88px` (`window_ctrl.rs:29`) vs input `40px` (`DESIGN.md:203`) | Lap #1 (Val), #2 | **Usulan (butuh keputusan user -> Q4)** | **13.3d** |
| **T22** | Notch `#0a0a0a` serentak di 3 titik (`App.tsx:3492,3497,3544`) + urgensi non-warna | Lap #1 (Val), #2 | **Usulan (wajib saat migrasi)** | **13.3e** |
| **T23** | Test kontras `PROJECT_CARD_SHADES` terikat `#1e1f22` (`tests/frontend-helpers.test.ts:940`) | Lap #1 (Val), #2 | **Usulan (pemblokir 13.3c)** | **13.3c** |
| **T24** | Rekomendasi "turunkan saturasi 15%" tanpa data ukur & angka hardcoded salah ("±50+"/"7 radius") | Lap #1 | **Ditolak/Dikoreksi (Validasi Orkestrator)** | Ditunda ke QA visual |
| **T25** | Rekomendasi paksa `gap: 6px / padding: 10px` | Lap #1 | **Ditolak/Dikoreksi -> jadi pertanyaan terbuka (Q3)** | QA visual 13.3c |
| **T26** | Penyeragaman gaya ikon (`lucide-react` vs inline SVG stroke vs inline SVG solid) | Lap #2, #3 | **Konflik antar-laporan (butuh keputusan user -> Q7)** | **M4 / M5** |

### B.2 Resolusi Konflik Antar-Laporan

| Konflik | Posisi Laporan | Resolusi Tegas / Status |
| :--- | :--- | :--- |
| **1. Spacing `6px/10px` vs `8px/12px`** | Lap #1 minta `6px/10px`; Validasi Orkestrator & Lap #2 pegang `DESIGN.md` (`8px/12px`) lalu uji F8 | **Butuh keputusan user (Q3).** Rekomendasi: pakai token `DESIGN.md` (`8px/12px`) dulu, lalu QA visual F8 (ubah balik cuma 2 baris token). |
| **2. Kartu `teal` gelap vs pastel terang** | `DESIGN.md` pakai `teal` gelap (`#1a3a3a`/`#2f5c5c`, teks putih); Lap #1 & #2 & Validasi (subtask wrapper ~1,6:1 tak terlihat) minta pastel terang | **Butuh keputusan user (Q1).** Rekomendasi tegas: jadikan `teal` pastel terang (`#7ec4b6`/`#73b0a4`, teks `{ink}`) agar seragam & `subtask-row` terbaca. |
| **3. Jumlah warna kategori (6 vs 8)** | Kode punya 6 ID (`storage.rs:771`); `DESIGN.md` punya 8 warna tanpa peta ID | **Butuh keputusan user (Q1).** Rekomendasi: kunci 6 ID dulu di Fase 13 (zero-migration), perluas ke 8 ID di sesi terpisah jika perlu. |
| **4. `lucide-react` vs Inline SVG (Solid vs Stroke)** | Lap #2 minta inline SVG **stroke 1,75px**; Lap #3 minta inline SVG **solid fill** (nol dep, konsisten dgn 20+ ikon sekarang); `lucide-react` sudah dihapus di Fase 6 | **Resolusi parsial:** Tolak pemasangan ulang `lucide-react` (`ponytail` nol dep + `antislop` R-04). **Butuh keputusan user (Q7)** hanya untuk gaya inline SVG: **solid fill** (lebih cepat, selaras kode sekarang) vs **stroke 1,75px** (lebih selaras Clay/monday). |
| **5. Lokasi kontrol Tema** | Lap #1 & #2 sepakat `Ctrl+K` + System Tray; `DESIGN.md:131` sempat menyebut header | **Resolusi tegas (sepakat 2 laporan, konfirmasi di Q6):** `Ctrl+K` + System Tray saja. Header `368px` sudah penuh 3 tombol. |
| **6. Tab Kategori: V3 Nama Penuh vs Singkatan 2 Huruf + Sambung** | Lap #4 menolak singkatan (skor V3=42 vs V1=21), tapi user **memutuskan final** (a) singkatan 2 huruf + (c) tab sambung tint-fade | **Keputusan user menang.** Resolusi: terapkan (a)+(b)+(c) dengan **mitigasi wajib** (aturan tabrakan, titik warna 8px, nama penuh di popover klik kanan, dasar tab datar tanpa fillet, alpha 13%/16%). |
| **7. Komposisi 3 tombol Header kanan** | Kode/Lap #3 pertahankan `Refresh, Pin, Tutup`; Lap #2 usul `Cari (Ctrl+K), Pin, Tutup` (Refresh pindah ke klik status sync) | **Butuh keputusan user (Q5).** |
| **8. Quick Capture `88px` vs input `40px`** | Lap #1 & #2 usul input khusus `32px` (tetap `88px`) vs naikkan `window_ctrl.rs:29` ke `100px` | **Butuh keputusan user (Q4).** Rekomendasi: input `32px` di Quick Capture agar nol perubahan Rust. |

---

## C. Urutan Eksekusi Final (1 Sub-Fitur per Sesi)

**Aturan anti-konflik:**
- **Prasyarat Fase 12 (`PROGRESS.md:7`):** Review gabungan & QA manual Fase 12 harus selesai sebelum sesi mana pun menyentuh `ProjectList.tsx`.
- **Jalur Paralel Aman** (tidak menyentuh `ProjectList.tsx`, boleh jalan langsung sambil/sebelum review Fase 12): **M1**, **M2**, **13.1**, **13.2**, **M4/13.3a**.
- **Jalur Berurutan `ProjectList.tsx`** (wajib satu per satu, tidak boleh paralel): **K1 -> K2 -> M3 -> M5 -> 13.3b -> 13.3c -> 13.3d -> 13.3e -> 13.4**.
- *Catatan penggabungan `ponytail`:* Bila user setuju mengeksekusi Fase 13 segera, **13.3b** bisa langsung digabung dengan **K1** (1 kali sentuh blok `<nav>`), dan **M4** bisa digabung dengan **13.3a** (1 kali sentuh `StatusBar.tsx`).

### Jalur 1: Aman Paralel (Nol Sentuhan `ProjectList.tsx`)

| Sub-Fase | Ruang Lingkup & File Disentuh | Kriteria Selesai (Teruji) | Level Eksekutor | Dependensi |
| :--- | :--- | :--- | :---: | :--- |
| **M1** | Rust `SetWindowPos` atomik (`apply_dock_geometry`, `apply_quick_capture_geometry`) + cache tinggi terakhir per tab + ambang 8px. File: `src-tauri/src/window_ctrl.rs`, `src/lib/tauriApi.ts`, `src/App.tsx` | `cargo test`, `npm run build`, `npm test` lulus; buka/tutup 20x di sebelah CAD nol flicker posisi & nol lompatan tinggi | **Senior / Pro** (Win32 API) | Bebas (paralel dgn Fase 12) |
| **M2** | Handshake `sidebar-will-close` (`PendingClose`/`close_seq`, `confirm/cancel_animated_collapse`, fallback 260ms, tray debounce 320ms). File: `window_ctrl.rs`, `lib.rs`, `tauriApi.ts`, `App.tsx`, `tests/frontend-helpers.test.ts` | `cargo test` (termasuk unit test fallback & cancel `seq`), `npm test`, `npm run build` lulus; 12 kasus uji blur/CAD/Pin/Tray lolos | **Senior / Pro** (concurrency & Win32 focus) | Setelah **M1** (sama-sama sentuh `window_ctrl.rs`) |
| **13.1** | Fondasi token CSS `DESIGN.md` (`:root[data-theme="light"\|"dark"]`) + bundle font lokal Poppins (500,600) & Inter (400,500,600) `.woff2` subset latin. Zero-visual-diff. File: `src/App.css`, `src/assets/fonts/*`, `index.html`, `src/main.tsx` | `npm run build`, `npm test` lulus; diff visual = 0; DevTools Network = 0 request font eksternal | **Standard / Flash** | Bebas (paralel dgn M1/M2 & Fase 12); tunggu **Q2** (`dark.primary`) |
| **13.2** | Persistensi `ThemeMode` di `cache.json` (`set_theme_mode`), live `matchMedia`, anti-flash boot hint `localStorage`, kontrol di `Ctrl+K` + System Tray. File: `models.rs`, `storage.rs`, `lib.rs`, `window_ctrl.rs`, `types.ts`, `tauriApi.ts`, `App.tsx`, `tests/frontend-helpers.test.ts` | `cargo test`, `npm test`, `npm run build` lulus; cache lama tanpa `themeMode` termuat sebagai `system`; ganti tema live tanpa flash | **Medium / Pro** | Setelah **M2** & **13.1**; tunggu **Q6** |
| **M4 + 13.3a** | Migrasi `StatusBar.tsx` ke token `DESIGN.md` + header `flex` icon-first (ikon+angka sync & `✓ N`, tombol `28-32px`, banner netral `{surface-strong}`, fix banner konfirmasi restart terpotong). File: `src/components/StatusBar.tsx` | `npm run build`, `npm test` lulus; cek Terang & Gelap: semua banner & 3 tombol muat rapi di `368px` tanpa potong teks | **Standard / Medium** | Setelah **13.1** & **13.2**; tunggu **Q5**, **Q7** |

### Jalur 2: Berurutan (Menyentuh `ProjectList.tsx`, Setelah Review Fase 12 Selesai)

| Sub-Fase | Ruang Lingkup & File Disentuh | Kriteria Selesai (Teruji) | Level Eksekutor | Dependensi |
| :--- | :--- | :--- | :---: | :--- |
| **K1** | Pindah strip `"Fokus hari ini"` ke atas `<nav>`; terapkan singkatan 2 huruf deterministik + resolver tabrakan (unit test!) + titik warna 8px + judul penuh di popover klik kanan; terapkan tab sambung datar + zona tint-fade 56px (`13%`/`16%`) + banner `Mode Atur`/`Completed` di dalam wrapper feed; ganti `isScrollableCategories` ke `scrollWidth > clientWidth`. File: `src/components/ProjectList.tsx`, `src/lib/tauriApi.ts`, `src/App.css`, `tests/frontend-helpers.test.ts` | `npm test` (termasuk test singkatan & tabrakan), `npm run build` lulus; uji 2, 4, 8 kategori, drag-to-category, klik kanan hapus, banner `Completed`/`Mode Atur`, & DPI 125%/150% | **Medium / Pro** | Setelah review **Fase 12**; tunggu **Q8**, **Q9** |
| **K2** | Aksesibilitas `role="tablist"`/`tab`, `aria-selected`, roving `tabindex`, panah Kiri/Kanan/`Home`/`End` + tambah `starredTaskIds.length` ke F8 `set_panel_height`. File: `src/components/ProjectList.tsx`, `src/App.tsx` | `npm run build`, `npm test` lulus; navigasi keyboard tab tidak bentrok dengan input; F8 menyesuaikan saat bintang berubah | **Standard** | Setelah **K1** |
| **M3** | Token motion `<= 210ms`, hapus `scale` morph/kartu, stagger maks 5 kartu (`14ms`), `--ease-exit` 160ms, `onAnimationEnd`, hapus `box-shadow` di `bentoItemHighlight` & `background-position` di `notch-hover-sheen`, `popoverIn` ke 4 popover lain. File: `src/App.css`, `src/App.tsx`, `src/components/ProjectList.tsx` | `npm run build`, `npm test` lulus; `prefers-reduced-motion: reduce` = 0ms; 0 animasi non-composited di `App.css` | **Medium** | Setelah **M2** & **K2** |
| **M5** | `CardSizeGlyph` SVG (`32px` hit-area) di Mode Atur & Context Menu; sembunyikan `projectLabel` di tab spesifik; kurangi overlay hover kartu `1×1` ke `★` + `⋯`; ringkas `+ Tanggal`/`Auto-hapus`/`Gagal sinkron`; ganti `+`/`<`/`>`/`×` ASCII ke SVG; hapus hint duplikat Quick-Add. File: `src/components/ProjectList.tsx`, `src/components/QuickAdd.tsx`, `src/App.tsx` | `npm run build`, `npm test` lulus; judul kartu `1×1` tidak tertutup saat hover; semua kontrol punya `aria-label`, `title`, focus ring | **Medium** | Setelah **M3**; tunggu **Q7**, **Q10** |
| **13.3b + 13.3c** | Migrasi warna kategori, kartu Bento (Note, To-Do, Subtask, Checkbox, Badge status berikon), Empty/Error state beraksi, & update unit test kontras `PROJECT_CARD_SHADES` di `tests/frontend-helpers.test.ts:940` untuk 2 tema. File: `src/components/ProjectList.tsx`, `src/lib/tauriApi.ts`, `tests/frontend-helpers.test.ts` (+ `storage.rs` jika 8 warna) | `npm test` (kontras AA kedua tema), `npm run build`, `cargo test` lulus; QA visual Terang & Gelap (kartu `1×1`-`2×2`, swipe, drag, F8) | **Senior / Pro** | Setelah **13.2** & **M5**; tunggu **Q1**, **Q3** |
| **13.3d** | Migrasi `QuickAdd.tsx` (mode pil berlabel `To-Do`/`Catatan` + tombol `#`/`★` + `button-primary`) & Quick Capture bar (`88px` aman). File: `src/components/QuickAdd.tsx`, `src/App.tsx` | `npm run build`, `npm test` lulus; `Alt+Shift+N` Quick Capture tidak overflow vertikal & baris atas tidak terpotong | **Standard / Medium** | Setelah **13.2**; tunggu **Q4** |
| **13.3e** | Migrasi `CommandPalette.tsx` (tambah `max-w` proyek), Menu Konteks/Date Picker, Toast/Undo (`{ink}`/`{canvas}`, fix `max-w` toast non-Undo), & Notch `#0a0a0a` serentak di 3 titik (`App.tsx:3492,3497,3544`) + penanda non-warna urgensi. File: `CommandPalette.tsx`, `ProjectList.tsx`, `App.tsx` | `npm run build`, `npm test` lulus; cek notch + 2 fillet di wallpaper terang/gelap, `Ctrl+K`, dan Undo toast di 2 tema | **Medium** | Setelah **13.3c** & **13.3d** |
| **13.4** | Pembersihan hex chrome lama di TSX/CSS, QA menyeluruh 2 tema + semua state (kosong/loading/error/Focus Mode), sinkronisasi `DEVELOPMENT.md` & `PROGRESS.md`. File: `src/App.css`, `DEVELOPMENT.md`, `PROGRESS.md` | `cargo test`, `npm test`, `npm run build` lulus; nol hex chrome hardcoded tersisa | **Standard** | Setelah **13.3e** |

---

## D. Pertanyaan Terbuka untuk Sesi Grill (Maks 10, Urut Dampak)

1. **[Pemblokir 13.3b/c] Jumlah warna kategori & nasib kartu `teal` gelap:** Apakah tetap memakai **6 ID kategori** (`amber, blue, coral, plum, sage, teal`) dengan `teal` diubah jadi **pastel terang** (`#7ec4b6`/`#73b0a4`, teks `{ink}`), atau langsung memperluas ke **8 warna Clay** termasuk `teal` gelap berteks putih (membutuhkan percabangan teks & `subtask-row` baru)?  
   *Rekomendasi:* Kunci **6 ID + `teal` pastel terang** di Fase 13 (nol migrasi `storage.rs`, 1 aturan teks `{ink}`, `subtask-row` selalu terbaca).
2. **[Pemblokir 13.1] Pengganti `dark.primary` (`#6161ff`):** Kontras `#ffffff` di atas `#6161ff` tepat di 4,504:1 (nol margin, bentrok dengan `button` 13px). Setuju ganti ke **`#5244e5`** (kontras 6,33:1)?  
   *Rekomendasi:* **Ya, ganti ke `#5244e5`.**
3. **[Dampak F8 & Kepadatan 368px] Gap `8px`/padding `12px` vs `6px`/`10px`:** Apakah langsung menerapkan `gap: 8px` + `padding: 12px` sesuai `DESIGN.md` dulu lalu evaluasi di QA visual F8, atau mengunci `gap: 6px` + `padding: 10px` untuk kartu To-Do sejak awal?  
   *Rekomendasi:* Terapkan **`8px`/`12px` via token CSS** dulu lalu putuskan di QA visual 13.3c (balik ke `6px`/`10px` cuma ubah 2 variabel).
4. **[Pemblokir 13.3d] Konflik tinggi Quick Capture (`88px` vs input `40px`):** Apakah menurunkan tinggi input khusus Quick Capture ke **`32px`** (jendela tetap `88px`, nol sentuhan `window_ctrl.rs`), atau menaikkan `QUICK_CAPTURE_HEIGHT_LOGICAL` dari `88` ke `100px`?  
   *Rekomendasi:* Input **`32px`** khusus Quick Capture (tetap `88px`).
5. **[Pemblokir M4/13.3a] Komposisi 3 tombol Header kanan:** Apakah menaruh **`Cari (Ctrl+K)`, `Pin`, `Tutup`** di kanan dan memindahkan **Refresh** ke klik indikator status sync di kiri, atau mempertahankan **`Refresh, Pin, Tutup`** di kanan?  
   *Rekomendasi:* **`Cari (Ctrl+K), Pin, Tutup`** di kanan + klik status sync untuk Refresh (agar `Ctrl+K` dan `>Atur Layout` akhirnya mudah ditemukan).
6. **[Pemblokir 13.2] Lokasi kontrol Tema (Terang / Gelap / Ikuti sistem):** Cukup di **`Ctrl+K` (`>Tema`) + Submenu System Tray**, atau wajib ada tombol langsung di panel utama?  
   *Rekomendasi:* Cukup di **`Ctrl+K` + System Tray** (preferensi jarang ubah, header 368px tetap lega).
7. **[Pemblokir M4/M5] Gaya sistem ikon inline SVG (tanpa `lucide-react`):** Tetap **solid fill** (seragam dengan 20+ ikon kode sekarang, usaha kecil) atau migrasi seluruh ikon ke **stroke `1,75px` rounded-cap** (lebih ringan secara visual)?  
   *Rekomendasi:* **Solid fill** (selaras `ponytail`, nol refactor ulang 20+ SVG eksisting).
8. **[Pemblokir K1] Aturan singkatan 2 huruf untuk kata tunggal & tabrakan:** Setuju memakai aturan deterministik: **1 kata = 2-3 huruf awal Title Case** (`General` -> `Gen`, `CAD` -> `CAD`) dan **tabrakan 2 kata = `Kata1[0..1]+Kata2[0]`** (`RS TUV` -> `RsT`, `Rapat Tim` -> `RaT`), plus **titik warna 8px** di tab non-aktif?  
   *Rekomendasi:* **Ya**, wajib untuk mencegah tab kembar tak terbaca dan menjaga jembatan warna ke kartu.
9. **[Pemblokir K1] Perilaku strip `"Fokus hari ini"` (di atas kategori) pada tab `Completed` & `Mode Atur`:** Tetap tampil di semua tab (sederhana, sifat global), atau disembunyikan otomatis saat `Mode Atur` (agar grid Bento lebih lega)?  
   *Rekomendasi:* **Tampil di semua tab kecuali `Mode Atur`** (saat menata kotak Bento, ruang vertikal maksimal lebih berguna).
10. **[Pemblokir M5] Aksi overlay kartu `1×1` saat hover:** Setuju memangkas overlay hover dari 4 tombol (`grip, copy, trash, star`) menjadi **2 tombol (`★` + `⋯` pembuka menu konteks)** agar judul baris 1 tidak tertutup (dengan `Salin` & `Hapus` di dalam `⋯` dan tetap 1 aksi lewat swipe/klik kanan)?  
    *Rekomendasi:* **Ya**, kecuali jika tombol `Hapus` 1-klik saat hover masih jadi kebiasaan utama (bila ya, pakai `★` + `Hapus` + `⋯` berukuran `22px` di footer kanan bawah).

---

Jalur Rust animasi (**M1** `SetWindowPos` atomik, **M2** handshake `sidebar-will-close`) dan fondasi token CSS diff-nol (**13.1**) siap dieksekusi sekarang secara paralel tanpa konflik dengan Fase 12. Eksekusi **K1** (tab singkatan + tab sambung tint-fade + strip Fokus di atas), **M4/M5** (header & ikon), serta **13.2-13.3** (tema & migrasi `DESIGN.md`) masih membutuhkan keputusan user atas 10 pertanyaan terbuka pada Bagian D (terutama Q1, Q5, Q7, Q8). Risiko terbesar adalah regresi interaksi pointer/F8 serta konflik merge pada `ProjectList.tsx` (4.412 baris) jika sesi eksekusi dijalankan sebelum review Fase 12 selesai atau tanpa memecah sub-fase secara berurutan, ditambah risiko kontras tepi kartu borderless di tema Terang jika alpha tint-fade melewati 14%.
