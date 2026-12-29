#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Writes a small Winamp3 skin with a compiled script, all made here: make-skin.py TO.wal. Its files are stored as they are, so that damaged
bytes reach the readers of the PNGs, the XML and the script."""
import struct
import sys
import zipfile
import zlib


def png(w, h, dot):
    rows = b''.join(b'\0' + b''.join(bytes(dot(x, y)) for x in range(w)) for y in range(h))
    piece = lambda name, b: struct.pack('>I', len(b)) + name + b + struct.pack('>I', zlib.crc32(name + b))
    return b'\x89PNG\r\n\x1a\n' + piece(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + piece(b'IDAT', zlib.compress(rows)) + piece(b'IEND', b'')


def script():
    text = lambda s: struct.pack('<H', len(s)) + s.encode()
    classes = [0xD6F50F64, 0xEFAA8672, 0x698EDDCD, 0x4EE3E199, 0x45BE95E5]                      # System, Text, Button, GuiObject, Group
    methods = [(0, 'onScriptLoaded'), (0, 'getScriptGroup'), (4, 'findObject'), (1, 'setText'), (0, 'onPlay'), (3, 'onLeftClick')]
    # the system, the text, the button; then texts
    words = ['label', 'loaded', 'plays', 'probe', 'clicked']
    objects = [(0, 1), (1, 1), (2, 1)]
    var = b''.join(struct.pack('<BBHHH5xB', c, o, 0, 0, 0, 0) for c, o in objects) + b''.join(struct.pack('<BBHHH5xB', 6, 0, 0, 0, 0, 0) for _ in words)
    push, pop, let, end = lambda v: struct.pack('<BI', 1, v), b'\x02', b'\x30', b'\x21'
    call = lambda m: struct.pack('<BI', 24, m)
    find = lambda to, word: push(to) + push(0) + call(1) + push(word) + call(2) + let + pop
    say = lambda word: push(1) + push(word) + call(3) + pop
    parts = [find(1, 3) + find(2, 6) + say(4) + end, say(5) + end, say(7) + end]
    at = [0, len(parts[0]), len(parts[0]) + len(parts[1])]
    code = b''.join(parts)
    return (b'FG' + struct.pack('<HI', 0x403, 23) + struct.pack('<I', len(classes)) + b''.join(struct.pack('<I12x', c) for c in classes)
            + struct.pack('<I', len(methods)) + b''.join(struct.pack('<HH', c, 0) + text(n) for c, n in methods)
            + struct.pack('<I', len(objects) + len(words)) + var
            + struct.pack('<I', len(words)) + b''.join(struct.pack('<I', 3 + i) + text(w) for i, w in enumerate(words))
            + struct.pack('<I', 3) + struct.pack('<9I', 0, 0, at[0], 0, 4, at[1], 2, 5, at[2]) + struct.pack('<I', len(code)) + code)


SKIN = '''<?xml version="1.0" encoding="UTF-8"?>
<WinampAbstractionLayer version="0.8"><skininfo><name>Test</name></skininfo>
<elements><bitmap id="back" file="back.png"/><bitmap id="key" file="key.png" gammagroup="Keys"/><bitmap id="key.down" file="key.png" x="10" w="20" h="20"/><color id="ink" value="10,20,30"/></elements>
<gammaset id="Plain"><gammagroup id="Keys" value="0,0,0"/></gammaset><gammaset id="Red"><gammagroup id="Keys" value="4096,-2000,-2000" gray="1"/></gammaset>
<container id="main" name="Main"><layout id="normal" background="back" w="200" h="100">
<text id="label" text="before" x="10" y="10" w="180" h="16" color="ink"/><text display="songname" ticker="1" x="10" y="30" w="60" h="16" color="255,255,255"/><text display="time" x="120" y="30" w="60" h="16"/>
<button id="play" action="PLAY" image="key" downImage="key.down" x="10" y="60"/><button id="probe" image="key" downImage="key.down" x="60" y="60"/>
<slider id="volume" action="VOLUME" thumb="key" x="100" y="60" w="90" h="20"/><vis x="100" y="82" w="90" h="16"/><script file="scripts/test.maki"/></layout></container></WinampAbstractionLayer>'''
files = {'skin.xml': SKIN.encode(), 'back.png': png(200, 100, lambda x, y: (200, 220 - y, 180, 255)), 'key.png': png(30, 20, lambda x, y: (40 + x * 5, 90, 160, 255 if (x - 15) ** 2 + (y - 10) ** 2 < 90 else 120)),
         'scripts/test.maki': script()}
with zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_STORED) as z:
    for n, b in files.items(): z.writestr(zipfile.ZipInfo(n, (2026, 1, 1, 0, 0, 0)), b)
