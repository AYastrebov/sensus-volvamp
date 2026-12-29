/* SPDX-License-Identifier: MIT
 * Damaged music files against the real host/decode.c and dr_libs, on this computer with clang's checks for memory (tests/run.py, `songs`).
 *
 *   songs FROM TO FILE...     damages FROM to TO: each is a file, a kind of damage and a way to play it, always the same for its number
 *   songs whole FILE...       the files as they are: each must open and play to its end
 *   songs write FOLDER FROM TO FILE...   writes those damaged files, for the simulator
 *
 * The checks end the program at the first wrong access; the number was printed before if DAMAGE=1. Slow and greedy are reported here. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "app.h"

static struct { unsigned char *b; unsigned n; } seeds[64];
static unsigned char *file;                               /* what is on the stick, exactly as long as it is: one byte more is an error */
static unsigned size, at, reads_left, opened_files;
static size_t used, most;

void *ihu_alloc(size_t n)
{
  size_t *p = calloc(1, n + 16);
  if (!p) return 0;
  p[0] = n; used += n; if (used > most) most = used;
  return p + 2;
}
void ihu_free(void *p) { if (p) { used -= ((size_t *)p)[-2]; free((size_t *)p - 2); } }
void ihu_log(const wchar_t *f, ...) { (void)f; }
HANDLE CreateFileW(const wchar_t *name, DWORD a, DWORD s, void *sa, DWORD how, DWORD flags, HANDLE like) { (void)name; (void)a; (void)s; (void)sa; (void)how; (void)flags; (void)like; at = 0; opened_files++; return &file; }
BOOL CloseHandle(HANDLE f) { (void)f; opened_files--; return 1; }
DWORD GetLastError(void) { return 0; }
DWORD GetFileSize(HANDLE f, DWORD *high) { (void)f; (void)high; return size; }
DWORD SetFilePointer(HANDLE f, LONG to, LONG *high, DWORD from) { (void)f; (void)high; (void)from; if (to < 0) return 0xFFFFFFFFu; at = (unsigned)to; return at; }
BOOL ReadFile(HANDLE f, void *to, DWORD n, DWORD *got, void *o)
{
  (void)f; (void)o;
  *got = 0;
  if (!reads_left) return 0;                              /* the stick is gone */
  reads_left--;
  if (at >= size) return 1;
  if (n > size - at) n = size - at;
  memcpy(to, file + at, n);
  at += n; *got = n;
  return 1;
}

static uint64_t x;
static unsigned next(unsigned below) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; return (unsigned)(x >> 20) % (below ? below : 1); }
static double now(void) { struct timespec t; clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t); return t.tv_sec + t.tv_nsec / 1e9; }

/* as src/player.rs does: 2048 frames at a time; the numbers it was told must be ones that it can work with */
static int play(int jumps, unsigned *frames, unsigned *length)
{
  static const wchar_t name[] = { 'a', 0 };
  short *out = malloc(2048 * 4);                          /* its own piece of memory, so that one frame too many is seen */
  int rate = 0, channels = 0, bad = 0; unsigned ms = 0, kbps = 0;
  void *s = song_open(name, &rate, &channels, &ms, &kbps);
  *frames = 0; *length = ms;
  if (s) {
    if (rate < 8000 || rate > 96000 || channels < 1 || channels > 8) bad = 1;
    for (int k = 0; k <= jumps; k++) {
      if (k) song_seek(s, next(4) ? next(ms + 1) : next(0x7FFFFFFF));
      for (int i = 0; i < (k < jumps ? 3 : 400); i++) {
        int n = song_read(s, out, 2048);
        if (n < 0 || n > 2048) { bad = 1; break; }
        *frames += (unsigned)n;
        if (n < 2048) break;
      }
    }
    song_close(s);
  }
  free(out);
  if (used || opened_files) bad = 2;                      /* something was not given back */
  used = 0; opened_files = 0;
  return s ? bad ? -bad : 1 : bad ? -bad : 0;
}

int main(int argc, char **argv)
{
  int whole = argc > 2 && !strcmp(argv[1], "whole"), write = argc > 4 && !strcmp(argv[1], "write"), first = whole ? 2 : write ? 5 : 3, many = 0;
  for (int i = first; i < argc && many < 64; i++, many++) {
    FILE *f = fopen(argv[i], "rb");
    if (!f) { printf("no file %s\n", argv[i]); return 2; }
    fseek(f, 0, SEEK_END); seeds[many].n = (unsigned)ftell(f); rewind(f);
    seeds[many].b = malloc(seeds[many].n);
    if (fread(seeds[many].b, 1, seeds[many].n, f) != seeds[many].n) return 2;
    fclose(f);
  }
  if (!many) return 2;
  unsigned frames, ms, wrong = 0, opened = 0, sounded = 0;
  double slowest = 0; long slow = -1;
  if (whole) {
    for (int i = 0; i < many; i++) {
      file = seeds[i].b; size = seeds[i].n; reads_left = 100000; x = 1;
      int r = play(0, &frames, &ms);
      printf("%s: %s, %u frames, %u ms\n", argv[first + i], r == 1 && frames ? "plays" : "DOES NOT PLAY", frames, ms);
      wrong += r != 1 || !frames;
    }
    return wrong != 0;
  }
  if (argc <= first) return 2;
  long from = atol(argv[first - 2]), to = atol(argv[first - 1]);
  for (long n = from; n < to; n++) {
    x = (uint64_t)n * 0x9E3779B97F4A7C15u | 1;
    for (int i = 0; i < 4; i++) next(1);
    int k = (int)next((unsigned)many);
    if (getenv("DAMAGE")) { printf("damage %ld, file %s\n", n, argv[first + k]); fflush(stdout); }
    size = seeds[k].n;
    if (!next(4)) size = next(size + 1);
    file = malloc(size ? size : 1);
    memcpy(file, seeds[k].b, size);
    /* the head decides the most: half of the damage goes there */
    for (unsigned i = next(14); i && size; i--) {
      unsigned w = next(2) ? next(size < 128 ? size : 128) : next(size), v = next(6);
      if (v == 5 && w + 4 <= size) { static const unsigned odd[] = { 0, 1, 0x7FFFFFFF, 0x80000000u, 0xFFFFFFFFu, 0xFFFF, 0x10000, 0xFFFFFFF0u }; memcpy(file + w, &odd[next(8)], 4); }
      else file[w] = (unsigned char)(v == 0 ? 0 : v == 1 ? 255 : v == 2 ? file[w] ^ 1u << next(8) : next(256));
    }
    if (write) {
      char name[600];
      snprintf(name, sizeof name, "%s/%03ld%s", argv[2], n, strrchr(argv[first + k], '.'));
      FILE *f = fopen(name, "wb");
      if (!f || fwrite(file, 1, size, f) != size) return 2;
      fclose(f); free(file);
      continue;
    }
    reads_left = next(5) ? 100000 : next(6);
    double t = now();
    int r = play((int)next(4), &frames, &ms);
    t = now() - t;
    if (t > slowest) { slowest = t; slow = n; }
    if (r < 0) { printf("damage %ld: %s\n", n, r == -1 ? "numbers that cannot be" : "memory or the file is not given back"); wrong++; }
    if (t > 3) { printf("damage %ld: %.1f s\n", n, t); wrong++; }
    opened += r == 1; sounded += frames > 0;
    free(file);
  }
  if (write) return 0;
  if (most > 16 << 20) { printf("up to %zu KB of memory at once\n", most >> 10); wrong++; }
  printf("%ld damaged songs, %u opened, %u sounded, %u bad; the slowest %.2f s (damage %ld), at most %zu KB\n", to - from, opened, sounded, wrong, slowest, slow, most >> 10);
  return wrong != 0;
}
