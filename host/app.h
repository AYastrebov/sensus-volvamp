/* SPDX-License-Identifier: MIT
 * Between the parts of the program: sound.c, decode.c and screen.c here, src/lib.rs and src/player.rs in Rust */
#pragma once
#include <ihu/ihu.h>
#include "tile.h"
#include "log.h"

/* decode.c: a file of music, 16 bits stereo. The player's thread only */
void *song_open(const wchar_t *path, int *rate, int *channels, unsigned *ms, unsigned *kbps);
int song_read(void *song, short *stereo, int frames);     /* 0 at the end */
int song_seek(void *song, unsigned ms);
void song_close(void *song);

/* sound.c. The player's thread only, but for sound_whose */
enum { SOUND_FRAMES = 2048, SOUND_BUFFERS = 16 };
int sound_open(int rate);                                 /* 1 good, 0 not possible, -1 the car has given it to another */
int sound_put(const short *stereo, int number);           /* SOUND_FRAMES of them; waits for room. 1 taken, 0 it cannot go on */
int sound_waiting(int *playing);                          /* buffers that are not played yet, and the number given to the one that plays */
void sound_close(void);
void sound_idle(void);                                    /* nothing is to play: the car gets its output back */
int sound_whose(void);                                    /* 1 ours, 0 another's, -1 nobody was asked */

/* screen.c, Qt's thread */
int screen_load(void);
void screen_view(int n, const void *picture, int w, int h, const int *part, const int *place, int fresh);     /* picture 0: no such view */
