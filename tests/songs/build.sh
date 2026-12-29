#!/bin/sh
# SPDX-License-Identifier: MIT
# songs/build.sh TO: host/decode.c as it is, for this computer, with checks of every access. The unit's program has no SIMD, so neither has this
set -e
cd "$(dirname "$0")/../.."
F="-g -O1 -fno-omit-frame-pointer -fshort-wchar -fsanitize=address,bounds,alignment,integer-divide-by-zero,null,shift-exponent -fno-sanitize-recover=all"
N="-Dmalloc=song_malloc -Drealloc=song_realloc -Dfree=song_free"
clang $F $N -DDR_MP3_NO_SIMD -Itests/songs -Ilibc -I"${KIT:-kit}/host" -c host/decode.c -o "$1.decode.o"
clang $F -Wall -Itests/songs -Ihost -I"${KIT:-kit}/host" -c tests/songs/songs.c -o "$1.songs.o"
clang $F "$1.decode.o" "$1.songs.o" -o "$1"
