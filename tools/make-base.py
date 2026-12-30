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


def lines(name, w, h, line, over=None):
    """A surface as the unit's own: every line of dots has one colour, by its number. over: what stands on it, on a clear ground"""
    im = Image.new('RGBA', (w * D, h * D))
    d = ImageDraw.Draw(im)
    for y in range(h * D): d.line([0, y, w * D, y], line(y))
    if over:
        o = Image.new('RGBA', (w * S, h * S))
        over(ImageDraw.Draw(o), lambda *v: [x * S for x in v])
        im.alpha_composite(o.resize(im.size, Image.LANCZOS))
    b = io.BytesIO()
    im.save(b, 'PNG', optimize=True)
    files[f'p/{name}.png'] = b.getvalue()


# The unit draws all surfaces with fine lines, each second one a little lighter, under a light edge that fades downwards
grey = lambda v: (round(v),) * 3 + (255,)
fade = lambda y, over, a, b: a + (b - a) * min(1, y / over)
ground = lambda y: grey(61) if y == 0 else grey(fade(y, 110, 27, 10) if y % 2 else fade(y, 110, 18, 0))
row = lambda h: lambda y: grey(30 if y == 0 else 0 if y == h * D - 1 else 24 if y % 2 else 15)
picked = lambda h: lambda y: grey(30 if y == 0 else 0 if y == h * D - 1 else fade(y, 44, 14, 93) if y % 2 else fade(y, 44, 6, 80))      # times the colour of the theme
plate = lambda h, up=0: lambda y: grey(72 + up if y == 0 else 28 if y == h * D - 1 else fade(y, 34, 48, 10) + up if y % 2 else fade(y, 34, 38, 0) + up)

LIT, INK, T = '#ffffff', '#f0f0f0', 1.6                     # T: how thick the lines of a sign are


def path(d, k, c, *p, t=T, close=False):
    p = list(p) + list(p[:4] if close else ())
    d.line(k(*p), c, round(t * k(1)[0]), joint='curve')


# line drawings, about 26 wide, around x, y
SIGNS = {
    'prev': lambda d, k, x, y, c: (path(d, k, c, x + 10, y - 10, x + 10, y + 10, x - 7, y, close=True), path(d, k, c, x - 11, y - 11, x - 11, y + 11)),
    'next': lambda d, k, x, y, c: (path(d, k, c, x - 10, y - 10, x - 10, y + 10, x + 7, y, close=True), path(d, k, c, x + 11, y - 11, x + 11, y + 11)),
    'play': lambda d, k, x, y, c: path(d, k, c, x - 9, y - 13, x - 9, y + 13, x + 13, y, close=True),
    'pause': lambda d, k, x, y, c: [path(d, k, c, x + i - 2.5, y - 12, x + i + 2.5, y - 12, x + i + 2.5, y + 12, x + i - 2.5, y + 12, close=True) for i in (-6.5, 6.5)],
    'shuffle': lambda d, k, x, y, c: (path(d, k, c, x - 12, y - 6, x - 6, y - 6, x + 4, y + 6, x + 11, y + 6), path(d, k, c, x - 12, y + 6, x - 6, y + 6, x - 2.5, y + 1.8), path(d, k, c, x + .5, y - 1.8, x + 4, y - 6, x + 11, y - 6),
                                      path(d, k, c, x + 8, y - 9.5, x + 11.5, y - 6, x + 8, y - 2.5), path(d, k, c, x + 8, y + 2.5, x + 11.5, y + 6, x + 8, y + 9.5)),
    'repeat': lambda d, k, x, y, c: (path(d, k, c, x - 11, y + 1, x - 11, y - 6, x + 10, y - 6), path(d, k, c, x + 11, y - 1, x + 11, y + 6, x - 10, y + 6),
                                     path(d, k, c, x + 7, y - 9.5, x + 10.5, y - 6, x + 7, y - 2.5), path(d, k, c, x - 7, y + 2.5, x - 10.5, y + 6, x - 7, y + 9.5)),
    'full': lambda d, k, x, y, c: [path(d, k, c, x + a * 11, y + b * 4, x + a * 11, y + b * 11, x + a * 4, y + b * 11) for a in (-1, 1) for b in (-1, 1)],
    'songs': lambda d, k, x, y, c: (path(d, k, c, x - 4, y + 7, x - 4, y - 8, x + 8, y - 10, x + 8, y + 5), path(d, k, c, x - 4, y - 4.5, x + 8, y - 6.5),
                                    d.ellipse(k(x - 10, y + 4, x - 3.2, y + 10), c), d.ellipse(k(x + 2, y + 2, x + 8.8, y + 8), c)),
    'files': lambda d, k, x, y, c: path(d, k, c, x - 11, y + 8, x - 11, y - 8, x - 4, y - 8, x - 1.5, y - 5, x + 11, y - 5, x + 11, y + 8, close=True),
    'sound': lambda d, k, x, y, c: [(path(d, k, c, x + i, y - 10, x + i, j + y - 2.6), path(d, k, c, x + i, y + j + 2.6, x + i, y + 10), d.ellipse(k(x + i - 2.8, y + j - 2.8, x + i + 2.8, y + j + 2.8), outline=c, width=round(T * k(1)[0]))) for i, j in ((-8, 3), (0, -4), (8, 1))],
    'colours': lambda d, k, x, y, c: (d.ellipse(k(x - 10, y - 10, x + 10, y + 10), outline=c, width=round(T * k(1)[0])), d.pieslice(k(x - 6.5, y - 6.5, x + 6.5, y + 6.5), 90, 270, c)),
    'speaker': lambda d, k, x, y, c: (path(d, k, c, x - 10, y - 4, x - 5, y - 4, x + 1, y - 9, x + 1, y + 9, x - 5, y + 4, x - 10, y + 4, close=True),
                                      d.arc(k(x - 5, y - 6, x + 7, y + 6), -48, 48, c, round(T * k(1)[0])), d.arc(k(x - 8, y - 10, x + 12, y + 10), -48, 48, c, round(T * k(1)[0]))),
    'open': lambda d, k, x, y, c: path(d, k, c, x - 4, y - 9, x + 5, y, x - 4, y + 9),
    'skin': lambda d, k, x, y, c: (path(d, k, c, x - 10, y - 8, x + 10, y - 8, x + 10, y + 8, x - 10, y + 8, close=True), path(d, k, c, x - 10, y - 3, x + 10, y - 3), path(d, k, c, x - 6, y + 3, x + 6, y + 3)),
}


def sign(name, what, w, h, big=1.0, ink=INK, under=None):
    def draw(d, k):
        if under: under(d, k)
        SIGNS[what](d, lambda *v: [x * S * big for x in v], w / 2 / big, h / 2 / big, ink)
    picture(name, w, h, draw)


touched = lambda w, h: lambda d, k: d.rectangle(k(0, 0, w, h), (255, 255, 255, 34))
for s in ('prev', 'play', 'pause', 'next', 'shuffle', 'repeat'):
    sign(s, s, 74, 48)
    sign(s + '.down', s, 74, 48, ink=LIT, under=touched(74, 48))
# what is on has the colour of the theme: drawn white, turned by its gammagroup
for s in ('shuffle', 'repeat'): sign(s + '.on', s, 74, 48, ink=LIT, under=lambda d, k: d.rectangle(k(27, 43, 47, 45), LIT))
for s in ('prev', 'play', 'pause', 'next', 'full'):       # the open tile
    sign('big.' + s, s, 93, 88, 1.55)
    sign('big.' + s + '.down', s, 93, 88, 1.55, LIT, touched(93, 88))
for s in ('songs', 'files', 'sound', 'colours'): sign('s.' + s, s, 26, 26, .92)
for s in ('songs', 'files', 'skin', 'speaker', 'open'): sign('l.' + s, s, 26, 26, .8, INK if s in ('speaker', 'open') else '#8a8a8a')

lines('back', 374, 194, ground)
# the page draws the light edge above it, with the name
lines('tile', 374, 198, lambda y: grey(10 if y % 2 else 0))
lines('tile.tall', 374, 238, lambda y: grey(10 if y % 2 else 0))
lines('page', 374, 234, lambda y: grey(10 if y % 2 else 0))
lines('row', 374, 40, row(40))
lines('row.down', 374, 40, lambda y: grey(30 if y == 0 else 0 if y == 79 else 52 if y % 2 else 44))
lines('row.on', 374, 40, picked(40))
for name, w, h in (('plate', 92, 46), ('small', 86, 28)):
    mark = lambda c: lambda d, k, h=h: d.rectangle(k(4, 8, 6, h - 8), c)
    lines(name, w, h, plate(h), mark('#3c3c3c') if name == 'plate' else None)
    lines(name + '.down', w, h, plate(h, 34), mark('#3c3c3c') if name == 'plate' else None)
    lines(name + '.on', w, h, plate(h, 40), mark(LIT))    # the lit bar at the left says that it is on, as on the unit's buttons
for n, c in (('groove', '#3a3a3a'), ('fill', LIT)):
    picture(n, 8, 28, lambda d, k, c=c: d.rectangle(k(0, 13, 8, 15), c))
    picture(n + '.up', 30, 8, lambda d, k, c=c: d.rectangle(k(14, 0, 16, 8), c))
picture('knob', 18, 18, lambda d, k: (d.ellipse(k(1, 1, 17, 17), '#000000'), d.ellipse(k(3, 3, 15, 15), INK)))

# ---- for other skins: a frame of the usual size, 15 above and 5 at the sides ----
picture('texture', 32, 32, lambda d, k: d.rectangle(k(0, 0, 32, 32), '#1b1b1b'))
picture('title', 16, 15, lambda d, k: (d.rectangle(k(0, 0, 16, 15), '#303030'), d.rectangle(k(0, 14, 16, 15), '#0a0a0a')))
picture('edge', 5, 5, lambda d, k: d.rectangle(k(0, 0, 5, 5), '#303030'))
for name, sign in {'sysmenu': lambda d, k: d.rectangle(k(2, 2, 8, 8), INK), 'appmenu': lambda d, k: [d.rectangle(k(1, y, 9, y + 1), INK) for y in (2, 5, 8)], 'minimize': lambda d, k: d.rectangle(k(1, 7, 9, 9), INK),
                   'winshade': lambda d, k: d.rectangle(k(1, 1, 9, 4), INK), 'exit': lambda d, k: (d.line(k(1, 1, 9, 9), INK, S), d.line(k(9, 1, 1, 9), INK, S))}.items():
    picture('w.' + name, 10, 10, sign)

# elements.xml has one line for each picture: base/elements.xml has only what is not to be guessed
ACCENT = {n for n in files if n.endswith('.on.png')} | {'p/fill.png', 'p/fill.up.png'}
listed = ''.join(f'  <bitmap id="va.{n[2:-4]}" file="{n}" density="{D}"{' gammagroup="Accent"' if n in ACCENT else ''}/>\n' for n in sorted(files) if not n.startswith('p/w.'))

for f in sorted(HERE.glob('*.xml')): files[f.name] = f.read_text().replace('<!--PICTURES-->\n', listed).encode()
with zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_DEFLATED) as z:
    for n in sorted(files):
        i = zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0))
        i.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(i, files[n])
print(f'{sys.argv[1]}: {len(files)} files, {Path(sys.argv[1]).stat().st_size} bytes')
