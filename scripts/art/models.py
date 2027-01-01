"""The creatures' models, as a 3D artist makes them, for the game (D-593).

Each file of `data/art/models/` is a model in glTF's binary form (.glb), which
Blender and most other 3D programs open and write: a creature each, and
`tools.glb`, the things held. This compiles them into `data/models.ron`, which the
game reads beside `figures.ron`:

    python3 scripts/art/models.py            writes it
    python3 scripts/art/models.py --check    fails if it is not what this writes

Every other file is a sheet of the game's art (D-596): each thing in it a sprite of
that name, which `cargo xtask art` paints into the sheet's picture, by way of

    python3 scripts/art/models.py --sheets OUT.ron

How a model is laid out is in `scripts/art/MODELS.md`. Standard library only.
"""
import json
import math
import os
import re
import struct
import sys

DATA = "packages/games/colony/data"
MODELS = f"{DATA}/art/models"
FIGURES = f"{DATA}/figures.ron"
OUT = f"{DATA}/models.ron"
TOOLS = "tools"
# Pixels of the art to one unit of a model (a metre, in Blender), and how fine a
# place is kept, in steps of a pixel.
SCALE = 16
FINE = 100
# How far a point may be off a face's plane, or an edge's line, and be on it still,
# in steps; and how alike the ways two flat triangles look are.
OFF = 2.0
ALIKE = 0.9995
SHADES = {"": "", "lit": "", "even": "Even", "ragged": "Ragged"}
KINDS = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class ModelError(Exception):
    """A model the game cannot use, said so that an artist can mend it."""


def read(path):
    """A .glb file: its JSON, and its one buffer."""
    with open(path, "rb") as file:
        data = file.read()
    if len(data) < 20 or data[:4] != b"glTF":
        raise ModelError("not a .glb file: export it as glTF Binary")
    at, document, buffer = 12, None, b""
    while at + 8 <= len(data):
        size, kind = struct.unpack_from("<I4s", data, at)
        chunk = data[at + 8:at + 8 + size]
        if kind == b"JSON":
            document = json.loads(chunk)
        elif kind == b"BIN\0":
            buffer = chunk
        at += 8 + size
    if document is None:
        raise ModelError("not a .glb file: it says nothing of itself")
    needs = document.get("extensionsRequired", [])
    if needs:
        raise ModelError(f"it needs {', '.join(needs)}: export it without compression")
    return document, buffer


def held(document, buffer, there, form, count):
    """`count` of `form` from where `there` says they are in the buffer."""
    view = document["bufferViews"][there["bufferView"]]
    start = view.get("byteOffset", 0) + there.get("byteOffset", 0)
    step = view.get("byteStride", form.size)
    return [form.unpack_from(buffer, start + step * nth) for nth in range(count)]


def values(document, buffer, index):
    """What an accessor holds: a tuple for each."""
    accessor = document["accessors"][index]
    width = WIDTHS[accessor["type"]]
    form = struct.Struct(f"<{width}{KINDS[accessor['componentType']]}")
    found = [(0,) * width] * accessor["count"]
    if "bufferView" in accessor:
        found = held(document, buffer, accessor, form, accessor["count"])
    # Of a shape key, often only the points it moves.
    sparse = accessor.get("sparse")
    if sparse:
        number = struct.Struct(f"<{KINDS[sparse['indices']['componentType']]}")
        places = held(document, buffer, sparse["indices"], number, sparse["count"])
        for (at,), value in zip(places, held(document, buffer, sparse["values"], form, sparse["count"])):
            found[at] = value
    return found


# ---- where things are ---------------------------------------------------------

def matrix(node):
    """A node's own matrix, by rows."""
    if "matrix" in node:
        m = node["matrix"]
        return [[m[column * 4 + row] for column in range(4)] for row in range(4)]
    tx, ty, tz = node.get("translation", (0, 0, 0))
    x, y, z, w = node.get("rotation", (0, 0, 0, 1))
    sx, sy, sz = node.get("scale", (1, 1, 1))
    return [
        [(1 - 2 * (y * y + z * z)) * sx, 2 * (x * y - z * w) * sy, 2 * (x * z + y * w) * sz, tx],
        [2 * (x * y + z * w) * sx, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z - x * w) * sz, ty],
        [2 * (x * z - y * w) * sx, 2 * (y * z + x * w) * sy, (1 - 2 * (x * x + y * y)) * sz, tz],
        [0, 0, 0, 1],
    ]


def product(a, b):
    return [[sum(a[row][k] * b[k][column] for k in range(4)) for column in range(4)] for row in range(4)]


IDENTITY = [[float(row == column) for column in range(4)] for row in range(4)]


def own(point):
    """A place of a model, which looks along its z with its y up, as the game has it:
    to its right, ahead, and up, in steps of a pixel."""
    x, y, z = point
    return tuple(round(v * SCALE * FINE) for v in (-x, z, y))


# ---- triangles into faces -----------------------------------------------------

def less(a, b):
    return tuple(x - y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def length(a):
    return math.sqrt(dot(a, a))


def flat(triangle):
    """The way a triangle looks, or None if it is but a line."""
    a, b, c = triangle
    way = cross(less(b, a), less(c, a))
    size = length(way)
    longest = max(length(less(b, a)), length(less(c, a)), length(less(c, b)), 1)
    return tuple(v / size for v in way) if size / longest > 0.5 else None


def straight(loop):
    """`loop` without the points that lie on the line between those beside them."""
    kept = list(loop)
    at = 0
    while len(kept) > 3 and at < len(kept):
        before, point, after = kept[at - 1], kept[at], kept[(at + 1) % len(kept)]
        along = less(after, before)
        size = length(along)
        off = length(cross(along, less(point, before))) / size if size else 0.0
        between = dot(less(point, before), along) * dot(less(after, point), along) > 0
        if size and off <= OFF / 2 and between:
            del kept[at]
            at = max(at - 1, 0)
        else:
            at += 1
    return kept


def outline(triangles):
    """The one line round `triangles`, or None if there are more, or it crosses
    itself."""
    edges = {}
    for triangle in triangles:
        for nth in range(3):
            edge = frozenset((triangle[nth], triangle[(nth + 1) % 3]))
            edges[edge] = edges.get(edge, 0) + 1
    beside = {}
    for triangle in triangles:
        for nth in range(3):
            a, b = triangle[nth], triangle[(nth + 1) % 3]
            if edges[frozenset((a, b))] == 1:
                beside.setdefault(a, []).append(b)
                beside.setdefault(b, []).append(a)
    if not beside or any(len(ends) != 2 for ends in beside.values()):
        return None
    start = triangles[0][0] if triangles[0][0] in beside else next(iter(beside))
    loop, last, point = [start], None, start
    while True:
        one, other = beside[point]
        last, point = point, other if one == last else one
        if point == start:
            break
        loop.append(point)
    return loop if len(loop) == len(beside) else None


def joined(triangles):
    """`triangles` as as few flat faces: those that lie in one plane, side by side,
    are one. The game shades a face as a whole."""
    found = [(triangle, flat(triangle)) for triangle in triangles]
    found = [(triangle, way) for triangle, way in found if way]
    by_edge = {}
    for nth, (triangle, _) in enumerate(found):
        for at in range(3):
            by_edge.setdefault(frozenset((triangle[at], triangle[(at + 1) % 3])), []).append(nth)
    faces, done = [], set()
    for first, (seed, way) in enumerate(found):
        if first in done:
            continue
        done.add(first)
        group, queue = [], [first]
        while queue:
            triangle = found[queue.pop()][0]
            group.append(triangle)
            for at in range(3):
                beside = by_edge[frozenset((triangle[at], triangle[(at + 1) % 3]))]
                for other in beside if len(beside) == 2 else ():
                    its, looks = found[other]
                    same = abs(dot(looks, way)) > ALIKE
                    near = all(abs(dot(less(point, seed[0]), way)) <= OFF for point in its)
                    if other not in done and same and near:
                        done.add(other)
                        queue.append(other)
        line = outline(group)
        faces += [straight(line)] if line else [list(triangle) for triangle in group]
    return faces


# ---- what a model says --------------------------------------------------------

def plain(name):
    """A name without the number Blender puts after one it has already."""
    return re.sub(r"\.\d{3}$", "", name)


def conditions(text):
    """When a piece is there: `hat=helm|cap; cut!=bald`, as the game has it."""
    found = []
    for part in filter(None, (part.strip() for part in text.split(";"))):
        match = re.fullmatch(r"(\w[\w-]*)\s*(!?=)\s*([\w-]*(?:\s*\|\s*[\w-]*)*)", part)
        if not match:
            raise ModelError(f"`when` is `{text}`: write it as `hat=helm|cap; cut!=bald`")
        look, how, may = match.groups()
        found.append((("!" if how == "!=" else "") + look, [value.strip() for value in may.split("|")]))
    return found


def number(value):
    """A number as short as it can be written."""
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def place(steps):
    return "(" + ", ".join(number(v / FINE) for v in steps) + ")"


def quoted(text):
    return json.dumps(text, ensure_ascii=False)


def hexed(factor):
    """A material's colour, which is of light, as `rrggbb`."""
    def shown(v):
        v = min(max(v, 0.0), 1.0)
        return round(255 * (v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055))
    return "".join(f"{shown(v):02x}" for v in factor[:3])


class Compiler:
    """Models into the game's pieces; `ramps` the colours it has by name."""

    def __init__(self, ramps):
        self.known, self.colors = set(ramps), {}

    def ramp(self, document, index):
        """The colour a material names, and how it is shaded. One the game has no
        colour of that name for brings its own."""
        if index is None:
            raise ModelError("a face has no material: each needs one, for its colour")
        material = document["materials"][index]
        name, extras = plain(material.get("name", "")), material.get("extras") or {}
        base = name.rstrip("+-")
        if not base:
            raise ModelError("a material has no name: it is the name of a colour")
        for part in base.lstrip("$").split("|")[1:] if base.startswith("$") else [base]:
            if part and part not in self.known:
                factor = material.get("pbrMetallicRoughness", {}).get("baseColorFactor", (1, 1, 1, 1))
                color = hexed(factor)
                if self.colors.setdefault(part, color) != color:
                    raise ModelError(f"the material {name} is #{self.colors[part]} in one place and #{color} in another")
        shade = str(extras.get("shade", "")).lower()
        if shade not in SHADES:
            raise ModelError(f"the material {name} is shaded `{shade}`: it may be lit, even or ragged")
        return name, SHADES[shade], bool(extras.get("glows"))

    def sheets(self, document, buffer, mesh, turn, drawn=False):
        """A mesh's faces, its places turned by the matrix `turn`, by colour; and how
        its shape keys move them. Of one that is drawn on, or has such keys, every
        triangle is kept, and which way it looks."""
        own_mesh = document["meshes"][mesh]
        names = (own_mesh.get("extras") or {}).get("targetNames", [])
        by_color = {}
        for primitive in own_mesh["primitives"]:
            if primitive.get("mode", 4) != 4:
                raise ModelError("it has loose points or edges: delete them")
            points = []
            for x, y, z in values(document, buffer, primitive["attributes"]["POSITION"]):
                points.append(own([row[0] * x + row[1] * y + row[2] * z for row in turn[:3]]))
            # Each point with how far each key moves it, by which two of one place
            # that part in a key are two still.
            moves = [[] for _ in points]
            for target in primitive.get("targets", []):
                for to, (x, y, z) in zip(moves, values(document, buffer, target["POSITION"])):
                    to.append(own([row[0] * x + row[1] * y + row[2] * z for row in turn[:3]]))
            if moves and len(moves[0]) > len(names):
                raise ModelError("its shape keys have no names")
            points = list(zip(points, map(tuple, moves)))
            if "indices" in primitive:
                points = [points[at] for (at,) in values(document, buffer, primitive["indices"])]
            color = self.coat(document, primitive.get("material"))
            by_color.setdefault(color, []).extend(zip(points[::3], points[1::3], points[2::3]))
        out = []
        for (ramp, shade, more), triangles in by_color.items():
            index, faces = {}, []
            moved = any(any(map(any, moves)) for triangle in triangles for _, moves in triangle)
            if moved or drawn:
                kept = [triangle for triangle in triangles if len(set(triangle)) == 3]
            else:
                kept = [[(point, ()) for point in face]
                        for face in joined([[point for point, _ in triangle] for triangle in triangles])]
            for face in kept:
                faces.append([index.setdefault(point, len(index)) for point in face])
            if not faces:
                continue
            text = f"(form: Mesh(points: [{', '.join(place(point) for point, _ in index)}], "
            text += f"faces: [{', '.join(str(list(face)) for face in faces)}]"
            keys = []
            for nth, name in enumerate(names if moved else ()):
                by = [f"({at}, {place(moves[nth])})" for (_, moves), at in index.items() if any(moves[nth])]
                if by:
                    keys.append(f"{quoted(name)}: [{', '.join(by)}]")
            text += f", keys: {{{', '.join(keys)}}}" if keys else ""
            text += f"), ramp: {quoted(ramp)}"
            text += f", shade: {shade}" if shade else ""
            out.append(text + more + ")")
        return out

    def coat(self, document, index):
        """A creature's colour, and whether it shines."""
        ramp, shade, glows = self.ramp(document, index)
        return ramp, shade, ", glows: true" if glows else ""

    def piece(self, document, buffer, node, joint, turn):
        extras = node.get("extras") or {}
        at = own([row[3] for row in turn[:3]])
        text = f"(on: {quoted(joint)}"
        text += f", at: {place(at)}" if any(at) else ""
        when = conditions(str(extras.get("when", "")))
        if when:
            each = (f"({quoted(look)}, [{', '.join(map(quoted, may))}])" for look, may in when)
            text += f", when: [{', '.join(each)}]"
        if extras.get("swings"):
            text += f", tips: {quoted(str(extras['swings']))}"
        if extras.get("grows"):
            text += f", grows: {number(float(extras['grows']))}"
        if extras.get("drawn"):
            text += ", drawn: true"
        sheets = self.sheets(document, buffer, node["mesh"], turn, bool(extras.get("drawn")))
        lines = "".join(f"            {sheet},\n" for sheet in sheets)
        return f"        // {plain(node.get('name', ''))}\n        {text}, sheets: [\n{lines}        ]),\n"

    def roots(self, document):
        scene = document["scenes"][document.get("scene", 0)]
        return [document["nodes"][at] for at in scene.get("nodes", [])]

    def walk(self, document, node, joint, turn):
        """Every mesh under `node`, with the joint it goes with and where from there
        it is. What is named a guide is for the eye alone."""
        for at in node.get("children", []):
            child = document["nodes"][at]
            if (child.get("extras") or {}).get("guide"):
                continue
            if "mesh" in child:
                if joint is None:
                    raise ModelError(f"{plain(child['name'])} is on no joint: make it the child of one")
                own_turn = product(turn, matrix(child))
                yield child, joint, own_turn
                yield from self.walk(document, child, joint, own_turn)
            else:
                yield from self.walk(document, child, plain(child["name"]), IDENTITY)

    def figure(self, document, buffer, joints):
        """A creature's pieces, in the order of their names, which a program that
        writes them anew keeps."""
        found = []
        for root in self.roots(document):
            if "mesh" in root and not (root.get("extras") or {}).get("guide"):
                raise ModelError(f"{plain(root['name'])} is on no joint: make it the child of one")
            for node, joint, turn in self.walk(document, root, None, IDENTITY):
                name = plain(node["name"])
                try:
                    if joint not in joints:
                        raise ModelError(f"it is on `{joint}`, which is no joint of it: {', '.join(joints)}")
                    found.append((joint, node["name"], self.piece(document, buffer, node, joint, turn)))
                except ModelError as error:
                    raise ModelError(f"{name}: {error}") from None
        if not found:
            raise ModelError("it has no meshes")
        return "".join(text for *_, text in sorted(found))

    def shapes(self, document, buffer):
        """The things held, each a root of its own, about where it is held."""
        found = {}
        for root in self.roots(document):
            name = plain(root["name"])
            meshes = [(root, IDENTITY)] if "mesh" in root else []
            meshes += [(node, turn) for node, _, turn in self.walk(document, root, "", IDENTITY)]
            for node, turn in meshes:
                shift = own([row[3] for row in turn[:3]])
                if any(shift):
                    raise ModelError(f"{name}: apply the location of {plain(node['name'])}, so that it is held at its origin")
                try:
                    found.setdefault(name, []).extend(self.sheets(document, buffer, node["mesh"], turn))
                except ModelError as error:
                    raise ModelError(f"{name}: {error}") from None
        return found


class Tiles(Compiler):
    """Models into the sprites of a sheet; `ramps` those of the art's palette."""

    def coat(self, document, index):
        """A step of a ramp, and how opaque it is."""
        ramp, shade, _ = self.ramp(document, index)
        if self.colors:
            raise ModelError(f"the palette has no ramp {', '.join(self.colors)}: see data/art/palette.txt")
        material = document["materials"][index]
        clear = round(255 * material.get("pbrMetallicRoughness", {}).get("baseColorFactor", (1, 1, 1, 1))[3])
        return ramp, shade, f", clear: {clear}" if clear < 255 else ""

    def part(self, document, buffer, node, turn):
        """One thing in a picture: a mesh, or some under an empty."""
        extras, coats, at = node.get("extras") or {}, [], [row[3] for row in turn[:3]]
        own_turn = [row[:3] + [0.0] for row in turn[:3]] + [[0.0, 0.0, 0.0, 1.0]]
        todo = [(node, own_turn, True)]
        while todo:
            each, its, first = todo.pop(0)
            if (each.get("extras") or {}).get("guide"):
                continue
            its = its if first else product(its, matrix(each))
            if "mesh" in each:
                shift = own([row[3] for row in its[:3]])
                sheets = self.sheets(document, buffer, each["mesh"], its)
                if any(shift):
                    sheets = self.moved(sheets, shift)
                coats += sheets
            todo += [(document["nodes"][nth], its, False) for nth in each.get("children", [])]
        flags = "".join(f", {name}: true" for name in ("above", "plain", "floats") if extras.get(name))
        lines = "".join(f"            {coat},\n" for coat in coats)
        return f"        (at: {place(own(at))}{flags}, coats: [\n{lines}        ]),\n"

    @staticmethod
    def moved(sheets, shift):
        """`sheets` with every point `shift` farther."""
        def one(match):
            return place([round(float(v) * FINE) + by for v, by in zip(match.groups(), shift)])
        out = []
        for sheet in sheets:
            points, rest = sheet.split("], faces", 1)
            out.append(re.sub(r"\(([-\d.]+), ([-\d.]+), ([-\d.]+)\)", one, points) + "], faces" + rest)
        return out

    def sprites(self, document, buffer):
        """Each root is a sprite; where it stands among the others is for the eye."""
        found = {}
        for root in self.roots(document):
            name, extras = plain(root["name"]), root.get("extras") or {}
            turn = matrix(root)
            for row in turn[:3]:
                row[3] = 0.0
            try:
                parts = [self.part(document, buffer, root | {"children": []}, turn)] if "mesh" in root else []
                # By their names, as a program that writes them anew keeps those.
                children = [document["nodes"][nth] for nth in root.get("children", [])]
                for child in sorted(children, key=lambda it: it["name"]):
                    if not (child.get("extras") or {}).get("guide"):
                        parts.append(self.part(document, buffer, child, product(turn, matrix(child))))
            except ModelError as error:
                raise ModelError(f"{name}: {error}") from None
            if name in found:
                raise ModelError(f"{name} is there twice")
            cells = str(extras.get("cells", "1 1")).split()
            if len(cells) != 2 or not all(each.isdigit() for each in cells):
                raise ModelError(f"{name}: `cells` is how many across and down, as `3 3`")
            wraps = ", wraps: true" if extras.get("wraps") else ""
            found[name] = f"    {quoted(name)}: (cells: ({', '.join(cells)}){wraps}, parts: [\n{''.join(parts)}    ]),\n"
        return found


def sheets(folder=MODELS, palette=f"{DATA}/art/palette.txt", figures=FIGURES):
    """The sprites of every sheet there is a model of, each by its name as the game's
    painter reads it."""
    with open(palette) as file:
        ramps = re.findall(r"(?m)^ramp (\w+):", file.read())
    with open(figures) as file:
        _, creatures = game(file.read())
    made = {}
    for name in sorted(os.listdir(folder)):
        stem = name[:-4]
        if not name.endswith(".glb") or stem == TOOLS or stem in creatures:
            continue
        try:
            made[stem] = Tiles(ramps + ["ink", "glint"]).sprites(*read(os.path.join(folder, name)))
        except ModelError as error:
            raise ModelError(f"{folder}/{name}: {error}") from None
    return made


def sheeted(*where):
    """`sheets` as one text."""
    made = "".join(f"{quoted(stem)}: {{\n{''.join(text for _, text in sorted(sprites.items()))}}},\n"
                   for stem, sprites in sheets(*where).items())
    return f"{{\n{made}}}\n"


def block(text, name, opens="{", closes="}"):
    """What is between the brackets after `name:` in the game's own notation."""
    start = re.search(rf"(?m)^\s*{re.escape(name)}:\s*\{opens}", text)
    if not start:
        raise ModelError(f"no `{name}`")
    depth, at = 1, start.end()
    while depth:
        depth += {opens: 1, closes: -1}.get(text[at], 0)
        at += 1
    return text[start.end():at - 1]


def game(text):
    """The colours `figures.ron` has by name, and the joints of each figure."""
    ramps = re.findall(r'"([\w-]+)":\s*"[0-9a-f]{6}"', block(text, "ramps"))
    joints = {}
    figures = block(text, "figures")
    for match in re.finditer(r'(?m)^        "([\w-]+)": \(', figures):
        rest = re.search(r"rest:\s*\{([^}]*)\}", figures[match.end():])
        joints[match.group(1)] = re.findall(r'"([\w-]+)":', rest.group(1)) if rest else []
    return ramps, joints


def compiled(folder=MODELS, figures=FIGURES):
    """The text of `models.ron`."""
    with open(figures) as file:
        ramps, joints = game(file.read())
    compiler, made, shapes = Compiler(ramps), "", {}
    for name in sorted(os.listdir(folder)):
        stem = name[:-4]
        sheet = os.path.exists(f"{DATA}/art/{stem}.png")
        if not name.endswith(".glb") or (sheet and stem not in joints):
            continue
        try:
            document, buffer = read(os.path.join(folder, name))
            if stem == TOOLS:
                shapes = compiler.shapes(document, buffer)
            elif stem not in joints:
                raise ModelError(f"the game has no creature of that name: {', '.join(joints)}")
            else:
                made += f"    {quoted(stem)}: [\n{compiler.figure(document, buffer, joints[stem])}    ],\n"
        except ModelError as error:
            raise ModelError(f"{folder}/{name}: {error}") from None
    held = "".join(f"    {quoted(name)}: [\n" + "".join(f"        {sheet},\n" for sheet in sheets) + "    ],\n"
                   for name, sheets in sorted(shapes.items()))
    colors = "".join(f"    {quoted(name)}: {quoted(color)},\n" for name, color in sorted(compiler.colors.items()))
    return ("// Generated by scripts/art/models.py from data/art/models/*.glb. Do not edit: change\n"
            "// the models (scripts/art/MODELS.md).\n"
            f"(\nramps: {{\n{colors}}},\nshapes: {{\n{held}}},\nfigures: {{\n{made}}},\n)\n")


def main(argv):
    try:
        if "--sheets" in argv:
            text = sheeted()
            with open(argv[argv.index("--sheets") + 1], "w") as file:
                file.write(text)
            return 0
        text = compiled()
    except ModelError as error:
        print(error, file=sys.stderr)
        return 1
    if "--check" in argv:
        try:
            with open(OUT) as file:
                same = file.read() == text
        except FileNotFoundError:
            same = False
        if not same:
            print(f"{OUT} is not what scripts/art/models.py makes: run it", file=sys.stderr)
        return 0 if same else 1
    with open(OUT, "w") as file:
        file.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
