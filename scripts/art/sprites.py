#!/usr/bin/env python3
"""Compiles the art, drawn as PNG sheets in data, into tiles.

The art lives in a folder (for the colony, packages/games/colony/data/art):
`palette.txt`, the shared palette of named ramps, and any number of sheets,
each a family of sprites: a PNG of cells of one size, 16 or 32 pixels a
side, and beside it a text index of the same name that names its cells and
says what is not pixels (D-244). See scripts/art/README.md. In short:

    ores.png            the pixels: each a colour of the palette, at any
                        opacity (`ink` at 40% for a shadow); alpha 0 is clear
    ores.txt:
      size: 16                      the cells' size
      olump 0 0                     a sprite with the pixels of a cell,
        tags: layer                 by column and row; a part of others
      copper-ore                    a sprite drawn from layers alone
        tags: item
        from: olump ofleck[gold=copper]   layers, bottom first, under the
                                    cell's pixels; each may swap ramps of
                                    its own
        swap: stone=rust            every pixel of a step of `stone`, in
                                    the cell and the layers, takes that
                                    step of `rust`
      rock 0 0
        sides: s=face-s n=edge-n    a tile for each set of sides, `rock-n`,
                                    `rock-s`, `rock-ns`: the sprite with those
                                    sides' layers over it, in this order
      tin-bar
        from: look-bar
        swap: main=#bec3c8          a ramp derived from a colour by the
                                    palette's `derive:` (D-242)
      forge 0 0
        span: 3 3                   a picture of 3 by 3 cells from cell
                                    (0, 0): its tiles are `forge.0` to
                                    `forge.8`, across then down

A pixel's colour names its ramp and step, as no colour is in the palette
twice; so the shapes drawn in stand-in ramps (`main`, `accent`, `stone`,
`gold`) are recoloured by swapping those ramps. `--palette` writes the
palette as `palette.gpl`, for pixel editors to load.

The folder's `looks.txt` names content files whose entries with a `look:
("SHAPE", (R, G, B), (R, G, B))` are drawn as sprites of their own: the
sprite `look-SHAPE` with `main` and `accent` swapped for the ramps derived
from the two colours, unless a sprite of the entry's name draws it; a line
`from FILE as workshop-{shape}` draws that file's looks by another sprite
(D-243).

The folder's `autotiles.txt` says which of these tiles draw the families
the renderer picks by their neighbours, `{family}-{mask}-{variant}`
(D-147); `atlas_tiles` gives both, at 32 pixels, for scripts/tileset.py,
which draws every tile the art draws from it (D-241).

Run from the repository root to write the compiled tiles as an atlas, to
look at, or with `--palette` to write the palette for pixel editors:

    python3 scripts/art/sprites.py [ART_DIR] [OUT_DIR]
    python3 scripts/art/sprites.py --palette [ART_DIR]
"""
import colorsys
import math
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pngio  # noqa: E402

ART = "packages/games/colony/data/art"
OUT = "/tmp/claude-1000/s/969177020556/scratchpad/art"
CLEAR = (0, 0, 0, 0)
SIZES = (16, 32)
# A tile's sides, in the order its name lists them: `rock-ns`.
SIDES = "nesw"
# How many steps a ramp has, shadow to highlight.
MIN_STEPS, MAX_STEPS = 3, 5


class ArtError(Exception):
    """A mistake in the art's data, with the file and line it is on."""


# ---- The palette --------------------------------------------------------------

def hexc(text):
    text = text.lstrip("#")
    if not re.fullmatch(r"[0-9a-fA-F]{6}", text):
        raise ValueError(f"not a colour: {text}")
    return tuple(int(text[i:i + 2], 16) for i in (0, 2, 4))


class Derive:
    """How a ramp is derived from one colour, `#rrggbb` (a thing's material,
    as its content's look gives it): for each step, shadow first, how far
    its lightness moves toward black (negative) or white (positive), in
    percent; how many degrees its hue turns toward `cool` (negative) or
    `warm` (positive); and how much saturation, in percent, it gains or
    loses. The step that moves none of these is the colour itself. A grey,
    which has no hue to turn, takes the hue it would turn toward."""

    # Below this saturation a colour is a grey (HLS, 0 to 1).
    GREY = 0.08

    def __init__(self, light, hue, saturation, cool, warm):
        if not len(light) == len(hue) == len(saturation):
            raise ValueError("derive: light, hue and saturation have a value for each step")
        if not MIN_STEPS <= len(light) <= MAX_STEPS:
            raise ValueError(f"derive: a ramp has {MIN_STEPS} to {MAX_STEPS} steps, not {len(light)}")
        self.light, self.hue, self.saturation, self.cool, self.warm = light, hue, saturation, cool, warm

    def ramp(self, color):
        """The ramp derived from `color`, an RGB triple, shadow first."""
        h, l, s = colorsys.rgb_to_hls(*(c / 255 for c in color))
        steps = []
        for dl, dh, ds in zip(self.light, self.hue, self.saturation):
            lit = l + (1 - l) * dl / 100 if dl > 0 else l * (1 + dl / 100)
            target = (self.warm if dh > 0 else self.cool) / 360
            if s < self.GREY:
                hue = target if dh else h
            else:
                arc = (target - h + 0.5) % 1 - 0.5
                hue = (h + math.copysign(min(abs(dh) / 360, abs(arc)), arc)) % 1
            sat = min(1.0, max(0.0, s + ds / 100))
            steps.append(tuple(round(c * 255) for c in colorsys.hls_to_rgb(hue, min(1.0, max(0.0, lit)), sat)))
        return steps


class Palette:
    """Named ramps of colours, shadow first, and single named colours
    (the outline's, `ink`, among them); the direction of the light; and
    how a ramp is derived from a single colour, if it is."""

    def __init__(self, ramps, singles, light, path="<palette>", derive=None):
        self.ramps, self.singles, self.light, self.path = ramps, singles, light, path
        self.derive = derive
        # The ramp and step of each of the palette's own colours.
        self.home = self.own()

    def colors(self):
        """Every colour in the palette, those of the ramps derived so far
        among them."""
        found = {c for ramp in self.ramps.values() for c in ramp}
        return found | set(self.singles.values())

    def steps(self, ramp):
        """The steps of the ramp named `ramp`: one of the palette's, or,
        for `#rrggbb`, the ramp the palette's `derive:` makes of that
        colour (D-242)."""
        if ramp not in self.ramps and ramp.startswith("#"):
            if self.derive is None:
                raise KeyError(f"no `derive:` in the palette to make a ramp of {ramp}")
            try:
                color = hexc(ramp)
            except ValueError as error:
                raise KeyError(str(error)) from None
            self.ramps[ramp] = self.derive.ramp(color)
        if ramp not in self.ramps:
            raise KeyError(f"no ramp named {ramp!r}")
        return self.ramps[ramp]

    def own(self):
        """Each colour the palette itself names (not a derived ramp's), as
        RGB, with the ramp and the step it is, or the single colour's name
        and None."""
        found = {}
        for ramp, steps in self.ramps.items():
            if not ramp.startswith("#"):
                for step, color in enumerate(steps):
                    found.setdefault(color, (ramp, step))
        for name, color in self.singles.items():
            found.setdefault(color, (name, None))
        return found

    def recoloured(self, color, swaps):
        """`color`, RGBA, recoloured by `swaps`: a step of a ramp swapped
        for another moves to the same place along the other, if their
        lengths differ, and keeps its opacity. A pixel's colour names its
        ramp, as no colour is in two (`load_palette`)."""
        ramp, index = self.home.get(color[:3], (None, None)) if swaps else (None, None)
        if index is None:
            return color
        seen = {ramp}
        # A swap to a ramp that is itself swapped follows on: a layer's
        # `stone=main` and its sprite's `main=#c87846` draw the stone in
        # the ramp derived from #c87846.
        while ramp in swaps and swaps[ramp] not in seen:
            other = swaps[ramp]
            try:
                m = len(self.steps(other))
            except KeyError:
                raise KeyError(f"no ramp named {other!r} to swap {ramp!r} for") from None
            n = len(self.steps(ramp))
            index = index if n == m else round(index * (m - 1) / (n - 1))
            ramp = other
            seen.add(ramp)
        return self.steps(ramp)[index] + (color[3],)

    def gpl(self, name):
        """The palette as a GIMP palette (.gpl), which pixel editors such as
        Aseprite and GIMP load: the single colours, then each ramp, shadow
        first, each colour named as the art names it."""
        lines = ["GIMP Palette", f"Name: {name}", f"Columns: {MAX_STEPS}",
                 f"# Made from {os.path.basename(self.path)} by scripts/art/sprites.py --palette.",
                 "# Do not edit: edit the palette and run that again (lint.py checks it).", "#"]
        entries = list(self.singles.items())
        entries += [(f"{ramp}.{step}", color) for ramp, steps in self.ramps.items()
                    if not ramp.startswith("#") for step, color in enumerate(steps)]
        for label, (r, g, b) in entries:
            lines.append(f"{r:3d} {g:3d} {b:3d}\t{label}")
        return "\n".join(lines) + "\n"


def load_palette(path):
    """Reads a palette file: `ramp NAME: HEX HEX ...` shadow to highlight,
    `color NAME: HEX`, `light: top-left`, and `derive: light ..., hue ...,
    saturation ..., cool DEGREES, warm DEGREES` (see Derive); `#` starts a
    comment."""
    ramps, singles, light, derive = {}, {}, None, None
    with open(path) as file:
        for number, line in enumerate(file, 1):
            line = line.split("#", 1)[0].strip() if not line.lstrip().startswith("#") else ""
            if not line:
                continue
            head, _, rest = line.partition(":")
            words = head.split()
            try:
                if words[0] == "ramp" and len(words) == 2:
                    steps = [hexc(h) for h in rest.split()]
                    if not MIN_STEPS <= len(steps) <= MAX_STEPS:
                        raise ValueError(f"a ramp has {MIN_STEPS} to {MAX_STEPS} steps, not {len(steps)}")
                    ramps[words[1]] = steps
                elif words[0] == "color" and len(words) == 2:
                    singles[words[1]] = hexc(rest.strip())
                elif words == ["light"]:
                    light = rest.strip()
                elif words == ["derive"]:
                    derive = parse_derive(rest)
                else:
                    raise ValueError(f"unknown line {line!r}")
            except (ValueError, IndexError) as error:
                raise ArtError(f"{path}:{number}: {error}") from None
    if "ink" not in singles:
        raise ArtError(f"{path}: no outline colour (`color ink: ...`)")
    # A sheet's pixel names a step of a ramp by its colour alone, so that
    # a swap can recolour it: no colour may be in two places.
    seen = {}
    for name, color in [(f"{r}.{i}", c) for r, steps in ramps.items() for i, c in enumerate(steps)] + list(singles.items()):
        if color in seen:
            raise ArtError(f"{path}: #{bytes(color).hex()} is both {seen[color]} and {name}: a colour names one step")
        seen[color] = name
    return Palette(ramps, singles, light or "top-left", path, derive)


def parse_derive(text):
    """A palette's `derive:` line: comma-separated parts, each a word and
    its numbers."""
    parts = {}
    for part in text.split(","):
        words = part.split()
        if not words:
            continue
        parts[words[0]] = [float(w) for w in words[1:]]
    want = ("light", "hue", "saturation", "cool", "warm")
    if sorted(parts) != sorted(want):
        raise ValueError(f"derive: names each of {', '.join(want)} once, not {', '.join(parts)}")
    if len(parts["cool"]) != 1 or len(parts["warm"]) != 1:
        raise ValueError("derive: cool and warm are a hue each, in degrees")
    return Derive(parts["light"], parts["hue"], parts["saturation"], parts["cool"][0], parts["warm"][0])


# ---- Sheets -------------------------------------------------------------------

# The fields a sprite of an index may have.
# `model` and `figure` are for what paints the sheet (D-596, examples/tiles.rs).
FIELDS = ("tags", "from", "swap", "sides", "old", "span", "model", "figure")


class Sprite:
    """A sprite: its pixels, if it has a cell of its own in its sheet, its
    layers, swaps, tags and sides, and where its index names it."""

    def __init__(self, name, path, line):
        self.name, self.path, self.line = name, path, line
        self.pixels, self.cell, self.layers, self.swaps = None, None, [], {}
        self.tags, self.old, self.size = set(), None, None
        # `span:`: how many cells across and down its picture takes, from
        # its cell, the top left one.
        self.span = (1, 1)
        # `sides:`: the layer drawn over it for each open side, in order.
        self.sides = []

    def where(self):
        return f"{self.path}:{self.line}: {self.name}"


def parse_index(path, text):
    """The cell size an index gives and its sprites, in order, each with
    its cell (column, row) or None, but not yet its pixels.

        # a comment, on a line of its own
        size: 16                     the sheet's cells, 16 or 32 pixels a side
        olump 0 0                    a sprite with the pixels of a cell
          tags: layer
        copper-ore                   a sprite of layers alone
          tags: item
          from: olump ofleck-nugget[gold=copper]
          swap: stone=rust
    """
    size, sprites = None, []
    for number, raw in enumerate(text.split("\n"), 1):
        # A comment is a line of its own: `#` also starts a colour.
        line = raw.rstrip()
        if not line.strip() or line.strip().startswith("#"):
            continue

        def fail(message):
            raise ArtError(f"{path}:{number}: {message}")

        indented = line[0] in " \t"
        field, colon, value = line.strip().partition(":")
        value = value.strip()
        if not indented and colon:
            if field != "size" or sprites or size is not None:
                fail(f"`size:` comes once, before the sprites, not {line.strip()!r}")
            if value not in tuple(str(s) for s in SIZES):
                fail(f"a sheet's cells are 16 or 32 pixels, not {value!r}")
            size = int(value)
        elif not indented:
            words = line.split()
            if size is None:
                fail("`size:` comes before the sprites")
            if len(words) not in (1, 3) or (len(words) == 3 and not (words[1].isdigit() and words[2].isdigit())):
                fail(f"a sprite is `NAME` or `NAME COLUMN ROW`, not {line.strip()!r}")
            sprite = Sprite(words[0], path, number)
            sprite.cell = (int(words[1]), int(words[2])) if len(words) == 3 else None
            sprites.append(sprite)
        elif not sprites:
            fail(f"a field before the first sprite: {line.strip()!r}")
        elif not colon or field not in FIELDS:
            fail(f"a field is one of {', '.join(FIELDS)}, as `field: value`, not {line.strip()!r}")
        else:
            current = sprites[-1]
            if field == "tags":
                current.tags = set(value.split())
            elif field == "from":
                current.layers = value.split()
            elif field == "old":
                current.old = value
            elif field in ("model", "figure"):
                pass
            elif field == "span":
                words = value.split()
                if len(words) != 2 or not all(w.isdigit() and int(w) > 0 for w in words):
                    fail(f"a span is `COLUMNS ROWS`, each 1 or more, not {value!r}")
                current.span = (int(words[0]), int(words[1]))
            elif field == "swap":
                for pair in value.split():
                    a, eq, b = pair.partition("=")
                    if not eq:
                        fail(f"a swap is `ramp=ramp`, not {pair!r}")
                    current.swaps[a] = b
            else:
                for pair in value.split():
                    side, eq, layer = pair.partition("=")
                    if not eq or side not in SIDES or side in dict(current.sides):
                        fail(f"sides are `side=layer`, each side one of {SIDES!r} once, not {pair!r}")
                    current.sides.append((side, layer))
    if size is None:
        raise ArtError(f"{path}: no `size:`")
    return size, sprites


def load_sheet(image, index):
    """The sprites of the sheet at `image`, a PNG, as its index at `index`
    names them: each with the pixels of its cell, if it has one, and the
    tiles its `sides:` make."""
    with open(index) as file:
        size, sprites = parse_index(index, file.read())
    rows = pngio.read(image)
    height, width = len(rows), len(rows[0])
    if width % size or height % size:
        raise ArtError(f"{image}: {width} by {height} pixels is not a whole number of cells of {size}")
    named = {}
    for sprite in sprites:
        if sprite.cell is None:
            if not sprite.layers:
                raise ArtError(f"{sprite.where()}: neither a cell nor layers")
            if sprite.span != (1, 1):
                raise ArtError(f"{sprite.where()}: a span is of cells, and it has none")
            continue
        column, row = sprite.cell
        across, down = sprite.span
        if column + across > width // size or row + down > height // size:
            last = f"cell {column + across - 1} {row + down - 1}" if sprite.span != (1, 1) else f"cell {column} {row}"
            raise ArtError(f"{sprite.where()}: {last} is outside the sheet, "
                           f"{width // size} cells by {height // size}")
        # A sprite that spans cells has them all.
        for c in range(column, column + across):
            for r in range(row, row + down):
                if (c, r) in named:
                    raise ArtError(f"{sprite.where()}: cell {c} {r} is {named[(c, r)].name}'s too")
                named[(c, r)] = sprite
        sprite.pixels = [line[column * size:(column + across) * size] for line in rows[row * size:(row + down) * size]]
        sprite.size = size
    for row in range(height // size):
        for column in range(width // size):
            drawn = any(p[3] for line in rows[row * size:(row + 1) * size] for p in line[column * size:(column + 1) * size])
            if drawn and (column, row) not in named:
                raise ArtError(f"{image}: cell {column} {row} is drawn but its index names no sprite there")
    return [each for sprite in sprites for each in [sprite] + with_sides(sprite)]


def with_sides(sprite):
    """The tiles a sprite's `sides:` make: for every set of its sides,
    `NAME-{sides}` in "nesw" order, the sprite with the layer of each of
    those sides over it, in the order `sides:` gives them. So `rock` with
    `sides: s=face-s n=edge-n` makes `rock-n`, `rock-s` and `rock-ns`."""
    made = []
    for chosen in range(1, 1 << len(sprite.sides)):
        layers = [(side, layer) for i, (side, layer) in enumerate(sprite.sides) if chosen >> i & 1]
        letters = "".join(sorted((side for side, _ in layers), key=SIDES.index))
        tile = Sprite(f"{sprite.name}-{letters}", sprite.path, sprite.line)
        tile.layers = [sprite.name] + [layer for _, layer in layers]
        tile.tags, tile.size, tile.old = set(sprite.tags), sprite.size, "none"
        made.append(tile)
    return made


def palette_path(art):
    """The palette of the art in `art`: its own `palette.txt`, or else its
    parent folder's, so that art in a subfolder (a family drawn on
    trial, say) shares the game's palette."""
    own = os.path.join(art, "palette.txt")
    if os.path.exists(own):
        return own
    parent = os.path.join(os.path.dirname(os.path.normpath(art)), "palette.txt")
    return parent if os.path.exists(parent) else own


def sheets(art=ART):
    """The sheets in the folder `art`, as (image, index) paths: each PNG,
    with the text file of its name beside it, its index."""
    found = []
    for name in sorted(os.listdir(art)):
        if name.endswith(".png"):
            index = os.path.join(art, name[:-4] + ".txt")
            if not os.path.exists(index):
                raise ArtError(f"{os.path.join(art, name)}: a sheet without its index, {os.path.basename(index)}")
            found.append((os.path.join(art, name), index))
    return found


def load(art=ART):
    """The palette and every sprite of the sheets in the folder `art`, by
    name, with a sprite for each look of the content its `looks.txt`
    names that no sprite draws by name. Sheets in subfolders are not
    read: a subfolder is art of its own."""
    palette = load_palette(palette_path(art))
    sprites = {}
    for image, index in sheets(art):
        for sprite in load_sheet(image, index):
            if sprite.name in sprites:
                raise ArtError(f"{sprite.where()}: drawn twice, also at {sprites[sprite.name].where()}")
            sprites[sprite.name] = sprite
    for sprite in load_looks(art):
        sprites.setdefault(sprite.name, sprite)
        # Put to use as furniture, a tile large (D-498), by the shape of
        # its look drawn so.
        placed = sprite.layers[0].replace("look-", "placed-", 1)
        if placed != sprite.layers[0] and placed in sprites:
            large = Sprite("fitted-" + sprite.name, sprite.path, sprite.line)
            large.layers, large.swaps, large.tags = [placed], sprite.swaps, {"look"}
            sprites.setdefault(large.name, large)
            # And turned each way its shape is drawn turned (D-505).
            for side in "nesw":
                if f"{placed}-{side}" in sprites:
                    turned = Sprite(f"{large.name}-{side}", sprite.path, sprite.line)
                    turned.layers, turned.swaps, turned.tags = [f"{placed}-{side}"], sprite.swaps, {"look"}
                    sprites.setdefault(turned.name, turned)
    return palette, sprites


# ---- Things drawn by their looks -----------------------------------------------

# The table of where the looks are, in the art's folder (see the file).
LOOKS = "looks.txt"
# The sprite that draws a look's shape: `look-{shape}`.
SHAPE = "look-{shape}"
# A look in a content file: `(name: "copper-bar", ... look: ("bar",
# (200, 120, 70), (235, 170, 120)) ...`, the accent's colour optional.
LOOK = re.compile(r'\(name: "([^"]+)"[^\n]*?\blook: \("([^"]+)", \((\d+), (\d+), (\d+)\)'
                  r'(?:, \((\d+), (\d+), (\d+)\))?\)')


def load_looks(art=ART):
    """A sprite for each look in the content files the folder's
    `looks.txt` names (D-242): the sprite of its shape, `look-{shape}`,
    drawn in ramps derived from its colours, its main colour's for the
    ramp `main` and its accent's (or else its main's) for `accent`. A
    line `from FILE as PATTERN` draws that file's looks with the sprite
    PATTERN names instead, as `workshop-{shape}`, so that a workshop's
    shape and a thing's of the same name differ (D-243). None if the
    folder has no `looks.txt`."""
    path = os.path.join(art, LOOKS)
    if not os.path.exists(path):
        return []
    made = []
    with open(path) as file:
        lines = list(enumerate(file, 1))
    for number, line in lines:
        words = line.split("#", 1)[0].split()
        if not words:
            continue
        if words[0] != "from" or len(words) not in (2, 4) or (len(words) == 4 and (words[2] != "as" or "{shape}" not in words[3])):
            raise ArtError(f"{path}:{number}: a line is `from CONTENT_FILE [as PATTERN]`, its pattern naming `{{shape}}`, not {line.strip()!r}")
        source = os.path.normpath(os.path.join(art, words[1]))
        pattern = words[3] if len(words) == 4 else SHAPE
        try:
            with open(source) as content:
                text = content.read()
        except OSError as error:
            raise ArtError(f"{path}:{number}: {error}") from None
        for match in LOOK.finditer(text):
            name, shape, *channels = match.groups()
            main = "#" + bytes(int(c) for c in channels[:3]).hex()
            accent = "#" + bytes(int(c) for c in channels[3:]).hex() if channels[3] else main
            line_of = text.count("\n", 0, match.start()) + 1
            sprite = Sprite(name, source, line_of)
            sprite.layers = [pattern.format(shape=shape)]
            sprite.swaps = {"main": main, "accent": accent}
            # A thing's look is an item, 16 pixels; another content's, as a
            # workshop's, is drawn at its shape's size.
            sprite.tags = {"item", "look"} if pattern == SHAPE else {"look"}
            made.append(sprite)
    return made


# ---- Compiling ----------------------------------------------------------------

def over(top, bottom):
    """`top` over `bottom`, both RGBA."""
    a = top[3] / 255
    if a >= 1:
        return top
    if a <= 0:
        return bottom
    b = bottom[3] / 255
    out = a + b * (1 - a)
    if out <= 0:
        return CLEAR
    mix = lambda i: round((top[i] * a + bottom[i] * b * (1 - a)) / out)  # noqa: E731
    return (mix(0), mix(1), mix(2), round(out * 255))


def layers_of(sprite, sprites, swaps=None, seen=()):
    """The sprite as layers of pixels, bottom first: each its rows of
    RGBA colours with the swaps to draw it with."""
    if sprite.name in seen:
        raise ArtError(f"{sprite.where()}: is one of its own layers")
    # A sprite's own swaps give way to those of the sprite it is a layer
    # of, and those to the swaps written on the layer itself, the most
    # particular.
    swaps = {**sprite.swaps, **(swaps or {})}
    layers = []
    for entry in sprite.layers:
        name, own = layer_swaps(entry, sprite)
        if name not in sprites:
            raise ArtError(f"{sprite.where()}: no sprite {name!r} to layer")
        layers += layers_of(sprites[name], sprites, {**swaps, **own}, seen + (sprite.name,))
    if sprite.pixels is not None:
        layers.append((sprite.pixels, swaps))
    sizes = {(len(pixels[0]), len(pixels)) for pixels, _ in layers}
    if len(sizes) > 1:
        shown = ", ".join(f"{w}" if w == h else f"{w}x{h}" for w, h in sorted(sizes))
        raise ArtError(f"{sprite.where()}: layers of sizes {shown}")
    return layers


def layer_swaps(entry, sprite):
    """A layer's name and its own swaps: `fleck[gold=copper,stone=rust]`."""
    match = re.fullmatch(r"([\w-]+)(?:\[([^\]]*)\])?", entry)
    if not match:
        raise ArtError(f"{sprite.where()}: a layer is `name` or `name[ramp=ramp,...]`, not {entry!r}")
    own = {}
    for pair in filter(None, (match.group(2) or "").split(",")):
        a, eq, b = pair.partition("=")
        if not eq:
            raise ArtError(f"{sprite.where()}: a swap is `ramp=ramp`, not {pair!r}")
        own[a.strip()] = b.strip()
    return match.group(1), own


def compile_sprite(sprite, sprites, palette):
    """The sprite as rows of RGBA colours: its layers, bottom first, each
    recoloured by its swaps and laid over those below."""
    layers = layers_of(sprite, sprites)
    height, width = len(layers[0][0]), len(layers[0][0][0])
    tile = [[CLEAR] * width for _ in range(height)]
    for pixels, swaps in layers:
        for y in range(height):
            for x in range(width):
                color = pixels[y][x]
                if color[3]:
                    try:
                        color = palette.recoloured(color, swaps)
                    except KeyError as error:
                        raise ArtError(f"{sprite.where()}: {error.args[0]}") from None
                    tile[y][x] = over(color, tile[y][x])
    return tile



def compile_all(art=ART):
    """Every sprite in `art` that is a tile (not only a layer), compiled,
    by name in order, with its sprites and palette."""
    palette, sprites = load(art)
    tiles = {name: compile_sprite(s, sprites, palette) for name, s in sprites.items() if "layer" not in s.tags}
    return tiles, sprites, palette


# ---- Families drawn by their neighbours ---------------------------------------

# The table of them, in the art's folder (see the file for its format).
FAMILIES = "autotiles.txt"
# A mask's bit for each side, in SIDES's order: north 1, east 2, south 4,
# west 8, as the renderer sets them (D-147).
BITS = (1, 2, 4, 8)
# And for each corner, set only where both its sides are (D-599).
CORNERS = (("ne", 16, 3), ("se", 32, 6), ("sw", 64, 12), ("nw", 128, 9))


class Family:
    """Tiles the renderer picks by their neighbours, `{name}-{mask}-{variant}`:
    which neighbours give a sprite a side (`open`: those not set; `set`:
    those set), the sides its sprites draw, and the sprite of each variant;
    and whether corners are laid over it where three tiles at one are set.
    One that draws no sides is alike under every mask, and has tiles for the
    mask 0 alone (D-706)."""

    def __init__(self, name, sides, draws, patterns, where, corners=False):
        self.corners = corners
        self.name, self.sides, self.draws, self.patterns, self.where = name, sides, draws, patterns, where

    def sides_of(self, mask):
        """The sides, in "nesw" order, that the tile for `mask` draws."""
        return "".join(side for side, bit in zip(SIDES, BITS)
                       if side in self.draws and bool(mask & bit) == (self.sides == "set"))

    def tiles(self):
        """Each of the family's tiles, by mask then variant: its name, the
        sprite that draws it, and those laid over that."""
        for mask in range(256 if self.corners else 16 if self.draws else 1):
            over = [(corner, both) for corner, bit, both in CORNERS if mask & bit]
            if any(mask & both != both for _, both in over):
                continue
            sides = self.sides_of(mask)
            for variant, pattern in enumerate(self.patterns):
                corners = tuple(f"{self.patterns[0]}-corner-{corner}" for corner, _ in over)
                yield f"{self.name}-{mask}-{variant}", f"{pattern}-{sides}" if sides else pattern, corners


def counted(pattern):
    """The patterns `pattern` stands for: `floor.0..63` for `floor.0` to
    `floor.63`, the tiles of a picture of several cells; else itself."""
    found = re.fullmatch(r"(.+\.)(\d+)\.\.(\d+)", pattern)
    return [f"{found[1]}{k}" for k in range(int(found[2]), int(found[3]) + 1)] if found else [pattern]


def load_families(art=ART):
    """The families of the table in `art`, none if it has no table."""
    path = os.path.join(art, FAMILIES)
    if not os.path.exists(path):
        return []
    families = []
    with open(path) as file:
        for number, line in enumerate(file, 1):
            words = line.split("#", 1)[0].split()
            if not words:
                continue
            where = f"{path}:{number}"
            if len(words) < 4:
                raise ArtError(f"{where}: a family is `name sides draws pattern...`")
            name, sides, draws, *patterns = words
            if sides not in ("open", "set"):
                raise ArtError(f"{where}: sides are `open` or `set`, not {sides!r}")
            corners = draws.endswith("+")
            draws = "" if draws == "-" else draws.removesuffix("+")
            patterns = [each for pattern in patterns for each in counted(pattern)]
            if corners and sides != "set":
                raise ArtError(f"{where}: only a family whose sides are `set` has corners")
            if draws != "".join(s for s in SIDES if s in draws) or len(set(draws)) != len(draws):
                raise ArtError(f"{where}: draws is `-` or some of {SIDES!r}, in that order, not {draws!r}")
            if math.isqrt(len(patterns)) ** 2 != len(patterns):
                raise ArtError(f"{where}: {len(patterns)} patterns are not a square of a period")
            families.append(Family(name, sides, draws, patterns, where, corners))
    return families


def span_of(sprite, sprites, seen=()):
    """How many cells across and down a sprite's picture takes: its own
    `span:` if it has a cell, else its first layer's (a look of a workshop
    spans as its shape does)."""
    if sprite.pixels is not None or not sprite.layers or sprite.name in seen:
        return sprite.span
    name, _ = layer_swaps(sprite.layers[0], sprite)
    return span_of(sprites[name], sprites, seen + (sprite.name,)) if name in sprites else sprite.span


def pieces(name, tile, span):
    """A picture of `span` cells cut into its cells' tiles, `NAME.0`,
    `NAME.1`, ... across then down from the top left: a 3 by 3 workshop
    is `forge.0` to `forge.8`, `forge.4` its middle."""
    across, down = span
    w, h = len(tile[0]) // across, len(tile) // down
    return {f"{name}.{r * across + c}": [row[c * w:(c + 1) * w] for row in tile[r * h:(r + 1) * h]]
            for r in range(down) for c in range(across)}


def edged(tile, palette):
    """`tile` with each pixel of it beside a clear one a step darker: an edge
    for all it is made of together, which has none where they join (D-599).
    What is past the tile's own edge is not known, and darkens nothing."""
    size = len(tile)
    clear = {(x, y) for y, row in enumerate(tile) for x, color in enumerate(row) if not color[3]}
    out = [list(row) for row in tile]
    for y in range(size):
        for x in range(size):
            ramp, step = palette.home.get(tile[y][x][:3], (None, None))
            beside = ((x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y))
            if tile[y][x][3] and step and any(at in clear for at in beside):
                out[y][x] = palette.ramps[ramp][step - 1] + (tile[y][x][3],)
    return out


def atlas_tiles(art=ART):
    """What the art draws of a game's atlas, each tile at 32 pixels: the
    tiles of its sprites by name, a sprite that spans cells as a tile of
    each (`pieces`), and the tiles of its families by name."""
    tiles, sprites, palette = compile_all(art)
    drawn = {}
    for name, tile in tiles.items():
        span = span_of(sprites[name], sprites)
        if span == (1, 1):
            drawn[name] = placed(tile)
        else:
            drawn.update({piece: placed(cut) for piece, cut in pieces(name, tile, span).items()})
    families = {}
    for family in load_families(art):
        for name, source, corners in family.tiles():
            for each in (source, *corners):
                if each not in drawn:
                    raise ArtError(f"{family.where}: {name} is {each}, which no sprite draws")
            tile = drawn[source]
            for corner in corners:
                tile = [[over(a, b) for a, b in zip(*rows)] for rows in zip(drawn[corner], tile)]
            families[name] = edged(tile, palette) if family.corners else tile
    return drawn, families


def bubbled(frame, item):
    """A bubble with `item` in it (D-373): the item's picture, at half size
    if it fills more than half a tile, else as it is, centred in the
    bubble `frame`'s inside, rows 2 to 16 and columns 5 to 26, over it."""
    size = len(item)
    opaque = [(x, y) for y in range(size) for x in range(size) if item[y][x][3]]
    if not opaque:
        return [list(row) for row in frame]
    xs, ys = [x for x, _ in opaque], [y for _, y in opaque]
    if max(xs) - min(xs) >= 16 or max(ys) - min(ys) >= 16:
        # Half size: of each two by two, the first pixel not clear.
        half = size // 2
        item = [[next((item[2 * y + dy][2 * x + dx] for dy, dx in ((0, 0), (0, 1), (1, 0), (1, 1))
                       if item[2 * y + dy][2 * x + dx][3]), (0, 0, 0, 0))
                 for x in range(half)] for y in range(half)]
        opaque = [(x, y) for y in range(half) for x in range(half) if item[y][x][3]]
        xs, ys = [x for x, _ in opaque], [y for _, y in opaque]
    out = [list(row) for row in frame]
    left = 16 - (min(xs) + max(xs) + 1) // 2
    top = 9 - (min(ys) + max(ys) + 1) // 2
    for x, y in opaque:
        at_x, at_y = x + left, y + top
        if 5 <= at_x <= 26 and 2 <= at_y <= 16:
            out[at_y][at_x] = item[y][x]
    return out


# Digits, and a question mark, three pixels by five, for the price beside
# a coin (D-375).
DIGITS = {
    "0": ["###", "#.#", "#.#", "#.#", "###"],
    "1": [".#.", "##.", ".#.", ".#.", "###"],
    "2": ["###", "..#", "###", "#..", "###"],
    "3": ["###", "..#", ".##", "..#", "###"],
    "4": ["#.#", "#.#", "###", "..#", "..#"],
    "5": ["###", "#..", "###", "..#", "###"],
    "6": ["###", "#..", "###", "#.#", "###"],
    "7": ["###", "..#", ".#.", ".#.", ".#."],
    "8": ["###", "#.#", "###", "#.#", "###"],
    "9": ["###", "#.#", "###", "..#", "###"],
    "q": ["##.", "..#", ".#.", "...", ".#."],
}
INK = (26, 18, 24, 255)
PAPER = (251, 244, 226, 255)


def priced(coin, text):
    """The sign of a coin with `text` beside it (D-375): the coin moved left
    of the middle, and each character of `text`, a digit or `q` for a
    question mark, in light paper outlined in ink, level with the coin."""
    size = len(coin)
    opaque = [(x, y) for y in range(size) for x in range(size) if coin[y][x][3]]
    xs, ys = [x for x, _ in opaque], [y for _, y in opaque]
    width = len(text) * 4 - 1
    shift = (max(xs) - min(xs) + 2 + width) // 2 - (max(xs) - min(xs) + 1) // 2
    out = [[(0, 0, 0, 0)] * size for _ in range(size)]
    for x, y in opaque:
        if 0 <= x - shift < size:
            out[y][x - shift] = coin[y][x]
    left = max(xs) - shift + 2
    top = (min(ys) + max(ys)) // 2 - 2
    marked = set()
    for at, char in enumerate(text):
        for dy, row in enumerate(DIGITS[char]):
            for dx, cell in enumerate(row):
                if cell == "#":
                    marked.add((left + at * 4 + dx, top + dy))
    for x, y in marked:
        if 0 <= x < size and 0 <= y < size:
            out[y][x] = PAPER
    for x, y in marked:
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                at_x, at_y = x + dx, y + dy
                if (at_x, at_y) not in marked and 0 <= at_x < size and 0 <= at_y < size and not out[at_y][at_x][3]:
                    out[at_y][at_x] = INK
    return out


def write_atlas(tiles, out, name="art", columns=16):
    """The tiles as an atlas of 32-pixel tiles, those of 16 in the middle
    of theirs as the colony draws its things (D-148), and its RON index."""
    size = 32
    names = list(tiles)
    rows_of_tiles = math.ceil(len(names) / columns)
    atlas = [[CLEAR] * (columns * size) for _ in range(rows_of_tiles * size)]
    for index, tile_name in enumerate(names):
        tile = placed(tiles[tile_name], size)
        ox, oy = (index % columns) * size, (index // columns) * size
        for y in range(size):
            atlas[oy + y][ox:ox + size] = tile[y]
    os.makedirs(out, exist_ok=True)
    pngio.write(os.path.join(out, f"{name}.png"), atlas)
    lines = ["// Compiled by scripts/art/sprites.py from the sheets.", "(",
             f"    tile_size: {size},", f"    columns: {columns},", f'    image: "{name}.png",', "    tiles: ["]
    for tile_name in names:
        pixels = [p for row in placed(tiles[tile_name], size) for p in row]
        avg = tuple(round(sum(p[i] for p in pixels) / len(pixels)) for i in range(4))
        lines.append(f'        (name: "{tile_name}", color: {avg}),')
    lines += ["    ],", ")", ""]
    with open(os.path.join(out, f"{name}.ron"), "w") as file:
        file.write("\n".join(lines))


def placed(tile, size=32):
    """`tile` in a tile of `size`, in its middle if it is smaller."""
    if len(tile) == size:
        return tile
    off = (size - len(tile)) // 2
    out = [[CLEAR] * size for _ in range(size)]
    for y, row in enumerate(tile):
        out[y + off][off:off + len(row)] = row
    return out


# The palette for pixel editors, a GIMP palette beside palette.txt.
GPL = "palette.gpl"


def gpl_path(art=ART):
    """Where the palette of the art in `art` is written for pixel editors."""
    return os.path.join(os.path.dirname(palette_path(art)), GPL)


def gpl_text(art=ART):
    """The text `gpl_path` should hold, named after the game."""
    path = palette_path(art)
    game = os.path.basename(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(path)))))
    return load_palette(path).gpl(game)


def main(argv):
    args = [a for a in argv[1:] if not a.startswith("--")]
    art = args[0] if args else ART
    try:
        if "--palette" in argv:
            with open(gpl_path(art), "w") as file:
                file.write(gpl_text(art))
            print(gpl_path(art))
            return 0
        tiles, _ = atlas_tiles(art)
    except ArtError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    out = args[1] if len(args) > 1 else OUT
    write_atlas(tiles, out)
    print(f"{len(tiles)} tiles -> {out}/art.png")
    return 0

if __name__ == "__main__":
    sys.exit(main(sys.argv))
