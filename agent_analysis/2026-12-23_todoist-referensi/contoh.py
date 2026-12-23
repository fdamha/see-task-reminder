"""Home page. `python contoh.py` writes a self-contained contoh.html; `--publish` writes ../2026-12-22_halaman-see/site/index.html."""
import base64
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
SITE = HERE.parent / '2026-12-22_halaman-see' / 'site'


def uri(path, mime):
    if '--publish' in sys.argv:
        return path
    return f'data:{mime};base64,' + base64.b64encode((SITE / path).read_bytes()).decode()


def img(name, alt, cls=''):
    w, h = Image.open(SITE / f'img/{name}.webp').size
    return f'<img class="{cls}" alt="{alt}" width="{w // 2}" height="{h // 2}" src="{uri(f"img/{name}.webp", "image/webp")}">'


FONTS = ''.join(
    f'@font-face{{font-family:{fam};font-weight:{w};src:url({uri(f"fonts/{f}", "font/woff2")})}}'
    for fam, w, f in [('Poppins', 600, 'poppins-latin-600-normal.woff2'),
                      ('Inter', 400, 'inter-latin-400-normal.woff2'),
                      ('Inter', 600, 'inter-latin-600-normal.woff2')])

CSS = '''
*{box-sizing:border-box;margin:0;padding:0}
html{scroll-snap-type:y proximity;scroll-behavior:smooth}
@media(min-width:821px) and (min-height:640px){html{scroll-snap-type:y mandatory}}
body{font:400 17px/1.6 Inter,"Segoe UI",sans-serif;background:#fffaf0;color:#0a0a0a;overflow-x:hidden}
h1,h2,h3{font-family:Poppins,"Segoe UI",sans-serif;line-height:1.12;letter-spacing:-.02em;text-wrap:balance}
h1{font-size:clamp(2.1rem,4.6vw,3.8rem)} h2{font-size:clamp(1.7rem,3.2vw,2.7rem)} h3{font-size:1.15rem}
img{display:block;max-width:100%;height:auto}
section{min-height:100vh;min-height:100svh;scroll-snap-align:start;scroll-snap-stop:always;display:flex;align-items:center;justify-content:center;padding:4.5rem 1.25rem 2rem;position:relative;overflow:hidden}
.in-wrap{width:100%;max-width:1200px;position:relative;z-index:1}
.center{text-align:center;display:flex;flex-direction:column;align-items:center;gap:1.25rem}
.center p{max-width:38em}
.split{display:grid;grid-template-columns:1fr 1fr;gap:4rem;align-items:center}
.split>img,.split figure img{margin-inline:auto}
.split p{margin-top:1rem;max-width:32em}
header{position:fixed;inset:0 0 auto;z-index:9;display:flex;justify-content:space-between;align-items:center;padding:.6rem max(1.25rem,calc(50% - 600px));background:#fffaf0}
header b{font:600 1.25rem Poppins,sans-serif}
.pause{font-size:.9rem;display:flex;gap:.4rem;align-items:center;min-height:44px}
.btn{background:#0a0a0a;color:#fff;font-weight:600;text-decoration:none;padding:.8rem 1.4rem;border-radius:12px}
.yellow{background:#e8b94a} .blue{background:#92c2f4} .orange{background:#ffb084}
.hero .panel{height:min(54vh,620px);width:auto;border-radius:16px}

.float{position:absolute;width:190px;padding:.8rem .9rem;border-radius:16px;font:600 .95rem/1.3 Inter,sans-serif;color:#0a0a0a;animation:float 5s ease-in-out infinite alternate}
.float small{display:block;font-weight:400;margin-top:.3rem}
@keyframes float{from{transform:translateY(12px) rotate(-4deg)}to{transform:translateY(-14px) rotate(3deg)}}
.pink{background:#ff6b9d} .lav{background:#b8a4ed} .mint{background:#a4d4c5} .sky{background:#92c2f4} .peach{background:#ffb084} .white{background:#f5f0e0}

.notches{display:flex;gap:clamp(2rem,10vw,9rem);justify-content:center;margin-top:1.5rem}
.notches figure{display:flex;flex-direction:column;align-items:center;gap:1rem;max-width:14rem}
.notches img{width:66px}

.demo{width:min(640px,100%);background:#fff;color:#0a0a0a;border-radius:16px;padding:1rem 1.25rem;text-align:left;font:600 clamp(1rem,2.4vw,1.35rem) Consolas,monospace}
.type{display:inline-block;white-space:nowrap;overflow:hidden;vertical-align:bottom;width:28ch;border-right:3px solid #92c2f4;animation:type 6s steps(28) infinite}
@keyframes type{0%{width:0}55%,100%{width:28ch}}
.made{animation:pop 6s infinite;background:#a4d4c5;color:#0a0a0a;border-radius:16px;padding:.9rem 1.2rem;text-align:left;font-weight:600}
@keyframes pop{0%,58%{opacity:0;transform:scale(.6)}66%{opacity:1;transform:scale(1.08)}72%,96%{opacity:1;transform:scale(1)}100%{opacity:0}}
.keys{display:grid;grid-template-columns:repeat(4,1fr);gap:1.5rem;width:100%;margin-top:1rem;text-align:left}
.keys b{display:block;font-size:1.1rem}

.shot{max-height:52vh;width:auto;border-radius:16px;border:1px solid #e4decf}
figure figcaption{text-align:center;margin-top:1rem}
.pair{display:grid;grid-template-columns:1fr 1fr;gap:1rem}
.pair img{height:min(56vh,440px);width:100%;object-fit:cover;object-position:top;border-radius:16px}

.dots{position:fixed;right:12px;top:50%;transform:translateY(-50%);z-index:9;display:grid;gap:6px}
.dots a{width:12px;height:12px;border-radius:99px;background:rgba(10,10,10,.35);border:0;transition:height .4s cubic-bezier(.34,1.56,.64,1)}
.dots a.on{height:30px;background:#0a0a0a}

/* spring: only hides content when the script is running and motion is welcome */
@media(prefers-reduced-motion:no-preference){
  .js section .in-wrap>*{opacity:0;transform:translateY(70px) scale(.94);transition:opacity .35s,transform .8s cubic-bezier(.34,1.56,.64,1)}
  .js section.seen .in-wrap>*{opacity:1;transform:none}
  .js section.seen .in-wrap>*:nth-child(2){transition-delay:.08s}
  .js section.seen .in-wrap>*:nth-child(n+3){transition-delay:.16s}
}
@media(prefers-reduced-motion:reduce){*{animation:none!important;scroll-behavior:auto!important}}
@media(max-width:820px){
  .split{grid-template-columns:1fr;gap:1.5rem;text-align:center}
  .split p{margin-inline:auto}
  .keys{grid-template-columns:1fr 1fr}
  .float{width:128px;font-size:.78rem;padding:.55rem}
  .float.extra{display:none}
  .float{top:auto!important;bottom:1%!important}
  .float.pink,.float.mint{display:none}
  .shot{max-height:30vh;margin-inline:auto}
  .dots{display:none}
}

.belt{position:absolute;left:0;bottom:1.25rem;display:flex;width:max-content;animation:belt 84s linear infinite}
.belt.back{animation-direction:reverse}
.belt span{margin-right:1rem;padding:.55rem 1rem;border-radius:14px;font-weight:600;font-size:.92rem;color:#0a0a0a;white-space:nowrap}
.belt.top{bottom:auto;top:4.75rem}
@keyframes belt{to{transform:translateX(-50%)}}
.duo{display:grid;grid-template-columns:1fr 1fr;gap:3rem;align-items:start;text-align:center}
.duo figure{display:flex;flex-direction:column;align-items:center;gap:.75rem}
.duo .shot{max-height:44vh}
.about{margin-top:1rem;padding-top:2rem;border-top:1px solid #e4decf}
.notches img{width:50px}
@media(max-width:820px){
  section{padding-top:8rem;padding-bottom:5rem}
  .hero .panel{height:auto;width:min(196px,54vw)}
  .notches{gap:2.5rem}
  .notches img{width:24px}
  .notches figcaption{font-size:.9rem;text-align:center}
  .pair{gap:.6rem}
  .pair img{height:auto;object-fit:contain}
  .duo{gap:1rem}
  .duo .shot{max-height:30vh}
  .duo h2{font-size:1.15rem}
  .duo p{font-size:.85rem}
}

h2{font-size:clamp(2rem,4.4vw,3.4rem)}
.data .step i{background:#a4d4c5}
.ic{width:1.4em;height:1.4em;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round;vertical-align:-.3em}
.btn{display:inline-flex;gap:.5rem;align-items:center}
kbd{font:600 1rem Inter,sans-serif;background:#fffaf0;border:2px solid #0a0a0a;border-bottom-width:4px;border-radius:10px;padding:.25rem .7rem}
.keyrow{display:flex;gap:.5rem;justify-content:center;flex-wrap:wrap}
.live{display:flex;gap:clamp(1.25rem,6vw,4rem);align-items:center;justify-content:center;margin:1.5rem 0}
.stack{display:grid}.stack>*{grid-area:1/1}
.live .stack img{width:76px}
.state{width:210px;border-radius:24px;padding:1.5rem;text-align:left;font-weight:600}
.state .ic{width:2.6rem;height:2.6rem;display:block;margin-bottom:.75rem}
.a{animation:swapA 5s infinite}.b{animation:swapB 5s infinite;opacity:0}
@keyframes swapA{0%,45%{opacity:1;transform:scale(1)}50%,95%{opacity:0;transform:scale(.8)}100%{opacity:1;transform:scale(1)}}
@keyframes swapB{0%,45%{opacity:0;transform:scale(.8)}55%,95%{opacity:1;transform:scale(1)}100%{opacity:0;transform:scale(.8)}}
.flow{display:flex;gap:clamp(.5rem,2.5vw,1.5rem);align-items:flex-start;justify-content:center;flex-wrap:wrap}
.step{display:flex;flex-direction:column;align-items:center;gap:.4rem;font-weight:600;font-size:.9rem;min-width:4.5rem}
.step i{display:grid;place-items:center;width:64px;height:64px;border-radius:20px;background:#fffaf0;font-style:normal}
.step .ic{width:30px;height:30px}
.big{display:flex;gap:1.5rem;justify-content:center}
.big .ic{width:2.4rem;height:2.4rem}
.chips{display:flex;gap:.5rem;justify-content:center;margin-top:1rem}
.chips span{background:#fffaf0;border-radius:99px;padding:.3rem .9rem;font-weight:600}
.belt{bottom:.75rem}.belt span{padding:.3rem .8rem;font-size:.8rem}
.hero{padding-bottom:3.5rem}
.hero .float{margin-bottom:2rem}
@media(max-width:820px){
  .live .stack img{width:40px}
  .state{width:160px;padding:1rem}
  .step i{width:52px;height:52px;border-radius:16px}
  .step{min-width:3.6rem;font-size:.75rem}
  .hero .float{display:none}
}

.edge-notch{position:absolute;right:0;top:50%;transform:translateY(-50%);z-index:2}
.edge-notch img{width:36px}
.dots{right:auto;left:12px}
#s2 .center{align-items:flex-start;text-align:left;padding-left:clamp(0rem,6vw,6rem)}
#s2 .state{width:min(300px,62vw);font-size:1.2rem}
#s2 .keyrow{justify-content:flex-start}
.morph{width:min(640px,100%);min-height:8rem;align-items:center;justify-items:center}
.morph .demo{width:100%;animation:typed 7s infinite}
.morph .type{animation:type 7s steps(28) infinite}
.morph .made{width:min(320px,100%);font:600 1.25rem/1.4 Inter,sans-serif;padding:1.25rem 1.4rem;border-radius:24px;animation:card 7s cubic-bezier(.34,1.56,.64,1) infinite}
.made small{display:flex;gap:.4rem;align-items:center;font-weight:400;margin-top:.5rem}
.enter i{animation:press 7s infinite}
@keyframes type{0%{width:0}45%,100%{width:28ch}}
@keyframes typed{0%,55%{opacity:1;transform:scale(1)}60%,96%{opacity:0;transform:scale(.5)}100%{opacity:1;transform:scale(1)}}
@keyframes card{0%,57%{opacity:0;transform:scale(.5)}66%,94%{opacity:1;transform:scale(1)}100%{opacity:0;transform:scale(.5)}}
@keyframes press{0%,50%,62%,100%{transform:scale(1);background:#fffaf0}55%{transform:scale(.82);background:#a4d4c5}}
@media(prefers-reduced-motion:reduce){.morph .demo{opacity:0}}
@media(max-width:820px){
  .edge-notch img{width:28px}
  .hero .float{display:block;width:88px;font-size:.7rem;padding:.45rem;border-radius:12px;top:auto!important;margin:0}
  .hero .float.pink,.hero .float.mint{left:1.5%!important;right:auto!important;bottom:36%!important}
  .hero .float.mint{left:auto!important;right:1.5%!important}
  .hero .float.sky,.hero .float.lav{display:block;left:1%!important;right:auto!important;bottom:23%!important}
  .hero .float.lav{left:auto!important;right:1%!important}
  .hero .float.white,.hero .float.peach{bottom:10%!important;left:2%!important}
  .hero .float.peach{left:auto!important;right:2%!important}
}

.scene{width:min(360px,100%);height:250px;align-items:center;justify-items:center;text-align:left}
.bar{width:100%;background:#fffaf0;border-radius:16px;padding:1rem 1.2rem;font:600 1.15rem Consolas,monospace;animation:bar 12s infinite}
.typed{display:inline-block;overflow:hidden;white-space:nowrap;vertical-align:bottom;border-right:3px solid #0a0a0a;animation:typ 12s steps(21) infinite}
.task{width:min(300px,100%);background:#e8b94a;border-radius:24px;padding:1.1rem 1.25rem;font-weight:600;animation:task 12s infinite}
.t{display:flex;gap:.6rem;align-items:center;font-size:1.2rem}
.o,.box{width:18px;height:18px;border:2px solid #0a0a0a;border-radius:99px;flex:none}
.box{border-radius:6px;width:16px;height:16px}
.tick{background:#0a0a0a}
.star{margin-left:auto;font-size:1.5rem;animation:star 12s infinite}
.task ul{list-style:none;font-weight:400;overflow:hidden;animation:subs 12s infinite}
.task li{display:flex;gap:.6rem;align-items:center;margin-top:.6rem}
.s1{animation:s1 12s infinite}.s2{animation:s2 12s infinite}
.meta{display:flex;justify-content:space-between;margin-top:.9rem;font-size:.9rem}
.meta .tag,.date>span{background:#fffaf0;border-radius:99px;padding:.15rem .7rem;text-align:center}
.d1{animation:d1 12s infinite}.d2{animation:d2 12s infinite}
.cal{width:260px;background:#fffaf0;border-radius:24px;padding:.9rem 1rem;animation:cal 12s infinite}
.cal .grid{display:grid;grid-template-columns:repeat(7,1fr);text-align:center;font-size:.8rem;margin-top:.4rem}
.cal i{font-style:normal;line-height:1.9;border-radius:99px}.cal .now{outline:2px solid #0a0a0a}
.cal .pick{animation:pick 12s infinite}
.f1 i,.f2 i{font:600 1.6rem Poppins,sans-serif}
.f1 i{animation:l1 12s infinite}.f2 i{animation:l2 12s infinite}.f3 i{animation:l3 12s infinite}.f4 i{animation:l4 12s infinite}
@keyframes typ{0%{width:0}18%,100%{width:21ch}}
@keyframes bar{0%,22%{opacity:1;transform:none}26%,97%{opacity:0;transform:scale(.6)}100%{opacity:1}}
@keyframes task{0%,22%{opacity:0;transform:scale(.6)}28%{opacity:1;transform:scale(1.05)}31%,40%{opacity:1;transform:none}44%,58%{opacity:0;transform:scale(.9)}63%,96%{opacity:1;transform:none}100%{opacity:0}}
@keyframes cal{0%,41%{opacity:0;transform:translateY(30px)}46%,57%{opacity:1;transform:none}61%,100%{opacity:0;transform:translateY(30px)}}
@keyframes pick{0%,50%{background:transparent;color:#0a0a0a}52%,100%{background:#0a0a0a;color:#fffaf0}}
@keyframes d1{0%,52%{opacity:1}53%,100%{opacity:0}}@keyframes d2{0%,52%{opacity:0}53%,100%{opacity:1}}
@keyframes star{0%,30%{transform:scale(0)}35%{transform:scale(1.6)}39%,100%{transform:scale(1)}}
@keyframes subs{0%,66%{max-height:0}74%,100%{max-height:5rem}}
@keyframes s1{0%,67%{opacity:0}72%,100%{opacity:1}}@keyframes s2{0%,75%{opacity:0}80%,100%{opacity:1}}
@keyframes l1{0%,8%,38%,100%{background:#fffaf0;transform:none}12%,34%{background:#0a0a0a;color:#fffaf0;transform:scale(1.12)}}
@keyframes l2{0%,27%,42%,100%{background:#fffaf0;transform:none}31%,39%{background:#0a0a0a;color:#fffaf0;transform:scale(1.12)}}
@keyframes l3{0%,41%,63%,100%{background:#fffaf0;transform:none}45%,59%{background:#0a0a0a;color:#fffaf0;transform:scale(1.12)}}
@keyframes l4{0%,64%,96%,100%{background:#fffaf0;transform:none}68%,92%{background:#0a0a0a;color:#fffaf0;transform:scale(1.12)}}
@media(prefers-reduced-motion:reduce){.bar,.cal,.d1{opacity:0}}

.brand{display:flex;gap:.55rem;align-items:center}
.brand img{width:36px;height:36px}
.biglogo{width:clamp(80px,12vw,130px)}

/* things happen to the floating cards: ticked off, starred, recoloured */
.hero .float::before{content:"";display:inline-block;width:.85em;height:.85em;margin-right:.45em;border:2px solid #0a0a0a;border-radius:99px;vertical-align:-.05em}
.hero .float::after{content:"\\2605";position:absolute;top:-.55em;right:-.3em;font-size:1.9em;transform:scale(0);text-shadow:0 0 3px #fffaf0,0 0 3px #fffaf0}
.hero .float.pink,.hero .float.white{animation:float 5s ease-in-out infinite alternate,gone 10s infinite;text-decoration-thickness:2px}
.hero .float.pink::before,.hero .float.white::before{animation:tick 10s infinite;animation-delay:inherit}
.hero .float.white{animation-name:float,gone2}.hero .float.white::before{animation-name:tick2}
.hero .float.lav::after,.hero .float.mint::after{animation:imp 10s infinite;animation-delay:inherit}
.hero .float.mint::after{animation-name:imp2}
.hero .float.sky{animation:float 5s ease-in-out infinite alternate,hue 10s infinite}
.hero .float.peach{animation:float 5s ease-in-out infinite alternate,hue2 10s infinite}
@keyframes tick{0%,44%{background:rgba(30,31,34,.17);box-shadow:none}48%,66%{background:#0a0a0a;box-shadow:inset 0 0 0 2px #fffaf0}70%,100%{background:rgba(30,31,34,.17)}}
@keyframes gone{0%,44%{opacity:1;scale:1;text-decoration-line:none}48%{scale:1.12;text-decoration-line:line-through}56%{opacity:1;scale:1;text-decoration-line:line-through}62%,70%{opacity:0;scale:.3}78%{opacity:1;scale:1.1;text-decoration-line:none}82%,100%{opacity:1;scale:1}}
@keyframes tick2{0%,74%{background:rgba(30,31,34,.17);box-shadow:none}78%,94%{background:#0a0a0a;box-shadow:inset 0 0 0 2px #fffaf0}98%,100%{background:rgba(30,31,34,.17)}}
@keyframes gone2{0%{opacity:0;scale:.3}8%{opacity:1;scale:1.1}12%,74%{opacity:1;scale:1;text-decoration-line:none}78%{scale:1.12;text-decoration-line:line-through}88%{opacity:1;scale:1;text-decoration-line:line-through}95%,100%{opacity:0;scale:.3}}
@keyframes imp{0%,24%{transform:scale(0)}29%{transform:scale(1.7) rotate(20deg)}33%,85%{transform:scale(1)}90%,100%{transform:scale(0)}}
@keyframes imp2{0%,59%{transform:scale(0)}64%{transform:scale(1.7) rotate(-20deg)}68%,95%{transform:scale(1)}100%{transform:scale(0)}}
@keyframes hue{0%,30%{background:#92c2f4}36%,60%{background:#b8a4ed}66%,90%{background:#a4d4c5}100%{background:#92c2f4}}
@keyframes hue2{0%,20%{background:#ffb084}28%,52%{background:#ff6b9d}60%,86%{background:#92c2f4}100%{background:#ffb084}}

.duel{justify-items:center;align-items:center}
.duel img{height:min(70vh,640px);width:auto;max-width:none;border-radius:20px;animation:big 8s ease-in-out infinite}
.duel .db{animation-name:small}
@keyframes big{0%,40%{transform:translateX(-24%) scale(1);z-index:2}50%,90%{transform:translateX(42%) scale(.7);z-index:1}100%{transform:translateX(-24%) scale(1);z-index:2}}
@keyframes small{0%,40%{transform:translateX(42%) scale(.7);z-index:1}50%,90%{transform:translateX(-24%) scale(1);z-index:2}100%{transform:translateX(42%) scale(.7);z-index:1}}
@media(prefers-reduced-motion:reduce){.duel .da{transform:translateX(-24%)}.duel .db{transform:translateX(42%) scale(.7)}}
@media(max-width:820px){.duel img{height:auto;width:min(200px,52vw)}}

.float .long{display:block;font-weight:400;font-size:.82em;line-height:1.35;margin-top:.35rem}
.float .sub{display:block;font-weight:400;font-size:.84em;margin-top:.3rem}
.float .sub::before{content:"";display:inline-block;width:.7em;height:.7em;margin-right:.45em;border:2px solid #0a0a0a;border-radius:4px}
.float .done{text-decoration:line-through}.float .done::before{background:#0a0a0a}
.chips-s{display:flex;flex-wrap:wrap;gap:.3rem;margin-top:.5rem}
.chips-s em{font-style:normal;font-weight:400;font-size:.76em;background:#fffaf0;border-radius:99px;padding:.05rem .55rem}
.white .chips-s em{background:#fff}
.hero .float.x::after{content:none}
@media(max-width:1200px),(max-height:760px){.hero .float.x{display:none}}
@media(max-width:820px){.hero .float .long{display:none}.hero .float .chips-s{margin-top:.25rem;gap:.15rem}.hero .float .chips-s em{padding:0 .3rem}}

.cta{display:inline-flex;align-items:center;gap:.9rem;background:#0a0a0a;color:#fffaf0;text-decoration:none;font:600 1.45rem Poppins,sans-serif;padding:.7rem 1.8rem .7rem .7rem;border-radius:999px;position:relative;animation:ring 2.6s ease-out infinite}
.cta img{width:54px;height:54px;background:#fffaf0;border-radius:99px;padding:8px}
.cta:hover{transform:scale(1.04)}
@keyframes ring{0%{box-shadow:0 0 0 0 rgba(255,250,240,.95)}70%,100%{box-shadow:0 0 0 20px rgba(255,250,240,0)}}
@media(max-width:820px){.cta{font-size:1.05rem;gap:.6rem;padding:.5rem 1.1rem .5rem .5rem}.cta img{width:40px;height:40px;padding:6px}}

.intro .in-wrap{gap:1rem}
.intrologo{width:clamp(110px,18vw,190px)}
h1.name{font-size:clamp(5rem,16vw,11rem);line-height:.95;letter-spacing:-.05em}
.sub-h{font:600 clamp(1.3rem,2.8vw,2rem)/1.3 Poppins,sans-serif;text-wrap:balance}
.intro .cta{margin-top:1rem}
h2.h-hero{font-size:clamp(2.1rem,4.6vw,3.8rem)}

/* measured from the app's own cards: Poppins title 11.5, Inter notes 10.5, radius 12, pad 10; sizes in em */
.hero .float{font-family:Inter,sans-serif;font-weight:400;font-size:14px;line-height:1.25;width:15.5em;padding:.95em .9em .8em 2.8em;border-radius:1.05em;color:#1e1f22}
.hero .float.pink{background:#f9ded7;font-size:18px}
.hero .float.lav{background:#f3d08c;font-size:17px}
.hero .float.white{background:#b8d4f5;font-size:16px}
.hero .float.mint{font-size:13px}
.hero .float.sky{background:#9cc4f0;font-size:13px}
.hero .float.peach{background:#f3d08c;font-size:13.5px}
.hero .float.x{font-size:13.5px;animation:float 6s ease-in-out infinite alternate}
.float .tt{display:block;font-family:Poppins,sans-serif;font-weight:600;line-height:1.45;letter-spacing:0}
.hero .float::before{position:absolute;left:.9em;top:1.1em;width:1.2em;height:1.2em;margin:0;border:0;background-color:rgba(30,31,34,.17)}
.float .long{font-size:.91em;line-height:1.2;margin-top:.1em;color:#45464b;opacity:1}
.float .sub{position:relative;font-size:.91em;margin-top:.5em}
.float .sub:first-of-type{margin-top:.6em;padding-top:.6em;border-top:1px solid rgba(30,31,34,.14)}
.float .sub::before{position:absolute;left:-2.05em;width:1.2em;height:1.2em;margin:0;border:0;border-radius:99px;background:rgba(30,31,34,.17)}
.float .sub:first-of-type::before{top:.65em}
.float .done{text-decoration:line-through;color:#55565b}
.float .done::before{content:"\\2713";background:#1e1f22;color:#fff;font-size:.8em;left:-2.55em;width:1.5em;height:1.5em;display:grid;place-items:center}
.foot{display:flex;justify-content:space-between;align-items:center;gap:.5em;margin-top:.9em}
.foot .cat{font-weight:600;font-size:.76em;text-transform:uppercase;color:#55565b}
.foot em{font:600 .76em Poppins,sans-serif;font-style:normal;background:rgba(30,31,34,.11);border-radius:99px;padding:.2em .8em;white-space:nowrap}
.hero .float::after{top:.55em;right:.55em;width:1.6em;height:1.6em;display:grid;place-items:center;font-size:1em;border-radius:99px;background:#1e1f22;color:#f3d08c;text-shadow:none}
@media(max-width:820px){
  .hero .float{width:8.8em;font-size:11px;padding:.7em .5em .6em 2.2em}
  .hero .float.pink,.hero .float.lav,.hero .float.white{font-size:11px;width:9em}
  .hero .float.mint,.hero .float.sky,.hero .float.peach{font-size:9.5px;width:9em}
  .hero .float::before{left:.5em;top:.85em}
  .float .sub::before{left:-1.7em}.float .done::before{left:-2.1em}
  .foot{flex-wrap:wrap;margin-top:.5em;gap:.2em}
}

:root{color-scheme:light}
:focus-visible{outline:3px solid currentColor;outline-offset:3px}
.foot .cat,.float .done,.float .long{color:#2f3035}
.dots a{position:relative}.dots a::after{content:"";position:absolute;inset:-3px -8px}
.legal{max-width:680px}.legal p{margin-top:1rem}
.legal footer{display:flex;flex-wrap:wrap;gap:0 1.5rem;margin-top:2rem;border-top:1px solid #e4decf;padding-top:1rem}
.legal a{color:#1557ad}.legal footer a{display:inline-flex;align-items:center;min-height:44px}
@media(prefers-reduced-motion:reduce){*::before,*::after{animation:none!important}}

/* cards must never cover the headline or be cut by the panel */
@media(min-width:821px) and (max-width:1439px),(min-width:821px) and (max-height:760px){
  .hero .float,.hero .float.pink,.hero .float.lav,.hero .float.white,.hero .float.mint,.hero .float.sky,.hero .float.peach{font-size:11px}
  h2.h-hero{font-size:2.6rem}
}
@media(max-width:820px){
  .hero .panel{width:min(196px,48vw)}
  .hero .float,.hero .float.pink,.hero .float.lav,.hero .float.white,.hero .float.mint,.hero .float.sky,.hero .float.peach{font-size:2.45vw;width:9.4em}
}

.palette,.arr{width:min(100%,380px);text-align:left;font-family:Inter,sans-serif;color:#1e1f22}
.palette{background:#fffdf6;border:1px solid #e4decf;border-radius:14px;overflow:hidden;font-size:14px;box-shadow:0 10px 24px rgba(30,31,34,.1)}
.pin{position:relative;height:3em;border-bottom:1px solid #e4decf}
.pin kbd{position:absolute;right:.7em;top:.6em;font:600 .8em Inter,sans-serif;background:#f0ead9;border:0;border-radius:6px;padding:.25em .7em;color:#55565b;box-shadow:none}
.q{position:absolute;left:.9em;top:.75em;white-space:nowrap;overflow:hidden;border-right:1px solid #1e1f22;line-height:1.4;width:0}
.q1{animation:type1 10s steps(3,end) infinite}.q2{animation:type2 10s steps(6,end) infinite;opacity:0}
.plist{position:relative;height:9.4em}
.res{position:absolute;inset:.45em}.r1{animation:res1 10s infinite}.r2{opacity:0;animation:res2 10s infinite}
.prow{display:grid;grid-template-columns:auto 1fr auto;align-items:center;column-gap:.6em;padding:.45em .7em;border-radius:10px}
.prow.sel{background:#e8e2ce}
.prow u{width:8px;height:8px;border-radius:99px}.prow b{grid-column:2;font-weight:600}.prow em{grid-column:3;font-style:normal;font-size:.85em;color:#45464b}
.prow i{grid-column:2/4;font-style:normal;font-size:.85em;color:#45464b}
.pfoot{position:relative;display:flex;justify-content:flex-end;border-top:1px solid #e4decf;padding:.55em .9em;font-size:.82em;color:#45464b}
.m{position:absolute;left:.9em}.m1{animation:res1 10s infinite}.m2{opacity:0;animation:res2 10s infinite}
@keyframes type1{0%{width:0}14%,46%{width:1.7em}50%,100%{width:0}}
@keyframes type2{0%,52%{width:0}68%,96%{width:3.4em}100%{width:0}}
.q1{animation-name:type1,res1;animation-duration:10s,10s;animation-timing-function:steps(3,end),linear;animation-iteration-count:infinite,infinite}
.q2{animation-name:type2,res2;animation-duration:10s,10s;animation-timing-function:steps(6,end),linear;animation-iteration-count:infinite,infinite}
@keyframes res1{0%,48%{opacity:1}50%,98%{opacity:0}100%{opacity:1}}
@keyframes res2{0%,48%{opacity:0}50%,98%{opacity:1}100%{opacity:0}}
.abar{display:flex;justify-content:space-between;align-items:center;background:#f0ead9;border-radius:12px;padding:.4em .4em .4em .9em;font-weight:600;font-size:13px;margin-bottom:6px}
.abar span{background:#1e1f22;color:#fff;border-radius:8px;padding:.3em .9em}
.agrid{position:relative;height:272px}
.bx{position:absolute;padding:3px}
.bx>div{height:100%;border-radius:12px;padding:8px 8px;position:relative;animation:wig 12s infinite}
.bx b{display:block;font:600 12px/1.35 Poppins,sans-serif;padding-right:36px}
.bx small{position:absolute;right:6px;top:6px;width:32px;height:20px}
.bx small span{position:absolute;inset:0;background:rgba(30,31,34,.88);color:#fff;border-radius:99px;font:700 10px/20px Poppins,sans-serif;text-align:center}
.bxA>div{background:#f3d08c}.bxB>div{background:#9cc4f0}.bxC>div{background:#b8d4f5}.bxD>div{background:#f9ded7}
.z{opacity:0}.z0{opacity:1;animation:z 12s infinite}.z1{animation:z 12s infinite -9s}.z2{animation:z 12s infinite -6s}.z3{animation:z 12s infinite -3s}
@keyframes z{0%,23%{opacity:1}25%,100%{opacity:0}}
@keyframes wig{0%,2%,6%,100%{transform:none}1%,3%{transform:rotate(-.6deg)}2.5%,4%{transform:rotate(.6deg)}}
@media(max-width:820px){.palette{font-size:12px}.agrid{height:184px}.arr,.palette{width:min(100%,320px)}.abar{font-size:11px}
  .bx>div{padding:4px 8px}.bx b{font-size:11px}}
@media(prefers-reduced-motion:reduce){.q1{width:1.7em}}
/*ARRANGE*/

.duo{align-items:end}
@media(max-width:820px){
  .duo{grid-template-columns:1fr;gap:1.1rem;justify-items:center}
  .duo figure{gap:.4rem;width:100%}
  .plist{height:8.8em}.agrid{height:168px}
  .duo kbd{font-size:.8rem}.duo h2{margin:0}
}

.duo{align-items:start}
.arr{--r:108px}
.duo figure:last-child{min-height:calc(var(--r)*4 + 190px)}
.agrid{overflow:visible}
.bx>div{display:flex;flex-direction:column;overflow:hidden;line-height:1.3}
.bx b{font-size:12px}
.bx i{font-style:normal;font-size:10.5px;color:#2f3035;padding-right:4px}
.bx ul{list-style:none;margin:3px 0 0;padding:3px 0 0;border-top:1px solid rgba(30,31,34,.14);font-size:10.5px}
.bx li::before{content:"";display:inline-block;width:9px;height:9px;border-radius:9px;background:rgba(30,31,34,.2);margin-right:5px}
.bx li.ok{text-decoration:line-through}.bx li.ok::before{background:#1e1f22}
.bx p{margin:auto 0 0;display:flex;justify-content:space-between;align-items:center}
.bx p s{text-decoration:none;font:600 9px Inter,sans-serif;text-transform:uppercase}
.bx p em{font:600 9px/1.6 Poppins,sans-serif;font-style:normal;background:rgba(30,31,34,.11);border-radius:99px;padding:0 7px}
@media(max-width:820px){
  .arr{--r:104px}
  .duo figure:last-child{min-height:calc(var(--r)*4 + 130px)}
  .bx b{font-size:11px}.bx i,.bx ul{font-size:9.5px}
}

header{inset:.6rem 1rem auto;max-width:1200px;margin-inline:auto;padding:.3rem .35rem .3rem .9rem;background:#fffaf0;border:1px solid #e4decf;border-radius:999px}
header .brand{color:#0a0a0a;text-decoration:none;font:600 1.2rem Poppins,sans-serif;min-height:44px}
header .brand img{width:30px;height:30px}
header nav{display:flex;gap:.35rem}
header nav a,.legal footer a{display:inline-flex;align-items:center;min-height:44px;padding:0 1.05rem;border-radius:999px;background:#f5f0e0;color:#0a0a0a;font:600 .9rem Inter,sans-serif;text-decoration:none;transition:background .15s,transform .15s}
header nav a:hover,.legal footer a:hover{background:#e8b94a}
header nav a:active,.legal footer a:active{transform:translateY(1px)}
header nav a.get{background:#0a0a0a;color:#fffaf0}
header nav a.get:hover{background:#33312c}
.legal footer{gap:.5rem}
.legal p a{color:#4b3fd6;font-weight:600;text-decoration-thickness:2px;text-underline-offset:4px}
@media(max-width:400px){header{inset-inline:.5rem;padding-left:.6rem}header nav{gap:.25rem}header nav a{padding:0 .7rem;font-size:.82rem}}

/* phones: every section is exactly one screen and snaps, content sits just under the header */
@media(max-width:820px){
  html{scroll-snap-type:y mandatory}
  section{min-height:100vh;min-height:100dvh;padding-top:4.75rem;padding-bottom:1.25rem}
  .hero .in-wrap{gap:1.25rem}
  h2.h-hero{font-size:clamp(1.9rem,8.6vw,2.6rem)}
  .hero .panel{width:min(56vw,31dvh);height:auto}
  .hero .float,.hero .float.pink,.hero .float.lav,.hero .float.white,.hero .float.mint,.hero .float.sky,.hero .float.peach{font-size:2.3vw}
}

@media(max-width:820px){
  /* search and arrange each get their own screen */
  section.cari{padding-block:0;overflow:visible}
  section.cari .duo{gap:0}
  section.cari .duo figure{min-height:100vh;min-height:100dvh;justify-content:center;padding:4.75rem 0 1.25rem;scroll-snap-align:start;scroll-snap-stop:always;gap:.8rem}
  .arr{--r:104px}
  .hero .float.lav .tt,.hero .float.mint .tt{padding-right:1.6em}
  .dots a{background:rgba(10,10,10,.45)}
  .dots a.on{background:#0a0a0a}
}
'''

SCRIPT = '''
document.documentElement.classList.add('js');
const secs=[...document.querySelectorAll('section')], dots=[...document.querySelectorAll('.dots a')];
const io=new IntersectionObserver(es=>es.forEach(e=>{
  e.target.classList.toggle('seen',e.isIntersecting);
  if(e.isIntersecting) dots.forEach((d,i)=>d.classList.toggle('on',secs[i]===e.target));
}),{threshold:.35});
secs.forEach(s=>io.observe(s));
'''


def card(cls, pos, delay, title, meta):
    return f'<div class="float {cls}" style="{pos};animation-delay:-{delay}s" aria-hidden="true"><span class="tt">{title}</span>{meta}</div>'


COL = ['pink', 'sky', 'mint', 'lav', 'peach', 'white']
TASKS = ['Bayar listrik', 'Beli galon', 'Balas email', 'Baca bab 4', 'Telepon bengkel', 'Kirim revisi',
         'Jemput paket', 'Cuci sepatu', 'Rapat Senin', 'Isi bensin', 'Siapkan laporan', 'Beli kado']


def belt(cls='', start=0):
    one = ''.join(f'<span class="{COL[i % 6]}">{TASKS[(i + start) % 12]}</span>' for i in range(36))  # one half must be wider than any screen
    return f'<div class="belt {cls}" aria-hidden="true">{one}{one}</div>'


def ic(d):
    return f'<svg class="ic" viewBox="0 0 24 24" aria-hidden="true"><path d="{d}"/></svg>'


DOWN = ic('M12 3v12M7 10l5 5 5-5M4 20h16')
SUN = ic('M12 8a4 4 0 1 0 0 8 4 4 0 1 0 0-8M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.500 17.500L19 19M19 5l-1.500 1.500M6.500 17.500L5 19')
MOON = ic('M20 14A8 8 0 1 1 10 4a7 7 0 0 0 10 10z')
CLOCK = ic('M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 7v5l3 2')
PEN = ic('M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3')
CAL = ic('M4 6h16v14H4zM4 10h16M8 3v4M16 3v4')
TAG = ic('M3 12V4h8l10 10-8 8zM7.500 8h.01')
CHECK = ic('M5 12l5 5L20 7')
SEARCH = ic('M10 4a6 6 0 1 0 0 12 6 6 0 1 0 0-12M15 15l5 5')
MOUSE = ic('M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zM12 3v7M12 10h6')
WIN = ic('M4 5h16v11H4zM9 20h6M12 16v4')
SWAP = ic('M4 8h15l-4-4M20 16H5l4 4')
NOSERVER = ic('M5 4h14v6H5zM5 14h14v6H5zM3 21L21 3')
CLOUD = ic('M7 18a4 4 0 0 1 0-8 6 6 0 0 1 11 1 3.500 3.500 0 0 1 0 7z')


def row(title, hint, note='', dot='#f4d18c', sel=''):
    n = f'<i>{note}</i>' if note else ''
    d = f'<u style="background:{dot}"></u>' if dot else ''
    return f'<div class="prow {sel}">{d}<b>{title}</b><em>{hint}</em>{n}</div>'


def finder():
    """The app's search box (features/palette), typing a word and then `>` action mode."""
    q1 = row('Kirim revisi denah ke klien', 'Kerja', 'Pakai file versi terakhir, cek ukuran pintu.', sel='sel')
    q2 = row('Tema: Terang', '', dot='', sel='sel') + row('Tema: Gelap (aktif)', '', dot='') + row('Tema: Ikuti sistem', '', dot='')
    return ('<div class="palette" role="img" aria-label="Kotak pencarian See: mengetik rev menampilkan tugas, mengetik tanda lebih besar menampilkan aksi">'
            '<div class="pin"><span class="q q1">rev</span><span class="q q2">&gt; tema</span><kbd>Esc</kbd></div>'
            f'<div class="plist"><div class="res r1">{q1}</div><div class="res r2">{q2}</div></div>'
            '<div class="pfoot"><span class="m m1">Ketik &gt; untuk mode aksi</span><span class="m m2">Mode aksi aktif</span><span>Panah · Enter</span></div></div>')


def arranger():
    """Arrange mode: the first card steps through the app's presets 1x1, 2x1, 1x2, 2x2."""
    def pills(*v):
        return ''.join(f'<span class="z z{i}">{x}</span>' for i, x in enumerate(v))

    def card(c, title, note, cat, date, sizes, extra=''):
        return (f'<div class="bx bx{c}"><div><b>{title}</b><i>{note}</i>{extra}'
                f'<p><s>{cat}</s><em>{date}</em></p><small>{sizes}</small></div></div>')

    body = (card('A', 'Kirim revisi denah', 'Pakai file versi terakhir.', 'Kerja', 'Hari ini', pills('1x1', '2x1', '1x2', '2x2'),
                 '<ul><li class="ok">Cek ukuran pintu</li><li>Ekspor PDF</li></ul>')
            + card('B', 'Bayar listrik', 'Token, sebelum habis.', 'Rumah', 'Hari ini', '<span>1x1</span>')
            + card('C', 'Beli galon', 'Dua galon.', 'Rumah', 'Besok', '<span>1x1</span>')
            + card('D', 'Baca bab 4', 'Fokus ke contoh soal.', 'Kelas', '28 Des', pills('1x1', '2x1', '2x1', '2x1')))
    return ('<div class="arr" role="img" aria-label="Mode Atur Tata Letak: kartu diseret mouse untuk pindah tempat, lalu ukurannya diklik: 1x1, 2x1, 1x2, 2x2">'
            f'<div class="abar">Atur Tata Letak<span>Selesai</span></div><div class="agrid">{body}<span class="tap"></span>'
            '<svg class="cur" viewBox="0 0 24 24"><path d="M5 2l14 11.5-6.3.6 3.6 6.8-3 1.6-3.6-6.9L5 20z"/></svg></div></div>')


def arrange_css():
    # (column, row, width, height) per size of card A; D widens so no slot is left empty
    states = {'A': [(0, 0, 1, 1), (0, 0, 2, 1), (0, 0, 1, 2), (0, 0, 2, 2)],
              'B': [(1, 0, 1, 1), (0, 1, 1, 1), (1, 0, 1, 1), (0, 2, 1, 1)],
              'C': [(0, 1, 1, 1), (1, 1, 1, 1), (1, 1, 1, 1), (1, 2, 1, 1)],
              'D': [(1, 1, 1, 1), (0, 2, 2, 1), (0, 2, 2, 1), (0, 3, 2, 1)]}

    # 16s loop: 0-34% drag two cards (normal mode), then arrange mode: click the size pill four times
    def kf(name, stops):
        return f'@keyframes {name}{{' + ''.join(f'{p}{{{v}}}' for p, v in stops) + '}'

    def box(c, r, w, h):
        return f'left:{c * 50}%;top:calc(var(--r)*{r});width:{w * 50}%;height:calc(var(--r)*{h})'

    def sizes(values):
        return [('42%', values[0]), ('46%,58%', values[1]), ('62%,72%', values[2]),
                ('76%,86%', values[3]), ('90%,100%', values[0])]

    def run(name):
        return f'animation:{name} 16s ease-in-out infinite'

    drag = {'B': [('0%,10%', (1, 0, 1, 1)), ('20%,24%', (0, 1, 1, 1)), ('31%', (1, 0, 1, 1))],
            'C': [('0%,13%', (0, 1, 1, 1)), ('20%,24%', (1, 0, 1, 1)), ('31%', (0, 1, 1, 1))]}
    heights = [f'height:calc(var(--r)*{n})' for n in (2, 3, 3, 4)]
    out = kf('agrid', [('0%', heights[0])] + sizes(heights)) + f'.agrid{{{heights[0]};{run("agrid")}}}'
    for name, st in states.items():
        values = [box(*p) for p in st]
        first = [(p, box(*v)) for p, v in drag.get(name, [('0%', st[0])])]
        out += kf(f'bx{name}', first + sizes(values)) + f'.bx{name}{{{values[0]};{run("bx" + name)}}}'

    def at(x, y):
        return f'left:{x};top:{y}'

    away, b_slot, c_slot = at('88%', 'calc(var(--r)*1.7)'), at('72%', 'calc(var(--r)*.55)'), at('22%', 'calc(var(--r)*1.55)')
    half, full = at('calc(50% - 22px)', '16px'), at('calc(100% - 22px)', '16px')
    out += kf('cur', [('0%', away), ('8%,10%', b_slot), ('20%,24%', c_slot), ('31%,33%', b_slot), ('40%,45%', half),
                      ('54%,61%', full), ('68%,75%', half), ('82%,89%', full), ('97%,100%', away)])
    out += f'.cur{{{away};{run("cur")}}}'
    clicks = ''.join(f'{p - 1}%{{opacity:0;transform:scale(.3)}}{p}%{{opacity:1;transform:scale(.6)}}{p + 3}%{{opacity:0;transform:scale(1.6)}}'
                     for p in (9, 23, 42, 58, 72, 86))
    out += f'@keyframes tap{{0%{{opacity:0}}{clicks}100%{{opacity:0}}}}.tap{{{away};animation:cur 16s ease-in-out infinite,tap 16s linear infinite}}'
    lift = 'transform:scale(1.06) rotate(-2deg);box-shadow:0 12px 22px rgba(30,31,34,.28)'
    flat = 'transform:none;box-shadow:none'
    out += kf('lift', [('0%,8%', flat), ('10%,20%', lift), ('22%', flat), ('24%,31%', lift), ('33%,100%', flat)])
    out += f'.bx>div{{animation:none}}.bxB{{z-index:2}}.bxB>div{{{run("lift")}}}'
    out += kf('mode', [('0%,34%', 'opacity:0'), ('37%,95%', 'opacity:1'), ('98%,100%', 'opacity:0')])
    out += f'.abar,.bx small{{{run("mode")}}}'
    for i, stops in enumerate(([('0%,43%', 1), ('44%,87%', 0), ('88%,100%', 1)], [('0%,43%', 0), ('44%,59%', 1), ('60%,100%', 0)],
                               [('0%,59%', 0), ('60%,73%', 1), ('74%,100%', 0)], [('0%,73%', 0), ('74%,87%', 1), ('88%,100%', 0)])):
        out += kf(f'z{i}', [(p, f'opacity:{v}') for p, v in stops]) + f'.z.z{i}{{animation:z{i} 16s steps(1,end) infinite}}'
    out += ('.cur{position:absolute;z-index:4;width:26px;height:26px;margin:-3px 0 0 -6px;fill:#1e1f22;stroke:#fff;stroke-width:1.6}'
            '.tap{position:absolute;z-index:3;width:30px;height:30px;margin:-15px 0 0 -15px;border:2px solid #1e1f22;border-radius:99px;opacity:0}')
    return out


def keys(*k):
    return '<div class="keyrow">' + ''.join(f'<kbd>{x}</kbd>' for x in k) + '</div>'


def step(icon, label, cls=''):
    return f'<div class="step {cls}"><i>{icon}</i>{label}</div>'


def scene():
    days = '<i></i>' + ''.join(f'<i class="{"pick" if d == 28 else "now" if d == 23 else ""}">{d}</i>' for d in range(1, 32))
    head = ''.join(f'<b>{x}</b>' for x in ['Sn', 'Sl', 'Rb', 'Km', 'Jm', 'Sb', 'Mg'])
    return ('<div class="scene stack" role="img" aria-label="Contoh: ketik tugas, beri tanggal, tambah subtask">'
            '<div class="bar"><span class="typed">Kirim revisi #kerja !</span></div>'
            '<div class="task"><div class="t"><span class="o"></span>Kirim revisi<span class="star">&#9733;</span></div>'
            '<ul><li class="s1"><span class="box tick"></span>Cek ukuran pintu</li><li class="s2"><span class="box"></span>Ekspor PDF</li></ul>'
            '<div class="meta"><span class="tag">Kerja</span><span class="stack date"><span class="d1">Hari ini</span><span class="d2">28 Des</span></span></div></div>'
            f'<div class="cal"><strong>Desember 2026</strong><div class="grid">{head}{days}</div></div></div>')


def meta(date, cat):
    return f'<span class="foot"><span class="cat">{cat}</span><em>{date}</em></span>'


def long(text):
    return f'<span class="long">{text}</span>'


def subs(*items):
    return ''.join(f'<span class="sub{" done" if d else ""}">{t}</span>' for t, d in items)


dl = f'<a class="btn" href="https://github.com/fdamha/see-task-reminder/releases/latest">{DOWN}Unduh untuk Windows</a>'
SECTIONS = [
    ('intro', '', '<div class="in-wrap center"><img class="intrologo" src="' + uri('logo.png', 'image/png') + '" alt="">'
     '<h1 class="name">See</h1><p class="sub-h">Daftar tugasmu, selalu di tepi layar.</p>'
     '<p>See menampilkan Google Tasks di sisi kanan layar Windows. Kamu tetap kerja di aplikasi apa pun, tugas yang lain tinggal dilirik.</p><a class="cta" href="https://github.com/fdamha/see-task-reminder/releases/latest"><img src="' + uri('logo.png', 'image/png') + '" alt="">Unduh untuk Windows' + DOWN + '</a>' + '</div>'),
    ('yellow hero', card('pink', 'left:4%;top:12%', 1, 'Kirim proposal klien', meta('Hari ini', 'Agensi'))
     + card('sky', 'left:12%;top:43%', 3, 'Follow up prospek', meta('Besok', 'Sales'))
     + card('white', 'left:4%;bottom:6%', 2, 'Kumpulkan tugas kuliah', meta('Jumat', 'Kampus'))
     + card('mint', 'right:4%;top:13%', 4, 'Foto produk', subs(('Cas baterai', True), ('Bawa lensa', False)) + meta('Besok', 'Foto'))
     + card('lav', 'right:11%;top:45%', 2.5, 'Review kampanye', long('Cek teks dan visual sebelum dikirim ke klien.') + meta('Hari ini', 'Agensi'))
     + card('peach', 'right:4%;bottom:7%', .5, 'Jemput anak les', meta('16.00', 'Keluarga'))
     + card('white x', 'left:2%;top:26%', 3.3, 'Minum obat', long('Sesudah sarapan dan makan malam.') + meta('Setiap hari', 'Kesehatan'))
     + card('peach x', 'left:6%;top:61%', 1.4, 'Siapkan rapat', subs(('Cetak agenda', True), ('Teken kontrak', False)) + meta('Senin', 'Bos'))
     + card('lav x', 'right:2%;top:29%', 1.9, 'Bayar listrik', meta('Terlewat 1 hari', 'Rumah'))
     + card('sky x', 'right:7%;top:64%', 4.2, 'Pesan tiket mudik', long('Cek jadwal kereta, ajak Ibu pilih jam.') + meta('28 Des', 'Liburan')),
     '<div class="in-wrap center"><h2 class="h-hero">Kerjakan satu.<br>Yang lain tetap kelihatan.</h2>'
     + img('panel-gelap', 'Panel See', 'panel') + '</div>'),
    ('notch', '<div class="stack edge-notch">' + img('notch-hari-ini', 'Notch kuning: ada tugas hari ini', 'a') + img('notch-terlewat', 'Notch merah: ada tugas terlewat', 'b') + '</div>',
     '<div class="in-wrap center"><h2>Tinggal dilirik</h2>'
     f'<div class="stack"><div class="state yellow a">{SUN}Bayar listrik<br>Hari ini</div><div class="state pink b">{CLOCK}Bayar listrik<br>Terlewat</div></div>'
     + keys('Alt', 'Shift', 'Y') + '</div>'),
    ('blue', '', '<div class="in-wrap center"><h2>Ingat? Catat.</h2>' + keys('Alt', 'Shift', 'N') + scene()
     + '<div class="flow">' + step('#', 'Kategori', 'f1') + step('!', 'Penting', 'f2') + step(CAL, 'Tanggal', 'f3') + step(CHECK, 'Subtask', 'f4') + '</div></div>'),
    ('cari', '', '<div class="in-wrap duo"><figure>' + finder()
     + f'<h2>{SEARCH} Cari</h2>' + keys('Ctrl', 'K') + '</figure><figure>' + arranger()
     + f'<h2>{MOUSE} Atur</h2>' + keys('Drag', 'Klik kanan') + '</figure></div>'),
    ('orange', '', f'<div class="in-wrap split"><div class="center"><div class="big">{SUN}{MOON}{WIN}</div><h2>Terang atau gelap</h2>'
     '<div class="chips"><span>100%</span><span>115%</span><span>130%</span></div></div>'
     '<div class="duel stack">' + img('panel-terang', 'Panel See tema terang', 'da') + img('panel-gelap', 'Panel See tema gelap', 'db') + '</div></div>'),
    ('data', belt('back', 6), '<div class="in-wrap center"><img class="biglogo" src="' + uri('logo.png', 'image/png') + '" alt="Logo See"><h2>Datamu tetap punyamu</h2>'
     '<p>See nggak punya server. Data kamu cuma bolak-balik antara Google dan komputermu.</p>'
     + dl + '<p><small>Dibuat dengan bantuan AI.</small></p></div>'),
    ('about', '', '<div class="in-wrap legal" lang="en"><h2>About See</h2>'
     '<p>See is a task reminder app for Windows. It sits at the right edge of the screen and shows your Google Tasks, so other tasks stay in sight while you work on one.</p>'
     '<p>See asks for access to your Google account to read, create, edit, complete, move and delete your tasks and task lists in Google Tasks.</p>'
     '<p>See has no server. Your data moves only between your computer and Google. The developer cannot see it. Read the <a href="privacy.html#english">privacy policy in English</a>.</p>'
     '<p>The screenshots on this page are of the real app, filled with sample data.</p>'
     '<footer lang="id"><a href="privacy.html">Kebijakan privasi</a><a href="https://github.com/fdamha/see-task-reminder">Kode sumber</a>'
     '<a href="https://github.com/fdamha/see-task-reminder/issues">Lapor masalah</a></footer></div>'),
]

body = ''.join(f'<section id="s{i}" class="{c}">{deco}{inner}</section>' for i, (c, deco, inner) in enumerate(SECTIONS))
dots = ''.join(f'<a href="#s{i}" aria-label="Bagian {i + 1}"></a>' for i in range(len(SECTIONS)))
html = (f'<!doctype html><html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        f'<title>See: pengingat tugas di tepi layar Windows</title>'
        f'<meta name="google-site-verification" content="gfiuT8bnMyfH1yHVAHhJZpToHO8kNkYMVm0JjaneJC8">'
        f'<meta name="description" content="See is a task reminder for Windows that keeps your Google Tasks at the edge of the screen.">'
        f'<link rel="icon" href="{uri("logo.png", "image/png")}"><style>{FONTS}{CSS.replace('/*ARRANGE*/', arrange_css())}</style></head><body>'
        f'<header><a class="brand" href="#s0"><img src="{uri("logo.png", "image/png")}" alt="">See</a><nav aria-label="Utama">'
        f'<a href="privacy.html">Privasi</a><a href="https://github.com/fdamha/see-task-reminder">GitHub</a>'
        f'<a class="get" href="https://github.com/fdamha/see-task-reminder/releases/latest">Unduh</a></nav></header>'
        f'<nav class="dots">{dots}</nav><main>{body}</main><script>{SCRIPT}</script></body></html>')
(SITE / 'index.html' if '--publish' in sys.argv else HERE / 'contoh.html').write_text(html, encoding='utf-8')
print(len(html) // 1024, 'KB')
