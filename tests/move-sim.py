#!/usr/bin/env -S uv run -q --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["unicorn>=2.1", "glfw>=2.7"]
# ///
# SPDX-License-Identifier: MIT
"""The kit's simulator with a unit that moves the open tile without another size: move-sim.py SECOND DOTS and then the simulator's own arguments"""
import importlib.util
import os
import sys
from pathlib import Path

SIM = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit') / 'sim/ihu-tile-sim.py'
sys.path.insert(0, str(SIM.parent))
spec = importlib.util.spec_from_file_location('tile_sim', SIM)
sim = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sim)
when, far = float(sys.argv.pop(1)), int(sys.argv.pop(1))


def place(self):
    x, y, w, h, free_x, free_y, state = self.__dict__['place']
    return (x, y + far, w, h, free_x, free_y + far, state) if state == 3 and self.now() > when else self.__dict__['place']


sim.TileSim.place = property(place, lambda self, p: self.__dict__.__setitem__('place', p))
sim.main()
