#!/usr/bin/env -S uv run -q --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["unicorn>=2.1", "glfw>=2.7"]
# ///
# SPDX-License-Identifier: MIT
"""The kit's simulator for all tests of this app, with a slower clock on a slow computer:

  sim.py [--move SECOND DOTS] and the simulator's own arguments        --move: the unit moves the open tile, of the same size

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


def place(self):
    x, y, w, h, free_x, free_y, state = self.__dict__['place']
    return (x, y + far, w, h, free_x, free_y + far, state) if state == 3 and self.now() > when else self.__dict__['place']


if __name__ == '__main__':
    if sys.argv[1] == '--move':
        when, far = float(sys.argv[2]), int(sys.argv[3])
        del sys.argv[1:4]
        sim.TileSim.place = property(place, lambda self, p: self.__dict__.__setitem__('place', p))
    if len(os.sched_getaffinity(0)) <= 4: sim.TileSim.now = lambda self, now=sim.TileSim.now: now(self) / 3
    sim.main()
