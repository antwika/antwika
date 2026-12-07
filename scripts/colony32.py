"""The colony drawn at 32 by 32 pixels a tile (D-147): its rock, ore and
floor drawn by their neighbours, so that the cave reads as one mass of
rock with faces where it meets the floor; its water, dwarves, beds,
mushroom, stairs and first workshops drawn anew. What is not drawn here
the tileset script draws from the 16-pixel art: things as icons in the
middle of a tile, all else doubled.

A tile drawn by its neighbours is named `{name}-{mask}-{variant}`: its
mask the neighbours of the same, north 1, east 2, south 4, west 8; its
variant its place in a square of two tiles a side, across and then down,
so that the pattern of the rock and the flagstones joins up from tile to
tile and repeats only every other tile."""

T = 32
PERIOD = 2
CLEAR = (0, 0, 0, 0)


def hexc(h, a=255):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), a)


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c[:3]) + (c[3],)


def noise(x, y, seed):
    n = (x * 374761393 + y * 668265263 + seed * 2246822519) & 0xFFFFFFFF
    n = (n ^ (n >> 13)) * 1274126177 & 0xFFFFFFFF
    return (n ^ (n >> 16)) / 0xFFFFFFFF


class Sprite:
    """A tile being drawn, pixel by pixel."""

    def __init__(self, fill=CLEAR):
        self.p = [[fill] * T for _ in range(T)]

    def set(self, x, y, c):
        if 0 <= x < T and 0 <= y < T:
            self.p[y][x] = c

    def get(self, x, y):
        return self.p[y][x] if 0 <= x < T and 0 <= y < T else CLEAR

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.set(x, y, c)

    def ellipse(self, cx, cy, rx, ry, c):
        for y in range(T):
            for x in range(T):
                if ((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2 <= 1.0:
                    self.set(x, y, c)

    def line(self, x0, y0, x1, y1, c, width=1):
        dx, dy = abs(x1 - x0), -abs(y1 - y0)
        sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
        err = dx + dy
        while True:
            for w in range(width):
                self.set(x0 + w, y0, c)
            if x0 == x1 and y0 == y1:
                break
            e2 = 2 * err
            if e2 >= dy:
                err += dy
                x0 += sx
            if e2 <= dx:
                err += dx
                y0 += sy

    def outline(self, c):
        """A dark line round everything drawn, outside it."""
        edge = [
            (x, y)
            for y in range(T)
            for x in range(T)
            if self.p[y][x][3] == 0
            and any(self.get(x + dx, y + dy)[3] > 0 and self.get(x + dx, y + dy) != c
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
        ]
        for x, y in edge:
            self.set(x, y, c)

    def rows(self):
        return [list(row) for row in self.p]


def neighbours(mask):
    """Whether the tile north, east, south and west is the same."""
    return bool(mask & 1), bool(mask & 2), bool(mask & 4), bool(mask & 8)


# ---- Rock and ore -----------------------------------------------------------

CELL = 16
SPAN = T * PERIOD  # the pattern's width, after which it repeats
CELLS = SPAN // CELL


def _point(cx, cy):
    cx, cy = cx % CELLS, cy % CELLS
    return (cx * CELL + 2 + int(noise(cx, cy, 71) * (CELL - 4)),
            cy * CELL + 2 + int(noise(cx, cy, 72) * (CELL - 4)))


def _facets(x, y):
    """The nearest of the rock's facet points to the pixel at `(x, y)` of
    the pattern, and how much nearer than the next, the pattern repeating
    every `SPAN` pixels."""
    cx, cy = x // CELL, y // CELL
    found = []
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            px, py = _point(cx + dx, cy + dy)
            px += (cx + dx - (cx + dx) % CELLS) * CELL
            py += (cy + dy - (cy + dy) % CELLS) * CELL
            found.append(((x - px) ** 2 + (y - py) ** 2, (px, py), ((cx + dx) % CELLS, (cy + dy) % CELLS)))
    found.sort()
    return found[0], found[1]


ROCK_HI, ROCK_MID, ROCK_LO = hexc("7d6c5a"), hexc("5f5143"), hexc("40362d")
CREVICE = hexc("2a221c")
FACE, FACE_D, RIM = hexc("4a3d31"), hexc("33291f"), hexc("8e7c66")
FACE_H = 9


def _crevice(x, y):
    """Whether the pixel at `(x, y)` of the pattern lies between two
    boulders."""
    (d1, _, _), (d2, _, _) = _facets(x, y)
    return d2 ** 0.5 - d1 ** 0.5 < 1.1


def rock(mask, variant):
    """Rock: boulders lit from the top left, each bevelled, lit along its
    upper edge and shadowed along its lower; a face where open floor
    lies south, a crevice at an open side."""
    north, east, south, west = neighbours(mask)
    ox, oy = (variant % PERIOD) * T, (variant // PERIOD) * T
    s = Sprite()
    for y in range(T):
        for x in range(T):
            X, Y = ox + x, oy + y
            if not south and y >= T - FACE_H:
                depth = y - (T - FACE_H)
                c = FACE if noise(X, 0, 5) > 0.35 else FACE_D
                c = shade(c, 1.05 - 0.04 * depth + 0.1 * noise(X, Y, 6))
                s.set(x, y, RIM if depth == 0 else CREVICE if depth == FACE_H - 1 else c)
                continue
            if _crevice(X, Y):
                s.set(x, y, CREVICE)
                continue
            (_, p1, c1), _ = _facets(X, Y)
            # How far toward the light, the top left, within its boulder.
            lit = ((p1[0] - X) + (p1[1] - Y)) / CELL
            base = ROCK_HI if lit > 0.5 else ROCK_MID if lit > -0.45 else ROCK_LO
            f = 0.9 + 0.18 * noise(c1[0], c1[1], 9) + 0.05 * noise(X, Y, 3) + 0.08 * max(-1.0, min(1.0, lit))
            if _crevice(X, Y - 1) or _crevice(X - 1, Y):
                f *= 1.22
            elif _crevice(X, Y + 1) or _crevice(X + 1, Y):
                f *= 0.78
            s.set(x, y, shade(base, f))
    for y in range(T):
        if not west:
            s.set(0, y, CREVICE)
        if not east:
            s.set(T - 1, y, CREVICE)
    if not north:
        for x in range(T):
            s.set(x, 0, CREVICE)
            s.set(x, 1, shade(s.get(x, 1), 1.15))
    return s


GOLD, GOLD_L, GOLD_D = hexc("e9b83a"), hexc("fff1a8"), hexc("8f6116")


def ore(mask, variant):
    """Gold ore: the rock, with nuggets that catch the light."""
    s = rock(mask, variant)
    _, _, south, _ = neighbours(mask)
    spots = [(7, 6), (19, 4), (12, 13), (24, 12), (16, 19), (5, 18)]
    if not south:
        spots = [(x, y) for x, y in spots if y < T - FACE_H - 3] + [(11, 26), (22, 27)]
    big = [(1, 0), (2, 0), (0, 1), (1, 1), (2, 1), (3, 1), (0, 2), (1, 2), (2, 2), (3, 2), (1, 3), (2, 3)]
    small = [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1), (1, 2)]
    for i, (cx, cy) in enumerate(spots):
        cx = (cx + 5 * variant) % (T - 5) + 1
        shape = big if i % 2 == 0 else small
        for dx, dy in shape:
            s.set(cx + dx, cy + dy, GOLD)
        lowest = max(dy for _, dy in shape)
        for dx, dy in shape:
            if dy == lowest:
                s.set(cx + dx, cy + dy, GOLD_D)
        s.set(cx + 1, cy, GOLD_L)
        s.set(cx + 1, cy + 1, GOLD_L)
    for cx, cy in [(3, 10), (27, 20), (21, 8)]:
        s.set(cx, cy, GOLD_L)
    return s


# ---- Floor ------------------------------------------------------------------

FLOOR = hexc("4e3d31")
SEAM, SEAM_L = hexc("33271f"), hexc("5c4a3c")
# Flagstone seams over the pattern of two tiles a side: rows and columns.
_ROWS = [(0, 21, 0), (22, 63, 9), (0, 30, 22), (31, 63, 30), (0, 12, 41), (13, 50, 47), (51, 63, 38)]
_COLUMNS = [(21, 0, 22), (40, 9, 30), (12, 22, 41), (30, 22, 47), (50, 30, 47), (8, 41, 63), (36, 47, 63), (58, 38, 63)]


def floor(mask, variant):
    """Worn flagstones, shadowed under a wall north and beside one east
    or west; the mask, here, the rock round it."""
    north, east, _, west = neighbours(mask)
    ox, oy = (variant % PERIOD) * T, (variant // PERIOD) * T
    s = Sprite()
    for y in range(T):
        for x in range(T):
            s.set(x, y, shade(FLOOR, 0.9 + 0.2 * noise(ox + x, oy + y, 11)))
    for x0, x1, row in _ROWS:
        for X in range(x0, x1 + 1):
            for Y, c in ((row, SEAM), (row + 1, SEAM_L)):
                if ox <= X < ox + T and oy <= Y < oy + T:
                    s.set(X - ox, Y - oy, c)
    for column, y0, y1 in _COLUMNS:
        for Y in range(y0, y1 + 1):
            for X, c in ((column, SEAM), (column + 1, SEAM_L)):
                if ox <= X < ox + T and oy <= Y < oy + T:
                    s.set(X - ox, Y - oy, c)
    for i in range(6):
        x, y = int(noise(i, 1, variant) * T), int(noise(i, 2, variant) * T)
        s.set(x, y, hexc("6b5848"))
    for y in range(T):
        for x in range(T):
            f = 1.0
            if north and y < 6:
                f *= 0.55 + 0.075 * y
            if west and x < 3:
                f *= 0.72 + 0.09 * x
            if east and x > T - 4:
                f *= 0.72 + 0.09 * (T - 1 - x)
            s.set(x, y, shade(s.get(x, y), f))
    return s


CAVE, CAVE_D, CAVE_L = hexc("3d342d"), hexc("2a231e"), hexc("554a40")


def cave(mask, variant):
    """A cave's natural floor (D-151): uneven stone, mottled in broad
    patches, pebbles and a crack or two, damp hollows darker; no seams, as
    no dwarf laid it. Shadowed by the rock round it as the floor is."""
    north, east, _, west = neighbours(mask)
    ox, oy = (variant % PERIOD) * T, (variant // PERIOD) * T
    s = Sprite()
    def smooth(px, py, cell, seed):
        """Noise eased between the corners of cells `cell` pixels wide,
        wrapping every pattern, so that the tiles join."""
        cells = SPAN // cell
        gx, gy = px / cell, py / cell
        x0, y0 = int(gx), int(gy)
        fx, fy = gx - x0, gy - y0
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        at = lambda cx, cy: noise(cx % cells, cy % cells, seed)
        top = at(x0, y0) * (1 - fx) + at(x0 + 1, y0) * fx
        bottom = at(x0, y0 + 1) * (1 - fx) + at(x0 + 1, y0 + 1) * fx
        return top * (1 - fy) + bottom * fy

    for y in range(T):
        for x in range(T):
            broad = smooth(ox + x, oy + y, 8, 51)
            fine = noise(ox + x, oy + y, 52)
            n = broad * 0.7 + fine * 0.3
            c = CAVE_D if n < 0.3 else CAVE_L if n > 0.72 else CAVE
            s.set(x, y, shade(c, 0.92 + 0.16 * fine))
    # Pebbles, lit on top.
    for i in range(9):
        x = int(noise(i, 1, 60 + variant) * (T - 3)) + 1
        y = int(noise(i, 2, 60 + variant) * (T - 3)) + 1
        big = noise(i, 3, 60 + variant) > 0.6
        s.set(x, y, hexc("6a5d50"))
        s.set(x, y + 1, hexc("2a231e"))
        if big:
            s.set(x + 1, y, hexc("5c5044"))
            s.set(x + 1, y + 1, hexc("2a231e"))
    # A crack.
    if noise(0, 4, 70 + variant) > 0.35:
        x = int(noise(0, 5, 70 + variant) * (T - 10)) + 4
        y = int(noise(0, 6, 70 + variant) * (T - 10)) + 4
        for k in range(7):
            s.set(x, y, hexc("1e1915"))
            x += 1
            y += 1 if noise(k, 7, 70 + variant) > 0.5 else 0
    for y in range(T):
        for x in range(T):
            f = 1.0
            if north and y < 6:
                f *= 0.55 + 0.075 * y
            if west and x < 3:
                f *= 0.72 + 0.09 * x
            if east and x > T - 4:
                f *= 0.72 + 0.09 * (T - 1 - x)
            s.set(x, y, shade(s.get(x, y), f))
    return s


GRASS, GRASS_D, GRASS_L = hexc("4f7a35"), hexc("3a5c27"), hexc("79a850")


def grass(mask, variant):
    """The surface (D-150): short grass in two greens, tufts and a flower
    now and then, the pattern two tiles a side; shadowed under rock north
    and beside it east or west, as the floor is."""
    north, east, _, west = neighbours(mask)
    ox, oy = (variant % PERIOD) * T, (variant // PERIOD) * T
    s = Sprite()
    for y in range(T):
        for x in range(T):
            n = noise((ox + x) // 3, (oy + y) // 3, 21) * 0.6 + noise(ox + x, oy + y, 22) * 0.4
            s.set(x, y, GRASS_D if n < 0.3 else GRASS_L if n > 0.78 else GRASS)
    # Tufts: a few blades, light at the tip.
    for i in range(7):
        x = int(noise(i, 3, 30 + variant) * (T - 4)) + 2
        y = int(noise(i, 4, 30 + variant) * (T - 6)) + 4
        for dx, h in ((-1, 2), (0, 3), (1, 2)):
            for k in range(h):
                s.set(x + dx, y - k, GRASS_L if k == h - 1 else GRASS_D)
    # Now and then a flower.
    for i, c in enumerate([hexc("f2e266"), hexc("f0f0f0"), hexc("e07aa0")]):
        if noise(i, 5, 40 + variant) > 0.55:
            x = int(noise(i, 6, 40 + variant) * (T - 4)) + 2
            y = int(noise(i, 7, 40 + variant) * (T - 4)) + 2
            for dx, dy in ((0, -1), (-1, 0), (1, 0), (0, 1)):
                s.set(x + dx, y + dy, c)
            s.set(x, y, hexc("d89a2a"))
    for y in range(T):
        for x in range(T):
            f = 1.0
            if north and y < 6:
                f *= 0.55 + 0.075 * y
            if west and x < 3:
                f *= 0.72 + 0.09 * x
            if east and x > T - 4:
                f *= 0.72 + 0.09 * (T - 1 - x)
            s.set(x, y, shade(s.get(x, y), f))
    return s


def hole():
    """A hole in the floor, down to the level below: dark, its rim lit."""
    s = Sprite(hexc("120d0a"))
    for y in range(T):
        for x in range(T):
            d = min(x, y, T - 1 - x, T - 1 - y)
            if d < 3:
                s.set(x, y, shade(hexc("3a2d23"), 0.6 + 0.15 * d))
    s.rect(3, 3, 28, 4, hexc("070504"))
    return s


def water():
    """Water, deep and still, its ripples kept off the edges, so that a
    pool of many tiles reads as one."""
    s = Sprite()
    deep = hexc("1d4a7e")
    for y in range(T):
        for x in range(T):
            s.set(x, y, shade(deep, 0.94 + 0.1 * noise(x, y, 4)))
    for y0, x0, ln in [(6, 4, 9), (15, 16, 10), (24, 6, 8)]:
        for i in range(ln):
            s.set(x0 + i, y0 + (1 if i in (0, ln - 1) else 0), hexc("7cbcef"))
    for x, y in [(11, 10), (26, 20), (5, 28)]:
        s.set(x, y, hexc("e8f6ff"))
    return s


def puddle():
    """Water lying on the floor (D-216): a thin pool, its edge ragged,
    the floor showing round it."""
    s = Sprite()
    deep, light = hexc("2c5f96", 190), hexc("8cc6f0", 220)
    for y in range(T):
        for x in range(T):
            dx, dy = (x + 0.5 - 16) / 12, (y + 0.5 - 17) / 8
            wobble = 0.12 * noise(x, y, 9)
            if dx * dx + dy * dy <= 1 - wobble:
                s.set(x, y, shade(deep, 0.95 + 0.1 * noise(x, y, 5)))
    for i in range(7):
        s.set(10 + i, 14, light)
    s.set(20, 19, hexc("e8f6ff", 230))
    return s


def stairs_down():
    """Steps cut down into the rock, darker as they go."""
    s = Sprite(hexc("1a1410"))
    for i in range(5):
        y0 = 4 + i * 5
        c = shade(hexc("8a7966"), 1.0 - 0.15 * i)
        s.rect(4 + i * 2, y0, 27 - i * 2, y0 + 3, c)
        s.rect(4 + i * 2, y0, 27 - i * 2, y0, shade(c, 1.25))
    s.outline(hexc("0d0a08"))
    return s


# ---- Dwarves ------------------------------------------------------------------

SKIN, SKIN_D = hexc("e8b48c"), hexc("c48d68")
BEARD, BEARD_D, BEARD_L = hexc("b5562a"), hexc("7e3519"), hexc("d9794a")
HELM, HELM_L, HELM_D = hexc("9aa3ad"), hexc("d4dbe2"), hexc("5d646c")
TUNIC, TUNIC_D, TUNIC_L = hexc("3a5d9c"), hexc("27406f"), hexc("5a80c2")
BELT, BUCKLE, BOOT = hexc("5a3a22"), hexc("e3c15a"), hexc("3b2a1e")
WOOD, WOOD_D = hexc("9c6b3d"), hexc("6b4526")
IRON, IRON_L = hexc("8c939b"), hexc("dfe5ea")
INK = hexc("1c120d")


def _body(s, sitting=False):
    """Legs, body and belt."""
    if not sitting:
        s.rect(11, 25, 14, 29, TUNIC_D)
        s.rect(17, 25, 20, 29, TUNIC_D)
        s.rect(10, 29, 15, 31, BOOT)
        s.rect(16, 29, 21, 31, BOOT)
    s.ellipse(16, 21, 8, 7, TUNIC)
    s.rect(9, 20, 23, 25, TUNIC)
    for y in range(15, 26):
        s.set(9, y, TUNIC_D)
        s.set(23, y, TUNIC_D)
    s.rect(11, 17, 13, 21, TUNIC_L)
    s.rect(9, 23, 23, 24, BELT)
    s.rect(15, 23, 17, 24, BUCKLE)


def _head(s, eyes=True):
    """Head, beard, helm."""
    s.ellipse(16, 11, 6, 6, SKIN)
    s.set(10, 12, SKIN_D)
    s.set(22, 12, SKIN_D)
    s.ellipse(16, 17, 7, 6, BEARD)
    s.rect(11, 14, 21, 17, BEARD)
    for x in (12, 15, 18, 20):
        s.line(x, 15, x, 21, BEARD_D)
    for x in (13, 17):
        s.line(x, 14, x, 19, BEARD_L)
    s.rect(14, 21, 18, 23, BEARD)
    s.set(16, 24, BEARD)
    s.rect(12, 13, 20, 14, BEARD_D)
    s.rect(15, 11, 17, 13, SKIN_D)
    s.set(15, 11, SKIN)
    if eyes:
        for x in (13, 19):
            s.set(x, 10, hexc("1e1410"))
            s.set(x, 9, hexc("3a2a20"))
    else:
        for x in (13, 19):
            s.rect(x - 1, 10, x, 10, hexc("3a2a20"))
    s.ellipse(16, 7, 8, 6, HELM)
    s.rect(8, 7, 24, 8, HELM)
    s.rect(7, 8, 25, 9, HELM_D)
    s.line(10, 4, 13, 2, HELM_L)
    for x in (10, 14, 18, 22):
        s.set(x, 8, HELM_L)
    s.rect(15, 1, 17, 7, HELM_D)
    s.set(16, 2, HELM_L)


def dwarf(task):
    """A dwarf at a task: mining, a pick over its shoulder; drinking, a
    waterskin raised; eating, a mushroom in hand; sleeping, lying with
    its eyes shut; talking, a hand raised."""
    s = Sprite()
    if task == "sleep":
        # Lying on its side, head to the left.
        s.rect(8, 20, 28, 26, TUNIC)
        s.rect(8, 20, 28, 21, TUNIC_L)
        s.rect(26, 21, 30, 25, BOOT)
        s.rect(15, 20, 16, 26, BELT)
        s.ellipse(7, 22, 5, 5, SKIN)
        s.ellipse(9, 25, 4, 3, BEARD)
        s.rect(4, 21, 6, 21, hexc("3a2a20"))
        s.ellipse(5, 18, 5, 3, HELM)
        s.rect(1, 18, 9, 19, HELM_D)
        for i, (x, y) in enumerate([(20, 9), (24, 5), (28, 1)]):
            size = 2 + i
            s.line(x, y, x + size, y, hexc("e8f0ff"))
            s.line(x + size, y, x, y + size, hexc("e8f0ff"))
            s.line(x, y + size, x + size, y + size, hexc("e8f0ff"))
        s.outline(INK)
        return s
    if task == "mine":
        s.line(20, 27, 28, 6, WOOD, 2)
        s.line(21, 27, 29, 6, WOOD_D)
        for i, (x, y) in enumerate([(22, 4), (23, 4), (24, 5), (25, 5), (26, 5), (27, 5), (28, 5), (29, 6), (30, 7), (31, 9)]):
            s.set(x, y, IRON)
            s.set(x, y - 1, IRON_L if i < 7 else IRON)
        s.set(21, 5, IRON)
    _body(s)
    # Arms.
    s.rect(6, 17, 8, 23, TUNIC)
    s.rect(6, 23, 8, 25, SKIN)
    if task == "chat":
        s.rect(23, 9, 25, 18, TUNIC)
        s.rect(23, 6, 26, 9, SKIN)
    else:
        s.rect(23, 17, 25, 22, TUNIC)
        s.rect(23, 21, 26, 23, SKIN)
    if task == "drink":
        s.rect(22, 15, 27, 22, hexc("8a6a3f"))
        s.rect(22, 15, 27, 16, hexc("b08a55"))
        s.rect(24, 12, 25, 14, hexc("5a4022"))
    if task == "eat":
        s.ellipse(25, 18, 4, 3, hexc("c0392b"))
        s.set(24, 17, hexc("fbf6ea"))
        s.rect(24, 20, 26, 22, hexc("efe6cf"))
    _head(s)
    s.outline(INK)
    return s


# ---- Furniture and things -----------------------------------------------------

def bed(stone=False):
    """A bed: a straw pallet, a red blanket, a pillow; of stone, or on a
    wooden frame."""
    s = Sprite()
    frame, frame_d = (hexc("8f8576"), hexc("605848")) if stone else (hexc("8a5a32"), hexc("5d3b1f"))
    s.rect(4, 3, 27, 29, frame)
    s.rect(4, 27, 27, 29, frame_d)
    s.rect(6, 5, 25, 26, hexc("d6b562"))
    s.rect(7, 6, 24, 11, hexc("efe8d6"))
    s.rect(7, 10, 24, 11, hexc("c8bea6"))
    s.rect(6, 13, 25, 26, hexc("9c2f33"))
    s.rect(6, 13, 25, 14, hexc("c24a4c"))
    for y in (17, 21):
        s.rect(6, y, 25, y, hexc("641c20"))
    s.rect(24, 13, 25, 26, hexc("641c20"))
    s.outline(hexc("231b15"))
    return s


def mushroom():
    """A cave mushroom, the size of the other crops: a red cap flecked
    white on a pale stem."""
    s = Sprite()
    s.rect(14, 17, 17, 23, hexc("efe6cf"))
    s.rect(17, 17, 17, 23, hexc("c9bc9c"))
    s.ellipse(15.5, 23, 4, 1.5, hexc("efe6cf"))
    s.ellipse(15.5, 14, 8, 5, hexc("c0392b"))
    s.rect(8, 15, 23, 17, hexc("7d1f17"))
    s.ellipse(15.5, 13.5, 7.5, 4.5, hexc("c0392b"))
    s.ellipse(13, 12, 3, 2, hexc("e8614f"))
    for cx, cy, r in [(12, 13, 1.2), (16.5, 11.5, 1.3), (20, 14, 1.1)]:
        s.ellipse(cx, cy, r, r, hexc("fbf6ea"))
    s.outline(hexc("2a0f0c"))
    return s


BARK, BARK_D, BARK_L = hexc("6b4a2b"), hexc("44301b"), hexc("8d6842")
LEAF_D, LEAF, LEAF_L, LEAF_W = hexc("2c5e27"), hexc("3d8034"), hexc("5ea447"), hexc("8cc860")


def _crown(s, blobs, seed):
    """A crown of leaves: overlapping round clumps, dark below and to the
    right, lit above and to the left, flecked where the light catches
    single leaves."""
    for cx, cy, r in blobs:
        s.ellipse(cx + 0.8, cy + 1.0, r, r * 0.9, LEAF_D)
    for cx, cy, r in blobs:
        s.ellipse(cx, cy, r - 0.6, r * 0.9 - 0.6, LEAF)
    for cx, cy, r in blobs:
        s.ellipse(cx - r * 0.3, cy - r * 0.3, r * 0.5, r * 0.45, LEAF_L)
    for y in range(T):
        for x in range(T):
            c = s.get(x, y)
            if c in (LEAF, LEAF_L) and noise(x, y, seed) > 0.86:
                s.set(x, y, LEAF_W if c == LEAF_L else LEAF_L)
            elif c == LEAF and noise(x, y, seed + 1) > 0.9:
                s.set(x, y, LEAF_D)


def _shadow(s, cx, cy, rx, ry):
    """The tree's shadow on the grass, under what is drawn, unoutlined."""
    for y in range(T):
        for x in range(T):
            inside = ((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2 <= 1.0
            if inside and s.get(x, y)[3] == 0:
                s.set(x, y, (16, 30, 12, 150))


def tree(stage):
    """A tree of the surface (D-153), as it grows: a sapling, a thin stem
    with leaves in pairs up it and a bud; a young tree, a slim trunk under
    a small round crown; and grown, a thick trunk flaring at its foot
    under a broad crown; each with its shadow on the grass."""
    s = Sprite()
    if stage == 0:
        s.rect(15, 16, 15, 27, BARK)
        s.set(15, 27, BARK_D)
        for y, left in ((24, True), (21, False), (18, True)):
            x = 12.5 if left else 18.5
            s.ellipse(x, y + 0.5, 2.6, 1.3, LEAF)
            s.set(int(x) + (1 if left else -1), y, LEAF_L)
            s.set(int(x), y, LEAF_L)
        s.ellipse(15.5, 14.5, 1.5, 2.2, LEAF_L)
        s.set(15, 13, LEAF_W)
        s.outline(hexc("16240f"))
        _shadow(s, 15.5, 28.5, 4, 1.2)
        return s
    if stage == 1:
        s.rect(14, 16, 17, 28, BARK)
        s.rect(14, 16, 14, 28, BARK_L)
        s.rect(17, 16, 17, 28, BARK_D)
        _crown(s, [(16, 11, 7), (11, 14, 4.5), (21, 14, 4.5), (16, 6, 4.5)], 81)
        s.outline(hexc("16240f"))
        _shadow(s, 16, 29, 7, 1.6)
        return s
    # The trunk, flaring at its foot.
    for y in range(15, 29):
        flare = max(0, y - 24)
        s.rect(13 - flare, y, 18 + flare, y, BARK)
        s.set(13 - flare, y, BARK_L)
        s.set(18 + flare, y, BARK_D)
    for x, y in ((15, 18), (16, 19), (16, 22), (15, 23), (15, 26), (17, 26)):
        s.set(x, y, BARK_D)
    _crown(s, [(16, 10, 9), (8, 13, 6), (24, 13, 6), (11, 5, 5.5), (21, 5, 5.5), (16, 16, 5)], 83)
    s.outline(hexc("16240f"))
    _shadow(s, 16, 29.5, 12, 2)
    return s


def goat():
    """A cave goat (D-157), side on, facing left: a shaggy grey-brown
    body on four thin legs, a short tail up, a head with curled horns and
    a beard, a pale muzzle."""
    s = Sprite()
    coat, coat_d, coat_l = hexc("8a7d6b"), hexc("5e5446"), hexc("ab9e8a")
    horn, horn_d = hexc("d8ccb0"), hexc("9c8f72")
    # Legs, the far pair darker, and hooves.
    for x, c in ((10, coat_d), (13, coat), (21, coat_d), (24, coat)):
        s.rect(x, 21, x + 1, 27, c)
        s.rect(x, 28, x + 1, 28, hexc("2c2620"))
    # Body.
    s.ellipse(17.5, 17.5, 9.5, 5.5, coat)
    s.ellipse(18.5, 19.5, 8, 3, coat_d)
    s.ellipse(16, 15.5, 6, 2.2, coat_l)
    # Tail, up.
    s.rect(26, 12, 27, 14, coat_d)
    # Neck and head.
    s.rect(7, 12, 10, 18, coat)
    s.ellipse(7, 11.5, 3.6, 3, coat)
    s.ellipse(4.2, 13, 2.2, 1.8, hexc("c9bca6"))
    s.set(6, 10, hexc("1a1612"))
    # Horns, curling back.
    s.line(8, 9, 10, 6, horn, 1)
    s.line(10, 6, 12, 7, horn, 1)
    s.set(12, 8, horn_d)
    s.line(7, 9, 8, 6, horn_d, 1)
    # Beard.
    s.rect(4, 15, 5, 17, coat_d)
    s.outline(hexc("201b16"))
    return s


def _bench(s, top, top_l, leg):
    """A heavy workbench seen from the front: its top and two legs."""
    s.rect(2, 12, 29, 16, top)
    s.rect(2, 12, 29, 12, top_l)
    s.rect(4, 17, 7, 29, leg)
    s.rect(24, 17, 27, 29, leg)
    s.rect(4, 24, 27, 25, leg)


def forge():
    """A stone forge: a hood over a bed of glowing coals."""
    s = Sprite()
    stone, stone_d, stone_l = hexc("6f665c"), hexc("463f38"), hexc("948a7e")
    s.rect(3, 12, 28, 30, stone)
    s.rect(3, 12, 28, 13, stone_l)
    for y in (18, 24):
        s.rect(3, y, 28, y, stone_d)
    for x, y0 in [(10, 12), (20, 18), (12, 24), (24, 12)]:
        s.rect(x, y0, x, y0 + 5, stone_d)
    s.rect(7, 14, 24, 21, hexc("1b120d"))
    for y in range(16, 21):
        for x in range(8, 24):
            n = noise(x, y, 41)
            s.set(x, y, hexc("ffd24a") if n > 0.8 else hexc("f07a1c") if n > 0.4 else hexc("a8320f"))
    s.rect(6, 2, 25, 11, stone_d)
    s.rect(8, 0, 23, 2, stone_d)
    s.rect(6, 2, 25, 3, stone)
    s.outline(hexc("141010"))
    return s


def anvil():
    """An anvil on a stump: dark iron, a lit face, a horn to the left."""
    s = Sprite()
    iron, iron_d, iron_l = hexc("4b5058"), hexc("2c3036"), hexc("a6adb6")
    s.rect(9, 21, 23, 30, hexc("8a5a32"))
    s.rect(9, 21, 23, 22, hexc("b07a48"))
    for x in (12, 16, 20):
        s.line(x, 23, x, 30, hexc("5d3b1f"))
    s.ellipse(16, 21, 7, 2, hexc("b07a48"))
    s.rect(12, 15, 20, 20, iron)
    s.rect(10, 19, 22, 20, iron_d)
    s.rect(6, 10, 26, 14, iron)
    s.line(2, 12, 6, 13, iron)
    s.rect(3, 11, 6, 12, iron)
    s.rect(6, 10, 26, 10, iron_l)
    s.line(1, 10, 6, 10, iron_l)
    s.rect(6, 14, 26, 14, iron_d)
    s.set(24, 11, hexc("1a1c20"))
    s.outline(hexc("141210"))
    return s


def mason_bench():
    """A mason's bench: a stone block on it, a mallet and chisel."""
    s = Sprite()
    _bench(s, hexc("8a5a32"), hexc("b07a48"), hexc("5d3b1f"))
    s.rect(9, 5, 20, 11, hexc("a39a8b"))
    s.rect(9, 5, 20, 5, hexc("c9c0b0"))
    s.rect(19, 6, 20, 11, hexc("766e62"))
    s.line(22, 4, 27, 9, hexc("9c6b3d"), 2)
    s.rect(20, 2, 24, 5, hexc("c8b48a"))
    s.line(5, 10, 8, 6, hexc("8c939b"))
    s.outline(hexc("1c140f"))
    return s


def drafting_table():
    """A drafting table: a tilted board, a plan pinned to it."""
    s = Sprite()
    s.rect(6, 20, 8, 30, hexc("5d3b1f"))
    s.rect(23, 20, 25, 30, hexc("5d3b1f"))
    for y in range(4, 20):
        inset = (19 - y) // 4
        s.rect(3 + inset, y, 28 - inset, y, hexc("8a5a32"))
    for y in range(6, 18):
        inset = (19 - y) // 4
        s.rect(6 + inset, y, 25 - inset, y, hexc("e8e0c8"))
    for x0, y0, x1, y1 in [(9, 9, 20, 9), (9, 9, 9, 15), (14, 12, 22, 12), (18, 9, 18, 16)]:
        s.line(x0, y0, x1, y1, hexc("3a5d9c"))
    s.rect(23, 17, 25, 19, hexc("c0392b"))
    s.outline(hexc("1c140f"))
    return s


def hearth():
    """A hearth: a fire under a pot hung on a hook."""
    s = Sprite()
    stone, stone_d = hexc("6f665c"), hexc("463f38")
    for i, x in enumerate(range(3, 29, 4)):
        s.rect(x, 24 + (i % 2), x + 3, 30, stone if i % 2 else stone_d)
    for y in range(18, 25):
        for x in range(9, 23):
            n = noise(x, y, 42)
            if abs(x - 16) < (25 - y):
                s.set(x, y, hexc("ffd24a") if n > 0.75 else hexc("f07a1c") if n > 0.35 else hexc("a8320f"))
    s.line(5, 2, 5, 23, hexc("2c3036"))
    s.line(26, 2, 26, 23, hexc("2c3036"))
    s.line(5, 2, 26, 2, hexc("2c3036"))
    s.line(16, 2, 16, 7, hexc("2c3036"))
    s.ellipse(16, 12, 7, 5, hexc("3a3d44"))
    s.rect(9, 8, 23, 9, hexc("5d626b"))
    s.outline(hexc("141010"))
    return s


def still():
    """A still: a copper kettle, its pipe coiling to a jug."""
    s = Sprite()
    copper, copper_l, copper_d = hexc("c27a3a"), hexc("e9a868"), hexc("7d4a1f")
    s.ellipse(12, 19, 9, 9, copper)
    s.ellipse(9, 15, 4, 4, copper_l)
    s.rect(4, 27, 20, 29, copper_d)
    s.rect(10, 7, 14, 11, copper)
    s.rect(10, 7, 14, 7, copper_l)
    s.line(14, 8, 25, 8, copper_d, 1)
    s.line(25, 8, 25, 18, copper_d)
    for y in (11, 14, 17):
        s.line(22, y, 28, y, copper)
    s.rect(22, 21, 28, 29, hexc("7b8f9e"))
    s.rect(22, 21, 28, 22, hexc("aebfcb"))
    s.outline(hexc("2a170a"))
    return s


def jeweller_bench():
    """A jeweller's bench: a lens on a stand, cut gems glinting."""
    s = Sprite()
    _bench(s, hexc("6b3f25"), hexc("94603d"), hexc("4a2a17"))
    s.line(7, 11, 7, 3, hexc("b08a40"))
    s.ellipse(11, 4, 4, 3, hexc("cfe9f5"))
    s.ellipse(11, 4, 2, 1.5, hexc("ffffff"))
    for cx, c in [(18, hexc("d23a5a")), (22, hexc("3aa0d2")), (26, hexc("4ad27a"))]:
        s.rect(cx - 1, 9, cx + 1, 11, c)
        s.set(cx - 1, 9, hexc("ffffff"))
    s.outline(hexc("1c140f"))
    return s


def trader():
    """The trader: a dwarf in a wide hat and a green apron, a purse held
    out."""
    s = Sprite()
    _body(s)
    green, green_d, green_l = hexc("3c8a4a"), hexc("27602f"), hexc("5cae68")
    s.rect(11, 17, 21, 27, green)
    s.rect(11, 17, 12, 27, green_l)
    s.rect(20, 17, 21, 27, green_d)
    s.rect(14, 20, 18, 22, green_d)
    s.rect(6, 17, 8, 23, TUNIC)
    s.rect(6, 23, 8, 25, SKIN)
    s.rect(23, 17, 25, 21, TUNIC)
    s.rect(23, 20, 26, 22, SKIN)
    s.ellipse(27, 22, 3, 3, hexc("8a5a32"))
    s.rect(26, 18, 28, 19, hexc("e3c15a"))
    _head(s)
    hat, hat_d, band = hexc("4a3a2e"), hexc("2e241c"), hexc("c0392b")
    s.rect(7, 0, 25, 8, CLEAR)
    s.ellipse(16, 5, 7, 5, hat)
    s.rect(9, 3, 23, 7, hat)
    s.rect(9, 6, 23, 6, band)
    s.rect(4, 8, 28, 9, hat_d)
    s.rect(5, 7, 27, 7, hat)
    s.outline(INK)
    return s


def market():
    """The trader's stall: a striped awning on two posts, a counter with
    wares on it."""
    s = Sprite()
    red, red_d, cloth, cloth_d = hexc("c0392b"), hexc("8a2418"), hexc("f0ead8"), hexc("c8bea6")
    wood, wood_l, wood_d = hexc("8a5a32"), hexc("b07a48"), hexc("5d3b1f")
    s.rect(3, 6, 5, 30, wood_d)
    s.rect(26, 6, 28, 30, wood_d)
    for y in range(1, 9):
        for x in range(1, 31):
            stripe = (x - 1) // 4 % 2 == 0
            s.set(x, y, (red if y < 7 else red_d) if stripe else (cloth if y < 7 else cloth_d))
    for x in range(1, 31):
        if (x - 1) // 4 % 2 == 0 and (x - 1) % 4 in (1, 2):
            s.set(x, 9, red_d)
    s.rect(2, 19, 29, 22, wood)
    s.rect(2, 19, 29, 19, wood_l)
    s.rect(4, 23, 27, 30, wood_d)
    for x in (10, 16, 22):
        s.line(x, 23, x, 30, hexc("4a2e17"))
    s.ellipse(9, 16.5, 3, 2.5, hexc("c8913f"))
    s.line(8, 15, 10, 15, hexc("e8b868"))
    for cx in (14, 17):
        s.ellipse(cx, 17, 1.8, 1.8, hexc("c0392b"))
        s.set(cx - 1, 16, hexc("ef7a6a"))
    s.rect(20, 12, 24, 18, hexc("9c6b3d"))
    s.rect(21, 11, 23, 11, hexc("9c6b3d"))
    s.rect(20, 14, 24, 14, hexc("6b4526"))
    s.outline(INK)
    return s


# ---- Signs over things -----------------------------------------------------------

PAPER, PAPER_D = hexc("faf8f0"), hexc("c9c4b6")


def bubble(topic):
    """A speech bubble over a dwarf, with what it is about (D-92, D-139):
    news, a cry for help, talk, gossip, an offer or a want."""
    s = Sprite()
    s.rect(6, 2, 25, 17, PAPER)
    s.rect(5, 3, 26, 16, PAPER)
    s.rect(6, 16, 25, 17, PAPER_D)
    for x, y in [(11, 18), (12, 18), (13, 18), (11, 19), (12, 19), (11, 20)]:
        s.set(x, y, PAPER)
    s.set(13, 18, PAPER_D)
    if topic == "tell":
        gold, gold_d = hexc("e8b830"), hexc("a87a18")
        s.rect(14, 5, 17, 11, gold)
        s.rect(16, 5, 17, 11, gold_d)
        s.rect(14, 13, 17, 15, gold)
        s.rect(16, 13, 17, 15, gold_d)
    elif topic == "help":
        red, red_d = hexc("d8322a"), hexc("8e1c16")
        s.rect(14, 4, 17, 11, red)
        s.rect(16, 4, 17, 11, red_d)
        s.rect(14, 13, 17, 15, red)
        s.rect(16, 13, 17, 15, red_d)
    elif topic == "chat":
        for x in (9, 15, 21):
            s.rect(x, 9, x + 2, 11, hexc("3a3440"))
    elif topic == "offer":
        s.ellipse(15.5, 9.5, 5.5, 5.5, hexc("a87a18"))
        s.ellipse(15.5, 9.5, 4.2, 4.2, hexc("e8b830"))
        s.rect(15, 7, 16, 12, hexc("a87a18"))
        s.set(13, 7, hexc("fff2b0"))
    elif topic == "want":
        blue, blue_d = hexc("3a64c8"), hexc("223e86")
        for x, y in [(12, 6), (13, 5), (14, 4), (15, 4), (16, 4), (17, 4), (18, 5), (19, 6), (19, 7), (18, 8), (17, 9), (16, 10), (15, 10)]:
            s.rect(x, y, x, y + 1, blue)
        s.rect(15, 11, 16, 12, blue_d)
        s.rect(15, 14, 16, 15, blue)
    else:
        _heart(s, 10, 4, hexc("e83c5a"))
    s.outline(INK)
    return s


def _heart(s, x0, y0, c):
    """A heart twelve wide and eleven high with its top left at x0, y0."""
    rows = [
        "..XXX..XXX..",
        ".XLLXXXXXXX.",
        "XLLXXXXXXXXX",
        "XLXXXXXXXXXX",
        "XXXXXXXXXXXX",
        ".XXXXXXXXXD.",
        "..XXXXXXXD..",
        "...XXXXXD...",
        "....XXXD....",
        ".....XD.....",
    ]
    tones = {"X": c, "L": hexc("ffd0d8"), "D": shade(c, 0.7)}
    for y, row in enumerate(rows):
        for x, char in enumerate(row):
            if char in tones:
                s.set(x0 + x, y0 + y, tones[char])


def _hearted():
    """A heart in the middle of a tile."""
    s = Sprite()
    _heart(s, 10, 11, hexc("e83c5a"))
    s.outline(INK)
    return s


def fond():
    """A heart in the top left corner: the dwarf is fond of whom it is
    with."""
    s = Sprite()
    _heart(s, 1, 1, hexc("e83c5a"))
    s.outline(INK)
    return s


def face(look):
    """A face in the top right corner, 0 miserable to 4 content."""
    colors = ["5a6ec8", "82aae1", "cdcdcd", "fad250", "78dc6e"]
    s = Sprite()
    c = hexc(colors[look])
    s.ellipse(25.5, 6.5, 6, 6, c)
    s.ellipse(24, 5, 3, 3, tuple(min(255, round(v + (255 - v) * 0.3)) for v in c[:3]) + (255,))
    ink = hexc("2a1e1e")
    for x in (23, 27):
        s.rect(x, 4, x, 5, ink)
    mouth = {
        0: [(22, 10), (23, 9), (24, 8), (25, 8), (26, 8), (27, 9), (28, 10)],
        1: [(23, 9), (24, 8), (25, 8), (26, 8), (27, 9)],
        2: [(23, 8), (24, 8), (25, 8), (26, 8), (27, 8)],
        3: [(23, 8), (24, 9), (25, 9), (26, 9), (27, 8)],
        4: [(22, 7), (23, 8), (24, 9), (25, 9), (26, 9), (27, 8), (28, 7)],
    }[look]
    for x, y in mouth:
        s.set(x, y, ink)
    if look == 4:
        s.rect(24, 9, 26, 9, hexc("c0392b"))
        s.rect(23, 8, 27, 8, ink)
    if look == 0:
        s.rect(29, 6, 29, 8, hexc("5aaaff"))
        s.set(29, 9, hexc("2a7ad8"))
    s.outline(INK)
    return s


def mark(color, dashed):
    """A mark of the plan: a bracket in each corner, or a dashed frame,
    in a thin line with a dark edge inside it."""
    s = Sprite()
    dark = (*[round(v * 0.4) for v in color[:3]], color[3])
    for i in range(T):
        drawn = i < 7 or i >= T - 7 or (dashed and i % 6 < 3)
        if drawn:
            for x, y in [(i, 0), (i, T - 1), (0, i), (T - 1, i)]:
                s.set(x, y, color)
            for x, y in [(i, 1), (i, T - 2), (1, i), (T - 2, i)]:
                if 1 <= x < T - 1 and 1 <= y < T - 1 and s.get(x, y)[3] == 0:
                    s.set(x, y, dark)
    return s


def _tones(c):
    """A colour's light, middle and dark tones."""
    c = (*c[:3], 255)
    light = tuple(min(255, round(v + (255 - v) * 0.35)) for v in c[:3]) + (255,)
    return light, c, shade(c, 0.66)


def _furnace(s, m, a):
    """A domed kiln of bricks, its arched mouth aglow, a flue on top."""
    ml, mm, md = m
    al, am, ad = a
    s.rect(13, 1, 18, 8, md)
    s.rect(13, 1, 18, 1, mm)
    s.ellipse(16, 17, 13, 11, mm)
    s.rect(3, 17, 28, 30, mm)
    s.ellipse(12, 12, 6, 4, ml)
    for y in (11, 16, 21, 26):
        for x in range(3, 29):
            if s.get(x, y)[3]:
                s.set(x, y, md)
    for row, y0 in enumerate((6, 11, 16, 21, 26)):
        for x in range(4 + 3 * (row % 2), 29, 6):
            for y in range(y0 + 1, y0 + 5):
                if s.get(x, y)[3] and s.get(x, y) != md:
                    s.set(x, y, md)
    s.ellipse(16, 22, 6, 6, hexc("1b120d"))
    s.rect(10, 22, 22, 30, hexc("1b120d"))
    for y in range(18, 31):
        for x in range(11, 22):
            if s.get(x, y) == hexc("1b120d") and y > 21:
                n = noise(x, y, 43)
                s.set(x, y, al if n > 0.8 else am if n > 0.35 else ad)
    s.rect(2, 30, 29, 31, md)


def _wheel(s, m, a):
    """A treadle wheel on its frame, a spindle at its side."""
    ml, mm, md = m
    al, am, ad = a
    s.rect(3, 26, 28, 28, md)
    s.rect(3, 26, 28, 26, mm)
    s.line(9, 26, 15, 13, md, 2)
    s.line(22, 26, 16, 13, md, 2)
    s.ellipse(15.5, 13.5, 11, 11, am)
    s.ellipse(15.5, 13.5, 9, 9, CLEAR)
    for x0, y0, x1, y1 in [(15, 5, 15, 22), (7, 13, 24, 13), (9, 7, 22, 20), (22, 7, 9, 20)]:
        s.line(x0, y0, x1, y1, ad)
    s.ellipse(15.5, 13.5, 2, 2, ml)
    s.ellipse(14, 4, 4, 1.5, al)
    s.line(26, 26, 28, 18, mm)
    s.rect(27, 14, 29, 18, ml)
    s.line(6, 29, 6, 31, md)
    s.line(25, 29, 25, 31, md)


def _workbench(s, m, a):
    """A workbench: a vise at its end, tools and a piece of work on it."""
    ml, mm, md = m
    al, am, ad = a
    _bench(s, mm, ml, md)
    s.rect(22, 7, 28, 11, ad)
    s.rect(22, 7, 28, 7, am)
    s.line(25, 3, 25, 7, ad)
    s.line(23, 3, 27, 3, ad)
    s.rect(7, 8, 17, 11, am)
    s.rect(7, 8, 17, 8, al)
    s.rect(16, 9, 17, 11, ad)
    s.line(3, 11, 5, 4, ad)
    s.rect(2, 3, 6, 4, al)
    s.rect(8, 19, 23, 22, ad)
    s.rect(8, 19, 23, 19, am)


def _loom(s, m, a):
    """A loom: its frame, the warp strung, the cloth woven below."""
    ml, mm, md = m
    al, am, ad = a
    for x in (3, 27):
        s.rect(x, 2, x + 2, 30, mm)
        s.rect(x, 2, x, 30, ml)
    s.rect(3, 2, 29, 4, mm)
    s.rect(3, 2, 29, 2, ml)
    s.rect(3, 13, 29, 14, md)
    s.rect(3, 26, 29, 27, mm)
    for x in range(7, 26, 2):
        s.line(x, 5, x, 12, al)
    for y in range(15, 26):
        for x in range(6, 27):
            s.set(x, y, am if (x + y) % 2 else ad)
    s.rect(6, 15, 26, 15, al)
    s.rect(9, 9, 23, 10, md)


def _vat(s, m, a):
    """A vat of staves and hoops, its liquor showing, a paddle in it."""
    ml, mm, md = m
    al, am, ad = a
    s.rect(4, 10, 27, 30, mm)
    for x in range(4, 28, 4):
        s.line(x, 10, x, 30, md)
    s.rect(5, 10, 7, 30, ml)
    for y in (14, 25):
        s.rect(3, y, 28, y + 1, hexc("3a3d44"))
    s.ellipse(15.5, 10, 12, 4, md)
    s.ellipse(15.5, 10.5, 10, 2.5, am)
    s.ellipse(12, 10, 4, 1, al)
    s.line(20, 10, 26, 1, md, 2)
    s.rect(3, 30, 28, 31, md)


def _stove(s, m, a):
    """A cook's stove of stone: its firebox aglow, a pot on top, a flue."""
    ml, mm, md = m
    al, am, ad = a
    s.rect(2, 13, 29, 30, mm)
    s.rect(2, 13, 29, 14, ml)
    for y in (19, 25):
        s.rect(2, y, 29, y, md)
    s.rect(5, 18, 18, 27, hexc("1b120d"))
    for y in range(20, 27):
        for x in range(6, 18):
            n = noise(x, y, 44)
            s.set(x, y, al if n > 0.8 else am if n > 0.4 else ad)
    s.rect(5, 18, 18, 18, hexc("3a3d44"))
    s.rect(22, 0, 26, 12, md)
    s.rect(22, 0, 23, 12, mm)
    s.ellipse(12, 9, 7, 4.5, hexc("3a3d44"))
    s.rect(5, 6, 19, 7, hexc("5d626b"))
    s.set(9, 3, hexc("e8e8e8"))
    s.set(12, 2, hexc("e8e8e8"))
    s.set(14, 3, hexc("e8e8e8"))


def _millstone(s, m, a):
    """A millstone: the runner on the bed stone, a beam to turn it, flour."""
    ml, mm, md = m
    al, am, ad = a
    s.ellipse(15.5, 24, 14, 6, md)
    s.rect(2, 20, 29, 24, md)
    s.ellipse(15.5, 20, 14, 5, mm)
    s.ellipse(15.5, 16, 11, 5, md)
    s.rect(5, 12, 26, 16, md)
    s.ellipse(15.5, 12, 11, 4.5, mm)
    s.ellipse(13, 11, 6, 2, ml)
    s.ellipse(15.5, 12, 2, 1, hexc("1b120d"))
    s.rect(15, 2, 16, 12, ad)
    s.line(16, 4, 30, 4, am, 2)
    s.rect(28, 2, 30, 7, ad)
    s.ellipse(5, 27, 3, 1.5, hexc("f2eee4"))


def _press(s, m, a):
    """A screw press: the frame, its screw and bar, sheets between plates."""
    ml, mm, md = m
    al, am, ad = a
    for x in (3, 26):
        s.rect(x, 3, x + 3, 30, mm)
        s.rect(x, 3, x, 30, ml)
    s.rect(3, 3, 29, 7, mm)
    s.rect(3, 3, 29, 3, ml)
    s.rect(3, 26, 29, 30, md)
    s.rect(15, 0, 16, 15, hexc("5d626b"))
    for y in range(8, 15, 2):
        s.set(15, y, hexc("3a3d44"))
    s.rect(8, 1, 23, 2, hexc("3a3d44"))
    s.rect(8, 15, 23, 17, md)
    s.rect(8, 15, 23, 15, mm)
    for y in range(18, 25):
        s.rect(9, y, 22, y, al if y % 2 else am)
    s.rect(8, 25, 23, 25, md)


_WORKSHOPS = {
    "furnace": _furnace,
    "wheel": _wheel,
    "workbench": _workbench,
    "loom": _loom,
    "vat": _vat,
    "stove": _stove,
    "millstone": _millstone,
    "press": _press,
}


def workshop(shape, main, accent=None):
    """A workshop of `shape` drawn whole at 32 in `main` and `accent`."""
    accent = accent or shade((*main, 255), 0.7)[:3]
    s = Sprite()
    _WORKSHOPS[shape](s, _tones(main), _tones(accent))
    s.outline(shade((*main, 255), 0.18))
    return s.rows()


def tiles():
    """Every tile drawn here, by name."""
    drawn = []
    for mask in range(16):
        for variant in range(PERIOD * PERIOD):
            drawn += [
                (f"stone-{mask}-{variant}", rock(mask, variant)),
                (f"ore-{mask}-{variant}", ore(mask, variant)),
                (f"floor-{mask}-{variant}", floor(mask, variant)),
                (f"grass-{mask}-{variant}", grass(mask, variant)),
                (f"cave-{mask}-{variant}", cave(mask, variant)),
            ]
    drawn += [(f"dwarf-{task}", dwarf(task)) for task in ["mine", "drink", "eat", "sleep", "chat"]]
    drawn += [
        ("hole", hole()),
        ("water", water()),
        ("puddle", puddle()),
        ("stairs-down", stairs_down()),
        ("bed", bed()),
        ("stone-bed", bed(stone=True)),
        ("mushroom", mushroom()),
        ("goat", goat()),
        ("tree-sapling", tree(0)),
        ("tree-young", tree(1)),
        ("tree", tree(2)),
        ("forge", forge()),
        ("anvil", anvil()),
        ("mason-bench", mason_bench()),
        ("drafting-table", drafting_table()),
        ("hearth", hearth()),
        ("still", still()),
        ("jeweller-bench", jeweller_bench()),
        ("trader", trader()),
        ("market", market()),
        ("fond", fond()),
        ("heart", _hearted()),
        ("floor", floor(0, 0)),
        ("mark-dig", mark((240, 200, 80, 220), False)),
        ("mark-bed", mark((200, 120, 220, 230), True)),
        ("mark-site", mark((120, 210, 240, 240), True)),
        ("mark-pile", mark((170, 170, 170, 220), True)),
        # A well's place, water blue (D-153).
        ("mark-well", mark((70, 150, 235, 235), True)),
    ]
    drawn += [(f"bubble-{topic}", bubble(topic)) for topic in ["tell", "help", "chat", "gossip", "offer", "want"]]
    drawn += [(f"face-{name}", face(i)) for i, name in enumerate(["miserable", "glum", "even", "glad", "content"])]
    return [(name, sprite.rows()) for name, sprite in drawn]
