#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The pictures of the README and the landing page, from the simulator, with the app's own skin and the song that comes with it.

  shots.py package-folder/ output-folder/        then copy the good ones to images/"""
import os
import shutil
import sys
from pathlib import Path

KIT = Path(os.environ.get('KIT') or Path(__file__).resolve().parents[1] / 'kit')
sys.path.insert(0, str(KIT / 'sim'))
import ihu_app  # noqa: E402
from ihu_app import App  # noqa: E402

ihu_app.SIM = Path(__file__).resolve().parent / 'sim.py'      # it has the driver display's calls and the media tile

app, out = App(sys.argv[1], sys.argv[2]), Path(sys.argv[2])


def song(root):
    to = app.data('shots').parent / 'app/qml'
    to.mkdir(parents=True, exist_ok=True)
    shutil.copy(app.pkg / 'qml/demo.mp3', to)


tap = lambda t, x, y: f'--signal {t},touched,0,{x},{y} --signal {t + 0.1:.1f},touched,2,{x},{y} '
log, bad, _ = app.unit('shots', '--media --state 0.3,4 ' + tap(3, 204, 388) + f'--shot 8,{out}/player.png ' + tap(9, 570, 488) + f'--shot 10.5,{out}/equaliser.png ' + tap(11, 735, 488)
                       + f'--shot 12.5,{out}/colours.png --state 13,3 --shot 16,{out}/tile.png --exit-after 17', song)
print(*bad, sep='\n')
sys.exit(bool(bad))
