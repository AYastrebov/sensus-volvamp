# VolvAmp for the Sensus

A music player that wears Winamp3 skins. For the Volvo Sensus head unit (IHU, Windows Embedded Compact 7 with Qt 5.1).

**0.1.0-beta, simulator and emulator only.** Nobody has tried it in a car yet.

> [!CAUTION]
> Unofficial software can damage the head unit; you use this at your own risk. Do not use it while driving.

## What it does

- Plays MP3, FLAC and WAV files from a USB stick, one after the other, also while another app is on the screen. Shuffle, repeat, a ten-band equaliser.
- Opens Winamp3 and Winamp 5 "modern" skins (`.wal`) as they are: layout, colour themes and scripts. The skin's player is as wide as the screen, its playlist or equaliser is below.
- Has a skin of its own, for a start and for what another skin lacks.

**Skins are not included.** Those of Winamp belong to their owners. Put a `.wal` on the stick, open **Files**, and tap it; the app keeps a copy. "VolvAmp's own skin" in the list of the sticks goes back.

## What does not work, or not well

- Four skins were tried: Winamp3's default, MMD3, CornerAmp Redux and Winamp Modern 5.66. Others may look wrong: some of a skin's script functions do nothing here. Video, media library, browser and menus are not there.
- Classic skins (`.wsz`, Winamp 2) do not open.
- The small buttons of some skins are hard to hit with a finger.
- An MP3 with a changing bit rate and no index is placed only roughly when you touch the place bar.
- There is a short gap between two songs. AAC, Ogg and WMA files are not played.

## Building

Linux with clang, lld, llvm, make, uv and rustup; ImageMagick for the icons.

    git clone --recursive https://github.com/AYastrebov/sensus-volvamp
    make test          builds, then runs it in the simulator: every line must say PASS
    make run           by hand in the simulator
    make dist          dist/: the package as a zip

The build, the view program and the simulator are [sensus-kit](https://github.com/AYastrebov/sensus-kit), pinned in `kit/`.

## Licences

This app: MIT, `LICENSE`. Other people's parts: `THIRD-PARTY.md`. Winamp is a trademark of its owner; this project has nothing to do with them.
