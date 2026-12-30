/* SPDX-License-Identifier: MIT
 * Between the parts of the program: sound.c, dim.c and screen.c here, src/lib.rs and src/player.rs in Rust */
#pragma once
#include <ihu/ihu.h>
#include "tile.h"
#include "log.h"

/* sound.c. The player's thread only, but for sound_whose */
enum { SOUND_FRAMES = 2048, SOUND_BUFFERS = 16 };
int sound_open(int rate);                                 /* 1 good, 0 not possible, -1 the car has given it to another */
int sound_put(const short *stereo, int number);           /* SOUND_FRAMES of them; waits for room. 1 taken, 0 it cannot go on */
int sound_waiting(int *playing);                          /* buffers that are not played yet, and the number given to the one that plays */
void sound_close(void);
void sound_idle(void);                                    /* nothing is to play: the car gets its output back */
void sound_ask(void);                                     /* while it is another's, each second: the car may give it back without a word */
int sound_whose(void);                                    /* 1 ours, 0 another's, -1 nobody was asked */

/* A call that ends the app must not end it at every start: data\\<name> is there while the first one is under way, with this version in it */
int may_ask(const wchar_t *name);
const unsigned char *font_open(unsigned *size);           /* the unit's font, or 0 */
void font_good(void);                                     /* it was used, and the app still runs */
void asked_well(const wchar_t *name);

/* dim.c. UTF-8; picture: the path of a BMP, or "". 1 taken, 0 refused, -1 not on this unit */
int dim_say(const char *const *line, const char *picture);

/* screen.c, Qt's thread */
int screen_load(void);
void screen_view(int n, const void *picture, int w, int h, const int *part, const int *place);     /* picture 0: no such view */
void screen_place(int n, const int *place);               /* the same picture somewhere else */
void skin_views(void);                                    /* in Rust: calls screen_view for each if there is something new */
