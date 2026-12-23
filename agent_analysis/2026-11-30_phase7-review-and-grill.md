# Analisis Agen — Review Fase 7 & Grill Fitur Baru

- **Tanggal:** 2026-11-30
- **Jenis sesi:** Diskusi / second opinion (tanpa perubahan kode)
- **Basis:** commit `380c1f9` (Fase 6 selesai, 49 Rust tests + 10 JS tests), spec Fase 7 yang belum di-commit di `DEVELOPMENT.md` / `PROGRESS.md`
- **Status:** Keputusan terkunci lewat `/grill-me`. **Belum** dipindahkan ke `DEVELOPMENT.md`.

---

## 1. Perbaikan Teknis pada Spec Fase 7

### 7.1 — Fokus, klik luar, Esc

| # | Celah | Perbaikan |
|---|---|---|
| 1 | HWND aplikasi sebelumnya terlambat ditangkap: klik notch/Peek sudah mengaktifkan sidebar sebelum `GetForegroundWindow` dipanggil. | `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT \| WINEVENT_SKIPOWNPROCESS)` mencatat HWND asing terakhir (bukan input hook, tanpa polling). Abaikan window shell/taskbar. |
| 2 | `SW_HIDE` → `SW_SHOWNOACTIVATE` tidak menjamin fokus kembali ke CAD (Windows memilih window berikutnya sendiri, bisa berkedip). | Hapus opsi itu. Pakai `SetForegroundWindow(prev)` hanya jika foreground masih milik sidebar dan `IsWindow(prev)`, setelah `is_open = false`. Jalur blur tidak me-restore. |
| 3 | CAD berjalan "as Administrator": UIPI kemungkinan membuat `GetAsyncKeyState` mengembalikan 0. | Wajib dites manual. Jangan jalankan sidebar sebagai admin hanya demi ini. |
| 4 | Polling 50ms bisa melewatkan tap pen/touchpad. | Interval 30ms; jangan andalkan bit LSB. |
| 5 | Cek berbasis rect salah untuk menu klik kanan bawaan WebView2 / popup IME yang keluar batas panel. | Cegah `contextmenu` bawaan, atau cek pemilik window di bawah kursor. |
| 6 | Klik tray: poll menutup saat mouse-down, tray membuka lagi saat mouse-up (> debounce 250ms). | Kecualikan area taskbar/tray, atau perpanjang debounce sampai tombol dilepas. |
| 7 | Gap transparan 10px adalah bagian window sidebar: klik di sana mencuri fokus dan tidak tembus ke CAD. | Handler klik gap juga me-restore fokus. Klaim "tanpa memblokir klik" tidak berlaku di gap. |
| 8 | Draft hilang: `QuickAdd` menyimpan teks di state lokal dan di-unmount saat panel collapse. | Angkat draft ke `App.tsx` (lihat F1). |
| 9 | Esc tembus beberapa lapis: menu memakai listener `window` sendiri. | Satu handler pusat atau capture + `stopPropagation`. Abaikan `isComposing` dan `repeat`. |

### 7.2 — Inline edit & antrean offline

- **ID basi:** sync saat editor terbuka menukar `offline-*` → ID asli, kartu remount, draft hilang, simpan ke ID lama. Tunda sync selama editor terbuka (seperti `hasPendingComplete`).
- **`update_task` wajib memegang `sync_lock()`**, agar tidak mengubah `CreateTask` yang sedang di-flush (`remove_offline_op` gagal cocok → duplikat).
- **Tempat yang tidak ditangkap compiler:** remap queue di `google_api.rs` (`flush_offline_queue_with`, cabang `_ => {}`) dan `enqueue_delete` (`matches!`) harus ditambah `UpdateTask` manual. Juga `remap_offline_op_ids` dan `apply_pending_offline_ops`.
- **Antrean macet:** error selain network/auth/404 menghentikan flush permanen. Ditangani F10 + `maxLength` (judul 1024, notes 8192).
- **Jangan pakai `parseNoteQuickAdd` untuk edit** (memotong judul 4–5 kata). Edit: baris 1 = judul, sisanya = notes.
- **Semantik `notes`:** `None` = jangan sentuh, `""` = hapus (Note → To-Do). Jangan kirim `status`. 404 saat edit online: hapus lokal + beri tahu.
- **Konflik double-click subtask:** judul subtask ada di dalam tombol toggle → double-click = 2× toggle. Pisahkan: lingkaran = toggle, judul = edit.
- **Auto-link:** `stopPropagation` pada `click` tidak menahan `dblclick`; handler dblclick abaikan target `a, button, input, textarea`. Membuka browser memicu blur → panel tertutup (wajar).
- **Blur editor:** simpan jika berubah; hanya `Esc` yang membuang.
- **Scroll kategori:** `overflow-x-auto` + Completed di luar area scroll sudah ada; tinggal `onWheel` (`scrollLeft += deltaY`). Samakan ambang (kode `> 3`, spec `> 4`).

### Temuan struktural (dasar pemilihan fitur)
1. Semua state UI di-unmount saat collapse (cabang notch di `App.tsx`).
2. Satu op yang ditolak server menghentikan seluruh antrean offline.
3. Satu-satunya akses adalah membuka panel penuh; belum ada jalur input cepat.

---

## 2. Keputusan Grill (Terkunci)

| ID | Keputusan |
|---|---|
| Q1 | Semua 10 fitur masuk Fase 7.x sebelum Fase 8 (build menunggu). |
| Q2 | Draft hanya di memori (`App.tsx`), tidak tahan restart. |
| Q3 | Op yang ditolak dipindah ke `failed_ops`; antrean lanjut. |
| Q4 | `UpdateTask` punya field opsional `title`, `notes`, `due` sejak awal. |
| Q5 | Mode Fokus: manual dari tray + otomatis saat fullscreen/presentasi. |
| Q6 | Satu hotkey baru untuk capture, prefill clipboard. |
| Q7 | Notch: geser vertikal saja (tanpa pindah monitor). |
| Q8 | Pengguna mengubah OAuth consent ke *In production* sendiri sebelum Fase 8. |
| Q9 | Pembagian sub-fase 7.1–7.5 (lihat Bagian 4). |
| Q10 | Draft mencakup Quick-Add + inline edit (bukan input subtask). |
| Q11 | Mode Fokus: *1 jam* / *Sampai dimatikan*. |
| Q12 | Snooze: Hari ini / Besok / Senin depan / Tanpa tanggal; bukan subtask. |
| Q13 | Path link hanya reveal di Explorer. |
| Q14 | "Gagal" = HTTP 400/403/413/422; banner tanpa layar detail per-op. |
| Q15 | `Alt+Shift+N`, bar 1 baris, default To-Do, clipboard ≤ 500 karakter terseleksi. |
| Q16 | Token tanggal di akhir baris 1, To-Do saja, dengan pill. |
| Q17 | Titik berdenyut di angka notch untuk perubahan dari luar (HP/browser/perangkat lain). |
| Q19 | Titik ditambahkan di samping warna urgensi, bukan menggantikan. |
| Q20 | Titik hilang saat panel dibuka (termasuk Peek); kartu berubah disorot. |
| Q21 | Deteksi lewat selisih snapshot sebelum/sesudah sync; penghapusan tidak dihitung. |
| Q22/Q24 | Notch digeser bebas vertikal, batas 15% atas & bawah work-area, rasio 0–1 di `cache.json`. |
| Q23/Q27 | Tinggi panel ikut isi: min 320px, maks 80% work-area, tetap di tengah, tidak ikut posisi notch. |
| Q25 | Geser: tahan klik kiri ±400ms lalu drag; tray hanya *Reset posisi notch*. |
| Q26 | Posisi disimpan saat mouse dilepas; hover-peek & Mode Fokus diabaikan selama drag. |
| Q28 | Tinggi dihitung ulang hanya saat buka panel & ganti tab. |
| Q29 | Frontend ukur konten → `set_panel_height` (via `tauriApi.ts`); Rust pegang batas min/maks. |
| Q30 | Bar Quick Capture sejajar posisi notch, lebar 368px, digeser masuk work-area bila perlu. |
| Q31 | Selama Mode Fokus, titik perubahan tampil diam (tanpa animasi). |
| Q32 | Item Quick Capture yang ditolak tetap tampil dengan tanda "gagal sinkron" sampai Coba lagi/Buang. |

---

## 3. Spesifikasi 10 Fitur Baru

### F1 — Draft yang tidak hilang
- State teks Quick-Add dan inline edit (`taskId` + teks) dipindah ke `App.tsx`, diteruskan via props.
- Jika task inline edit hilang setelah sync → draft dibuang + toast.
- Hanya memori; input subtask tidak disimpan.
- Aturan anti stuck-focus disederhanakan: auto-close ditahan hanya saat mengetik < 1.5s (`TYPING_GRACE_MS`) atau draft non-kosong.

### F2 + F3 — Quick Capture + Clipboard
- Hotkey global `Alt+Shift+N` (gagal register tidak menghentikan startup, seperti `Alt+Shift+T`).
- Bar satu baris, lebar 368px, sejajar Y notch, digeser masuk work-area.
- Default mode To-Do, target list terakhir (`lastUsedProjectId`).
- Prefill clipboard hanya jika teks ≤ 500 karakter, langsung terseleksi.
- `Enter` kirim, `Esc` batal; keduanya me-restore fokus ke aplikasi sebelumnya.
- Clipboard hanya dibaca saat hotkey ditekan.

### F4 — Snooze
- Menu klik kanan: *Hari ini*, *Besok*, *Senin depan*, *Tanpa tanggal*.
- Kartu To-Do & Catatan, bukan subtask.
- Memakai `update_task` dengan field `due`.

### F5 — Token tanggal di Quick-Add
- Mode To-Do saja; dikenali hanya di akhir baris pertama.
- Kosakata: `hari ini`, `besok`, `lusa`, `+N`, `senin`–`minggu` (kemunculan berikutnya), `tgl N`.
- Pill tanggal tampil sebelum dikirim; klik pill untuk membatalkan token.
- Parser murni di `tauriApi.ts` + unit test.

### F6 — Path file sebagai link
- Dikenali: `X:\...` dan `\\server\...`; path berspasi hanya jika dikutip.
- Aksi hanya *reveal* di Explorer (`revealItemInDir`, `tauri-plugin-opener`). Tidak pernah membuka/menjalankan file.

### F7 — Badge urgensi + titik perubahan
- Warna angka: merah = ada terlewat, kuning = ada due hari ini, netral = lainnya.
- Titik kecil berdenyut di sudut angka saat sync membawa task baru atau perubahan `title`/`notes`/`due`/`completed` dari luar.
- Perubahan dari app sendiri tidak memicu (sudah ada di cache sebelum sync). Penghapusan dari luar tidak memicu.
- Titik hilang saat panel dibuka (termasuk Peek); kartu yang berubah disorot singkat (mekanisme `recentAddedTaskId`).
- `prefers-reduced-motion` dan Mode Fokus → titik diam.

### F8 — Posisi notch + tinggi panel adaptif
- Geser vertikal bebas; tahan klik kiri ±400ms → hover-timer dibatalkan, tampilan grip → drag.
- Batas pusat notch: 15% dari atas dan bawah work-area (work-area sudah tidak termasuk taskbar).
- Disimpan sebagai rasio 0–1 di `cache.json` saat mouse dilepas; tray: *Reset posisi notch*.
- Panel terbuka tetap di tengah vertikal; tinggi ikut isi (min 320px, maks 80% work-area, scroll internal di atasnya).
- Tinggi dihitung ulang saat panel dibuka dan saat ganti tab; frontend kirim ke `set_panel_height`, Rust menegakkan batas.

### F9 — Mode Fokus
- Tray: *1 jam* / *Sampai dimatikan*; otomatis saat fullscreen/presentasi (`SHQueryUserNotificationState`).
- Saat aktif: hover-peek & popup Wake mati, notch redup, hotkey & klik notch tetap berfungsi.
- Flag `AtomicBool` di `WindowCtrlState`.

### F10 — Antrean gagal yang bisa ditindaklanjuti
- HTTP 400/403/413/422 (bukan auth/404/network) → op dipindah ke `failed_ops` di cache; antrean lanjut.
- Banner `StatusBar`: "N perubahan gagal" → *Coba lagi* / *Buang*.
- Item lokal tetap tampil dengan tanda "gagal sinkron" sampai diputuskan.
- `maxLength` di input: judul 1024, notes 8192.

### Langkah manual
- OAuth consent screen → *In production* (pemakaian pribadi), menghapus login ulang 7 hari. Layar "unverified app" muncul sekali.

---

## 4. Roadmap Revisi (Usulan untuk `DEVELOPMENT.md`)

| Sub-fase | Isi |
|---|---|
| **7.1** | Klik luar (poll 30ms + perbaikan tabel 7.1), restore fokus CAD via `SetWinEventHook` + `SetForegroundWindow`, Esc bertingkat dengan handler pusat · F1 Draft · F9 Mode Fokus |
| **7.2** | Inline edit + `UpdateTask {title?, notes?, due?}` · F4 Snooze · Auto-link URL · F6 Path link · scroll kategori (`onWheel`) |
| **7.3** | F10 Antrean gagal + `maxLength` |
| **7.4** | F2+F3 Quick Capture/Clipboard · F5 Token tanggal |
| **7.5** | F7 Badge urgensi + titik perubahan · F8 Geser notch + tinggi panel adaptif |
| **Manual** | OAuth → *In production* |
| **8** | `npm run tauri build` + `shell:startup` |

---

## 5. Dipertimbangkan & Ditolak
- **Polling klik luar ditunda** (opsi pemangkasan) — ditolak implisit; tetap masuk 7.1 dengan perbaikan.
- **Panel kalender** — sudah dihapus di Fase 6.
- **Notifikasi toast deadline** — Google Tasks tanpa jam.
- **Drag-and-drop urutan kartu** — API `move` memperumit antrean offline.
- **Pencarian** — tunda sampai task aktif rutin > ~40.
- **Notch pindah monitor** — kasus tepi banyak, manfaat belum pasti.
- **3 posisi notch tetap** — diganti geser bebas dengan batas.

---

## 6. Risiko & Yang Belum Diverifikasi
- Tidak ada build/test dijalankan selama sesi ini.
- Perilaku UIPI (`GetAsyncKeyState` terhadap CAD elevated), popup WebView2 di luar rect, batas karakter Google Tasks, `SHQueryUserNotificationState`, dan status OAuth *In production* berasal dari pengetahuan platform, belum diuji di mesin ini.
- Target RAM 25–40 MB kemungkinan sulit dicapai karena proses WebView2; ukur build release sebelum Fase 8 (opsi: `MemoryUsageTargetLevel = Low` saat collapsed).
