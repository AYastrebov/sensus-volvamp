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
import threading
import time
from pathlib import Path

KIT = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit')
sys.path.insert(0, str(KIT / 'sim'))
import ihu_app  # noqa: E402
import ihu_logs  # noqa: E402
import ihu_loop  # noqa: E402
import ihu_trouble  # noqa: E402
from ihu_app import App  # noqa: E402
from PySide6.QtGui import QGuiApplication, QImage  # noqa: E402

app = App(sys.argv[1], sys.argv[2], sys.argv[3:])
QT = QGuiApplication([])      # first of all: Qt takes the thread that first uses it for its main one. If that were the one of `moved`, `page` would wait for ever


HERE = Path(__file__).resolve().parent
for m in (ihu_app, ihu_logs, ihu_loop, ihu_trouble): m.SIM = HERE / 'sim.py'      # it says why
OUT = Path(sys.argv[2])
SKIN, BASE = OUT / 'test.wal', HERE.parent / 'build/base.wal'
# where things are on the full screen with the app's own skin: the player is 748 x 388 from 10,56 on, the list is below it, all twice as large as in base/
SONGS, FILES, SOUND, COLOURS = ((102 + 188 * n, 394) for n in range(4))
UP, ADD_ALL = (488, 478), (664, 478)
CLEAR = ADD_ALL
COPY_ALL = STOP = (312, 478)
ACT = lambda n: (680, 552 + 80 * n)                        # Copy or Delete at the right of a row
ROW = lambda n: (200, 552 + 80 * n)
SHUFFLE, PREVIOUS, PLAY, NEXT, REPEAT = ((84 + 150 * n, 296) for n in range(5))
PAUSE = PLAY
OPEN = [(3, *FILES), (4, *ROW(0))]                         # the list of the stick
ALL = OPEN + [(5, *ADD_ALL)]


def run(name, taps, args, stick=True, before=None, songs=HERE / 'music'):
    """taps: (second, x, y). -> (log, what is wrong, the app's folder on the unit)"""
    def fill(root):
        if stick:
            shutil.copytree(songs, root / 'UH1', dirs_exist_ok=True)
            shutil.copy(SKIN, root / 'UH1/test.wal')
        # as an installation leaves it
        there = app.data(name).parent / 'app/qml'
        there.mkdir(parents=True, exist_ok=True)
        shutil.copy(app.pkg / 'qml/demo.mp3', there)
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


def own(log): return '\n'.join(ln for ln in log.splitlines() if not ln.startswith('sim: '))      # what a unit's log would have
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
    own = pc('build/base.wal', '-', OUT, 'play', 'wait:3000', 'same', 'tap:eq', 'wait:500', 'same', 'tap:eject', 'wait:500', 'same', 'at:384,496')
    bad += lacks(own, '[Eject]', '[Open(0)]')
    other = pc('build/base.wal', SKIN, OUT, 'at:370,398', 'wait:300', 'same', 'at:480,398', 'at:690,398', 'at:690,440', 'at:200,440')
    bad += lacks(other, '[Eject]', '[AddAll]', '[CopyAll]', '[Act(0)]', '[Open(0)]')
    for t in (log, own, other): bad += [ln for ln in t.splitlines() if 'dots differ' in ln and ' 0 dots' not in ln or 'panicked' in ln or ' x ' in ln]
    return bad


def damaged():
    log = pc('fuzz', 'build/base.wal', SKIN, 20000)
    return [] if re.search(r'20000 damaged skins, \d{4,} opened, 0 bad', log) else log.splitlines()[-5:]


def songs():
    """the decoders and the readers of names on this computer: the sound is what it was (tests/songs.txt), and damaged files do no harm"""
    files = sorted(str(f) for d in ('damage', 'music') for f in (HERE / d).rglob('*') if f.is_file())
    bad = []
    if (now := pc('songs', 'whole', *files)) != (was := (HERE / 'songs.txt').read_text()): bad += ['not as in tests/songs.txt:'] + sorted(set(now.splitlines()) ^ set(was.splitlines()))
    log = pc('songs', 'fuzz', 0, 200000, *files)
    if not re.search(r'200000 damaged songs, \d{6} opened, \d{5,} sounded, 0 bad', log): bad += log.splitlines()[-12:]
    log = pc('tags', 200000, *files, *sorted((HERE / 'covers').iterdir()))
    return bad + ([] if re.search(r'200000 damaged names, \d{5,} read, \d{4,} covers drawn, 0 bad', log) else log.splitlines()[-5:])


def headers():
    """whole music files whose headers mislead: made here of the good ones"""
    folder, bad = OUT / 'headers', []
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    def heard(name, b, ms=None):
        """-> the numbers of a file, and its sound from ms on"""
        f, raw = folder / name, folder / (name + '.raw')
        f.write_bytes(b)
        log = pc('songs', 'whole', f)
        pc('songs', 'raw', f, raw, *([] if ms is None else [ms]))
        n = re.search(r'(\d+) ms, .*?(\d+) frames', log)
        return log, int(n[1]) if n else -1, int(n[2]) if n else -1, raw.read_bytes() if raw.exists() else b''
    # a FLAC's list of places: one that is good, one past the end, one that is wrong, one that is empty
    flac = (HERE / 'music/Album/b.flac').read_bytes()
    points = [(0, 0), (4608, 1 << 40), (40000, 99), (50000, 1 << 63), (2 ** 64 - 1, 0)]
    table = b''.join(s.to_bytes(8, 'big') + p.to_bytes(8, 'big') + b'\x12\x00' for s, p in points)
    log, _, n, _ = heard('table.flac', flac[:42] + b'\x03' + len(table).to_bytes(3, 'big') + table + flac[42:])
    if 'another sound' in log or n != 88200: bad.append(f'a FLAC with a wrong list of places: {log.strip()}')
    # an MP3 whose encoder never came back to write the number of frames
    a = (HERE / 'music/a.mp3').read_bytes()
    at = next(i for i in (a.find(b'Xing'), a.find(b'Info')) if i >= 0)
    log, ms, n, _ = heard('zero.mp3', a[:at + 8] + bytes(4) + a[at + 12:])
    if n < 176400 or not 3500 < ms < 4700: bad.append(f'an MP3 of 0 frames, it says: {log.strip()}')
    # one rate of bits all through, and a list of places that is a little wrong, as they all are
    b = bytearray((HERE / 'damage/steady.mp3').read_bytes())
    at = b.find(b'Info')
    b[at + 16:at + 116] = bytes(min(255, i * 256 // 100 + 40) for i in range(100))
    _, ms, n, _ = heard('steady.mp3', bytes(b))
    left = len(heard('steady.mp3', bytes(b), ms // 2)[3]) // 4
    # the first frames after a jump lack what the ones before them had left for them
    if abs(left - n / 2) > 8 * 1152: bad.append(f'from the middle of {n} frames of an even MP3 {left} are left')
    # two songs in one file, of different rates; the note in front speaks of the first only
    first, second = (HERE / 'damage/steady.mp3').read_bytes(), (HERE / 'damage/other-rate.mp3').read_bytes()
    log, _, n, raw = heard('joined.mp3', second + first * 6)
    alone, own = heard('steady.mp3', first)[2], heard('other.mp3', second)[2]
    want = own + 6 * alone * 48000 / 44100
    if abs(n - want) > want / 50: bad.append(f'of two joined songs {n} frames are heard, not {want:.0f}')
    # the second part is a tone of 600 a second still
    tail = [int.from_bytes(raw[i:i + 2], 'little', signed=True) for i in range(len(raw) - 4 * 40000, len(raw) - 4 * 16000, 4)]
    tone = sum(p < 0 <= q for p, q in zip(tail, tail[1:])) * 48000 / len(tail)
    if abs(tone - 600) > 15: bad.append(f'the second of two joined songs sounds at {tone:.0f} a second, not 600')
    return bad


def huge():
    """a script gives things sizes and places past 32 bits: nothing ends, and what is drawn in parts is right"""
    bad = []
    for v in ('0,0,1073741824,10', '0,0,10,1073741824', '0,0,2147483647,2147483647', '-2147483648,-2147483648,2147483647,2147483647', '2147483647,2147483647,5,5', '0,0,536870912,536870912'):
        for w in ('base', SKIN):
            log = pc('build/base.wal', '-' if w == 'base' else SKIN, OUT, f'resize:{"play" if w != "base" else "display"},{v}', 'wait:100', f'glide:{"probe" if w != "base" else "vis"},{v}', 'wait:1500', 'same')
            if 'panicked' in log or ' 0 dots' not in log: bad.append(f'{v}: {log.strip()[-200:]}')
    return bad


def moved():
    """the unit moves the open tile, of the same size: the skin goes with it although nothing in it changes"""
    root = OUT / 'moved/root'
    app.data('moved').mkdir(parents=True)
    p = subprocess.run([HERE / 'sim.py', '--move', '6', '-60', app.exe, '--id', hex(app.id), '--root', root, *f'--state 3,3 --shot 5.5,{OUT}/moved-1.png --shot 8.5,{OUT}/moved-2.png --exit-after 9'.split()], capture_output=True, text=True, timeout=300)
    log = p.stdout + p.stderr
    (OUT / 'moved/log.txt').write_text(log)
    bad = lacks(log, 'place 8,320', 'place 8,260')
    a, b = QImage(f'{OUT}/moved-1.png'), QImage(f'{OUT}/moved-2.png')
    dots = [(x, y) for x in range(20, 740, 24) for y in range(520, 880, 12)]
    seen = [a.pixel(x, y) for x, y in dots]
    if len(set(seen)) < 5: bad.append('there is no skin in the picture')
    wrong = sum(b.pixel(x, y - 60) != s for (x, y), s in zip(dots, seen))
    return bad + [f'{wrong} of {len(dots)} dots did not go with the tile'] * (wrong > len(dots) // 50)


def strange():
    """a stick of damaged songs in the unit's own 32-bit program: it names them, tries them all and gives the sound back"""
    folder = OUT / 'damaged-songs'
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    files = sorted(str(f) for f in (HERE / 'damage').iterdir())
    pc('songs', 'write', folder, 100, 130, *files)
    # lengths in a tag that go past 32 bits: a PC's 64 do not notice
    for i, n in enumerate((0xFFFFFFEC, 0xFFFFFFFF, 0xFFFFFFF2, 0x7FFFFFFF)):
        (folder / f'00{i}.mp3').write_bytes(b'ID3\x03\x00\x40\x00\x00\x02\x00' + n.to_bytes(4, 'big') + bytes(300))
    log, bad, _ = run('strange', ALL, '--exit-after 40', songs=folder)
    return bad + lacks(log, '34 songs found', 'a song cannot be played', 'sound opens', 'is given back')


def plays():
    """a whole stick: the folder's songs first, then the folders'; three formats one after the other, and a file that is no song"""
    log, bad, folder = run('plays', ALL, '--exit-after 19')
    bad += lacks(log, '4 songs found', "the car's answers are heard: 1", 'the music output is asked for', 'device 44 at 44100', 'device 44 at 44100', 'device 44 at 48000', 'a song cannot be played', 'is given back')
    if [round(s) for s in seconds(log)] != [4, 2, 1]: bad.append(f'4, 2 and 1 s should sound, not {seconds(log)}')
    names = [ln[2] for ln in state(folder) if ln[0] == 'song']
    if names != ['Tester - Sine One', 'Tester - Zwölf', 'c', 'd']: bad.append(f'the songs are {names}')
    return bad + ["a song's name is in the log"] * any(w in own(log) for w in ('Sine', 'Zw'))


def buttons():
    """pause holds the song and goes on in it; next; the button beside the knob; an empty list gives the car its sound back"""
    log, bad, _ = run('buttons', ALL + [(7, *PAUSE), (9, *PLAY), (10, *NEXT), (12.6, *CLEAR)], '--signal 11,keyed,16777344 --signal 12,keyed,16777344 --exit-after 15')
    s = seconds(log)
    if len(s) != 4: return bad + [f'the sound should begin and end four times, not {len(s)}']
    if not 1 < s[0] < 2.9: bad.append(f'{s[0]} s until the pause')
    return bad + lacks(log, 'is given back')


def tile():
    """the open tile: large buttons of its own over any skin; play without songs opens the files on the full screen"""
    log, bad, _ = run('tile', ALL, '--state 7,3 --signal 9,touched,0,300,810 --signal 9.1,touched,2,300,810 --signal 11,touched,0,660,810 --signal 11.1,touched,2,660,810 --exit-after 12')
    if len(seconds(log)) != 1 or 'asking for full screen' not in log: bad.append(f'one pause and then the full screen: {seconds(log)}')
    log, more, _ = run('tile-2', [(3, *ADD_ALL)], '--state 4,3 --signal 6,touched,0,300,810 --signal 6.1,touched,2,300,810 --exit-after 8')      # Clear, in that place
    return bad + more + lacks(log, 'asking for full screen')


def covers():
    """what a song's file says of itself, and its cover: a JPEG, a progressive one that is wider than high, a PNG smaller than the picture, none"""
    want = ['Tester | Covers | Jörg | f00 0f0 00f fff 0f0', 'Tester |  | Wide | f00 0f0 00f fff 000', ' | Covers | Small | f00 0f0 00f fff 0f0', ' |  |  | no cover']
    got = pc('tag', *sorted((HERE / 'covers').iterdir())).splitlines()
    near = lambda a, b: len(a) == len(b) and all(x == y or {x, y} <= set('01') or {x, y} <= set('ef') for x, y in zip(a, b))
    return [f'{g!r} instead of {w!r}' for g, w in zip(got, want) if not near(g, w)] + [f'{len(got)} lines'] * (len(got) != len(want))


def display():
    """the driver display: each song once with its cover, only while the app has the sound, and again when the radio gives it back"""
    log, bad, _ = run('display', ALL, '--exit-after 18', songs=HERE / 'covers')
    shows = re.findall(r'the driver display shows (.*)', log)
    want = ['VolvAmp | Tester | Covers | Jörg 30054 BM', 'VolvAmp | Tester |  | Wide 30054 BM', 'VolvAmp |  | Covers | Small 30054 BM', 'VolvAmp |  |  | d']
    if shows != want: bad.append(f'the driver display shows {shows}')
    log, more, _ = run('display-2', ALL, '--car radio --exit-after 11', songs=HERE / 'covers')
    shows = re.findall(r'the driver display shows (.*)', log)
    if shows[:2] != want[:1] * 2: more.append(f'after the radio it shows {shows}')
    if any(w in own(log) for w in ('Tester', 'Covers')): more.append('the log names a song')
    return bad + more


def media():
    """the media tile, which is higher: play, and the full screen, where its buttons are"""
    log, bad, _ = run('media', [], '--media --state 3,3 --signal 4,touched,0,300,720 --signal 4.1,touched,2,300,720 --signal 7,touched,0,660,720 --signal 7.1,touched,2,660,720 --exit-after 9', False)
    return bad + lacks(log, 'place 8,160 748 x 655', 'device 44 at 44100', 'asking for full screen')


def demo():
    """a first start without a stick: play plays the song of the package. Once there is a song of the user's it leaves the list"""
    log, bad, folder = run('demo', [], '--state 3,3 --signal 4,touched,0,300,810 --signal 4.1,touched,2,300,810 --exit-after 8', False)
    bad += lacks(log, 'device 44 at 44100')
    names = [ln[2] for ln in state(folder) if ln[0] == 'song']
    if names != ['Emma M. Andersson - Megasong']: bad.append(f'the songs are {names}')
    log, more, folder = run('demo', OPEN + [(5, *ROW(1))], '--exit-after 10')
    names = [ln[2] for ln in state(folder) if ln[0] == 'song']
    return bad + more + [f'then they are {names}'] * (names != ['Tester - Sine One'])


def on_unit(folder): return {str(f.relative_to(folder / 'music')): f.read_bytes() for f in (folder / 'music').rglob('*') if f.is_file()} if (folder / 'music').exists() else {}
def on_stick(folder=HERE / 'music'): return {str(f.relative_to(folder)): f.read_bytes() for f in folder.rglob('*') if f.is_file() and f.suffix in ('.mp3', '.flac', '.wav')}


def copies():
    """one song, then the whole stick, to the unit's disk; its songs play from there, also the next time without the stick"""
    log, bad, folder = run('copies', OPEN + [(5, *ACT(1)), (6.5, *COPY_ALL), (8.5, *UP), (9.5, *ROW(1)), (10.5, *ADD_ALL)], f'--shot 8.2,{OUT}/copied.png --shot 10.3,{OUT}/on-unit.png --exit-after 14')
    bad += lacks(log, 'copied 1 songs to the unit, 0 were there, 0 failed', 'copied 3 songs to the unit, 1 were there, 0 failed', '4 songs found', 'device 44 at 44100')
    if on_unit(folder) != on_stick(): bad.append(f'on the unit are {sorted(on_unit(folder))}')
    if (folder / 'copying').exists(): bad.append('the piece is still there')
    paths = [ln[1] for ln in state(folder) if ln[0] == 'song']
    if len(paths) != 4 or not all('\\data\\music\\' in p for p in paths): bad.append(f'the list has {paths}')
    if any(w in own(log) for w in ('Album', 'a.mp3')): bad.append('the log names a song')
    # the stick is empty now: the second row is the unit, the album is its first
    shutil.rmtree(OUT / 'copies/root/UH1')
    log, more, _ = run('copies', [(3, *CLEAR), (4, *FILES), (5, *ROW(1)), (6, *ROW(0)), (7, *ROW(0))], '--exit-after 9', False)
    return bad + more + lacks(log, '4 songs from the last time', 'device 44 at 44100')


def deletes():
    """only the second of two quick taps deletes, a playing song too, and it leaves the list; nothing on a stick goes"""
    def before(d): shutil.copytree(HERE / 'music', d / 'music')
    there = [(3, *FILES), (4, *ROW(1))]
    log, bad, folder = run('deletes', there + [(5, *ACT(1)), (10, *ACT(1))], '--exit-after 12', before=before)
    if len(on_unit(folder)) != 4: bad.append('one tap, and another after five seconds, have deleted')
    log, more, folder = run('deletes-2', there + [(5, *ADD_ALL), (7, *FILES), (8, *ROW(1)), (9, *ACT(1)), (9.6, *ACT(1)), (11.5, *ACT(0)), (12.1, *ACT(0))], f'--shot 9.4,{OUT}/sure.png --exit-after 15', before=before)
    bad += more + lacks(log, 'sound opens', 'deleted from the unit', 'deleted from the unit')
    if on_unit(folder) or list((folder / 'music').iterdir()): bad.append(f'still there: {sorted(on_unit(folder))}')
    if [ln for ln in state(folder) if ln[0] == 'song']: bad.append('deleted songs are in the list')
    if on_stick(OUT / 'deletes-2/root/UH1') != on_stick(): bad.append('the stick has changed')
    return bad


def copy_troubles():
    """another song of the same name, a full disk, a stop, a stick that is pulled out, an end without a word: whole songs only, and nothing is lost"""
    def other(d): (d / 'music').mkdir(parents=True); (d / 'music/a.mp3').write_bytes(b'mine')
    log, bad, folder = run('trouble', OPEN + [(5, *ACT(1)), (6.5, *ACT(1))], '--exit-after 8', before=other)
    f = on_unit(folder)
    if f != {'a.mp3': b'mine', 'a (2).mp3': (HERE / 'music/a.mp3').read_bytes()}: bad.append(f'two songs of one name: {sorted(f)}')
    log, more, folder = run('trouble-2', OPEN + [(5, *COPY_ALL)], '--free 200 --exit-after 7')
    bad += more + lacks(log, 'the disk is full') + ['copied to a full disk'] * bool(on_unit(folder))
    many = OUT / 'many'
    shutil.rmtree(many, ignore_errors=True)
    many.mkdir()
    for i in range(60):
        with (many / f'{i:02}.mp3').open('wb') as f: f.truncate(4 << 20)
    def whole(name, folder):
        n = [len(b) for b in on_unit(folder).values()]
        return [f'{name}: {len(n)} songs, of {set(n)} bytes'] * (not 0 < len(n) < 60 or set(n) != {4 << 20}) + [f'{name}: the piece is still there'] * (folder / 'copying').exists()
    log, more, folder = run('trouble-3', OPEN + [(5, *COPY_ALL), (6.2, *STOP)], '--exit-after 9', songs=many)
    bad += more + lacks(log, ', stopped') + whole('stopped', folder)
    def pull():
        root, end = OUT / 'trouble-4/root', time.monotonic() + 100
        while time.monotonic() < end and not (app.data('trouble-4') / 'music/02.mp3').exists(): time.sleep(0.02)
        if (root / 'UH1').exists(): (root / 'UH1').rename(OUT / 'trouble-4/away')
    t = threading.Thread(target=pull)
    t.start()
    log, more, folder = run('trouble-4', OPEN + [(5, *COPY_ALL)], '--exit-after 11', songs=many)
    t.join()
    bad += more + lacks(log, 'the stick is gone') + whole('pulled out', folder)
    log, more, folder = run('trouble-5', OPEN + [(5, *COPY_ALL)], '--exit-after 6.2', songs=many)
    bad += more + ['nothing was being copied'] * (not (folder / 'copying').exists())
    log, more, folder = run('trouble-5', [], '--exit-after 2', False)
    shutil.rmtree(many)
    return bad + more + whole('ended', folder)


def seek():
    """a touch on the place bar"""
    log, bad, _ = run('seek', ALL + [(6, 620, 192)], '--exit-after 9')
    s = seconds(log)
    return bad + [f'the rest of the first song should be about a second: {s}'] * (len(s) < 2 or not 0.3 < s[1] < 2)


def radio():
    """the car takes the sound for two seconds: silence, then the song goes on by itself"""
    log, bad, _ = run('radio', ALL, '--car radio --exit-after 16')
    s = seconds(log)
    return bad + lacks(log, 'the car is told that the music has stopped', 'sound opens') + [f'the first song in two parts: {s}'] * (len(s) < 2 or not 3.5 < s[0] + s[1] < 6.5)


def again():
    """play, while the car has given the sound to another: the song goes on where it was, on the open tile and with the button beside the knob"""
    bad = []
    for name, how in (('again', '--state 6,3 --signal 8,touched,0,300,810 --signal 8.1,touched,2,300,810'), ('again-2', '--signal 8,keyed,16777344')):
        log, more, _ = run(name, ALL, f'--car radio {how} --exit-after 12.5')
        s = seconds(log)
        bad += more + lacks(log, 'the car is told that the music has stopped', 'sound opens')
        if len(s) < 2 or not 3.5 < s[0] + s[1] < 5: bad.append(f'{name}: the first song, of 4 s, in two parts: {s}')
    return bad


def chosen():
    """the radio, and then this app again, chosen at the wheel: the unit gives the sound back without a word, only an app that asks hears of it"""
    log, bad, _ = run('chosen', ALL, '--silent --exit-after 14')
    s = seconds(log)
    return bad + lacks(log, 'the car is told that the music has stopped', 'sound opens') + [f'the first song in two parts: {s}'] * (len(s) < 2 or not 3.5 < s[0] + s[1] < 6.5)


def goes_on():
    """closed while it played, as the unit does when the driver chooses the radio: the next start goes on there. Not after a pause, not if the app has just failed, and it waits for the stick"""
    def data(folder): return {ln[0]: ln[1] for ln in state(folder) if len(ln) > 1}
    log, bad, folder = run('goes_on', ALL, '--close-at 11.2')
    was = data(folder)
    if was.get('playing') != '1': bad.append(f'closed while it played, but kept as {was.get("playing")}')
    log, more, _ = run('goes_on', [], '--exit-after 5')
    bad += more + lacks(log, 'goes on where it was closed', 'sound opens')
    # paused in the middle of a song
    log, more, folder = run('goes_on-4', ALL + [(10.3, *PAUSE)], '--close-at 11.6')
    bad += more
    if data(folder).get('playing') != '0' or data(folder).get('at', '0') == '0': bad.append(f'paused, but kept as {data(folder)}')
    log, more, _ = run('goes_on-4', [], '--exit-after 5')
    bad += more + ['it plays after a pause'] * ('sound opens' in log)
    # it ends without a word soon after it began by itself
    run('goes_on-2', ALL, '--close-at 11.2')
    log, more, folder = run('goes_on-2', [], '--exit-after 4.5')
    bad += more + lacks(log, 'goes on where it was closed')
    if data(folder).get('playing') != '0': bad.append('a song that ended the app at once would begin again')
    # no stick
    run('goes_on-3', ALL, '--close-at 11.2')
    shutil.move(OUT / 'goes_on-3/root/UH1', OUT / 'goes_on-3/away')
    log, more, _ = run('goes_on-3', [], '--exit-after 5', False)
    return bad + more + ['it goes on without its file'] * ('goes on' in log or 'cannot be played' in log)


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


def font():
    """the unit's own font is read where it lies; one that ended the app is left alone, and so is a file that is no font"""
    def there(d, b): f = d.parents[3] / 'SD2/APL/RES'; f.mkdir(parents=True, exist_ok=True); (f / 'VolvoSansGlobalLight.ttf').write_bytes(b)
    real = (HERE.parent / 'fonts/LiberationSans-Regular.ttf').read_bytes()
    log, bad, folder = run('font', [], '--exit-after 3', before=lambda d: there(d, real))
    bad += lacks(log, "the unit's own", '[screen] first picture') + ['its mark is still there'] * (folder / 'asking-font').exists()
    version = re.search(r'VolvAmp (\S+) in', log)[1]
    (folder / 'asking-font').write_bytes(version.encode('utf-16-le'))
    log, more, _ = run('font', [], '--exit-after 3')
    bad += more + lacks(log, 'it does not ask any more', "the program's", '[screen] first picture')
    log, more, _ = run('font-2', [], '--exit-after 3', before=lambda d: there(d, bytes(5000)))
    return bad + more + lacks(log, '[screen] first picture')


def bad_skin():
    """a kept skin that is no archive"""
    log, bad, folder = run('bad_skin', [], '--exit-after 2', before=lambda d: (d / 'skin.wal').write_bytes(b'PK\x03\x04' + bytes(500)))
    return bad + ['it is still there'] * (folder / 'skin.wal').exists()


def kept():
    """the list, the song and the volume come back after the app was ended without a word"""
    log, bad, folder = run('kept', ALL + [(6, *NEXT), (7, *SOUND), (8, 120, 544)], '--exit-after 11')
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
    rust = re.search(r'channel = "(.+)"', (HERE.parent / 'rust-toolchain.toml').read_text())[1]      # GitHub's machine has this one only
    p = subprocess.run(['cargo', 'build', '--release', '-q', '--manifest-path', HERE / 'pc/Cargo.toml'], cwd='/', capture_output=True, text=True, env={**os.environ, 'RUSTUP_TOOLCHAIN': rust})
    if p.returncode: sys.exit(p.stderr)
    subprocess.run([sys.executable, HERE / 'make-skin.py', SKIN], check=True)


build()
# these take all the processor's cores: beside them the simulators would be too slow for the touches
results = {f.__name__: f() for f in (engine, damaged, songs, covers, headers, huge) if not app.only or f.__name__ in app.only}
results.update(app.together({f.__name__: f for f in (strange, moved, again, plays, buttons, tile, media, display, demo, copies, deletes, copy_troubles, seek, radio, chosen, goes_on, refused, hidden, skin, font, bad_skin, kept)}))
results.update(app.usual())
if not app.only or 'page' in app.only: results['page'] = page()     # last and here: Qt wants the first thread
app.report(results)
