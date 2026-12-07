# Norrsticka r21 - source archive

This archive contains the corresponding source for every GPL/copyleft binary shipped with Norrsticka r21
(Norrdisk.exe, Norrdisk.tar.xz and the P2 image `norr.disk.img.xz` with all its members), together with
patches, build recipes and the upstream tarballs they apply to. `SOURCE_ARCHIVE.tsv` lists every file with
its sha256, origin and purpose.

- `upstream/`: unmodified upstream source tarballs (GRUB 2.14, EDK2 edk2-stable201911, busybox, musl, exfatprogs, shim SRPMs, ...).
- `norrsticka/`: subset of the upstream base 1.1.18 (commit 6116894a) that Norrsticka derives from, repacked with renamed paths; `REPACK_MAP.upstream-base.tsv` maps every renamed/changed file to its original sha256.
- `patches/`: Norrsticka changes against the upstream sources (GRUB, EDK2, norrjump, NorrTool, busybox, squashfs-tools).
- `recipes/`: how `grubx64.efi`, `norr_x64.efi`, `norrtool_64`, `norrjump64.exe` and the tools in `norr_x86.cpio` are built; `recipes/grub/grub.cfg` is `grub/grub.cfg` on P2.
- `norrdisk/Norrdisk_src.tgz`: complete Windows source for Norrdisk.exe.
  `norrdisk/aurora-ui.patch` is applied on top of that tarball when `Norrdisk.exe` is built. It does not change the embedded disk image.
- `norrdisk_linux/`: Linux installer source (`Norrdisk.sh`) and standalone packaging inputs;
  `recipes/norrdisk-linux/pack_standalone.sh` builds the one-file `Norrdisk` launcher and `Norrdisk.tar.xz`.
- `cert/`: the public Secure Boot certificate (DER and PEM) that `grubx64.efi` and `norr_x64.efi` are signed with.
- `verify/`: checksums and configuration used by the recipes.

Licence: GPL-3.0-or-later for Norrsticka's own code (see `COPYING`); upstream components keep their own licences.
Copyright lines and licence texts are unchanged (see `NOTICE`).
