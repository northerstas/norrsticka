#!/usr/bin/env python3
# Build small-screen GRUB theme variants from the existing 1280x720 frost assets.
# Output is unsigned P2 theme files only. Does not touch memdisk.tar or signed EFI.
#
# Usage:
#   python3 recipes/grub/mk_small_themes.py recipes/grub/theme_small

from __future__ import annotations

import io
import sys
import tarfile
from pathlib import Path

from PIL import Image

SIZES = ((1024, 768), (1280, 1024), (1366, 768))


def cover_resize(im: Image.Image, width: int, height: int) -> Image.Image:
    src_w, src_h = im.size
    scale = max(width / src_w, height / src_h)
    new_w = max(width, int(round(src_w * scale)))
    new_h = max(height, int(round(src_h * scale)))
    scaled = im.resize((new_w, new_h), Image.Resampling.LANCZOS)
    left = (new_w - width) // 2
    top = (new_h - height) // 2
    return scaled.crop((left, top, left + width, top + height))


def layout(width: int, height: int) -> dict[str, int]:
    # Keep the 1280x720 frost layout readable: scale x with width, pin the
    # footer near the bottom, and give the menu the leftover vertical space.
    sx = width / 1280.0
    heading_top = 81 if height <= 768 else 81 + (height - 720) // 5
    subtitle_top = heading_top + 54
    menu_top = subtitle_top + 44
    footer_top = height - 53
    timeout_top = footer_top - 29
    menu_height = max(240, timeout_top - menu_top - 12)
    menu_left = max(24, int(round(53 * sx)))
    # Keep the 1280 menu width when it still fits, so long menu texts are not clipped.
    menu_width = min(533, width - menu_left - 24)
    if width > 1280:
        menu_width = min(width - menu_left - 24, int(round(533 * sx)))
    g = {
        "term_font": 14 if width <= 1024 else 16,
        "item_font": 16 if width <= 1024 else 18,
        "item_font_sel": 18,
        "menu_left": menu_left,
        "menu_top": menu_top,
        "menu_width": menu_width,
        "menu_height": menu_height,
        "heading_left": max(32, int(round(72 * sx))),
        "heading_top": heading_top,
        "subtitle_left": max(34, int(round(75 * sx))),
        "subtitle_top": subtitle_top,
        "timeout_left": max(32, int(round(72 * sx))),
        "timeout_top": timeout_top,
        "timeout_width": min(width - 80, int(round(467 * sx))),
        "footer_left": max(24, int(round(72 * sx))),
        "footer_top": footer_top,
        "madein_left": 0,
        "madein_top": footer_top + 2,
        "item_height": 38 if width <= 1024 else 42,
        "item_padding": 6 if width <= 1024 else 8,
        "item_spacing": 8 if width <= 1024 else 10,
    }
    footer_w = 393
    madein_left = g["footer_left"] + footer_w + 12
    if madein_left + 115 > width - 8:
        madein_left = max(8, width - 115 - 8)
    g["madein_left"] = madein_left
    return g


def theme_text(width: int, height: int, lang: str) -> str:
    g = layout(width, height)
    en = lang == "en"
    subtitle = "subtitle_1280_en.png" if en else "subtitle_1280.png"
    subtitle_w = 160 if en else 154
    footer = "footer_1280_en.png" if en else "footer_1280.png"
    footer_w = 392 if en else 393
    timeout = "Automatic boot in %d s" if en else "Automatisk start om %d s"
    lang_label = "en" if en else "sv"
    item_font = g["item_font"]
    item_font_sel = g["item_font_sel"]
    term_font = g["term_font"]
    return f"""# Norrsticka theme (frost) {width}x{height}: frosted left half, aurora selection, Inter (OFL). Language: {lang_label}.
# Small-screen variant of the 1280x720 layout. Same assets, positions fitted to {width}x{height}.
title-text: ""
desktop-image: "bg_{width}x{height}.png"
desktop-color: "#16191d"
terminal-font: "Inter Regular {term_font}"
terminal-left: "{g["menu_left"]}"
terminal-top: "{g["menu_top"]}"
terminal-width: "{g["menu_width"]}"
terminal-height: "{g["menu_height"]}"
terminal-border: "0"
message-font: "Inter Regular {term_font}"
message-color: "#dfe6e9"

+ image {{
  left = {g["heading_left"]}
  top = {g["heading_top"]}
  width = 248
  height = 36
  file = "heading_1280.png"
}}

+ image {{
  left = {g["subtitle_left"]}
  top = {g["subtitle_top"]}
  width = {subtitle_w}
  height = 22
  file = "{subtitle}"
}}

+ boot_menu {{
  left = {g["menu_left"]}
  top = {g["menu_top"]}
  width = {g["menu_width"]}
  height = {g["menu_height"]}
  item_font = "Inter Regular {item_font}"
  selected_item_font = "Inter SemiBold Regular {item_font_sel}"
  item_color = "#d5dde0"
  selected_item_color = "#ffffff"
  item_height = {g["item_height"]}
  item_padding = {g["item_padding"]}
  item_spacing = {g["item_spacing"]}
  icon_width = 36
  icon_height = 36
  item_icon_space = 11
  item_pixmap_style = "item720_*.png"
  selected_item_pixmap_style = "sel720_*.png"
  scrollbar = false
}}

+ label {{
  id = "__timeout__"
  left = {g["timeout_left"]}
  top = {g["timeout_top"]}
  width = {g["timeout_width"]}
  height = 20
  text = "{timeout}"
  font = "Inter Regular 14"
  color = "#9aa7ad"
}}

+ image {{
  left = {g["footer_left"]}
  top = {g["footer_top"]}
  width = {footer_w}
  height = 20
  file = "{footer}"
}}

+ image {{
  left = {g["madein_left"]}
  top = {g["madein_top"]}
  width = 115
  height = 15
  file = "madein_1280.png"
}}
"""


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: mk_small_themes.py OUTDIR", file=sys.stderr)
        return 2
    root = Path(__file__).resolve().parent
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    with tarfile.open(root / "memdisk.tar", "r") as tar:
        bg = tar.extractfile("norr-theme/bg_1280x720.png")
        if bg is None:
            raise SystemExit("missing norr-theme/bg_1280x720.png in memdisk.tar")
        src = Image.open(io.BytesIO(bg.read())).convert("RGB")
    for width, height in SIZES:
        cover_resize(src, width, height).save(out / f"bg_{width}x{height}.png", optimize=True)
        (out / f"theme_{width}x{height}.txt").write_text(theme_text(width, height, "sv"), encoding="utf-8", newline="\n")
        (out / f"theme_{width}x{height}_en.txt").write_text(theme_text(width, height, "en"), encoding="utf-8", newline="\n")
        print(f"wrote {width}x{height}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
