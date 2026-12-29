/* SPDX-License-Identifier: MIT. What dr_libs wants of the C library: host/decode.c */
#pragma once
#include <stddef.h>
void *malloc(size_t n);
void *realloc(void *p, size_t n);
void free(void *p);
#define abs(n) __builtin_abs(n)
/* the libraries take clang for this target for Microsoft's compiler */
#define _byteswap_ushort(n) __builtin_bswap16(n)
#define _byteswap_ulong(n) __builtin_bswap32(n)
#define _byteswap_uint64(n) __builtin_bswap64(n)
