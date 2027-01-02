#!/usr/bin/env python3
"""Cuts a font down to the letters the languages of the games need (D-713).

    python3 scripts/letters.py NotoSansKR[wght].ttf

gathers every character of the files in `packages/games/*/data/lang`, leaves out those the
app's other fonts have, and writes the rest of the font named as `languages.ttf` beside
them, one weight of it, without what is for print or for a smaller screen. Run it again
after a language has got a letter it had not; `cargo test -p antwika-shell --test tongue`
says when. The font is the one of Google Fonts, `ofl/notosanskr`, under the licence kept
beside it; for a language it has no letters for, name more fonts, the first that has a
letter the one it is of. Needs fontTools (`pip install fonttools`, or its wheel in
PYTHONPATH).
"""

import pathlib
import sys
import tempfile

from fontTools import merge, subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = pathlib.Path(__file__).resolve().parent.parent
FONTS = ROOT / "packages/adapters/render-wgpu/fonts"
OWN = ["mplus-1-code.ttf", "fira-code.ttf", "noto-sans-symbols-2.ttf"]
# As heavy as the letters of M PLUS 1 Code are there.
WEIGHT = 620


def cut(path, letters):
    font = TTFont(path, recalcTimestamp=False)
    letters &= set(font.getBestCmap())
    if "fvar" in font:
        font = instancer.instantiateVariableFont(font, {"wght": WEIGHT})
    options = subset.Options(hinting=False, layout_features=[], name_IDs=[0, 1, 2, 13, 14])
    options.drop_tables += ["GSUB", "GPOS", "GDEF", "BASE", "STAT", "vhea", "vmtx", "VORG"]
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=letters)
    cutter.subset(font)
    return font, letters


def main(paths):
    files = sorted((ROOT / "packages/games").glob("*/data/lang/*.ron"))
    wanted = {ord(it) for file in files for it in file.read_text() if not it.isspace()}
    for own in OWN:
        wanted -= set(TTFont(FONTS / own).getBestCmap())
    out = FONTS / "languages.ttf"
    parts = []
    with tempfile.TemporaryDirectory() as folder:
        for path in paths:
            font, had = cut(path, set(wanted))
            wanted -= had
            parts.append(f"{folder}/{len(parts)}.ttf")
            font.save(parts[-1])
        font = TTFont(parts[0]) if len(parts) == 1 else merge.Merger().merge(parts)
        font.save(out)
    size = out.stat().st_size
    print(f"{len(font.getBestCmap())} letters, {size} bytes in {out.relative_to(ROOT)}")
    if wanted:
        sys.exit("no font has: " + "".join(map(chr, sorted(wanted))))


main(sys.argv[1:] or sys.exit(__doc__))
