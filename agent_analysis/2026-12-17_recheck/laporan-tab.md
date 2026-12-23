# Audit UI — Tab Kategori Aktif, Gradasi Tint Feed, dan Padding Chip

**Cakupan:** `src/components/ProjectList.tsx`, `src/App.css`, `DESIGN.md` (tema gelap, panel `368px`, tanpa `box-shadow`/`blur`/`filter`).

---

## Ringkasan Akar Masalah

| Keluhan | Kondisi Saat Ini | Akar Penyebab |
|---|---|---|
| **(a) Sudut dasar tab tajam** | `h-9 rounded-t-xl rounded-b-none` bertemu `border-top: 2px` | Tidak ada lengkung cekung (*concave fillet*) di kiri-kanan dasar tab aktif; sambungan langsung 90°. |
| **(b) Gradasi tidak terlihat** | `--tab-tint-alpha: 16%`, `height: 56px`, `border-top: 2px`, feed `pt-2` (`8px`) | Lompatan opasitas `100% → 16%` diputus garis 2px; pita yang terlihat di atas kartu pertama hanya `6px`, sisanya tertutup kartu *opaque*. |
| **(c) Chip terasa gepeng** | `px-1.5` (`6px` kiri-kanan), label `10.5px` | Padding horizontal terlalu sempit (jauh di bawah `DESIGN.md` `14px`), membuat teks hampir menempel tepi pil. |

---

## Analisis & Rekomendasi

### (a) Concave Fillet (~12px) di Kiri & Kanan Dasar Tab Aktif

**Teknik tanpa `box-shadow`/`blur`:**
Gunakan dua pseudo-element `::before` dan `::after` berukuran `12×12px` pada tab aktif (`.category-tab-active`) memakai `radial-gradient` murni dengan variabel `--tab-bg` (warna solid tab aktif). Gunakan stop `11.5px` → `12px` agar lengkung ter-*anti-alias* halus di WebView2.

**Geometri & Edge Cases Penting:**
1. **Tidak menabrak tab tetangga yang tidak aktif (terbukti matematis):**
   - Celah antar-tab `gap-1.5` = `6px`. Pada jarak `x = 6px` dari tepi tab aktif, tinggi lengkung fillet `r = 12px` tinggal `12 - √(12² - 6²) = 1.61px` dari dasar.
   - Tab tidak aktif memiliki `mb-1` (`4px` dari dasar) dan `rounded-xl` (`12px`). Karena `1.61px < 4px`, fillet **tidak pernah menyentuh** tab tetangga. Tetap beri `z-10` pada tab aktif agar bebas konflik *stacking context* dengan `opacity-70` tetangga.
2. **Clipping oleh `overflow-x: auto` & Tab Tepi Kiri/Kanan:**
   - **Tab paling kiri (`Semua`)**: `.category-scroll` saat ini memakai `pl-[3px]`, sehingga `::before` (`left: -12px`) akan terpotong `9px`. **Solusi terbaik:** sembunyikan `::before` saat tab `Semua` aktif (`.category-tab-active-edge-left`) dan jadikan sudut kiri atas `.feed-tint-backdrop` siku (`rounded-tl-none`, selain itu `rounded-tl-xl`) agar tepi kiri tab menyatu lurus dengan tepi kiri area feed — lebih rapi dan tidak membuang `12px` lebar scroller.
   - **Tab paling kanan di dalam scroller**: `.category-scroll` sudah punya `pr-5` (`20px ≥ 12px`), cukup untuk `::after` (`right: -12px`) tanpa terpotong saat digulir ke ujung kanan.
   - **Tab `completed` (ikon centang di ujung kanan `<nav>`, di luar scroller)**: perlu `relative`, tampilkan hanya `::before` (masuk ke celah kanan tombol `+` yang punya `mb-1`), dan sembunyikan `::after` (`.category-tab-active-edge-right`) karena menempel tepi kanan panel; beri `rounded-tr-none` pada `.feed-tint-backdrop` saat `completed` aktif.
   - **Interaksi dengan `.fade-x` & `scrollIntoView`**: tambahkan `scroll-mx-4` (`scroll-margin-inline: 16px`) pada semua `[data-category-tab]` agar saat `scrollIntoView({ inline: "nearest" })` aktif, tab tidak berhenti persis di zona mask 20px `.fade-x` sehingga fillet kanan tetap terlihat.
   - **Atur ulang `relative`**: tombol `"all"` (`ProjectList.tsx:2945`) dan `"completed"` (`ProjectList.tsx:3035`) saat ini belum punya kelas `relative`; wajib ditambahkan agar pseudo-element terjangkar ke tombol.

---

### (b) Gradasi Tint Terlihat & Lulus Kontras WCAG AA

**Audit elemen teks di atas `.feed-tint-backdrop` (`ProjectList.tsx:3059-3200`):**
- Kartu tugas/catatan, banner `Completed` (`bg-[#202226]`), banner `Mode Atur` (`bg-[#202226]`), dan *empty state* (`bg-[#202226]`) semuanya **opaque** → teks di dalamnya tidak terpengaruh tint.
- **Satu-satunya teks tanpa latar sendiri** di zona tint adalah status skeleton `"Memuat tugas..."` (`ProjectList.tsx:3135`, `text-[#b4b8c2]`).

**Perhitungan Kontras WCAG AA (warna tab paling terang `#d9e3ac` di atas kanvas `#16171a`):**
- Pada alpha **60%** (`L_bg ≈ 0.272`): kontras `#b4b8c2` (`L = 0.479`) hanya **1.64:1** (gagal AA), bahkan `#ecece8` hanya **2.76:1**.
- Pada alpha **25%** (`L_bg ≈ 0.065`): kontras `#b4b8c2` = **4.60:1 (lulus WCAG AA ≥ 4.5:1)** dan `#ecece8` = **7.7:1 (AAA)**.

**Usulan Nilai Optimal (Kurva Multi-Stop + Ruang Atas `16px`):**
- Hapus `border-top: 2px` (penyebab sambungan patah) dan mulai gradasi dari **100% solid di `0px`** agar menyatu sempurna dengan dasar tab + fillet 12px, lalu turun cepat (*ease-out* optik):
  - `0px` (0%): `100%` `var(--active-tab-bg)` — menyatu mulus tanpa garis sambungan.
  - `4px` (~5%): `64%` — pita tint tegas dan langsung terbaca mata.
  - `16px` (~18%, batas atas kartu pertama): `24%` — tetap terlihat di sela kartu, namun kontras teks muted sudah **≥ 4.6:1 (WCAG AA)**.
  - `48px` (~54%): `8%` — ekor halus di sela `gap-1.5` antar-kartu.
  - `88px` (100%): `transparent`.
- **Tinggi zona:** naikkan dari `56px` → **`88px`**.
- **Padding atas wrapper feed:** naikkan dari `pt-2` (`8px`) → **`pt-4` (`16px`)** agar pita gradasi setinggi 16px terbuka penuh di antara tab aktif dan kartu/banner pertama.
- **Pengaman teks loading (`ProjectList.tsx:3135`):** beri latar pil `w-fit rounded-full bg-[#16171a]/80 px-2 py-0.5` (atau `text-[#ecece8]`) agar tetap lulus kontras bahkan bila alpha atas dinaikkan ke 70% nanti.

---

### (c) Padding Horizontal Chip Kategori (`px-1.5` → `px-3`) & Anggaran Lebar 368px

**Anggaran Lebar Aktual:**
- Panel `368px` − `<main className="p-2.5">` (`20px`) = **`348px`** lebar `<nav>`.
- Sisi kanan tetap: tombol `+` (`32px`) + tombol centang (`32px`) + 2×`gap-1.5` (`12px`) = **`76px`**.
- Lebar viewport `.category-scroll` = `348 - 76` = **`272px`**.
- Dikurangi `pl-0` + `pr-5` (`20px` ruang `.fade-x` & fillet kanan) → lebar bersih sebelum scroll = **`252px`**.

**Simulasi `px-3` (`12px` kiri-kanan) dengan label `10.5px` (`~6px/huruf`):**
- `"Semua"` (5 huruf ≈ `32px`) + `24px` = **`56px`**.
- Kategori tipikal (6–9 huruf ≈ `36–54px`, rata-rata `44px`) + `24px` = **`68px`**.

| Jumlah Kategori | Estimasi Total Lebar (`px-3` + `gap-1.5`) | Perilaku di Viewport `252px` |
|---|---|---|
| 3 tab (`Semua` + 2 proyek) | `56 + 2×68 + 12 = 204px` | Muat semua; `flex-1` membagi ruang sisa merata. |
| 4 tab (`Semua` + 3 proyek) | `56 + 3×68 + 18 = 278px` | Scroll ringan (`~26px`), 3.5 tab tampil lega, tanpa potong teks. |
| 6 tab (`Semua` + 5 proyek) | `56 + 5×68 + 30 = 426px` | Scroll mulus (wheel, auto-scroll drag, `scrollIntoView`), tanpa potong teks. |

**Kompatibilitas `min-w-max flex-1`:**
- Sepenuhnya kompatibel. `min-w-max` (`min-width: max-content`) mencegah chip menyusut di bawah `lebar teks + 24px`, sehingga **tidak ada label yang terpotong**. `flex-1` hanya bekerja saat total lebar < `252px` (1–3 tab). Target klik horizontal minimum `≥ 56px` (melampaui standar `32px` di `DESIGN.md`).

---

## Urutan Prioritas & Diff Konkret

### Prioritas 1 — `src/App.css` (Concave Fillet + Gradasi Multi-Stop `88px`)

```css
/* Ubah :root token */
:root {
  --tab-tint-alpha: 64%; /* sebelumnya 16% */
  /* ...token motion tetap... */
}

/* Tambahkan tepat di atas .feed-tint-backdrop */
.category-tab-active {
  position: relative;
  z-index: 10;
}

.category-tab-active::before,
.category-tab-active::after {
  content: "";
  position: absolute;
  bottom: 0;
  width: 12px;
  height: 12px;
  pointer-events: none;
}

.category-tab-active::before {
  left: -12px;
  background: radial-gradient(
    circle at 0 0,
    transparent 11.5px,
    var(--tab-bg) 12px
  );
}

.category-tab-active::after {
  right: -12px;
  background: radial-gradient(
    circle at 100% 0,
    transparent 11.5px,
    var(--tab-bg) 12px
  );
}

.category-tab-active-edge-left::before,
.category-tab-active-edge-right::after {
  display: none;
}

/* Ganti .feed-tint-backdrop */
.feed-tint-backdrop {
  position: absolute;
  inset: 0 0 auto 0;
  height: 88px;
  pointer-events: none;
  background: linear-gradient(
    to bottom,
    var(--active-tab-bg) 0%,
    color-mix(in srgb, var(--active-tab-bg) var(--tab-tint-alpha, 64%), transparent) 5%,
    color-mix(in srgb, var(--active-tab-bg) 24%, transparent) 18%,
    color-mix(in srgb, var(--active-tab-bg) 8%, transparent) 54%,
    transparent 100%
  );
}
```

### Prioritas 2 — `src/components/ProjectList.tsx` (Wiring Kelas Fillet, Padding Feed `pt-4`, & Chip `px-3`)

```tsx
// 1. Scroller kategori (baris ~2936): ganti pl-[3px] -> pl-0 agar tab "Semua" rata tepi kiri feed
<div
  ref={categoryScrollRef}
  className="category-scroll fade-x flex min-w-0 flex-1 items-end gap-1.5 overflow-x-auto pt-[3px] pr-5 pl-0"
>

// 2. Tab "Semua" (baris ~2944-2949): tambah --tab-bg, px-3, scroll-mx-4, & kelas fillet
style={{ backgroundColor: ALL_CATEGORY_FILL, color: "#1e1f22", "--tab-bg": ALL_CATEGORY_FILL } as CSSProperties}
className={`relative flex min-w-max flex-1 scroll-mx-4 items-center justify-center px-3 transition focus-visible:outline-2 focus-visible:outline-[#1e1f22] focus-visible:-outline-offset-2 ${
  activeCategory === "all"
    ? "category-tab-active category-tab-active-edge-left h-9 rounded-t-xl rounded-b-none pb-1 font-bold"
    : "mb-1 h-8 rounded-xl font-semibold opacity-70 hover:opacity-95"
}`}

// 3. Tab proyek dinamis (baris ~2977-2986): tambah --tab-bg, px-3, scroll-mx-4, & kelas fillet
style={{ backgroundColor: fill, color: "#1e1f22", "--tab-bg": fill } as CSSProperties}
className={`relative flex min-w-max flex-1 scroll-mx-4 items-center justify-center px-3 transition focus-visible:outline-2 focus-visible:outline-[#1e1f22] focus-visible:-outline-offset-2 ${
  isDropTarget
    ? "mb-1 h-8 rounded-xl font-bold opacity-100 ring-2 ring-[#ecece8] ring-offset-2 ring-offset-[#16171a] outline-2 outline-dashed outline-[#1e1f22] -outline-offset-3"
    : isActive
      ? "category-tab-active h-9 rounded-t-xl rounded-b-none pb-1 font-bold"
      : isValidDropTile
        ? "mb-1 h-8 rounded-xl font-semibold opacity-95"
        : "mb-1 h-8 rounded-xl font-semibold opacity-70 hover:opacity-95"
}`}

// 4. Tab "completed" (baris ~3034-3039): tambah --tab-bg, relative, & kelas fillet tepi kanan
style={{ backgroundColor: COMPLETED_CATEGORY_FILL, color: "#1e1f22", "--tab-bg": COMPLETED_CATEGORY_FILL } as CSSProperties}
className={`relative flex w-8 flex-none items-center justify-center transition focus-visible:outline-2 focus-visible:outline-[#1e1f22] focus-visible:-outline-offset-2 ${
  activeCategory === "completed"
    ? "category-tab-active category-tab-active-edge-right h-9 rounded-t-xl rounded-b-none pb-1"
    : "mb-1 h-8 rounded-xl opacity-70 hover:opacity-95"
}`}

// 5. Wrapper feed & backdrop (baris ~3053-3057): naikkan pt-2 -> pt-4, sudut dinamis
<div
  className="relative -mt-px flex min-h-0 flex-1 flex-col pt-4"
  style={{ "--active-tab-bg": activeTabHex } as CSSProperties}
>
  <div
    aria-hidden="true"
    className={`feed-tint-backdrop ${
      activeCategory === "all"
        ? "rounded-tl-none rounded-tr-xl"
        : activeCategory === "completed"
          ? "rounded-tl-xl rounded-tr-none"
          : "rounded-t-xl"
    }`}
  />
```

### Prioritas 3 — Pengaman Kontras Status Loading (`ProjectList.tsx:3135`)

```tsx
<div
  role="status"
  aria-live="polite"
  className="col-span-2 flex w-fit items-center gap-1.5 rounded-full bg-[#16171a]/85 px-2 py-0.5 text-[11px] font-medium text-[#b4b8c2]"
>
```

---

## Risiko & Mitigasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| **Celah subpixel 1px** antara dasar tab/fillet dan `.feed-tint-backdrop` di DPI Windows 125%/150% | Garis gelap tipis memotong sambungan | Wrapper sudah memakai `-mt-px`; bila masih tampak di 150% DPI, ubah `bottom: 0` fillet menjadi `bottom: -0.5px` dan `height: 12.5px`. |
| **Tab aktif terakhir di scroller ter-fade `.fade-x`** | Fillet kanan agak memudar saat tepat di tepi kanan scroll | `scroll-mx-4` + `pr-5` menjaga tab aktif tidak berhenti di dalam mask 20px. |
| **Kehilangan 8px ruang vertikal** akibat `pt-2` → `pt-4` | Kartu paling bawah turun 8px pada panel tinggi adaptif | Masih aman (hanya ~10% tinggi 1 kartu); jika terasa terlalu longgar, `pt-3.5` (`14px`) adalah batas bawah minimum agar gradasi tetap terbaca jelas. |
| **Drag-drop kartu ke tab kategori** | `ring-2 ring-offset-2` pada `isDropTarget` butuh ruang atas | `pt-[3px]` di `.category-scroll` dipertahankan; `isDropTarget` tidak memakai `.category-tab-active` sehingga tidak ada konflik fillet. |

---

## Cara Memverifikasi

1. **Sambungan & Fillet (DPI 100%, 125%, 150%):** Klik bergantian `Semua` (tepi kiri), kategori tengah, kategori terakhir di scroller, dan `Completed` (ikon centang tepi kanan). Pastikan lengkung cekung 12px mulus tanpa garis patah dan tanpa menimpa tab tetangga.
2. **Visibilitas Gradasi & Kontras:** Uji pada warna paling terang (`Sage #d9e3ac`, `Amber #f4d18c`) dan paling dingin (`Blue #b7d4f6`, `Teal #a7e3d6`). Pastikan pita gradasi terlihat jelas di celah 16px di atas kartu pertama dan teks `"Memuat tugas..."` / banner tetap mudah terbaca.
3. **Padding & Overflow Scroller (4–6 kategori di lebar 368px):** Tambah hingga 6 kategori (termasuk nama panjang 12–15 huruf). Pastikan tidak ada label terpotong, wheel scroll berfungsi, dan klik tab di luar viewport memicu auto-scroll yang menampilkan tab + kedua fillet-nya secara utuh.
4. **Reduced Motion & Fokus Keyboard:** Uji navigasi `Tab` (focus ring tetap terlihat di semua chip) dan aktifkan `prefers-reduced-motion: reduce` (tidak ada regresi pada `.fade-x` maupun fillet).
