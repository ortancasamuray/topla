"""Karakter tanıtım sayfasından (ör. Gemini "PLAYER 1 KARATE FIGHTER" sayfası, 2688×1512)
pozları kesip saydam PNG yapar. Kutular o sayfaya göredir; yeni sayfada
koordinatları güncelleyin.

kullanım: python3 -I sayfadan_kes.py SAYFA.jpeg ../assets/karakter/oyuncu1"""
import sys, numpy as np
from PIL import Image
from scipy import ndimage as ndi

src, out = sys.argv[1], sys.argv[2]
im = np.asarray(Image.open(src).convert("RGB")).astype(np.int16)
# (ad, x0, y0, x1, y1) asıl piksel
boxes = [
    # (ad, x0, y0, x1, y1, çevir) — çevir: pozun saldırı yönü sola ise sağa çevir
    ("bekleme",  150,  920,  445, 1335, False),
    ("tekme",    445,  920,  872, 1335, False),
    ("sersem",   876,  895, 1165, 1335, True),
    ("ozel",    1180,  900, 1665, 1290, True),
    ("tekme2",   970,  185, 2470, 1440, True),  # büyük kapak çizimi
]
for name, x0, y0, x1, y1, flip in boxes:
    a = im[y0:y1, x0:x1]
    mn, mx = a.min(2), a.max(2)
    # açık zemin + gri yer gölgesi (koyu dış çizgi doldurmayı durdurur)
    light = ((mn > 188) & ((mx - mn) < 34)) | ((mn > 140) & ((mx - mn) < 22))
    lab, n = ndi.label(light)
    border = set(np.unique(np.concatenate([lab[0], lab[-1], lab[:, 0], lab[:, -1]]))) - {0}
    bg = np.isin(lab, list(border))
    glow = np.zeros_like(bg)
    if name == "ozel":
        # alevin çevresindeki pembe hale: zeminden alevin turuncu çizgisine kadar
        pink = bg | ((mn > 150) & (a[..., 0] - a[..., 2] > 8) & (a[..., 0] - a[..., 2] < 95) & (np.abs(a[..., 1] - a[..., 2]) < 42) & (mx > 235))
        gl, _ = ndi.label(pink)
        glow = np.isin(gl, list(set(np.unique(gl[bg])) - {0})) & ~bg
    # İçe kapalı zemin cepleri: büyük, düz renkli açık alanlar
    sizes = ndi.sum(np.ones_like(lab), lab, range(1, n + 1))
    for i, sz in enumerate(sizes, 1):
        if i in border or sz < (900 if name == "tekme2" else 40):
            continue
        m = lab == i
        mean = a[m].mean(0)
        if (a[m].std(0).max() < 6 and mean[2] >= mean[0]) or (mean.min() > 232 and a[m].std(0).max() < 16):
            bg |= m
    fg = ~bg & ~glow
    # ince çizgileri (hız çizgisi, yıldız halkası) at: aç, en büyük parçayı al, geri büyüt
    opened = ndi.binary_opening(fg, structure=np.ones((7, 7)))
    fl, fn = ndi.label(opened, structure=np.ones((3, 3)))
    if fn > 1:
        fs = ndi.sum(np.ones_like(fl), fl, range(1, fn + 1))
        opened = fl == 1 + int(np.argmax(fs))
    fg = fg & ndi.binary_dilation(opened, iterations=4)
    # yumuşak kenar: zemine komşu ön plan pikselleri yarı saydam
    edge = fg & ~ndi.binary_erosion(fg)
    alpha = np.where(fg, 255, 0).astype(np.uint8)
    alpha[edge] = 170
    rgba = np.dstack([a.astype(np.uint8), alpha])
    if glow.any():
        # Hale: turuncu, zeminden uzaklaştıkça (koyulaştıkça) belirginleşir.
        near = glow & ndi.binary_dilation(fg, iterations=9)
        al = np.clip((245 - mn) / 160.0, 0.0, 0.6)
        col = np.broadcast_to(np.array([255, 130, 70]), a.shape)
        rgba[near] = np.dstack([col, al * 255])[near].astype(np.uint8)
        fg = fg | near
    ys, xs = np.nonzero(fg)
    rgba = rgba[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
    img = Image.fromarray(rgba, "RGBA")
    if flip:
        img = img.transpose(Image.FLIP_LEFT_RIGHT)
    if name == "tekme2":
        # Kapak çizimi büyüktür: boyu küçük tekme pozuyla aynı olsun.
        img = img.resize((round(img.width * 381 / img.height), 381), Image.LANCZOS)
    img.save(f"{out}/{name}.png")
    print(name, img.size)
