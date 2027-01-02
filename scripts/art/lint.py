#!/usr/bin/env python3
"""Checks the art's sheets against the palette and against the ground
they are drawn on. Run from the repository root:

    python3 scripts/art/lint.py [ART_DIR] [--strict]
    python3 scripts/art/lint.py --report     each tile's contrast and light

Fails (exit 1) on an error:
  - a pixel of a sheet whose colour is not in the palette;
  - a swap to a ramp that is not in the palette;
  - a compiled pixel whose colour is not in the palette (other than
    where a part-transparent colour was laid over another);
  - a sheet that is not whole cells, an index naming a cell outside its
    sheet or naming one twice, a drawn cell it does not name, a field it
    does not know, a layer that does not exist;
  - a family of autotiles.txt with a tile that no sprite draws;
  - a palette.gpl that is not what the palette makes.

Reports, and fails only with --strict:
  - a tile whose silhouette contrasts too little with the ground it lies
    on (the tiles named in BACKDROPS), so that it would be lost there;
  - a tile shaded as if lit from the bottom right, not the top left.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sprites as compiler  # noqa: E402

# The ground things are seen on (the floor, rock, the caves' floor and
# grass), and how much a silhouette must differ from it in lightness
# (CIE L*, 0 to 100) to read.
BACKDROPS = ("floor", "rock", "cave", "grass")
# Rock is nearly as dark as the line about a thing (D-590), so that a small
# thing, mostly line, reads by what is within it.
MIN_CONTRAST = 14.0
# How much lighter the bottom right of a thing may be than its top left: the
# dark within a bowl is at its top.
LIT = 6
# Tiles with these tags are ground or parts of others, not seen on ground.
NOT_ON_GROUND = {"ground", "layer", "overlay"}


def lightness(color):
    """CIE L* of an sRGB colour, 0 (black) to 100 (white)."""
    def linear(c):
        c /= 255
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (linear(c) for c in color[:3])
    y = 0.2126 * r + 0.7152 * g + 0.0722 * b
    return 116 * (y ** (1 / 3) if y > 0.008856 else 7.787 * y + 16 / 116) - 16


def mean_lightness(tile):
    pixels = [p for row in tile for p in row if p[3] > 0]
    return sum(lightness(p) for p in pixels) / len(pixels)


def silhouette_contrast(tile, backdrop):
    """How well `tile`'s silhouette reads on a ground of lightness
    `backdrop`: over each pixel of its outer edge, the larger difference
    in lightness from the ground of it or of the pixel inside it (an
    outline as dark as the ground is no matter if what it outlines is
    not), on average. Part-transparent pixels, such as a shadow cast on
    the ground, are not part of the silhouette."""
    size = len(tile)
    opaque = lambda x, y: 0 <= x < size and 0 <= y < size and tile[y][x][3] == 255  # noqa: E731
    total, count = 0.0, 0
    for y in range(size):
        for x in range(size):
            if not opaque(x, y):
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                if not opaque(x + dx, y + dy):
                    inner = (x - dx, y - dy)
                    best = abs(lightness(tile[y][x]) - backdrop)
                    if opaque(*inner):
                        best = max(best, abs(lightness(tile[inner[1]][inner[0]]) - backdrop))
                    total += best
                    count += 1
    return total / count if count else 0.0


def lit_from(tile, palette):
    """How light, by the steps of their ramps (0 its shadow, 100 its
    highlight), the pixels are just inside the top and left edges of the
    silhouette, and just inside the bottom and right. Outlines aside: ink, and
    the deepest step of each ramp, which a line about a thing of it is drawn in
    (D-590). By their steps and not by how light they are, as a pale apron
    under dark hair is not lit from below."""
    light = {color: 100 * step / (len(steps) - 1)
             for steps in palette.ramps.values() for step, color in enumerate(steps) if step}
    size = len(tile)
    at = lambda x, y: light.get(tile[y][x][:3]) if 0 <= x < size and 0 <= y < size and tile[y][x][3] > 0 else None  # noqa: E731
    top_left, bottom_right = [], []
    for y in range(size):
        for x in range(size):
            own = at(x, y)
            if own is None:
                continue
            if at(x, y - 1) is None or at(x - 1, y) is None:
                top_left.append(own)
            if at(x, y + 1) is None or at(x + 1, y) is None:
                bottom_right.append(own)
    mean = lambda v: sum(v) / len(v) if v else 0.0  # noqa: E731
    return mean(top_left), mean(bottom_right)


def lint(art=compiler.ART):
    """The errors and the warnings in the art at `art`, as lists of
    strings."""
    errors, warnings = [], []
    try:
        palette, sprites = compiler.load(art)
    except compiler.ArtError as error:
        return [str(error)], []
    tiles = {}
    for name, sprite in sprites.items():
        try:
            tile = compiler.compile_sprite(sprite, sprites, palette)
        except compiler.ArtError as error:
            errors.append(str(error))
            continue
        translucent = any(0 < p[3] < 255 for pixels, _ in compiler.layers_of(sprite, sprites) for row in pixels for p in row)
        if not translucent:
            # The palette's colours, with those of the ramps derived so far
            # from the colours of looks (D-242).
            allowed = palette.colors()
            stray = {p[:3] for row in tile for p in row if p[3] == 255 and p[:3] not in allowed}
            for color in sorted(stray):
                errors.append(f"{sprite.where()}: colour #{bytes(color).hex()} is not in the palette")
        tiles[name] = (sprite, tile)
    errors += stray_pixels(sprites, palette)
    errors += stale_gpl(art)
    try:
        for family in compiler.load_families(art):
            for tile, *sources in family.tiles():
                for source in (sources[0], *sources[1]):
                    # A tile of a picture of several cells is there with it.
                    if source not in tiles and source.rsplit(".", 1)[0] not in tiles:
                        errors.append(f"{family.where}: {tile} is {source}, which no sprite draws")
    except compiler.ArtError as error:
        errors.append(str(error))
    backdrops = {name: mean_lightness(tiles[name][1]) for name in BACKDROPS if name in tiles}
    for name, (sprite, tile) in tiles.items():
        if sprite.tags & NOT_ON_GROUND:
            continue
        for ground, level in backdrops.items():
            contrast = silhouette_contrast(tile, level)
            if contrast < MIN_CONTRAST:
                warnings.append(f"{sprite.where()}: its silhouette contrasts {contrast:.0f} with {ground} (under {MIN_CONTRAST:.0f}): lost on it")
        top_left, bottom_right = lit_from(tile, palette)
        if top_left + LIT < bottom_right:
            warnings.append(f"{sprite.where()}: lighter at the bottom right ({bottom_right:.0f}) than the top left ({top_left:.0f}): the light is {palette.light}")
    return errors, warnings


def stray_pixels(sprites, palette):
    """Each colour of a sheet's pixels that is not the palette's own, once
    a sprite, at its first pixel in the sheet."""
    own, errors = palette.own(), []
    for sprite in sprites.values():
        if sprite.pixels is None:
            continue
        found = {}
        for y, row in enumerate(sprite.pixels):
            for x, p in enumerate(row):
                if p[3] and p[:3] not in own:
                    found.setdefault(p[:3], (x, y))
        column, row = sprite.cell
        for color, (x, y) in found.items():
            errors.append(f"{sprite.where()}: pixel ({x}, {y}) of cell {column} {row} is "
                          f"#{bytes(color).hex()}, which is not in the palette")
    return errors


def stale_gpl(art):
    """The palette for pixel editors, if it is missing or is not what
    the palette makes."""
    path = compiler.gpl_path(art)
    try:
        with open(path) as file:
            same = file.read() == compiler.gpl_text(art)
    except FileNotFoundError:
        same = False
    return [] if same else [f"{path} is not the palette's: run scripts/art/sprites.py --palette"]


def report(art=compiler.ART):
    """Each tile's silhouette contrast with each backdrop, and its light."""
    tiles, sprites, palette = compiler.compile_all(art)
    backdrops = {name: mean_lightness(tiles[name]) for name in BACKDROPS if name in tiles}
    print("tile".ljust(16) + "".join(name.rjust(8) for name in backdrops) + "  lit TL/BR")
    for name, tile in tiles.items():
        if sprites[name].tags & NOT_ON_GROUND:
            continue
        tl, br = lit_from(tile, palette)
        cells = "".join(f"{silhouette_contrast(tile, level):8.0f}" for level in backdrops.values())
        print(name.ljust(16) + cells + f"  {tl:.0f}/{br:.0f}")


def main(argv):
    strict = "--strict" in argv
    if "--report" in argv:
        report()
        return 0
    args = [a for a in argv[1:] if not a.startswith("--")]
    errors, warnings = lint(args[0] if args else compiler.ART)
    for line in errors:
        print(f"error: {line}")
    for line in warnings:
        print(f"warning: {line}")
    print(f"{len(errors)} errors, {len(warnings)} warnings")
    return 1 if errors or (strict and warnings) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
