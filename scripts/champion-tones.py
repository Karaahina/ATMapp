"""Teinte de chaque champion, lue dans son splash art officiel (skin de base).
Sortie : site/data/champ-tones.json { "Ahri": 296, ... }, angle OKLCH de 0 a 359. Clarte et force sont fixes
dans site/web/atm.css (--t-*) : seule la teinte tourne d'une page a l'autre.

    python scripts/champion-tones.py            # recalcule tout
    python scripts/champion-tones.py --sheet x.jpg   # planche de controle (image + pastille)

Lit site/cache/img/splash/<Id>_0.jpg (rempli par le serveur). A relancer quand un champion sort."""
import json, sys, glob, os
import numpy as np
from PIL import Image, ImageDraw

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'site')
# choix a la main : le splash est domine par un decor (ciel, pierre, peau) qui n'est pas la couleur du champion
FIX = {'Cassiopeia': 127, 'Chogath': 322, 'Gangplank': 187, 'Ivern': 127, 'Kayle': 87, 'Kindred': 262, 'Lux': 332, 'Morgana': 317, 'Olaf': 207,
       'Sona': 217, 'Soraka': 332, 'Xayah': 342, 'Yasuo': 217, 'Zed': 22}


def oklab(rgb):
    c = rgb / 255.0
    c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    lms = np.cbrt(c @ np.array([[0.4122214708, 0.2119034982, 0.0883024619], [0.5363325363, 0.6806995451, 0.2817188376], [0.0514459929, 0.1073969566, 0.6299787005]]))
    return lms @ np.array([[0.2104542553, 1.9779984951, 0.0259040371], [0.7936177850, -2.4285922050, 0.7827717662], [-0.0040720468, 0.4505937099, -0.8086757660]])


def hue(path):
    a = np.asarray(Image.open(path).convert('RGB').resize((160, 94), Image.LANCZOS), float)
    lab = oklab(a.reshape(-1, 3))
    L, C, H = lab[:, 0], np.hypot(lab[:, 1], lab[:, 2]), np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    y, x = np.mgrid[0:94, 0:160]
    centre = np.exp(-(((x - 80) / 62.0) ** 2 + ((y - 40) / 48.0) ** 2)).ravel()
    w = np.maximum(C - 0.035, 0) ** 1.4 * np.clip((L - 0.18) * 4, 0, 1) * (0.35 + centre)
    w *= np.where((H > 28) & (H < 88), 0.42, 1.0)  # peau, cuir, pierre et lumiere chaude : presents partout
    h, _ = np.histogram(H, bins=72, range=(0, 360), weights=w)
    k = np.exp(-0.5 * (np.arange(-6, 7) / 2.4) ** 2)
    s = np.convolve(np.concatenate([h[-6:], h, h[:6]]), k, 'same')[6:-6]
    return int(s.argmax() * 5 + 2)


def main():
    t = {}
    for f in sorted(glob.glob(os.path.join(ROOT, 'cache/img/splash/*_0.jpg'))):
        k = os.path.basename(f)[:-6]
        t[k] = FIX.get(k, hue(f))
    assert len(t) > 150 and all(0 <= h < 360 for h in t.values())
    if '--sheet' in sys.argv:
        out = sys.argv[sys.argv.index('--sheet') + 1]
        W = Image.new('RGB', (12 * 160, (len(t) // 12 + 1) * 122))
        d = ImageDraw.Draw(W)
        import colorsys
        for i, (k, h) in enumerate(t.items()):
            x, y = i % 12 * 160, i // 12 * 122
            W.paste(Image.open(os.path.join(ROOT, f'cache/img/splash/{k}_0.jpg')).resize((158, 94)), (x, y))
            r = np.radians(h)
            d.rectangle((x, y + 94, x + 157, y + 120), fill=to_rgb(0.72, 0.13 * np.cos(r), 0.13 * np.sin(r)))
            d.text((x + 4, y + 100), f'{k} {h}', fill='black')
        W.save(out)
        return
    with open(os.path.join(ROOT, 'data/champ-tones.json'), 'w', encoding='utf-8', newline='\n') as o:
        json.dump(t, o, separators=(',', ':'))
    print(len(t), 'champions')


def to_rgb(L, a, b):
    l, m, s = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, (L - 0.0894841775 * a - 1.2914855480 * b) ** 3
    c = [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s]
    return tuple(int(255 * min(1, max(0, 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055))) for v in c)


main()
