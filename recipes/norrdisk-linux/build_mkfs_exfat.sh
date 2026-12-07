#!/bin/bash
# build_mkfs_exfat.sh: static mkfs.exfat from exfatprogs 1.2.9
# plus the Debian patch windows-compat-use-512-sector-size, linked against
# musl 1.2.6 built from the pinned tarball (make CFLAGS=-O2). strip --strip-all.
# Needs gcc, make, patch, xz, and Linux UAPI headers (linux-libc-dev):
# /usr/include/linux and /usr/include/<triplet>/asm.
# Usage:
#   build_mkfs_exfat.sh <new-build-dir> <exfatprogs.tar.xz> <debian.tar.xz> <musl.tar.gz>
set -euo pipefail
export LC_ALL=C SOURCE_DATE_EPOCH=1760486400
W=$(realpath -m "${1:?builddir}")
EXFAT=${2:?exfatprogs.tar.xz}
DEBIAN=${3:?debian.tar.xz}
MUSL=${4:?musl.tar.gz}
[ -e "$W" ] && { echo "STOPP: $W exists"; exit 64; }
pin(){ [ "$(sha256sum < "$2" | cut -d' ' -f1)" = "$1" ] || { echo "STOPP: pin $2"; exit 2; }; }
pin d9a42197c6ff9e6a8e923789413008e317415cf7a4ab85c486c5ffcaf49ca175 "$EXFAT"
pin ad75dfb061804fabe98e7b32cb83d9985a606ab5c5c308939ffc5028316e2c19 "$DEBIAN"
pin d585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a "$MUSL"
command -v gcc >/dev/null || { echo "STOPP: gcc"; exit 2; }
[ -d /usr/include/linux ] || { echo "STOPP: /usr/include/linux"; exit 2; }
[ -d /usr/include/asm-generic ] || { echo "STOPP: /usr/include/asm-generic"; exit 2; }
ASM=""
for d in /usr/include/*/asm /usr/include/asm; do
  if [ -e "$d/ioctl.h" ]; then ASM=$d; break; fi
done
[ -n "$ASM" ] || { echo "STOPP: asm/ioctl.h"; exit 2; }
mkdir -p "$W/kh"
cp -aL /usr/include/linux /usr/include/asm-generic "$W/kh/"
cp -aL "$ASM" "$W/kh/asm"
[ -f "$W/kh/asm/ioctl.h" ] || { echo "STOPP: copied asm/ioctl.h"; exit 2; }
tar -xzf "$MUSL" -C "$W"
(
  cd "$W/musl-1.2.6"
  ./configure --prefix="$W/musl/inst" --disable-shared
  make -j"$(nproc)" CFLAGS="-O2"
  make install
)
tar -xJf "$DEBIAN" -C "$W" debian/patches/windows-compat-use-512-sector-size.patch
tar -xJf "$EXFAT" -C "$W"
patch -p1 --no-backup-if-mismatch -d "$W/exfatprogs-1.2.9" \
  < "$W/debian/patches/windows-compat-use-512-sector-size.patch" > "$W/patch.log"
(
  cd "$W/exfatprogs-1.2.9"
  export CC="$W/musl/inst/bin/musl-gcc"
  export CFLAGS="-Os -ffile-prefix-map=$W=/build -isystem $W/kh"
  export LDFLAGS="-static -no-pie -Wl,--build-id=none"
  ./configure --enable-static --disable-shared
  make -j"$(nproc)"
  strip --strip-all mkfs/mkfs.exfat
  cp -a mkfs/mkfs.exfat "$W/mkfs.exfat"
)
{
  gcc --version | head -1
  command -v dpkg-query >/dev/null && dpkg-query -W gcc-14 binutils linux-libc-dev || true
} > "$W/toolchain.txt"
sha256sum "$EXFAT" "$DEBIAN" "$MUSL" > "$W/inputs.sha"
sha256sum "$W/mkfs.exfat"
