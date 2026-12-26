#!/bin/sh
# Replace unsigned P2 files inside a NORREFI image:
#   grub/grub.cfg and optional small-screen theme files under norr/theme/.
# Signed EFI files are checked and must stay byte-identical.
# No signing. No keys. The result is a new xz; this script does not sign it.
#
# Usage:
#   SOURCE_DATE_EPOCH=1767225600 sh recipes/p2/replace_unsigned_grub_cfg.sh \
#       old-norr.disk.img.xz new-norr.disk.img.xz
#
# Needs mtools and xz. grub.cfg is recipes/grub/grub.cfg (NORR_VERSION lives only there).
# Small-screen themes are recipes/grub/theme_small/ (P2 only; memdisk stays unchanged).

set -eu

old_xz=${1:?old xz}
new_xz=${2:?new xz}
root=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
cfg=$root/recipes/grub/grub.cfg
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

xz -dkc "$old_xz" > "$work/p2.img"
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-1767225600}
mcopy -i "$work/p2.img" -o "$cfg" ::/grub/grub.cfg

theme_small=$root/recipes/grub/theme_small
if [ -d "$theme_small" ]; then
    for f in "$theme_small"/theme_*.txt "$theme_small"/bg_*.png; do
        [ -f "$f" ] || continue
        mcopy -i "$work/p2.img" -o "$f" "::/norr/theme/$(basename "$f")"
    done
fi

check() {
    name=$1
    want=$2
    mcopy -i "$work/p2.img" "$name" "$work/one.bin"
    got=$(sha256sum "$work/one.bin" | awk '{print $1}')
    rm -f "$work/one.bin"
    if [ "$got" != "$want" ]; then
        echo "signed file changed: $name" >&2
        echo "got  $got" >&2
        echo "want $want" >&2
        exit 1
    fi
    echo "unchanged $name $got"
}

check ::/EFI/BOOT/grubx64.efi e0715c128000710b11e74c6b84f2fc23f245d7ad39c47708bbd57b6d410d0db3
check ::/EFI/BOOT/BOOTX64.EFI 1ff3f223c2fcf5b11615d042fcb5674c4651bbbc8505b5b2987d60da0cb65d1a
check ::/EFI/BOOT/mmx64.efi 1a3687f923d077080fe49feb470e3932c2b1d3fd4c6439123aa0226246a24522
check ::/norr/norr_x64.efi 69fefe05799df540f9d09a3642c03bd58ef9cd8abba9113185ae0b70a9d85c8d

mcopy -i "$work/p2.img" ::/grub/grub.cfg "$work/got.cfg"
cmp -s "$cfg" "$work/got.cfg"

xz -c -9 -T1 --check=crc32 "$work/p2.img" > "$new_xz"
echo "raw $(sha256sum "$work/p2.img" | awk '{print $1}')"
echo "xz  $(sha256sum "$new_xz" | awk '{print $1}')"
