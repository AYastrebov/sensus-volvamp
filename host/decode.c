/* SPDX-License-Identifier: MIT
 * MP3, FLAC and WAV files by dr_libs (third_party/dr_libs), all to 16 bits stereo. What a file is, its first bytes say, not its name. */
#include "app.h"
#include <stdlib.h>
#include <string.h>
void *malloc(size_t n)
{
  if (n > 0x4000000) return 0;
  size_t *p = ihu_alloc(n + 2 * sizeof *p);
  if (!p) return 0;
  p[0] = n;
  return p + 2;
}
void free(void *p) { if (p) ihu_free((size_t *)p - 2); }
void *realloc(void *p, size_t n)
{
  void *q = malloc(n);
  if (q && p) { size_t had = ((size_t *)p)[-2]; memcpy(q, p, had < n ? had : n); free(p); }
  return q;
}
#define DR_MP3_IMPLEMENTATION
#define DR_MP3_NO_STDIO
#define DR_FLAC_IMPLEMENTATION
#define DR_FLAC_NO_STDIO
#define DR_FLAC_NO_SIMD
#define DR_FLAC_NO_CRC
#define DR_FLAC_NO_OGG
#define DR_WAV_IMPLEMENTATION
#define DR_WAV_NO_STDIO
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Weverything"
#include "../third_party/dr_libs/dr_mp3.h"
#include "../third_party/dr_libs/dr_flac.h"
#include "../third_party/dr_libs/dr_wav.h"
#pragma clang diagnostic pop

enum { MP3 = 1, FLAC, WAV, READ_AHEAD = 65536 };
typedef struct {
  HANDLE file; unsigned size, base, at, from, have;       /* base: where the file begins for the decoder; at: its place from there */
  int kind, channels, rate; unsigned ms, audio;
  union { drmp3 mp3; drwav wav; drflac *flac; } d;
  short wide[1024 * 8];
  BYTE ahead[READ_AHEAD];
} Song;

/* a stick is slow at small pieces: 64 KB at a time */
static size_t get(void *user, void *to, size_t n)
{
  Song *s = user;
  size_t done = 0;
  while (done < n) {
    unsigned place = s->base + s->at;
    if (place >= s->size) break;
    if (place < s->from || place >= s->from + s->have) {
      DWORD got = 0;
      if (SetFilePointer(s->file, (LONG)place, 0, 0) == 0xFFFFFFFFu || !ReadFile(s->file, s->ahead, READ_AHEAD, &got, 0) || !got) break;
      s->from = place; s->have = got;
    }
    unsigned part = s->from + s->have - place;
    if (part > n - done) part = (unsigned)(n - done);
    memcpy((BYTE *)to + done, s->ahead + (place - s->from), part);
    done += part; s->at += part;
  }
  return done;
}
/* the origins of the three are the same: 0 start, 1 here, 2 end */
static unsigned go(void *user, int by, int origin)
{
  Song *s = user;
  long long all = s->size - s->base, to = (origin == 0 ? 0 : origin == 1 ? (long long)s->at : all) + by;
  if (to < 0 || to > all) return 0;
  s->at = (unsigned)to;
  return 1;
}
static unsigned mp3_go(void *u, int by, drmp3_seek_origin o) { return go(u, by, (int)o); }
static unsigned flac_go(void *u, int by, drflac_seek_origin o) { return go(u, by, (int)o); }
static unsigned wav_go(void *u, int by, drwav_seek_origin o) { return go(u, by, (int)o); }
static unsigned tell(void *u, long long *at) { *at = ((Song *)u)->at; return 1; }

static unsigned time_of(unsigned long long frames, int rate) { frames = frames * 1000 / (unsigned)rate; return frames > 0x7FFFFFFF ? 0x7FFFFFFF : (unsigned)frames; }

void *song_open(const wchar_t *path, int *rate, int *channels, unsigned *ms, unsigned *kbps)
{
  Song *s = malloc(sizeof *s);
  BYTE head[12] = { 0 };
  if (!s) return 0;
  s->file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, 0);
  if (s->file == INVALID_HANDLE_VALUE) { ihu_log(L"[song] cannot be opened: error %u", GetLastError()); free(s); return 0; }
  s->size = GetFileSize(s->file, 0);
  if (s->size > 0x7FFFFFFF) s->size = 0x7FFFFFFF;
  get(s, head, 12); s->at = 0;
  if (!memcmp(head, "RIFF", 4) && !memcmp(head + 8, "WAVE", 4)) {
    if (drwav_init(&s->d.wav, get, wav_go, tell, s, 0)) { s->kind = WAV; s->rate = (int)s->d.wav.sampleRate; s->channels = s->d.wav.channels; s->ms = s->rate ? time_of(s->d.wav.totalPCMFrameCount, s->rate) : 0; }
  } else {
    /* a FLAC may have the tag of an MP3 in front */
    unsigned skip = !memcmp(head, "ID3", 3) ? 10 + ((head[6] & 127u) << 21 | (head[7] & 127u) << 14 | (head[8] & 127u) << 7 | (head[9] & 127u)) : 0;
    BYTE mark[4] = { 0 };
    s->at = skip; get(s, mark, 4); s->at = 0;
    if (!memcmp(mark, "fLaC", 4)) {
      s->base = skip;
      if ((s->d.flac = drflac_open(get, flac_go, tell, s, 0))) { s->kind = FLAC; s->rate = (int)s->d.flac->sampleRate; s->channels = s->d.flac->channels; s->ms = s->rate ? time_of(s->d.flac->totalPCMFrameCount, s->rate) : 0; }
    } else if (drmp3_init(&s->d.mp3, get, mp3_go, tell, 0, s, 0)) {
      drmp3 *m = &s->d.mp3;
      s->kind = MP3; s->rate = (int)m->sampleRate; s->channels = (int)m->channels; s->audio = skip;
      if (m->totalPCMFrameCount != DRMP3_UINT64_MAX) s->ms = time_of(m->totalPCMFrameCount, s->rate);
      else {
        /* no count in the file: from the rate of its first frame. To count them all would mean to read it all */
        short sink[2 * 32];
        drmp3_read_pcm_frames_s16(m, 1, sink);
        unsigned kilo = (unsigned)m->decoder.header[2] >> 4 ? drmp3_hdr_bitrate_kbps(m->decoder.header) : 128;
        s->ms = (unsigned)((unsigned long long)(s->size - skip) * 8 / (kilo ? kilo : 128));
        drmp3_uninit(m); s->at = 0;
        if (!drmp3_init(m, get, mp3_go, tell, 0, s, 0)) s->kind = 0;
      }
    }
  }
  if (s->kind && (s->rate < 8000 || s->rate > 96000 || s->channels < 1 || s->channels > 8)) { ihu_log(L"[song] %d a second and %d channels cannot be played", s->rate, s->channels); song_close(s); return 0; }
  if (!s->kind) { ihu_log(L"[song] neither MP3, FLAC nor WAV, or damaged"); song_close(s); return 0; }
  *rate = s->rate; *channels = s->channels; *ms = s->ms;
  *kbps = s->ms ? (unsigned)((unsigned long long)s->size * 8 / s->ms) : 0;
  return s;
}

int song_read(void *song, short *out, int frames)
{
  Song *s = song;
  int done = 0;
  while (done < frames) {
    int n = frames - done, got;
    if (n > 1024) n = 1024;
    if (s->kind == MP3) got = (int)drmp3_read_pcm_frames_s16(&s->d.mp3, (drmp3_uint64)n, s->wide);
    else if (s->kind == FLAC) got = (int)drflac_read_pcm_frames_s16(s->d.flac, (drflac_uint64)n, s->wide);
    else got = (int)drwav_read_pcm_frames_s16(&s->d.wav, (drwav_uint64)n, s->wide);
    if (got <= 0) break;
    /* of more channels than two, the front ones */
    for (int i = 0, c = s->channels, r = c > 1; i < got; i++) { out[(done + i) * 2] = s->wide[i * c]; out[(done + i) * 2 + 1] = s->wide[i * c + r]; }
    done += got;
  }
  return done;
}

int song_seek(void *song, unsigned ms)
{
  Song *s = song;
  unsigned long long frame = (unsigned long long)ms * (unsigned)s->rate / 1000;
  if (s->kind == FLAC) return (int)drflac_seek_to_pcm_frame(s->d.flac, frame);
  if (s->kind == WAV) return (int)drwav_seek_to_pcm_frame(&s->d.wav, frame);
  /* an MP3 has no list of places: by its share of the bytes, and from there as if the file began so */
  drmp3_uninit(&s->d.mp3);
  s->base = ms && s->ms ? s->audio + (unsigned)((unsigned long long)(s->size - s->audio) * (ms < s->ms ? ms : s->ms) / s->ms) : 0;
  s->at = 0;
  if (drmp3_init(&s->d.mp3, get, mp3_go, tell, 0, s, 0)) {
    if ((int)s->d.mp3.sampleRate == s->rate && (int)s->d.mp3.channels == s->channels) return 1;
    drmp3_uninit(&s->d.mp3);
  }
  s->base = s->at = 0;
  if (!drmp3_init(&s->d.mp3, get, mp3_go, tell, 0, s, 0)) { memset(&s->d, 0, sizeof s->d); s->kind = WAV; }      /* reads nothing more: the song is over */
  return 0;
}

void song_close(void *song)
{
  Song *s = song;
  if (!s) return;
  if (s->kind == MP3) drmp3_uninit(&s->d.mp3);
  if (s->kind == FLAC) drflac_close(s->d.flac);
  if (s->kind == WAV) drwav_uninit(&s->d.wav);
  CloseHandle(s->file);
  free(s);
}
