#!/usr/bin/env -S uv run -q --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["unicorn>=2.1", "glfw>=2.7"]
# ///
# SPDX-License-Identifier: MIT
"""The kit's simulator for all tests of this app, with a slower clock on a slow computer, and with a driver display:

  sim.py [--media] [--silent] [--move SECOND DOTS] and the simulator's own arguments        --move: the unit moves the open tile, of the same size
                                                                             --media: the open tile is the media tile, as high as lab/emu shows it
                                                                             --silent: the car takes the sound after 2 s, and gives it back after 4 without saying so

On a computer with four cores or fewer, such as GitHub's, a second of the unit takes three: opening a skin took up to 5.5 s there, and the touches of the tests came too early.
All times in the tests stay as they are written. A pass never said how fast a unit is."""
import importlib.util
import os
import sys
from pathlib import Path

SIM = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit') / 'sim/ihu-tile-sim.py'
sys.path.insert(0, str(SIM.parent))
spec = importlib.util.spec_from_file_location('tile_sim', SIM)
sim = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sim)


def dim_text(self, p):
    """a QVICIF_Common_String: its place and its length, with the 0 at the end"""
    at, n = self.r32(p), self.r32(p + 4)
    b = bytes(self.rd(at, n)) if n else b'\0'
    if b[-1:] != b'\0' or b'\0' in b[:-1]: self.problem(f'a text for the driver display without its end: {b!r}')
    return b[:-1].decode()


def now_playing(self, this, *args):
    """the driver display takes it only from the app that has the sound; the picture as the unit's DIMManager wants it"""
    if this != 0x7007: self.problem('the driver display: called without its object')
    *lines, picture = (dim_text(self, p) for p in args[:5])
    size = ''
    if picture:
        b = self.root.joinpath(*(n for n in picture.split('\\') if n)).read_bytes()
        size = f' {len(b)} {b[:2].decode()}'
        if not 8 <= len(b) <= 153599: self.problem(f'the picture for the driver display has {len(b)} bytes')
    if not self.music_asked: self.problem('the driver display: said without the sound')
    print('sim: the driver display shows', ' | '.join(lines) + size, flush=True)
    return 1


sim.TileSim.CreateFileMappingW = lambda self, h, *_: self.handle(open(self.handles[h].name, 'rb'))


def map_file(self, h, *_):
    b = self.handles[h].read()
    p = self.alloc(len(b))
    self.wr(p, b)
    return p


sim.TileSim.MapViewOfFile = map_file
# the tests' windows are on the desktop: a letter typed while one has the focus hid the app (H) or closed the full screen (T), and a test failed
sim.TileSim.on_key = sim.TileSim.on_button = lambda self, *_: None
sim.TileSim.q_GetInstance_QVICIFBuiltInDIM = lambda self, *_: 0x7007
sim.TileSim.q_Initialize_QVICIFBuiltInDIM = lambda self, *_: 0
sim.TileSim.q_RequestSetNowPlayingInfo_QVICIFBuiltInDIM = now_playing


def ask(self, *_):
    """as the unit's QtVictoriaIF.dll: a question at any time, answered with what is known"""
    now = self.now()
    if not hasattr(self, 'since'): self.since = now; self.news.append((now + 2, 'sound', 6, 0)); print('sim: the music output is asked for')
    self.music_asked = True
    self.soon('sound', 4, int(not 2 <= now - self.since < 4))
    return 1


def place(self):
    x, y, w, h, free_x, free_y, state = self.__dict__['place']
    return (x, y + far, w, h, free_x, free_y + far, state) if state == 3 and self.now() > when else self.__dict__['place']


if __name__ == '__main__':
    if '--media' in sys.argv:
        sys.argv.remove('--media')
        sim.PLACES[3] = (8, 160, 748, 655, 8, 339, 3)
    if '--silent' in sys.argv:
        sys.argv.remove('--silent')
        sim.TileSim.q_RequestAudioOutputEntertainment_QVICIFResourceStat = ask
    if sys.argv[1] == '--move':
        when, far = float(sys.argv[2]), int(sys.argv[3])
        del sys.argv[1:4]
        sim.TileSim.place = property(place, lambda self, p: self.__dict__.__setitem__('place', p))
    if len(os.sched_getaffinity(0)) <= 4: sim.TileSim.now = lambda self, now=sim.TileSim.now: now(self) / 3
    sim.main()
