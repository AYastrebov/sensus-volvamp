#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Runs the built program in the kit's simulator, and qml/ in the PC's Qt 6 with a stand-in for the program.

  run.py package-folder/ output-folder/ [part...]

kit/sim/ihu_app.py has the helpers and says what this cannot show."""
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

KIT = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit')
sys.path.insert(0, str(KIT / 'sim'))
from ihu_app import App  # noqa: E402

app = App(sys.argv[1], sys.argv[2], sys.argv[3:])


HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[2])
SKIN, BASE = OUT / 'test.wal', HERE.parent / 'build/base.wal'
# where things are on the full screen with the app's own skin: the player is 748 x 480 from 10,56 on, the list is below it, all twice as large as in base/
FILES, UP, ADD_ALL, SONGS = (384, 560), (384, 560), (630, 560), (130, 560)
ROW = lambda n: (200, 608 + 48 * n)
PREVIOUS, PLAY, PAUSE, STOP, NEXT, EJECT = ((84 + 120 * n, 388) for n in range(6))
OPEN = [(3, *FILES), (4, *ROW(0))]                         # the list of the stick
ALL = OPEN + [(5, *ADD_ALL)]


def run(name, taps, args, stick=True, before=None, songs=HERE / 'music'):
    """taps: (second, x, y). -> (log, what is wrong, the app's folder on the unit)"""
    def fill(root):
        if stick:
            shutil.copytree(songs, root / 'UH1', dirs_exist_ok=True)
            shutil.copy(SKIN, root / 'UH1/test.wal')
        if before: before(app.data(name))
    touch = ' '.join(f'--signal {t},touched,0,{x},{y} --signal {t + 0.1:.2f},touched,2,{x},{y}' for t, x, y in taps)
    log, bad, _ = app.unit(name, f'--state 0.3,4 {touch} {args}', fill)
    if '[amp] skin: ' not in log: bad.append('no skin was opened')
    return log, bad + [ln for ln in log.splitlines() if 'panicked' in ln], app.data(name)


def lacks(log, *want):
    """texts that the log must have, in this order"""
    at, bad = 0, []
    for t in want:
        i = log.find(t, at)
        if i < 0: bad.append(f'no {t!r}' + (' in its place' if t in log else ''))
        else: at = i + len(t)
    return bad


def seconds(log): return [float(s) for s in re.findall(r'sound is closed, ([\d.]+) s in all', log)]
def state(folder):
    """what the app has kept: the newer of the two files"""
    files = [f.read_bytes() for f in (folder / 'state.a', folder / 'state.b') if f.exists()]
    text = max(files, key=lambda b: int.from_bytes(b[4:8], 'little'))[16:].decode() if files else ''
    return [ln.split('\t') for ln in text.splitlines()]
def pc(*args): p = subprocess.run([HERE / 'pc/target/release/pc', *map(str, args)], capture_output=True, text=True, timeout=300); return p.stdout + p.stderr


def engine():
    """the skin engine on this computer: a skin with a script; what is drawn in parts is what is drawn as a whole"""
    log = pc('build/base.wal', SKIN, OUT, 'text:label', 'play', 'wait:200', 'text:label', 'tap:probe', 'text:label', 'tap:play', 'wait:3000', 'same', 'theme:1', 'same', 'shot:engine')
    bad = lacks(log, 'text label: loaded', 'text label: plays', 'text label: clicked', '[Play]')
    own = pc('build/base.wal', '-', OUT, 'play', 'wait:3000', 'same', 'tap:eq', 'wait:500', 'same', 'tap:eject', 'wait:500', 'same', 'at:384,560')
    bad += lacks(own, '[Eject]', '[Open(0)]')
    for t in (log, own): bad += [ln for ln in t.splitlines() if 'dots differ' in ln and ' 0 dots' not in ln or 'panicked' in ln or ' x ' in ln]
    return bad


def damaged():
    log = pc('fuzz', 'build/base.wal', SKIN, 20000)
    return [] if re.search(r'20000 damaged skins, \d{4,} opened, 0 bad', log) else log.splitlines()[-5:]


def songs():
    """damaged music files against the real decoders, on this computer with clang's checks for memory; then their names"""
    files = sorted(str(f) for d in ('damage', 'music') for f in (HERE / d).rglob('*') if f.is_file())
    log = subprocess.run([OUT / 'songs', 'whole', *files], capture_output=True, text=True, timeout=60).stdout
    bad = [ln for ln in log.splitlines() if ': plays' not in ln and 'd.mp3' not in ln]     # d.mp3 is no song
    if log.count(': plays') < 19: bad.append('too few songs play undamaged')
    parts = [subprocess.Popen([OUT / 'songs', str(i * 25000), str((i + 1) * 25000), *files], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for i in range(4)]
    for p in parts:
        log = p.communicate(timeout=300)[0]
        if p.returncode or not re.search(r'25000 damaged songs, \d{5} opened, \d{5} sounded, 0 bad', log): bad += log.splitlines()[:12]
    log = pc('tags', 200000, *files)
    return bad + ([] if re.search(r'200000 damaged names, \d{5,} read, 0 bad', log) else log.splitlines()[-5:])


def strange():
    """a stick of damaged songs in the unit's own 32-bit program: it names them, tries them all and gives the sound back"""
    folder = OUT / 'damaged-songs'
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    files = sorted(str(f) for f in (HERE / 'damage').iterdir())
    subprocess.run([OUT / 'songs', 'write', folder, '100', '130', *files], check=True)
    # lengths in a tag that go past 32 bits: a PC's 64 do not notice
    for i, n in enumerate((0xFFFFFFEC, 0xFFFFFFFF, 0xFFFFFFF2, 0x7FFFFFFF)):
        (folder / f'00{i}.mp3').write_bytes(b'ID3\x03\x00\x40\x00\x00\x02\x00' + n.to_bytes(4, 'big') + bytes(300))
    log, bad, _ = run('strange', ALL, '--exit-after 22', songs=folder)
    return bad + lacks(log, '34 songs found', 'a song cannot be played', 'sound opens', 'is given back')


def plays():
    """a whole stick: the folder's songs first, then the folders'; three formats one after the other, and a file that is no song"""
    log, bad, folder = run('plays', ALL, '--exit-after 19')
    bad += lacks(log, '4 songs found', "the car's answers are heard: 1", 'the music output is asked for', 'device 44 at 44100', 'device 44 at 44100', 'device 44 at 48000', 'a song cannot be played', 'is given back')
    if [round(s) for s in seconds(log)] != [4, 2, 1]: bad.append(f'4, 2 and 1 s should sound, not {seconds(log)}')
    names = [ln[2] for ln in state(folder) if ln[0] == 'song']
    if names != ['Tester - Sine One', 'Tester - Zwölf', 'c', 'd']: bad.append(f'the songs are {names}')
    return bad + ["a song's name is in the log"] * ('Sine' in log or 'Zw' in log)


def buttons():
    """pause holds the song and goes on in it; next; stop gives the car its sound back; the button beside the knob"""
    log, bad, _ = run('buttons', ALL + [(7, *PAUSE), (9, *PLAY), (10, *NEXT), (11, *STOP), (12, *PLAY)], '--signal 13,keyed,16777344 --exit-after 15')
    s = seconds(log)
    if len(s) != 4: return bad + [f'the sound should begin and end four times, not {len(s)}']
    if not 1 < s[0] < 2.9: bad.append(f'{s[0]} s until the pause')
    return bad + lacks(log, 'is given back', 'sound opens')


def tile():
    """the open tile: large buttons of its own over any skin; play without songs opens the files on the full screen"""
    log, bad, _ = run('tile', ALL, '--state 7,3 --signal 9,touched,0,300,810 --signal 9.1,touched,2,300,810 --signal 11,touched,0,660,810 --signal 11.1,touched,2,660,810 --exit-after 12')
    if len(seconds(log)) != 1 or 'asking for full screen' not in log: bad.append(f'one pause and then the full screen: {seconds(log)}')
    log, more, _ = run('tile-2', [], '--state 2,3 --signal 4,touched,0,300,810 --signal 4.1,touched,2,300,810 --exit-after 5')
    return bad + more + lacks(log, 'asking for full screen')


def seek():
    """a touch on the place bar"""
    log, bad, _ = run('seek', ALL + [(6, 620, 296)], '--exit-after 9')
    s = seconds(log)
    return bad + [f'the rest of the first song should be about a second: {s}'] * (len(s) < 2 or not 0.3 < s[1] < 2)


def radio():
    """the car takes the sound for two seconds: silence, then the song goes on by itself"""
    log, bad, _ = run('radio', ALL, '--car radio --exit-after 16')
    s = seconds(log)
    return bad + lacks(log, 'the car is told that the music has stopped', 'sound opens') + [f'the first song in two parts: {s}'] * (len(s) < 2 or not 3.5 < s[0] + s[1] < 6.5)


def refused():
    """the sound is another's, or there is none: no hang, no crash, a line in the log"""
    log, bad, _ = run('refused', ALL, '--car busy --exit-after 10')
    bad += lacks(log, "it is another's")
    log, more, _ = run('refused-2', ALL, '--car no-sound --exit-after 10')
    return bad + more + lacks(log, 'a song cannot be played')


def hidden():
    """the music plays on while another app is on the screen, and nothing is drawn"""
    log, bad, _ = run('hidden', ALL, '--state 6,2 --exit-after 15')
    return bad + [f'only {seconds(log)} s sound'] * (len(seconds(log)) != 3)


def skin():
    """a skin from the stick is worn, stays after a restart without the stick, and is dropped when it has ended the app twice"""
    log, bad, folder = run('skin', OPEN + [(5, *ROW(2))], f'--shot 7,{OUT}/skin.png --close-at 8 --exit-after 12')
    bad += lacks(log, '1 scripts')
    if not (folder / 'skin.wal').exists(): return bad + ['the skin is not kept']
    if (folder / 'trying-skin').exists(): bad.append('the mark is still there after an orderly end')
    log, more, _ = run('skin', [], '--exit-after 2', False)
    bad += more + lacks(log, '1 scripts')
    log, more, _ = run('skin', [], '--exit-after 2', False)              # the second end without a word
    log, last, _ = run('skin', [], '--exit-after 2', False)
    return bad + more + last + lacks(log, 'has ended the app twice', ' 0 scripts') + ['the skin is still there'] * (folder / 'skin.wal').exists()


def bad_skin():
    """a kept skin that is no archive"""
    log, bad, folder = run('bad_skin', [], '--exit-after 2', before=lambda d: (d / 'skin.wal').write_bytes(b'PK\x03\x04' + bytes(500)))
    return bad + ['it is still there'] * (folder / 'skin.wal').exists()


def kept():
    """the list, the song and the volume come back after the app was ended without a word"""
    log, bad, folder = run('kept', ALL + [(6, *NEXT), (8, 60, 488)], '--exit-after 11')
    log, more, _ = run('kept', [], '--exit-after 2', False)
    s = {ln[0]: ln[1] for ln in state(folder) if len(ln) > 1}
    if int(s.get('volume', 255)) > 100: bad.append(f'the volume is {s.get("volume")}')
    if s.get('current') == '0': bad.append('the second song was chosen')
    return bad + more + lacks(log, '4 songs from the last time')


def page():
    p = app.page()
    if p.bad: return p.result()
    p.hear('touched', 'keyed')
    im = p.shot('tile')
    p.outside(im, (4, 600), (300, 315), (300, 900))
    p.expect('inside the tile', im.pixelColor(12, 800).name(), '#000000')
    p.tap('skin')
    x, y = 8 + 748 // 2, 499 + 397 // 2
    p.expect('a touch, in the places of the screen', [(t[0], t[1]) for t in p.told if t[0] == 'touched'], [('touched', 0), ('touched', 2)])
    p.expect('its place', all(abs(t[2] - x) < 3 and abs(t[3] - y) < 3 for t in p.told), True)
    p.place(10, 56, 748, 856, 1)
    p.shot('full')
    return p.result()


def build():
    """the PC's side of the engine; from another folder, for .cargo/config.toml here is the unit's"""
    p = subprocess.run(['cargo', 'build', '--release', '-q', '--manifest-path', HERE / 'pc/Cargo.toml'], cwd='/', capture_output=True, text=True)
    if p.returncode: sys.exit(p.stderr)
    subprocess.run([sys.executable, HERE / 'make-skin.py', SKIN], check=True)
    p = subprocess.run([HERE / 'songs/build.sh', OUT.resolve() / 'songs'], capture_output=True, text=True, env={**os.environ, 'KIT': str(KIT.resolve())})
    if p.returncode: sys.exit(p.stderr)


build()
results = app.together({f.__name__: f for f in (engine, damaged, songs, strange, plays, buttons, tile, seek, radio, refused, hidden, skin, bad_skin, kept)})
results.update(app.usual())
if not app.only or 'page' in app.only: results['page'] = page()     # last and here: Qt wants the first thread
app.report(results)
