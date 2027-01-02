#!/usr/bin/env python3
"""Previews of the art, to look at while drawing: render, then open the
PNG. Run from the repository root.

    python3 scripts/art/preview.py contact              the tiles, enlarged, named
    python3 scripts/art/preview.py contact NAME ...     a few of them closer (focus.png)
    python3 scripts/art/preview.py ground               every ground tile, by its sides
    python3 scripts/art/preview.py old NAME ...         tiles of the live atlas, enlarged
    python3 scripts/art/preview.py compare              the live atlas's tile beside the art's
    python3 scripts/art/preview.py scene                the mock scene as the game draws it,
                                                        from the art and from the live atlas
    python3 scripts/art/preview.py sheets               each sheet as it is, enlarged, its
                                                        cells named (sheets/NAME.png)
    python3 scripts/art/preview.py all                  all of the above

Images go to OUT (the scratchpad's art folder, or $ART_OUT)."""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pngio  # noqa: E402
import sprites as compiler  # noqa: E402

OUT = os.environ.get("ART_OUT", compiler.OUT)
ATLAS = "packages/games/colony/data/tilesets/colony.ron"
SCENE = os.path.join(compiler.ART, "scene.txt")
CLEAR = (0, 0, 0, 0)

# Background and grid of the sheets: a dark checker, so that clear pixels
# read as clear.
CHECK = ((38, 38, 46, 255), (46, 46, 56, 255))
GRID = (90, 90, 110, 255)
LABEL = (230, 230, 220, 255)
LABEL_BG = (20, 20, 26, 255)

# A 3 by 5 pixel font for tile names.
FONT = {
    "A": "010101111101101", "B": "110101110101110", "C": "011100100100011", "D": "110101101101110",
    "E": "111100110100111", "F": "111100110100100", "G": "011100101101011", "H": "101101111101101",
    "I": "111010010010111", "J": "001001001101010", "K": "101101110101101", "L": "100100100100111",
    "M": "101111111101101", "N": "110101101101101", "O": "010101101101010", "P": "110101110100100",
    "Q": "010101101110011", "R": "110101110101101", "S": "011100010001110", "T": "111010010010010",
    "U": "101101101101111", "V": "101101101101010", "W": "101101111111101", "X": "101101010101101",
    "Y": "101101010010010", "Z": "111001010100111", "0": "111101101101111", "1": "010110010010111",
    "2": "110001010100111", "3": "110001010001110", "4": "101101111001001", "5": "111100110001110",
    "6": "011100111101111", "7": "111001010010010", "8": "111101111101111", "9": "111101111001110",
    "-": "000000111000000", ".": "000000000000010", " ": "000000000000000", "/": "001001010100100",
    ">": "100010001010100",
}


def blank(width, height, color=CLEAR):
    return [[color] * width for _ in range(height)]


def checker(width, height, cell=8):
    return [[CHECK[((x // cell) + (y // cell)) % 2] for x in range(width)] for y in range(height)]


def paste(dest, tile, ox, oy, scale=1):
    """`tile` drawn over `dest` at `(ox, oy)`, each pixel `scale` a side;
    what falls outside `dest` is left out."""
    for y, row in enumerate(tile):
        for x, p in enumerate(row):
            if p[3] == 0:
                continue
            for dy in range(scale):
                Y = oy + y * scale + dy
                if not 0 <= Y < len(dest):
                    continue
                line = dest[Y]
                for dx in range(scale):
                    X = ox + x * scale + dx
                    if 0 <= X < len(line):
                        line[X] = compiler.over(p, line[X])


def text(dest, words, ox, oy, color=LABEL, scale=1):
    """`words` in the tiny font at `(ox, oy)`; its width."""
    x = ox
    for char in words.upper():
        bits = FONT.get(char, FONT["."])
        for i, bit in enumerate(bits):
            if bit == "1":
                for dy in range(scale):
                    for dx in range(scale):
                        dest[oy + (i // 3) * scale + dy][x + (i % 3) * scale + dx] = color
        x += 4 * scale
    return x - ox


def text_width(words, scale=1):
    return len(words) * 4 * scale


def enlarged(tile, scale):
    return [[p for p in row for _ in range(scale)] for row in tile for _ in range(scale)]


# ---- The live atlas --------------------------------------------------------------

def load_atlas(ron=ATLAS):
    """The tiles of a tileset by name, read from its RON index and PNG."""
    with open(ron) as file:
        index = file.read()
    size = int(re.search(r"tile_size:\s*(\d+)", index).group(1))
    columns = int(re.search(r"columns:\s*(\d+)", index).group(1))
    image = re.search(r'image:\s*"([^"]+)"', index).group(1)
    rows = pngio.read(os.path.join(os.path.dirname(ron), image))
    # A tile with a `cell` is drawn from that one's (D-243).
    entries = re.findall(r'\(name:\s*"([^"]+)"[^\n]*?(?:cell:\s*Some\((\d+)\))?\),?\n', index)
    tiles = {}
    for i, (name, cell) in enumerate(entries):
        i = int(cell) if cell else i
        ox, oy = (i % columns) * size, (i // columns) * size
        tiles[name] = [rows[oy + y][ox:ox + size] for y in range(size)]
    return tiles


# ---- Sheets ------------------------------------------------------------------

def sheet(entries, scale=6, columns=6, title=None):
    """A contact sheet: each entry a (label, [tiles]) shown enlarged at
    `scale` on a checker, side by side, a grid round each, the label under
    it. Tiles of 16 are shown in the middle of a 32 tile, as in the game;
    a picture of several cells (a workshop's) whole, each box as large as
    the largest."""
    px = max([32] + [max(len(t), len(t[0])) for _, tiles in entries for t in tiles if t is not None])
    cell = px * scale
    group = max(len(tiles) for _, tiles in entries)
    gap, label_h, pad = 4, 10, 8
    box_w = group * cell + (group - 1) * gap
    width = pad + columns * (box_w + pad)
    head = 16 if title else 0
    rows_n = (len(entries) + columns - 1) // columns
    height = head + pad + rows_n * (cell + label_h + pad)
    img = blank(width, height, LABEL_BG)
    if title:
        text(img, title, pad, 4, scale=2)
    for i, (label, tiles) in enumerate(entries):
        ox = pad + (i % columns) * (box_w + pad)
        oy = head + pad + (i // columns) * (cell + label_h + pad)
        for j, tile in enumerate(tiles):
            x0 = ox + j * (cell + gap)
            back = checker(cell, cell, 4 * scale)
            for y in range(cell):
                img[oy + y][x0:x0 + cell] = back[y]
            if tile is not None:
                paste(img, compiler.placed(tile) if len(tile) <= 32 else tile, x0, oy, scale)
            else:
                text(img, "NONE", x0 + 4, oy + 4)
            # The grid: a line every 16 pixels of the tile, the 32 tile's edge.
            for k in range(0, px + 1, 16):
                for y in range(cell):
                    img[oy + y][min(x0 + k * scale, x0 + cell - 1)] = GRID
                for x in range(cell):
                    img[min(oy + k * scale, oy + cell - 1)][x0 + x] = GRID
        text(img, label[: box_w // 4], ox, oy + cell + 3)
    return img


# ---- The mock scene -----------------------------------------------------------

def load_scene(path=SCENE):
    """The scene: its floor (family and the characters that set its mask,
    or None), what is laid over its ground (family, the characters it is laid
    on, and those that set its mask), its key (char -> (tile, the characters that set its mask,
    or None for a single tile)), and its ground and things as rows of
    characters."""
    floor, laid, key, layers, current = None, [], {}, {"ground": [], "things": []}, None
    with open(path) as file:
        for line in file:
            line = line.rstrip("\n")
            stripped = line.strip()
            if not stripped or stripped.startswith("//"):
                continue
            if stripped.startswith("floor:"):
                family, joins = stripped.split(":", 1)[1].split()
                floor = (family, joins)
            elif stripped.startswith("over:"):
                laid.append(tuple(stripped.split(":", 1)[1].split()))
            elif stripped in ("key:", "ground:", "things:"):
                current = stripped[:-1]
            elif current == "key":
                char, tile, *joins = stripped.split()
                key[char] = (tile, joins[0] if joins else None)
            else:
                layers[current].append(line)
    return floor, laid, key, layers["ground"], layers["things"]


def mask_of(grid, x, y, joins):
    """The cell's mask as the renderer makes it (D-147): north 1, east 2,
    south 4, west 8, for each neighbour that is one of the characters
    `joins`; past the edge of the grid, set."""
    mask = 0
    for bit, (dx, dy) in zip(compiler.BITS, ((0, -1), (1, 0), (0, 1), (-1, 0))):
        X, Y = x + dx, y + dy
        inside = 0 <= Y < len(grid) and 0 <= X < len(grid[Y])
        if not inside or grid[Y][X] in joins:
            mask |= bit
    return mask


def family_tile(tiles, family, grid, x, y, joins):
    """The name of the tile of `family` for the cell, as the renderer
    picks it: `{family}-{mask}-{variant}`, its variant its place in a
    square of as many cells a side as the family has periods."""
    variants = sum(1 for name in tiles if name.startswith(f"{family}-0-"))
    period = max(1, round(variants ** 0.5))
    # One alike whatever is beside it has tiles for the mask 0 alone.
    mask = mask_of(grid, x, y, joins) if f"{family}-15-0" in tiles else 0
    return f"{family}-{mask}-{(x % period) + (y % period) * period}"


def depth_sorted(cells):
    """Things to draw, `(x, y, name)`, back to front: by the row they
    stand on, then from left to right, so that what stands nearer the
    viewer is drawn over what stands behind it."""
    return sorted(cells, key=lambda c: (c[1], c[0]))


def scene(tiles, scale=2, path=SCENE):
    """The scene drawn with `tiles` (the atlas's names) as the game draws
    it: the floor under all, the ground, then the things back to front."""
    floor, laid, key, ground, things = load_scene(path)
    h, w = len(ground), max(len(r) for r in ground)
    img = blank(w * 32, h * 32, (0, 0, 0, 255))
    missing = set()

    def draw(name, x, y):
        tile = tiles.get(name)
        if tile is None and f"{name}.0" in tiles:
            # A picture of several cells (a workshop of 3 by 3) by its
            # cells' tiles, `NAME.0` at the top left, centred on its own.
            count = sum(1 for k in range(64) if f"{name}.{k}" in tiles)
            side = max(1, round(count ** 0.5))
            for k in range(count):
                draw(f"{name}.{k}", x - side // 2 + k % side, y - side // 2 + k // side)
            return
        if tile is None:
            missing.add(name)
            return
        paste(img, compiler.placed(tile), x * 32, y * 32)

    for y, row in enumerate(ground):
        for x, char in enumerate(row):
            if floor:
                draw(family_tile(tiles, floor[0], ground, x, y, floor[1]), x, y)
            if char in key:
                tile, joins = key[char]
                draw(family_tile(tiles, tile, ground, x, y, joins) if joins else tile, x, y)
            for family, on, joins in laid:
                if char in on:
                    draw(family_tile(tiles, family, ground, x, y, joins), x, y)
    cells = [(x, y, key[c][0]) for y, row in enumerate(things) for x, c in enumerate(row) if c in key]
    for x, y, name in depth_sorted(cells):
        draw(name, x, y)
    if missing:
        print(f"scene: no tile for {sorted(missing)}", file=sys.stderr)
    return enlarged(img, scale)


def side_by_side(labelled, pad=16, scale=3):
    """Images side by side, each with its label over it."""
    head = 5 * scale + 10
    width = pad + sum(len(img[0]) + pad for _, img in labelled)
    height = head + pad + max(len(img) for _, img in labelled)
    out = blank(width, height, LABEL_BG)
    x = pad
    for label, img in labelled:
        text(out, label, x, pad // 2, scale=scale)
        paste(out, img, x, head + pad // 2)
        x += len(img[0]) + pad
    return out


def art_tiles():
    """The atlas's tiles as the art draws them now: its sprites' and its
    families'."""
    drawn, families = compiler.atlas_tiles()
    return {**drawn, **families}


# ---- Commands ----------------------------------------------------------------

def save(name, img):
    path = os.path.join(OUT, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    pngio.write(path, img)
    print(path)


def contact(names=None):
    tiles, sprites, _ = compiler.compile_all()
    if names:
        # A few tiles, to look at closely while drawing them.
        save("focus.png", sheet([(n, [tiles[n]]) for n in names], scale=8, columns=min(len(names), 4)))
        return
    # A ground tile with sides is in the ground sheet.
    shown = {n: t for n, t in tiles.items() if "ground" not in sprites[n].tags or sprites[n].pixels is not None}
    save("contact.png", sheet([(n, [t]) for n, t in shown.items()], scale=4, columns=8,
                              title=f"{len(shown)} of {len(tiles)} tiles from the sheets"))


def ground():
    tiles, sprites, _ = compiler.compile_all()
    save("ground.png", sheet([(n, [t]) for n, t in tiles.items() if "ground" in sprites[n].tags],
                             scale=3, columns=10, title="ground by open sides"))


def old(names):
    atlas = load_atlas()
    save("old.png", sheet([(n, [atlas.get(n)]) for n in names], scale=6, columns=6))


def compare():
    """The live atlas's tile beside the art's for every tile the art
    draws that names the tile it replaces (`old:`, by default its own
    name) if the live atlas has it: run it before tileset.py to see what
    a change of the art will do to the atlas."""
    tiles, sprites, _ = compiler.compile_all()
    atlas = load_atlas()
    entries = []
    for name in tiles:
        was = sprites[name].old or name
        if was != "none" and was in atlas:
            entries.append((f"{name}" if was == name else f"{was} > {name}", [atlas[was], tiles[name]]))
    save("before-after.png", sheet(entries, scale=4, columns=4, title="live atlas / art"))


def sheet_image(path, index, scale=None):
    """The sheet at `path` as it is, enlarged so that each cell is 128
    pixels, on a checker, a grid round each cell and under each the name
    of its sprite, as its index names it."""
    with open(index) as file:
        size, entries = compiler.parse_index(index, file.read())
    scale = scale or 128 // size
    rows = pngio.read(path)
    columns, count = len(rows[0]) // size, len(rows) // size
    names = {s.cell: s.name for s in entries if s.cell is not None}
    cell, label_h = size * scale, 10
    img = blank(columns * cell + 1, count * (cell + label_h) + 1, LABEL_BG)
    for r in range(count):
        for c in range(columns):
            ox, oy = c * cell, r * (cell + label_h)
            back = checker(cell, cell, 4 * scale)
            for y in range(cell):
                img[oy + y][ox:ox + cell] = back[y]
            paste(img, [line[c * size:(c + 1) * size] for line in rows[r * size:(r + 1) * size]], ox, oy, scale)
            for k in range(cell + 1):
                img[oy + k if k < cell else oy + cell - 1][ox] = GRID
                img[oy][ox + k if k < cell else ox + cell - 1] = GRID
            text(img, names.get((c, r), "")[: cell // 4 - 1], ox + 2, oy + cell + 3)
    return img


def sheets():
    """Each sheet of the art as it is, enlarged, in OUT/sheets."""
    for path, index in compiler.sheets(compiler.ART):
        save(os.path.join("sheets", os.path.basename(path)), sheet_image(path, index))


def scenes():
    art = scene(art_tiles())
    save("scene.png", art)
    save("scene-compare.png", side_by_side([("art", art), ("live atlas", scene(load_atlas()))]))


def main(argv):
    command, args = (argv[1], argv[2:]) if len(argv) > 1 else ("all", [])
    try:
        if command == "contact":
            contact(args or None)
        elif command == "old":
            old(args)
        elif command == "compare":
            compare()
        elif command == "ground":
            ground()
        elif command == "scene":
            scenes()
        elif command == "sheets":
            sheets()
        elif command == "all":
            contact()
            ground()
            compare()
            scenes()
            sheets()
        else:
            print(__doc__)
            return 2
    except compiler.ArtError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
