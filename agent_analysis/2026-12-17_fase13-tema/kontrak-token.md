# Kontrak Token & Tema Fase 13 (13.1-13.4) — dipakai semua eksekutor paralel

Prinsip: **Gelap = nilai sekarang (zero visual diff)**; **Terang = DESIGN.md**. Kartu pastel (6 warna kategori) dan teks di atasnya (`#1e1f22`) sama di kedua tema. Notch TETAP hex tetap (`#0a0a0a`, angka `#f5f1e8`) di kedua tema; jangan ditokenkan.
Tema diterapkan lewat atribut `data-theme="light"|"dark"` di `<html>` (hasil resolve dari mode system/light/dark). Default `:root` = nilai Gelap; `:root[data-theme="light"]` menimpa.

## Peran warna (nama CSS var → kelas Tailwind via `@theme inline`, mis. `bg-canvas`, `text-ink`, `border-hairline`, `ring-ink`, `bg-ink/10`)
| Peran (--var / kelas) | Gelap | Terang | Pengganti hex lama |
|---|---|---|---|
| canvas | #16171a | #fffaf0 | #16171a (lantai panel, latar tombol di atas pastel yang gelap bila itu "lantai") |
| surface | #202226 | #faf5e8 | #202226, #1d1f23, #25282e, #2a2d35 |
| popover | #27292e | #fffdf7 | #27292e (menu, popover, palet) |
| surface-strong | #2e3138 | #f0ead8 | #2e3138, #2b2e35, #2d3038, #323640, #333740 |
| surface-hover | #353840 | #e8e1cc | #353840, #3b3f48, #434856, #444854 |
| surface-press | #464b55 | #ddd5bd | #464b55 |
| hairline | rgba(255,255,255,.10) | #e0d9c6 | border-white/10, border-white/[0.1] |
| hairline-soft | rgba(255,255,255,.06) | #ece6d6 | border-white/[0.06], border-white/5 |
| ink | #ecece8 | #0a0a0a | #ecece8 (teks utama, ring/outline fokus) |
| body | #cfd4dc | #3a3a3a | #cfd4dc |
| muted | #b4b8c2 | #595959 | #b4b8c2 |
| muted-2 | #9ea3ae | #5f5f5f | #9ea3ae, #8e939f |
| faint | #7c818d | #737373 | #7c818d (hanya dekoratif) |
| on-card | #1e1f22 | #1e1f22 | #1e1f22 (teks/ikon/overlay gelap DI ATAS kartu/chip/tab pastel; sama kedua tema) |
| primary | #5244e5 | #5a4bf0 | (baru) aksi utama; on-primary #ffffff |
| primary-pressed | #4337c4 | #4a3dd0 | |
| scrim | rgba(0,0,0,.5) | rgba(10,10,10,.32) | overlay penghalang |
| st-stuck | #f3b9aa | #b3321f | warna TEKS/ikon status terlewat di atas surface/canvas (bukan di atas pastel) |
| st-warn | #f4d18c | #7a5800 | teks/ikon hari ini / peringatan di atas surface |
| st-ok | #9ec97f | #2a5c4e | teks/ikon sukses/tersinkron |
| st-info | #b7d4f6 | #1f5f99 | teks/ikon sync berjalan/info |
| st-danger | #fca5a5 | #b91c1c | teks/ikon hapus/bahaya |
| tint-info | #0f2942 | #e3eefb | latar banner info |
| tint-danger | #3e2226 | #fbe3df | latar banner/tombol bahaya lembut |
| tint-danger-strong | #522d32 | #f6cfc9 | |
| tint-danger-deep | #2a191b | #f2c4bd | |

Token lain di :root (bukan warna): `--tab-tint-alpha` (Gelap 64%, Terang 55%; gradasi 88px solid di atas), `--feed-base-alpha` (Gelap 14%, Terang 12%), serta token motion yang sudah ada. Feed base di CSS: `color-mix(in srgb, var(--active-tab-bg) var(--feed-base-alpha), var(--canvas))`.

## Aturan migrasi
- Hex yang TETAP hex (tema-independen): pastel isian dengan teks `on-card` di atasnya (#f4d18c, #d9e3ac, #f3b9aa, #b7d4f6, #a7e3d6, #ecc474, #f4bdd3, #fae0eb, #cfd4dc BILA dipakai sebagai latar tab Completed, warna kategori/`PROJECT_COLOR_HEX`), merah isian #991b1b/#b91c1c dengan teks putih, #38bdf8/#facc15 bila isian, notch.
- Pastel yang dipakai sebagai TEKS/ikon/dot di atas surface gelap → token `st-*` sesuai makna.
- `white/N` dan `black/N` sebagai lapisan chrome → `ink/N` (hover/overlay) atau `hairline`.
- Hex yang tidak ada di tabel dan tidak jelas perannya: BIARKAN, dan catat di jawaban akhir ("tidak terpetakan: file:baris hex konteks") — jangan mengarang token baru.
- Komponen TIDAK boleh menambah warna baru; jangan mengubah struktur/perilaku; warna kartu tetap dari tauriApi.
- Kontras: teks `ink/body/muted` di atas `canvas/surface/popover/surface-strong` ≥ 4.5:1 di kedua tema; `faint` hanya dekoratif.
- Tailwind v4: gunakan kelas semantik (`bg-surface`, `text-muted`, `border-hairline`, `ring-ink`, `outline-ink`, `bg-ink/10`, `focus-visible:outline-ink`). Token didefinisikan di `src/App.css` (blok `@theme inline { --color-canvas: var(--canvas); ... }`) oleh agen A.

## Kontrak IPC tema (Rust ↔ frontend)
- Cache: field `themeMode` (serde camelCase) bernilai "system"|"light"|"dark"; hilang/invalid = "system" (`#[serde(default)]`, cache lama tetap termuat).
- Command Rust `set_theme_mode(mode: String) -> Result<(), String>`: validasi, simpan di cache.json, perbarui centang menu tray, emit event `theme-mode-changed` (payload string mode) ke webview utama.
- Tray: submenu "Tema" berisi "Ikuti sistem", "Terang", "Gelap" (item bercentang untuk mode aktif); klik = jalur yang sama dengan set_theme_mode.
- Frontend (`tauriApi.ts`): `type ThemeMode`, `THEME_MODES`, `normalizeThemeMode(raw)`, `resolveTheme(mode, systemPrefersDark)`, `setThemeMode(mode)`, `onThemeModeChanged(cb)`. `App.tsx` menerapkan `document.documentElement.dataset.theme` + `style.colorScheme`, mendengar `matchMedia('(prefers-color-scheme: dark)')` bila mode system, menyimpan hint ke `localStorage` kunci `see-theme-mode`; `index.html` punya skrip inline kecil sebelum paint yang membaca hint itu (anti-flash). Command palette: tiga aksi "Tema: Ikuti sistem / Terang / Gelap".
