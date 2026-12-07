# Clean rebuild från färsk checkout

Mål: bygga recepten från en ren arbetskatalog utan att hårdkoda lokala maskinvägar i kommandoraden.

## 1) Förbered ren checkout

```bash
git clone <repo-url> norrsticka
cd norrsticka
```

## 2) Bygg norrtool_64 (exempel med explicita variabler)

```bash
MUSL_PREFIX="$PWD/work/musl126_v10/musl/inst" \
KHEADERS_PREFIX="$PWD/work/kheaders_v1/x" \
HOST_GCC="/usr/bin/gcc" \
bash recipes/norrtool/build_norrtool.sh \
  "$PWD/out/norrtool-build" \
  "$PWD/norrsticka/upstream-base-1.1.18-6116894a-subset.tar.xz" \
  "$PWD/patches/norrtool/norrtool-0001-norrsticka-changes.patch"
```

## 3) Bygg norrjump64.exe (exempel med explicita variabler)

```bash
TOOLCHAIN_ROOT="/tmp/j3-gcc12" \
MINGW_GCC_VERSION_DIR="/usr/lib/gcc/x86_64-w64-mingw32/14-win32" \
MINGW_LIB_DIR="/usr/x86_64-w64-mingw32/lib" \
MINGW_INCLUDE_DIR="/usr/x86_64-w64-mingw32/include" \
bash recipes/norrjump/build_norrjump.sh \
  "$PWD/norrjump-src" \
  "$PWD/out/norrjump-build"
```

## 4) Verifiera att du byggde samma inputs

- Recepten stoppar vid fel pin/checksum.
- Recepten skriver loggar och verktygsversioner i ut-katalogen (`toolchain.txt`, `inputs.sha`, m.fl).
