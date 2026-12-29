#!/usr/bin/env -S uv run -q --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["unicorn>=2.1", "glfw>=2.7"]
# ///
# SPDX-License-Identifier: MIT
"""The kit's simulator, for all tests of this app, with one error of it mended, and more time for short runs:

  sim.py [--move SECOND DOTS] and the simulator's own arguments        --move: the unit moves the open tile, of the same size

A second thread is stopped every 4 ms to give the others a turn. When unicorn stops at a store-exclusive (STREX), the store has been made,
but the program counter still points at it, and its result may not be written yet. Going on from there makes it again: a lock that the thread has just taken looks taken by another, and all wait for ever.
This app met that about once in 60 runs, for its memory has such a lock. A real processor does each instruction once.

The kit's tests give two seconds to runs that wait for something of the first second. This app opens its skin meanwhile, and on a slow computer such as GitHub's that was too short."""
import importlib.util
import os
import struct
import sys
from pathlib import Path

SIM = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit') / 'sim/ihu-tile-sim.py'
sys.path.insert(0, str(SIM.parent))
spec = importlib.util.spec_from_file_location('tile_sim', SIM)
sim = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sim)
from unicorn import arm_const as A  # noqa: E402

REGS = [getattr(A, f'UC_ARM_REG_{r}') for r in 'R0 R1 R2 R3 R4 R5 R6 R7 R8 R9 R10 R11 R12 SP LR PC'.split()]


def store_exclusive(b, thumb):
    """-> (result register, address register, offset, value registers, bytes of each) of a STREX of any size, or None"""
    if thumb:
        a, c = struct.unpack('<2H', b)
        if a & 0xFFF0 == 0xE840: return c >> 8 & 15, a & 15, (c & 255) * 4, (c >> 12,), 4
        if a & 0xFFF0 == 0xE8C0 and c & 0xFE0 == 0xF40: return c & 15, a & 15, 0, (c >> 12,), 2 if c & 0x10 else 1
        if a & 0xFFF0 == 0xE8C0 and c & 0xF0 == 0x70: return c & 15, a & 15, 0, (c >> 12, c >> 8 & 15), 4
        return None
    w = struct.unpack('<I', b)[0]
    size = {0x01800F90: 4, 0x01A00F90: 8, 0x01C00F90: 1, 0x01E00F90: 2}.get(w & 0x0FF00FF0)
    return size and (w >> 12 & 15, w >> 16 & 15, 0, (w & 15, (w & 15) + 1) if size == 8 else (w & 15,), min(size, 4))


def mended(u):
    start = u.emu_start

    def emu_start(begin, until, timeout=0, count=0):
        start(begin, until, timeout, count)
        if not timeout: return
        at, thumb = u.reg_read(A.UC_ARM_REG_PC), u.reg_read(A.UC_ARM_REG_CPSR) >> 5 & 1
        if at == until & ~1: return
        s = store_exclusive(bytes(u.mem_read(at, 4)), thumb)
        if not s: return
        result, to, offset, values, size = s
        wanted = b''.join((u.reg_read(REGS[v]) & (1 << 8 * size) - 1).to_bytes(size, 'little') for v in values)
        if bytes(u.mem_read(u.reg_read(REGS[to]) + offset, len(wanted))) != wanted: return
        u.reg_write(REGS[result], 0)
        u.reg_write(A.UC_ARM_REG_PC, at + 4 | thumb)
    u.emu_start = emu_start
    return u


def place(self):
    x, y, w, h, free_x, free_y, state = self.__dict__['place']
    return (x, y + far, w, h, free_x, free_y + far, state) if state == 3 and self.now() > when else self.__dict__['place']


if __name__ == '__main__':
    Uc = sim.S.Uc
    sim.S.Uc = lambda *a: mended(Uc(*a))
    if sys.argv[1] == '--move':
        when, far = float(sys.argv[2]), int(sys.argv[3])
        del sys.argv[1:4]
        sim.TileSim.place = property(place, lambda self, p: self.__dict__.__setitem__('place', p))
    i = sys.argv.index('--exit-after') + 1 if '--exit-after' in sys.argv else 0
    if i and sys.argv[i] == '2' and '--uptime' in sys.argv: sys.argv[i] = '8'       # with --uptime: the kit's own tests, not those of run.py
    sim.main()
