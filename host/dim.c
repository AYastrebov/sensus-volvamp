/* SPDX-License-Identifier: MIT
 * The driver display: four lines and a picture beside the speed, while this app has the car's music output. QVICIFBuiltInDIM of the unit's
 * QtVictoriaIF.dll takes them; that it does so in a car, and in which form, was learnt from aaayd's Android Auto+. The player's thread only. */
#include "app.h"

typedef struct { const char *p; unsigned n; } Text;
/* the 0 at the end counts: the unit copies just so many bytes and then reads on to a 0 */
static Text text(const char *s) { Text t = { s, 0 }; while (s[t.n]) t.n++; if (t.n) t.n++; return t; }

int dim_say(const char *const *line, const char *picture)
{
  static void *dim;
  static int (*tell)(const void *, const Text *, const Text *, const Text *, const Text *, const Text *);
  static int found, before = -1;
  Text t[5];
  int first = !found, ok;
  if (first) {
    HANDLE d = unit_car_calls() ? LoadLibraryW(L"QtVictoriaIF.dll") : 0;
    void *(*instance)(void);
    void (*begin)(void *);
    found = 2;
    if (!d) { ihu_log(L"[dim] the driver display is left alone on this unit"); return -1; }
    *(void **)&instance = (void *)GetProcAddressW(d, L"?GetInstance@QVICIFBuiltInDIM@@SAPAV1@XZ");
    *(void **)&begin = (void *)GetProcAddressW(d, L"?Initialize@QVICIFBuiltInDIM@@QAAXXZ");
    *(void **)&tell = (void *)GetProcAddressW(d, L"?RequestSetNowPlayingInfo@QVICIFBuiltInDIM@@QBA_NUQVICIF_Common_String@@0000@Z");
    if (!instance || !begin || !tell) { ihu_log(L"[dim] this unit lacks the calls for the driver display"); return -1; }
    if (!may_ask(L"asking-dim")) return -1;
    dim = instance();
    if (dim) begin(dim);
    found = dim ? 1 : 2;
  }
  if (found != 1) return -1;
  for (int i = 0; i < 4; i++) t[i] = text(line[i]);
  t[4] = text(picture);
  ok = tell(dim, &t[0], &t[1], &t[2], &t[3], &t[4]) & 0xff;
  if (first) asked_well(L"asking-dim");
  if (ok * 2 + !!picture[0] != before) ihu_log(L"[dim] the song, %s a cover: %s", picture[0] ? L"with" : L"without", ok ? L"taken" : L"refused");
  before = ok * 2 + !!picture[0];
  return ok;
}
