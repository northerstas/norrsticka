#!/bin/bash
# build_norrjump.sh: norrjump64.exe med MinGW-w64-cross = samma recept som den tidigare skeppade 4c4a6290:
# gcc 12-win32 (deb gcc-mingw-w64-x86-64-win32_12.2.0-14+deb12u1+25.2+b1, utpackad i /tmp/j3-gcc12),
# värdens mingw-w64-x86-64-dev 12.0.0-5 + binutils 2.44 + gcc14-win32 libgcc (-B), -Os gc-sections -mwindows, direkt IAT, statisk, -s.
# Usage: build_norrjump.sh <norrjump-källkatalog (med norrjump.c, setupmon.c, fat_io_lib/)> <ny utkatalog>
set -euo pipefail; export LC_ALL=C SOURCE_DATE_EPOCH=1760400000
SRC=$(realpath "${1:?src}"); OUT=$(realpath -m "${2:?ut}"); FAT=$SRC/fat_io_lib
[ -e "$OUT" ] && { echo "STOPP: $OUT finns"; exit 64; }
TOOLCHAIN_ROOT=${TOOLCHAIN_ROOT:-/tmp/j3-gcc12}
MINGW_GCC_VERSION_DIR=${MINGW_GCC_VERSION_DIR:-/usr/lib/gcc/x86_64-w64-mingw32/14-win32}
MINGW_LIB_DIR=${MINGW_LIB_DIR:-/usr/x86_64-w64-mingw32/lib}
MINGW_INCLUDE_DIR=${MINGW_INCLUDE_DIR:-/usr/x86_64-w64-mingw32/include}
CC12=$TOOLCHAIN_ROOT/usr/bin/x86_64-w64-mingw32-gcc-12-win32; [ -x "$CC12" ] || { echo "STOPP: gcc12"; exit 2; }
[ "$(dpkg-query -W -f='${Version}' mingw-w64-x86-64-dev)" = 12.0.0-5 ] || { echo "STOPP: mingw-dev"; exit 2; }
[ "$(dpkg-query -W -f='${Version}' binutils-mingw-w64-x86-64)" = 2.44-3+12+b1 ] || { echo "STOPP: binutils"; exit 2; }
export PATH="$TOOLCHAIN_ROOT/usr/bin:$PATH"
CC="$CC12 -B$MINGW_GCC_VERSION_DIR -B$MINGW_LIB_DIR -isystem $MINGW_INCLUDE_DIR"
OBJ=$OUT/obj; SHIM=$OUT/mingw-shim; mkdir -p "$OBJ" "$SHIM"
printf '%s\n' '#include <windows.h>' > "$SHIM/Windows.h"
cat > "$SHIM/VersionHelpers.h" <<'H'
#pragma once
#include <windows.h>
#ifndef ERROR_VIRTDISK_PROVIDER_NOT_FOUND
#define ERROR_VIRTDISK_PROVIDER_NOT_FOUND 2150L
#endif
#ifndef ERROR_VIRTDISK_NOT_VIRTUAL_DISK
#define ERROR_VIRTDISK_NOT_VIRTUAL_DISK 2151L
#endif
#ifndef ERROR_NORMAL
#define ERROR_NORMAL 0L
#endif
static inline BOOL IsWindowsVersionOrGreater(WORD maj, WORD min, WORD sp) {
  OSVERSIONINFOEXW osvi; DWORDLONG m = 0;
  ZeroMemory(&osvi, sizeof(osvi));
  osvi.dwOSVersionInfoSize = sizeof(osvi);
  osvi.dwMajorVersion = maj; osvi.dwMinorVersion = min; osvi.wServicePackMajor = sp;
  VER_SET_CONDITION(m, VER_MAJORVERSION, VER_GREATER_EQUAL);
  VER_SET_CONDITION(m, VER_MINORVERSION, VER_GREATER_EQUAL);
  VER_SET_CONDITION(m, VER_SERVICEPACKMAJOR, VER_GREATER_EQUAL);
  return VerifyVersionInfoW(&osvi, VER_MAJORVERSION|VER_MINORVERSION|VER_SERVICEPACKMAJOR, m);
}
static inline BOOL IsWindows8OrGreater(void) { return IsWindowsVersionOrGreater(6, 2, 0); }
H
CFLAGS="-Os -ffunction-sections -fdata-sections -DSTATIC=static -DINIT= -DNORR_BIT=64 -DFATFS_INC_FORMAT_SUPPORT=0 -DWIN32 -DNDEBUG -D_CONSOLE -D_LIB -I$SHIM -include VersionHelpers.h -I$SRC -I$FAT"
for f in fat_access fat_cache fat_filelib fat_format fat_misc fat_string fat_table fat_write; do $CC $CFLAGS -c "$FAT/$f.c" -o "$OBJ/$f.o"; done
$CC $CFLAGS -c "$SRC/setupmon.c" -o "$OBJ/setupmon.o" 2> "$OUT/cc_setupmon.log"
$CC $CFLAGS -c "$SRC/norrjump.c" -o "$OBJ/norrjump.o" 2> "$OUT/cc_norrjump.log"
$CC -static -s -Wl,--gc-sections -mwindows -o "$OUT/norrjump64.exe" "$OBJ"/*.o -lvirtdisk -lversion -ladvapi32 -lshell32 -lkernel32 -luser32 2> "$OUT/link.log"
{ $CC12 --version | head -1; dpkg-query -W mingw-w64-x86-64-dev binutils-mingw-w64-x86-64 gcc-mingw-w64-x86-64-win32; } > "$OUT/toolchain.txt"
sha256sum "$OUT/norrjump64.exe"
