#!/usr/bin/env python3
"""Writes the game worlds too big to keep by hand: the platformer's
level, the race track (D-65), the ants' field (D-71) and the dwarf
colony's cave (D-75). Each is drawn as a map, kept as a
comment at the top of its world file, and written out as entities and
template instances, a row's run of equal tiles as one repeated
instance. Edit the map here, not the world file.

Run from the repository root: python3 scripts/worlds.py, or
python3 scripts/worlds.py scene <name> for one of the colony's scenes.
"""
import math
import os
import re
import sys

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


# The colony's catalogue of things (D-109): each kind's number, name,
# what one weighs in grams (D-107), whether they stack (D-106), and what
# the kind does besides. The colony's appearance draws and names the
# kinds by number, in this order.

# The colony's scenes (D-119) are in `scripts/scenes`, one file each:
# a small map drawn from the cavern's corner into solid rock, in the
# colony's letters, with what it says of its dwarves, in reading order:
# `needs`, thirst, hunger and tiredness as the colony's dwarves have
# them; `temper`, work, care, thrift, sloth and, if it says, how
# talkative (D-409), else as an even dwarf; `coins` in its purse,
# none for no stack; its `pick`, of the catalogue's kinds; and the water
# in its `skin`. `meals` the stall's larder holds, `takings` the coins
# in its till, none unless it says, `below`, whether a
# level of solid rock lies under the map, and `workshops`, the numbers of
# its workshops in reading order, if not 0 on, and `known`, whether its
# colony knows its ground from the start, as it does unless it says not
# (D-293). A dwarf's `role` is a miner's unless it says (D-124).


def scenes(only=None):
    """The colony's scenes by name, or only the one named `only`."""
    found = {}
    for file in sorted(os.listdir("scripts/scenes")):
        name = file.removesuffix(".ron")
        if only in (None, name):
            with open(f"scripts/scenes/{file}") as text:
                scene = ron(text.read())
            for key in ["dwarves"]:
                scene[key] = [{k: tuple(v) if isinstance(v, list) else v for k, v in d.items()} for d in scene.get(key, [])] or None
            if scene["dwarves"] is None:
                del scene["dwarves"]
            scene["below"] = bool(scene.get("below", 0))
            found[name] = scene
    return found



def ron(text):
    """The plain values of a RON file: structs as dicts, lists, strings and
    whole numbers; comments dropped."""
    tokens = re.findall(r'"[^"]*"|-?\d+|\w+|[()\[\]:,]', re.sub(r"//[^\n]*", "", text))
    at = 0

    def value():
        nonlocal at
        token = tokens[at]
        at += 1
        if token in "([":
            close = ")" if token == "(" else "]"
            items, fields = [], {}
            while tokens[at] != close:
                if tokens[at + 1] == ":":
                    key = tokens[at]
                    at += 2
                    fields[key] = value()
                else:
                    items.append(value())
                if tokens[at] == ",":
                    at += 1
            at += 1
            return fields if token == "(" and fields else items
        if token.startswith('"'):
            return token[1:-1]
        if token in ("true", "false"):
            return token == "true"
        return int(token)

    return value()


def content(name):
    """A list of the colony's content, from `data/content/{name}.ron`
    (D-127)."""
    with open(f"packages/games/colony/data/content/{name}.ron") as file:
        return ron(file.read())[name]


# How unwound each of the colony's five dwarves is to start with, of
# 6,000 (D-143).
LEISURE = [4800, 4000, 5400, 3600, 4400]
# Each kind's number by its name, as the catalogue numbers them.
NUMBER = {kind["name"]: number for number, kind in enumerate(content("kinds"))}


def offer(place):
    """What may be done at a thing (D-161): an Offer of the minds' set of
    places `place`."""
    with open("packages/games/colony/data/minds/vocabulary.ron") as file:
        places = ron(file.read())["places"]
    return f'"Offer": {{"set": Int({places.index(place)})}}'


# Where on its body a dwarf wears a thing, by name (D-166).
with open("packages/games/colony/data/minds/vocabulary.ron") as _file:
    _worn_on = re.search(r"worn_on: \[([^\]]*)\]", _file.read()).group(1)
WORN_ON = {name: number for number, name in enumerate(re.findall(r'"([^"]+)"', _worn_on))}


def does(kind):
    """The components on a kind's entity that say what it does."""
    parts = []
    if "digs" in kind:
        parts.append(f'"Digs": {{"speed": Int({kind["digs"]})}}')
    if "edible" in kind:
        food = kind["edible"]
        parts.append(f'"Edible": {{"energy": Int({food["energy"]}), "grow": Int({food["grow"]})}}')
    if "rots" in kind:
        parts.append(f'"Rots": {{"every": Int({kind["rots"]})}}')
    # Every thing is worth a coin at least, so that none is taken for
    # nothing, unfined (D-285); a coin is worth itself, and has none.
    if kind["name"] != "coin":
        parts.append(f'"Worth": {{"coins": Int({max(kind.get("worth", 0), 1)})}}')
    # What it holds to drink when full (D-153).
    if "drink" in kind:
        parts.append(f'"Draught": {{"water": Int({kind["drink"]})}}')
    if "cheer" in kind:
        parts.append(f'"Cheer": {{"amount": Int({kind["cheer"]})}}')
    if kind.get("bed"):
        parts.append('"Bed": {}')
    # What a thing of it lying loose offers (D-161).
    if "offers" in kind:
        parts.append(offer(kind["offers"]))
    # What it is besides (D-137): a tool for a workshop, decor, a crop.
    if "tool" in kind:
        at, speed = kind["tool"]
        parts.append(f'"Tool": {{"workshop": Int({WORKSHOP[at]}), "speed": Int({speed})}}')
    if "decor" in kind:
        parts.append(f'"Decor": {{"beauty": Int({kind["decor"]})}}')
    # What it holds, and whether it locks (D-167).
    if "holds" in kind:
        capacity, locks = kind["holds"]
        parts.append(f'"Holds": {{"capacity": Int({capacity}), "locks": Bool({str(locks).lower()})}}')
    # What it is to wear, where, and its finery (D-166).
    if "garb" in kind:
        on, finery = kind["garb"]
        parts.append(f'"Garb": {{"on": Int({WORN_ON[on]}), "finery": Int({finery})}}')
    if "sprouts" in kind:
        parts.append(f'"Sprouts": {{"odds": Int({kind["sprouts"]})}}')
    # What it soaks up, how it grips worn on the feet, and whether it
    # mops (D-218, D-219).
    if "soaks" in kind:
        water, grip, mops = kind["soaks"]
        parts.append(f'"Soaks": {{"water": Int({water}), "grip": Int({grip}), "mops": Bool({str(mops).lower()})}}')
    # What it is to pass the time with (D-143).
    if "pastime" in kind:
        how, joy = kind["pastime"]
        parts.append(f'"Pastime": {{"kind": Int({["alone", "together", "played"].index(how)}), "joy": Int({joy})}}')
    # What a tree is felled for, and the fruit it bears (D-158).
    if "timber" in kind:
        log, logs, work = kind["timber"]
        parts.append(f'"Timber": {{"log": Int({NUMBER[log]}), "logs": Int({logs}), "work": Int({work})}}')
    if "bears" in kind:
        parts.append(f'"Bears": {{"fruit": Int({NUMBER[kind["bears"]]})}}')
    # How long a pick or tool lasts, and the scrap it leaves (D-142).
    if "lasts" in kind:
        scrap, scraps = kind.get("scrap", (None, 0))
        parts.append(f'"Wears": {{"lasts": Int({kind["lasts"]}), "scrap": Int({NUMBER[scrap] if scrap else 0}), '
                     f'"scraps": Int({scraps})}}')
    return ", ".join(parts)


# The colony's kinds, workshops and recipes (D-127), as the generator
# has used them: each kind's number, name, weight, whether it stacks and
# what it does; each recipe's number, workshop, makings and product.
WORKSHOPS = content("workshops")
WORKSHOP = {workshop["name"]: number for number, workshop in enumerate(WORKSHOPS)}
KINDS = [(number, kind["name"], kind["weight"], kind.get("stacks", False), does(kind), kind.get("hands", 1))
         for number, kind in enumerate(content("kinds"))]
KIND = {name: number for number, name, *_ in KINDS}
assert len(KIND) == len(KINDS), "each kind named once"
# The kinds and recipes the colony had before its catalogue grew (D-137):
# their entities stay where they were, and the rest come last, so that
# they move no other entity.
FIRST_KINDS, FIRST_RECIPES, FIRST_WORKSHOPS = 20, 8, 7
# The stone blocks the first workshops took, before they took parts
# (D-414): the forge, the anvil, the mason's bench, the hearth, the still,
# the jeweller's bench and the drafting table.
FIRST_BLOCKS = [4, 3, 3, 3, 3, 3, 3]
# The kinds the colony was first made with, before its belts (D-151):
# written first; the rest, the belt too, after all else.
OLDEST_KINDS = 19


def makings(recipe):
    """What a recipe takes, as (kind, count): one kind and its `count`,
    or a list of up to three (D-137)."""
    takes = recipe["takes"]
    found = [(takes, recipe["count"])] if isinstance(takes, str) else [tuple(t) for t in takes]
    assert 1 <= len(found) <= 3, recipe
    for kind, _ in found:
        assert kind in KIND, f"{kind} in {recipe}"
    assert recipe["makes"] in KIND, recipe
    return found


def numbered(recipes):
    """The recipes, each with its number: as it says, or the next."""
    taken, numbered, number = {r["number"] for r in recipes if "number" in r}, [], 0
    for r in recipes:
        if "number" in r:
            numbered.append((r["number"], r))
            continue
        while number in taken:
            number += 1
        taken.add(number)
        numbered.append((number, r))
    return numbered


RECIPES = [(number, WORKSHOP[r["at"]], makings(r), r["makes"], r.get("yields", 1), r["work"],
            r.get("keeps", False), r.get("most", 0), r["role"], False, [], False, 0)
           for number, r in numbered(content("recipes"))]


def mending():
    """A recipe to mend each kind that can be (D-142): where the kind is
    made, by the role that makes it, a worn thing of it and what it is
    mended with into the thing as new, in a third of the work of making
    it; the plain pick, which nothing makes, at the anvil, by a smith."""
    mends, number = [], max(entry[0] for entry in RECIPES) + 1
    for kind in content("kinds"):
        if "mend" not in kind:
            continue
        name = kind["name"]
        made = next((entry for entry in RECIPES if entry[3] == name), None)
        at, work, role = (made[1], made[5], made[8]) if made else (WORKSHOP["anvil"], 180, "smith")
        takes = [(name, 1)] + [tuple(t) for t in kind["mend"]]
        assert len(takes) <= 3 and all(t in KIND for t, _ in takes), kind
        mends.append((number, at, takes, name, 1, max(work // 3, 30), True, 0, role, True, [], False, 0))
        number += 1
    return mends


RECIPES += mending()


def sharpening():
    """A recipe to sharpen each kind that says what with (D-195): at the
    forge, by a smith, a worn thing of it and what it is ground on, a
    plain stone (D-203), into the thing as new, its point ground again
    and no metal added, in a third of the work of making it."""
    sharpens, number = [], max(entry[0] for entry in RECIPES) + 1
    for kind in content("kinds"):
        if "sharpen" not in kind:
            continue
        name = kind["name"]
        made = next((entry for entry in RECIPES if entry[3] == name and not entry[9]), None)
        work = made[5] if made else 180
        takes = [(name, 1)] + [tuple(t) for t in kind["sharpen"]]
        assert len(takes) <= 3 and all(t in KIND for t, _ in takes), kind
        sharpens.append((number, WORKSHOP["forge"], takes, name, 1, max(work // 3, 30), True, 0, "smith", True, [], False, 0))
        number += 1
    return sharpens


RECIPES += sharpening()


def taking_apart():
    """The ways things are taken apart (D-163), each written by hand in
    `apart.ron`: a recipe that takes the thing, and what else it takes,
    and gives up to three kinds, each numbered after the recipes that
    mend. A thing that does not stack is taken apart one at a time; a
    part that wears never stacks, and a way that gives one says how much
    it wears it."""
    kinds = {kind["name"]: kind for kind in content("kinds")}
    lived = lambda name: "lasts" in kinds[name]
    for name, kind in kinds.items():
        assert not (lived(name) and kind.get("stacks")), f"{name} wears, so does not stack"
    ways, number, taken = [], max(entry[0] for entry in RECIPES) + 1, set()
    for way in content("apart"):
        name, count = way["takes"], way.get("count", 1)
        assert name in kinds and name not in taken, f"one way apart for {name}"
        taken.add(name)
        assert count == 1 or kinds[name].get("stacks"), f"{name} taken apart one at a time"
        takes = [(name, count)] + [tuple(t) for t in way.get("with", [])]
        gives = [tuple(g) for g in way["gives"]]
        assert len(takes) <= 3 and 1 <= len(gives) <= 3, way
        assert all(kind in kinds for kind, _ in takes + gives), way
        assert "wears" in way or not any(lived(kind) for kind, _ in gives), f"{name}: how it wears its parts"
        (makes, yields), rest = gives[0], gives[1:]
        ways.append((number, WORKSHOP[way["at"]], takes, makes, yields, way["work"], False, 0, way["role"],
                     False, rest, True, way.get("wears", 0)))
        number += 1
    return ways


RECIPES += taking_apart()
# The roles of the minds' vocabulary (D-124), by name; a dwarf's, a bit
# each (D-152), of a role or a list of them.
with open("packages/games/colony/data/minds/vocabulary.ron") as _file:
    _roles = re.search(r"roles: \[([^\]]*)\]", _file.read()).group(1)
ROLE = {name: number for number, name in enumerate(re.findall(r'"([^"]+)"', _roles))}


# The colony's shared tuning (D-390), each setting by its name: what the
# founders are given as the systems would give a newcomer (D-428).
with open("packages/games/colony/data/tuning.ron") as _file:
    TUNING = {key: int(value) for key, value in re.findall(r'"([a-z_]+)":\s*(-?\d+)', _file.read())}


def held(roles):
    return sum(1 << ROLE[role] for role in ([roles] if isinstance(roles, str) else roles))


# What a nature is drawn from (D-162): the roles a knack or a fumble may
# be for, all but those that pass only to an heir and the manager's; the
# kinds of food; and the kinds of pastime.
with open("packages/games/colony/data/minds/vocabulary.ron") as _file:
    _heirs = re.findall(r'"([^"]+)"', re.search(r"heirs: \[([^\]]*)\]", _file.read()).group(1))
TALENTS = [number for name, number in ROLE.items() if name not in _heirs and name != "manager"]
FOODS = [number for number, kind in enumerate(content("kinds")) if "edible" in kind]
PASTIMES = [number for number, kind in enumerate(content("kinds")) if "pastime" in kind]


def nature_of(i, comes, creature="dwarf"):
    """The colony's dwarf numbered `i`'s nature (D-162), drawn as the
    colony draws a newcomer's, each trait by a hash of its own: a knack,
    a fumble never its knack nor the role it `comes` for, a food it
    relishes and another it loathes, a pastime it loves best, and its
    strength within its species' bounds."""
    def one(of, salt):
        return of[_hash(i, salt, 162) % len(of)]
    knack = one(TALENTS, 0)
    fumble = one([r for r in TALENTS if r not in (knack, ROLE[comes])], 1)
    fare = one(FOODS, 2)
    least, most = creature_of(creature)["nature"]["strength"]
    # Two kinds of work it likes besides its knack, and one it dislikes
    # besides its fumble, never the role it comes for (D-428).
    liked = [one([r for r in TALENTS if r not in (knack, fumble)], 6)]
    liked.append(one([r for r in TALENTS if r not in (knack, fumble, liked[0])], 7))
    disliked = one([r for r in TALENTS if r not in (knack, fumble, ROLE[comes], *liked)], 8)
    return {
        "knack": knack, "fumble": fumble, "fare": fare,
        "loathes": one([f for f in FOODS if f != fare], 3), "pastime": one(PASTIMES, 4),
        "strength": least + _hash(i, 5, 162) % (most - least + 1),
        "likes": sum(1 << r for r in liked), "dislikes": 1 << disliked,
    }


LIMBS = ["head", "neck", "chest", "belly", "hips", "arm", "forearm", "thigh", "shin"]
ORGANS = ["none", "head", "heart", "stomach", "mouth", "eye", "ear", "hand", "foot"]
PIECES = ["part", "fat", "face", "fond", "thing", "knows"]
HOLDS = {"held": 2, "inside": 3, "worn": 4}


def pieces_of(name):
    """A creature's body and belongings, from `data/creatures` (D-157):
    its pieces, each with its place, from 1, and what it is on, 0 the
    body itself."""
    with open(f"packages/games/colony/data/creatures/{name}.ron") as file:
        pieces = ron(file.read())["pieces"]
    place = {"body": 0} | {piece["name"]: at for at, piece in enumerate(pieces, 1)}
    for at, piece in enumerate(pieces, 1):
        piece["index"] = at
        piece["on_index"] = place[piece["on"]]
        assert piece["on_index"] < at, piece
        for key in ("thing", "by"):
            if key in piece:
                piece[f"{key}_index"] = place[piece[key]]
    return pieces


def nature_component(nature):
    """A dwarf's `Nature` component, followed by a comma, if it has one."""
    if not nature:
        return ""
    return '"Nature": {' + ", ".join(f'"{key}": Int({value})' for key, value in nature.items()) + "}, "


def creature_of(name):
    """A creature's file in `data/creatures` (D-157)."""
    with open(f"packages/games/colony/data/creatures/{name}.ron") as file:
        return ron(file.read())


def holds_of(name):
    """What a creature's body holds, from `data/creatures` (D-158)."""
    return creature_of(name)["holds"]


def physique_entity(name):
    """What a creature's body holds as a `Physique` entity, for the
    colony to make newcomers by (D-158)."""
    holds = holds_of(name)
    body, part = holds["body"], holds["part"]
    fields = {
        "energy": body["energy"][0], "most_energy": body["energy"][1],
        "water": body["water"][0], "most_water": body["water"][1],
        "rest": body["rest"][0], "most_rest": body["rest"][1], "sweat": body["sweat"],
        "health": part["health"],
        "part_energy": part["energy"][0], "part_most_energy": part["energy"][1],
        "part_water": part["water"][0], "part_most_water": part["water"][1],
        "burn": part["burn"], "part_sweat": part["sweat"],
        "stomach": holds["stomach"], "fat": holds["fat"][0], "most_fat": holds["fat"][1],
    }
    values = ", ".join(f'"{key}": Int({value})' for key, value in fields.items())
    # And the bounds its natures are drawn within, if it says (D-162).
    bounds = creature_of(name).get("nature")
    natures = ""
    if bounds:
        drawn = ", ".join(f'"{key}_{end}": Int({bounds[key][at]})' for key in bounds for at, end in enumerate(["least", "most"]))
        natures = f', "Natures": {{{drawn}}}'
    return f'(id: "physique-{name}", components: {{"Physique": {{{values}}}{natures}}})'


def anatomy_entities(name):
    """A creature's pieces as `Anatomy` entities, for the colony to make
    newcomers by (D-157)."""
    none = 2**32 - 1
    entities = []
    for piece in pieces_of(name):
        fields = {
            "index": piece["index"], "on": piece["on_index"], "what": PIECES.index(piece.get("is", "part")),
            "limb": LIMBS.index(piece["limb"]) if "limb" in piece else none, "brawn": piece.get("brawn", 0),
            "organ": ORGANS.index(piece.get("organ", "none")), "kind": KIND[piece["kind"]] if "kind" in piece else 0,
            "room": piece.get("room", 0), "how": HOLDS.get(piece.get("how"), 0), "water": piece.get("water", 0),
            "thing": piece.get("thing_index", 0), "by": piece.get("by_index", 0),
        }
        values = ", ".join(f'"{key}": Int({value})' for key, value in fields.items())
        entities.append(f'(id: "anatomy-{name}-{piece["name"]}", components: {{"Anatomy": {{{values}}}}})')
    return entities


def vocabulary(root):
    """The minds' words (D-117): `vocabulary.ron`'s lists, and the tasks
    of `tasks.ron`, each with what it is (D-156)."""
    with open(f"{root}/vocabulary.ron") as file:
        words = ron(file.read())
    with open(f"{root}/tasks.ron") as file:
        tasks = ron(file.read())["tasks"]
    words["tasks"] = [task["name"] for task in tasks]
    return words, tasks


def minds(root):
    """The colony's minds (D-117, D-157): each species' `<species>.ron`
    compiled, in the words of `vocabulary.ron`, into Sense, Rule, Op,
    Habit and Branch entities, its rules and habits numbered after the
    species' before; an expression into ops for a stack, in postfix."""
    words, _ = vocabulary(root)
    op = {word: i for i, word in enumerate(words["ops"])}
    ops, exprs = [], []
    entities = []
    rules = habits = 0
    for species, name in enumerate(words["species"]):
        with open(f"{root}/{name}.ron") as file:
            mind = ron(file.read())
        made, rules, habits = mind_of(mind, species, words, op, ops, exprs, rules, habits)
        entities += made
    for expr, index, code, arg in ops:
        entities.append(
            f'(id: "op-{expr}-{index}", components: {{"Op": {{"expr": Int({expr}), '
            f'"index": Int({index}), "code": Int({code}), "arg": Int({arg})}}}})'
        )
    return entities


def mind_of(mind, species, words, op, ops, exprs, first_rule, first_habit):
    """One species' mind: its entities, and the next rule's and habit's
    numbers after its own; its expressions' ops into `ops`."""
    number = {key: {word: i for i, word in enumerate(names)} for key, names in words.items()}
    raw = len(words["sensors"])
    prefix = "" if species == 0 else f"{words['species'][species]}-"
    NONE = 2**32 - 1

    def expression(text, places):
        """Compiles `text` into ops and gives its number; none for none."""
        if text is None:
            return NONE
        tokens = re.findall(r"\d+|\w+|&&|\|\||[<>=!]=|[-+*/()<>!,]", text)
        assert "".join(tokens) == re.sub(r"\s", "", text), text
        at = 0
        out = []

        def peek():
            return tokens[at] if at < len(tokens) else None

        def take(expected=None):
            nonlocal at
            token = tokens[at]
            assert expected is None or token == expected, (text, token, expected)
            at += 1
            return token

        def binary(level):
            """Infix operators by precedence, loosest first."""
            table = [
                {"||": ["either"]},
                {"&&": ["both"]},
                {"==": ["same"], "!=": ["same", "not"]},
                {"<": ["less"], ">=": ["at_least"], ">": ["swap", "less"], "<=": ["swap", "at_least"]},
                {"+": ["add"], "-": ["sub"]},
                {"*": ["mul"], "/": ["div"]},
            ]
            if level == len(table):
                return unary()
            left = binary(level + 1)
            while peek() in table[level]:
                codes = table[level][take()]
                right = binary(level + 1)
                if codes[0] == "swap":
                    left, right, codes = right, left, codes[1:]
                left = left + right + codes
            return left

        def unary():
            token = take()
            if token == "!":
                return unary() + ["not"]
            if token == "-":
                return [("number", 0)] + unary() + ["sub"]
            if token == "(":
                inner = binary(0)
                take(")")
                return inner
            if token in ("min", "max"):
                take("(")
                a = binary(0)
                take(",")
                b = binary(0)
                take(")")
                return a + b + [token]
            if token.isdigit():
                return [("number", int(token))]
            for kind, key in [("sensor", "sensors"), ("place", "place_sensors"), ("setting", "settings")]:
                if token in number[key] and (kind != "place" or places):
                    return [(kind, number[key][token])]
            if token in number["tasks"]:
                return [("number", number["tasks"][token])]
            raise AssertionError(f"{text}: no word {token}")

        out = binary(0)
        assert at == len(tokens), text
        expr = len(exprs)
        exprs.append(text)
        for index, step in enumerate(out):
            code, arg = step if isinstance(step, tuple) else (step, 0)
            ops.append((expr, index, op[code], arg))
        return expr

    entities = []
    # Senses after the vocabulary's, each readable by those after it.
    for i, sense in enumerate(mind["senses"]):
        name = sense["name"]
        assert all(name not in number[key] for key in ["sensors", "place_sensors", "settings", "tasks"]), name
        expr = expression(sense["is"], False)
        number["sensors"][name] = raw + i
        entities.append(
            f'(id: "{prefix}sense-{i}", components: {{"Sense": {{"sensor": Int({raw + i}), "expr": Int({expr}), '
            f'"species": Int({species})}}}})'
        )
    for i, rule in enumerate(mind["rules"], first_rule):
        places = rule["places"] != "nowhere"
        fields = {
            "number": i,
            "task": number["tasks"][rule["task"]],
            "places": number["places"][rule["places"]],
            "when": expression(rule.get("when"), places),
            "score": expression(rule.get("score"), places),
            "pays": expression(rule.get("pays"), places),
            "species": species,
        }
        body = ", ".join(f'"{key}": Int({value})' for key, value in fields.items())
        entities.append(f'(id: "{prefix}rule-{i}", components: {{"Rule": {{{body}}}}})')
    for i, habit in enumerate(mind["habits"], first_habit):
        entities.append(
            f'(id: "{prefix}habit-{i}", components: {{"Habit": {{"number": Int({i}), '
            f'"part": Int({number["parts"][habit.get("part", "worker")]}), '
            f'"when": Int({expression(habit.get("when"), False)}), "species": Int({species})}}}})'
        )
        for j, branch in enumerate(habit["branches"]):
            fields = {
                "habit": i,
                "index": j,
                "holding": number["holdings"][branch["holding"]],
                "when": expression(branch.get("when"), False),
                "act": number["acts"][branch["act"]],
                "object": number["objects"][branch.get("object", "nothing")],
                "count": expression(branch.get("count"), False),
            }
            body = ", ".join(f'"{key}": Int({value})' for key, value in fields.items())
            entities.append(f'(id: "{prefix}habit-{i}-{j}", components: {{"Branch": {{{body}}}}})')
    return entities, first_rule + len(mind["rules"]), first_habit + len(mind["habits"])


# How deep the colony's earth goes: its levels under the surface, 1 to
# this (D-150).
BOTTOM = 255


def _hash(*words):
    """A number from `words`, the same each time: a PCG hash folded over
    them."""
    value = 0
    for word in words:
        state = ((value ^ (word & 0xFFFFFFFF)) * 747796405 + 2891336453) & 0xFFFFFFFF
        word = (((state >> ((state >> 28) + 4)) ^ state) * 277803737) & 0xFFFFFFFF
        value = ((word >> 22) ^ word) & 0xFFFFFFFF
    return value


def surface(width, height):
    """The surface (D-150): open ground, with outcrops of rock, each grown
    by a walk from where it starts; no ore, which lies below."""
    grid = [["."] * width for _ in range(height)]
    outcrops = [(4, 4, 34), (33, 5, 30), (5, 24, 28), (33, 24, 34), (28, 14, 14), (10, 15, 12)]
    for number, (x, y, size) in enumerate(outcrops):
        for step in range(size):
            for dx, dy in [(0, 0), (1, 0), (0, 1)]:
                if 0 <= x + dx < width and 0 <= y + dy < height:
                    grid[y + dy][x + dx] = "#"
            way = _hash(number, step, 11) % 4
            x = min(width - 2, max(1, x + (1, -1, 0, 0)[way]))
            y = min(height - 2, max(1, y + (0, 0, 1, -1)[way]))
    return grid


def depths(width, height, z):
    """Level `z` under the surface (D-150): rock, with caves carved by a
    cellular automaton, more and wider the deeper, and veins of ore, more
    the deeper. Its rows, in the colony's letters."""
    # How much of the level starts open, in thousandths.
    open_ = 330 + min(z, 64) * 120 // 64
    rock = [[_hash(z, y * width + x, 1) % 1000 >= open_ for x in range(width)] for y in range(height)]
    for _ in range(4):
        def rocky(x, y):
            return not (0 <= x < width and 0 <= y < height) or rock[y][x]
        rock = [[(lambda n: n >= 5 or (n == 4 and rock[y][x]))(
            sum(rocky(x + dx, y + dy) for dy in (-1, 0, 1) for dx in (-1, 0, 1) if dx or dy))
            for x in range(width)] for y in range(height)]
    rows = [["#" if rock[y][x] else "." for x in range(width)] for y in range(height)]
    ways = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)]
    for vein in range(4 + min(z, 120) // 20):
        start = _hash(z, vein, 2)
        x, y = start % width, (start >> 8) % height
        for step in range(5 + (start >> 16) % 5):
            if rows[y][x] == "#":
                rows[y][x] = "$"
            dx, dy = ways[_hash(z, vein * 16 + step, 3) % 8]
            x, y = min(width - 1, max(0, x + dx)), min(height - 1, max(0, y + dy))
    return ["".join(row) for row in rows]


# How many levels the passages from the surface reach down, and one level
# in so many below that has a passage to the next (D-150).
ENTRANCE = 5
PASSAGE_ODDS = 4


def passages(levels, width, height, taken):
    """The caves' passages between levels (D-150): a stair from each of
    the first `ENTRANCE` levels to the next, and from one level in
    `PASSAGE_ODDS` below them, so that caves join in systems a few levels
    deep. Each is where a cave of its level lies over one of the next, or,
    with none, over rock, and opens into a hall carved at its foot, with a
    spring two tiles a side in a corner of it (D-151). Carves `levels`;
    the passages, each a level, a tile and its spring's tiles."""
    found = []
    foot = None
    springs_above = set()
    for z in range(0, BOTTOM):
        if z >= ENTRANCE and _hash(z, 7) % PASSAGE_ODDS:
            foot = None
            springs_above = set()
            continue
        upper = [list(row) for row in levels[z]]
        lower = [list(row) for row in levels[z + 1]]
        # Below a passage, in the cave its foot is in, so that the
        # passages join; not on the foot itself.
        cave = None
        if foot:
            cave, edge = {foot}, [foot]
            while edge:
                cx, cy = edge.pop()
                for nx, ny in ((cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)):
                    if 0 <= nx < width and 0 <= ny < height and upper[ny][nx] == "." and (nx, ny) not in cave:
                        cave.add((nx, ny))
                        edge.append((nx, ny))
        avoid = taken if z == 0 else springs_above
        inner = [(x, y) for y in range(2, height - 2) for x in range(2, width - 2)
                 if upper[y][x] == "." and (x, y) not in avoid and (x, y) != foot
                 and (cave is None or (x, y) in cave)
                 and all((x + dx, y + dy) not in avoid for dx in (-1, 0, 1) for dy in (-1, 0, 1))]
        if not inner:
            foot = None
            springs_above = set()
            continue
        over = [at for at in inner if lower[at[1]][at[0]] == "."]
        choices = over or inner
        x, y = choices[_hash(z, 8) % len(choices)]
        # A hall at the stair's foot, and a spring in a corner of it, two
        # tiles a side, for the dwarves who dig below (D-151).
        for dy in range(-3, 4):
            for dx in range(-3, 4):
                if 1 <= x + dx < width - 1 and 1 <= y + dy < height - 1:
                    lower[y + dy][x + dx] = "."
        levels[z + 1] = ["".join(row) for row in lower]
        corners = [(x + 2, y + 2), (x - 3, y + 2), (x + 2, y - 3), (x - 3, y - 3)]
        spring = next(((sx, sy) for sx, sy in corners
                       if 1 <= sx and sx + 1 < width - 1 and 1 <= sy and sy + 1 < height - 1), None)
        springs = [] if spring is None else [
            (spring[0] + dx, spring[1] + dy) for dy in (0, 1) for dx in (0, 1)]
        found.append((z, (x, y), springs))
        foot = (x, y)
        springs_above = set(springs)
    return found


def colony(scene=None, crowd=None):
    """The dwarf colony, 40 by 30, and a row of readouts below it: its
    surface, outcrops of rock on open ground, and the earth under it,
    levels of rock with caves and veins of ore (D-75, D-150). With a
    `scene`, a small world for a test of its own instead: its `map` drawn
    into solid rock from the cavern's corner, on one level unless it says
    `below`, and its dwarves as it says (see `scenes`). With a `crowd`, the
    colony with that many dwarves in a cavern wide enough, to measure how
    it scales (D-126)."""
    # A crowd of a thousand or more needs a wider cave: 120 by 90 (D-134).
    width, height = (120, 90) if crowd and crowd >= 1000 else (40, 30)
    # The surface (D-150): open ground, with outcrops of rock here and
    # there; the ore is below.
    grid = surface(width, height)
    if scene:
        grid = [["#"] * width for _ in range(height)]
        for dy, line in enumerate(scene["map"]):
            for dx, tile in enumerate(line):
                grid[11 + dy][15 + dx] = tile
    # Veins: short wandering runs of ore from fixed starts, by a small
    # fixed generator so the map is the same every time it is made.
    state = 7

    def next_value(n):
        nonlocal state
        state = (state * 1103515245 + 12345) % (1 << 31)
        return (state >> 16) % n

    steps = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)]
    # Trees on the open ground of the surface (D-153), a tile in nine or
    # so, none beside another, and none near where the colony lives:
    # each at a stage and an age of its own.
    trees = []
    for y in range(1, height - 1):
        for x in range(1, width - 1):
            clearing = 10 <= x <= 28 and 6 <= y <= 22
            beside = any(abs(x - tx) <= 1 and abs(y - ty) <= 1 for tx, ty, *_ in trees)
            if grid[y][x] == "." and not clearing and not beside and _hash(x, y, 31) % 9 == 0:
                trees.append((x, y, _hash(x, y, 32) % 3, _hash(x, y, 33) % 9000, _hash(x, y, 34) % 3 == 0))
    # Two cave goats grazing the open ground, away from the camp and the
    # trees (D-157).
    goats = [(x, y) for y in range(1, height - 1) for x in range(1, width - 1)
             if grid[y][x] == "." and not (10 <= x <= 28 and 6 <= y <= 22)
             and all(abs(x - tx) > 1 or abs(y - ty) > 1 for tx, ty, *_ in trees)
             and _hash(x, y, 35) % 97 == 0][:2]
    dwarves = [(18, 15), (19, 15), (20, 15), (21, 15), (22, 15)]
    needs = [(300, 200, 900), (800, 1100, 200), (100, 600, 1500), (1000, 400, 600), (500, 1300, 1800)]
    # Each dwarf's temper (D-82): diligent, kind, thrifty, lazy, even.
    # Work, care, thrift, sloth, and how talkative (D-409).
    tempers = [(220, 300, 6, 600, 1300), (140, 700, 6, 700, 600), (170, 250, 12, 700, 900), (100, 400, 6, 1000, 400), (150, 400, 6, 700, 1100)]
    pool = [(16, 12), (17, 12), (16, 13), (17, 13)]
    beds = [(23, 12), (23, 14), (23, 16)]
    mushrooms = [(17, 17), (19, 17), (21, 17)]
    market = (20, 12)
    # The workshops in a row south of the camp, each three by three about
    # its middle, where its worker stands (D-292): forge, anvil and
    # mason's bench (D-115), and the architect's drafting table (D-125);
    # the hearth, still and jeweller's bench the colony builds where its
    # plan says (D-120, D-121).
    workshops = [(12, 19), (15, 19), (18, 19), (21, 19), (24, 19)]
    # And a carpenter's bench, for the wood of the trees round the camp,
    # to work while it has no metal (D-153).
    numbers = [0, 1, 2, 6, 12]
    # Each dwarf's role (D-124): the diligent one plans; two mine, digging
    # for ore first (D-151).
    roles = ["architect", "cook", "miner", "miner", "mason"]
    # Each dwarf's own things: ten coins, its pick (the diligent first
    # dwarf's of steel, D-114), and a full waterskin; the jeweller a flute
    # and the mason a deck of cards, to pass the time with (D-143).
    pastimes = [None, None, "stalk-flute", None, "playing-cards"]
    kit = [dict(coins=10, pick="steel-pick" if i == 0 else "pick", skin=1200, pastime=pastimes[i]) for i in range(5)]
    meals = 6
    takings = 60
    if crowd:
        # Its dwarves in rows from the cavern's corner, away from its
        # places, each like one of the colony's five in turn; one plans.
        taken = set(pool + beds + mushrooms + workshops + [market])
        spots = [(x, y) for y in range(6, height - 5) for x in range(6, width - 6)
                 if (x, y) not in taken and grid[y][x] == "."]
        dwarves = spots[:crowd]
        needs = [needs[i % 5] for i in range(crowd)]
        tempers = [tempers[i % 5] for i in range(crowd)]
        kit = [kit[i % 5] for i in range(crowd)]
        cycle = ["cook", "jeweller", "miner", "mason", "smith", "brewer", "miner", "miner"]
        roles = ["architect"] + [cycle[i % len(cycle)] for i in range(crowd - 1)]
        # A crowd stands where the trees and goats would (D-153).
        trees, goats = [], []
    # The colony trades among its dwarves, with no stall nor trader for
    # now (D-139); a scene may have them.
    if not scene:
        market = None
    # The colony's coffer where the stall stood, its first dwarf its
    # treasurer, with nothing in it, and nothing owed (D-164).
    coffer, treasurer, gold, doors, walls = (20, 12), 0, 0, [], []
    balances = [0] * len(dwarves)
    if scene:
        # A scene's places are its map's, in reading order, and each of
        # its dwarves is even-tempered, fed, watered and rested, with the
        # usual things, unless the scene says otherwise.
        def marked(tile):
            return [(x, y) for y in range(height) for x in range(width) if grid[y][x] == tile]
        dwarves, pool, beds, mushrooms, workshops = (marked(t) for t in "dwbmW")
        # A scene's trees, grown (D-153).
        trees = [(x, y, 2, 0, False) for x, y in marked("T")] + [(x, y, 2, 0, True) for x, y in marked("P")]
        # A scene's goats (D-157).
        goats = marked("g")
        for x, y in goats:
            grid[y][x] = "."
        for x, y, *_ in trees:
            grid[y][x] = "."
        # Its workshops are numbered as it says, in reading order.
        numbers = scene.get("workshops", list(range(len(workshops))))
        assert len(numbers) == len(workshops), scene["map"]
        market = (marked("M") or [None])[0]
        # A scene's coffer, if it has one, its treasurer the dwarf it
        # names, if any, the `gold` in the coffer and what the colony owes
        # each dwarf, its `balance` (D-164).
        coffer = (marked("C") or [None])[0]
        # A scene's doors (D-168), and walls built (D-172).
        doors = marked("D")
        walls = marked("X")
        treasurer = scene.get("treasurer")
        gold = scene.get("gold", 0)
        said = scene.get("dwarves", [{}] * len(dwarves))
        assert len(said) == len(dwarves), scene["map"]
        needs = [d.get("needs", (0, 0, 0)) for d in said]
        balances = [d.get("balance", 0) for d in said]
        tempers = [d.get("temper", (150, 400, 6, 700)) for d in said]
        roles = [d.get("role", "miner") for d in said]
        kit = [dict(coins=d.get("coins", 10), pick=d.get("pick", "pick"), skin=d.get("skin", 1200),
                    pastime=d.get("pastime")) for d in said]
        meals = scene.get("meals", 6)
        takings = scene.get("takings", 0)
        for x, y in dwarves + pool + beds + mushrooms + workshops + ([market] if market else []) + ([coffer] if coffer else []) + doors + walls:
            grid[y][x] = "."
    # Each dwarf its own nature (D-162); a scene's are plain, so that
    # only what it tests sets them apart.
    natures = [None] * len(dwarves) if scene else [nature_of(i, roles[i]) for i in range(len(dwarves))]
    for tile, places in [("d", dwarves), ("w", pool), ("b", beds), ("m", mushrooms), ("M", [market] if market else []), ("W", workshops), ("C", [coffer] if coffer else []), ("D", doors), ("X", walls)]:
        for x, y in places:
            assert grid[y][x] == ".", (x, y)
            grid[y][x] = tile
    rows = ["".join(r) for r in grid]
    none = "Signal(None)"

    def ref(id):
        return f'Signal(Entity("{id}"))'

    def attached(to, how):
        return f'"Attached": {{"to": {ref(to) if to else none}, "how": Int({how})}}'

    def anatomy(body, fed, creature="dwarf", strength=100):
        """A body's parts (D-90): a chest with a neck, head, heart and
        belly on it, hips under the belly, two arms ending in hands, two
        legs ending in feet, a mouth, two eyes and two ears (D-92) on the
        head, and a stomach in the belly. Each part has health and takes
        harm, and the head and heart are vital (D-95); when the body is
        `fed`, each holds energy and water too, burns a little of the one
        and sweats a little of the other now and then, the stomach holds
        what it eats, and fat on the belly and thighs keeps what the blood
        can spare (D-91)."""
        idle = '"item": Signal(None), "into": Signal(None)'
        # What each part holds, as the creature's file says (D-158).
        holds = holds_of(creature)
        each = holds["part"]
        (energy, most_energy), (water, most_water) = each["energy"], each["water"]
        whole = f'"Health": {{"amount": Int({each["health"]}), "most": Int({each["health"]})}}, "Harm": {{}}'
        wet = f', "Water": {{"amount": Int({water}), "most": Int({most_water})}}, "Sweat": {{"amount": Int(1), "every": Int({each["sweat"]})}}'
        burns = f'"Upkeep": {{"amount": Int(1), "every": Int({each["burn"]})}}'
        store = f', "Energy": {{"amount": Int({energy}), "most": Int({most_energy})}}, {burns}' + wet
        gut = f', "Energy": {{"amount": Int(0), "most": Int({holds["stomach"]})}}, {burns}' + wet
        fat, most_fat = holds["fat"]

        def part(name, on, kind, energy=store):
            return f'(id: "{body}-{name}", components: {{{kind}, {attached(f"{body}-{on}" if on != "body" else body, 1)}, {whole}{energy if fed else ""}}})'

        organs = {
            "head": ', "Vital": {}', "heart": '"Heart": {}, "Vital": {}', "stomach": '"Stomach": {}',
            "mouth": '"Mouth": {}', "eye": '"Eye": {}', "ear": '"Ear": {}', "foot": '"Foot": {}',
            "hand": f'"Hand": {{"grip": Int(4000)}}, "Grip": {{{idle}}}, "Deed": {{{idle}}}',
        }
        # Its parts and fat as `data/creatures/dwarf.ron` says, in its
        # order (D-157): a limb lends the strength it says (D-107).
        parts = []
        for piece in pieces_of(creature):
            name, on, kind = piece["name"], piece["on"], piece.get("is", "part")
            if kind == "fat" and fed:
                parts.append(
                    f'(id: "{body}-{name}", components: {{"Fat": {{}}, {attached(f"{body}-{on}", 1)}, '
                    f'"Energy": {{"amount": Int({fat}), "most": Int({most_fat})}}}})'
                )
            if kind != "part":
                continue
            what = []
            if "limb" in piece:
                # In the hundredths of it its nature has (D-162).
                brawn = piece.get("brawn", 0) * strength // 100
                lends = f', "Brawn": {{"amount": Int({brawn})}}' if brawn else ""
                what.append(f'"Limb": {{"kind": Int({LIMBS.index(piece["limb"])})}}{lends}')
            if "organ" in piece:
                what.append(organs[piece["organ"]])
            parts.append(part(name, on, "".join(what), gut if piece.get("organ") == "stomach" else store))
        return parts

    def thing(id, at, kind, to, how, extra="", count=1, z=0):
        """A thing of the catalogue's `kind`, `count` of them if it stacks,
        on level `z`."""
        x, y = at
        stack = f'"Stack": {{"kind": Int({KIND[kind]}), "count": Int({count})}}'
        place = f'{TILE}, {POSITION}' if z == 0 else (
            f'"Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}')
        return f'(id: "{id}", at: ({x}, {y}), components: {{{stack}{extra}, {attached(to, how)}, {place}}})'

    # A dwarf has thought nothing yet (D-117).
    NO_THOUGHT = ", ".join(f'"{key}": Int({2**32 - 1})' for key in ["habit", "first", "second", "third"])
    # How the colony governs itself (D-164): its treasurer, at first its
    # first dwarf, holding the coffer's key; and half its free gold for
    # what its plan marks, till its dwarves first vote (D-334).
    polity = f'"Polity": {{"treasurer": {ref(f"dwarf-{treasurer}") if treasurer is not None else none}, "judge": {none}, "build": Int(500)}}'
    entities = [
        f'(id: "colony", components: {{"Colony": {{}}, {polity}}})',
    ]
    def recipe(number, at, takes, makes, yields, work, keeps, most, role, mends, rest, apart, wears):
        (t1, c1), (t2, c2), (t3, c3) = (takes + [(None, 0)] * 3)[:3]
        (m2, y2), (m3, y3) = (rest + [(None, 0)] * 2)[:2]
        kind = lambda name: KIND[name] if name else 0
        return (
            f'(id: "recipe-{number}", components: {{"Recipe": {{"number": Int({number}), "at": Int({at}), '
            f'"takes": Int({kind(t1)}), "count": Int({c1}), "takes2": Int({kind(t2)}), "count2": Int({c2}), '
            f'"takes3": Int({kind(t3)}), "count3": Int({c3}), "makes": Int({KIND[makes]}), '
            f'"yields": Int({yields}), "work": Int({work}), "keeps": Bool({str(keeps).lower()}), '
            f'"most": Int({most}), "role": Int({ROLE[role]}), "mends": Bool({str(mends).lower()}), '
            f'"makes2": Int({kind(m2)}), "yields2": Int({y2}), "makes3": Int({kind(m3)}), "yields3": Int({y3}), '
            f'"apart": Bool({str(apart).lower()}), "wears": Int({wears})}}}})'
        )

    for entry in RECIPES:
        if entry[0] < FIRST_RECIPES:
            entities.append(recipe(*entry))
    if scene:
        for number, (x, y) in zip(numbers, workshops):
            entities.append(
                f'(id: "workshop-{number}", at: ({x}, {y}), components: {{"Workshop": {{"number": Int({number})}}, '
                f'"Container": {{"capacity": Int(100)}}, {TILE}, {POSITION}}})'
            )
    else:
        # The colony starts with no workshop (D-415): its founders mark
        # where their drafting table goes, where it used to stand, and
        # build it of two logs; the plan, drawn there, sites the rest as
        # the colony can come by their parts (D-414).
        x, y = workshops[numbers.index(6)]
        entities.append(
            f'(id: "founding-site", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(2), "what": Int(6)}}, '
            f'{TILE}, {POSITION}}})'
        )
    def kind_entity(number, name, weight, stacks, does, hands):
        more = f", {does}" if does else ""
        return (
            f'(id: "kind-{name}", components: {{"Kind": {{"number": Int({number}), "weight": Int({weight}), '
            f'"stacks": Bool({str(stacks).lower()}), "hands": Int({hands})}}{more}}})'
        )

    entities += [kind_entity(*kind) for kind in KINDS[:OLDEST_KINDS]]
    entities += [f'(id: "number-{i}", components: {{"Number": {{"source": Int({i})}}}})' for i in range(4)]
    # What a dwarf's body holds at most (D-158), less what it needs.
    body = holds_of("dwarf")["body"]
    (_, most_water), (_, most_energy), (_, most_rest) = body["water"], body["energy"], body["rest"]
    for i, ((x, y), (t, h, r)) in enumerate(zip(dwarves, needs)):
        dwarf = f"dwarf-{i}"
        entities.append(
            f'(id: "{dwarf}", at: ({x}, {y}), components: {{"Mind": {{"aid": Signal(None), "tool": {ref(f"pick-{i}")}}}, "Thought": {{{NO_THOUGHT}}}, '
            f'"Water": {{"amount": Int({most_water - t}), "most": Int({most_water})}}, "Sweat": {{"amount": Int(1), "every": Int({body["sweat"]})}}, '
            f'"Rest": {{"amount": Int({most_rest - r}), "most": Int({most_rest})}}, "Drink": {{"from": Signal(None)}}, "Lie": {{}}, '
            f'"Leisure": {{"amount": Int({LEISURE[i % 5]}), "most": Int(6000)}}, '
            f'"Temper": {{"work": Int({tempers[i][0]}), "care": Int({tempers[i][1]}), "thrift": Int({tempers[i][2]}), '
            f'"sloth": Int({tempers[i][3]}), "talk": Int({tempers[i][4] if len(tempers[i]) > 4 else 1000})}}, {nature_component(natures[i])}"Mood": {{}}, "Light": {{"radius": Int({TUNING["lamp_light"]}), "fuel": Int({TUNING["lamp_fuel"]}), "most": Int({TUNING["lamp_fuel"]})}}, {'' if scene else '"Skill": {}, '}'
            f'"Energy": {{"amount": Int({most_energy - h}), "most": Int({most_energy})}}, '
            f'"Exertion": {{}}, "Toil": {{}}, "Crafting": {{}}, "Errand": {{}}, "Intent": {{}}, "Account": {{"balance": Int({balances[i]})}}, "Role": {{"held": Int({held(roles[i])}), "whom": Signal(None)}}, "Shove": {{}}, "Barter": {{}}, "Name": {{"index": Int({i})}}, "Chatter": {{"company": Int(1000), "most": Int(1000), "last": Signal(None)}}, '
            f'"Walker": {{"x": X(0), "y": Y(0), "period": Int(4)}}, "Destination": {{}}, {POSITION}}})'
        )
        entities += anatomy(dwarf, True, strength=(natures[i] or {}).get("strength", 100))
        # What shows how it feels: its face, and a heart near a friend (D-83).
        entities.append(f'(id: "{dwarf}-face", at: ({x}, {y}), components: {{"Face": {{"look": Int(2)}}, {attached(dwarf, 1)}, {POSITION}}})')
        entities.append(
            f'(id: "{dwarf}-fond", at: ({x}, {y}), components: {{"Fond": {{}}, "Hide": {{"hidden": Bool(true)}}, {attached(dwarf, 1)}, {POSITION}}})'
        )
        # What it knows of its own things to start with (D-78).
        for owned, holder in [(f"pick-{i}", f"{dwarf}-hand-1")]:
            entities.append(
                f'(id: "{dwarf}-knows-{owned}", at: ({x}, {y}), components: {{"Recall": {{"who": {ref(dwarf)}, '
                f'"what": {ref(owned)}, "by": {ref(holder)}, "x": X(0), "y": Y(0), "how": Int(2), "mine": Bool(true)}}}})'
            )
        # Things weigh, in grams (D-107); the coins are one stack (D-106).
        # Its own things are its, as all see (D-164).
        mine = f', "Owner": {{"by": {ref(dwarf)}}}'
        # The diligent first dwarf has a steel pick, the others plain ones
        # (D-114).
        entities.append(thing(f"pick-{i}", (x, y), kit[i]["pick"], f"{dwarf}-hand-1", 2, mine))
        # A belt to hang its pick from, in the colony (D-151).
        if not scene:
            entities.append(thing(f"belt-{i}", (x, y), "leather-belt", dwarf, 4, ', "Container": {"capacity": Int(2)}' + mine))
        # A backpack worn on its back, with a full waterskin in it (D-111,
        # D-112).
        entities.append(thing(f"backpack-{i}", (x, y), "backpack", dwarf, 4, ', "Container": {"capacity": Int(6)}' + mine))
        # Its coins in its pack: no purse till it has one made (D-174).
        if kit[i]["coins"]:
            entities.append(thing(f"coin-{i}", (x, y), "coin", f"backpack-{i}", 3, count=kit[i]["coins"]))
        entities.append(
            thing(f"waterskin-{i}", (x, y), "waterskin", f"backpack-{i}", 3,
                  f', "Water": {{"amount": Int({kit[i]["skin"]}), "most": Int(1200)}}, "Drink": {{"from": {none}}}')
        )
        if kit[i]["pastime"]:
            entities.append(thing(f"pastime-{i}", (x, y), kit[i]["pastime"], f"backpack-{i}", 3, mine))
    entities += [f'(id: "pool-{i}", at: ({x}, {y}), components: {{"Pool": {{}}, {offer("pools")}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, '
                 f'"Seep": {{"rate": Int(3)}}, "Solid": {{}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(pool)]
    entities += [f'(id: "bed-{i}", at: ({x}, {y}), components: {{"Bed": {{}}, {offer("beds")}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(beds)]
    grown = lambda energy, rate: f', "Energy": {{"amount": Int({energy}), "most": Int({energy})}}, "Grow": {{"rate": Int({rate})}}'
    entities += [thing(f"mushroom-{i}", (x, y), "mushroom", None, 0, grown(800, 4)) for i, (x, y) in enumerate(mushrooms)]
    mx, my = market or (0, 0)
    # A stall kept by a trader that is no dwarf is solid, its trader on it;
    # one a dwarf keeps, as the colony's, a counter its trader and
    # customers stand at, within reach of each other (D-138).
    keeper = roles.index("trader") if "trader" in roles else None
    counter = '"Solid": {}, ' if keeper is None else ""
    entities += [] if not market else [
        f'(id: "market", at: ({mx}, {my}), components: {{"Market": {{"price": Int(3), "restock": Int(600), '
        f'"larder": {ref("larder")}, "till": {ref("till")}}}, {counter}{TILE}, {POSITION}}})',
        f'(id: "larder", at: ({mx}, {my}), components: {{"Container": {{"capacity": Int(6)}}, {TILE}}})',
        f'(id: "till", at: ({mx}, {my}), components: {{"Container": {{"capacity": Int(100000)}}, '
        f'"Lock": {{"key": {ref("till-key")}, "slot": Bool(true)}}, {TILE}}})',
    ]
    if market and keeper is None:
        entities.append(f'(id: "trader", at: ({mx}, {my}), components: {{"Trader": {{}}, "Name": {{"index": Int(5)}}, {TILE}, {POSITION}}})')
        entities += anatomy("trader", False)
        entities.append(thing("till-key", market, "key", "trader-hand-1", 2))
    elif market:
        entities.append(thing("till-key", market, "key", f"backpack-{keeper}", 3))
    if market:
        # Coins in the till to buy with before anyone has bought (D-121).
        if takings:
            entities.append(thing("takings", market, "coin", "till", 3, count=takings))
        entities += [thing(f"meal-{i}", market, "meal", "larder", 3, grown(1200, 6)) for i in range(meals)]
    # The colony's coffer (D-164), where its gold is kept: anyone may pay
    # in through its slot, only its treasurer, with the key, take out;
    # the key in the treasurer's pack.
    if coffer:
        cx, cy = coffer
        entities.append(
            f'(id: "coffer", at: ({cx}, {cy}), components: {{"Coffer": {{}}, {offer("coffer")}, '
            f'"Stack": {{"kind": Int({KIND["stone-coffer"]}), "count": Int(1)}}, {attached(None, 0)}, '
            f'"Container": {{"capacity": Int(100000)}}, "Lock": {{"key": {ref("coffer-key")}, "slot": Bool(true)}}, {TILE}, {POSITION}}})'
        )
        if treasurer is not None:
            entities.append(thing("coffer-key", coffer, "key", f"backpack-{treasurer}", 3, f', "Opens": {{"lock": {ref("coffer")}}}'))
        if gold:
            entities.append(thing("treasure", coffer, "coin", "coffer", 3, count=gold))
    # Its doors, of stone (D-168).
    entities += [thing(f"door-{i}", (x, y), "stone-door", None, 0, ', "Door": {}') for i, (x, y) in enumerate(doors)]
    entities += [thing(f"wall-{i}", (x, y), "stone-wall", None, 0, ', "Wall": {}, "Solid": {}') for i, (x, y) in enumerate(walls)]
    # The earth's store of energy: the heat of work goes into it, growing
    # food draws on it (D-79). The colony's holds more than its dwarves
    # could ever draw down, so that what grows is bounded by how thick it
    # grows, not by what the earth has left (D-153).
    earth = 50000 if scene else 1_000_000_000
    # Its water, which every body, skin, cask and pool holds a share of:
    # the colony's enough for a hundred and twenty dwarves and their
    # wells; before, at fifty it ran dry, its pools empty (D-426).
    waters = 50000 if scene else 1_000_000
    entities.append(
        f'(id: "earth", components: {{"Earth": {{}}, "Energy": {{"amount": Int({earth}), "most": Int({max(earth, 1000000)})}}, '
        f'"Water": {{"amount": Int({waters}), "most": Int(1000000)}}}})'
    )
    # The colony's counts are in the bar along the top, labelled (D-146),
    # not drawn in the world.
    instances = []
    # The rock and the gold ore as the bits of 16 by 16 chunks (D-84): a
    # bit for each tile, set where there is rock, or ore; past the cave's
    # edge, which is rock all round, nothing.
    # The levels above and below the cave (D-116): solid rock with veins
    # of their own, all floor, which the dwarves dig into, channel and
    # join with stairs.
    def solid_level(starts):
        level = [["#"] * width for _ in range(height)]
        for x, y in starts:
            for _ in range(7):
                if 0 < x < width - 1 and 0 < y < height - 1:
                    level[y][x] = "$"
                dx, dy = steps[next_value(len(steps))]
                x, y = x + dx, y + dy
        return ["".join(r) for r in level]

    # The surface, and the earth under it down to the bottom (D-150),
    # each level its own caves and veins.
    levels = {0: rows} | {z: depths(width, height, z) for z in range(1, BOTTOM + 1)}
    # The caves' passages between levels, stairs worn in the rock: from
    # the surface down, and here and there deeper (D-150).
    taken = set(dwarves + pool + beds + mushrooms + workshops + ([market] if market else []))
    for z, (x, y), springs in [] if scene else passages(levels, width, height, taken):
        entities.append(
            f'(id: "passage-{z}", at: ({x}, {y}), components: {{"Stair": {{}}, '
            f'"Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, '
            f'"Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}})'
        )
        entities += [
            f'(id: "spring-{z + 1}-{i}", at: ({sx}, {sy}), components: {{"Pool": {{}}, {offer("pools")}, '
            f'"Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, '
            f'"Tile": {{"x": X(0), "y": Y(0), "z": Int({z + 1})}}, '
            f'"Position": {{"x": X(0), "y": Y(0), "z": Int({z + 1})}}}})'
            for i, (sx, sy) in enumerate(springs)
        ]
        # Mushrooms by the spring, grown, the first food below (D-151).
        rows = levels[z + 1]
        beside = sorted({(sx + dx, sy + dy) for sx, sy in springs for dx in (-1, 0, 1) for dy in (-1, 0, 1)
                         if rows[sy + dy][sx + dx] == "." and (sx + dx, sy + dy) not in springs
                         and (sx + dx, sy + dy) != (x, y)})
        entities += [
            thing(f"cave-mushroom-{z + 1}-{i}", (mx, my), "mushroom", None, 0, grown(800, 4), z=z + 1)
            for i, (mx, my) in enumerate(beside[:3])
        ]
    if scene:
        levels = {0: rows} | ({1: solid_level([])} if scene.get("below") else {})

    # Past the map's edge, a chunk is solid rock: the world ends there
    # (D-181), as the systems that walk and dig it, bounded by its width
    # and height, take it to.
    def chunk_rows(level, cx, cy, marks, beyond=False):
        words = []
        for row in range(16):
            y, bits = cy * 16 + row, 0
            for column in range(16):
                x = cx * 16 + column
                inside = y < height and x < width
                if (level[y][x] in marks) if inside else beyond:
                    bits |= 1 << column
            words.append(f'"row{row}": Int({bits})')
        return ", ".join(words)

    nothing = ", ".join(f'"row{row}": Int(0)' for row in range(16))
    for z, level in levels.items():
        for cy in range((height + 15) // 16):
            for cx in range((width + 15) // 16):
                at = f'"cx": Int({cx}), "cy": Int({cy}), "z": Int({z})'
                name = f"{cx}-{cy}" if z == 0 else f"{cx}-{cy}-{z}"
                entities.append(f'(id: "chunk-{name}", components: {{"Chunk": {{{at}, {chunk_rows(level, cx, cy, "#$", beyond=True)}}}}})')
                ore = chunk_rows(level, cx, cy, "$")
                # A chunk with no ore has no lode.
                if ore != nothing or z <= 1 and scene:
                    entities.append(f'(id: "lode-{name}", components: {{"Lode": {{{at}, {ore}}}}})')
                entities.append(f'(id: "air-{name}", components: {{"Air": {{{at}, {nothing}}}}})')
                # A scene's colony knows its ground, unless it says not
                # (D-293); the colony itself knows none until it looks.
                if scene and scene.get("known", True):
                    everything = ", ".join(f'"row{row}": Int(65535)' for row in range(16))
                    entities.append(f'(id: "known-{name}", components: {{"Known": {{{at}, {everything}}}}})')
                # Below the surface, the caves' natural floor (D-151).
                hollow = chunk_rows(level, cx, cy, ".")
                if z > 0 and not scene and hollow != nothing:
                    entities.append(f'(id: "hollow-{name}", components: {{"Hollow": {{{at}, {hollow}}}}})')
    comment = [scene["about"]] if scene else [
        f"The dwarf colony's surface, {width} by {height}: # rock, . open ground, d dwarves,",
        "w the pool, b beds, m mushrooms, M the trader's stall, W the workshops:",
        "forge, anvil, mason's bench and the architect's drafting table",
        f"(D-115, D-125). Under it the earth, {BOTTOM} levels deep, each with caves",
        "and veins of ore of its own, more the deeper (D-150). Below the map:",
        "rock mined, gold in the dwarves' purses, the price of a meal and the",
        "meals the stall has. The dwarves start with different needs so they",
        "do not all stop work at once. Each has a mouth and two hands, a purse",
        "with a stack of ten coins (D-106) in one and a pick in the other;",
        "the trader behind the stall has two hands too, the key to its till in",
        "one, a larder of six meals, and a till anyone can pay into but only",
        "the key opens (D-76, D-77), with sixty coins in it to buy with (D-121).",
        "Every thing is of a kind in the colony's",
        "catalogue, which says what it weighs and does (D-109): a hand grips",
        "at most four kilograms, and a body carries what its parts' brawn",
        "bears (D-107). Each dwarf wears a backpack with a waterskin in it,",
        "which it fills at the pool and sips from anywhere (D-111, D-112).",
        "Each sees with an eye, and each dwarf knows from the start",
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
        "shows (D-93). They roast and brew the mushrooms they forage, and eat",
        "and drink from the stores free (D-120); cut the gems they dig and sell",
        "them to the trader (D-121); and make beds while some have none (D-122).",
    ]
    # How the dwarves make up their minds (D-117), last.
    entities += minds("packages/games/colony/data/minds")
    # The colony's plan, drafted by its architect (D-125), last, so that
    # it moves no other entity.
    entities.append('(id: "plan", components: {"Plan": {}})')
    # What the colony builds where its plan says (D-125, D-127), last too.
    # A scene has the colony's first catalogue only: its first kinds,
    # recipes and workshops, and plain rock, as its test expects, unless
    # it asks for `catalogue: "all"` (D-137).
    first = bool(scene) and scene.get("catalogue") != "all"
    marks = {"bed": 1, "site": 2, "well": 4, "door": 5, "wall": 6, "floor": 10, "torch": 12, "hospital": 13}
    for number, workshop in enumerate(WORKSHOPS[:FIRST_WORKSHOPS] if first else WORKSHOPS):
        if first:
            # A scene with the first catalogue keeps the first blueprints,
            # of stone blocks alone, as its test expects (D-414): most
            # parts are of kinds it has not.
            entities.append(
                f'(id: "blueprint-{workshop["name"]}", components: {{"Blueprint": {{"mark": Int({marks["site"]}), '
                f'"number": Int({number}), "blocks": Int({FIRST_BLOCKS[number]})}}}})'
            )
            continue
        if workshop.get("blocks") or workshop.get("parts"):
            # Its parts, up to three kinds (D-414).
            parts = workshop.get("parts", [])
            assert len(parts) <= 3, workshop["name"]
            fields = "".join(
                f', "{field}": Int({KIND[kind]}), "{field}_count": Int({count})'
                for field, (kind, count) in zip(("part", "part2", "part3"), parts)
            )
            entities.append(
                f'(id: "blueprint-{workshop["name"]}", components: {{"Blueprint": {{"mark": Int({marks["site"]}), '
                f'"number": Int({number}), "blocks": Int({workshop.get("blocks", 0)}){fields}}}}})'
            )
    # Beds and wells, as `content/builds.ron` says (D-157).
    for build in content("builds"):
        entities.append(
            f'(id: "blueprint-{build["name"]}", components: {{"Blueprint": {{"mark": Int({marks[build["mark"]]}), '
            f'"blocks": Int({build["blocks"]}), "water": Int({build.get("water", 0)}), "seep": Int({build.get("seep", 0)})}}}})'
        )
    # The catalogue as it grew (D-137), last: the rest of its kinds and
    # recipes, and what each level's rock is made of.
    entities += [kind_entity(*kind) for kind in KINDS[OLDEST_KINDS:FIRST_KINDS if first else None]]
    entities += [] if first else [recipe(*entry) for entry in RECIPES if entry[0] >= FIRST_RECIPES]
    none = 2**32 - 1
    for number, layer in enumerate([] if scene else content("strata")):
        # Three of each to an entity.
        lists = [layer.get(key, []) for key in ("stones", "ores", "gems")]
        for part in range(max(1, *[(len(names) + 2) // 3 for names in lists])):
            fields = [f'"level": Int({layer["level"]})']
            for key, names in zip(("stone", "ore", "gem"), lists):
                chunk = names[part * 3:part * 3 + 3]
                for i in range(3):
                    field = key if i == 0 else f"{key}{i + 1}"
                    value = KIND[chunk[i]] if i < len(chunk) else none
                    fields.append(f'"{field}": Int({value})')
            entities.append(f'(id: "stratum-{number}-{part}", components: {{"Stratum": {{{", ".join(fields)}}}}})')
    # What the colony asks of each role's hands, by which its dwarves take
    # up roles and drop them (D-152), last of all; a scene's only if it
    # asks for `callings`.
    if not scene or scene.get("callings"):
        entities += [f'(id: "calling-{name}", components: {{"Calling": {{"role": Int({number})}}}})'
                     for name, number in ROLE.items()]
    # The dwarf's body and belongings, for newcomers (D-157).
    entities += anatomy_entities("dwarf")
    entities.append(physique_entity("dwarf"))
    # What is said of the colony, by which migrants come (D-153).
    entities.append('(id: "renown", components: {"Renown": {}})')
    # The goats (D-157), each a body with a goat's mind and parts.
    sleep = vocabulary("packages/games/colony/data/minds")[0]["tasks"].index("sleep")
    goat_body = holds_of("goat")["body"]
    (goat_water, goat_most_water), (goat_energy, goat_most_energy), (goat_rest, goat_most_rest) = (
        goat_body["water"], goat_body["energy"], goat_body["rest"])
    for i, (x, y) in enumerate(goats):
        goat = f"goat-{i}"
        entities.append(
            f'(id: "{goat}", at: ({x}, {y}), components: {{"Mind": {{"task": Int({sleep}), "aid": Signal(None), '
            f'"tool": Signal(None)}}, "Species": {{"number": Int({vocabulary("packages/games/colony/data/minds")[0]["species"].index("goat")})}}, '
            f'"Thought": {{{NO_THOUGHT}}}, "Water": {{"amount": Int({goat_water}), "most": Int({goat_most_water})}}, '
            f'"Sweat": {{"amount": Int(1), "every": Int({goat_body["sweat"]})}}, "Rest": {{"amount": Int({goat_rest}), "most": Int({goat_most_rest})}}, '
            f'"Drink": {{"from": Signal(None)}}, "Lie": {{}}, "Temper": {{"sloth": Int(700)}}, "Mood": {{}}, '
            f'"Energy": {{"amount": Int({goat_energy}), "most": Int({goat_most_energy})}}, "Exertion": {{}}, "Intent": {{}}, '
            f'"Walker": {{"x": X(0), "y": Y(0), "period": Int(5)}}, "Destination": {{}}, {POSITION}}})'
        )
        entities += anatomy(goat, True, "goat")
    # The surface's trees (D-153), after all else.
    # Each of a kind of the catalogue's, a plum tree or a plain one (D-158).
    # A grown one offers to be felled (D-161).
    entities += [f'(id: "tree-{i}", at: ({x}, {y}), components: {{"Tree": {{"stage": Int({stage}), "age": Int({age}), '
                 f'"kind": Int({NUMBER["plum-tree" if fruit else "tree"]})}}, {offer("trees") + ", " if stage == 2 else ""}"Solid": {{}}, {TILE}, {POSITION}}})'
                 for i, (x, y, stage, age, fruit) in enumerate(trees)]
    return world("colony", comment, rows, entities, instances)


def appearance():
    """The colony's appearance with its lists of kinds and workshops
    written from its content (D-127): each kind's tile, then its label,
    and each workshop's tile, so that adding one is done in one place."""
    path = "packages/games/colony/data/appearance.ron"
    with open(path) as file:
        text = file.read()
    kinds = content("kinds")

    def listed(names, indent):
        lines, line = [], ""
        for name in names:
            word = f'"{name}",'
            if line and len(indent) + len(line) + 1 + len(word) > 79:
                lines.append(indent + line)
                line = word
            else:
                line = f"{line} {word}" if line else word
        lines.append(indent + line)
        return "\n".join(lines)

    lists = re.split(r'(\(component: "Stack", field: "kind", values: \[\n)(.*?)(\n\s*\](?:, without: \[[^\]]*\])?\))', text, flags=re.S)
    assert len(lists) == 9, "two lists of kinds"
    lists[2] = listed([kind.get("tile", kind["name"]) for kind in kinds], " " * 12)
    lists[6] = listed([kind.get("label", kind["name"].replace("-", " ")) for kind in kinds], " " * 16)
    text = "".join(lists)
    # Each kind's picture, for its bubble, read through what is said of: a
    # thing by its stack's kind, or a kind wanted by its number (D-373,
    # D-375).
    bubbles = re.split(r'(\(component: "Utterance", field: "(?:kind|number)", values: \[\n)(.*?)(\n\s*\], through: [^\n]*\),)', text, flags=re.S)
    assert len(bubbles) == 9, "two lists of bubbles"
    for at in (2, 6):
        bubbles[at] = listed([kind.get("tile", kind["name"]) for kind in kinds], " " * 12)
    text = "".join(bubbles)
    # By the task of the one said of (D-374): what one crying for help
    # lacks, water, food or rest; and the one gossiped of, as it looks
    # at its task.
    _, task_list = vocabulary("packages/games/colony/data/minds")
    lacks = {"drink": "bubble-waterskin", "eat": "bubble-meal", "sleep": "bubble-timber-bed"}
    by_task = re.split(r'(\(component: "Utterance", field: "task", values: \[\n)(.*?)(\n\s*\], through: [^\n]*\),)', text, flags=re.S)
    assert len(by_task) == 9, "two lists by task"
    by_task[2] = listed([lacks.get(task["name"], "bubble-help") for task in task_list], " " * 12)
    by_task[6] = listed(["bubble-" + task["look"] for task in task_list], " " * 12)
    text = "".join(by_task)
    # The minds' names (D-117, D-127): each rule's, then "nothing", each
    # habit's, then "resting"; each task's word on a sheet and the tile a
    # dwarf at it is drawn with; each role's.
    root = "packages/games/colony/data/minds"
    words, task_list = vocabulary(root)
    with open(f"{root}/dwarf.ron") as file:
        mind = ron(file.read())
    quoted = lambda names: ", ".join(f'"{name}"' for name in names)
    rules = quoted([rule["name"] for rule in mind["rules"]] + ["nothing"])
    text, count = re.subn(r'(field: "(?:first|second|third)", values: \[)[^\]]*(\])', rf"\g<1>{rules}\g<2>", text)
    assert count == 3
    habits = quoted([habit["name"] for habit in mind["habits"]] + ["resting"])
    text, count = re.subn(r'(field: "habit", values: \[)[^\]]*(\])', rf"\g<1>{habits}\g<2>", text)
    assert count == 1
    tasks = quoted([task["doing"] for task in task_list])
    # On the sheet, at a glance and on the roster (D-146).
    text, count = re.subn(r'(component: "Mind", fields: \[\(field: "task", values: \[)[^\]]*(\])', rf"\g<1>{tasks}\g<2>", text)
    assert count == 3
    tiles = quoted([task["look"] for task in task_list])
    text, count = re.subn(r'(component: "Mind", field: "task", values: \[)[^\]]*(\])', rf"\g<1>{tiles}\g<2>", text)
    assert count == 1
    roles = quoted(words["roles"])
    text, count = re.subn(r'(component: "Role", fields: \[\(field: "held", flags: true, values: \[)[^\]]*(\])', rf"\g<1>{roles}\g<2>", text)
    assert count == 1
    # A dwarf's knack and fumble, and the kinds it relishes, loathes and
    # loves to pass the time with, by name on its sheet (D-162).
    text, count = re.subn(r'(component: "Nature", fields: \[\(field: "(?:knack|fumble)", values: \[)[^\]]*(\])', rf"\g<1>{roles}\g<2>", text)
    assert count == 2
    labels = "\n" + listed([kind.get("label", kind["name"].replace("-", " ")) for kind in kinds], " " * 20) + "\n" + " " * 16
    text, count = re.subn(r'(component: "Nature", fields: \[\(field: "(?:fare|loathes|pastime)", values: \[)[^\]]*(\])',
                          lambda found: found.group(1) + labels + found.group(2), text)
    assert count == 3
    # Each workshop's tile: of those the colony starts with or builds,
    # not felling, which is none (D-153).
    drawn = [w for number, w in enumerate(WORKSHOPS) if number < FIRST_WORKSHOPS or w.get("blocks") or w.get("parts")]
    tiles = ", ".join(f'"{workshop["name"]}"' for workshop in drawn)
    text, count = re.subn(r'(\(component: "Workshop", field: "number", values: \[)[^\]]*(\])', rf"\g<1>{tiles}\g<2>", text)
    assert count == 1
    workshops = ", ".join(f'"{workshop["name"]}"' for workshop in WORKSHOPS)
    # A workshop's name on its sheet, and what a tool is for (D-146).
    text, count = re.subn(r'(\(component: "Workshop", name: "workshop", field: "number", values: \[)[^\]]*(\]\))', rf"\g<1>{workshops}\g<2>", text)
    assert count == 1
    text, count = re.subn(r'(\(field: "workshop", values: \[)[^\]]*(\], then: ", pace "\))', rf"\g<1>{workshops}\g<2>", text)
    assert count == 1
    return text


def main():
    # `crowd <n> <path>` makes the colony with n dwarves at path, to
    # measure; a thousand and more are too big to keep (D-134).
    if sys.argv[1:2] == ["crowd"]:
        with open(sys.argv[3], "w") as file:
            file.write(colony(crowd=int(sys.argv[2])))
        return
    # `scene <name>` makes only that scene of the colony's.
    if sys.argv[1:2] == ["scene"]:
        for name, scene in scenes(sys.argv[2]).items():
            with open(f"packages/games/colony/data/scenes/{name}.ron", "w") as file:
                file.write(colony(scene))
        return
    text = appearance()
    with open("packages/games/colony/data/appearance.ron", "w") as file:
        file.write(text)
    for name, make in [("platformer", platformer), ("race", race), ("ants", ants), ("colony", colony)]:
        # Made first, so a mistake in the map leaves the old file whole.
        text = make()
        with open(f"packages/games/{name}/data/world.ron", "w") as file:
            file.write(text)
    # The colony at scale, to measure (D-126).
    for crowd in [50, 200]:
        with open(f"packages/games/colony/data/scenes/scale-{crowd}.ron", "w") as file:
            file.write(colony(crowd=crowd))
    # The colony's scenes, each a small world for a test of its own.
    for name, scene in scenes().items():
        text = colony(scene)
        with open(f"packages/games/colony/data/scenes/{name}.ron", "w") as file:
            file.write(text)


if __name__ == "__main__":
    main()