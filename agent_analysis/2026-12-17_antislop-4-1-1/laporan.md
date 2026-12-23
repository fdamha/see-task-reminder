# Review ulang Fase 12 + 13 — antislop 4.1.1

HEAD saat mulai: 6d3882e (diff 89eb755..6d3882e, tanpa font biner dan lockfile). Antislop terpasang 4.1.1 (installed_plugins.json, plugin.json, cache 4.1.1).
Reviewer: 3 subagent Claude Sonnet read-only (A Fase 12, B UI/tema, C Rust). Tidak ada kode diubah, tidak ada commit.
Sudah diperbaiki sesi lain, tidak dilaporkan: P1 (77092b0), P2/P3 (c3c0af1, e3d86ea, 6d3882e), P4/P5 (8bcd639), P6 (1a03be7, b3fce54), P7 (452c267), P8 (59e4fbd).

Status validasi: [V] = orkestrator cek ke kode; [R] = klaim reviewer, belum dicek ulang.

## Important

1. [V] Keterangan subtask yatim terhapus saat edit judul. `src/lib/tauriApi.ts:1541` menyembunyikan notes bila `parentId` terisi, tetapi kartu top-level memanggil `commitInlineEdit(task, true)` (`src/components/ProjectList.tsx:3744`, `:3851`), jadi `buildInlineEditPatch` (`tauriApi.ts:1564-1567`) mengirim `{notes:""}`. Skenario: subtask yang induknya tidak ada di `tasks` dirender sebagai kartu (ProjectList.tsx:955-962), double-click, ubah judul, notes hilang. Saran: turunkan `unified` dari `!task.parentId` di dalam `commitInlineEdit`; tambah tes. Eksekutor: L1.
2. [V] Toast terpotong tanpa elipsis. `src/App.tsx:4183` memakai `fade-text` (`App.css:656`, nowrap + overflow hidden); toast `pointer-events-none` dan auto-hilang, jadi alasan error (`App.tsx:2738`, `3039`, `3091`, `3117`) tidak terbaca. Saran: hapus `fade-text` pada toast, pakai `whitespace-normal line-clamp-2`. L1.
3. [V nilai warna, R angka] Kontras banner error tema Terang. `StatusBar.tsx:433`, `:464`: teks `st-stuck` #b3321f di atas `tint-danger-deep` #f2c4bd (`App.css:137`, `:145`) = sekitar 3,95:1 (<4,5), teks 11px; hover "Buang" 4,33:1. Kontrak token sendiri membatasi st-stuck hanya di atas surface/canvas. Saran: terangkan `--tint-danger-deep` Terang ke ~#f8d9d4 (4,68:1) atau gelapkan teks. L1.
4. [R] Nama aksesibel tombol sinkron. `StatusBar.tsx:~151-160`: `aria-label` tetap menimpa teks status ("Offline (2)", "Gagal (3)"); synced/local/syncing tanpa teks, hanya ikon/warna. Saran: aria-label dinamis atau `sr-only`. L2.
5. [V sebagian] Target klik di bawah 32px (DESIGN.md:264). `ProjectList.tsx:2964-2969` checkbox Fokus h-3.5 w-3.5 (14px) tanpa hit-area tambahan, `bg-ink/15` hampir tak terlihat sebelum hover; juga `:2985` (16px), `:1855` (12px visual), `:2088`, `:2140` (20px). Saran: `after:absolute after:-inset-1.5` + border hairline. L2.

## Pre-existing

6. [R] `window_ctrl.rs:66` `debug_tray_log` membuka dan menulis file di tiap panggilan (35 titik, termasuk jalur blur dan close baru), sinkron di main thread, aktif di build rilis (batas 1 MB sudah di P1). Saran: gate `cfg(debug_assertions)` atau env var. L1.

## Nit

- [R] `window_ctrl.rs:798` komentar clamp salah tempat (`apply_physical_rect` tidak meng-clamp). L1.
- [R, perlu cek maksud] `window_ctrl.rs:1180-1190` `toggle_sidebar_inner` selalu `Ok(false)` setelah `request_animated_close`, walau close bisa ditolak (`begin_pending_close` None). Saran: kembalikan `Ok(state.is_open())`. L1.
- [R] `window_ctrl.rs:1673-1681` `let _ = apply_theme_mode(...)` menelan error; centang tray tidak sinkron bila simpan gagal. Log lalu `sync_tray_theme_checkmarks`. L1.
- [R] `window_ctrl.rs:737-760` guard ganda `ease_out_cubic`/`tween_height`/`should_animate_panel_height`; `Option<bool> == Some(true)`. Sederhanakan. L1.
- [R] `window_ctrl.rs:319` `defer_height_during_close` menyimpan tinggi tanpa clamp; `cancel_animated_collapse` (`:2103-2112`) membandingkan mentah vs clamp, memicu `set_panel_height_inner` sia-sia. L1.
- [R] `window_ctrl.rs:172-180`, `238-247` `tray_theme_items` tuple 3 + `cfg(test)` ganda; pakai array/struct. L1.
- [R] `storage.rs:1109-1128` validasi tema ganda, tiga helper untuk 3 nilai. L1.
- [R] `models.rs:128-185` `impl Default for AppCache` manual 15 field demi `theme_mode`. Boleh dibiarkan. L1.
- [R] `StatusBar.tsx:~357`, `~382` banner "Sesi Google habis" dan "Update siap" netral (`bg-surface-strong`), padahal `role="alert"` memblokir sinkron. L2.
- [R] `StatusBar.tsx:~118-127` `authExpired` memaksa `text-st-warn` pada ikon centang; menyesatkan. L2.
- [R] `App.css:238` `.notch-dragging` `#25282e` sisa palet lama (notch kini #0a0a0a/#222). L1.
- [R] CSS mati: `.fade-x`, `.fade-x-both`, keyframes `fade-edge-20`/`fade-edge-both-20`, selektor `:not(.fade-x)...` di `App.css:665`; `.dark-bento-panel` dipakai di dua tema (ganti `.bento-panel`). L1.
- [R] Copy: `ProjectList.tsx:3123-3124` "Completed Task" (Inggris); `:3174` "Bersihkan Semua" vs `:3166` "Auto-hapus"; menu konteks Title Case vs title sentence case; `QuickAdd.tsx:578-580` placeholder terlalu telegram, petunjuk Shift+Enter hilang; `StatusBar.tsx:~360` "Klik lagi" ambigu; `App.tsx:3780` glyph `×` vs SVG di QuickAdd (3 salinan path, jadikan `CloseIcon`). L1.
- [R] Deviasi DESIGN.md: focus ring `var(--ink)` (App.css:175-178, DESIGN.md:119), Pin aktif #f4d18c (`StatusBar.tsx:~299`), CTA `bg-ink` bukan primary (`App.tsx:3819`). Catat di DESIGN.md bila keputusan kontrak menang. L1.
- [R] `CommandPalette.tsx:248`, `:256` `fade-text` tanpa `title`/elipsis. L1.
- [R] Hex tidak terpetakan sesuai kontrak: `ProjectList.tsx:1445`, `:1461`, `:3563`, `:3566`. Catat saja.
- [R] Tes `tests/frontend-helpers.test.ts`: dua `describe` untuk `getLayoutToLockOnTaskChange`, format tidak Prettier, celah kasus (notes null/whitespace, layout tab lain, kasus yatim no.1). L1.
- [R] `ProjectList.tsx:3395-3397` aturan lebar default `isNote ? 2 : 1` diduplikasi di tab completed; pakai `getEffectiveCardLayout`. `pendingExpandTaskIdRef` (`:562`, `:1816`) hampir mati. `tauriApi.ts:1538` judul bernewline dapat memicu patch tak diinginkan. L1.
- [R, luar area C] `storage.rs:1154` `save_cache` menimpa seluruh `cache.json`; tema bisa kembali ke nilai lama bila `cacheRef` basi setelah ganti tema lewat tray. Reviewer lihat `App.tsx:533-545` sudah menyinkronkan; perlu dipastikan alur `theme-mode-changed`. L2.

## Beda dengan review sebelumnya

Tidak bisa dipastikan: laporan review pertama (antislop lama, 3.2.30 ada di cache) tidak saya baca dan reviewer tidak dibandingkan. Yang bisa dikatakan: temuan kontras tema Terang pada tint, teks UI terpotong (fade-text) tanpa jalan baca, nama aksesibel, target klik, dan konsistensi copy Indonesia muncul dari aturan antislop-ui / antislop-copywriting / antislop-layoutmobile 4.1.1. Reviewer B hanya membaca ringkasan antislop-ui, antislop, antislop-copywriting; antislop-human dan antislop-layoutmobile tidak dibaca. Reviewer A dan C menerapkan kriteria antislop-code, ponytail-review, dan code-review secara manual, tidak lewat Skill tool.

## Tidak dicek

- Tampilan visual nyata (hover/active, reflow pada lebar ~368px, fade tepi, `animation-timeline` di WebView2).
- Tool kontras MCP tidak tersedia; kontras dihitung skrip WCAG reviewer B.
- Output `cargo clippy` hanya sebagian (terpotong head -80; peringatan terlihat semuanya kode lama).
- Sebagian besar temuan [R] belum diverifikasi ulang orkestrator.
- Aturan antislop-human (fokus, state) belum diterapkan menyeluruh.

## Perbaikan berurutan (siap jadi brief eksekusi)

1. L1: subtask yatim, turunkan `unified` dari `!task.parentId` di `commitInlineEdit` + tes (temuan 1 dan celah tes).
2. L1: toast, ganti `fade-text` jadi `whitespace-normal line-clamp-2` (temuan 2); tambah `title` di CommandPalette.
3. L1: kontras banner error Terang, sesuaikan `--tint-danger-deep` dan cek ulang tint lain di Terang (temuan 3, pakai tool kontras).
4. L2: aria-label dinamis tombol sinkron + state netral/auth di StatusBar (temuan 4 dan nit banner/authExpired).
5. L2: hit-area >=32px untuk checkbox Fokus, lepas bintang, centang subtask, bintang/menu kartu (temuan 5).
6. L1: copy Indonesia (placeholder QuickAdd, "Completed Task", Title Case, "Klik lagi", CloseIcon).
7. L1: bersihkan CSS mati, `.notch-dragging`, ganti nama `.dark-bento-panel`.
8. L1: Rust, gate `debug_tray_log`, perbaiki komentar `:798`, `toggle_sidebar_inner`, log error tema tray, sederhanakan guard tween.
9. L2: pastikan sinkron `cacheRef` setelah tema berubah dari tray.
10. L1: rapikan tes dan catat deviasi DESIGN.md.
