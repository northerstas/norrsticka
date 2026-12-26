# Building grubx64 (unsigned) from this archive

Upstream: `upstream/grub-2.14.tar.xz` (sha256 bc8d3c73535b8838d8c8e2654d73edc4e6ae8c8acdb45d5df5dc9a1547446d43), signature `grub-2.14.tar.xz.sig`. The upstream tarball is not modified; all changes are in the patches listed in `patches/grub-2.14/series` (0001, 0002, 0003).

    tar -xJf upstream/grub-2.14.tar.xz
    cd grub-2.14
    for p in $(cat ../patches/grub-2.14/series); do git apply --whitespace=nowarn ../patches/grub-2.14/$p; done
    # or: for p in $(cat ../patches/grub-2.14/series); do patch -p1 --no-backup-if-mismatch < ../patches/grub-2.14/$p; done

Configure and build GRUB 2.14 for x86_64-efi out of tree (CFLAGS with `-ffile-prefix-map=<srcdir>/=`), then assemble grubx64.efi:

    grub-mkimage -d <install>/lib/grub/x86_64-efi -O x86_64-efi -m recipes/grub/memdisk.tar -p '(,2)/grub' \
      --disable-cli --sbat recipes/grub/sbat.csv -o grubx64.efi $(cat recipes/grub/mkimage_modules.txt)

- `mkimage_modules.txt` is the module list given to mkimage; `mkimage_modules_closure.txt` is the full set after dependencies.
  It contains no network modules: `net`, `efinet`, `tftp` and `http` are not built in. The patch removes the TFTP config lookup
  from `normal` and the network branch from `chain`, so neither depends on `net` any more.
- `memdisk.tar` is the menu theme (backgrounds, fonts, Swedish texts and `*_en` English variants). `grub.cfg` is the
  configuration that is placed on P2 as `grub/grub.cfg`.
- `grub.cfg` sets `gfxmode=1920x1200,1920x1080,1280x720,1366x768,1280x1024,1024x768,auto` so gfxterm can start on
  older GOP firmware. `gfxterm_font` is Inter Regular 14 so gfxterm still has 40 columns on small screens.
  If no graphics mode exists, the text console remains.
- `theme_small/` holds unsigned P2 variants for 1024x768, 1280x1024 and 1366x768, built from the 1280x720 assets by
  `mk_small_themes.py`. They are copied to P2 `norr/theme/`. The memdisk inside signed `grubx64.efi` is unchanged, so
  Secure Boot still uses the memdisk 1280x720 layout when the firmware mode is not 1920x1080 or 1920x1200.
- Menu language: Swedish is the default (`norr_lang=sv`); F2 or L switches to English and back (theme `*_en.txt`).
  Missing Swedish texts fall back to English.

`theme_icon_win/` holds the source and script for the Windows menu icon inside `memdisk.tar`. `cert/norrsticka_sb.cer` is also copied to the root of P2 (`NORREFI`) for enrolling in the firmware.

No signing is described here.
