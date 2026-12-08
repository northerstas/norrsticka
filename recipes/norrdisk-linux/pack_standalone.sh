#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Build a self-contained Linux Norrdisk launcher + Norrdisk.tar.xz.
# Usage:
#   ./recipes/norrdisk-linux/pack_standalone.sh \
#     --payload /path/to/norr.disk.img.xz \
#     --mkfs /path/to/mkfs.exfat \
#     --outdir /path/to/work/linux-standalone
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PAYLOAD_XZ=""
MKFS=""
OUTDIR=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --payload) PAYLOAD_XZ="${2:-}"; shift 2 ;;
    --mkfs) MKFS="${2:-}"; shift 2 ;;
    --outdir) OUTDIR="${2:-}"; shift 2 ;;
    -h|--help)
      echo "Usage: $0 --payload FILE --mkfs FILE --outdir DIR"
      exit 0
      ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
done

[[ -n "$PAYLOAD_XZ" && -f "$PAYLOAD_XZ" ]] || { echo "need --payload" >&2; exit 1; }
[[ -n "$MKFS" && -f "$MKFS" ]] || { echo "need --mkfs" >&2; exit 1; }
[[ -n "$OUTDIR" ]] || { echo "need --outdir" >&2; exit 1; }

P2_IMAGE_XZ_SHA256="dc6c69c4d55ff1e0b021ab9c9f3d75ed1a324c82d73ac0de40133fb18f5d8c57"
TOOL_MKFS_EXFAT_SHA256="5f69123a1500cf96ea1ac2e0db8b0ecff15c9de2a69d11f557b6e07cdc196c37"

got_payload="$(sha256sum < "$PAYLOAD_XZ" | awk '{print $1}')"
got_mkfs="$(sha256sum < "$MKFS" | awk '{print $1}')"
[[ "$got_payload" == "$P2_IMAGE_XZ_SHA256" ]] || { echo "payload sha mismatch: $got_payload" >&2; exit 1; }
[[ "$got_mkfs" == "$TOOL_MKFS_EXFAT_SHA256" ]] || { echo "mkfs sha mismatch: $got_mkfs" >&2; exit 1; }

STAGE="$(mktemp -d)"
ARCHIVE="$(mktemp)"
trap 'rm -rf "$STAGE" "$ARCHIVE"' EXIT

mkdir -p "$STAGE/payload" "$STAGE/tool" "$STAGE/licenses"
cp -a "$ROOT/norrdisk_linux/Norrdisk.sh" "$STAGE/Norrdisk.sh"
cp -a "$ROOT/norrdisk_linux/mtoolsrc" "$STAGE/mtoolsrc"
cp -a "$ROOT/norrdisk_linux/licenses/." "$STAGE/licenses/"
cp -a "$PAYLOAD_XZ" "$STAGE/payload/norr.disk.img.xz"
cp -a "$MKFS" "$STAGE/tool/mkfs.exfat"
chmod 0755 "$STAGE/Norrdisk.sh" "$STAGE/tool/mkfs.exfat"

tar -C "$STAGE" -cJf "$ARCHIVE" \
  Norrdisk.sh mtoolsrc payload tool licenses

mkdir -p "$OUTDIR"
LAUNCHER="$OUTDIR/Norrdisk"
{
  cat <<'EOF'
#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Norrdisk — self-contained Linux launcher for Norrsticka.
# Copyright (C) 2026 Emil (Norrsticka)
#
# This program is free software: you can redistribute it and/or modify it under
# the terms of the GNU General Public License as published by the Free Software
# Foundation, either version 3 of the License, or (at your option) any later
# version.
#
# One-file launcher: works from any cwd. Runtime files are embedded below and
# extracted to a temporary directory for each run.
set -euo pipefail

norr_resolve_self() {
  local src="${BASH_SOURCE[0]}"
  local dir
  while [[ -L "$src" ]]; do
    dir="$(cd -P "$(dirname "$src")" && pwd)"
    src="$(readlink "$src")"
    [[ "$src" == /* ]] || src="$dir/$src"
  done
  cd -P "$(dirname "$src")" && printf '%s/%s\n' "$(pwd)" "$(basename "$src")"
}

SELF="$(norr_resolve_self)"
MARKER_LINE="$(awk '/^__NORRDISK_ARCHIVE__$/ { print NR; exit }' "$SELF")"
[[ -n "${MARKER_LINE:-}" ]] || { echo "ERROR: embedded archive marker missing" >&2; exit 1; }

WORKDIR="$(mktemp -d "${TMPDIR:-/tmp}/norrdisk.XXXXXX")"
cleanup() { rm -rf "$WORKDIR"; }
trap cleanup EXIT

# Skip the launcher script lines and unpack the embedded tar.xz payload.
tail -n +"$((MARKER_LINE + 1))" "$SELF" | tar -xJ -C "$WORKDIR"

[[ -x "$WORKDIR/Norrdisk.sh" ]] || chmod +x "$WORKDIR/Norrdisk.sh"
[[ -x "$WORKDIR/tool/mkfs.exfat" ]] || chmod +x "$WORKDIR/tool/mkfs.exfat"

# Hand off to the real installer; keep temp dir until it exits.
bash "$WORKDIR/Norrdisk.sh" "$@"
exit $?

__NORRDISK_ARCHIVE__
EOF
  cat "$ARCHIVE"
} > "$LAUNCHER"
chmod 0755 "$LAUNCHER"

# Release tarball: one launcher + short README (user flow = unpack + run).
REL="$OUTDIR/Norrdisk_linux_root"
rm -rf "$REL"
mkdir -p "$REL"
cp -a "$LAUNCHER" "$REL/Norrdisk"
cp -a "$ROOT/norrdisk_linux/README.md" "$REL/README.md"
tar -C "$REL" -cJf "$OUTDIR/Norrdisk.tar.xz" Norrdisk README.md

echo "OK launcher: $LAUNCHER"
echo "OK tarball : $OUTDIR/Norrdisk.tar.xz"
sha256sum "$LAUNCHER" "$OUTDIR/Norrdisk.tar.xz"
