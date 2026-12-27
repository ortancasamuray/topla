"""Karakterin mavi kıyafetli eşini üretir.

kullanım: python3 -I renk_cevir.py {karateci|tekvandocu} GIRDI_DIZINI CIKTI_DIZINI"""
import glob, os, sys
import numpy as np
from PIL import Image
from scipy import ndimage as ndi

kind, src, out = sys.argv[1:4]
for f in sorted(glob.glob(f"{src}/*.png")):
    im = np.asarray(Image.open(f).convert("RGBA")).astype(np.float32)
    r, g, b = im[..., 0], im[..., 1], im[..., 2]
    new = im.copy()
    if kind == "tekvandocu":
        # turuncu kumaş (ve alev) → mavi; ten rengi bu kadar doygun değildir
        mx, mn = im[..., :3].max(2), im[..., :3].min(2)
        sat = (mx - mn) / np.maximum(mx, 1)
        m = (mx > 45) & (sat > 0.66) & (r == mx) & ((g - b) / np.maximum(mx - mn, 1) < 0.5)
        new[m, 0], new[m, 2] = b[m], r[m]
    else:
        # krem kumaş → mavi; ten (kırmızı ağırlıklı) ve küçük lekeler (göz akı) kalır
        h, w = r.shape
        yy, xx = np.mgrid[0:h, 0:w] / np.array([h, w]).reshape(2, 1, 1)
        m = (im[..., 3] > 0) & (r - g < 34) & (r - g > -4) & (r - b < 80) & (r - b > 2) & (r > 95)
        lab, n = ndi.label(m)
        size = ndi.sum(m, lab, range(1, n + 1))
        m = np.isin(lab, [i + 1 for i, s in enumerate(size) if s >= 60])
        name = os.path.basename(f)
        if name == "ozel.png":
            # bacağın önünden geçen ışık halkasının pembeleştirdiği kumaş
            m |= (xx > 0.5) & (xx < 0.78) & (yy < 0.68) & (r - g < 62) & (r - b < 95) & (r > 95)
            m &= (xx < 0.80) & ~((xx > 0.70) & (yy < 0.335))  # alev ve ayak
        if name == "tekme2.png":
            m &= xx < 0.90
        lum = 0.3 * r + 0.59 * g + 0.11 * b
        for k, v in enumerate((0.34, 0.56, 1.02)):
            new[m, k] = np.clip(lum[m] * v, 0, 255)
    Image.fromarray(new.astype(np.uint8), "RGBA").save(f"{out}/{os.path.basename(f)}")
