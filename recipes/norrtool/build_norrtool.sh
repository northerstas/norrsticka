#!/bin/bash
# build_norrtool.sh: norrtool_64 ur den rensade källan = delmängd (upstream-base-...subset, NorrTool/) + patches/norrtool-0001-norrsticka-changes.patch.
# Verktygskedja/flaggor: pinnad musl 1.2.6 libc.a b0053c55 (CFLAGS -O2), kheaders linux-libc-dev 6.12.94-1,
# -Os -static, -ffile-prefix-map, --build-id=none. Ingen chroot behövs. Usage: build_norrtool.sh <ny byggkatalog> <subset.tar> <patch>
set -euo pipefail; export LC_ALL=C SOURCE_DATE_EPOCH=1760486400
W=$(realpath -m "${1:?byggkatalog}"); SUB=${2:?subset.tar}; PATCH=${3:?patch}
MU=${MUSL_PREFIX:-/workspace/norrsticka-r20-cand/final/work/musl126_v10/musl/inst}
KH=${KHEADERS_PREFIX:-/workspace/norrsticka-r20-cand/final/work/kheaders_v1/x}
MUSLGCC=$MU/bin/musl-gcc
export REALGCC=${HOST_GCC:-/usr/bin/gcc}
[ -e "$W" ] && { echo "STOPP: $W finns"; exit 64; }
pin(){ [ "$(sha256sum < "$2" | cut -d' ' -f1)" = "$1" ] || { echo "STOPP: pin $2"; exit 2; }; }
pin b0053c55c6997381d6e68fec4fc0d321507ec1965648d65ea42ba24ada9bffe6 "$MU/lib/libc.a"; pin 67c054f6997857f8244d9eff308b3995a7cdb9f5422c8c679d620469f04b55d9 "$MU/lib/crt1.o"
pin 00741e79ec4076ba78d36f47ad34875a22d744bd587dcdf2dc40ecd898211826 "$MU/lib/crti.o"; pin 8ed7acba3a8365b6a7290bf6d3e220185c538961dbb1118e170d7699789d832d "$MU/lib/crtn.o"
pin 464941c464bbade11043bca67bfc5b1ab70620968b56f3b3959a240412498b68 "$MUSLGCC"; pin 3690a5cf6ac8efa85a05e569b0ebdc512f605862a06b21a9ee648eddc53e6cc5 "$MU/lib/musl-gcc.specs"
[ "$(cd "$MU/include" && find . -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -c1-64)" = e47e403ba4a75ba7fb808e1badcf9f73d59f23ed73772524f7db81d9b1bdec51 ] || { echo "STOPP: musl include"; exit 2; }
[ "$(cd "$KH" && find usr -printf '%y %m %s %p\n' | sort | sha256sum | cut -c1-64)" = 7d3d779998dc8f9d1fd6fe6bd4607082b687cf5719c51456731185608ec9b554 ] || { echo "STOPP: kheaders"; exit 2; }
mkdir -p "$W"; tar xf "$SUB" -C "$W" --strip-components=1 upstream-base-1.1.18-6116894a-subset/NorrTool; cd "$W/NorrTool"; rm -f build.sh
patch -p1 --no-backup-if-mismatch -d "$W" < "$PATCH" > "$W/patch.log"; sha256sum "$SUB" "$PATCH" > "$W/inputs.sha"
( find . -type f | sort | xargs sha256sum ) > "$W/source_tree.sha"
ARGS="-Os -static -DNORR_X86_64 -D_FILE_OFFSET_BITS=64 $(ls *.c | sort | tr '\n' ' ')$(ls BabyISO/*.c | sort | tr '\n' ' ')-IBabyISO -isystem $KH/usr/include -isystem $KH/usr/include/x86_64-linux-gnu -Wall -DBUILD_NORR_TOOL -ffile-prefix-map=$W=/build -Wl,--build-id=none"
echo "$MUSLGCC $ARGS -o norrtool_64" > "$W/link_cmd.txt"
$MUSLGCC $ARGS -o norrtool_64 -Wl,-Map=../norrtool_64.map 2> "$W/build.warn.log" || { echo "STOPP: kompilering"; tail -30 "$W/build.warn.log"; exit 3; }
strip --strip-all norrtool_64; cp norrtool_64 "$W/norrtool_64"; sha256sum "$W/norrtool_64"
