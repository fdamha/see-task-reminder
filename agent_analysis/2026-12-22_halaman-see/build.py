"""Generates index.html, privacy.html and style.css. Run with cwd = site/.

Direction (antislop R-31, R-37). Dials: ENERGY 2, RHYTHM 3, MOTION 1.
References: docs/design-md/todoist (warm off-white page, calm copy, one solid action) and
docs/design-md/miro (saturated blocks that echo the product's own cards, real UI as the only art).
- Colour: the three blocks of the logo. Yellow opens, blue holds quick capture, orange closes.
- Layout: the panel and the notch sit flush on the right edge of the page, as they do on screen.
- Type: Poppins and Inter, because those are the fonts inside the app. Self-hosted.
- No scripts, no motion beyond hover: the page has nothing that needs them.
- Theme follows the system, like the app's default setting.
"""
from PIL import Image

REPO = 'https://github.com/fdamha/see-task-reminder'
POLICY = 'https://developers.google.com/terms/api-services-user-data-policy'

CSS = '''
/* Poppins and Inter: SIL Open Font License, see fonts/ */
@font-face{font-family:Poppins;font-weight:600;font-display:swap;src:url(fonts/poppins-latin-600-normal.woff2) format("woff2")}
@font-face{font-family:Inter;font-weight:400;font-display:swap;src:url(fonts/inter-latin-400-normal.woff2) format("woff2")}
@font-face{font-family:Inter;font-weight:600;font-display:swap;src:url(fonts/inter-latin-600-normal.woff2) format("woff2")}

:root{
  color-scheme:light dark;
  --page:#fffcf5;--ink:#17181b;--mute:#55575d;--line:#e4decf;--link:#1557ad;
  --yellow:#f2d244;--blue:#186cd3;--orange:#e8872c;
  --hero:var(--yellow);--hero-ink:#17181b;--btn:#17181b;--btn-ink:#fff;
  --gutter:max(1.25rem,calc(50% - 36rem));
}
@media(prefers-color-scheme:dark){:root{
  --page:#141518;--ink:#f1efe8;--mute:#b0b2b8;--line:#33353b;--link:#93bcff;
  --blue:#1659ae;--hero:#25272d;--hero-ink:#f1efe8;--btn:#f2d244;--btn-ink:#17181b;
}}
*{box-sizing:border-box;margin:0;padding:0}
html{scroll-behavior:smooth;-webkit-text-size-adjust:100%}
@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}}
body{font:400 1.0625rem/1.65 Inter,"Segoe UI",system-ui,sans-serif;background:var(--page);color:var(--ink);overflow-wrap:break-word}
img{display:block;max-width:100%;height:auto}
h1,h2,h3{font-family:Poppins,"Segoe UI",system-ui,sans-serif;font-weight:600;letter-spacing:-.02em;line-height:1.15;text-wrap:balance}
h1{font-size:clamp(2.35rem,5.4vw,4.25rem);line-height:1.06;letter-spacing:-.035em}
h2{font-size:clamp(1.65rem,3.4vw,2.6rem)}
h3{font-size:1.2rem;letter-spacing:-.01em}
p{max-width:36em;text-wrap:pretty}
p+p{margin-top:1rem}
a{color:var(--link);text-underline-offset:.2em}
a:hover{text-decoration-thickness:2px}
:focus-visible{outline:3px solid currentColor;outline-offset:3px;border-radius:4px}
kbd{font:600 .88em Inter,"Segoe UI",sans-serif;border:1px solid currentColor;border-radius:6px;padding:.1em .45em;white-space:nowrap}
code{font:.92em Consolas,ui-monospace,monospace;overflow-wrap:anywhere}

/* header */
.top{background:var(--page);padding:.75rem var(--gutter);display:flex;align-items:center;gap:1.5rem}
.top a{color:inherit;text-decoration:none;display:inline-flex;align-items:center;min-height:44px}
.top a:hover{text-decoration:underline}
.top .brand{gap:.55rem;font:600 1.35rem Poppins,"Segoe UI",sans-serif;margin-right:auto}

/* hero */
.hero{background:var(--hero);color:var(--hero-ink);padding-left:var(--gutter);display:grid;grid-template-columns:minmax(0,1fr) 352px;gap:clamp(2rem,6vw,6rem);align-items:center;overflow:hidden}
.hero .say{padding:2rem 0 4rem}
.hero .say p{font-size:1.2rem;margin-top:1.5rem;max-width:28em}
.hero .shot{padding:1.5rem 0 3.5rem}
.acts{display:flex;flex-wrap:wrap;align-items:center;gap:.5rem 1.5rem;margin-top:2rem}
.acts a{color:inherit;min-height:44px;display:inline-flex;align-items:center}
.acts .btn{background:var(--btn);color:var(--btn-ink);font-weight:600;text-decoration:none;padding:.85rem 1.4rem;border-radius:12px}
.btn:hover{text-decoration:underline}
.btn:active{transform:translateY(1px)}

/* story */
.story{padding:clamp(4.5rem,10vw,8rem) var(--gutter);display:grid;grid-template-columns:minmax(0,1fr) 260px;gap:4rem;align-items:center}
.story h2{font-size:clamp(1.9rem,4.4vw,3.3rem);max-width:15em}
.story p{font-size:1.15rem;margin-top:1.4rem}

/* notch: text on the left, the real notch on the page edge */
.edge{padding:0 0 clamp(4.5rem,9vw,7rem) var(--gutter);display:grid;grid-template-columns:minmax(0,1fr) auto;gap:3rem;align-items:center}
.edge .txt p{margin-top:1.1rem}
@media(prefers-color-scheme:dark){.edge{background:var(--hero);padding-top:clamp(3.5rem,7vw,5.5rem);padding-bottom:clamp(3.5rem,7vw,5.5rem)}} /* the black notch needs a lighter wall */
.notches{display:grid;gap:1.25rem}
.notches figure{display:flex;align-items:center;justify-content:flex-end;gap:1rem}
.notches figcaption{width:10.5rem;text-align:right;color:var(--mute);font-size:.95rem;line-height:1.45}
.notches img{width:33px;flex:none}

/* quick capture */
.quick{background:var(--blue);color:#fff;padding:clamp(3.5rem,7vw,5.5rem) var(--gutter)}
.quick h2{max-width:16em}
.quick .bar{width:min(736px,100%);margin:2.25rem 0}
.quick dl{display:grid;grid-template-columns:auto minmax(0,1fr);gap:.55rem 1.4rem;max-width:44rem}
.quick dt{font-weight:600}

/* on the cards */
.cards{padding:clamp(4.5rem,9vw,7rem) var(--gutter);display:grid;grid-template-columns:minmax(0,7fr) minmax(0,5fr);gap:4rem clamp(2rem,6vw,5rem);align-items:start}
.cards>h2{grid-column:1/-1;max-width:16em}
.cards .col{display:grid;gap:3.5rem}
.cards figcaption{margin-top:1.1rem}
.cards figcaption p{margin-top:.35rem;color:var(--mute)}
.cards img{border-radius:16px;border:1px solid var(--line)}
.cards .s1{width:min(520px,100%)}
.cards .s2{width:min(368px,100%)}
.cards .s3{width:min(400px,100%)}

/* themes */
.look{background:var(--orange);color:#17181b;padding:clamp(3.5rem,7vw,5.5rem) var(--gutter) 0;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.5fr);gap:3rem;overflow:hidden}
.look p{margin-top:1.1rem}
.look .txt{padding-bottom:3.5rem}
.look .pair{display:grid;grid-template-columns:1fr 1fr;gap:1.25rem;height:clamp(300px,38vw,440px)}
.look .pair img{width:100%;height:100%;object-fit:cover;object-position:top}

/* data + about */
.data{padding:clamp(4.5rem,9vw,7rem) var(--gutter) 0}
.data p{margin-top:1.1rem;font-size:1.15rem}
.about{margin:clamp(4rem,8vw,6rem) var(--gutter) 0;padding:2.5rem 0 4rem;border-top:1px solid var(--line);display:grid;grid-template-columns:minmax(0,1fr) minmax(0,2fr);gap:1.5rem 3rem}
.about h2{font-size:1.5rem}
ul{margin:.8rem 0 .8rem 1.2rem;max-width:36em}
li+li{margin-top:.4rem}

footer{border-top:1px solid var(--line);padding:1rem var(--gutter) 2rem;display:flex;flex-wrap:wrap;gap:0 1.75rem;font-size:.95rem}
footer a{color:var(--mute);min-height:44px;display:inline-flex;align-items:center}

/* privacy page */
.hi{background:var(--hero);color:var(--hero-ink);padding:2rem var(--gutter) clamp(2.5rem,6vw,4rem)}
.hi h1{font-size:clamp(2.1rem,4.8vw,3.5rem);max-width:13em}
.hi p{font-size:1.15rem;margin-top:1.4rem}
.hi a{color:inherit;display:inline-flex;align-items:center;min-height:44px}
.legal{padding:3rem var(--gutter) 4rem}
.legal h2{max-width:18em}
.legal h3{margin:2.2rem 0 .5rem}
.legal .when{color:var(--mute);margin-top:.6rem}
.legal .short{font-size:1.2rem;margin-top:1.2rem}
.legal section+section{margin-top:4.5rem;padding-top:3.5rem;border-top:1px solid var(--line)}

@media(max-width:820px){
  .hero{grid-template-columns:1fr;gap:0}
  .hero .say{padding:1.5rem 1.25rem 1rem 0}
  .hero .shot{width:min(352px,94%);margin-left:auto;padding-bottom:2.5rem}
  .story{grid-template-columns:1fr;gap:2.5rem}
  .story img{width:150px;order:-1}
  .edge{gap:2.5rem 1rem;grid-template-columns:1fr}
  .edge .txt{padding-right:1.25rem}
  .cards,.look,.about{grid-template-columns:1fr}
  .look .txt{padding-bottom:0}
  .look .pair{height:clamp(210px,62vw,440px)}
}
@media(max-width:480px){
  .top{gap:1.1rem}
  .acts .btn{width:100%;justify-content:center}
  .quick dl{grid-template-columns:1fr;gap:.1rem}
  .quick dd+dt{margin-top:.9rem}
  .look .pair{gap:.75rem}
}
'''


def img(name, alt, cls='', eager=False):
    w, h = Image.open(f'img/{name}.webp').size
    load = 'fetchpriority="high"' if eager else 'loading="lazy"'
    c = f' class="{cls}"' if cls else ''
    return f'<img src="img/{name}.webp" width="{w // 2}" height="{h // 2}" alt="{alt}"{c} {load}>'


def pic(name, alt, cls='', light='terang', dark='gelap', eager=False):
    """Screenshot of the app in the theme that suits the reader's system theme."""
    return (f'<picture><source srcset="img/{name}-{dark}.webp" media="(prefers-color-scheme:dark)">'
            f'{img(f"{name}-{light}", alt, cls, eager)}</picture>')


def page(title, desc, body, nav):
    return f'''<!doctype html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="google-site-verification" content="gfiuT8bnMyfH1yHVAHhJZpToHO8kNkYMVm0JjaneJC8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<link rel="icon" href="logo.png">
<link rel="stylesheet" href="style.css">
</head>
<body>
<header class="top"><a class="brand" href="./"><img src="logo.png" width="38" height="38" alt="">See</a>{nav}</header>
{body}
<footer><a href="./">Beranda</a><a href="privacy.html">Kebijakan privasi</a><a href="{REPO}">Kode sumber</a><a href="{REPO}/issues">Lapor masalah</a></footer>
</body>
</html>
'''


HOME = f'''<main>
<section class="hero">
<div class="say">
<h1>Kerjakan satu tugas. Yang lain jangan sampai lupa.</h1>
<p>See nempel di tepi kanan layar Windows dan menampilkan Google Tasks kamu. Lagi buka aplikasi apa pun, tugas lain tinggal dilirik.</p>
<div class="acts"><a class="btn" href="{REPO}/releases/latest">Unduh See untuk Windows</a><a href="#pakai">Lihat cara pakainya</a></div>
</div>
<div class="shot">{pic('panel', 'Tangkapan layar panel See: tab kategori, kartu tugas berwarna dengan tanggal, dan kolom tambah tugas di bawah', light='gelap', dark='terang', eager=True)}</div>
</section>

<section class="story">
<div>
<h2>Aku mau bikin aplikasi ini, padahal aku nggak ngerti bikin aplikasi.</h2>
<p>Jadi See ini full vibe coding. Aku cerita maunya apa, AI yang nulis kodenya, terus aku cobain hasilnya.</p>
<p>Yang mau kuberesin sederhana: kalau lagi asyik ngerjain satu tugas, tugas yang lain gampang banget lupa. Kalau kamu juga begitu, taruh semuanya di See, lalu balik kerja. Menurutku ini penting banget buat kamu.</p>
</div>
{img('logo-besar', 'Logo See: balok kuning, biru, dan oranye yang bertumpuk membentuk huruf S')}
</section>

<section class="edge" id="pakai">
<div class="txt">
<h2>Kalau ditutup, tinggal segini</h2>
<p>Namanya notch. Isinya cuma jumlah tugas yang belum selesai, dan warna angkanya berubah kalau ada yang mendesak.</p>
<p>Klik untuk membuka panel, atau tekan <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>Y</kbd> dari aplikasi mana pun. Mau cukup arahkan kursor buat ngintip? Nyalakan pilihan Arahkan di Pengaturan.</p>
</div>
<div class="notches">
<figure><figcaption>Kuning: ada tugas untuk hari ini</figcaption>{img('notch-hari-ini', 'Notch See dengan angka 07 berwarna kuning')}</figure>
<figure><figcaption>Merah: ada yang sudah terlewat</figcaption>{img('notch-terlewat', 'Notch See dengan angka 07 berwarna merah')}</figure>
</div>
</section>

<section class="quick">
<h2>Tiba-tiba ingat sesuatu? Catat, lalu lanjut kerja.</h2>
{pic('catat-cepat', 'Bar catat cepat berisi teks Telepon bengkel besok #rumah, dengan label Besok 23 Des dan Rumah', 'bar')}
<dl>
<dt><kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd></dt><dd>memunculkan bar ini. Teks pendek yang baru kamu salin langsung terisi.</dd>
<dt>besok</dt><dd>jadi tanggal. Bisa juga <b>senin</b>, <b>tgl 5</b>, atau <b>+3</b>.</dd>
<dt>#rumah</dt><dd>memilih kategorinya, yaitu daftar di Google Tasks kamu.</dd>
<dt><kbd>Enter</kbd></dt><dd>menyimpan ke Google Tasks. <kbd>Esc</kbd> kalau batal.</dd>
</dl>
</section>

<section class="cards">
<h2>Semua urusan tugas, tanpa pindah jendela</h2>
<div class="col">
<figure>{pic('cari', 'Kotak pencarian See menemukan tugas Kirim revisi denah ke klien', 's1')}
<figcaption><h3>Cari dengan <kbd>Ctrl</kbd> <kbd>K</kbd></h3><p>Ketik sepotong kata, See mencari di judul dan catatannya.</p></figcaption></figure>
<figure>{pic('tanggal', 'Pilihan tanggal: Hari ini, Besok, Senin, tambah satu minggu, dan kalender Desember 2026', 's2')}
<figcaption><h3>Ganti tanggal</h3><p>Pakai tombol Besok atau Senin, atau pilih sendiri di kalender kecilnya.</p></figcaption></figure>
</div>
<div class="col">
<figure>{pic('menu', 'Menu klik kanan kartu: Tandai Selesai, Edit, Tambah Subtask, Snooze, Salin Teks, Hapus, dan Ukuran Kotak', 's3')}
<figcaption><h3>Klik kanan kartunya</h3><p>Edit, tambah subtask, tunda, atau ubah ukuran kartu dari satu menu.</p></figcaption></figure>
<figure>{pic('selesai', 'Pemberitahuan Selesai: Bayar listrik, dengan tombol Urungkan', 's1')}
<figcaption><h3>Salah centang masih aman</h3><p>Tombol Urungkan muncul beberapa detik setelah tugas dicentang atau dihapus.</p></figcaption></figure>
</div>
</section>

<section class="look">
<div class="txt">
<h2>Terang, gelap, atau ikut Windows</h2>
<p>Ukuran panel bisa 100, 115, atau 130 persen. Tiap kategori punya warnanya sendiri, dan tugas paling penting bisa kamu sematkan ke Fokus hari ini, maksimal tiga.</p>
</div>
<div class="pair">{img('kategori-terang', 'Panel See tema terang, kategori Kerja')}{img('pengaturan-gelap', 'Halaman Pengaturan See tema gelap: tema, cara buka panel, efek animasi, ukuran tampilan, dan daftar pintasan')}</div>
</section>

<section class="data">
<h2>Aku nggak bisa lihat tugas kamu</h2>
<p>See nggak punya server. Data kamu cuma bolak-balik antara Google dan komputermu, buat ditampilkan ke kamu. Aku yang bikin aplikasinya pun nggak punya jalan buat ngintip.</p>
<p><a href="privacy.html">Baca kebijakan privasinya</a>, bahasanya santai kok.</p>
</section>

<section class="about" id="about" lang="en">
<h2>About See</h2>
<div>
<p>See is a task reminder app for Windows. It sits at the right edge of the screen and shows your Google Tasks, so other tasks stay in sight while you work on one.</p>
<p>See asks for access to your Google account to:</p>
<ul>
<li>read, create, edit, complete, move and delete your tasks and task lists in Google Tasks;</li>
</ul>
<p>See has no server. Your data moves only between your computer and Google. The developer cannot see it. Read the <a href="privacy.html#english">privacy policy in English</a>.</p>
<p>The screenshots on this page are of the real app, filled with sample data.</p>
</div>
</section>
</main>'''

PRIVACY = f'''<main>
<div class="hi">
<h1>Eh, ada yang baca kebijakan privasi</h1>
<p>Makasih, ya. Halaman begini biasanya cuma dilewati, jadi aku beneran menghargai kamu yang mampir.</p>
<p>Kalau kamu bot, makasih juga. Kamu tetap tamu di sini, silakan dibaca pelan-pelan.</p>
<p><a href="#english" lang="en">Read this in English</a></p>
</div>
<article class="legal">
<section>
<h2>Versi santainya, tapi tetap lengkap</h2>
<p class="when">Terakhir diperbarui: 22 Desember 2026</p>
<p class="short">Data kamu cuma diambil buat ditampilkan di aplikasinya, dan yang lihat cuma kamu. Aku yang bikin See pun nggak bisa lihat apa yang lagi kamu kerjakan.</p>
<p>See itu aplikasi desktop buat Windows. Nggak ada server punyaku di tengah-tengah: aplikasinya ngobrol langsung dengan Google dari komputermu.</p>

<h3>Data Google yang diakses</h3>
<ul>
<li>Google Tasks (<code>auth/tasks</code>): membaca, membuat, mengubah, memindahkan, dan menghapus daftar tugas dan tugasmu.</li>
</ul>

<h3>Dipakai buat apa</h3>
<p>Buat menampilkan tugas (dan agenda, kalau fiturnya sudah ada) di aplikasi, dan menyimpan perubahan yang kamu buat. Itu saja. Nggak ada iklan, analitik, pembuatan profil, atau pelatihan model AI.</p>

<h3>Siapa yang bisa lihat</h3>
<p>Kamu. Aku nggak menerima data Google kamu dan nggak punya cara buat melihatnya. Datamu juga nggak dijual atau dibagikan ke siapa pun.</p>

<h3>Disimpan di mana</h3>
<p>Token login dan salinan datamu disimpan sebagai berkas di komputermu sendiri, di <code>%APPDATA%\\SeeTaskReminder</code>, dan dilindungi akun Windows kamu. Pengiriman ke Google lewat HTTPS.</p>

<h3>Teks yang kamu salin</h3>
<p>Waktu kamu menekan Alt+Shift+N, See membaca teks yang terakhir kamu salin supaya bisa langsung diisikan ke bar catat cepat. Teks itu baru dikirim ke Google Tasks kalau kamu menyimpannya jadi tugas.</p>

<h3>Pembaruan aplikasi</h3>
<p>See menghubungi GitHub buat mengecek dan mengunduh versi baru. Nggak ada data Google yang dikirim ke GitHub.</p>

<h3>Mau hapus semuanya?</h3>
<p>Boleh banget. Data di komputermu tetap ada sampai kamu menghapusnya, termasuk setelah See di-uninstall. Hapus folder <code>%APPDATA%\\SeeTaskReminder</code> dan salinannya hilang. Izin See ke akun Google kamu bisa dicabut kapan saja di <a href="https://myaccount.google.com/permissions">myaccount.google.com/permissions</a>.</p>

<h3>Aturan dari Google</h3>
<p>See mengikuti <a href="{POLICY}">Google API Services User Data Policy</a>, termasuk syarat Limited Use. Kalimat resminya ada di versi Inggris di bawah.</p>

<h3>Mau tanya atau protes?</h3>
<p>Buka issue di <a href="{REPO}/issues">halaman GitHub See</a>. Issue bisa dibaca semua orang, jadi jangan tempel data pribadi di sana, ya. Mau ngobrol pribadi? Kirim email ke <a href="mailto:fortiusa.d+see@gmail.com">fortiusa.d+see@gmail.com</a>.</p>
</section>

<section id="english" lang="en">
<h2>Privacy Policy for See</h2>
<p class="when">Last updated: 22 December 2026</p>
<p class="short">Thank you for reading this. Few people open a privacy policy, so you are very welcome here, and so are you if you are a bot.</p>
<p>See is a desktop app for Windows. It has no server: it talks to Google directly from your computer.</p>

<h3>Google user data the app accesses</h3>
<ul>
<li>Google Tasks (<code>auth/tasks</code>): read, create, update, move and delete your task lists and tasks.</li>
</ul>

<h3>How the data is used</h3>
<p>Only to show your tasks (and events, once that feature exists) in the app and to save the changes you make. No advertising, analytics, profiling or AI model training.</p>

<h3>Who can see it</h3>
<p>You. The developer does not receive your Google data and has no way to view it. It is not sold or shared with anyone.</p>

<h3>Storage and protection</h3>
<p>Sign-in tokens and a cache of your Google data are stored in files on your computer, in <code>%APPDATA%\\SeeTaskReminder</code>, protected by your Windows user account. Data is sent to Google over HTTPS.</p>

<h3>Text you copied</h3>
<p>When you press Alt+Shift+N, the app reads the text you last copied so it can prefill the quick capture bar. That text goes to Google Tasks only if you save it as a task.</p>

<h3>Updates</h3>
<p>The app contacts GitHub to check for and download new versions. No Google data is sent to GitHub.</p>

<h3>Retention and deletion</h3>
<p>Local data stays until you delete it. Uninstalling keeps it; delete the <code>%APPDATA%\\SeeTaskReminder</code> folder to remove it. You can revoke access at any time at <a href="https://myaccount.google.com/permissions">myaccount.google.com/permissions</a>.</p>

<h3>Limited Use</h3>
<p>See's use and transfer of information received from Google APIs adheres to the <a href="{POLICY}">Google API Services User Data Policy</a>, including the Limited Use requirements.</p>

<h3>Contact</h3>
<p>Open an issue at <a href="{REPO}/issues">{REPO}/issues</a>. Issues are public, so please leave personal data out. For anything private, email <a href="mailto:fortiusa.d+see@gmail.com">fortiusa.d+see@gmail.com</a>.</p>
</section>
</article>
</main>'''

NAV_HOME = '<nav aria-label="Utama"><a href="privacy.html">Privasi</a><a href="#about" lang="en">English</a></nav>'
NAV_PRIV = '<nav aria-label="Utama"><a href="./">Beranda</a><a href="#english" lang="en">English</a></nav>'
CSS += '.top nav{display:flex;gap:1.5rem}\n'


def write(name, text):
    with open(name, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)


CSS += """
/* links as pills (DESIGN.md: rounded.pill, surface-strong) */
.top a:not(.brand),footer a{min-height:44px;padding:0 1.05rem;border-radius:999px;border:1px solid var(--line);color:var(--ink);font-size:.95rem;font-weight:600;text-decoration:none}
.top a:not(.brand):hover,footer a:hover{background:#e8b94a;border-color:#e8b94a;color:#0a0a0a;text-decoration:none}
.top nav,footer{gap:.5rem}
.legal a,.hi a{font-weight:600;text-decoration-thickness:2px;text-underline-offset:4px}
:root{color-scheme:light;--page:#fffaf0;--ink:#0a0a0a;--mute:#55575d;--line:#e4decf;--link:#4b3fd6;--hero:#e8b94a;--hero-ink:#0a0a0a;--btn:#0a0a0a;--btn-ink:#fff}
.top{margin:.6rem var(--gutter) .6rem;padding:.3rem .35rem .3rem .9rem;border:1px solid var(--line);border-radius:999px;gap:.5rem}
.top nav a{background:#f5f0e0;border-color:#f5f0e0}
@media(max-width:820px){.top{margin-inline:.5rem}}
"""
write('style.css', CSS.strip() + '\n')
# index.html now comes from ../2026-12-23_todoist-referensi/contoh.py --publish
write('privacy.html', page('Kebijakan privasi See (Privacy Policy)', 'Privacy policy for See, in Indonesian and English.', PRIVACY, NAV_PRIV))
