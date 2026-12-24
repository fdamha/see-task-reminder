"""Makes note.wav, left.wav, deadline.wav: the "B-tetes" sound of agent_analysis/2026-12-24_bunyi/buat.py,
one file per event, at half the sample rate and with a shorter tail to keep See.exe small."""
import math, os, struct, wave

SR = 22050
PARTIALS, GLIDE = [(1, 1.0, .09), (2, .10, .05)], -0.18
# (start second, Hz)
EVENTS = {
    "note": [(0, 587.3), (.11, 880.0)],
    "left": [(0, 880.0), (.14, 587.3)],
    "deadline": [(0, 587.3), (.11, 740.0), (.22, 987.8)],
}

here = os.path.dirname(os.path.abspath(__file__))
for name, notes in EVENTS.items():
    n = int(SR * (notes[-1][0] + .45))
    buf = [0.0] * n
    for start, f in notes:
        a = int(start * SR)
        for ratio, level, decay in PARTIALS:
            phase = 0.0
            for i in range(n - a):
                t = i / SR
                phase += 2 * math.pi * f * ratio * (1 + GLIDE * math.exp(-t / .03)) / SR
                buf[a + i] += level * min(1, t / .004) * math.exp(-t / decay) * math.sin(phase)
    peak, tail = max(map(abs, buf)), int(.05 * SR)
    with wave.open(os.path.join(here, name + ".wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(v / peak * .35 * min(1, (n - i) / tail) * 32767)) for i, v in enumerate(buf)))
