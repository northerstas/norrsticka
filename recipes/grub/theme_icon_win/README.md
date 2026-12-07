# Windows icon of the menu theme (norr-theme/icons/os_windows.png)

- `norr_win_icon_v3.jpg` (sha256 6514604ac4461edcd3d61529291254c9dfade7b7e5cecb0cafbaba122895abf3): the drawing ("Win" with USB sticks as the outer legs of the W, in the style of the Norrsticka N logo). Own artwork, no Microsoft logo.
- `mk_winicon_v3.py`: removes the rounded background tile by colour key (soft threshold, no halo), crops to W+in, thickens the white outline by about 0.35 px for 36 px, and downsamples with Lanczos to 36x36 RGBA. Run it in the same directory (needs numpy, scipy, Pillow).
- `os_windows.png` (sha256 fa85cb61bcd197c038989abf6c84fdb8632ab98f4fb5cf48ce59064e7f866bb0): the result. It is the only change to the memdisk theme in this release; `../memdisk.tar` contains it as `norr-theme/icons/os_windows.png`.
