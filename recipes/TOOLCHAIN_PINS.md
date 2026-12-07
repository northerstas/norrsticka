# Verktygskedjepinnar för norrtool_64 och norrjump64.exe

Båda binärerna i P2 byggs från denna källkod: delmängden `norrsticka/upstream-base-1.1.18-6116894a-subset.tar.xz`
plus patcharna i `patches/norrtool/` och `patches/norrjump/`. Recepten ligger i `recipes/norrtool/` och `recipes/norrjump/`.
Sökvägarna i recepten är byggmaskinens; pinnarna nedan gör verktygskedjan kontrollerbar.

## norrtool_64 (Linux x86_64, statisk) -> sha256 c7e8c5c25857c68f… (finns i norr/norr_x86.cpio)
- musl 1.2.6 (upstream/musl-1.2.6.tar.gz), byggd med CFLAGS -O2: libc.a b0053c55c6997381…, crt1.o 67c054f6…,
  crti.o 00741e79…, crtn.o 8ed7acba…, musl-gcc 464941c4…, musl-gcc.specs 3690a5cf…
- Linux-uapi-headers: Debian linux-libc-dev 6.12.94-1 (trädsumma 7d3d7799…). Saknas de: `norrdm.c: fatal error: linux/fs.h`.
- Värdkompilator: /usr/bin/gcc (via musl-gcc, REALGCC). Flaggor: -Os -static -DNORR_X86_64 -D_FILE_OFFSET_BITS=64
  -DBUILD_NORR_TOOL -isystem <uapi> -ffile-prefix-map=<bygg>=/build -Wl,--build-id=none, sedan strip --strip-all.
- Två oberoende byggen (A/B) gav samma byte.

## Styrning av sökvägar (utan ändrat standardbeteende)

Recepten stödjer nu miljövariabler för att undvika maskinspecifika absoluta sökvägar i själva kommandot:

- `recipes/norrtool/build_norrtool.sh`
  - `MUSL_PREFIX` (default: `/workspace/norrsticka-r20-cand/final/work/musl126_v10/musl/inst`)
  - `KHEADERS_PREFIX` (default: `/workspace/norrsticka-r20-cand/final/work/kheaders_v1/x`)
  - `HOST_GCC` (default: `/usr/bin/gcc`)
- `recipes/norrjump/build_norrjump.sh`
  - `TOOLCHAIN_ROOT` (default: `/tmp/j3-gcc12`)
  - `MINGW_GCC_VERSION_DIR` (default: `/usr/lib/gcc/x86_64-w64-mingw32/14-win32`)
  - `MINGW_LIB_DIR` (default: `/usr/x86_64-w64-mingw32/lib`)
  - `MINGW_INCLUDE_DIR` (default: `/usr/x86_64-w64-mingw32/include`)

Sätt variablerna bara när din miljö avviker; utan variabler är beteendet samma som tidigare.

## norrjump64.exe (Windows x86_64, PE32+) -> sha256 bbf6781d3bfd3bd2… (norr/norrjump64.exe)
- Skeppad linje är MinGW-w64 (inte uppströms MSVC build.bat).
- gcc 12-win32: Debian-paketet gcc-mingw-w64-x86-64-win32_12.2.0-14+deb12u1+25.2+b1 (sha256 1097a196…),
  uppackat med `dpkg-deb -x <deb> /tmp/j3-gcc12`.
- Värdpaket (Debian): mingw-w64-x86-64-dev 12.0.0-5, binutils-mingw-w64-x86-64 2.44-3+12+b1,
  gcc-mingw-w64-x86-64-win32 14.2.0-19 (bara libgcc via -B).
- Flaggor: -Os -ffunction-sections -fdata-sections -Wl,--gc-sections -mwindows, statisk, -s, SOURCE_DATE_EPOCH=1760400000.
- Kontroll: samma recept på originalkällan gav den tidigare skeppade 4c4a6290…; delmängd + patch gav bbf6781d… två gånger (A/B).
