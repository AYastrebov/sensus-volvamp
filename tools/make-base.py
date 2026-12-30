#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Draws VolvAmp's own skin and packs it: base/*.xml and drawn pictures -> OUT.wal

It is the skin the app starts with, and it lends what other skins expect Winamp to have: window frames, small buttons, a playlist window.
All of it is drawn here; nothing is Winamp's. Needs Pillow. The archive is the same for the same input."""
import io
import sys
import zipfile
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parents[1] / 'base'
D = 2                                                     # dots for each of the skin's: the screen is twice as fine (density in elements.xml)
S = 8                                                     # drawn larger, then made small: smooth edges
files = {}


def picture(name, w, h, draw):
    im = Image.new('RGBA', (w * S, h * S))
    draw(ImageDraw.Draw(im), lambda *v: [x * S for x in v])
    im = im.resize((w * D, h * D), Image.LANCZOS)
    b = io.BytesIO()
    im.save(b, 'PNG', optimize=True)
    files[f'p/{name}.png'] = b.getvalue()


def plate(w, h, fill, edge, r=5):
    def draw(d, k): d.rounded_rectangle([1, 1, w * S - 2, h * S - 2], r * S, fill=fill, outline=edge, width=S)
    return draw


DARK, EDGE, LIT, INK, PRESSED = '#2a2c31', '#43464d', '#ffffff', '#e8e8ea', '#4a4d55'
SIGNS = {
    'prev': lambda d, k, x, y, c: (d.rectangle(k(x - 9, y - 8, x - 6, y + 8), c), d.polygon(k(x + 9, y - 8, x + 9, y + 8, x - 5, y), c)),
    'play': lambda d, k, x, y, c: d.polygon(k(x - 7, y - 10, x - 7, y + 10, x + 10, y), c),
    'pause': lambda d, k, x, y, c: (d.rectangle(k(x - 7, y - 9, x - 2, y + 9), c), d.rectangle(k(x + 2, y - 9, x + 7, y + 9), c)),
    'stop': lambda d, k, x, y, c: d.rectangle(k(x - 8, y - 8, x + 8, y + 8), c),
    'next': lambda d, k, x, y, c: (d.rectangle(k(x + 6, y - 8, x + 9, y + 8), c), d.polygon(k(x - 9, y - 8, x - 9, y + 8, x + 5, y), c)),
    'eject': lambda d, k, x, y, c: (d.polygon(k(x - 9, y + 2, x + 9, y + 2, x, y - 9), c), d.rectangle(k(x - 9, y + 5, x + 9, y + 8), c)),
    'shuffle': lambda d, k, x, y, c: (d.line(k(x - 10, y - 5, x - 4, y - 5, x + 4, y + 5, x + 7, y + 5), c, 2 * S), d.line(k(x - 10, y + 5, x - 4, y + 5, x + 4, y - 5, x + 7, y - 5), c, 2 * S),
                                      d.polygon(k(x + 6, y - 9, x + 6, y - 1, x + 11, y - 5), c), d.polygon(k(x + 6, y + 1, x + 6, y + 9, x + 11, y + 5), c)),
    'repeat': lambda d, k, x, y, c: (d.line(k(x + 5, y - 6, x - 9, y - 6, x - 9, y + 3), c, 2 * S), d.line(k(x - 5, y + 6, x + 9, y + 6, x + 9, y - 3), c, 2 * S),
                                     d.polygon(k(x + 4, y - 10, x + 4, y - 2, x + 9, y - 6), c), d.polygon(k(x - 4, y + 2, x - 4, y + 10, x - 9, y + 6), c)),
    'eq': lambda d, k, x, y, c: [(d.rectangle(k(x + i * 7 - 1, y - 9, x + i * 7 + 1, y + 9), c), d.rectangle(k(x + i * 7 - 3, y + j - 2, x + i * 7 + 3, y + j + 2), c)) for i, j in ((-1, 3), (0, -4), (1, 1))],
    'list': lambda d, k, x, y, c: [d.rectangle(k(x - 9, y + i - 1, x + 9, y + i + 1), c) for i in (-7, 0, 7)],
    'full': lambda d, k, x, y, c: [d.line(k(x + a * 9, y + b * 3, x + a * 9, y + b * 9, x + a * 3, y + b * 9), c, 3 * S) for a in (-1, 1) for b in (-1, 1)],
    'theme': lambda d, k, x, y, c: (d.ellipse(k(x - 9, y - 9, x + 9, y + 9), outline=c, width=2 * S), d.pieslice(k(x - 9, y - 9, x + 9, y + 9), 90, 270, c)),
}


def button(sign, w, h, big=1):
    for state, fill, ink in (('', DARK, INK), ('.down', PRESSED, LIT)):
        def draw(d, k, fill=fill, ink=ink):
            plate(w, h, fill, EDGE)(d, k)
            if big == 1: SIGNS[sign](d, k, w / 2, h / 2, ink)
            else: SIGNS[sign](d, lambda *v: [x * S * big for x in v], w / 2 / big, h / 2 / big, ink)
        picture(('big.' if big > 1 else '') + sign + state, w, h, draw)


for s in ('prev', 'play', 'pause', 'stop', 'next', 'eject'): button(s, 58, 52)
for s in ('prev', 'play', 'pause', 'next', 'full'): button(s, 85, 84, 1.7)      # the open tile
picture('tile', 374, 198, lambda d, k: d.rectangle(k(0, 0, 374, 198), '#1b1d21'))
picture('tile.display', 358, 62, plate(358, 62, '#0c0d0f', EDGE, 6))
picture('tile.tall', 374, 238, lambda d, k: d.rectangle(k(0, 0, 374, 238), '#1b1d21'))
picture('tile.display.tall', 358, 98, plate(358, 98, '#0c0d0f', EDGE, 6))
for s in ('shuffle', 'repeat', 'eq', 'list', 'theme'):
    button(s, 40, 32)
    # what is on has the colour of the theme: drawn white, turned by its gammagroup
    picture(s + '.on', 40, 32, lambda d, k, s=s: (plate(40, 32, '#50505a', LIT)(d, k), SIGNS[s](d, k, 20, 16, LIT)))
picture('back', 374, 240, lambda d, k: d.rectangle(k(0, 0, 374, 240), '#1b1d21'))
picture('display', 358, 92, plate(358, 92, '#0c0d0f', EDGE, 6))
picture('groove', 8, 8, lambda d, k: d.rectangle(k(0, 2, 8, 6), '#0c0d0f'))
picture('groove.up', 8, 8, lambda d, k: d.rectangle(k(2, 0, 6, 8), '#0c0d0f'))
picture('knob', 22, 24, lambda d, k: d.rounded_rectangle(k(3, 1, 19, 23), 5 * S, LIT))
picture('knob.eq', 26, 16, lambda d, k: d.rounded_rectangle(k(1, 2, 25, 14), 4 * S, LIT))
picture('status.play', 14, 14, lambda d, k: d.polygon(k(2, 1, 2, 13, 13, 7), LIT))
picture('status.pause', 14, 14, lambda d, k: (d.rectangle(k(2, 1, 5, 13), LIT), d.rectangle(k(8, 1, 11, 13), LIT)))
picture('status.stop', 14, 14, lambda d, k: d.rectangle(k(2, 2, 12, 12), '#777777'))

# ---- for other skins: a frame of the usual size, 15 above and 5 at the sides ----
picture('texture', 32, 32, lambda d, k: d.rectangle(k(0, 0, 32, 32), '#2a2c31'))
picture('title', 16, 15, lambda d, k: (d.rectangle(k(0, 0, 16, 15), '#3a3d44'), d.rectangle(k(0, 14, 16, 15), '#17181b')))
picture('edge', 5, 5, lambda d, k: d.rectangle(k(0, 0, 5, 5), '#3a3d44'))
for name, sign in {'sysmenu': lambda d, k: d.rectangle(k(2, 2, 8, 8), INK), 'appmenu': lambda d, k: [d.rectangle(k(1, y, 9, y + 1), INK) for y in (2, 5, 8)], 'minimize': lambda d, k: d.rectangle(k(1, 7, 9, 9), INK),
                   'winshade': lambda d, k: d.rectangle(k(1, 1, 9, 4), INK), 'exit': lambda d, k: (d.line(k(1, 1, 9, 9), INK, S), d.line(k(9, 1, 1, 9), INK, S))}.items():
    picture('w.' + name, 10, 10, sign)

for f in sorted(HERE.glob('*.xml')): files[f.name] = f.read_bytes()
with zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_DEFLATED) as z:
    for n in sorted(files):
        i = zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0))
        i.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(i, files[n])
print(f'{sys.argv[1]}: {len(files)} files, {Path(sys.argv[1]).stat().st_size} bytes')
