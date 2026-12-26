#!/usr/bin/env python3
"""Makes the font of the emoji: the pictures of a set, in the font Noto Color Emoji.

    font.py NOTO.ttf OUT.ttf --noto FOLDER [--fluent FOLDER] [--size PIXELS]

The folders are "3D/png/128" of Noto Emoji and "assets" of Fluent Emoji. The font has all signs and
the rules that join them, so only pictures change. Where Fluent has none (couples, families, the
newest signs) it is the one of Noto in 3D, and flags stay as they are in the font. Needs fontTools,
Pillow and pngquant.
"""
import argparse
import io
import json
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from fontTools.ttLib import TTFont
from PIL import Image, ImageStat

# Pixels of a picture. A sign in text has 15 to 50, also on a sharp screen.
SIZE = 96
# The names of the folders, in the order of the tones U+1F3FB to U+1F3FF.
TONES = ["Light", "Medium-Light", "Medium", "Medium-Dark", "Dark"]
# So that it wins against the same font from Debian, which has the version 2.
VERSION = 100
VS16 = 0xFE0F


def key(codes):
    return tuple(code for code in codes if code != VS16)


def is_flag(codes):
    """Two letters of a country, or the black flag with the letters of a region."""
    return 0x1F1E6 <= codes[0] <= 0x1F1FF or codes[-1] == 0xE007F


def tones_in(codes):
    return {code - 0x1F3FB for code in codes if 0x1F3FB <= code <= 0x1F3FF}


def is_cut_out(picture):
    """Whether what is around the sign can be seen through. In "face in clouds" it is white."""
    seen = Image.open(picture).convert("RGBA").getchannel("A")
    right, bottom = seen.width - 1, seen.height - 1
    edges = [(0, 0, 1, bottom), (right, 0, right + 1, bottom), (0, 0, right, 1), (0, bottom, right, bottom + 1)]
    return sum(ImageStat.Stat(seen.crop(edge)).mean[0] for edge in edges) < 2 * 255


def fluent_pictures(assets):
    """Each sign that Fluent has, with the file of its picture."""
    found = {}
    for about in sorted(assets.glob("*/metadata.json")):
        data = json.loads(about.read_text(encoding="utf-8"))
        for sign in data.get("unicodeSkintones") or [data["unicode"]]:
            codes = [int(code, 16) for code in sign.split()]
            tones = tones_in(codes)
            # A pair of two colours has no picture of its own.
            if len(tones) > 1:
                continue
            place = about.parent
            if "unicodeSkintones" in data:
                place /= TONES[tones.pop()] if tones else "Default"
            for picture in (place / "3D").glob("*.png"):
                if is_cut_out(picture):
                    found[key(codes)] = picture
    return found


def noto_pictures(folder):
    """The same for the pictures of Noto. Its files are named after the signs."""
    found = {}
    for picture in folder.glob("emoji_u*.png"):
        codes = key(int(code, 16) for code in picture.stem.removeprefix("emoji_u").split("_"))
        # Flags stay as they are in the font.
        if not is_flag(codes):
            found[codes] = picture
    return found


def glyphs_of(font):
    """Each sign that the font can draw, with the name of its glyph."""
    cmap = font.getBestCmap()
    signs = {(code,): name for code, name in cmap.items()}
    back = {}
    for code, name in cmap.items():
        back.setdefault(name, code)
    for lookup in font["GSUB"].table.LookupList.Lookup:
        for table in lookup.SubTable:
            for first, joined in getattr(table, "ligatures", {}).items():
                for one in joined:
                    names = [first, *one.Component]
                    if all(name in back for name in names):
                        signs[key(back[name] for name in names)] = one.LigGlyph
    return signs


def drawn(image, width, height):
    """The picture in this size, with few colours, which makes the font three times smaller."""
    image = image.convert("RGBA").resize((width, height), Image.LANCZOS)
    plain = io.BytesIO()
    image.save(plain, "PNG", optimize=True)
    small = subprocess.run(
        ["pngquant", "--speed", "1", "--strip", "-"], input=plain.getvalue(), capture_output=True, check=True
    ).stdout
    return min(small, plain.getvalue(), key=len)


def main(source, out, noto, fluent, size):
    font = TTFont(source, recalcTimestamp=False)
    signs = glyphs_of(font)
    pictures = {**noto_pictures(noto), **(fluent_pictures(fluent) if fluent else {})}
    chosen = {signs[sign]: file for sign, file in pictures.items() if sign in signs}
    glyphs = font["CBDT"].strikeData[0]
    table = font["CBLC"].strikes[0].bitmapSizeTable
    # Everything in the font is measured for pictures that are 128 high.
    scaled = lambda value: round(value * size / 128)
    width = scaled(136)

    def draw(name):
        if name in chosen:
            return name, drawn(Image.open(chosen[name]), size, size)
        return name, drawn(Image.open(io.BytesIO(glyphs[name].imageData)), width, size)

    with ThreadPoolExecutor() as workers:
        done = dict(workers.map(draw, list(glyphs)))
    for name, data in done.items():
        # A glyph is only read when it is asked for something, and that would undo a picture set before.
        metrics = glyphs[name].metrics
        glyphs[name].imageData = data
        metrics.height = size
        metrics.width = size if name in chosen else width
        metrics.BearingX = (width - metrics.width) // 2
        metrics.BearingY = scaled(metrics.BearingY)
        metrics.Advance = width
    table.ppemX = table.ppemY = scaled(table.ppemX)
    for line in (table.hori, table.vert):
        line.ascender, line.descender, line.widthMax = map(scaled, (line.ascender, line.descender, line.widthMax))

    font["head"].fontRevision = VERSION
    old = font["name"].getDebugName(5)
    font["name"].setName(f"Version {VERSION}.0; {old}", 5, 3, 1, 0x409)
    font["name"].setName(f"{font['name'].getDebugName(0)} Pictures of Fluent Emoji: Copyright (c) Microsoft Corporation, MIT License.", 0, 3, 1, 0x409)
    font.save(out)
    print(f"{len(chosen)} pictures of {len(done)} are new, {Path(out).stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    words = argparse.ArgumentParser(description=__doc__)
    words.add_argument("source")
    words.add_argument("out")
    words.add_argument("--noto", type=Path, required=True)
    words.add_argument("--fluent", type=Path)
    words.add_argument("--size", type=int, default=SIZE)
    main(**vars(words.parse_args()))
