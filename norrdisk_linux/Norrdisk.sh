#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Norrsticka: P2-imagen och dess pinnar anges nedan.
# Copyright (C) 2026 Emil (Norrsticka) – fullständigt namn/rättighetsinnehavare enligt NOTICE
#
# This program is free software: you can redistribute it and/or modify it under the terms of the
# GNU General Public License as published by the Free Software Foundation, either version 3 of the
# License, or (at your option) any later version. This program is distributed in the hope that it
# will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
# FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.
# You should have received a copy of the GNU General Public License along with this program.
# If not, see <https://www.gnu.org/licenses/>.
#
# Härkomst: eget skript.
# Medföljande binär tool/mkfs.exfat = exfatprogs 1.2.9 (GPL-2.0-only), musl 1.2.6 (MIT); källa + recept i källarkivet.
#
# Norrdisk.sh — Linux installer: blank disk → Norrsticka (MBR P1 exFAT + P2 FAT16 NORREFI)
# P2 skrivs BIT-EXAKT från den pinnade P2-imagen payload/norr.disk.img.xz (xz 3df4457d → rå 76065728,
#  samma fil som Windows-paketet). Inga lösa EFI-/pin-filer i payloaden: shim (BOOTX64.EFI 1ff3f223) och MokManager
#  (mmx64.efi 1a3687f9) följer med inuti P2-imagen och kontrolleras därifrån efter skrivning. Ingen mkfs.vfat, ingen
#  filkopiering till P2. Etikett/volym-id (NORREFI/4E4F5252) ligger i imagen.
# HARD STOPS: no Win EXE; no unsolicited flash/sign/MOK.
set -euo pipefail

VERSION="0.1.10-standalone"
# Språk: svenska är standard; engelska med --lang en eller NORRDISK_LANG=en (sudo NORRDISK_LANG=en ./Norrdisk.sh ...).
# Ingen autodetektering via LANG (svenska ska vara standard även på engelskt system).
NORR_LANG="${NORRDISK_LANG:-sv}"
for ((ai = 1; ai <= $#; ai++)); do
  if [[ "${!ai}" == "--lang" ]]; then aj=$((ai + 1)); NORR_LANG="${!aj:-}"; fi
  if [[ "${!ai}" == --lang=* ]]; then NORR_LANG="${!ai#--lang=}"; fi
done
case "$NORR_LANG" in sv|en) ;; *) echo "FEL/ERROR: --lang måste vara sv eller en / must be sv or en (fick/got '$NORR_LANG')" >&2; exit 1 ;; esac
L() { if [[ "$NORR_LANG" == "en" ]]; then printf '%s' "$2"; else printf '%s' "$1"; fi; }
P1_LABEL="${P1_LABEL:-Norrsticka}"
# P2-layouten är fixerad av den pinnade imagen (ingen miljöstyrning)
P2_LABEL="NORREFI"
P2_DIR="norr"
P2_SERIAL="4E4F5252"
P2_SECTORS=65536   # 32 MiB @ 512 B = imagens storlek
P2_IMAGE_XZ_SHA256="3df4457d4a3fb4ab6d48b710871b26e4a4007d9cf123df1f588e1b564ee61931"
P2_IMAGE_RAW_SHA256="760657280e8f1d3693191c09e2883a2d38d358cb42121ff7355e02d0f2a997f4"
P2_IMAGE_BYTES=33554432
# filer som kontrolleras INUTI P2-imagen efter skrivning (sökväg i P2 = sha)
P2_MEMBER_PINS="EFI/BOOT/BOOTX64.EFI=1ff3f223c2fcf5b11615d042fcb5674c4651bbbc8505b5b2987d60da0cb65d1a
EFI/BOOT/mmx64.efi=1a3687f923d077080fe49feb470e3932c2b1d3fd4c6439123aa0226246a24522
EFI/BOOT/grubx64.efi=e0715c128000710b11e74c6b84f2fc23f245d7ad39c47708bbd57b6d410d0db3
grub/grub.cfg=fa79494f4b62e2b8572fedcbdd47d6ea687d0dd240006c7ceac67ba38d7d7f9f
norr/norr.cpio=ea8320e6f15aa76eea91ea6fd3b225003e340a0d727604ecf18e69f05b726295
norr/norr_x86.cpio=05e445d499e6cc3868cfbff73bb4b695dab40036769e48d84054acea001fa618
norr/norrjump64.exe=bbf6781d3bfd3bd2153fea75031b39c688be5256e7bf598603e8b45dc2561e39
norr/norr_x64.efi=69fefe05799df540f9d09a3642c03bd58ef9cd8abba9113185ae0b70a9d85c8d"
# dessa får aldrig finnas på P2 (kontrolleras efter skrivning)
DENY_ABSENT="common_bootmgr.xz common_bcd.xz wimboot.x86_64.xz"   # hjälpfilen för uppströms UEFI-verktyg fångas på hash (DENY_SHA)
# döda hjälpfiler, relativt P2-roten, får inte finnas
DEAD_ABSENT="EFI/BOOT/grubx64_real.efi grub/checksum.cfg grub/keyboard.cfg grub/localboot.cfg grub/menulang.cfg grub/power.cfg grub/distro/fwts.cfg"
# kontrolleras även på HASH (omdöpta filer fångas), rå + avkomprimerad xz.
DENY_SHA="fbffebb9c0205edfef893cffb4cf691b60960ab032bb089ad7af5206496962b4 4bb32c300df0815d8b6c54a0d3793ae1d78fcdc07f8e2b9f831289b2eb109092 7836adca15384ca66a02c6ec3b3f7c050aa7aeeea5f1c072858c600b20fbfd83 bf07c9d6311552f44c9505a0229f0563fa325a9d379ceb992222d2b7ec88307d 73760fa2aecda0c06bfaa53a015477cb08f792e4aab7373e2069e63db0a4a328 9baf3c542d8990ba40a3e9c251fd6981dfa18316148b5abb7b590e3c08612cf7 86b8732f0a51dca68c6041762e243024f417b7c6978ed489f65d455ea939488f 1230ac9e879bc49177abb23bdf925563fae17edc7538be0cb293e39519984a0b 8b25a366dc4daa3dc71c7975852f87005b635b030e022fa60ccdc38c13fff82e e75eb18139e118e695f735a7b560402feb84ac817d0dc05ed6f7a852f34134d4"
r15_hash_scan() { # <katalog> <etikett>: 0 = inga träffar
  local dir="$1" label="$2" f h u nfile=0 bad=0
  while IFS= read -r -d '' f; do
    nfile=$((nfile+1)); h=$(sha256sum "$f" | awk '{print $1}')
    if [[ " $DENY_SHA " == *" $h "* ]]; then echo "VERIFY FAIL denylist-hash $label: ${f#"$dir"/} = $h"; bad=1; fi
    if [[ "$(head -c 6 "$f" | od -An -tx1 | tr -d ' \n')" == "fd377a585a00" ]]; then
      u=$(xz -dc "$f" 2>/dev/null | sha256sum | awk '{print $1}')
      if [[ " $DENY_SHA " == *" $u "* ]]; then echo "VERIFY FAIL denylist-hash $label: ${f#"$dir"/} (unxz) = $u"; bad=1; fi
    fi
  done < <(find "$dir" -type f -print0)
  [[ $bad -eq 0 ]] && echo "VERIFY OK   denylist-hash $label: $nfile $(L 'filer, 0 träffar' 'files, 0 hits')"
  return $bad
}

# Resolve this script's directory even when invoked via symlink or from another cwd.
norr_resolve_script_dir() {
  local src="${BASH_SOURCE[0]}"
  local dir
  while [[ -L "$src" ]]; do
    dir="$(cd -P "$(dirname "$src")" && pwd)"
    src="$(readlink "$src")"
    [[ "$src" == /* ]] || src="$dir/$src"
  done
  cd -P "$(dirname "$src")" && pwd
}
SCRIPT_DIR="$(norr_resolve_script_dir)"
PAYLOAD="${NORRDISK_PAYLOAD:-$SCRIPT_DIR/payload}"
export PATH="/sbin:/usr/sbin:$PATH"

# Inga främmande verktyg och ingen fallback. exFAT formateras med
# medföljande tool/mkfs.exfat (eget musl-bygge av exfatprogs 1.2.9, sha-pinnad nedan), annars avbrott.
#  ingen fallback till distributionens mkfs.exfat (versionssträng är ingen verifiering).
TOOL_MKFS_EXFAT_SHA256="5f69123a1500cf96ea1ac2e0db8b0ecff15c9de2a69d11f557b6e07cdc196c37"
TOOL_ALLOWED="mkfs.exfat"
MKEXFATFS=""
if [[ -f "$SCRIPT_DIR/tool/mkfs.exfat" ]] && [[ "$(sha256sum "$SCRIPT_DIR/tool/mkfs.exfat" | awk '{print $1}')" == "$TOOL_MKFS_EXFAT_SHA256" ]]; then
  MKEXFATFS="$SCRIPT_DIR/tool/mkfs.exfat"
fi

usage() {
  if [[ "$NORR_LANG" == "en" ]]; then
  cat <<EOF
Norrdisk.sh $VERSION — install Norrsticka on a disk (Linux only)

Usage:
  sudo ./Norrdisk.sh -l                      List candidate disks
  sudo ./Norrdisk.sh -i /dev/sdX             Install (ERASES the disk; asks for confirmation)
  sudo ./Norrdisk.sh -i /dev/sdX --dry-run   Show the plan; nothing is written
  sudo ./Norrdisk.sh -i /dev/sdX -y          Install; skip the confirmation
  sudo ./Norrdisk.sh --verify-payload        Check the bundled files against their sha256 pins
  sudo ./Norrdisk.sh -h                      This help
  --lang sv|en                               Language (default: sv). Also NORRDISK_LANG=en

Layout (MBR/dos):
  P1  exFAT  type=0x07 bootable  label=$P1_LABEL
  P2  FAT16  type=0xEF ~32M label=$P2_LABEL volume-id=$P2_SERIAL
  Disk UUID @384 + signature @440; sectors 1-2047 zero
  Paths: EFI/BOOT + grub/ + /$P2_DIR/

Not included:
  The Windows program Norrdisk.exe (this script is Linux only)

Payload: $PAYLOAD
EOF
  else
  cat <<EOF
Norrdisk.sh $VERSION — installera Norrsticka på en disk (endast Linux)

Användning:
  sudo ./Norrdisk.sh -l                      Lista tänkbara diskar
  sudo ./Norrdisk.sh -i /dev/sdX             Installera (RADERAR disken; frågar först)
  sudo ./Norrdisk.sh -i /dev/sdX --dry-run   Visa planen; inget skrivs
  sudo ./Norrdisk.sh -i /dev/sdX -y          Installera utan bekräftelsefråga
  sudo ./Norrdisk.sh --verify-payload        Kontrollera medföljande filer mot deras sha256-pinnar
  sudo ./Norrdisk.sh -h                      Den här hjälpen
  --lang sv|en                               Språk (standard: sv). Även NORRDISK_LANG=en

Layout (MBR/dos):
  P1  exFAT  typ=0x07 startbar  etikett=$P1_LABEL
  P2  FAT16  typ=0xEF ~32M etikett=$P2_LABEL volym-id=$P2_SERIAL
  Disk-UUID @384 + signatur @440; sektor 1-2047 nollade
  Sökvägar: EFI/BOOT + grub/ + /$P2_DIR/

Ingår inte:
  Windows-programmet Norrdisk.exe (skriptet är endast för Linux)

Payload: $PAYLOAD
EOF
  fi
}

die() { echo "$(L FEL ERROR): $*" >&2; exit 1; }
info() { echo "$*"; }
need_root() { [[ $(id -u) -eq 0 ]] || die "$(L 'kör som root (sudo)' 'run as root (sudo)')"; }

part_name() {
  local disk="$1" n="$2"
  if [[ "$disk" =~ [0-9]$ ]]; then echo "${disk}p${n}"; else echo "${disk}${n}"; fi
}

disk_usb_serial_short() {
  local disk="$1"
  udevadm info --query=property --name="$disk" 2>/dev/null \
    | awk -F= '/^ID_USB_SERIAL_SHORT=/{print $2; exit}'
}

list_disks() {
  L "NAMN        STORL TYP TRAN SERIENR         MODELL" "NAME        SIZE TYPE TRAN SERIAL           MODEL"; echo
  lsblk -dn -o NAME,SIZE,TYPE,TRAN,SERIAL,MODEL | while read -r line; do
    # skip obvious non-candidates? show all disks; user chooses
    echo "$line"
  done
}

verify_payload() {
  # payloaden är EXAKT en fil: norr.disk.img.xz (xz-sha + rå sha + storlek pinnade)
  local fail=0 f img="$PAYLOAD/norr.disk.img.xz" n
  [[ -d "$PAYLOAD" && ! -L "$PAYLOAD" ]] || die "$(L 'payload saknas' 'payload missing'): $PAYLOAD"
  n=0; while IFS= read -r -d '' f; do n=$((n+1)); [[ "$f" == "$img" ]] || { echo "FAIL $(L 'extra fil i payload' 'extra file in payload'): ${f#"$PAYLOAD"/}"; fail=1; }; done < <(find "$PAYLOAD" -mindepth 1 -print0)
  [[ $n -eq 1 && -f "$img" && ! -L "$img" ]] || { echo "FAIL $(L 'payload ska vara exakt norr.disk.img.xz (vanlig fil)' 'payload must be exactly norr.disk.img.xz (regular file)')"; fail=1; }
  if [[ -f "$img" ]]; then
    [[ "$(sha256sum < "$img" | awk '{print $1}')" == "$P2_IMAGE_XZ_SHA256" ]] && echo "OK  ${P2_IMAGE_XZ_SHA256:0:8}…  norr.disk.img.xz (xz)" || { echo "FAIL norr.disk.img.xz sha != ${P2_IMAGE_XZ_SHA256:0:8}"; fail=1; }
    local raw sz
    raw=$(xz -dc --single-stream -- "$img" | tee >(wc -c > "$NORR_TMP/p2.size") | sha256sum | awk '{print $1}'); sz=$(< "$NORR_TMP/p2.size")
    [[ "$raw" == "$P2_IMAGE_RAW_SHA256" && "$sz" == "$P2_IMAGE_BYTES" ]] && echo "OK  ${P2_IMAGE_RAW_SHA256:0:8}…  norr.disk.img.xz ($(L rå raw), $sz B)" || { echo "FAIL P2 $(L 'rå sha/storlek' 'raw sha/size') ($raw/$sz) != ${P2_IMAGE_RAW_SHA256:0:8}/$P2_IMAGE_BYTES"; fail=1; }
  fi
  r15_hash_scan "$PAYLOAD" payload || fail=1
  # tool/ får bara innehålla TOOL_ALLOWED med pinnad sha (inga främmande verktyg, inga symlänkar)
  local t
  if [[ -d "$SCRIPT_DIR/tool" ]]; then
    while IFS= read -r -d '' t; do
      case "$(basename "$t")" in
        mkfs.exfat) [[ -f "$t" && ! -L "$t" && "$(sha256sum "$t" | awk '{print $1}')" == "$TOOL_MKFS_EXFAT_SHA256" ]] \
                      && echo "OK  tool/mkfs.exfat ${TOOL_MKFS_EXFAT_SHA256:0:8}…" || { echo "FAIL tool/mkfs.exfat $(L 'fel sha/typ' 'wrong sha/type')"; fail=1; } ;;
        *) echo "FAIL $(L 'otillåtet verktyg' 'tool not allowed'): tool/$(basename "$t")"; fail=1 ;;
      esac
    done < <(find "$SCRIPT_DIR/tool" -mindepth 1 -print0)
  fi
  [[ $fail -eq 0 ]] || die "$(L 'kontrollen av payload misslyckades' 'payload pin verify FAILED')"
  echo "payload VERIFY PASS (P2-image xz ${P2_IMAGE_XZ_SHA256:0:8}… = $(L rå raw) ${P2_IMAGE_RAW_SHA256:0:8}…)"
}

umount_disk_parts() {
  local disk="$1"
  local p
  for p in $(lsblk -ln -o NAME,TYPE "$disk" | awk '$2=="part"{print "/dev/"$1}'); do
    if findmnt -n "$p" >/dev/null 2>&1; then
      info "umount $p"
      umount "$p" 2>/dev/null || umount -l "$p" || die "$(L 'kunde inte avmontera' 'could not unmount') $p"
    fi
  done
}

wait_parts() {
  local p1="$1" p2="$2"
  local i
  for i in $(seq 1 30); do
    [[ -b "$p1" && -b "$p2" ]] && return 0
    partx -u "${p1%[0-9]*}" 2>/dev/null || true
    # recreate nodes from sysfs if needed (container)
    for cand in "$p1" "$p2"; do
      if [[ ! -b "$cand" ]]; then
        local sys="/sys/class/block/${cand#/dev/}/dev"
        if [[ -f "$sys" ]]; then
          local mm
          mm=$(tr ':' ' ' < "$sys")
          mknod -m 0660 "$cand" b $mm 2>/dev/null || true
        fi
      fi
    done
    sleep 0.3
  done
  [[ -b "$p1" && -b "$p2" ]] || die "$(L 'partitioner saknas' 'partitions missing'): $p1 $p2"
}

format_disk_mbr() {
  # Norrsticka live-compatible MBR (dos): P1 type7 bootable, P2 type EF 32MiB,
  # zero gap sectors 1..2047, UUID @384, disk signature @440. Matches KEEP grub chkdev.
  local disk="$1"
  local sector_num part1_start part1_end part2_start modsector p1size
  sector_num=$(blockdev --getsz "$disk")
  [[ "$sector_num" -gt $((P2_SECTORS + 2048 + 100)) ]] || die "$(L 'disken är för liten' 'disk too small') ($sector_num $(L sektorer sectors))"

  part1_start=2048
  part1_end=$((sector_num - P2_SECTORS - 1))
  part2_start=$((part1_end + 1))
  modsector=$((part2_start % 8))
  if [[ $modsector -gt 0 ]]; then
    part1_end=$((part1_end - modsector))
    part2_start=$((part1_end + 1))
  fi
  p1size=$((part1_end - part1_start + 1))

  info "$(L MBR-plan 'MBR plan'): P1 start=$part1_start size=$p1size type=7 bootable ($P1_LABEL)"
  info "          P2 start=$part2_start size=$P2_SECTORS type=ef ($P2_LABEL id=$P2_SERIAL)"

  sfdisk --wipe always --wipe-partitions always "$disk" <<EOF
label: dos
unit: sectors

1 : start=$part1_start, size=$p1size, type=7, bootable
2 : start=$part2_start, size=$P2_SECTORS, type=ef
EOF
  sync
  dd if=/dev/zero of="$disk" bs=512 seek=1 count=2047 status=none conv=fsync
  python3 - "$disk" <<'PY'
import os, sys, uuid
disk=sys.argv[1]
u=uuid.uuid4().bytes
with open(disk,'r+b') as f:
    f.seek(384); f.write(u)
    f.seek(440); f.write(u[12:16])
    f.flush(); os.fsync(f.fileno())
print("disk UUID@384 + sig@440 written")
PY
  sync
  partprobe "$disk" 2>/dev/null || true
  partx -u "$disk" 2>/dev/null || true
  udevadm settle 2>/dev/null || sleep 1
}
mkfs_parts() {
  local p1="$1"
  [[ -n "$MKEXFATFS" ]] || die "$(L 'ingen godkänd mkfs.exfat (tool/mkfs.exfat med pinnad sha 5f69123a)' 'no approved mkfs.exfat (tool/mkfs.exfat with pinned sha 5f69123a)')"
  info "mkfs P1 exFAT $P1_LABEL $(L på on) $p1 $(L med via) $MKEXFATFS"
  info "$("$MKEXFATFS" -V 2>&1 | head -1)"
  "$MKEXFATFS" -L "$P1_LABEL" "$p1"
}

write_p2_image() {
  # skriv den pinnade P2-imagen bit-exakt till P2 och läs tillbaka förbi sidcachen
  local p2="$1" img="$PAYLOAD/norr.disk.img.xz" raw="$NORR_TMP/p2.img" psz got m path want
  psz=$(blockdev --getsize64 "$p2") || die "$(L 'kan inte läsa storleken på' 'cannot read the size of') $p2"
  [[ "$psz" == "$P2_IMAGE_BYTES" ]] || die "P2 $p2 $(L har has) $psz B, $(L väntat expected) $P2_IMAGE_BYTES"
  [[ "$(sha256sum < "$img" | awk '{print $1}')" == "$P2_IMAGE_XZ_SHA256" ]] || die "$(L 'P2-imagens xz-sha ändrades efter kontrollen' 'P2 image xz sha changed after verification')"
  xz -dc --single-stream -- "$img" > "$raw"
  [[ "$(stat -c %s "$raw")" == "$P2_IMAGE_BYTES" && "$(sha256sum < "$raw" | awk '{print $1}')" == "$P2_IMAGE_RAW_SHA256" ]] || die "$(L 'uppackad P2-image avviker från' 'unpacked P2 image differs from') ${P2_IMAGE_RAW_SHA256:0:8}"
  info "$(L 'skriver P2-image' 'writing P2 image') ${P2_IMAGE_RAW_SHA256:0:8}… → $p2"
  dd if="$raw" of="$p2" bs=1M count=32 iflag=fullblock oflag=direct conv=fsync,notrunc status=none
  blockdev --flushbufs "$p2" 2>/dev/null || true
  got=$(dd if="$p2" bs=1M count=32 iflag=direct,fullblock status=none | sha256sum | awk '{print $1}')
  [[ "$got" == "$P2_IMAGE_RAW_SHA256" ]] || die "VERIFY FAIL P2 $(L tillbakaläsning read-back) $got != $P2_IMAGE_RAW_SHA256"
  echo "VERIFY OK   P2 = ${P2_IMAGE_RAW_SHA256:0:8}… ($(L 'tillbakaläst med O_DIRECT' 'read back with O_DIRECT'), $P2_IMAGE_BYTES B)"
  bs=$(dd if="$p2" bs=512 count=1 iflag=direct status=none | od -An -tx4 -j39 -N4 --endian=little | tr -d ' \n')
  bl=$(dd if="$p2" bs=512 count=1 iflag=direct status=none | dd bs=1 skip=43 count=11 status=none)
  [[ "$bs" == "4e4f5252" && "$bs" == "$(echo "$P2_SERIAL" | tr A-F a-f)" && "$bl" == "$(printf '%-11s' "$P2_LABEL")" ]] || die "VERIFY FAIL P2 BPB serial=0x$bs $(L etikett label)='$bl' != 0x$P2_SERIAL/$P2_LABEL ($(L 'läst från disk' 'read from disk'); NorrGuard.c:251)"
  echo "VERIFY OK   P2 BPB serial=0x$bs $(L etikett label)=$P2_LABEL ($(L 'läst från disk' 'read from disk'), 0x27/0x2B)"
  # shim/mmx (och övriga P2-pinnar) kopieras UT ur den skrivna P2 med mtools och kontrolleras (ingen lös kopia i payloaden)
  if command -v mcopy >/dev/null 2>&1; then
    export MTOOLSRC="$SCRIPT_DIR/mtoolsrc"
    while IFS='=' read -r path want; do
      mcopy -n -i "$p2" "::/$path" "$NORR_TMP/m" 2>/dev/null || { echo "VERIFY FAIL $(L 'saknas i P2' 'missing in P2'): $path"; die "$(L 'kontrollen efter installation misslyckades' 'post-install verify failed')"; }
      m=$(sha256sum < "$NORR_TMP/m" | awk '{print $1}'); rm -f "$NORR_TMP/m"
      [[ "$m" == "$want" ]] && echo "VERIFY OK   $path ${want:0:8}…" || die "VERIFY FAIL $path $m != $want"
    done <<< "$P2_MEMBER_PINS"
  else
    info "$(L '(mtools saknas: medlemskontrollen hoppas över – P2 är redan bit-exakt kontrollerad mot' '(mtools missing: member check skipped – P2 is already verified bit-exact against') ${P2_IMAGE_RAW_SHA256:0:8})"
  fi
}

confirm_destructive() {
  local disk="$1" skip="$2"
  local size model usb
  size=$(lsblk -dn -o SIZE "$disk" 2>/dev/null || echo "?")
  model=$(lsblk -dn -o MODEL "$disk" 2>/dev/null || echo "?")
  usb=$(disk_usb_serial_short "$disk" || echo "(none)")
  if [[ "$NORR_LANG" == "en" ]]; then
  cat <<EOF

!!! DESTRUCTIVE WRITE !!!
  Target : $disk
  Size   : $size
  Model  : $model
  USB ser: $usb
  Layout : MBR  P1=$P1_LABEL(exFAT,0x7)  P2=$P2_LABEL(FAT16,0xEF,~32M,id=$P2_SERIAL)
  Payload: $PAYLOAD/norr.disk.img.xz (P2 image ${P2_IMAGE_RAW_SHA256:0:8}…, written bit-exact)

EOF
  else
  cat <<EOF

!!! DISKEN RADERAS !!!
  Mål     : $disk
  Storlek : $size
  Modell  : $model
  USB-nr  : $usb
  Layout  : MBR  P1=$P1_LABEL(exFAT,0x7)  P2=$P2_LABEL(FAT16,0xEF,~32M,id=$P2_SERIAL)
  Payload : $PAYLOAD/norr.disk.img.xz (P2-image ${P2_IMAGE_RAW_SHA256:0:8}…, skrivs bit-exakt)

EOF
  fi
  if [[ "$skip" == "yes" ]]; then
    info "$(L '(-y) bekräftelsen hoppas över' '(-y) confirmation skipped')"
    return 0
  fi
  read -r -p "$(L 'Skriv YES för att radera disken och installera Norrsticka: ' 'Type YES to erase and install Norrsticka: ')" ans
  [[ "$ans" == "YES" ]] || die "$(L 'avbrutet (väntade YES)' 'aborted (expected YES)')"
}

do_install() {
  local disk="$1" dry="$2" yes="$3"
  [[ -b "$disk" ]] || die "$(L 'inte en blockenhet' 'not a block device'): $disk"
  # must be whole disk, not partition
  local t
  t=$(lsblk -dn -o TYPE "$disk" 2>/dev/null || true)
  [[ "$t" == "disk" || "$t" == "loop" ]] || die "$(L 'ange hela disken (fick TYPE=$t)' 'give the whole disk (got TYPE=$t)'): $disk"

  verify_payload
  # exFAT-verktyget måste vara godkänt INNAN något skrivs
  [[ -n "$MKEXFATFS" ]] || die "$(L 'ingen godkänd mkfs.exfat (tool/mkfs.exfat med pinnad sha 5f69123a) – inget skrivet' 'no approved mkfs.exfat (tool/mkfs.exfat with pinned sha 5f69123a) – nothing written')"

  local p1 p2
  p1=$(part_name "$disk" 1)
  p2=$(part_name "$disk" 2)

  if [[ "$dry" == "yes" ]]; then
    info "DRY-RUN: $(L "skulle radera $disk, skapa MBR, mkfs exFAT $p1, skriva P2-image ${P2_IMAGE_RAW_SHA256:0:8} → $p2" "would wipe $disk, create MBR, mkfs exFAT $p1, write P2 image ${P2_IMAGE_RAW_SHA256:0:8} → $p2")"
    info "DRY-RUN: payload VERIFY PASS"
    return 0
  fi

  need_root
  confirm_destructive "$disk" "$yes"
  umount_disk_parts "$disk"
  wipefs -a "$disk" 2>/dev/null || true
  format_disk_mbr "$disk"
  wait_parts "$p1" "$p2"
  mkfs_parts "$p1"
  write_p2_image "$p2"

  # report labels
  info "--- $(L 'efter installation' 'post-install') ---"
  lsblk -o NAME,SIZE,FSTYPE,LABEL "$disk" || true
  info "Norrdisk $(L 'installation PASS på' 'install PASS on') $disk"
}

# ---- main ----
NORR_TMP=$(mktemp -d); trap 'rm -rf "$NORR_TMP"' EXIT
CMD=""
DISK=""
DRY=no
YES=no

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    -l|--list) CMD=list; shift ;;
    -i|--install)
      CMD=install; DISK="${2:-}"; [[ -n "$DISK" ]] || die "$(L '-i kräver en disk' '-i needs a disk')"
      shift 2
      ;;
    --dry-run|-n) DRY=yes; shift ;;
    -y|--yes) YES=yes; shift ;;
    --verify-payload) CMD=verify; shift ;;
    --version) echo "$VERSION"; exit 0 ;;
    --lang) shift 2 ;;
    --lang=*) shift ;;
    *) die "$(L 'okänd flagga' 'unknown option'): $1 ($(L 'se -h' 'see -h'))" ;;
  esac
done

case "${CMD:-}" in
  list) list_disks ;;
  verify) verify_payload ;;
  install) do_install "$DISK" "$DRY" "$YES" ;;
  *) usage; exit 1 ;;
esac
