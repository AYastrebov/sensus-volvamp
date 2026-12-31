# VolvAmp

A music player that wears Winamp3 skins, for Volvo Sensus head units (IHU, Windows Embedded Compact 7 with Qt 5.1). **No car has run it yet:** it was tried on a PC only, in a simulator and in an emulation of the head unit.

**[A short tour is on its page](https://ayastrebov.github.io/sensus-volvamp/).**

> [!CAUTION]
> Unofficial software can permanently damage a head unit. You use this at your own risk, and only while parked.

| Player | Equaliser | Colours | Open tile |
|---|---|---|---|
| ![The player with its list, in the style of the unit's own screens](images/volvamp-player.png) | ![Ten bands and a preamp](images/volvamp-equaliser.png) | ![Four colour themes](images/volvamp-colours.png) | ![Four large buttons](images/volvamp-tile.png) |

The pictures show the app's own skin: the open tile in the PC simulator, the others in the unit's own system in an emulator, with its lettering.

- Plays MP3, FLAC and WAV files from a USB stick or from the unit's own disk, one after the other, also while another app is on the screen. Shuffle, repeat, a ten-band equaliser.
- Copies songs and whole folders from a stick to the unit, so that you need the stick no more.
- Opens Winamp3 and Winamp 5 "modern" skins (`.wal`) as they are: layout, colour themes and scripts. The skin's player is as wide as the screen, its playlist or equaliser is below.
- Its own skin looks like the unit's own screens and uses the unit's own lettering.
- On the home screen it takes the media tile, where the radio is. The open tile has four large buttons, whatever the skin is.
- The driver display shows the artist, album, title and cover of the song, and VolvAmp is in its media menu.
- When the radio or the phone takes the sound, the song waits and goes on by itself afterwards. If the unit closed the app for the radio, it goes on when you choose VolvAmp again.
- It does not go online. It cannot tell whether the car drives: **do not use it while driving.**

A short demo song is in the list at the first start: "Megasong" by Emma M. Andersson. It leaves the list when you add your own music, and stays under **Files**.

## Music on the unit

Open **Files** and the stick. **Copy** beside a song or a folder copies it to the unit, **Copy all** what is in the open folder and up to six folders deep in it. The music plays on meanwhile; **Stop** ends the copying, and what was whole by then stays.
The copies are under **Files**, **Music on the unit**, in the folders they had on the stick. **Add all** there puts them on the list: songs that you had added from the stick go on needing it.

- A song whose name and size are on the unit already is not copied again: it says "On unit". Another song of the same name gets a number.
- 200 MB of the unit's disk always stay free. If there is no more room, the copying ends and says so.
- **Delete** beside a song or a folder on the unit needs a second tap, "Sure?". Nothing on a stick is ever deleted.
- An update of the app keeps the music; removing the app may delete it.

**Skins are not included.** Those of Winamp belong to their owners. Put a `.wal` on the stick, open **Files**, and tap it; the app keeps a copy. "VolvAmp's own skin", beside the sticks, goes back.

## What does not work, or not well

- Four skins were tried: Winamp3's default, MMD3, CornerAmp Redux and Winamp Modern 5.66. Others may look wrong: some of a skin's script functions do nothing here. Video, media library, browser and menus are not there.
- Classic skins (`.wsz`, Winamp 2) do not open.
- The small buttons of some skins are hard to hit with a finger.
- There is a short gap between two songs. AAC, Ogg, WMA and 32-bit FLAC files are not played.
- An MP3 with a changing bit rate and no index is placed only roughly when you touch the place bar. The length of one that was joined from several is a guess.

## Install

With [Homebrew](https://github.com/aaayd/SPAppstore) on the unit: **Repositories**, **Add repository**, type `AYastrebov/sensus-apps`, **Add**. Then **Branch**, `beta`, and **Apps**, **VolvAmp**, **Install**, while parked. It is listed for the IHU 3.2.
The package of each version is also on the [releases](../../releases) page, as the zip that Homebrew takes. [What changed in each version](CHANGELOG.md).
Read [what to know first](https://github.com/AYastrebov/sensus-apps#readme), above all with an IHU 3.0 or 3.1.

## If you try it in a car

Please [say how it went](../../issues), with your IHU version. While parked: press play in the open tile and listen to the demo song, then the full screen, a song from a stick, a copy of it on the unit without the stick, and a skin. Look whether the driver display shows the song. Then choose the radio while a song plays, and VolvAmp again.
The log is in `\HDD3\homebrew\logs\VolvAmp`, and with a USB stick plugged in while the app is open also on the stick, as `VolvAmp.log`. It has numbers only, never the name of a song, a file or a skin.

## Building

On Linux, with clang, lld, llvm, make, Python 3, uv and rustup; ImageMagick for the icons. The view program, the build and the simulator are [sensus-kit](https://github.com/AYastrebov/sensus-kit), pinned in `kit/`:

```sh
git clone --recursive https://github.com/AYastrebov/sensus-volvamp
make            # build/pkg, the package
make test       # builds, then runs it in the simulator: every line must say PASS
make run        # by hand in the simulator
make dist       # dist/, the package as a zip
```

## Licences

This app: MIT, [LICENSE](LICENSE). Other people's parts, with the demo song: [THIRD-PARTY.md](THIRD-PARTY.md). Winamp is a trademark of its owner; this project has nothing to do with them.
