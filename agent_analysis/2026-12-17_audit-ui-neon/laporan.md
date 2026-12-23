# Audit UI Menyeluruh & Ide Desain Intuitif: See - Task Reminder

Target desain: [`DESIGN.md`](../../DESIGN.md) (Clay + monday, dua tema Terang & Gelap).
Cakupan pemeriksaan: 100% baris `src/App.css` (1-391), `src/App.tsx` (1-3776), `src/components/StatusBar.tsx` (1-409), `src/components/QuickAdd.tsx` (1-585), `src/components/CommandPalette.tsx` (1-325), `src/components/ProjectList.tsx` (1-4420), `src/lib/tauriApi.ts` (1-2029), `index.html`, `package.json`, `src/types.ts`, dan `src-tauri/src/window_ctrl.rs` (1-800).
Tidak diperiksa: `src-tauri/src/storage.rs`, `src-tauri/src/models.rs`, `src-tauri/src/google_api.rs`, `tests/frontend-helpers.test.ts`, dan `src-tauri/src/window_ctrl.rs` baris 801-2624 (seluruh rujukan ke file tersebut mengambil fakta dari `PROGRESS.md` atau validasi orkestrator pada laporan sebelumnya).
Batasan eksekusi: read-only, tanpa shell/terminal, tanpa perubahan kode/git.

---

## 1. Audit Menyeluruh UI Sekarang terhadap `DESIGN.md`

### 1.1 Inventaris Kondisi Sekarang

#### Mekanisme Styling, Tema & Font
- **Styling:** Campuran Tailwind CSS v4 (`src/App.css:1`, `package.json:20`), kelas CSS kustom (`src/App.css:36-391`), dan inline `style={{ ... }}` untuk warna dinamis kategori/kartu (`src/components/ProjectList.tsx:2784, 2824, 3415`, `src/components/QuickAdd.tsx:420, 433, 505`).
- **CSS Custom Properties & Tema:** Belum ada token tema atau atribut `data-theme`. `src/App.css:13` mengunci `color-scheme: dark;`. Satu-satunya CSS variable yang dipakai adalah `--row-unit` untuk tinggi baris grid Bento (`src/components/ProjectList.tsx:1128, 2535, 3305`).
- **Penyimpanan `projectColors` & penurunan warna kartu:** Disimpan sebagai ID string di `AppCache.projectColors` (`src/types.ts:80`), dibatasi ke 6 ID di frontend (`PROJECT_COLOR_IDS`: `amber, blue, coral, plum, sage, teal` di `src/lib/tauriApi.ts:563-570`) dan backend (`storage.rs:771`, dari validasi orkestrator). Warna kartu Feed diturunkan deterministik memakai hash FNV-1a `hashTaskId(taskId) % 4` ke 24 shade lightness-only (`PROJECT_CARD_SHADES` di `src/lib/tauriApi.ts:585-614`).
- **Font:** `"Segoe UI", system-ui, -apple-system, sans-serif` (`src/App.css:12`). Tidak ada font atau aset yang ditarik dari jaringan (`index.html:1-14` bersih dari `<link>` eksternal).

#### Hitungan Nilai Hardcoded (Terverifikasi dari Pembacaan Penuh 7 File Frontend)
**Cara hitung:** Ekstraksi manual seluruh literal warna hex 6-digit (`#rrggbb`, case-insensitive, dedup), kelas `rounded-*` Tailwind, dan ukuran font `text-*` di 7 file (`src/App.css`, `src/App.tsx`, `src/components/StatusBar.tsx`, `src/components/QuickAdd.tsx`, `src/components/CommandPalette.tsx`, `src/components/ProjectList.tsx`, `src/lib/tauriApi.ts`).

| Kategori | Jumlah Unik | Rincian & Cara Verifikasi | File Terdampak |
| :--- | :---: | :--- | :--- |
| **Hex 6-digit unik** | **66** | 24 hex palet kartu (`tauriApi.ts:574-592`, mencakup 6 warna dasar + 18 shade), 27 hex permukaan/abu gelap (`#16171a` s/d `#ecece8`), 15 hex status/aksen/link/hover (`#0f2942`, `#1b2d22`, `#2a191b`, `#2c2418`, `#38bdf8`, `#3e2226`, `#522d32`, `#991b1b`, `#9ec97f`, `#b91c1c`, `#eba896`, `#ecc474`, `#f87171`, `#facc15`, `#fca5a5`). | 7 file (6 UI + `tauriApi.ts`) |
| **Kelas border-radius** | **9 varian** (+2 CSS) | Tailwind: `rounded` (4px), `rounded-xs` (2px), `rounded-md` (6px), `rounded-lg` (8px), `rounded-xl` (12px), `rounded-2xl` (16px), `rounded-[20px]`, `rounded-[24px]`, `rounded-l-[14px]`, `rounded-full` (9 nilai efektif jika `rounded-l-[14px]` dipisah dari `rounded-full` -> total 10 bentuk unik termasuk `border-radius: 999px` di `App.css:359`). | 6 file UI |
| **Ukuran font** | **11 ukuran** | `8px`, `8.5px`, `9px`, `9.5px`, `10px`, `10.5px`, `11px`, `11.5px`, `text-xs` (12px), `12.5px`, `text-sm` (14px). **8 dari 11 ukuran berada di bawah minimum 12px** (`DESIGN.md:258`). | 5 file TSX |

**Contoh nyata nilai hardcoded:**
1. Kanvas & notch `#16171a` (`src/App.css:37`, `src/App.tsx:3492, 3497, 3544`, `src/components/QuickAdd.tsx:563`, `src/components/ProjectList.tsx:2831`).
2. Permukaan modul `#202226` & tombol `#2e3138` (`src/components/StatusBar.tsx:124, 192, 199`, `src/components/QuickAdd.tsx:365`, `src/components/ProjectList.tsx:2911`).
3. Teks gelap di kartu `#1e1f22` (`src/components/ProjectList.tsx:1769, 2784, 3420, 3547`, `src/components/QuickAdd.tsx:421`).
4. Aksen kuning Pin/Undo/Bintang `#f4d18c` + hover `#ecc474` (`src/components/StatusBar.tsx:223, 324`, `src/App.tsx:3633, 3710, 3717`, `src/components/ProjectList.tsx:1985, 3018`).
5. Warna error/overdue `#991b1b` & `#2a191b`/`#f3b9aa`/`#fca5a5` (`src/components/StatusBar.tsx:355, 386`, `src/components/ProjectList.tsx:1845, 2085, 3491, 4156`).
6. Warna link pada kartu pastel `#0f2942` (`src/components/ProjectList.tsx:1347, 1363`).
7. Warna urgensi notch `#f87171` / `#facc15` / `#ecece8` (`src/App.tsx:203-207`) & titik perubahan `#38bdf8` (`src/App.tsx:3467`, `src/components/StatusBar.tsx:186`).
8. Focus ring putih `#ecece8` (`src/App.css:31`, `src/components/StatusBar.tsx:199`) dan `#1e1f22` (`src/components/ProjectList.tsx:1763, 3455`).
9. Teks mikro `8px` (`src/components/ProjectList.tsx:1845`) dan `8.5px` (`src/components/ProjectList.tsx:1922, 2083, 2117, 3485, 3712`).

#### Elemen UI Tanpa Padanan di `DESIGN.md` (17 Elemen)
1. Mini statistik header `"✓ N"` (`src/components/StatusBar.tsx:169-175`).
2. Titik update tersedia, banner `"Mengunduh update..."`, dan banner `"Update siap · Restart sekarang"` (`src/components/StatusBar.tsx:176-189, 258-299`).
3. Banner `failed_ops` (`"N perubahan gagal"` + Coba lagi/Buang) (`src/components/StatusBar.tsx:352-381`) dan badge kartu `"Gagal sinkron"` (`src/components/ProjectList.tsx:1845, 3491, 3717`).
4. Banner error dismissible (`src/components/StatusBar.tsx:383-406`) dan fallback gagal baca cache (`src/App.tsx:3627-3637`).
5. Tombol `+` & popover buat kategori baru (`src/components/ProjectList.tsx:2858-2876, 4101-4182`).
6. Popover klik kanan kategori: 6 swatch warna + tombol 2-klik `"Hapus kategori"` (`src/components/ProjectList.tsx:4184-4274`).
7. Strip `"Fokus hari ini"` (maks. 3 bintang) (`src/components/ProjectList.tsx:2908-2981`) dan tombol bintang kartu (`src/components/ProjectList.tsx:1958-2001`).
8. Mode `"Atur Layout"`: banner `"Mode Atur · Esc selesai"`, chip ukuran `1×1`-`2×2`, handle resize sudut, dan animasi goyang `.bento-arrange-wiggle` (`src/components/ProjectList.tsx:2646-2735, 2998-3024`, `src/App.css:177-194`).
9. Info bar `Completed` (`"Auto-hapus 7 hari setelah selesai"` + `"Bersihkan Semua"`) (`src/components/ProjectList.tsx:2983-2996`) & badge `"Auto-hapus Xh lagi"` (`src/components/ProjectList.tsx:3484-3488, 3711-3715`).
10. Progress ring subtask `x/y` (`src/components/ProjectList.tsx:1912-1956`) & chip `"Selesaikan induk?"` (`src/components/ProjectList.tsx:2126-2155`).
11. Underlay swipe kartu (`Selesai` / `Besok`) (`src/components/ProjectList.tsx:3374-3411`).
12. Drag ghost preview chip & garis drop indicator (`src/components/ProjectList.tsx:3330-3349, 4387-4417`).
13. Sub-menu `"Pindah"` (`Geser naik`/`Geser turun`/`Pindah ke kategori`) (`src/components/ProjectList.tsx:4276-4385`).
14. Mini Date Picker popover kalender 1 bulan (`src/components/ProjectList.tsx:3980-4099`).
15. Quick-Add `#kategori` autocomplete dropdown & chip `#kategori` / `! Fokus` / tanggal (`src/components/QuickAdd.tsx:368-486`).
16. Titik denyut perubahan eksternal di notch (`src/App.tsx:3464-3471`) & grip drag notch (`src/App.tsx:3517-3525`).
17. Skeleton loading (`src/components/ProjectList.tsx:3054-3113`), animasi all-done checkmark (`src/components/ProjectList.tsx:3032-3052`), dan toast non-Undo (`src/App.tsx:3748-3756`).

---

### 1.2 Peta Kesenjangan per Komponen

| Komponen | Kondisi Sekarang | Target di `DESIGN.md` | Usaha | File Terkena | Risiko Regresi |
| :--- | :--- | :--- | :---: | :--- | :--- |
| **Panel utama** | `#16171a`, `rounded-[24px]`, `p-2.5` (10px), Segoe UI (`App.tsx:3595`, `App.css:12,37`) | `{canvas}`, `rounded.panel` (24px), `spacing.sm` (12px), Poppins + Inter lokal | Kecil | `App.css`, `App.tsx`, `src/assets/fonts/` | Tinggi adaptif F8 (`App.tsx:3034-3067`) berubah saat padding/font naik |
| **Header + tombol ikon** | 2 modul `bg-[#202226]` (`col-span-8` + `col-span-4`), tanggal `10.5px`, 3 tombol `24px` (`h-6 w-6`), Pin aktif `#f4d18c` (`StatusBar.tsx:122-255`) | `{surface}`, `rounded.lg` (16px), `display` 20px, tombol `32px` `{surface-strong}`, Pin aktif `{primary}` + `{on-primary}` | Sedang | `StatusBar.tsx` | `col-span-4` (~112px) tidak muat 3 tombol `32px` + gap + padding; tanggal 20px memotong status sync |
| **Banner** (Wake, OAuth, Update, Error, FailedOps) | Latar pastel penuh `#f4d18c`/`#f3b9aa`/`#a7e3d6`/`#2a191b`, tombol gelap `#1e1f22` (`StatusBar.tsx:258-406`) | `{surface-strong}` netral, `rounded.md` (12px), angka `tabular-nums`, tombol `{primary}` hanya untuk Login ulang | Sedang | `StatusBar.tsx` | Kontras tombol aksi sekunder di atas `{surface-strong}` pada tema Terang vs Gelap |
| **Baris kategori + Tab Completed** | Semua chip berwarna pastel penuh (`opacity-70` non-aktif, `ring-2` aktif), `Completed` abu `#cfd4dc` (`ProjectList.tsx:2769-2906`) | Aktif = `{card.<warna>}` penuh (`title` 14px); non-aktif = `{surface-strong}` + `{muted}`; `Completed` = `{surface-strong}` | Sedang | `ProjectList.tsx` | `title` 14px + `padding: 6px 14px` membuat 3 kategori langsung terpotong/butuh scroll horizontal |
| **Kartu Catatan (`Note`)** | `rounded-xl` (12px), `px-3 py-2`, 4 shade `PROJECT_CARD_SHADES`, link `#0f2942`, judul `12.5px`, isi `11px` (`ProjectList.tsx:3428-3566`) | `rounded.xl` (20px), `padding: 12px`, `{card.<warna>}`, `title` 14px, `body` 13px, link underline + `{ink}` | Sedang | `ProjectList.tsx`, `tauriApi.ts` | Percabangan warna teks jika `teal` tetap gelap; tinggi kartu bertambah |
| **Kartu To-Do** | `rounded-xl` (12px), `px-2.5 py-2`, `gap-1.5`, judul `11.5px`, keterangan `10.5px` (`line-clamp-2`) (`ProjectList.tsx:3568-3724`) | `rounded.lg` (16px), `padding: 12px`, `title` 14px, `gap: 8px` antar-kartu | Sedang | `ProjectList.tsx` | Tinggi `1×1` membengkak; `--row-unit` (`48-80px` di `tauriApi.ts:1143`) mudah mentok 80px |
| **Subtask** | Baris transparan tanpa wrapper, hapus `14px`, teks `10.5px` (`ProjectList.tsx:1735-1910`) | Wrapper `rgba(10,10,10,0.08)`, `rounded.md` (12px), `body` 13px | Kecil | `ProjectList.tsx` | Wrapper gelap transparan tidak terlihat di atas kartu `teal` gelap (`#1a3a3a`/`#2f5c5c`) |
| **Checkbox** | Lingkaran `16px` (Note/subtask) & `14px` (To-Do), fill `#1e1f22` / `rgba(30,31,34,0.2)` (`ProjectList.tsx:1763, 3455, 3594`) | Lingkaran `20px`, border `2px {ink}`, area klik `32px`, done = fill `{ink}` + centang warna kartu | Sedang | `ProjectList.tsx` | Hit-area `32px` di kartu `1×1` berisiko bentrok dengan klik area expand & double-click edit |
| **Badge tanggal / urgensi** | `rounded-full`, `8.5px`, overdue `#991b1b` teks putih, lainnya `#1e1f22/15` (`ProjectList.tsx:2075-2124`) | `rounded.sm` (8px), `caption` 12px, `{status.stuck/working/live/done}`, wajib ikon/teks bukan warna saja | Kecil | `ProjectList.tsx` | Badge `12px` pada footer kartu `1×1` (`131px` bersih) meluber menabrak `projectLabel` |
| **Context menu & Popover** (DatePicker, Move, Color, Create) | `bg-[#27292e]` / `#23252a`, `border-white/10`, `rounded-xl` (`ProjectList.tsx:3745, 3993, 4110, 4201, 4304`) | `{surface}`, `rounded.md` (12px), `border 1px {hairline}`, item `rounded.xs` (6px), Hapus `{status-text.stuck}` | Sedang | `ProjectList.tsx` | Koordinat clamping `x/y` di `ProjectList.tsx:1213-1244, 1382-1418, 2451-2462` perlu hitung ulang bila ukuran menu membesar |
| **Quick-Add + Quick Capture bar** | `bg-[#202226]`, mode toggle `28px` kuning/hijau, submit `28px`/`32px` putih `#ecece8` (`QuickAdd.tsx:365, 488-582`, `App.tsx:3362-3444`) | `{surface}`, `rounded.lg` (16px), mode chip `pill`, tombol kirim `button-primary` (`{primary}`, `36px`, `pill`) | Sedang | `QuickAdd.tsx`, `App.tsx` | Quick Capture `window_ctrl.rs:29` terkunci `88px`; input `40px` + baris chip + padding `12px` melampaui `88px` |
| **Command Palette (`Ctrl+K`)** | Scrim `bg-black/55`, dialog `bg-[#1f2126]`, `border-white/12`, `rounded-2xl` (`CommandPalette.tsx:161-166`) | Scrim `{overlay-scrim}`, `{surface}`, `rounded.lg` (16px), `border 1px {hairline}` | Kecil | `CommandPalette.tsx` | Rendah (overlay terisolasi) |
| **Toast / Undo 4s** | Undo: `bg-[#27292e]`, tombol & bar `#f4d18c` (`App.tsx:3699-3724`); Toast biasa: `bg-[#ecece8]` (`App.tsx:3752`) | Banner Undo memakai `{ink}` sebagai latar dan teks kebalikannya (`{canvas}`) | Kecil | `App.tsx` | Kontras bar countdown di atas latar `{ink}` pada tema Terang vs Gelap |
| **Input teks** | `bg-[#16171a]` / `#202226` / `#1e1f22`, tinggi `28px`/`32px`, `rounded-lg` (`QuickAdd.tsx:563`, `App.tsx:3425`, `ProjectList.tsx:4153`) | `{surface}`, `{ink}`, `body` 13px, `rounded.md` (12px), tinggi `40px`, `border 1px {hairline}`, focus `2px {ink}` + focus-ring | Kecil | `QuickAdd.tsx`, `App.tsx`, `ProjectList.tsx` | Tinggi `40px` di inline edit & Quick-Add mengurangi ruang Feed; di Quick Capture `88px` terjadi overflow |
| **Notch tertutup** | `22×116px` (`22×144` inkl. fillet), `#16171a`, angka `#f87171`/`#facc15`/`#ecece8` (`App.tsx:203-207, 3492-3551`) | Tetap `#0a0a0a` di kedua tema (termasuk 2 SVG fillet), angka `{notch.text}`, urgensi `{status}` | Kecil | `App.tsx`, `App.css` | 3 titik (`App.tsx:3492, 3497, 3544`) harus diubah serentak agar fillet concave 14px tidak belang |

---

### 1.3 Audit `DESIGN.md`

#### Verifikasi Kontras WCAG (Merujuk Validasi Orkestrator 2026-12-17)
- **Hasil skrip orkestrator:** 0 pasangan di `DESIGN.md` gagal WCAG AA.
- **Titik kritis nol margin:** Dark `on-primary` (`#ffffff`) di atas `dark.primary` (`#6161ff`) = **4,504:1** (lolos tipis, nol margin; `DESIGN.md:52` sudah membatasinya untuk label tebal `>= 14px/600`, sedangkan `typography.button` di `DESIGN.md:89` berukuran `13px/600`). **Rekomendasi pengganti:** `#5244e5` dengan teks `#ffffff` (6,33:1) agar aman di semua ukuran tombol `>= 13px`.
- **Non-text contrast (`>= 3:1`):** Dark `primary` (`#6161ff`) di atas `canvas` (`#0f1a1a`) untuk focus ring = **3,94:1** (lulus). Namun **`subtask-row` (`rgba(10,10,10,0.08)`) di atas `teal` gelap** (`#1a3a3a` / `#2f5c5c`) hanya berkontras ~1,6:1 dan nyaris tidak terlihat.

#### Kontradiksi & Lubang Nyata di `DESIGN.md`
1. **Pemetaan 6 ID kategori vs 8 warna Clay + kartu `teal` gelap:** `DESIGN.md:25-33, 56-64` mendefinisikan 8 warna (`pink, lavender, peach, ochre, mint, coral, sky, teal`) tanpa tabel pemetaan dari 6 ID yang sudah persisten di `cache.json` (`amber, blue, coral, plum, sage, teal` di `tauriApi.ts:563-570`). Selain itu, `teal` di `DESIGN.md` adalah kartu gelap berteks putih, sementara di kode sekarang `teal` adalah pastel terang (`#a7e3d6`) berteks gelap.
2. **Konflik dimensi Quick Capture (`88px`) vs `text-input` (`40px`):** `window_ctrl.rs:29` mengunci `QUICK_CAPTURE_HEIGHT_LOGICAL = 88.0`. Dengan padding atas-bawah `2×12px = 24px`, baris chip `~22px`, gap `8px`, dan `text-input` `40px`, total tinggi = **94px > 88px** (overflow vertikal).
3. **Konflik lebar Header (`368px`):** `StatusBar.tsx:122, 192` memberi `col-span-4` (`~112px`) untuk 3 tombol ikon. Dengan `icon-button.size: 32px` (`DESIGN.md:136`), 3 tombol + 2 gap `6px` + padding `8px` = **`116px`**, melebihi `col-span-4`. Jika kolom kanan diperlebar, kolom kiri menyusut dan `display: 20px` (`DESIGN.md:84`) untuk tanggal + status sync + mini stat pasti memotong teks.
4. **Aturan "jangan ulang warna berurutan" vs `projectColors` persisten & shade kartu:** Di tab `Semua`, 2+ kartu dari proyek yang sama sering bersebelahan. `PROJECT_CARD_SHADES` (`tauriApi.ts:585-592`) mengatasi hal ini dengan 4 shade lightness-only, tetapi `DESIGN.md` tidak mendefinisikan token shade. Selain itu, unit test kontras `PROJECT_CARD_SHADES` terikat ke `#1e1f22` (`tests/frontend-helpers.test.ts:940`, validasi orkestrator) sehingga akan pecah bila teks kartu berubah ke `#0a0a0a` / `#0f1a1a` tanpa pembaruan test.
5. **Token yang hilang di `DESIGN.md`:** Belum ada token untuk badge `"Gagal sinkron"`, aksen bintang `"Fokus hari ini"`, warna titik pembaruan (`#38bdf8`), dan state hover/pressed kartu (baru berupa catatan terbuka di `DESIGN.md:295`).
6. **Ketidakcocokan `typography.button` (13px) vs syarat `dark.primary` (`>= 14px`):** `DESIGN.md:52` melarang teks `< 14px` di atas `#6161ff`, tetapi `DESIGN.md:89` menyetel `button` ke `13px`.

#### Penilaian Ergonomi CAD/3D & Kepadatan Panel `368px`
- **Beban GPU & transparansi:** Aturan `elevation.default: none` dan larangan `box-shadow`/`backdrop-filter`/`filter: blur` (`DESIGN.md:109, 117, 268`) sudah tepat untuk berdampingan dengan software CAD/3D. Catatan: `src/App.css:117` saat ini masih memakai `box-shadow: inset 0 0 0 2px #1e1f22` untuk `.bento-item-highlight`; sebaiknya diganti ke `outline` atau `border` saat migrasi.
- **Kepadatan `gap: 8px` + `padding: 12px` + font `13-14px`:** Di lebar `368px`, `padding: 12px` panel menyisakan `344px`, dan `gap: 8px` menyisakan **`168px` per kolom** (bersih **`144px`** setelah `padding: 12px` kartu). Dibanding sekarang (`151px` bersih, font `11.5px`), ruang teks per baris kartu `1×1` turun ±20%. Dampaknya pada tinggi adaptif F8 (`window_ctrl.rs:24-25`, 320px-80% work-area) belum diukur di render nyata sehingga perlu QA visual, bukan langsung ditolak.
- **Kejenuhan palet Clay:** Persepsi "terlalu ramai di sebelah CAD" bersifat subjektif dan perlu diuji langsung di WebView2 (ClearType/gamma); simpan sebagai keputusan QA visual, bukan temuan kode.

#### Token Pengganti Konkret yang Diusulkan

| Token di `DESIGN.md` | Nilai Sekarang | Usulan Pengganti | Alasan Terukur |
| :--- | :--- | :--- | :--- |
| `dark.primary` | `#6161ff` | `#5244e5` (teks `#ffffff`) | Rasio kontras naik dari 4,504:1 ke 6,33:1; aman untuk `button` 13px (`DESIGN.md:89`) |
| `light.card.teal` / `dark.card.teal` | `#1a3a3a` / `#2f5c5c` | `#7ec4b6` / `#73b0a4` (teks `{ink}`) | Kontras 9,86:1 / 7,16:1; menyeragamkan teks gelap dan membuat `subtask-row` `rgba(10,10,10,0.08)` terbaca |
| `header-module.typography` | `display` (20px) | `title` (14px/600) untuk tanggal di header 1 baris | Tanggal 20px memotong status sync & stat di lebar 368px |
| `text-input.height` (khusus Quick Capture) | `40px` | `32px` (atau naikkan `QUICK_CAPTURE_HEIGHT_LOGICAL` dari `88` ke `100` di `window_ctrl.rs:29`) | Mencegah overflow vertikal di jendela Quick Capture `88px` |

---

## 2. Sapu Teks Terpotong & Mepet di Lebar `368px`

### Status 2 Bug Laporan User
1. **Placeholder Quick Capture (`src/App.tsx:3423`):** Saat ini `"Tugas cepat (besok, +3, senin, tgl 15)..."` di input `~290px` bersih (`text-xs`/12px) **sudah muat** (tidak terpotong). Risiko kembali muncul hanya jika ukuran font dinaikkan ke `13px` + padding horizontal `14px` saat adopsi `DESIGN.md`.
2. **Teks `"✓ N hari ini"` di header (`src/components/StatusBar.tsx:169-175`):** Di kode terkini, teks sudah dipendekkan menjadi `✓ {completedTodayCount}` (L174) sehingga angkanya tidak lagi terpotong. Namun: (a) arti `"hari ini"` hilang dari tampilan (hanya ada di `title`), dan (b) di wadah `col-span-8` (`~207px` bersih) yang sama, `{statusLabel}` (`L167`, `truncate`) tetap terpotong saat teks berbunyi `"Antrean (12)"` atau `"Offline (12)"` bersamaan dengan titik update (`L182`, `16px`).

### Tabel Sapu Menyeluruh Potensi Teks Terpotong (Panel `368px`, Isi Bersih `348px`, Kartu `1×1` Bersih `151px`)

| Lokasi (`path:baris`) | Teks | Wadah / Lebar | Potensi Terpotong | Perbaikan Singkat |
| :--- | :--- | :--- | :---: | :--- |
| `src/App.tsx:3752` | Toast non-Undo (mis. `"Gagal cek update: ..."` hingga 80+ char dari L118-131) | `absolute left-1/2 -translate-x-1/2 rounded-full`, **tanpa `max-w`** di `#root` `overflow-hidden` (`App.css:11`) | **Ya** | Tambah `max-w-[calc(100%-24px)] truncate` (atau `whitespace-normal text-center rounded-xl` untuk error). |
| `src/components/StatusBar.tsx:281-285` | `"Ada draft belum tersimpan · Klik lagi untuk restart"` | Banner `328px` bersih, berbagi dengan tombol `"Restart sekarang"` / `"Restart"` (`shrink-0`) + `truncate` | **Ya** | Pendekkan copy ke `"Draft belum tersimpan · Klik lagi"` atau izinkan 2 baris (`line-clamp-2`) pada banner konfirmasi. |
| `src/components/ProjectList.tsx:2779-2855` | Label tile kategori (`Semua` + 3 proyek saat `projects.length <= 3`) | `flex-1` di sisa `270px` (`~63px`/tile, **`~51px` bersih teks**), `truncate` | **Ya** | Ubah batas scroll horizontal dari `projects.length > 3` (L2749) menjadi `projects.length > 2` atau aktifkan `overflow-x-auto` adaptif berbasis `min-w-max` (`px-2.5`). |
| `src/components/ProjectList.tsx:3695-3722` | Footer kartu To-Do `1×1`: `projectLabel` + ring `x/y` + due badge + `Gagal sinkron` | `151px` bersih dikurangi `pl-5` = **`131px`** (`111px` saat Mode Atur `pr-5`); sisi kanan `shrink-0` bisa `90-154px` | **Ya** | Hapus `pl-5` di footer kartu `1×1`, izinkan `flex-wrap` untuk badge sekunder (`Gagal sinkron`), dan sembunyikan `projectLabel` saat sudah berada di tab kategori spesifik (bukan `Semua`). |
| `src/components/ProjectList.tsx:3430-3495` | Header kartu Catatan saat diubah ke `1×1` via Mode Atur | `151px` bersih, 1 baris `flex` tanpa `flex-wrap` berisi checkbox + `projectLabel` + ring + due badge + `Auto-hapus Xh lagi` + `Gagal sinkron` + `pr-5`/`pr-9` | **Ya** | Tambah `flex-wrap` pada baris meta Catatan atau pindahkan badge `Auto-hapus`/`Gagal sinkron` ke baris bawah kartu saat `colSpan === 1`. |
| `src/components/ProjectList.tsx:2015-2070` | Judul baris ke-1 kartu To-Do `1×1` saat hover/focus | Action overlay `position: absolute` (`~70-92px` lebar) menutupi ujung kanan baris 1 kartu (`151px` bersih) | **Ya** (tertutup overlay) | Kurangi overlay idle/hover jadi 2 tombol esensial (Bintang + Menu `⋯` / Hapus) atau letakkan aksi di footer saat hover agar judul tidak tertutup. |
| `src/App.tsx:3364-3409` | Quick Capture baris atas: `+ {project}` + `{dateToken}` + `{errorMessage}` | Baris `348px`: `max-w-[140px]` + pill tanggal (`~95px`) + `max-w-[160px]` error = `395px` | **Ya** | Saat `errorMessage` tampil, sembunyikan hint `"Enter · Esc"` dan beri `min-w-0 flex-1` pada error dengan `max-w-[110px]` pada pill proyek. |
| `src/components/StatusBar.tsx:160-175` | `{todayLabel} · {statusLabel}` + `✓ {N}` + titik update | `col-span-8` (`~207px` bersih), `statusLabel` `truncate` di sisa `~60-75px` | **Mungkin** | Ubah header ke `flex` (`flex-1` kiri + `shrink-0` kanan) agar kiri mendapat ruang ekstra ~15px, dan pakai label singkat `"Antre (N)"` / ikon status + tooltip. |
| `src/App.tsx:3528-3534` | Angka notch `"99+"` (`11px font-black`) | Notch `w-[22px]` (`App.tsx:3492`) | **Mungkin** | Gunakan `text-[9.5px]` khusus saat `badgeLabel.length >= 3` (`"99+"`) agar tidak menyentuh tepi notch `22px`. |
| `src/components/CommandPalette.tsx:246-259` | Judul task + nama proyek di hasil pencarian | Dialog `~308px` bersih; nama proyek (`L254`) `shrink-0` **tanpa `max-w`** | **Mungkin** | Tambah `max-w-[96px] truncate` pada label proyek/status di `L254` agar judul task selalu mendapat ≥65% lebar baris. |
| `src/components/QuickAdd.tsx:413-440` | Pill target proyek `+ {title}` / `#{title}` | `max-w-[140px] truncate` | **Mungkin** | Wajar untuk pill, tapi pastikan `title={targetProject.title}` tampil lengkap saat hover (saat ini `title` hanya teks generik `"Klik untuk ganti project tujuan"`). |
| `src/components/ProjectList.tsx:3662-3679` & `1837-1842` | Keterangan To-Do & judul subtask | `line-clamp-2` (di kartu `1×1` hanya `~131px` per baris) | **Mungkin** (by design) | Tambah indikator halus (mis. `+N baris` / chevron kecil) bila teks ter-clamp agar user tahu kartu bisa diklik untuk expand. |
| `src/components/ProjectList.tsx:3825-3840` | Grid Snooze 2 kolom di context menu (`"Senin depan"`, `"Tanpa tanggal"`) | `min-w-[168px]` (`~76px`/kolom), font `10.5px` | **Mungkin** (jika naik ke 12-13px) | Lebarkan `contextMenu` ke `min-w-[188px]` saat migrasi font `DESIGN.md` agar 2 kolom tidak patah ke 2 baris. |
| `src/components/ProjectList.tsx:4250-4253` | Konfirmasi `"Yakin hapus (+ N item)?"` | Popover warna `w-[180px]` (`164px` bersih) | **Mungkin** (jika N ≥ 100 / font 13px) | Lebarkan popover ke `w-[200px]` atau singkat ke `"Hapus (+N item)?"`. |
| `src/components/StatusBar.tsx:337-348` | `"Waktunya cek tugas · 15s"` | Banner `328px` bersih + tombol `"Tahan"` (`~56px`) | **Tidak** (sekarang) | Aman di `11px`; jika naik ke `13px` (`DESIGN.md`), pendekkan ke `"Cek tugas · 15s"`. |
| `src/components/ProjectList.tsx:2984-2995` | `"Auto-hapus 7 hari setelah selesai"` | Bar `328px` bersih + tombol `"Bersihkan Semua"` (`~105px`) | **Tidak** (sekarang) | Aman di `10.5px`; jika naik ke `12-13px`, singkat ke `"Auto-hapus 7 hari"` + `"Bersihkan"`. |
| `src/components/QuickAdd.tsx:557-563` | Placeholder `"Catatan · #kategori · ! bintang"` / `"To-Do · #kategori · besok · !"` | Textarea `~252px` bersih, `text-xs` | **Tidak** | Sudah muat lega. |
| `src/App.tsx:3704-3713` | Label Undo toast (`"Dijadwalkan Senin depan"`, dll.) | Toast `348px` + tombol `"Urungkan"` (`~72px`) | **Tidak** | Sudah muat lega dengan `truncate`. |

---

## 3. Ide UI Lebih Intuitif (Berbasis `DESIGN.md`)

Prinsip seleksi (`ponytail` + `antislop`): hanya usulan yang menyelesaikan kebingungan nyata di panel `368px` tanpa menambah chrome/basa-basi, menghormati 1 aksen `{primary}`, datar tanpa shadow/blur, dan memenuhi aksesibilitas (`R-25`, `R-27`, `R-32`, `R-39`).

### Daftar Usulan Konkret (10 Usulan, Urut Dampak)

1. **Tampilkan tombol `⋯` (Menu Kartu) + hentikan overlay menutupi judul kartu `1×1`**
   - **Masalah intuisi sekarang:** Fitur utama (Edit, Snooze, Tambah Subtask, Ukuran Kotak, Atur Layout) tersembunyi di balik klik kanan (`ProjectList.tsx:3268`), sementara saat hover kartu `1×1`, 3-4 tombol overlay (`grip`, `copy`, `trash`, `star` di `ProjectList.tsx:2015-2070`) muncul tepat di atas judul baris pertama.
   - **Usulan perubahan:** Di sudut kanan atas kartu saat hover/focus, tampilkan maksimal 2 kontrol: **Bintang** (tetap terlihat jika aktif) dan tombol **`⋯`** yang membuka `contextMenu` yang sama dengan klik kanan (lalu pindahkan `Salin` & `Hapus` ke dalam menu yang sudah ada, atau tetap sediakan shortcut keyboard). Judul kartu bebas dari tumpukan 4 tombol.
   - **Token/komponen `DESIGN.md`:** `context-menu` (`{surface}`, `rounded.md`, `border 1px {hairline}`), `icon-button` mini.
   - **Usaha:** Kecil. **Risiko:** Aksi `Hapus` dan `Salin` butuh 1 klik tambahan lewat `⋯` (masih 1 aksi via swipe kanan / `Ctrl+Z` / klik kanan).

2. **Beri tombol `Ctrl+K` (Cari/Perintah) & perbaiki proporsi Header agar anti-terpotong**
   - **Masalah intuisi sekarang:** Command Palette (`Ctrl+K`, `App.tsx:3274`) tidak punya pemicu visual di seluruh UI sehingga user lupa atau tidak tahu ada pencarian, aksi `>Atur Layout`, `>Mode Fokus`, dan `>Buka folder data`. Di sisi lain, header memakai `grid-cols-12` (`col-span-8` / `col-span-4`, `StatusBar.tsx:122-192`) yang kaku dan memotong `statusLabel` / `"✓ N hari ini"`.
   - **Usulan perubahan:** Ganti `grid-cols-12` di header menjadi `flex items-center justify-between gap-2`. Kiri (`min-w-0 flex-1`): tanggal (`title` 14px) + ikon status sync (teks status muncul hanya saat Offline/Antre/Error, bukan `"Tersinkron"` yang memakan tempat) + pil `✓ N` (tooltip detail harian/mingguan). Kanan (`shrink-0`): tombol **Cari (`⌘/K`)**, **Pin**, **Tutup** (Refresh dipindah ke klik indikator status sync di kiri atau `Ctrl+K`, sehingga tetap 3 tombol kanan berukuran nyaman 28-32px!).
   - **Token/komponen `DESIGN.md`:** `header-module` (`{surface}`, `rounded.lg`), `icon-button` (`{surface-strong}`, Pin aktif `{primary}`).
   - **Usaha:** Sedang. **Risiko:** Memindahkan Refresh dari tombol bulat ke klik status sync perlu tooltip & hover affordance yang jelas agar kebiasaan lama tidak bingung.

3. **Sembunyikan label kategori redundan di dalam kartu saat berada di tab kategori spesifik**
   - **Masalah intuisi sekarang:** Di tab kategori spesifik (mis. tab `"Kerja"`), setiap kartu `1×1` tetap menampilkan teks `"KERJA"` di footer (`ProjectList.tsx:3700`) dan header Catatan (`ProjectList.tsx:3471`), menghabiskan ruang sempit `131px` dan memaksa badge tanggal/subtask berdesakan.
   - **Usulan perubahan:** Tampilkan `projectLabel` di kartu **hanya saat `activeCategory === "all"` atau `"completed"`**. Di tab kategori spesifik, ruang footer `1×1` dipakai penuh oleh progress ring subtask + badge tanggal tanpa terpotong.
   - **Token/komponen `DESIGN.md`:** `card-todo`, `card-note`, `due-badge`.
   - **Usaha:** Kecil. **Risiko:** Hampir nol; mengurangi noise visual secara langsung.

4. **Terapkan kontras Aktif vs Non-Aktif pada Baris Kategori + scroll adaptif**
   - **Masalah intuisi sekarang:** Semua tile kategori saat ini berwarna pastel penuh (`ProjectList.tsx:2784, 2824`) dan hanya dibedakan `opacity-70` vs `ring-2`. Saat `<= 3` proyek, tile dipaksa `flex-1` (~51px bersih) sehingga nama terpotong.
   - **Usulan perubahan:** Ikuti `DESIGN.md:158`: hanya kategori **aktif** yang memakai `{card.<warna>}` penuh; kategori non-aktif memakai `{surface-strong}` + titik warna kecil kategori (8px) + teks `{muted}` (atau `{ink}` saat hover). Selalu gunakan `overflow-x-auto` dengan lebar mengikuti teks (`shrink-0 px-3`) agar nama kategori tidak pernah terpotong walau hanya 2-3 proyek.
   - **Token/komponen `DESIGN.md`:** `category-chip`, `completed-tab`, `{surface-strong}`, `{card.<warna>}`.
   - **Usaha:** Sedang. **Risiko:** Saat drag kartu ke kategori, target drop non-aktif tetap perlu berubah ke warna kategori + border putus-putus agar jelas.

5. **Status tidak hanya warna: ikon eksplisit pada Badge Tanggal, Notch, dan Mode Fokus**
   - **Masalah intuisi sekarang:** `ProjectList.tsx:2080-2108` membedakan `Terlewat` vs `Hari ini` hanya lewat warna pil (`#991b1b` vs `#1e1f22/15`); `StatusBar.tsx:105-111, 155-158` membedakan Offline/Gagal/Tersinkron lewat titik 8px warna saja; `App.tsx:3529` membedakan urgensi notch hanya lewat warna angka (`#f87171`/`#facc15`/`#ecece8`). Ini melanggar `DESIGN.md:193, 282` dan `antislop-human` (*Color-Only Feedback*).
   - **Usulan perubahan:** Tambah ikon 10px bermakna: `!` di badge `Terlewat`, jam/kalender di `Hari ini`/`Besok`, tanda silang/awan putus saat `Offline`, dan strip kecil/ikon bulan pada notch saat Mode Fokus aktif. Pada notch dengan tugas terlewat, tambahkan penanda bentuk (mis. tanda `!` mikro di atas angka) selain warna `status.stuck`.
   - **Token/komponen `DESIGN.md`:** `due-badge` (`{status.stuck/working/live/done}`), `notch`.
   - **Usaha:** Kecil. **Risiko:** Lebar badge bertambah ~12px; aman setelah `projectLabel` disembunyikan di tab kategori (Usulan #3).

6. **Jadikan toggle Mode Quick-Add (`To-Do` / `Catatan`) eksplisit berlabel + tombol bantu `#` / `!`**
   - **Masalah intuisi sekarang:** Tombol mode Quick-Add (`QuickAdd.tsx:489-528`) hanya lingkaran 28px ikon dokumen/centang tanpa label teks; user sering salah kirim Catatan sebagai To-Do (atau sebaliknya). Selain itu, fitur `#kategori`, `!` bintang, dan `Shift+Enter` hanya diketahui lewat placeholder yang hilang begitu user mulai mengetik (`antislop-human`: *Form Field Without a Real Label* / hilangnya petunjuk).
   - **Usulan perubahan:** Ubah tombol mode menjadi pil ringkas berlabel **`To-Do`** / **`Catatan`** (toggle 1 klik) di baris chip atas Quick-Add, bersanding dengan tombol target proyek (`+ Proyek`) dan tombol ikon kecil **`#`** (memicu autocomplete kategori) + **`★`** (toggle fokus hari ini, setara `!`). Tombol kirim di kanan memakai `button-primary` (`{primary}`).
   - **Token/komponen `DESIGN.md`:** `quick-add-bar`, `button-primary` (`{primary}`, `rounded.pill`), `text-input`.
   - **Usaha:** Sedang. **Risiko:** Menambah 1 baris tipis tetap di atas input (~26px); ruang Feed berkurang ~26px saat belum ada chip aktif, tetapi tinggi bar menjadi stabil (tidak loncat-loncat saat chip muncul).

7. **Indikator konten terlipat (`line-clamp-2` / subtask) agar fitur single-click expand terlihat**
   - **Masalah intuisi sekarang:** Single-click pada kartu To-Do/Catatan men-toggle tampilan penuh subtask dan keterangan (`ProjectList.tsx:1696-1733, 3662-3679`), tetapi secara visual kartu yang punya teks terpotong tampak identik dengan kartu biasa (tidak ada affordance).
   - **Usulan perubahan:** Saat kartu memiliki subtask atau `notes` di kartu To-Do, tampilkan chevron kecil `▾`/`▴` di samping progress ring `x/y` (atau teks mini `Lihat detail` / ikon catatan 10px di sebelah judul) yang berputar `180deg` (`motion.fast` 120ms) saat di-expand.
   - **Token/komponen `DESIGN.md`:** `motion.fast` (`120ms`), `card-todo`, `subtask-row`.
   - **Usaha:** Kecil. **Risiko:** Nol regresi pada logika `DOUBLE_CLICK_DEFER_MS` (`300ms`).

8. **Perjelas Empty, Loading, dan Error State dengan aksi pemulihan langsung**
   - **Masalah intuisi sekarang:** Saat `projects.length === 0` (`ProjectList.tsx:3114-3117`), hanya tampil teks `"Klik Sync di atas"` tanpa tombol aksi langsung; saat tab `Completed` kosong (`ProjectList.tsx:3119-3122`), teks datar tanpa konteks; saat error API di `StatusBar.tsx:383-406`, hanya ada tombol tutup `×` tanpa tombol `"Coba lagi"`.
   - **Usulan perubahan:** (a) Empty `projects.length === 0`: tambah tombol `button-primary` **"Sync sekarang"** langsung di dalam empty state (plus tombol **"Login Google"** jika `authExpired`). (b) Empty tab aktif: pertahankan SVG satu warna kartu (`DESIGN.md:225`) + 1 kalimat penyebab + tombol **"Tambah tugas"** (`button-primary`, fokus ke Quick-Add) + 1 baris mikro petunjuk (`"Tips: ketik #kategori atau Ctrl+K"` hanya saat total task = 0 sebagai onboarding ringan tanpa modal). (c) Error banner: tambah tombol **"Coba lagi"** jika `isNetworkError` / sync error.
   - **Token/komponen `DESIGN.md`:** `empty-state`, `button-primary`, `banner` (`{surface-strong}`).
   - **Usaha:** Kecil. **Risiko:** Nol.

9. **Konsistensi sistem ikon (1 gaya stroke/fill seragam, 1 komponen wrapper tipis)**
   - **Masalah intuisi sekarang:** Seluruh ikon adalah inline `<svg>` yang tersebar di 5 file dengan campuran gaya tidak konsisten: `fill="currentColor"` solid tebal (StatusBar, QuickAdd, context menu) bercampur `fill="none" stroke="currentColor" strokeWidth="1.6-2.5"` (CommandPalette search, empty state, resize handle, subtask ring, star outline).
   - **Usulan perubahan:** Pilih satu gaya konsisten yang cocok dengan karakter hangat Clay + rapat monday: **ikon stroke `1.75px` rounded-cap** untuk semua kontrol chrome & aksi, dan **fill solid** hanya untuk state aktif (Bintang aktif, Pin aktif, Checkbox selesai). Kumpulkan ke 1 file `src/components/Icons.tsx` tanpa menambah library eksternal (`ponytail`: nol dependency baru, `DESIGN.md:286`: nol aset jaringan).
   - **Token/komponen `DESIGN.md`:** `icon-button`, `checkbox`.
   - **Usaha:** Sedang. **Risiko:** Rendah; murni refaktor visual SVG.

10. **Pindahkan pemicu `"Atur Layout"` agar mudah ditemukan tanpa memenuhi header**
    - **Masalah intuisi sekarang:** Mode `"Atur Layout"` hanya bisa masuk lewat klik kanan kartu → `"Atur layout..."` (`ProjectList.tsx:3972`) atau `Ctrl+K` → `>Atur Layout` (`App.tsx:3124`). Di luar itu, user tidak tahu ukuran kartu Bento bisa diubah `1×1`-`2×2` atau di-reorder.
    - **Usulan perubahan:** Tambahkan item **"Atur Layout"** di bagian atas daftar aksi default saat `Ctrl+K` dibuka (sudah di posisi #1 di `App.tsx:3122`, tinggal pastikan pemicu `Ctrl+K` terlihat di header via Usulan #2), dan tambahkan tombol kecil ikon grid di pojok kanan **Strip Fokus / sub-header** atau klik kanan area kosong Feed (saat ini `onContextMenu` hanya menempel di kartu, bukan di area kosong `.bento-scroll`).
    - **Token/komponen `DESIGN.md`:** `context-menu`, `command-palette`.
    - **Usaha:** Kecil. **Risiko:** Rendah; pastikan klik kanan di area kosong tidak mengganggu scroll.

---

### Sketsa ASCII Layout Panel `368px` yang Diusulkan

```text
+--------------------------------------------+  <- Panel 368px ({canvas}, r=24, p=12)
| [●] Kam 17 Des  ✓ 3        [🔍] [📌] [✕]  |  <- Header ({surface}, r=16): kiri flex-1,
|     (klik status = sync)   (Ctrl+K) (Pin)  |     kanan 3 tombol 28-32px (Pin={primary})
+--------------------------------------------+
| [Semua] [• Kerja] [• CAD] [• Prib...] [+][✓]|  <- Kategori: aktif={card}, non-aktif=
|  (aktif)  (scroll horizontal adaptif)      |     {surface-strong}+dot; [+][✓] sticky
+--------------------------------------------+
| ★ FOKUS HARI INI                       2/3 |  <- Strip Fokus ({surface}, r=16)
|   ○ • Kirim revisi denah lantai 2       ★  |     maks 3 item, klik lompat ke kartu
|   ○ • Cek BOM struktur baja             ★  |
+--------------------------------------------+
| +----------------------------------------+ |  <- Kartu Catatan 2x1 ({card.lavender},
| | ○  Catatan Rapat Klien          [★][⋯] | |     r=20, p=12, teks {ink}, tanpa border)
| |    Revisi elevasi +0.45m, link:        | |
| |    \\srv\proj\denah_v3.dwg             | |     <- auto-link underline {ink}
| |    +--------------------------------+  | |
| |    | ☑ Kirim PDF   ☐ Update RAB     |  | |     <- subtask-row rgba(10,10,10,0.08)
| |    +--------------------------------+  | |
| |    ◐ 1/2 ▾   [! Terlewat]              | |     <- status pakai ikon + teks
| +----------------------------------------+ |
| +------------------+  +------------------+ |  <- Kartu To-Do 1x1 ({card.peach} /
| | ○  Review mesh   |  | ○  Backup file   | |     {card.mint}, r=16, gap=6/8px)
| |    detail 2 brs  |  |                  | |     <- klik kartu expand detail
| |    ...        ▾  |  |                  | |
| | ◐ 2/3  [⏱ Hari] |  | [📅 Besok]       | |     <- tanpa projectLabel di tab spesifik
| +------------------+  +------------------+ |
+--------------------------------------------+
| [To-Do ⇄] [+ Kerja] [#] [★]   [Besok ×]   |  <- Quick-Add ({surface}, r=16): mode jelas,
| [ Tulis tugas...                  ] [ + ]  |     chip aktif, CTA [+] = {primary} pill
+--------------------------------------------+
```

---

## 4. Pertanyaan Terbuka (Maksimal 6, Urut Dampak)

1. **Pemetaan 6 ID kategori lama ke 8 warna `DESIGN.md` & nasib kartu `teal` gelap:** Apakah tetap memakai 6 ID (`amber, blue, coral, plum, sage, teal`) yang dipetakan ke token `DESIGN.md` dengan `teal` dijadikan pastel terang (`#7ec4b6` / `#73b0a4`, teks `{ink}`), atau langsung memperluas ke 8 ID Clay + percabangan teks putih khusus `teal` gelap?
   - **Rekomendasi:** Pertahankan 6 ID dan jadikan `teal` pastel terang agar nol migrasi `storage.rs`, satu aturan teks `{ink}` di semua kartu, dan `subtask-row` selalu terbaca.
2. **Pengganti `dark.primary` (`#6161ff` -> `#5244e5`):** Karena `#ffffff` di atas `#6161ff` tepat di ambang 4,504:1 (nol margin) dan bentrok dengan `button` 13px, apakah disetujui mengubah `dark.primary` ke `#5244e5` (6,33:1)?
   - **Rekomendasi:** Ya, ganti ke `#5244e5`.
3. **Quick Capture `88px` vs input `40px` (`DESIGN.md:203`):** Apakah tinggi jendela Quick Capture di `window_ctrl.rs:29` dinaikkan dari `88px` ke `100px`, atau input khusus Quick Capture diturunkan ke `32px` agar tetap `88px`?
   - **Rekomendasi:** Turunkan input khusus Quick Capture ke `32px` (tetap `88px`, nol sentuhan ke `window_ctrl.rs`).
4. **Kepadatan Grid (`gap: 8px`, `padding: 12px`, font `13-14px`) di lebar `368px`:** Apakah langsung menerapkan `gap: 8px` + `padding: 12px` sesuai `DESIGN.md` lalu cek visual pada tinggi adaptif F8, atau mengunci kompromi `gap: 6px` + `padding: 10px` (kartu To-Do) sejak awal?
   - **Rekomendasi:** Terapkan `gap: 8px` / `padding: 12px` sesuai `DESIGN.md` dulu pada 1 sesi QA visual; karena berbasis token CSS, mengembalikan ke `6px`/`10px` hanya 2 baris perubahan jika terasa terlalu renggang.
5. **Komposisi 3 tombol Header kanan (Usulan #2):** Apakah setuju menempatkan tombol **Cari (`Ctrl+K`)** di 3 tombol kanan header dan memindahkan aksi **Refresh** ke klik indikator status sync di modul kiri (atau tetap mempertahankan Refresh di kanan dan menaruh pemicu `Ctrl+K` di tempat lain)?
   - **Rekomendasi:** Taruh `Cari (Ctrl+K)`, `Pin`, `Tutup` di kanan, dan jadikan indikator status sync di kiri bisa diklik untuk Refresh (plus tetap ada di `Ctrl+K` dan System Tray).
6. **Lokasi kontrol Tema (Terang / Gelap / Ikuti sistem):** Apakah cukup ditaruh di **Command Palette (`Ctrl+K`) + Submenu System Tray**, atau wajib ada toggle langsung di panel utama?
   - **Rekomendasi:** Cukup di `Ctrl+K` (`>Tema`) + System Tray agar header 368px tidak penuh oleh pengaturan yang jarang diubah.

---

Perbaikan teks terpotong nyata (toast tanpa `max-w`, banner konfirmasi restart, footer kartu `1×1`, scroll kategori `<= 3`) serta fondasi token CSS/font lokal tanpa ubah tampilan siap dieksekusi sekarang. Pemetaan 6 ID warna + nasib `teal` gelap, penggantian `dark.primary`, penyesuaian Quick Capture `88px`, dan komposisi tombol header menunggu keputusanmu dari 6 pertanyaan terbuka di atas. Risiko terbesar adalah regresi interaksi pointer (drag-reorder, swipe, double-click subtask) dan pengukuran tinggi adaptif F8 apabila migrasi `ProjectList.tsx` (4.420 baris) dan `App.tsx` (3.776 baris) tidak dipecah per sub-komponen kecil.
