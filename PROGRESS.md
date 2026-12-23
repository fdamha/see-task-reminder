# PROGRESS.md — Cross-Agent Handoff

Keep this file short (status + next step). Move finished history to [`PROGRESS_ARCHIVE.md`](PROGRESS_ARCHIVE.md).

## Current Status

- **Rilis terbaru: v0.7.0** (native, 2026-12-22, PR #3): nama "See" + ikon baru, scope `calendar.readonly` dihapus, exe `See.exe`, installer `See_<versi>_x64-setup.exe`. `cargo test --release` lulus (core 88, native 85, 1 diabaikan).
- **Fase aktif:** Phase 15 (native Direct2D), 15.1–15.7 dirilis; Fase 16 (nama + ikon) masuk v0.7.0. App Tauri berhenti di v0.5.0.
- **Halaman beranda + privasi:** live di https://fdamha.github.io/see-task-reminder/ (branch `gh-pages`, desain ulang commit d9b8efc). Meta tag Search Console jangan dihapus. Sumber: `agent_analysis/2026-12-23_todoist-referensi/contoh.py` (`--publish`); `build.py` lama hanya untuk `privacy.html`. Sumber halaman belum di-commit.

## Next

- [ ] User memperbarui laptop ke v0.7.0 dan cek ikon di taskbar (gelap dan terang).
- [ ] Hapus teks Calendar di halaman `gh-pages` dan scope Calendar di Data Access Google Cloud.
- [ ] Verifikasi branding Google: tugas terjadwal `see-verifikasi-dan-build` (2026-12-24 01:00).

## Masih terbuka

- Belum dipastikan: update dari dalam app sampai hidup lagi, notifikasi versi baru, SmartScreen, autostart setelah restart.
- Belum dicek visual: menu tray/autostart, Quick Capture, animasi pindah tab, popover snooze, Atur Tata Letak, setelan "Klik" buka panel.
- Temuan review 2026-12-22 "dilaporkan, belum diubah" (lihat arsip); kedipan saat Urungkan bertabrakan dengan sync; bintang dari quick add belum bisa diurungkan; ganti nama kategori belum dicoba ke Google asli; IME belum diuji; pemilih monitor ditunda.
- Halaman browser setelah login masih menyebut "See Task" (`core/src/google_auth.rs`).
- Ukur memori harian dengan akun asli (user).

## Handoff Log

Tambahkan entri pendek di atas; yang lama pindah ke arsip.

- **2026-12-23:** Audit instruksi: `AGENTS.md` aturan 1 diperbarui (app native yang dirilis, Tauri berhenti di v0.5.0). Tidak ada perubahan kode.
- **2026-12-23:** Merapikan catatan: riwayat dipindah ke `PROGRESS_ARCHIVE.md`, `AGENTS.md`/`CLAUDE.md` diperbarui. Tidak ada perubahan kode.
