// SPDX-License-Identifier: MIT
/* The unit's own font for VolvAmp's own skin. It is read where it lies, never copied. The file has 20 MB, most of it for Chinese: through a map only the pieces
   that are looked at come into memory. A unit without the file, or one where this once ended the app, gets the font that is in the program. */
#include "app.h"
#ifndef PAGE_READONLY
#define PAGE_READONLY 2
#endif
#ifndef FILE_MAP_READ
#define FILE_MAP_READ 4
#endif

const unsigned char *font_open(unsigned *size)
{
  static const unsigned char *at;
  static unsigned n;
  static int tried;
  if (!tried) {
    tried = 1;
    HANDLE f = CreateFileW(L"\\SD2\\APL\\RES\\VolvoSansGlobalLight.ttf", GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, 0);
    if (f != INVALID_HANDLE_VALUE) {
      n = GetFileSize(f, 0);
      HANDLE map = n > 1000 && n < 64u << 20 && may_ask(L"asking-font") ? CreateFileMappingW(f, 0, PAGE_READONLY, 0, 0, 0) : 0;
      if (map) { at = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0); CloseHandle(map); }
      CloseHandle(f);
    }
    ihu_log(at ? L"[font] the unit's own, %u bytes" : L"[font] the program's (%u)", n);
  }
  *size = n;
  return at;
}
void font_good(void) { asked_well(L"asking-font"); }
