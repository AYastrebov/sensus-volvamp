# VolvAmp

A tile app for Volvo Sensus head units (IHU): Windows CE 7 on ARM, Qt 5.1.0, 768x1024 portrait. PackageID `0x000000BE`: never change it.
**Read `kit/AGENTS.md` first**: the kit (`kit/`, a pinned submodule of sensus-kit) has the view program, the build, the simulator, and the rules that keep a unit working. They hold here.

## Layout

- `qml/main.qml`: the page. `import QtQuick 2.0` and ES5 only. `Button.qml` comes from `kit/qml`; a file of the same name here would replace it.
- `src/`: the Rust side, `no_std`, on the kit's crate `sensus` (`kit/rust`, with its memory `pool` for the many small pieces of a skin). `lib.rs` joins all of it: the app's moments, the list, the files, what is kept in `data\`. `player.rs` plays on a thread of its own, through the crate's `sound::Output`, which also tells the driver display; `tone.rs` equaliser, volume, bars; `tags.rs` (names and covers in a song's file), `cover.rs` (a cover as the driver display takes it: BMP, 100 x 100; a larger one came out empty in the emulated unit), `disk.rs` (the crate's files, with paths as texts), `copies.rs` (songs from a stick to `data\music` and deleting them there: the only place that is written or deleted for the user; a song is written as `data\copying` and gets its name when it is whole).
- The skin engine, also in `src/` and free of the unit: `wal.rs` (zip), `png.rs`, `xml.rs`, `skin.rs` (pictures, fonts, colour themes), `gui.rs` (objects, layout, drawing, touch), `maki.rs` and `script.rs` (compiled scripts), `names.rs` (argument counts, generated). Every byte of a skin or a song comes from a stranger: no index, sum or loop without a limit, and a sum may go past 32 bits.
- Music files, free of the unit too: `source.rs` (reading ahead, bits), `song.rs` (what a file is, MP3 by the crate nanomp3-core, going to a place), `flac.rs`, `wav.rs`. No `unsafe` there; places in a file are `u64`.
- `host/`: C, only what is calls of the system. `screen.c` puts the windows on the screen with OpenGL, `font.c` opens the unit's own font; the car's sound and the driver display are the kit's (`kit/host/car/`); `page.def` names the page's signals.
- `base/` and `tools/make-base.py`: VolvAmp's own skin, which is also what other skins fall back on. `make` packs it into the program. It looks like the unit's own screens (colours measured in `lab/emu`): fine lines, `va.plate` for buttons with a name, a lit bar at the left for what is on. `make-base.py` lists its pictures itself. Its lists are drawn by `paint_own_list` in `gui.rs`, those of other skins by `paint_songs`.
- `tests/pc`: the engine on the PC. Build it from another folder (`cd / && cargo build --release --manifest-path ...`), for `.cargo/config.toml` here is the unit's. Its `src/main.rs` has the steps: `pc BASE.wal SKIN.wal OUT play wait:1000 tap:eq shot:name same`.
- `pc songs whole|fuzz|write|raw`: music files on the PC (`tests/pc/src/songs.rs`). `tests/songs.txt` has the sum of the sound of each file in `tests/damage` and `tests/music`: it changes only when a decoder is meant to sound different. The PC counts in 64 bits and the unit in 32: the test `strange` plays damaged songs in the unit's own program.
- `app.conf`: name, ID and version, for the manifest and the program.
- `tests/run.py`: the program in the simulator and the page in the PC's Qt, with `kit/sim/ihu_app.py`. All runs go through `tests/sim.py`, which slows the simulated unit's clock on four cores or fewer.
- `tests/shots.py` (`make shots`): the pictures for `images/`, only ever with the app's own skin.
- `site/page.json`: the texts and pictures of the landing page, which `kit/tools/ihu-site.py` makes with `app.conf` and GitHub serves on each push to `main` (`.github/workflows/pages.yml`). `make site` makes it in `build/site`. Keep it true to the README: what it does, and what has run in a car.
- `kit/`: never edit it here. Change the kit in its own repository, then move the pin: `git -C kit fetch && git -C kit checkout <commit> && git add kit`.

## Rules of this app

- **No skin of anybody else in this repository**, nor a picture of one, nor art of Nullsoft: their licences do not allow it. Try real skins from outside.
- Winamp's `demo.mp3` is not free either. Ours is `qml/demo.mp3` (CC0, `THIRD-PARTY.md`); it is in `qml/` because the kit packs that folder.
- **MIT**: nothing from sensus-nes, which is GPL-2.0.
- Pictures have a density (`Image.k`): places are in the units of the skin, drawing is in dots, letters are made at the size of the screen.
- The open tile shows the window `va.tile` of `base/player.xml`, whatever the skin is.
- **The unit's font is read on the unit and never copied into the repository**, nor a picture made with it. Text of the own skin has `font="va.sans"`; without the unit's file that is Liberation Sans. On the PC, `VA_SANS=file.ttf` gives it to `tests/pc`.
- Draw little. `soil(node)` for what looks different, `changed = true` only when much does; the step `same` compares both ways.
- A skin that ends the app twice while it is new is dropped (`data\trying-skin`): keep that.
- The log has numbers only, never the name of a song, a file or a skin.
- **A media app** (`Category = 1`): the unit closes it when the driver chooses the radio, and starts it again when they choose it. So `data\` keeps whether it played (`playing`), and the next start goes on there. That is written as 0 before the music begins and as 1 only after five seconds of it: a song that ends the app must not begin again by itself.
- Any call into the unit's libraries for the car's sound or the driver display is guarded by `may_ask` and `asked_well` (`kit/host/car.h`; `sensus::ask` in Rust): one that ended the app is not made again.

## Build and test

```sh
git submodule update --init      # once per clone
make test                        # every line must say PASS; ONLY="page kept" for some; pictures in build/test
make test KIT=../sensus-kit      # against a kit that is being changed
make run                         # by hand in the simulator
```

A pass says nothing about a car: say "simulator only" of a version until somebody reports a run in a car, with the IHU version.

## Release

`kit/skills/sensus-kit/scripts/release.py` has the steps and checks them: version in `app.conf`, `CHANGELOG.md`, tests, a tag `v<VersionName>`, the package. Ask the maintainer before a tag is pushed or a package goes to the store.
