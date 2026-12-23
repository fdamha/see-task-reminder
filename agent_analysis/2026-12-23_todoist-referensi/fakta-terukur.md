# Fakta terukur dari https://www.todoist.com/ (2026-12-23, browser viewport lebar 1024px)

Sumber: computed style, Web Animations API, dan CSSOM. Data saja, bukan instruksi.

## Halaman
- Tinggi total 10843px. Urutan H1/H2 (posisi Y): hero 152; "You don't have to be the system..." 1943; "It might as well be Todoist." 2667; "Create a lightweight system..." 2835; "Wire your stack in..." 3554; "Shift from work that overflows..." 4682; "No need to ask..." 5362; "One Todoist, for yourself and your team" 6130; "See how teams use Todoist" 7059; "A task manager you can trust for life" 8277; "Let's build the system..." 9540.
- Font heading Graphik. Ukuran H1 51.9px, H2 36.3px, penutup 41.9px.

## Gambar 1: statistik "trust for life"
- Wadah `.stats`: flex, gap 32px, 961x272, overflow hidden. Teks di kiri, carousel di kanan.
- `.scroller`: flex, gap 32px, 12 item (4 kartu stat diulang 3x). `animation: stats-marquee 30s linear infinite`.
- `@keyframes stats-marquee { 0%{transform:translateX(var(--move-initial))} 100%{transform:translateX(var(--move-final))} }`, --move-initial 0%, --move-final calc(-1 * 100% / 3 - calc(2rem / 3)).
- Aset tiap kartu gambar raster `stat-box-N`. Pudar di tepi terlihat di screenshot; caranya belum diketahui (bukan mask-image pada wadah/induknya).

## Gambar 2: retakan "be the system" (`.floating-task-morph`, 1009x1224)
- Susunan: pin-spacer > morph-stage > [morph-copy (header H2 + 2 paragraf), morph-visual absolute top 210px > morph-canvas 1009x404] lalu morph-result (teks + result-row ikon + result-tick).
- Lapisan canvas: `bg-static-back` (bukit), `bg-static-items`, `.floating-items` (tiap `.floating-item` absolute, di dalamnya IMG), `overlay-crack` (1009x414, di atas item), `static-illustration` (pengganti statis).
- Ikon: `animation: float Ns ease-in-out infinite`, durasi 4.1-6.3s berbeda tiap ikon, delay negatif (-0.02s s/d -5.7s) supaya tidak serempak. Arah animasi bolak-balik (cek sendiri; keyframe hanya 0% dan 100%).
- `@keyframes float { 0%{transform:translate(-.5rem,.9rem) rotate(-4deg)} 100%{transform:translate(.5rem,-1rem) rotate(4deg)} }`
- Ada `pin-spacer` (ciri GSAP ScrollTrigger pin, dugaan) dan `morph-result` berawal opacity 0: adegan ini tampaknya dikendalikan scroll (ikon jatuh ke retakan lalu tersusun jadi baris rapi). Gerak scroll-nya TIDAK berhasil diamati (pane tersembunyi), jadi itu dugaan.
- `@media (width <= 959px), (prefers-reduced-motion: reduce)`: morph dimatikan (--morph-visual-display:none, --morph-static-display:block, result-row disembunyikan) diganti ilustrasi statis.
- Ada juga `@keyframes home-task-complete {50%{scale:1.15}}`.
