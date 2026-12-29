/* SPDX-License-Identifier: MIT
 * In place of the SDK's ihu.h, so that host/decode.c builds for this computer: the few names it uses. songs.c has the functions */
#pragma once
#include <stddef.h>
#include <stdint.h>
typedef uint32_t DWORD; typedef int32_t LONG; typedef int BOOL; typedef uint8_t BYTE; typedef uint16_t WORD; typedef void *HANDLE;
typedef const wchar_t *LPCWSTR;
#define INVALID_HANDLE_VALUE ((HANDLE)(intptr_t)-1)
enum { FILE_SHARE_READ = 1, OPEN_EXISTING = 3, FILE_ATTRIBUTE_NORMAL = 0x80 };
#define GENERIC_READ 0x80000000u
void *ihu_alloc(size_t n);
void ihu_free(void *p);
void ihu_log(const wchar_t *f, ...);
HANDLE CreateFileW(const wchar_t *name, DWORD access, DWORD share, void *sa, DWORD how, DWORD flags, HANDLE like);
DWORD GetFileSize(HANDLE f, DWORD *high);
DWORD SetFilePointer(HANDLE f, LONG to, LONG *high, DWORD from);
BOOL ReadFile(HANDLE f, void *to, DWORD n, DWORD *got, void *o);
BOOL CloseHandle(HANDLE f);
DWORD GetLastError(void);
