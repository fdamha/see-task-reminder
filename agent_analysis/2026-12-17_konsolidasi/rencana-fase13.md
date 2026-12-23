# Rencana Step Fase 13 (menunggu persetujuan)

Dasar: laporan konsolidasi + keputusan grill (Q1-Q9, R1-R2). Satu sub-fitur per sesi, satu commit per step. Eksekutor agy tanpa shell; orkestrator menjalankan `cargo test`, `npm test`, `npm run build` di tiap step, membaca diff, lalu commit. Tanpa push/tag/bump versi.

Keputusan terkunci: tab sambung datar (tint 16% Gelap, 13% Terang nanti, garis jangkar 2px, banner di dalam pembungkus feed); TANPA singkatan (chip tetap nama penuh + pastel); chip non-aktif seperti sekarang; tab aktif tanpa ring/underline, auto-scroll ke tab aktif; Fokus di atas kategori (tampil kecuali Mode Atur, kosong = tidak dirender); header Cari/Pin/Tutup + klik sync = Refresh; overlay kartu 1x1 = ★ + ⋯; ikon inline SVG solid; 6 warna (teal pastel); dark primary #5244e5; jarak DESIGN.md dulu; Quick Capture input 32px; tema di Ctrl+K + tray.

| # | Step | File disentuh | Risiko | Level agy | Kriteria selesai |
|---|------|---------------|--------|-----------|------------------|
| 1 | M2 animasi tutup saat blur/klik-luar/hotkey (`sidebar-will-close`, fallback 260ms, debounce tray 320ms) | `window_ctrl.rs`, `lib.rs`, `tauriApi.ts`, `App.tsx`, `tests/frontend-helpers.test.ts` | Tinggi: race fokus CAD, Pin, Quick Capture, jendela tersangkut | 3 (neon medium) | `cargo test` (+test fallback/cancel seq), `npm test`, `npm run build`; QA manual 12 kasus laporan #3 |
| 2 | M1 resize atomik + cegah double-resize F8 | `window_ctrl.rs`, `tauriApi.ts`, `App.tsx` | Tinggi: Win32, jangan melebar ke monitor kanan (urutan pindah/ubah ukuran dipertahankan) | 3 | `cargo test`, build, test; buka/tutup 20x tanpa flicker |
| 3 | K1 Fokus di atas + tab sambung + isScrollableCategories -> deteksi overflow nyata | `ProjectList.tsx`, `App.css`, `App.tsx` (dep F8 starred) | Sedang: drag ke kategori, klik kanan, banner Completed/Mode Atur, DPI 125/150% | 2-3 | build, test; QA 2/4/8 kategori, drag, banner, Fokus 0/1/3 |
| 4a | Header icon-first + Cari + sync=Refresh | `StatusBar.tsx` | Rendah-sedang | 2 | build, test; 368px tanpa teks terpotong |
| 4b | Glyph ukuran kartu + overlay ★/⋯ + ikon mikro | `ProjectList.tsx`, `QuickAdd.tsx` | Sedang (hit-area vs drag) | 2 | build, test; judul 1x1 tak tertutup |
| 5 | M3 koreografi animasi (<=210ms, tanpa scale, stagger 5, ease-exit, box-shadow/bg-position keluar) | `App.css`, `App.tsx`, `ProjectList.tsx` | Sedang: CLOSE_MORPH_DURATION_MS harus sama dgn CSS | 2-3 | build, test; reduced-motion = 0ms |
| 6 | Fase 13 token CSS + font lokal (13.1), tema + persistensi (13.2), migrasi komponen (13.3a-e), pembersihan (13.4) | banyak; dirinci saat sampai | Tinggi (ProjectList besar-besaran) | 2-3 | per step: cargo test, npm test, npm run build; QA visual 2 tema |

Di akhir tiap step: PROGRESS.md diperbarui sebelum commit. Spesifikasi Fase 13 ditulis ke DEVELOPMENT.md di awal step 1 (setelah kamu menyetujui rencana ini). Review akhir per fase: ponytail-review + code-review, reviewer beda keluarga model dari penulis.

Tidak diverifikasi oleh orkestrator: QA visual manual (oleh kamu).
