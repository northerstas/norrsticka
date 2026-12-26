# Small-screen GRUB themes for P2

Unsigned theme files for `norr/theme/` on P2. Built from `../memdisk.tar` (`norr-theme/bg_1280x720.png` and the 1280 px labels) by `../mk_small_themes.py`.

Sizes: 1024x768, 1280x1024, 1366x768. Each size has `theme_WxH.txt` (Swedish) and `theme_WxH_en.txt` (English) so F2/L can switch language.

These files are not inside `memdisk.tar` and not inside signed `grubx64.efi`. With Secure Boot on, GRUB uses the memdisk theme; a mode other than 1920x1080, 1920x1200 or 1280x720 then uses the 1280x720 layout.
