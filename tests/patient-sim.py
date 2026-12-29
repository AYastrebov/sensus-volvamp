#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The kit's simulator with more time for the runs of 2 seconds. The kit's test `logs` gives those as long as the copy on the stick takes, which comes after one second.
This app opens its skin meanwhile, and on a slow computer such as GitHub's the copy then came too late. What is checked stays the same."""
import os
import sys
from pathlib import Path

SIM = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit') / 'sim/ihu-tile-sim.py'
args = sys.argv[1:]
i = args.index('--exit-after') + 1
if args[i] == '2': args[i] = '8'
os.execv(SIM, [str(SIM), *args])
