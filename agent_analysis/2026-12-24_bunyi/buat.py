"""Contoh bunyi notifikasi See: tiga karakter, tiap file berisi catatan / tertinggal / deadline."""
import math, os, struct, wave

SR = 44100
# (partial ratio, level, decay seconds)
KARAKTER = {
    "A-kayu": ([(1, 1.0, .11), (3.93, .22, .035), (9.2, .05, .012)], 0),   # marimba kecil, hangat
    "B-tetes": ([(1, 1.0, .09), (2, .10, .05)], -0.18),                    # tetes air, nada naik sedikit
    "C-kaca": ([(1, 1.0, .30), (2.76, .18, .14), (5.4, .05, .07)], 0),     # denting lembut
    "D-felt": ([(.5, 1.0, .16), (1, .45, .09), (1.5, .08, .04)], 0),        # rendah, empuk
    "E-kalimba": ([(1, 1.0, .22), (2, .28, .08), (5.95, .14, .025)], 0),   # petikan besi kecil
    "F-ketuk": ([(1, 1.0, .028), (2.31, .5, .014), (4.7, .2, .007)], .25), # ketukan kering, sangat singkat
}
# (mulai detik, frekuensi Hz)
KEJADIAN = {
    "catatan": [(0, 587.3), (.11, 880.0)],
    "tertinggal": [(0, 880.0), (.14, 587.3)],
    "deadline": [(0, 587.3), (.11, 740.0), (.22, 987.8)],
}

def bunyi(parsial, luncur, nada):
    n = int(SR * (nada[-1][0] + .7))
    buf = [0.0] * n
    for mulai, f in nada:
        a = int(mulai * SR)
        for ratio, level, decay in parsial:
            fase = 0.0
            for i in range(n - a):
                t = i / SR
                fase += 2 * math.pi * f * ratio * (1 + luncur * math.exp(-t / .03)) / SR
                buf[a + i] += level * min(1, t / .004) * math.exp(-t / decay) * math.sin(fase)
    puncak = max(map(abs, buf))
    ekor = int(.05 * SR)
    return [v / puncak * .35 * min(1, (n - i) / ekor) for i, v in enumerate(buf)]

folder = os.path.dirname(os.path.abspath(__file__))
for nama, (parsial, luncur) in KARAKTER.items():
    data = []
    for nada in KEJADIAN.values():
        data += bunyi(parsial, luncur, nada) + [0.0] * int(SR * .8)
    with wave.open(os.path.join(folder, nama + ".wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(v * 32767)) for v in data))
    assert max(map(abs, data)) <= .36 and len(data) > SR
    print(nama, round(len(data) / SR, 1), "detik")
