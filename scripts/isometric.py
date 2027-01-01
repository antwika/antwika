"""The colony's tiles for the isometric view (D-597): `tilesets/colony-iso.png` and its
index, beside the atlas `scripts/tileset.py` draws.

For each tile of the atlas it says how that view has it:

- flat on the ground, as the atlas has it: what this does not name;
- flat, but other than there: the floor of a workshop without what stands on it;
- a block: rock and built walls, a top and the face of its sides;
- standing: a picture of its own, painted of its model from that side, and where in it
  it stands; or, of a small thing, the atlas's, stood up;
- over it all: a bubble, a face; or above the blocks: the fog.

    python3 scripts/isometric.py FOLDER [--check]

FOLDER has the sheets as `cargo run -p antwika-render-wgpu --example tiles -- SHEETS
--iso=FOLDER` paints them. `cargo xtask art` does it all.
"""
import os
import re
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "art"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sprites  # noqa: E402
import tileset  # noqa: E402

GAME = "colony"
OUT = f"packages/games/{GAME}/data/tilesets"
NAME = f"{GAME}-iso"
# A cell of the sheets as that view has them, where in it a thing stands, a tile, and
# how wide the picture is.
LARGE, FOOT, TILE, WIDE = 96, 64, 32, 2048
# The families that are blocks: the sprite of the top, if not their own, of the face,
# and how far down its picture that is to be moved to end at the foot of the tile.
BLOCKS = {
    "stone": (None, "face-s", 0),
    "rock": (None, "face-s", 0),
    "ore": (None, "face-s-ore", 0),
    "wall": (None, "wall-face-s", 0),
    "smooth": (None, "smooth-face-s", 0),
    "door": ("wall", "door-across", 7),
}
CLEAR = (0, 0, 0, 0)


def trimmed(picture):
    """What of a picture is filled: its rows, and where that begins."""
    box = tileset.bounds(picture)
    if box is None:
        return None
    left, top, right, foot = box
    return [row[left:right + 1] for row in picture[top:foot + 1]], left, top


def shelved(pictures, top):
    """Where each picture goes, side by side on shelves from `top` down, the highest
    first; and how high it all is."""
    places, x, y, high = {}, 0, top, 0
    for name, picture in sorted(pictures.items(), key=lambda it: (-len(it[1]), it[0])):
        wide = len(picture[0])
        if x + wide > WIDE:
            x, y, high = 0, y + high, 0
        places[name], x, high = (x, y), x + wide, max(high, len(picture))
    return places, y + high


class Cells:
    """Pictures of a tile, each kept once, by number."""

    def __init__(self):
        self.pictures, self.numbers = [], {}

    def number(self, picture):
        key = tuple(map(tuple, picture))
        if key not in self.numbers:
            self.numbers[key] = len(self.pictures)
            self.pictures.append(picture)
        return self.numbers[key]


def made(folder):
    """The atlas, as PNG bytes, and its index."""
    art = tileset.ART.format(game=GAME)
    _, tiles, _, _, _, _ = tileset.TILESETS[GAME]
    names = [name for name, _, cell in tileset.shared(tiles) if cell is None]
    palette, plain = sprites.load(art)
    stood = sprites.load(art, (folder, LARGE))[1]
    ground = sprites.load(art, (os.path.join(folder, "flat"), TILE))[1]
    small = {name for name, sprite in plain.items() if sprites.layers_of(sprite, plain) and
             len(sprites.layers_of(sprite, plain)[0][0]) < TILE}
    interface = sprites.parse_index("interface", open(f"{art}/interface.txt").read())[1]
    over = {sprite.name for sprite in interface if not sprite.name.startswith("mark-")}

    families = {family.name: family for family in sprites.load_families(art)}
    # What draws each tile of a family.
    drawn = {name: source for family in families.values() for name, source in family.tiles()}

    def compiled(name, those):
        """A tile as `those` sprites have it, a piece of a larger one cut from it; None
        if they have it not."""
        whole, dot, _ = drawn.get(name, name).partition(".")
        try:
            sprite = those[whole]
            picture = sprites.compile_sprite(sprite, those, palette)
        except (KeyError, sprites.ArtError):
            return None
        if dot:
            picture = sprites.pieces(whole, picture, sprites.span_of(sprite, those))[name]
        return picture

    flats, stands, entries = Cells(), {}, []
    for index, name in enumerate(names):
        fields = []
        family = re.fullmatch(r"([a-z]+)-(\d+)-(\d+)", name)
        kind = family.group(1) if family else name
        if name == "empty":
            continue
        if kind in BLOCKS:
            top, face, down = BLOCKS[kind]
            own = families[kind].patterns[int(family.group(3))] if family else kind
            picture = sprites.compile_sprite(plain[face], plain, palette)
            picture = [[CLEAR] * TILE] * down + picture[:TILE - down]
            fields = [f"flat: Some({flats.number(compiled(top or own, plain))})", f"face: Some({flats.number(picture)})"]
        elif kind == "fog":
            fields = ["high: true"]
        elif name in over or re.match(r"bubble-|sign-|font-", name):
            fields = ["over: true"]
        elif name in small:
            fields = ["small: true"]
        else:
            found = trimmed(compiled(name, stood) or [[CLEAR]])
            if found:
                stands[index], left, top = found
                fields = [f"stands: Some(({{}}, {{}}, {len(found[0][0])}, {len(found[0])}, {LARGE // 2 - left}, {FOOT - top}))"]
            floor = compiled(name, ground)
            fields += [f"flat: Some({flats.number(floor)})"] if floor else []
        if fields:
            entries.append((index, name, fields))
    across = WIDE // TILE
    places, high = shelved(stands, -(-len(flats.pictures) // across) * TILE)
    rows = [[CLEAR] * WIDE for _ in range(high)]
    at = {nth: (nth % across * TILE, nth // across * TILE) for nth in range(len(flats.pictures))}
    for (x, y), picture in [(at[nth], picture) for nth, picture in enumerate(flats.pictures)] + \
            [(places[index], picture) for index, picture in stands.items()]:
        for down, row in enumerate(picture):
            rows[y + down][x:x + len(row)] = row
    lines = ["// Generated by scripts/isometric.py. Do not edit: run `cargo xtask art`.",
             "// How the isometric view has each tile of colony.ron (D-597), by its index; one",
             "// that is not here lies flat, as it is there.", "(", f'    image: "{NAME}.png",', "    tiles: {"]
    for index, name, fields in entries:
        text = ", ".join(fields)
        lines.append(f"        {index}: ({text.format(*places[index]) if index in places else text}), // {name}")
    lines += ["    },", ")", ""]
    return tileset.png(WIDE, high, rows), "\n".join(lines)


def main(argv):
    folders = [word for word in argv[1:] if not word.startswith("--")]
    if len(folders) != 1:
        print("say the folder of the sheets as the isometric view has them", file=sys.stderr)
        return 1
    image, index = made(folders[0])
    stale = tileset.stale(OUT, NAME, image, index)
    if "--check" in argv:
        for path in stale:
            print(f"{path} is not what scripts/isometric.py makes: run cargo xtask art", file=sys.stderr)
        return 1 if stale else 0
    for path in stale:
        with open(path, "wb") as file:
            file.write(image if path.endswith(".png") else index.encode())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
