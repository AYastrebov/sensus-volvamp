/* SPDX-License-Identifier: MIT
 * Between the parts of the program: font.c and screen.c here, src/lib.rs in Rust */
#pragma once
#include <ihu/ihu.h>
#include "car.h"

/* font.c. The unit's font, or 0 */
const unsigned char *font_open(unsigned *size);
void font_good(void);                                     /* it was used, and the app still runs */

/* screen.c, Qt's thread */
int screen_load(void);
void screen_view(int n, const void *picture, int w, int h, const int *part, const int *place);     /* picture 0: no such view */
void screen_place(int n, const int *place);               /* the same picture somewhere else */
void skin_views(void);                                    /* in Rust: calls screen_view for each if there is something new */
