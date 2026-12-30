/* SPDX-License-Identifier: MIT
 * The music output. The car gives it to one app at a time: it is asked for when music begins, which stops the radio, asked again each second while it
 * plays, and left alone as soon as the car gives it to another. How that is done was learnt from aaayd's Android Auto+ and from the unit's own
 * QtVictoriaIF.dll. None of it is linked: a unit without these names plays on the plain output, or says in the log why not. */
#include "app.h"

typedef struct { WORD tag, channels; DWORD rate, bytes_per_second; WORD block, bits, extra; } Format;
typedef struct Header { char *data; DWORD length, recorded, user; volatile DWORD flags; DWORD loops; struct Header *next; DWORD reserved; } Header;
enum { ANY_DEVICE = 0xFFFFFFFFu, MUSIC = 4, DONE = 1, FOREVER = 1500 };

static int (*wave_open)(HANDLE *, DWORD, const Format *, DWORD, DWORD, DWORD), (*wave_close)(HANDLE), (*wave_reset)(HANDLE);
static int (*wave_prepare)(HANDLE, Header *, unsigned), (*wave_unprepare)(HANDLE, Header *, unsigned), (*wave_write)(HANDLE, Header *, unsigned);
static short samples[SOUND_BUFFERS][SOUND_FRAMES * 2];
static Header buffer[SOUND_BUFFERS];
static HANDLE out;
static int found, at, last_number, told_taken;
static DWORD asked;

static void *owner, *media;
static int (*car_ask)(void *), (*car_stopped)(void *), (*car_release)(void *), (*car_device)(void *, int, DWORD *);
static volatile int whose = -1;                           /* written by the car's calls, on any thread */
static void nothing(void *self, int a) { (void)self; (void)a; }
static void answer(void *self, int a) { (void)self; __atomic_store_n(&whose, (a & 0xff) != 0, __ATOMIC_SEQ_CST); }      /* a C++ bool is the low byte only */
static void lost(void *self, int a) { (void)self; (void)a; __atomic_store_n(&whose, 0, __ATOMIC_SEQ_CST); }
#define N (void *)nothing
static void *const calls[20] = { N, N, N, N, (void *)answer, (void *)lost, (void *)answer, N, N, N, N, N, N, N, N, N, N, N, N, N };
static const struct { void *const *calls; } listener = { calls };

int sound_whose(void) { return owner ? __atomic_load_n(&whose, __ATOMIC_SEQ_CST) : -1; }

/* The call sends nothing: it only tells `answer` what the unit's library knows. When the driver chooses this app again at the wheel, that is the only news */
void sound_ask(void) { if (owner && GetTickCount() - asked > 1000) { asked = GetTickCount(); car_ask(owner); } }

static void mark(wchar_t *path, const wchar_t *name) { wsprintfW(path, L"%sdata\\%s", tile_base(), name); }
int may_ask(const wchar_t *name)
{
  wchar_t path[320], was[24] = { 0 };
  DWORD n = 0;
  mark(path, name);
  HANDLE f = CreateFileW(path, GENERIC_READ, 0, 0, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, 0);
  if (f != INVALID_HANDLE_VALUE) {
    if (!ReadFile(f, was, sizeof was - 2, &n, 0)) n = 0;
    CloseHandle(f);
    const wchar_t *v = tile_version();
    int i = 0;
    while (v[i] && was[i] == v[i]) i++;
    if (!v[i]) { ihu_log(L"[host] the app ended while it was %s: it does not ask any more", name); return 0; }
  }
  f = CreateFileW(path, GENERIC_WRITE, 0, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, 0);
  if (f != INVALID_HANDLE_VALUE) { WriteFile(f, tile_version(), (DWORD)ihu_wcslen(tile_version()) * 2, &n, 0); FlushFileBuffers(f); CloseHandle(f); }
  return 1;
}
void asked_well(const wchar_t *name) { wchar_t path[320]; mark(path, name); DeleteFileW(path); }

static void *name(HANDLE dll, const wchar_t *n)
{
  void *p = dll ? (void *)GetProcAddressW(dll, n) : 0;
  if (dll && !p) ihu_log(L"[sound] no %s", n);
  return p;
}
static void find(void)
{
  HANDLE d = LoadLibraryW(L"coredll.dll");
  *(void **)&wave_open = name(d, L"waveOutOpen"); *(void **)&wave_close = name(d, L"waveOutClose"); *(void **)&wave_reset = name(d, L"waveOutReset");
  *(void **)&wave_prepare = name(d, L"waveOutPrepareHeader"); *(void **)&wave_unprepare = name(d, L"waveOutUnprepareHeader"); *(void **)&wave_write = name(d, L"waveOutWrite");
  found = wave_open && wave_close && wave_reset && wave_prepare && wave_unprepare && wave_write ? 1 : 2;
  if (found == 2) return;
  if (!unit_car_calls()) { ihu_log(L"[sound] not a unit of the 3.2's kind: the car is not asked for its music output"); return; }
  if (!(d = LoadLibraryW(L"QtVictoriaIF.dll"))) { ihu_log(L"[sound] QtVictoriaIF.dll: error %u", GetLastError()); return; }
  void *(*get_owner)(void), *(*get_media)(void);
  int (*listen)(void *, const void *);
  *(void **)&get_owner = name(d, L"?GetInstance@QVICIFResourceStat@@SAPAV1@XZ");
  *(void **)&get_media = name(d, L"?GetInstance@QVICIFMedia@@SAPAV1@XZ");
  *(void **)&listen = name(d, L"?SetOnEventCallback@QVICIFResourceStat@@QAA_NPAVAbstractQVICIFResourceStatCallBack@@@Z");
  *(void **)&car_ask = name(d, L"?RequestAudioOutputEntertainment@QVICIFResourceStat@@QBA_NXZ");
  *(void **)&car_stopped = name(d, L"?ReportStoppedOutEntertainment@QVICIFResourceStat@@QBA_NXZ");
  *(void **)&car_release = name(d, L"?ReleaseAudioOutputEntertainment@QVICIFResourceStat@@QBA_NXZ");
  *(void **)&car_device = name(d, L"?GetWaveDeviceId@QVICIFMedia@@QBA_NW4QVICIF_SOUND_WAVE_DEVICE_TYPE@1@PAK@Z");
  if (!get_owner || !get_media || !listen || !car_ask || !car_stopped || !car_release || !car_device || !may_ask(L"asking-sound")) return;
  void *o = get_owner();
  media = o ? get_media() : 0;
  int heard = o && media ? listen(o, &listener) & 0xff : 0;
  ihu_log(L"[sound] the car's answers are heard: %d", heard);
  if (heard) owner = o; else asked_well(L"asking-sound");
}

int sound_open(int rate)
{
  DWORD device = ANY_DEVICE;
  int e, first = !found;
  if (out) sound_close();
  if (!found) find();
  if (found != 1) return 0;
  if (owner) {
    /* right after the view has opened the answer may still be "another's", and the right one comes later */
    int said = car_ask(owner) & 0xff;
    asked = GetTickCount();
    for (int i = 0; said && sound_whose() != 1 && i < 100; i++) Sleep(20);
    if (sound_whose() != 1) { ihu_log(L"[sound] asked the car for its music output: %d, but it is another's", said); if (first) asked_well(L"asking-sound"); return -1; }
    if (!(car_device(media, MUSIC, &device) & 0xff)) device = ANY_DEVICE;
  }
  Format f = { 1, 2, (DWORD)rate, (DWORD)rate * 4, 4, 16, 0 };
  e = wave_open(&out, device, &f, 0, 0, 0);
  if (first && owner) asked_well(L"asking-sound");
  ihu_log(L"[sound] opens on device %d at %d a second: %d (0 is good)", (int)device, rate, e);
  if (e) { out = 0; return 0; }
  for (int i = 0; i < SOUND_BUFFERS; i++) {
    memset(&buffer[i], 0, sizeof buffer[i]);
    buffer[i].data = (char *)samples[i];
    buffer[i].length = sizeof samples[i];
    if ((e = wave_prepare(out, &buffer[i], sizeof buffer[i]))) { ihu_log(L"[sound] waveOutPrepareHeader: %d", e); sound_close(); return 0; }
    buffer[i].flags |= DONE;
  }
  at = 0; told_taken = 0;
  return 1;
}

int sound_put(const short *stereo, int number)
{
  Header *h = &buffer[at];
  DWORD since = GetTickCount();
  if (!out) return 0;
  while (!(h->flags & DONE)) {
    if (!sound_whose()) return 0;
    if (GetTickCount() - since > FOREVER) { ihu_log(L"[sound] the output takes nothing any more"); return 0; }
    Sleep(4);
  }
  if (!sound_whose()) return 0;
  /* as Android Auto+ does while it plays */
  if (owner && GetTickCount() - asked > 1000) { car_ask(owner); asked = GetTickCount(); }
  memcpy(h->data, stereo, sizeof samples[0]);
  h->user = (DWORD)number;
  h->flags &= ~(DWORD)DONE;
  int e = wave_write(out, h, sizeof *h);
  if (e) { h->flags |= DONE; ihu_log(L"[sound] waveOutWrite: %d", e); return 0; }
  last_number = number;
  at = (at + 1) % SOUND_BUFFERS;
  return 1;
}

int sound_waiting(int *playing)
{
  int n = 0;
  *playing = last_number;
  if (!out) return 0;
  for (int i = 0; i < SOUND_BUFFERS; i++) {               /* from the oldest on */
    Header *h = &buffer[(at + i) % SOUND_BUFFERS];
    if (!(h->flags & DONE) && !n++) *playing = (int)h->user;
  }
  return n;
}

void sound_close(void)
{
  if (!out) return;
  wave_reset(out);
  for (int i = 0; i < SOUND_BUFFERS; i++) wave_unprepare(out, &buffer[i], sizeof buffer[i]);
  int e = wave_close(out);
  out = 0;
  ihu_log(L"[sound] closed: %d", e);
  if (owner && !sound_whose() && !told_taken) { told_taken = 1; ihu_log(L"[sound] the car is told that the music has stopped: %d", car_stopped(owner) & 0xff); }
}

void sound_idle(void)
{
  if (out) sound_close();
  if (!owner || sound_whose() != 1) return;
  __atomic_store_n(&whose, 0, __ATOMIC_SEQ_CST);
  told_taken = 1;
  ihu_log(L"[sound] the output is given back: %d", car_release(owner) & 0xff);
}
