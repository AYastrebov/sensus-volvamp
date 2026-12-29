/* SPDX-License-Identifier: MIT */
#include "app.h"
/* ---- files of the data folder, for the kit's rust/unit.rs ---- */
static HANDLE data_file(const wchar_t *name, DWORD access, DWORD how)
{
  wchar_t path[320];
  wsprintfW(path, L"%sdata\\%s", tile_base(), name);
  return CreateFileW(path, access, 0, 0, how, FILE_ATTRIBUTE_NORMAL, 0);
}
int host_write(const wchar_t *name, const void *bytes, unsigned n)
{
  DWORD put = 0;
  HANDLE f = data_file(name, GENERIC_WRITE, CREATE_ALWAYS);
  if (f == INVALID_HANDLE_VALUE) { ihu_log(L"[data] not written: error %u", GetLastError()); return 0; }
  int ok = WriteFile(f, bytes, n, &put, 0) && put == n;
  ok = FlushFileBuffers(f) && ok;
  CloseHandle(f);
  return ok;
}
int host_read(const wchar_t *name, void *bytes, unsigned n)
{
  DWORD got = 0;
  HANDLE f = data_file(name, GENERIC_READ, OPEN_EXISTING);
  if (f == INVALID_HANDLE_VALUE) return -1;
  int size = (int)GetFileSize(f, 0);
  if (n && (!ReadFile(f, bytes, n, &got, 0) || got != n)) size = -1;
  CloseHandle(f);
  return size;
}
/* LLVM makes a call of it out of Rust's own loops */
size_t wcslen(const wchar_t *s) { const volatile wchar_t *p = s; while (*p) p++; return (size_t)(p - s); }
