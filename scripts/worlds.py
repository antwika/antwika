#!/usr/bin/env python3
"""Writes the game worlds too big to keep by hand: the platformer's
level, the race track (D-65), the ants' field (D-71) and the dwarf
colony's cave (D-75). Each is drawn as a map, kept as a
comment at the top of its world file, and written out as entities and
template instances, a row's run of equal tiles as one repeated
instance. Edit the map here, not the world file.

Run from the repository root: python3 scripts/worlds.py
"""
import math

POSITION = '"Position": {"x": X(0), "y": Y(0)}'
TILE = '"Tile": {"x": X(0), "y": Y(0)}'


def runs(row, joins=None):
    """A row as (column, tile, length) runs; only tiles in `joins` (all
    when None) join into runs longer than one."""
    x = 0
    while x < len(row):
        tile, length = row[x], 1
        while x + length < len(row) and row[x + length] == tile and (joins is None or tile in joins):
            length += 1
        yield x, tile, length
        x += length


def repeat(length):
    return f", repeat: Some((columns: {length}, rows: 1, step: (1, 0)))" if length > 1 else ""


def world(name, comment, rows, entities, instances):
    out = ["// " + line if line else "//" for line in comment] + ["//"]
    out += ["// " + row for row in rows]
    out += ["(", f'    name: "{name}",', "    entities: ["]
    out += ["        " + entity + "," for entity in entities]
    out += ["    ],", "    instances: ["]
    out += ["        " + instance + "," for instance in instances]
    out += ["    ],", ")", ""]
    return "\n".join(out)


def platformer():
    """The level, 160 by 16: row 0 for the readouts, ground at 14 and 15."""
    width = 160
    grid = [["."] * width for _ in range(16)]

    def put(x, y, tile):
        assert grid[y][x] == ".", (x, y, grid[y][x], tile)
        grid[y][x] = tile

    def row(x0, x1, y, tile):
        for x in range(x0, x1 + 1):
            put(x, y, tile)

    def column(x, height, tile="T"):
        for y in range(14 - height, 14):
            put(x, y, tile)

    gaps = [(43, 45), (71, 73), (107, 110)]
    for x in range(width):
        if not any(a <= x <= b for a, b in gaps):
            put(x, 14, "G")
            put(x, 15, "S")
    put(3, 13, "@")
    for x, y in [(4, 2), (26, 3), (38, 2), (62, 3), (79, 2), (98, 3), (118, 2), (138, 3)]:
        put(x, y, "c")
    for x in [7, 33, 51, 77, 92, 120, 141]:
        put(x, 13, "b")
    for x, tile in zip(range(9, 14), "MCMCM"):
        put(x, 10, tile)
    put(10, 9, "o")
    put(12, 9, "o")
    put(21, 10, "C")
    put(19, 13, "e")
    for x, height in [(27, 1), (28, 2), (29, 3)]:
        column(x, height)
    row(31, 35, 10, "o")
    column(41, 2)
    row(46, 50, 11, "M")
    row(46, 47, 10, "o")
    row(49, 50, 10, "o")
    put(48, 10, "e")
    put(55, 13, "e")
    column(58, 2)
    column(59, 4)
    put(65, 13, "e")
    put(68, 13, "e")
    row(76, 78, 11, "M")
    row(76, 78, 10, "o")
    row(84, 88, 11, "M")
    row(84, 88, 10, "o")
    for x, tile in zip(range(82, 86), "MCCM"):
        put(x, 7, tile)
    put(81, 13, "e")
    put(90, 13, "e")
    for x, height in [(102, 1), (103, 2), (104, 3), (105, 4), (106, 4)]:
        column(x, height)
    row(103, 105, 6, "o")
    for x, tile in zip(range(113, 118), "MCMCM"):
        put(x, 10, tile)
    put(117, 13, "e")
    put(124, 13, "e")
    row(122, 125, 10, "o")
    for x, height in [(130, 1), (131, 2), (132, 3), (133, 3), (134, 3), (135, 2), (136, 1)]:
        column(x, height)
    row(131, 135, 8, "o")
    for y in range(5, 14):
        put(150, y, "|")
    put(150, 4, "p")

    rows = ["".join(r) for r in grid[1:]]
    blocks = {"G": 0, "S": 1, "M": 2, "C": 3, "T": 5}
    scenery = {"c": 3, "b": 4}
    mark = '"Tile": {"x": X(0), "y": Y(0)}'
    level = f'{mark}, "Scrolls": {{}}, {POSITION}'
    entities = [
        '(id: "keyboard", components: {"Held": {"bits": Int(0)}})',
        '(id: "game", components: {"Platformer": {}})',
        '(id: "view", components: {"View": {}})',
        '(id: "coins-number", components: {"Number": {"source": Int(0)}})',
        '(id: "lives-number", components: {"Number": {"source": Int(1)}})',
        '(id: "clears-number", components: {"Number": {"source": Int(2)}})',
        f'(id: "coin-icon", at: (1, 0), components: {{"Icon": {{"kind": Int(0)}}, {POSITION}}})',
        f'(id: "heart-icon", at: (8, 0), components: {{"Icon": {{"kind": Int(1)}}, {POSITION}}})',
        f'(id: "flag-icon", at: (13, 0), components: {{"Icon": {{"kind": Int(2)}}, {POSITION}}})',
    ]
    instances = [
        '(id: "coins", template: "readout", at: (2, 0), repeat: Some((columns: 5, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(0)}})',
        '(id: "lives", template: "readout", at: (9, 0), repeat: Some((columns: 2, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(1)}})',
        '(id: "clears", template: "readout", at: (14, 0), repeat: Some((columns: 3, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(2)}})',
    ]
    for i, line in enumerate(rows):
        y = i + 1
        for x, tile, length in runs(line, "GSMCTo|"):
            at = f"at: ({x}, {y}){repeat(length)}"
            if tile in blocks:
                instances.append(f'(id: "{tile.lower()}-{x}-{y}", template: "block", {at}, set: {{"Block": {{"kind": Int({blocks[tile]})}}}})')
            elif tile == "o":
                instances.append(f'(id: "coins-{x}-{y}", template: "coin", {at})')
            elif tile in scenery:
                instances.append(f'(id: "scenery-{x}-{y}", template: "scenery", {at}, set: {{"Icon": {{"kind": Int({scenery[tile]})}}}})')
            elif tile == "e":
                entities.append(f'(id: "beetle-{x}", {at}, components: {{"Start": {{"kind": Int(1)}}, {mark}}})')
            elif tile == "@":
                entities.append(f'(id: "hero", {at}, components: {{"Start": {{"kind": Int(0)}}, {mark}}})')
            elif tile == "|":
                entities.append(f'(id: "goal-{y}", {at}, components: {{"Goal": {{}}, {level}}})')
            elif tile == "p":
                entities.append(f'(id: "pennant", {at}, components: {{"Goal": {{}}, "Icon": {{"kind": Int(5)}}, {level}}})')
            else:
                assert tile == ".", tile
    # The ends of the level: solid, unseen.
    for x in (-1, width):
        instances.append(f'(id: "edge-{x}", template: "edge", at: ({x}, 0), repeat: Some((columns: 1, rows: 16, step: (0, 1))))')
    comment = [
        f"The platformer's level, {width} tiles wide, made from this map: G grass, S soil,",
        "M masonry, C crates, T stone, o coins, e beetles, @ the hero, | and p",
        "the goal, c clouds, b bushes. Row 0 is for the readouts. The hero and",
        "the beetles start at their marks; solid edges close both ends.",
    ]
    return world("platformer", comment, rows, entities, instances)


def race():
    """The track, 48 by 27, and a row of readouts below it: the road is
    within ROAD of a closed racing line, with barriers around it."""
    width, height = 48, 27
    line = [(10, 5), (37, 5), (42, 10), (42, 19), (38, 23), (32, 23), (27, 14), (19, 14), (14, 23), (10, 23), (5, 18), (5, 10)]
    road, barrier, finish_x = 2.4, 3.4, 14

    def segment(p, a, b):
        (ax, ay), (bx, by), (px, py) = a, b, p
        dx, dy = bx - ax, by - ay
        t = max(0, min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
        return math.hypot(px - ax - t * dx, py - ay - t * dy)

    def distance(p):
        return min(segment(p, line[i], line[(i + 1) % len(line)]) for i in range(len(line)))

    grid = [["."] * width for _ in range(height)]
    for y in range(height):
        for x in range(width):
            d = distance((x + 0.5, y + 0.5))
            if d <= road:
                grid[y][x] = "F" if x == finish_x and y < 10 else "#"
            elif d <= barrier:
                grid[y][x] = "B"
    # Waypoints: the line in pieces of at most 4 tiles, from just past
    # the finish line round to it.
    points = []
    for i in range(len(line)):
        a, b = line[i], line[(i + 1) % len(line)]
        n = max(1, math.ceil(math.hypot(b[0] - a[0], b[1] - a[1]) / 4))
        points += [(round(a[0] + (b[0] - a[0]) * k / n), round(a[1] + (b[1] - a[1]) * k / n)) for k in range(n)]
    first = next(i for i, (x, y) in enumerate(points) if y == 5 and x > finish_x)
    points = points[first:] + points[:first]
    points = [(x, y) for x, y in points if not (y == 5 and finish_x - 4 < x <= finish_x)]
    points.append((finish_x, 5))
    for x, y in points:
        assert grid[y][x] in "#F", (x, y)
    trees = [(x, y) for y in range(1, 26, 4) for x in range(1 + (y // 4) % 2 * 2, 47, 5) if distance((x + 0.5, y + 0.5)) > 4.2]
    for x, y in trees:
        assert grid[y][x] == ".", (x, y, grid[y][x])
        grid[y][x] = "t"
    cars, drivers = [(12, 4), (12, 6), (10, 4), (10, 6)], [1, 2, 0, 3]
    for x, y in cars:
        assert grid[y][x] == "#"

    rows = ["".join(r) for r in grid]
    entities = [
        '(id: "keyboard", components: {"Held": {"bits": Int(0)}})',
        '(id: "race", components: {"Race": {"laps": Int(3)}})',
    ]
    entities += [f'(id: "number-{i}", components: {{"Number": {{"source": Int({i})}}}})' for i in range(3)]
    entities += [
        f'(id: "clock", at: (1, 27), components: {{"Icon": {{"kind": Int(0)}}, {POSITION}}})',
        f'(id: "lap", at: (8, 27), components: {{"Icon": {{"kind": Int(1)}}, {POSITION}}})',
        f'(id: "place", at: (13, 27), components: {{"Icon": {{"kind": Int(2)}}, {POSITION}}})',
    ]
    entities += [f'(id: "lamp-{i}", at: ({22 + i}, 27), components: {{"Lamp": {{"index": Int({i})}}, {POSITION}}})' for i in range(3)]
    entities += [f'(id: "car-{i}", at: ({x}, {y}), components: {{"Car": {{"driver": Int({d})}}, {TILE}, {POSITION}}})'
                 for i, ((x, y), d) in enumerate(zip(cars, drivers))]
    entities += [f'(id: "waypoint-{i}", at: ({x}, {y}), components: {{"Waypoint": {{"order": Int({i})}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(points)]
    entities += [f'(id: "tree-{i}", at: ({x}, {y}), components: {{"Ground": {{"kind": Int(2)}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(trees)]
    instances = [
        '(id: "time", template: "readout", at: (2, 27), repeat: Some((columns: 5, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(0)}})',
        '(id: "laps", template: "readout", at: (9, 27), repeat: Some((columns: 2, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(1)}})',
        '(id: "standing", template: "readout", at: (14, 27), repeat: Some((columns: 2, rows: 1, step: (1, 0))), set: {"Readout": {"source": Int(2)}})',
    ]
    for y, row in enumerate(rows):
        for x, tile, length in runs(row):
            at = f"at: ({x}, {y}){repeat(length)}"
            if tile == ".":
                instances.append(f'(id: "grass-{x}-{y}", template: "ground", {at})')
            elif tile == "F":
                instances.append(f'(id: "finish-{x}-{y}", template: "ground", {at}, set: {{"Ground": {{"kind": Int(1)}}}})')
            elif tile == "B":
                instances.append(f'(id: "barrier-{x}-{y}", template: "wall", {at})')
    comment = [
        f"The race track, {width} by {height}: . grass, # tarmac, F the finish line, B barriers,",
        "t trees.",
        "The racing line runs clockwise through " + ", ".join(f"({x}, {y})" for x, y in line) + ";",
        "waypoints split it into pieces. The cars start behind the finish line;",
        "the player's is the third. Below the track: time, lap, place and the",
        "start lights.",
    ]
    return world("race", comment, rows, entities, instances)


def ants():
    """The ants' field, 64 by 40, and a row of readouts below it: a nest
    on the left, two piles of sugar on the right and rocks between. Every
    tile is a patch, made row by row, so the n-th patch is at (n mod 64,
    n div 64): the ants find the tile under them by index (D-71)."""
    width, height = 64, 40
    grid = [["."] * width for _ in range(height)]

    def area(x0, y0, x1, y1, tile):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                grid[y][x] = tile

    area(0, 0, width - 1, 0, "#")
    area(0, height - 1, width - 1, height - 1, "#")
    area(0, 0, 0, height - 1, "#")
    area(width - 1, 0, width - 1, height - 1, "#")
    area(8, 18, 10, 20, "N")
    area(53, 7, 55, 9, "S")
    area(50, 30, 52, 32, "S")
    area(30, 4, 31, 22, "#")
    area(40, 18, 41, 36, "#")
    area(18, 28, 30, 29, "#")
    rows = ["".join(r) for r in grid]
    kinds = {".": 0, "N": 1, "S": 2, "#": 3}
    nest = (9, 19)
    half = 1 << 15
    entities = [
        '(id: "haul", components: {"Haul": {}})',
        '(id: "hill", components: {"Hill": {}})',
        '(id: "delivered", components: {"Number": {"source": Int(0)}})',
        f'(id: "sugar-icon", at: (1, {height}), components: {{"Icon": {{"kind": Int(0)}}, {POSITION}}})',
    ]
    instances = [
        f'(id: "delivered-readout", template: "readout", at: (2, {height}), repeat: Some((columns: 5, rows: 1, step: (1, 0))), set: {{"Readout": {{"source": Int(0)}}}})',
    ]
    for y, row in enumerate(rows):
        for x, tile, length in runs(row):
            instances.append(f'(id: "patch-{x}-{y}", template: "patch", at: ({x}, {y}){repeat(length)}, set: {{"Patch": {{"kind": Int({kinds[tile]})}}}})')
    # 1024 ants at the nest, 128 setting off in each of 8 directions.
    for heading in range(8):
        body = (f'"Body": {{"x": FxBits({(nest[0] << 16) + half}), "y": FxBits({(nest[1] << 16) + half}), '
                f'"w": FxBits({half}), "h": FxBits({half})}}')
        instances.append(f'(id: "ants-{heading}", template: "ant", at: {nest}, repeat: Some((columns: 128, rows: 1, step: (0, 0))), '
                         f'set: {{"Ant": {{"heading": Int({heading})}}, {body}}})')
    comment = [
        f"The ants' field, {width} by {height}: . earth, N the nest, S sugar, # rock. Below",
        "it, the sugar brought home. 1024 ants start at the nest.",
    ]
    return world("ants", comment, rows, entities, instances)


def colony():
    """The dwarf colony's cave, 40 by 30, and a row of readouts below it:
    rock round a cavern, with veins of gold ore in the rock (D-75)."""
    width, height = 40, 30
    grid = [["#"] * width for _ in range(height)]
    for y in range(11, 19):
        for x in range(15, 25):
            grid[y][x] = "."
    # Veins: short wandering runs of ore from fixed starts, by a small
    # fixed generator so the map is the same every time it is made.
    state = 7

    def next_value(n):
        nonlocal state
        state = (state * 1103515245 + 12345) % (1 << 31)
        return (state >> 16) % n

    starts = [(26, 14), (12, 12), (19, 9), (21, 21), (31, 6), (6, 5), (33, 23), (7, 24), (29, 17), (10, 17)]
    steps = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)]
    for x, y in starts:
        for _ in range(7):
            if 0 < x < width - 1 and 0 < y < height - 1 and grid[y][x] == "#":
                grid[y][x] = "$"
            dx, dy = steps[next_value(len(steps))]
            x, y = x + dx, y + dy
    dwarves = [(18, 15), (19, 15), (20, 15), (21, 15), (22, 15)]
    needs = [(300, 200, 900), (800, 1100, 200), (100, 600, 1500), (1000, 400, 600), (500, 1300, 1800)]
    # Each dwarf's temper (D-82): diligent, kind, thrifty, lazy, even.
    tempers = [(220, 300, 6, 600), (140, 700, 6, 700), (170, 250, 12, 700), (100, 400, 6, 1000), (150, 400, 6, 700)]
    pool = [(16, 12), (17, 12), (16, 13), (17, 13)]
    beds = [(23, 12), (23, 14), (23, 16)]
    mushrooms = [(17, 17), (19, 17), (21, 17)]
    market = (20, 12)
    for tile, places in [("d", dwarves), ("w", pool), ("b", beds), ("m", mushrooms), ("M", [market])]:
        for x, y in places:
            assert grid[y][x] == ".", (x, y)
            grid[y][x] = tile
    rows = ["".join(r) for r in grid]
    none = "Signal(None)"

    def ref(id):
        return f'Signal(Entity("{id}"))'

    def attached(to, how):
        return f'"Attached": {{"to": {ref(to) if to else none}, "how": Int({how})}}'

    def anatomy(body, fed):
        """A body's parts (D-90): a chest with a neck, head, heart and
        belly on it, hips under the belly, two arms ending in hands, two
        legs ending in feet, a mouth, two eyes and two ears (D-92) on the
        head, and a stomach in the belly. Each part has health and takes
        harm, and the head and heart are vital (D-95); when the body is
        `fed`, each holds energy and water too, burns a little of the one
        and sweats a little of the other now and then, the stomach holds
        what it eats, and fat on the belly and thighs keeps what the blood
        can spare (D-91)."""
        idle = f'"item": {none}, "into": {none}'
        whole = '"Health": {"amount": Int(50), "most": Int(50)}, "Harm": {}'
        wet = ', "Water": {"amount": Int(40), "most": Int(50)}, "Sweat": {"amount": Int(1), "every": Int(60)}'
        store = ', "Energy": {"amount": Int(50), "most": Int(60)}, "Upkeep": {"amount": Int(1), "every": Int(42)}' + wet
        gut = ', "Energy": {"amount": Int(0), "most": Int(3000)}, "Upkeep": {"amount": Int(1), "every": Int(42)}' + wet

        def part(name, on, kind, energy=store):
            return f'(id: "{body}-{name}", components: {{{kind}, {attached(f"{body}-{on}" if on else body, 1)}, {whole}{energy if fed else ""}}})'

        def limb(kind):
            return f'"Limb": {{"kind": Int({kind})}}'

        parts = [
            part("chest", None, limb(2)),
            part("neck", "chest", limb(1)),
            part("head", "neck", limb(0) + ', "Vital": {}'),
            part("heart", "chest", '"Heart": {}, "Vital": {}'),
            part("belly", "chest", limb(3)),
            part("stomach", "belly", '"Stomach": {}', gut),
            part("hips", "belly", limb(4)),
            part("mouth", "head", '"Mouth": {}'),
            part("eye", "head", '"Eye": {}'),
            part("eye-1", "head", '"Eye": {}'),
            part("ear", "head", '"Ear": {}'),
            part("ear-1", "head", '"Ear": {}'),
        ]
        for side in range(2):
            parts += [
                part(f"arm-{side}", "chest", limb(5)),
                part(f"forearm-{side}", f"arm-{side}", limb(6)),
                part(f"hand-{side}", f"forearm-{side}", f'"Hand": {{}}, "Grip": {{{idle}}}, "Deed": {{{idle}}}'),
                part(f"thigh-{side}", "hips", limb(7)),
                part(f"shin-{side}", f"thigh-{side}", limb(8)),
                part(f"foot-{side}", f"shin-{side}", '"Foot": {}'),
            ]
        if fed:
            for name, on in [("belly-fat", "belly"), ("fat-0", "thigh-0"), ("fat-1", "thigh-1")]:
                parts.append(
                    f'(id: "{body}-{name}", components: {{"Fat": {{}}, {attached(f"{body}-{on}", 1)}, '
                    f'"Energy": {{"amount": Int(300), "most": Int(1000)}}}})'
                )
        return parts

    def thing(id, at, kind, to, how, extra=""):
        x, y = at
        return f'(id: "{id}", at: ({x}, {y}), components: {{{kind}{extra}, {attached(to, how)}, {TILE}, {POSITION}}})'

    entities = [
        '(id: "colony", components: {"Colony": {}})',
    ]
    entities += [f'(id: "number-{i}", components: {{"Number": {{"source": Int({i})}}}})' for i in range(4)]
    for i, ((x, y), (t, h, r)) in enumerate(zip(dwarves, needs)):
        dwarf = f"dwarf-{i}"
        entities.append(
            f'(id: "{dwarf}", at: ({x}, {y}), components: {{"Dwarf": {{"aid": Signal(None)}}, '
            f'"Water": {{"amount": Int({2400 - t}), "most": Int(2400)}}, "Sweat": {{"amount": Int(1), "every": Int(1)}}, '
            f'"Rest": {{"amount": Int({3000 - r}), "most": Int(3000)}}, "Drink": {{"from": Signal(None)}}, "Lie": {{}}, '
            f'"Temper": {{"work": Int({tempers[i][0]}), "care": Int({tempers[i][1]}), "thrift": Int({tempers[i][2]}), '
            f'"sloth": Int({tempers[i][3]})}}, "Mood": {{}}, '
            f'"Energy": {{"amount": Int({3000 - h}), "most": Int(3000)}}, '
            f'"Exertion": {{}}, "Toil": {{}}, "Shove": {{}}, "Name": {{"index": Int({i})}}, "Chatter": {{"company": Int(1000), "most": Int(1000), "last": Signal(None)}}, '
            f'"Walker": {{"x": X(0), "y": Y(0), "period": Int(4)}}, "Destination": {{}}, {POSITION}}})'
        )
        entities += anatomy(dwarf, True)
        # What shows how it feels: its face, and a heart near a friend (D-83).
        entities.append(f'(id: "{dwarf}-face", at: ({x}, {y}), components: {{"Face": {{"look": Int(2)}}, {attached(dwarf, 1)}, {POSITION}}})')
        entities.append(
            f'(id: "{dwarf}-fond", at: ({x}, {y}), components: {{"Fond": {{}}, "Hide": {{"hidden": Bool(true)}}, {attached(dwarf, 1)}, {POSITION}}})'
        )
        # What it knows of its own things to start with (D-78).
        for owned, holder in [(f"purse-{i}", f"{dwarf}-hand-0"), (f"pick-{i}", f"{dwarf}-hand-1")]:
            entities.append(
                f'(id: "{dwarf}-knows-{owned}", at: ({x}, {y}), components: {{"Recall": {{"who": {ref(dwarf)}, '
                f'"what": {ref(owned)}, "by": {ref(holder)}, "x": X(0), "y": Y(0), "how": Int(2), "mine": Bool(true)}}}})'
            )
        entities.append(thing(f"purse-{i}", (x, y), '"Purse": {}', f"{dwarf}-hand-0", 2, ', "Container": {"capacity": Int(1000)}'))
        entities.append(thing(f"pick-{i}", (x, y), '"Pick": {}', f"{dwarf}-hand-1", 2))
        entities += [thing(f"coin-{i}-{c}", (x, y), '"Coin": {}', f"purse-{i}", 3) for c in range(10)]
    entities += [f'(id: "pool-{i}", at: ({x}, {y}), components: {{"Pool": {{}}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, '
                 f'"Seep": {{"rate": Int(3)}}, "Solid": {{}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(pool)]
    entities += [f'(id: "bed-{i}", at: ({x}, {y}), components: {{"Bed": {{}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(beds)]
    grown = lambda energy, rate: f', "Energy": {{"amount": Int({energy}), "most": Int({energy})}}, "Grow": {{"rate": Int({rate})}}'
    entities += [thing(f"mushroom-{i}", (x, y), '"Food": {}', None, 0, grown(800, 4)) for i, (x, y) in enumerate(mushrooms)]
    mx, my = market
    entities += [
        f'(id: "market", at: ({mx}, {my}), components: {{"Market": {{"price": Int(3), "restock": Int(600), '
        f'"larder": {ref("larder")}, "till": {ref("till")}}}, "Solid": {{}}, {TILE}, {POSITION}}})',
        f'(id: "larder", at: ({mx}, {my}), components: {{"Container": {{"capacity": Int(6)}}, {TILE}}})',
        f'(id: "till", at: ({mx}, {my}), components: {{"Container": {{"capacity": Int(100000)}}, '
        f'"Lock": {{"key": {ref("till-key")}, "slot": Bool(true)}}, {TILE}}})',
        f'(id: "trader", at: ({mx}, {my}), components: {{"Trader": {{}}, "Name": {{"index": Int(5)}}, {TILE}, {POSITION}}})',
    ]
    entities += anatomy("trader", False)
    entities.append(thing("till-key", market, '"Key": {}', "trader-hand-1", 2))
    entities += [thing(f"meal-{i}", market, '"Meal": {}', "larder", 3, grown(1200, 6)) for i in range(6)]
    # The earth's store of energy: the heat of work goes into it, growing
    # food draws on it (D-79).
    entities.append(
        '(id: "earth", components: {"Earth": {}, "Energy": {"amount": Int(50000), "most": Int(1000000)}, '
        '"Water": {"amount": Int(50000), "most": Int(1000000)}})'
    )
    entities += [f'(id: "icon-{i}", at: ({1 + 8 * i}, {height}), components: {{"Icon": {{"kind": Int({i})}}, {POSITION}}})' for i in range(4)]
    instances = [
        f'(id: "readout-{i}", template: "readout", at: ({2 + 8 * i}, {height}), repeat: Some((columns: 5, rows: 1, step: (1, 0))), '
        f'set: {{"Readout": {{"source": Int({i})}}}})'
        for i in range(4)
    ]
    # The rock and the gold ore as the bits of 16 by 16 chunks (D-84): a
    # bit for each tile, set where there is rock, or ore; past the cave's
    # edge, which is rock all round, nothing.
    def chunk_rows(cx, cy, marks):
        words = []
        for row in range(16):
            y, bits = cy * 16 + row, 0
            for column in range(16):
                x = cx * 16 + column
                if y < height and x < width and rows[y][x] in marks:
                    bits |= 1 << column
            words.append(f'"row{row}": Int({bits})')
        return ", ".join(words)

    for cy in range((height + 15) // 16):
        for cx in range((width + 15) // 16):
            at = f'"cx": Int({cx}), "cy": Int({cy})'
            entities.append(f'(id: "chunk-{cx}-{cy}", components: {{"Chunk": {{{at}, {chunk_rows(cx, cy, "#$")}}}}})')
            entities.append(f'(id: "lode-{cx}-{cy}", components: {{"Lode": {{{at}, {chunk_rows(cx, cy, "$")}}}}})')
    comment = [
        f"The dwarf colony, {width} by {height}: # rock, $ gold ore, . the cavern, d dwarves,",
        "w the pool, b beds, m mushrooms, M the trader's stall. Below the cave:",
        "rock mined, gold in the dwarves' purses, the price of a meal and the",
        "meals the stall has. The dwarves start with different needs so they",
        "do not all stop work at once. Each has a mouth and two hands, a purse",
        "of ten coins in one and a pick in the other; the trader behind the",
        "stall has two hands too, the key to its till in one, a larder of six",
        "meals, and a till anyone can pay into but only the key opens (D-76,",
        "D-77). Each sees with an eye, and each dwarf knows from the start",
        "where its own purse and pick are (D-78). Dwarves, food and the earth",
        "hold energy, and dwarves, the pool and the earth water, which only",
        "move between them (D-79, D-80). The dwarves are, in turn, diligent,",
        "kind, thrifty, lazy and even-tempered (D-82); a face over each shows",
        "its mood, and a heart a friend beside it (D-83). Every body is made of",
        "parts, chest to feet, each with its health, and the dwarves' each with",
        "its energy: food goes to the stomach, which gives it to the blood,",
        "which the heart sends to every part (D-90), and what it can spare to",
        "fat on the belly and thighs, for when the blood runs low (D-91). Each",
        "hears with two ears, and the dwarves talk: they tell where food and",
        "coins lie, cry for help when spent, and seek a friend's company,",
        "gossiping now and then (D-92). Each has a name, and a sheet a click",
        "shows (D-93).",
    ]
    return world("colony", comment, rows, entities, instances)


def main():
    for name, make in [("platformer", platformer), ("race", race), ("ants", ants), ("colony", colony)]:
        # Made first, so a mistake in the map leaves the old file whole.
        text = make()
        with open(f"packages/games/{name}/data/world.ron", "w") as file:
            file.write(text)


if __name__ == "__main__":
    main()
