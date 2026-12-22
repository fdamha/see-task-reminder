# Buang latar magenta gemini-neon-kbo.jpg, hasilkan PNG transparan, .ico, dan lembar uji.
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter
src = Image.open('gemini-neon-kbo.jpg').convert('RGB')
r, g, b = src.split()
# latar magenta: R dan B tinggi, G rendah; kuning/oranye B rendah, biru R rendah
mask = ImageChops.subtract(ImageChops.darker(r, b), g).point(lambda v: 0 if v > 80 else 255)
mask = mask.filter(ImageFilter.MinFilter(3))  # buang pinggiran kebiruan
# saturasi diturunkan 22% (permintaan user); ubah angka ini untuk menyetel
out = ImageEnhance.Color(src).enhance(0.78).convert('RGBA'); out.putalpha(mask)
out = out.crop(mask.getbbox())
side = round(max(out.size) / 0.94)
sq = Image.new('RGBA', (side, side))
sq.paste(out, ((side - out.width) // 2, (side - out.height) // 2))
def size(n): return sq.convert('RGBa').resize((n, n), Image.LANCZOS).convert('RGBA')
size(1024).save('see-1024.png')
sizes = [256, 64, 48, 40, 32, 24, 20, 16]
imgs = [size(n) for n in sizes]
imgs[0].save('see.ico', sizes=[(n, n) for n in sizes], append_images=imgs[1:])
sheet = Image.new('RGB', (680, 640), 'white'); d = ImageDraw.Draw(sheet)
for row, (bg, fg) in enumerate([((32, 32, 32), 'white'), ((243, 243, 243), 'black')]):
    y = row * 320; d.rectangle([0, y, 680, y + 320], fill=bg); x = 20
    for n, im in zip(sizes, imgs):
        if n == 256: sheet.paste(im, (20, y + 20), im); x = 300; continue
        sheet.paste(im, (x, y + 110 - n // 2), im); d.text((x, y + 160), str(n), fill=fg); x += n + 18
    for i, n in enumerate([16, 20, 24]):  # diperbesar 5x, persis pikselnya
        z = size(n).resize((n * 5, n * 5), Image.NEAREST)
        sheet.paste(z, (300 + [0, 90, 200][i], y + 190), z)
sheet.save('uji-ukuran.png')
