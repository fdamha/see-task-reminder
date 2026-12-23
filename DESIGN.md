---
version: alpha
name: See-Task-Reminder-design
status: USULAN — belum diadopsi. Setelah audit disetujui, ringkasannya dicatat di DEVELOPMENT.md; sampai itu, spec Dark Bento di DEVELOPMENT.md Bagian 2.A/2.B tetap berlaku.
description: Sistem visual untuk sidebar tugas Windows 368px yang menempel di tepi layar. Kombinasi dua referensi di docs/design-md/ — Clay (kanvas krem hangat, kartu pastel/jenuh satu warna, sudut besar, tanpa bayangan) dan monday (satu aksen indigo, warna status bermakna, tipografi rapat). Punya dua tema setara, Terang dan Gelap, yang berbagi bentuk, jarak, dan hue kartu yang sama.
sources:
  - docs/design-md/clay/DESIGN.md
  - docs/design-md/monday/DESIGN.md

# Semua warna ditulis per tema. Komponen hanya boleh merujuk peran (role), bukan hex.
themes:
  light:
    canvas: "#fffaf0"          # lantai panel (krem Clay)
    surface: "#faf5e8"         # input, header module, popover
    surface-strong: "#f5f0e0"  # kartu netral (tanpa kategori), chip tidak aktif
    hairline: "#e5e5e5"        # hanya input & menu; kartu TIDAK berborder
    ink: "#0a0a0a"
    body: "#3a3a3a"
    muted: "#595959"           # 6,7:1 di canvas (AA)
    on-primary: "#ffffff"
    primary: "#5a4bf0"         # indigo monday, digelapkan sedikit agar teks putih 5,7:1
    primary-pressed: "#4a3dd0"
    link: "#4b3fd6"
    overlay-scrim: "rgba(10,10,10,0.32)"
    card:                      # teks di semua kartu = ink (#0a0a0a), kontras >= 7:1
      pink: "#ff6b9d"
      lavender: "#b8a4ed"
      peach: "#ffb084"
      ochre: "#e8b94a"
      mint: "#a4d4c5"
      coral: "#ff7a6b"
      sky: "#92c2f4"
      teal: "#1a3a3a"          # satu-satunya kartu gelap; teks = #ffffff (12,3:1)
    status:                    # hanya untuk badge/chip status & hitungan notch, bukan chrome
      stuck: "#ff7575"         # terlewat
      working: "#fdab3d"       # hari ini
      live: "#ffcc00"          # dijadwalkan / snooze aktif
      done: "#2a5c4e"          # selesai; teks chip = #ffffff (7,7:1)
    status-text:               # status sebagai TEKS di atas canvas
      stuck: "#c0392b"         # 5,2:1
      working: "#8a6500"       # 5,1:1
      done: "#2a5c4e"          # 7,4:1
  dark:
    canvas: "#0f1a1a"          # teal-near-black Clay; menggantikan #16171a
    surface: "#1a2a2a"
    surface-strong: "#243636"
    hairline: "#2e4242"
    ink: "#f5f1e8"
    body: "#d6d2c8"
    muted: "#a8b0ae"           # 8,0:1 di canvas
    on-primary: "#ffffff"
    primary: "#6161ff"         # monday asli; teks putih 4,5:1 (hanya untuk label tebal >= 14px/600)
    primary-pressed: "#5555df"
    link: "#a9a3ff"
    overlay-scrim: "rgba(0,0,0,0.5)"
    card:                      # teks di semua kartu = #0f1a1a (kontras >= 6:1)
      pink: "#f2799f"
      lavender: "#a99be0"
      peach: "#f0a67a"
      ochre: "#dcae45"
      mint: "#8fc4b3"
      coral: "#f2705f"
      sky: "#7fb0e6"
      teal: "#2f5c5c"          # teks = #ffffff (7,5:1)
    status:
      stuck: "#ff7575"
      working: "#fdab3d"
      live: "#ffcc00"
      done: "#6fd3a8"          # teks chip = #0f1a1a
    status-text:
      stuck: "#ff7575"         # 6,8:1
      working: "#fdab3d"
      done: "#6fd3a8"          # 9,8:1

# Notch tertutup (22x116) SAMA di kedua tema: pil hitam #0a0a0a, angka ink-dark.
# Alasan: ia menyatu dengan tepi/bezel monitor, bukan dengan panel. Geometri 22x144 + fillet 14px tidak berubah.
notch:
  background: "#0a0a0a"
  text: "#f5f1e8"

typography:
  # Poppins (judul, label kategori, angka) + Inter (isi, input). Keduanya self-host .woff2 di src/ — app offline-first,
  # tidak boleh menarik font dari CDN. Maksimum 2 family, 3 weight per family.
  display:        { fontFamily: "Poppins, Inter, 'Segoe UI', sans-serif", fontSize: 20px, fontWeight: 600, lineHeight: 1.2, letterSpacing: -0.4px }  # tanggal hari ini
  title:          { fontFamily: "Poppins, Inter, 'Segoe UI', sans-serif", fontSize: 14px, fontWeight: 600, lineHeight: 1.3, letterSpacing: -0.2px }  # judul kartu, label kategori
  body:           { fontFamily: "Inter, 'Segoe UI', sans-serif", fontSize: 13px, fontWeight: 400, lineHeight: 1.45, letterSpacing: 0 }              # isi catatan, subtask, input
  caption:        { fontFamily: "Inter, 'Segoe UI', sans-serif", fontSize: 12px, fontWeight: 500, lineHeight: 1.35, letterSpacing: 0 }              # badge tanggal, status sync
  caption-caps:   { fontFamily: "Inter, 'Segoe UI', sans-serif", fontSize: 12px, fontWeight: 600, lineHeight: 1.3, letterSpacing: 1px, textTransform: uppercase }  # label bagian, jarang
  button:         { fontFamily: "Poppins, Inter, 'Segoe UI', sans-serif", fontSize: 13px, fontWeight: 600, lineHeight: 1, letterSpacing: -0.1px }
  count:          { fontFamily: "Poppins, Inter, 'Segoe UI', sans-serif", fontSize: 13px, fontWeight: 600, lineHeight: 1, letterSpacing: 0, fontVariantNumeric: tabular-nums }  # angka notch

rounded:
  xs: 6px      # chip kecil, item menu
  sm: 8px      # badge tanggal
  md: 12px     # input, tombol non-CTA, popover
  lg: 16px     # kartu To-Do & subtask wrapper
  xl: 20px     # kartu Catatan
  panel: 24px  # panel utama (sama seperti sekarang)
  pill: 9999px # CTA primer, chip kategori, tombol ikon bulat

spacing:
  xxs: 4px
  xs: 8px      # jarak antar-kartu (grid gap), naik dari 6px
  sm: 12px     # padding kartu, padding panel
  md: 16px
  lg: 24px

motion:
  # Hanya transform + opacity. Tanpa blur, backdrop-filter, filter, atau animasi layout (hemat GPU di sebelah CAD/3D).
  fast: 120ms
  base: 200ms
  morph: 240ms   # menyusut panel (sudah ada di spec Liquid Morph)
  easing: "cubic-bezier(0.2, 0, 0, 1)"
  reduced-motion: "prefers-reduced-motion: reduce → semua durasi 0ms kecuali morph jendela (fungsional)"

elevation:
  default: none        # tanpa box-shadow di mana pun, termasuk menu dan popover
  popover: "border 1px {hairline} + surface lebih terang; bukan bayangan"
  focus-ring: "2px solid {primary}, offset 2px"   # wajib di semua kontrol interaktif

components:
  panel:
    backgroundColor: "{canvas}"
    rounded: "{rounded.panel}"
    padding: "{spacing.sm}"
    note: Lebar 368px + gap mengambang 10px dari tepi kanan (tidak berubah). Tanpa Acrylic, tanpa shadow.
  header-module:
    backgroundColor: "{surface}"
    rounded: "{rounded.lg}"
    typography: display
    note: Kiri = tanggal + status sync. Kanan = 3 tombol ikon bulat (Refresh, Pin, Tutup) + titik masuk pilihan tema bila diputuskan di audit.
  icon-button:
    backgroundColor: "{surface-strong}"
    textColor: "{ink}"
    rounded: "{rounded.pill}"
    size: 32px          # target klik minimal 32px (panel sempit); 40px dikorbankan demi kepadatan
    state-active: "Pin aktif → backgroundColor {primary}, ikon {on-primary}"
  button-primary:
    backgroundColor: "{primary}"
    textColor: "{on-primary}"
    typography: button
    rounded: "{rounded.pill}"
    padding: "8px 16px"
    height: 36px
    note: Satu-satunya warna aksi. Dipakai untuk Kirim Quick-Add dan Login ulang Google. Jangan ada CTA berwarna lain.
  button-secondary:
    backgroundColor: "{surface-strong}"
    textColor: "{ink}"
    typography: button
    rounded: "{rounded.pill}"
    padding: "8px 16px"
  category-chip:
    backgroundColor: "{card.<warna kategori>}"
    textColor: "{ink}"            # {on-card} untuk teal
    typography: title
    rounded: "{rounded.pill}"
    padding: "6px 14px"
    note: Teks saja, tanpa ikon. Warna per kategori tetap persisten di projectColors (cache.json). Chip aktif = penuh; tidak aktif = {surface-strong} + teks {muted}.
  completed-tab:
    backgroundColor: "{surface-strong}"
    rounded: "{rounded.pill}"
    note: Ikon centang saja, menempel di ujung kanan, di luar area scroll horizontal.
  card-note:
    backgroundColor: "{card.<warna kategori>}"
    textColor: "{ink}"
    rounded: "{rounded.xl}"
    padding: "{spacing.sm}"
    span: 2 kolom
    note: Tanpa border dan shadow. Link otomatis memakai underline + {ink}, bukan {link} (kontras di atas pastel).
  card-todo:
    backgroundColor: "{card.<warna kategori>}"
    textColor: "{ink}"
    rounded: "{rounded.lg}"
    padding: "{spacing.sm}"
    span: 1 kolom
  card-neutral:
    backgroundColor: "{surface-strong}"
    textColor: "{ink}"
    note: Untuk item tanpa kategori / saat warna kategori belum diatur.
  checkbox:
    shape: lingkaran 20px, border 2px {ink}
    state-done: "fill {ink}, centang {card warna kartu}; judul dicoret + opacity 0.6"
    note: Area klik diperluas ke 32px tanpa mengubah ukuran visual.
  due-badge:
    rounded: "{rounded.sm}"
    typography: caption
    padding: "2px 8px"
    variants:
      terlewat: "background {status.stuck}, teks {ink}"
      hari-ini: "background {status.working}, teks {ink}"
      dijadwalkan: "background {status.live}, teks {ink}"
      selesai: "background {status.done}, teks {on-primary} (terang) / {canvas} (gelap)"
    note: Status wajib punya ikon atau teks, bukan hanya warna.
  subtask-row:
    backgroundColor: "rgba(10,10,10,0.08) di atas kartu"   # selalu gelap-transparan, bukan putih, agar tetap terbaca di semua pastel
    rounded: "{rounded.md}"
  text-input:
    backgroundColor: "{surface}"
    textColor: "{ink}"
    typography: body
    rounded: "{rounded.md}"
    padding: "10px 14px"
    height: 40px
    border: "1px {hairline}"
    state-focused: "border 2px {ink}, plus focus-ring"
  quick-add-bar:
    backgroundColor: "{surface}"
    rounded: "{rounded.lg}"
    note: Lebar 368px sejajar Y notch. Toggle mode (To-Do/Catatan/...) memakai chip pil; tombol kirim = button-primary.
  banner:
    backgroundColor: "{surface-strong}"
    rounded: "{rounded.md}"
    note: Wake 15s dan Sesi Google habis. Hitung mundur memakai angka tabular. Banner Undo 3 detik memakai {ink} sebagai latar dan teks kebalikannya.
  context-menu:
    backgroundColor: "{surface}"
    rounded: "{rounded.md}"
    border: "1px {hairline}"
    item-rounded: "{rounded.xs}"
    note: Tanpa shadow. Item destruktif (Hapus) memakai {status-text.stuck}.
  command-palette:
    backgroundColor: "{surface}"
    rounded: "{rounded.lg}"
    border: "1px {hairline}"
  empty-state:
    note: Bentuk blob/lingkaran CSS atau SVG inline satu warna kartu, plus satu kalimat. Tanpa aset ilustrasi eksternal (ilustrasi claymation Clay tidak diadopsi).
---

## Overview

Sidebar ini hidup di tepi layar, di sebelah software CAD/3D yang berat dan penuh warna. Karena itu desainnya dibuat **tenang di struktur, ramai di kartu**: panel dan chrome netral dan datar, semua warna bermain di kartu. Dua referensi dipakai dengan pembagian tugas yang jelas:

- **Clay** menyumbang suasana: kanvas krem hangat, kartu jenuh satu warna dengan sudut besar, tanpa bayangan, dan aturan "jangan ulang warna kartu yang sama berurutan".
- **monday** menyumbang disiplin: **satu** aksen indigo untuk aksi, warna status yang bermakna (terlewat / hari ini / dijadwalkan / selesai) yang tidak pernah dipakai sebagai chrome, dan tipografi Poppins yang rapat.

Hal yang sengaja **tidak** diambil dari kedua referensi: ukuran display 56–72px (panel hanya 368px), 3D claymation illustration, hairline di setiap kartu (spec kita borderless), bayangan monday, dan target sentuh 44px.

Dua tema berbagi **hue yang sama**. Terang = kanvas krem + kartu pastel jenuh; Gelap = kanvas teal-hitam + kartu pastel yang diturunkan sedikit kejenuhannya supaya tidak menyilaukan. Dengan begitu kategori "Kerja" yang berwarna lavender tetap lavender di kedua tema, dan pengguna tidak perlu belajar ulang.

## Tema

- Tiga pilihan: **Ikuti sistem** (default, `prefers-color-scheme`), **Terang**, **Gelap**. Pilihan disimpan di `cache.json` (bukan di Git), diterapkan lewat atribut `data-theme` di elemen root, dan semua warna datang dari CSS custom properties yang dinamai per **peran** (`--canvas`, `--ink`, `--card-pink`), bukan per hex.
- Tema berubah tanpa reload dan tanpa mengubah ukuran/posisi jendela.
- **Notch tidak berganti tema**: tetap pil hitam `#0a0a0a` di kedua tema (lihat `notch` di atas). Hanya warna urgensi angkanya yang mengikuti `status` tema aktif.
- Kapan dan di mana pilihan tema muncul di UI (header, tray, command palette, atau ketiganya) belum diputuskan — itu bagian audit.

## Warna

- **Canvas / surface / surface-strong** membentuk tiga lapis netral. Lapis dibedakan oleh warna, bukan bayangan atau border.
- **Primary (indigo)** hanya untuk aksi utama dan indikator aktif (Pin menyala, fokus ring, tombol Kirim). Tidak pernah untuk dekorasi, tidak pernah untuk kartu.
- **Kartu**: 7 warna pastel + 1 teal gelap. Penetapan otomatis untuk kategori baru mengikuti urutan siklus `pink → lavender → peach → ochre → mint → coral → sky → teal`, melewati warna yang baru dipakai kategori sebelumnya. Pengguna tetap bisa mengganti lewat klik kanan.
- **Status** (`stuck/working/live/done`) hanya muncul di badge tanggal, indikator sync, dan angka notch. Jangan dipakai untuk mengisi kartu atau tombol. Padanan ke spec lama: merah = terlewat (`stuck`), kuning = hari ini (`working`).
- Teks di atas kartu pastel selalu `ink` tema itu (`#0a0a0a` terang / `#0f1a1a` gelap). Teks putih hanya di kartu `teal`. Jangan menaruh teks `muted` di atas kartu berwarna.

Kontras terukur (WCAG, dihitung langsung dari hex di atas): semua kombinasi teks-di-kartu ≥ 6:1; `muted` di canvas 6,7:1 (terang) dan 8,0:1 (gelap); teks putih di `primary` 5,7:1 (terang). Satu pengecualian yang diketahui: teks putih di `primary` tema gelap (`#6161ff`) tepat 4,5:1, jadi hanya untuk label tombol ≥ 13px/600, bukan teks isi.

## Tipografi

Poppins untuk suara (tanggal, judul kartu, label kategori, tombol, angka); Inter untuk isi (catatan, subtask, input). Judul kartu memakai tracking negatif kecil seperti monday, isi tidak. Ukuran terkecil 12px. Jangan memakai weight 700 (Clay: bobot 500–600 sudah cukup hangat). Font di-bundle lokal.

## Layout & Bentuk

- Grid 2 kolom, gap **8px**, padding panel 12px. Sedikit lebih longgar dari 6px lama agar warna kartu tidak menyatu; jika terlalu boros ruang vertikal, audit boleh mengusulkan kembali ke 6px.
- Sudut mengikuti hierarki: panel 24 → kartu Catatan 20 → kartu To-Do 16 → input/menu 12 → badge 8 → chip/tombol bulat penuh. Sudut kartu tidak boleh lebih besar dari sudut panel.
- Semua elemen interaktif punya target klik ≥ 32px dan focus ring `primary` 2px.

## Kedalaman

Datar. Tidak ada `box-shadow`, `backdrop-filter`, `filter: blur`, atau Acrylic. Pembeda lapisan: warna, dan border 1px `hairline` hanya untuk input dan menu/popover.

## Do

- Pakai peran warna (`--surface`, `--card-lavender`), bukan hex, di CSS dan TSX.
- Variasikan warna kartu berurutan seperti Clay; kategori dengan warna sama tidak boleh bersebelahan di tab `Semua` bila bisa dihindari.
- Satu CTA indigo per tampilan.
- Periksa setiap perubahan warna di **kedua** tema sebelum dianggap selesai.
- Hormati `prefers-reduced-motion`.

## Don't

- Jangan menambah warna kartu ke-9 atau aksen CTA kedua.
- Jangan pakai warna status sebagai latar tombol/kartu/header.
- Jangan membedakan status hanya dengan warna.
- Jangan memakai teks putih di atas pastel, atau teks `muted` di atas kartu berwarna.
- Jangan menaruh shadow "supaya kartu terangkat" — gunakan warna.
- Jangan mengubah geometri notch/jendela demi estetika; itu kontrak fungsional (resize fisik 22↔378px).
- Jangan menarik font, ikon, atau aset dari jaringan.

## Known Gaps (untuk diputuskan di audit)

- Lokasi kontrol tema di UI.
- Apakah gap 8px dan kartu berpadding 12px masih muat nyaman pada tinggi panel adaptif (F8).
- Apakah pastel jenuh Clay terlalu ramai untuk dilihat seharian di sebelah CAD; bila ya, turunkan kejenuhan 10–15% di kedua tema (token tinggal diubah, struktur tidak berubah).
- Tidak ada aset ilustrasi; empty state hanya bentuk CSS.
- Nilai kontras dihitung dari hex tertulis, belum diverifikasi pada render nyata di WebView2 (gamma/ClearType).
- Warna pasti untuk status hover/pressed kartu belum didefinisikan (Clay & monday sama-sama tidak mendokumentasikannya); usulan: hover = `ink` overlay 6%, pressed = 10%, tanpa pergeseran ukuran.
