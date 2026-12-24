"""Set kedua: identitas bunyi See. Stereo condong ke kanan (tempat notch), ruang kecil.
Tiap file berisi catatan / tertinggal / deadline dari motif yang sama."""
import math, os, random, struct, wave

SR = 44100
D4, A4, D5, E5, FIS5, A5, B5, D6 = 293.66, 440.0, 587.33, 659.25, 739.99, 880.0, 987.77, 1174.66

def tambah(buf, mulai, sampel, level=1.0):
    a = int(mulai * SR)
    for i, v in enumerate(sampel):
        if a + i < len(buf):
            buf[a + i] += v * level

def nada(f, lama, parsial, serang=.004):
    out = []
    for i in range(int(lama * SR)):
        t = i / SR
        v = sum(l * math.exp(-t / d) * math.sin(2 * math.pi * f * r * t) for r, l, d in parsial)
        out.append(v * min(1, t / serang) * min(1, (lama - t) / .03))
    return out

def napas(f, lama):
    """Gelembung hangat yang mengembang lalu surut, seperti cahaya notch."""
    out = []
    for i in range(int(lama * SR)):
        t = i / SR
        amplop = math.sin(math.pi * min(1, t / lama)) ** 2
        v = sum(l * math.sin(2 * math.pi * f * r * t) for r, l in [(1, 1), (1.004, .8), (2, .18), (3, .05)])
        out.append(v * amplop * .5)
    return out

def geser(lama, dari, ke):
    """Desir halus: derau lewat saringan yang menyapu, seperti kartu meluncur."""
    rng, lp, lp2, out = random.Random(7), 0.0, 0.0, []
    n = int(lama * SR)
    for i in range(n):
        p = i / n
        k = 1 - math.exp(-2 * math.pi * (dari + (ke - dari) * p) / SR)
        lp += k * (rng.uniform(-1, 1) - lp)
        lp2 += k * .25 * (lp - lp2)
        out.append((lp - lp2) * math.sin(math.pi * p) ** 2)
    return out

KAYU = [(1, 1, .14), (3.93, .2, .04), (9.2, .04, .012)]
LONCENG = [(1, 1, .38), (2, .16, .22), (2.76, .12, .14), (5.4, .03, .06)]
KETUK = [(1, 1, .03), (2.31, .45, .015)]

def g(jenis, buf):  # Napas
    urut = {"catatan": [(0, D5, A5)], "tertinggal": [(0, A5, D5)], "deadline": [(0, D5, A5), (.55, FIS5, D6)]}[jenis]
    for t, satu, dua in urut:
        tambah(buf, t, napas(satu / 2, .75), .55)
        tambah(buf, t + .07, nada(satu, .7, LONCENG, .012), .45)
        tambah(buf, t + .24, nada(dua, .7, LONCENG, .012), .35)

def h(jenis, buf):  # Tanda See: tiga nada
    motif = {"catatan": [D5, FIS5, A5], "tertinggal": [A5, FIS5, E5], "deadline": [D5, A5, D6, A5, D6]}[jenis]
    for i, f in enumerate(motif):
        t = i * .095 + (.12 if i > 2 else 0)
        tambah(buf, t, nada(f, .7, KAYU), .7)
        tambah(buf, t, nada(f * 2, .5, LONCENG), .12)
    tambah(buf, 0, nada(D4 if jenis != "tertinggal" else A4 / 2, .6, [(1, 1, .2)], .02), .45)

def i_(jenis, buf):  # Pintu box: desir lalu ketuk
    naik = jenis != "tertinggal"
    tambah(buf, 0, geser(.26, 500 if naik else 4200, 4200 if naik else 500), 2.2)
    urut = {"catatan": [(.22, A5)], "tertinggal": [(.24, D5), (.36, A4)], "deadline": [(.22, D5), (.34, A5), (.62, D5), (.74, A5)]}[jenis]
    for t, f in urut:
        tambah(buf, t, nada(f / 2, .15, KETUK, .001), .8)
        tambah(buf, t, nada(f, .55, LONCENG), .42)

def ruang(x, geseran):
    """Gema ruang kecil (Schroeder)."""
    basah = [0.0] * len(x)
    for d, fb in [(1116, .74), (1188, .73), (1277, .72), (1356, .71)]:
        d += geseran
        y = [0.0] * len(x)
        for n in range(len(x)):
            y[n] = x[n] + (fb * y[n - d] if n >= d else 0)
            basah[n] += y[n - d] * .25 if n >= d else 0
    for d in (556, 225):
        d += geseran
        y = [0.0] * len(x)
        for n in range(len(x)):
            tunda_x, tunda_y = (basah[n - d], y[n - d]) if n >= d else (0, 0)
            y[n] = -.5 * basah[n] + tunda_x + .5 * tunda_y
        basah = y
    return [a + .28 * b for a, b in zip(x, basah)]

folder = os.path.dirname(os.path.abspath(__file__))
for nama, buat in [("G-napas", g), ("H-tanda-see", h), ("I-pintu-box", i_)]:
    kiri, kanan = [], []
    for jenis in ("catatan", "tertinggal", "deadline"):
        buf = [0.0] * int(SR * 1.7)
        buat(jenis, buf)
        l, r = ruang(buf, 0), ruang(buf, 23)
        puncak = max(max(map(abs, l)), max(map(abs, r)))
        ekor = int(.15 * SR)
        for c, out, pan in [(l, kiri, .62), (r, kanan, 1.0)]:
            out += [v / puncak * .4 * pan * min(1, (len(c) - n) / ekor) for n, v in enumerate(c)]
            out += [0.0] * int(SR * .7)
    assert max(map(abs, kanan)) <= .41 and max(map(abs, kiri)) < max(map(abs, kanan))
    with wave.open(os.path.join(folder, nama + ".wav"), "wb") as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<hh", int(a * 32767), int(b * 32767)) for a, b in zip(kiri, kanan)))
    print(nama, round(len(kiri) / SR, 1), "detik")
