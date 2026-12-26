# Norrsticka v1.0.1 - source archive

This archive contains the corresponding source for every GPL/copyleft binary shipped with Norrsticka v1.0.1
(Norrdisk.exe, Norrdisk.tar.xz and the P2 image `norr.disk.img.xz` with all its members), together with
patches, build recipes and the upstream tarballs they apply to. `SOURCE_ARCHIVE.tsv` lists every file with
its sha256, origin and purpose.

- `upstream/`: unmodified upstream source tarballs (GRUB 2.14, EDK2 edk2-stable201911, busybox, musl, exfatprogs, shim SRPMs, ...).
- Shim (`EFI/BOOT/BOOTX64.EFI`) and MokManager (`mmx64.efi`) are not built here. They are shipped unmodified from Rocky Linux 9 (shim 16.1-2.el9), signed by Microsoft. Their source, the Rocky SRPMs, is in `upstream/`. Rebuilding shim gives an unsigned file that will not start with Secure Boot on. Everything else on the stick and in the tools is built from this archive.
- `norrsticka/`: subset of the upstream base 1.1.18 (commit 6116894a) that Norrsticka derives from, repacked with renamed paths; `REPACK_MAP.upstream-base.tsv` maps every renamed/changed file to its original sha256.
- `patches/`: Norrsticka changes against the upstream sources (GRUB, EDK2, norrjump, NorrTool, busybox, squashfs-tools).
- `recipes/`: how `grubx64.efi`, `norr_x64.efi`, `norrtool_64`, `norrjump64.exe` and the tools in `norr_x86.cpio` are built; `recipes/grub/grub.cfg` is `grub/grub.cfg` on P2.
- `norrdisk/Norrdisk_src.tgz`: complete Windows source for Norrdisk.exe.
  `norrdisk/aurora-ui.patch` is applied on top of that tarball when `Norrdisk.exe` is built.
  `recipes/p2/replace_unsigned_grub_cfg.sh` replaces the unsigned `grub/grub.cfg` and the unsigned small-screen theme files under `norr/theme/` inside the embedded P2 image (`NORR_VERSION` 1.0.1). The signed EFI files are unchanged.
- `norrdisk/theme/norr_window_bg.jpg`: window background. Emil Nordlund supplied the frost photograph. The speckles sit in the lower-left of the dark plate (#16191d) and fade out, with no hard edge and no green northern-lights bands. See `norrdisk/theme/BACKGROUND.txt`. They are not the menu theme files.
- `norrdisk_linux/`: Linux installer source (`Norrdisk.sh`) and standalone packaging inputs;
  `recipes/norrdisk-linux/pack_standalone.sh` builds the one-file `Norrdisk` launcher and `Norrdisk.tar.xz`.
- `cert/`: the public Secure Boot certificate (DER and PEM) that `grubx64.efi` and `norr_x64.efi` are signed with.
- `verify/`: checksums and configuration used by the recipes.

Licence: GPL-3.0-or-later for Norrsticka's own code (see `COPYING`); upstream components keep their own licences.
Copyright lines and licence texts are unchanged (see `NOTICE`).
