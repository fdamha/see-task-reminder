# Analisa Desain: Kantilever Tepi untuk Seluruh Keadaan Notch

## 1. Ukuran & Warna Asli Aplikasi (Wajib Dipertahankan)
- **Notch asli (`ui.rs`, `notch/mod.rs`)**: lebar `22px`, badan `116px`, dua fillet cekung `14px` atas & bawah (total `144px`), radius sudut kiri `14px`, latar `#0a0a0a` (mode fokus alpha `0.45`). Isi: ikon `14px` di `top+13` (Catatan `#f5f1e8`; Jam `#facc15` saat deadline), angka 2 digit 11pt (`#f87171` terlewat, `#facc15` hari ini, `#f5f1e8` lainnya), pil bawah `10×4px` radius 2 (`#f5f1e8` alpha `0.35`).
- **Panel asli (`ui.rs`, `theme.rs`, `panel-asli.png`)**: lebar `368px` (`WIN_W=384px`, `PANEL_X=16px`, pad `10px`), radius kiri `24px`, fillet kanan `14px`. Warna gelap: canvas `#16171a`, surface `#202226`, surface_strong `#2e3138`, surface_hover `#353840`, garis `#ffffff` 10%, teks `#ecece8` / muted `#b4b8c2`. Aksen: deadline `#facc15` (notch) & `#f4d18c` (panel), mendesak `#f87171` / `#fca5a5`, selesai `#9ec97f`, kartu pastel proyek (`#b7d4f6`, `#f0c873`, `#f3b9aa`). Huruf: Poppins/Inter (fallback Segoe UI).

## 2. Bentuk Tiap Keadaan (Koordinat Kanvas `680×380`, Tepi Kanan `xR=680`, Tengah `yc=190`)
Semua bentuk menempel rata di `xR=680` dengan fillet cekung `14px` atas & bawah (`xL = 680 - w`).

| Kode | Keadaan | Ukuran & Koordinat (`xL..680, y1..y2`) | Radius & Warna Utama | Isi Utama |
| --- | --- | --- | --- | --- |
| **A1** | Tenang | `22×116` (`658..680, 132..248`) | `r=14`, `#0a0a0a` | Ikon catatan, angka 2 digit, pil bawah |
| **A2** | Waktunya | Utama `324×144` (`356..680, 88..232`); Undakan `264×76` (`416..680, 236..312`) | `r=18`/`12`, `#16171a` & `#202226`, aksen `#facc15` | Bilah atas `2.5px`, jam + proyek + `WAKTUNYA`, judul, 3 tombol (`Selesai`, `Nanti`, `Sudah tahu`), antrean maks 3 baris |
| **A3** | Diabaikan | Tab `112×60` (`568..680, 160..220`) | `r=14`, `#0a0a0a`, strip kiri `3×36` `#facc15` | Jam horizontal + nama proyek `+N`; klik buka A2 |
| **A4** | Mendesak | Utama `340×156` (`340..680, 82..238`); Undakan `264×76` (`416..680, 242..318`) | `r=18`/`12`, `#16171a`, border `#f8717166`, aksen `#f87171` | Bilah sisa waktu menyusut, hitung mundur `MM:SS` besar, tombol `Selesai` `#f87171`, undakan antrean |
| **A5** | Selesai | Ringkas `240×84` (`440..680, 148..232`) | `r=16`, `#16171a`, border `#9ec97f66` | Centang `#9ec97f`, judul dicoret, bilah hijau `2px`, lalu susut ke A1 |
| **B1** | File ada catatan (tutup) | `22×116` (`658..680, 132..248`) + zona glow `16px` kiri (`642..658`) | `r=14`, `#0a0a0a`, garis kiri `3.5×88` warna proyek | Cahaya proyek bernapas 2 dtk (alpha `0.15↔0.55`); ikon catatan + angka tugas tetap utuh |
| **B2** | File catatan (diklik) | `324×164` (`356..680, 108..272`) | `r=18`, `#16171a`, garis kiri `4×128` warna proyek | Header klip 📎 + nama file + lencana proyek, kartu catatan `#202226`, 2 tombol berikon (`✓ Sudah tahu`, `⏱ Nanti 30m`). Klik notch saja belum menanggapi |
| **B3** | File ditanggapi | `22×116` (`658..680, 132..248`) | `r=14`, `#0a0a0a`, garis kiri `3.5×88` diam | Garis menyala statis (alpha `0.85`) + glow tipis diam (`0.18`) selama 5 menit, lalu mati ke B4 |
| **B4** | Tanpa catatan / bukan kerja | `22×116` (`658..680, 132..248`) | `r=14`, `#0a0a0a` | Identik A1 (hitam polos, tanpa garis & cahaya) |
| **C** | Gabungan (Deadline + File) | Tutup: ikut A2/A3/A4; Buka: utama `340×148` + undakan file `300×92` (`380..680, 238..330`) | Utama aksen deadline; undakan `#202226` + garis kiri `3.5px` warna proyek | Di notch **deadline menang** (ikon jam + tugas; opsional titik `4px` warna proyek di atas pil). Saat dibuka, undakan bawah tetap tampilkan catatan file + 2 tombolnya |

## 3. Cara Garis & Cahaya Warna Proyek Hidup di Kantilever
- **Menempel pada tepi terdepan (leading edge)**: garis `3.5–4px` bukan ornamen terpisah, melainkan bibir kiri bentuk Kantilever. Saat B1 diklik menjadi B2, garis itu meluncur ke kiri bersama tepi panel (`x=658 → x=356`) dan memanjang mengikuti tinggi kartu.
- **Arah cahaya satu sisi**: glow hanya memancar ke kiri (ke arah bidang kerja) agar tidak memotong tepi layar kanan. Pada B1 ia bernapas lambat (gelombang sinus 2 detik, alpha `0.15..0.55`); saat B2 terbuka glow melunak jadi pendaran statis tipis (`0.15`) supaya teks mudah dibaca; saat B3 ia diam selama 5 menit lalu padam.
- **Implementasi Direct2D**: garis pakai `FillRoundedRectangle` di tepi kiri dalam klip; glow pakai 2–3 lapis `FillRoundedRectangle` alpha bertingkat atau gradien radial di kiri notch tanpa efek shader berat.

## 4. Cara Membedakan Sekilas Catatan File vs Deadline
1. **Gerak & ukuran**: Deadline *memuai* melebar (`112px` tab / `324–340px` kantilever) menuntut aksi; catatan file tertutup tetap *ramping* `22px` di tepi dan tidak menutup bidang kerja sebelum diklik.
2. **Orientasi aksen**: Deadline memakai **bilah horizontal di puncak**; catatan file memakai **garis vertikal di tepi kiri** + cahaya samping.
3. **Bahasa warna**: Deadline terkunci pada warna sinyal universal (kuning `#facc15`, merah `#f87171`); catatan file memakai **warna pastel proyek**.
4. **Ikon & ritme**: Deadline memakai **ikon Jam** + jam target / hitung mundur (tegas, diam); catatan file memakai **ikon Klip/Catatan** + napas 2 detik.
5. **Tombol aksi**: Deadline punya **3 aksi** (`Selesai`, `Nanti`, `Sudah tahu`); catatan file hanya **2 aksi berikon** (`Sudah tahu`, `Nanti 30m`) karena catatan referensi tidak dicentang selesai.

## 5. Perubahan di Aplikasi yang Ada & Risikonya
- **`proto-d2d/src/ui.rs`**: saat ini hanya punya 2 ukuran tetap (`NOTCH_W=22` dan `PANEL_W=368`) dengan satu nilai morph `0..1`. Perlu keadaan perantara (tab `112px`, kantilever `324–340px`, undakan antrean), `region_rects` dinamis, dan ruang kiri `~16px` di jendela untuk glow B1 (lebar `WIN_W=384` masih cukup).
- **`proto-d2d/src/features/notch/mod.rs`**: `draw_reminder` saat ini memutar teks 90° di dalam `22px`. Di Kantilever, tampilan vertikal ini diganti tab horizontal A3 / kantilever A2–A4, ditambah lapisan garis & cahaya B1/B3.
- **`proto-d2d/src/features/reminder/mod.rs`**: banner `Pengingat` di panel `368px` saat ini baru punya `Nanti` dan `Sudah tahu` (belum ada tombol `Selesai` langsung) dan perlu diselaraskan dengan kantilever agar tidak terasa ganda.
- **Risiko utama**:
  1. *Klik bocor di zona glow*: area glow `16px` kiri B1 harus tetap *click-through* (`hit_notch` tetap `22px`), jika tidak klik di tepi kanan CAD/PDF akan terserap See.
  2. *Beban CPU/GPU animasi napas*: redraw 60fps terus-menerus selama B1 menguras baterai; batasi ~15–20fps dan jeda saat mouse/keyboard diam.
  3. *Akses panel utama `368px`*: saat B1 atau A3 aktif, klik notch membuka kantilever (bukan panel daftar tugas); butuh jalur pintas jelas ke panel penuh.
  4. *Kemiripan warna proyek kuning*: proyek berwarna kuning pastel bisa sekilas mirip kuning deadline `#facc15` bila tidak dibedakan kontras & ikonnya.

## 6. Pertanyaan yang Harus Diputuskan Pemilik
1. **Saat deadline tiba (A2/A4)**: apakah kantilever `324–340px` langsung melebar otomatis menimpa kanan layar, atau muncul dulu sebagai tab ringkas `112px` (A3) lalu melebar saat diklik?
2. **Membuka panel daftar tugas penuh (`368px`) saat B1/A3 aktif**: lebih nyaman lewat tombol "Buka semua" di dalam kantilever, atau klik bagian bawah (pil) notch?
3. **Di keadaan C (gabungan)**: saat notch tertutup dan deadline menang, apakah perlu titik kecil warna proyek di notch sebagai tanda ada catatan file, atau cukup bersih deadline saja dan catatan file baru terlihat saat dibuka?
4. **Banner `Pengingat` di panel `368px` (`panel-asli.png`)**: tetap dipertahankan di dalam panel penuh saat user membukanya, atau cukup diwakili kantilever saja?
5. **Proyek berwarna kuning**: bila warna proyek mirip kuning deadline, apakah pembeda garis kiri + ikon klip sudah cukup jelas, atau aksen deadline sebaiknya sedikit lebih oranye/hangat?
