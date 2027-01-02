#!/usr/bin/env python3
"""Writes the dwarf colony's cave (D-75), too big to keep by hand, and
its scenes. It is drawn as a map, kept as a
comment at the top of its world file, and written out as entities and
template instances, a row's run of equal tiles as one repeated
instance. Edit the map here, not the world file.

Run from the repository root: python3 scripts/worlds.py, or
python3 scripts/worlds.py scene <name> for one of the colony's scenes.
"""
import functools
import os
import re
import sys

POSITION = '"Position": {"x": X(0), "y": Y(0)}'
TILE = '"Tile": {"x": X(0), "y": Y(0)}'


# The fields of a blueprint for the kinds of its parts (D-583).
PART_FIELDS = ("part", "part2", "part3", "part4", "part5", "part6")


def world(name, comment, rows, entities, instances, settings):
    out = ["// " + line if line else "//" for line in comment] + ["//"]
    out += ["// " + row for row in rows]
    # What is true of this world and not of the game, given to every
    # system over the tuning (D-455): how wide and high its map is.
    own = ", ".join(f'"{key}": {value}' for key, value in settings.items())
    out += ["(", f'    name: "{name}",', f"    settings: {{{own}}},", "    entities: ["]
    out += ["        " + entity + "," for entity in entities]
    out += ["    ],", "    instances: ["]
    out += ["        " + instance + "," for instance in instances]
    out += ["    ],", ")", ""]
    return "\n".join(out)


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


def content(name, key=None):
    """A list of the colony's content, from `data/content/{name}.ron`
    (D-127), its list `key`, if not of that name."""
    with open(f"packages/games/colony/data/content/{name}.ron") as file:
        return ron(file.read())[key or name]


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


# The sorts of things stockpiles keep apart (D-493), and what made things
# furnish a place as (D-498).
SORTS = content("sorts")
FITTINGS = content("fittings")


def first_of(sorts, kind):
    """The number of the first of `sorts` that names `kind`, or says what it
    is; none if none does."""
    def is_of(sort):
        having = sort.get("having", [])
        looks = sort.get("looks", [])
        said = having and all(what in kind for what in having)
        drawn = not looks or (kind.get("look") or [""])[0] in looks
        plain = not having and looks and drawn
        return (said and drawn) or plain or any(re.search(part, kind["name"]) for part in sort.get("named", []))

    return next((number for number, sort in enumerate(sorts) if is_of(sort)), None)


def does(kind):
    """The components on a kind's entity that say what it does."""
    parts = []
    if "digs" in kind:
        parts.append(f'"Digs": {{"speed": Int({kind["digs"]})}}')
    if "edible" in kind:
        food = kind["edible"]
        parts.append(f'"Edible": {{"energy": Int({food["energy"]}), "grow": Int({food["grow"]})}}')
    # What is left of it, eaten up or rotted (D-512).
    if "edible" in kind and "food-scraps" in NUMBER:
        parts.append(f'"Leaves": {{"kind": Int({NUMBER["food-scraps"]}), "odds": Int(500)}}')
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
    # What it holds of lamp oil, and whether made full (D-454).
    if "oils" in kind:
        most, full = kind["oils"]
        parts.append(f'"Oils": {{"most": Int({most}), "full": Bool({str(full).lower()})}}')
    # How many things a stockpile's tile holds in it, and whether of drinks
    # (D-493).
    if "stows" in kind:
        room, liquid = kind["stows"]
        parts.append(f'"Stows": {{"room": Int({room}), "liquid": Bool({str(liquid).lower()})}}')
    # The sort of thing it is, for the stockpiles (D-493).
    sort = first_of(SORTS, kind)
    parts.append(f'"Sort": {{"number": Int({sort}), "liquid": Bool({str(bool(SORTS[sort].get("liquid"))).lower()})}}')
    # What it furnishes a place as (D-498).
    fitting = first_of(FITTINGS, kind)
    if fitting is not None:
        parts.append(f'"Fits": {{"fitting": Int({fitting})}}')
    # What a seed of it grows into, sown (D-454).
    if "plants" in kind:
        parts.append(f'"Plants": {{"tree": Int({NUMBER[kind["plants"]]})}}')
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


def looks_of(i):
    """How the dwarf numbered `i` looks (D-698)."""
    fields = ("hair", "tunic", "cut", "beard", "iris")
    return '"Looks": {' + ", ".join(f'"{field}": Int({i})' for field in fields) + "}"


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


MINDS = "packages/games/colony/data/minds"


def of_species(name):
    """Which creature it is, for all but a dwarf (D-538)."""
    number = vocabulary(MINDS)[0]["species"].index(name)
    return {"species": number} if number else {}


def breeds():
    """The creatures that may live in a cavern (D-538), each a `Breed` as its
    file says, with its anatomy and physique; and what grows there."""
    entities = []
    for name in vocabulary(MINDS)[0]["species"][1:]:
        wild = creature_of(name).get("wild")
        if not wild:
            continue
        entities += anatomy_entities(name)
        entities.append(physique_entity(name))
        low, deep = wild["levels"]
        least, most = wild["many"]
        fields = {"low": low, "deep": deep, "least": least, "most": most} | of_species(name)
        fields |= {key: wild[key] for key in ("odds", "period", "sloth", "harm", "every", "sees", "charm", "hides")}
        values = ", ".join(f'"{key}": Int({value})' for key, value in fields.items())
        entities.append(f'(id: "breed-{name}", components: {{"Breed": {{{values}, "fierce": Bool({str(wild["fierce"]).lower()})}}}})')
    for flora in content("caverns", "flora"):
        entities.append(f'(id: "flora-{flora["kind"]}", components: {{"Flora": {{"kind": Int({NUMBER[flora["kind"]]}), "odds": Int({flora["odds"]}), '
                        f'"tall": Bool({str("glow" in flora).lower()}), "glow": Int({flora.get("glow", 0)})}}}})')
    return entities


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
    } | of_species(name)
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
        } | of_species(name)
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


# The colony's map, in tiles, the surface and every level under it, as
# the tuning has it (D-455), and the ground its camp was laid out on,
# which a scene and a crowd's corner keep: the camp is in the middle of
# the map. Every world says its own size, in its settings.
SIZE = (TUNING["width"], TUNING["height"])
CAMP = (40, 30)


def surface(width, height, camp=(0, 0), wide=False):
    """The surface (D-150): open ground, with outcrops of rock, each grown
    by a walk from where it starts; no ore, which lies below. The camp's
    six outcrops are about `camp`, the corner of its ground; a `wide`
    surface has as many again for each such ground beyond it, where a
    fixed generator puts them (D-455)."""
    grid = [["."] * width for _ in range(height)]
    ox, oy = camp
    outcrops = [(4, 4, 34), (33, 5, 30), (5, 24, 28), (33, 24, 34), (28, 14, 14), (10, 15, 12)]
    outcrops = [(x + ox, y + oy, size) for x, y, size in outcrops]
    if wide:
        grounds = width * height // (CAMP[0] * CAMP[1]) - 1
        for more in range(6 * grounds):
            x, y = _hash(more, 12) % (width - 2) + 1, _hash(more, 13) % (height - 2) + 1
            # None on the camp's own ground.
            if not (ox <= x < ox + CAMP[0] and oy <= y < oy + CAMP[1]):
                outcrops.append((x, y, 12 + _hash(more, 14) % 24))
    for number, (x, y, size) in enumerate(outcrops):
        for step in range(size):
            for dx, dy in [(0, 0), (1, 0), (0, 1)]:
                if 0 <= x + dx < width and 0 <= y + dy < height:
                    grid[y + dy][x + dx] = "#"
            way = _hash(number, step, 11) % 4
            x = min(width - 2, max(1, x + (1, -1, 0, 0)[way]))
            y = min(height - 2, max(1, y + (0, 0, 1, -1)[way]))
    return grid


@functools.lru_cache(maxsize=None)
def depths(width, height, z):
    """Level `z` under the surface (D-150): rock, with caves carved by a
    cellular automaton, more and wider the deeper, and veins of ore, more
    the deeper. Its rows, in the colony's letters. The same for every world
    of a size, so worked out once: it took all but a second of the run."""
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
    # Twice as many, and three times as long, since D-492: one tile in a
    # hundred was ore, in veins of seven, and a colony had none to smelt.
    for vein in range(8 + min(z, 120) // 10):
        start = _hash(z, vein, 2)
        x, y = start % width, (start >> 8) % height
        for step in range(16 + (start >> 16) % 12):
            if rows[y][x] == "#":
                rows[y][x] = "$"
            dx, dy = ways[_hash(z, vein * 16 + step, 3) % 8]
            x, y = min(width - 1, max(0, x + dx)), min(height - 1, max(0, y + dy))
    return ["".join(row) for row in rows]


# How many levels the passages from the surface reach down, and one level
# in so many below that has a passage to the next (D-150).
ENTRANCE = 5
PASSAGE_ODDS = 4


# The grand caverns (D-537): how many levels lie between one's floor and the
# next one's roof, at the least and at the most.
CAVERNS_APART = (3, 16)


@functools.lru_cache(maxsize=None)
def caverns(width, height):
    """The grand caverns (D-537), each one hollow several levels high: its
    top level and centre, and for each of its levels the floor to stand on,
    the air over the level below, the ledges' stairs down, and the lake on
    its lowest. Wide in its lower half and narrowing to its roof, uneven all
    round; where the level under it is open too, there is no floor but a
    ledge along the wall and a spur of rock out to each stair."""
    found = []
    z = 4
    while True:
        number = len(found)
        high = 3 + _hash(number, 41) % 4
        if z + high >= BOTTOM:
            return found
        # Wider the deeper, by how wide the map is.
        most_x, most_y = width // 4, height // 4
        rx = min(most_x, 7 + _hash(number, 42) % 6 + min(z, 60) // 12)
        ry = min(most_y, 5 + _hash(number, 43) % 4 + min(z, 60) // 20)
        cx = rx + 2 + _hash(number, 44) % max(1, width - 2 * rx - 4)
        cy = ry + 2 + _hash(number, 45) % max(1, height - 2 * ry - 4)
        if number == 0:
            # The first beside the way down from the camp, which is in the
            # middle of the map: whoever digs deep enough comes to it. The
            # rest lie where they lie.
            cx = min(width // 2 + 4, width - rx - 2)
            cy = max(height // 2 - 8, ry + 2)

        def open_at(k):
            # How wide at level `k` of it, in thousandths.
            wide = [560, 780, 920, 1000, 960, 880][k * 5 // max(1, high - 1)] if k < high else 0
            slice_ = set()
            for y in range(cy - ry - 1, cy + ry + 2):
                for x in range(cx - rx - 1, cx + rx + 2):
                    if not (1 <= x < width - 1 and 1 <= y < height - 1):
                        continue
                    rough = 880 + _hash(number, x // 2, y // 2, 46) % 240
                    dx, dy = (x - cx) * 1000 // rx, (y - cy) * 1000 // ry
                    if dx * dx + dy * dy <= (wide * rough // 1000) ** 2:
                        slice_.add((x, y))
            return slice_

        slices = [open_at(k) for k in range(high)]
        around = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1)]
        deep = [{at for at in slice_ if all((at[0] + dx, at[1] + dy) in slice_ for dx, dy in around)}
                for slice_ in slices]
        # The air: over what is open below, two tiles in from the wall.
        air = [set() for _ in range(high)]
        for k in range(high - 1):
            inner = {at for at in deep[k] if all((at[0] + dx, at[1] + dy) in deep[k] for dx, dy in around)}
            air[k] = {at for at in inner if at in slices[k + 1]}
        stairs = []
        for k in range(high - 1):
            # From the ledge down onto the next: the foot joined to its ledge
            # by a spur of rock, two tiles wide.
            ledge = sorted(at for at in slices[k] - air[k] if at in slices[k + 1] and at not in stairs[-1:])
            if not ledge:
                continue
            top = ledge[_hash(number, k, 47) % len(ledge)]
            x, y = top
            while (x, y) in air[k + 1] or (x, y) == top:
                for dx, dy in around:
                    air[k + 1].discard((x + dx, y + dy))
                # Outward, away from the middle.
                ax, ay = x - cx, y - cy
                if abs(ax) * ry >= abs(ay) * rx:
                    x += 1 if ax >= 0 else -1
                else:
                    y += 1 if ay >= 0 else -1
            stairs.append(top)
        # A lake on its floor, in two caverns of three, off the last stair.
        lake = set()
        if _hash(number, 48) % 3:
            floor = sorted(deep[-1])
            lx, ly = floor[_hash(number, 49) % len(floor)]
            size = 2 + _hash(number, 50) % 3
            foot = stairs[-1] if stairs else (cx, cy)
            lake = {(x, y) for x, y in floor
                    if (x - lx) ** 2 + (y - ly) ** 2 * 2 <= size * size + _hash(number, x, y, 51) % 3
                    and max(abs(x - foot[0]), abs(y - foot[1])) > 1}
        found.append({"z": z, "at": (cx, cy), "round": (rx, ry), "slices": slices, "air": air,
                      "stairs": stairs, "lake": sorted(lake)})
        low, most = CAVERNS_APART
        z += high + low + _hash(number, 52) % (most - low + 1)


@functools.lru_cache(maxsize=None)
def lakes(width, height):
    """Water that lies in the caves (D-537), here and there, wherever the
    earth has a hollow for it: on one level in five, off the caverns', in the
    widest open ground of it. Each a level and its tiles."""
    held = {cavern["z"] + k for cavern in caverns(width, height) for k in range(len(cavern["slices"]))}
    found = []
    for z in range(2, BOTTOM + 1):
        if z in held or _hash(z, 61) % 5:
            continue
        rows = depths(width, height, z)
        clear = sorted((x, y) for y in range(2, height - 2) for x in range(2, width - 2)
                       if all(rows[y + dy][x + dx] == "." for dx in (-1, 0, 1) for dy in (-1, 0, 1)))
        if not clear:
            continue
        x, y = clear[_hash(z, 62) % len(clear)]
        found.append((z, sorted({(x + dx, y + dy) for dx in (0, 1) for dy in (0, 1)
                                 if rows[y + dy][x + dx] == "."})))
    return found


def passages(levels, width, height, taken, camp=None, shut=None):
    """The caves' passages between levels (D-150): a stair from each of
    the first `ENTRANCE` levels to the next, and from one level in
    `PASSAGE_ODDS` below them, so that caves join in systems a few levels
    deep. Each is where a cave of its level lies over one of the next, or,
    with none, over rock, and opens into a small hollow carved at its foot.
    No water comes with it (D-537): that lies where the earth has it. None on
    the tiles of `shut`, by level, where there is water or no floor. Carves
    `levels`; the passages, each a level and a tile."""
    found = []
    foot = None
    shut = shut or {}
    for z in range(0, BOTTOM):
        if z >= ENTRANCE and _hash(z, 7) % PASSAGE_ODDS:
            foot = None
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
        avoid = (taken if z == 0 else set()) | shut.get(z, set())
        under = shut.get(z + 1, set())
        # The way down from the surface is on the camp's ground (D-455).
        (left, top), (right, bottom) = (2, 2), (width - 2, height - 2)
        if z == 0 and camp:
            left, top = max(left, camp[0] + 2), max(top, camp[1] + 2)
            right, bottom = min(right, camp[0] + CAMP[0] - 2), min(bottom, camp[1] + CAMP[1] - 2)
        inner = [(x, y) for y in range(top, bottom) for x in range(left, right)
                 if upper[y][x] == "." and (x, y) not in avoid and (x, y) not in under and (x, y) != foot
                 and (cave is None or (x, y) in cave)
                 and all((x + dx, y + dy) not in avoid for dx in (-1, 0, 1) for dy in (-1, 0, 1))]
        if not inner:
            foot = None
            continue
        over = [at for at in inner if lower[at[1]][at[0]] == "."]
        choices = over or inner
        x, y = choices[_hash(z, 8) % len(choices)]
        # A small hollow at the stair's foot.
        for dy in range(-1, 2):
            for dx in range(-1, 2):
                if 1 <= x + dx < width - 1 and 1 <= y + dy < height - 1:
                    lower[y + dy][x + dx] = "."
        levels[z + 1] = ["".join(row) for row in lower]
        found.append((z, (x, y)))
        foot = (x, y)
    return found


def colony(scene=None, crowd=None, size=None):
    """The dwarf colony, as wide and high as the tuning says, its camp in
    the middle (D-455): its
    surface, outcrops of rock on open ground, and the earth under it,
    levels of rock with caves and veins of ore (D-75, D-150). With a
    `scene`, a small world for a test of its own instead: its `map` drawn
    into solid rock from the cavern's corner, on one level unless it says
    `below`, the world no larger than its map if it says `tight` (D-470), and its dwarves as it says (see `scenes`). With a `size`, the
    colony on a map that size, not the tuning's. With a `crowd`, the
    colony with that many dwarves in a cavern wide enough, to measure how
    it scales (D-126)."""
    # A crowd of a thousand or more needs a wider cave: 120 by 90 (D-134);
    # one of five thousand or more, 240 by 180 (D-455).
    width, height = CAMP
    if scene and scene.get("tight"):
        # A scene only as wide and high as its map (D-470).
        width, height = len(scene["map"][0]), len(scene["map"])
    if crowd and crowd >= 5000:
        width, height = (240, 180)
    elif crowd and crowd >= 1000:
        width, height = (120, 90)
    elif not scene and not crowd:
        width, height = size or SIZE
    # The colony's camp is in the middle of its map (D-455); a scene's
    # and a crowd's ground starts at the map's corner.
    wide = not scene and not crowd
    # The colony at play draws its founders of its seed, as it begins (D-647); on
    # its camp's ground alone, for the tests, they are who they always were.
    drawn = wide and not size
    ox, oy = ((width - CAMP[0]) // 2, (height - CAMP[1]) // 2) if wide else (0, 0)

    def camp(spots):
        return [(x + ox, y + oy) for x, y in spots]
    # The surface (D-150): open ground, with outcrops of rock here and
    # there; the ore is below.
    grid = surface(width, height, (ox, oy), wide)
    if scene:
        grid = [["#"] * width for _ in range(height)]
        left, top = (0, 0) if scene.get("tight") else (15, 11)
        for dy, line in enumerate(scene["map"]):
            for dx, tile in enumerate(line):
                grid[top + dy][left + dx] = tile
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
            clearing = 10 <= x - ox <= 28 and 6 <= y - oy <= 22
            beside = any(abs(x - tx) <= 1 and abs(y - ty) <= 1 for tx, ty, *_ in trees)
            if grid[y][x] == "." and not clearing and not beside and _hash(x - ox, y - oy, 31) % 9 == 0:
                trees.append((x, y, _hash(x - ox, y - oy, 32) % 3, _hash(x - ox, y - oy, 33) % 9000, _hash(x - ox, y - oy, 34) % 3 == 0))
    # Two cave goats grazing the open ground, away from the camp and the
    # trees (D-157).
    # On the camp's ground, the first two of them (D-455).
    goats = [(x, y) for y in range(oy + 1, min(oy + CAMP[1], height) - 1) for x in range(ox + 1, min(ox + CAMP[0], width) - 1)
             if grid[y][x] == "." and not (10 <= x - ox <= 28 and 6 <= y - oy <= 22)
             and all(abs(x - tx) > 1 or abs(y - ty) > 1 for tx, ty, *_ in trees)
             and _hash(x - ox, y - oy, 35) % 97 == 0][:2]
    dwarves = camp([(18, 15), (19, 15), (20, 15), (21, 15), (22, 15)])
    needs = [(300, 200, 900), (800, 1100, 200), (100, 600, 1500), (1000, 400, 600), (500, 1300, 1800)]
    # Each dwarf's temper (D-82): diligent, kind, thrifty, lazy, even.
    # Work, care, thrift, sloth, and how talkative (D-409).
    tempers = [(220, 300, 6, 600, 1300), (140, 700, 6, 700, 600), (170, 250, 12, 700, 900), (100, 400, 6, 1000, 400), (150, 400, 6, 700, 1100)]
    pool = camp([(16, 12), (17, 12), (16, 13), (17, 13)])
    beds = camp([(23, 12), (23, 14), (23, 16)])
    mushrooms = camp([(17, 17), (19, 17), (21, 17)])
    market = (20 + ox, 12 + oy)
    # The workshops in a row south of the camp, each three by three about
    # its middle, where its worker stands (D-292): forge, anvil and
    # mason's bench (D-115), and the architect's drafting table (D-125);
    # the hearth, still and jeweller's bench the colony builds where its
    # plan says (D-120, D-121).
    workshops = camp([(12, 19), (15, 19), (18, 19), (21, 19), (24, 19)])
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
    coffer, treasurer, gold, doors, walls = (20 + ox, 12 + oy), 0, 0, [], []
    balances = [0] * len(dwarves)
    if wide:
        # The founders bring no gear (D-516): what they make first they fit
        # themselves out with. Nor is there a coin, a coffer or a bed
        # (D-521): they build what they need, and mint when they have ore.
        coffer, treasurer, beds = None, None, []
        kit = [dict(coins=0, pick=None, skin=None, pastime=None) for _ in kit]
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
    # A female and a male in turn, as the names take turns (D-469); a
    # scene's as it says, else of one sex, so that none courts another
    # (D-528).
    sexes = [1 - i % 2 for i in range(len(dwarves))]
    if scene:
        sexes = [{"male": 0, "female": 1}.get(d.get("sex"), 0) for i, d in enumerate(said)]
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
    # How old each is (D-523): the founders grown and young, to live as
    # long as drawn; a scene's nobody dies of age in.
    def age_of(i):
        year = TUNING["year"]
        years = 20 + _hash(i, 3, 36) % 9
        lives = TUNING["life_least"] + _hash(i, 5, 37) % (TUNING["life_most"] - TUNING["life_least"] + 1)
        dies = (lives - years) * year if wide else 2**31
        return f'"Age": {{"born": Int({-years * year}), "years": Int({years}), "dies": Int({dies})}}'

    # What a dwarf's body holds at most (D-158), less what it needs.
    body = holds_of("dwarf")["body"]
    (_, most_water), (_, most_energy), (_, most_rest) = body["water"], body["energy"], body["rest"]
    # Those the colony can start with: one who plans, two who mine, a mason, and
    # one of any trade.
    for i, (x, y) in enumerate(dwarves if drawn else []):
        role = ROLE[["architect", "miner", "miner", "mason"][i]] if i < 4 else 2**32 - 1
        t, h, r = needs[i]
        entities.append(
            f'(id: "founder-{i}", at: ({x}, {y}), components: {{"Founder": {{"role": Int({role})}}, '
            f'"Water": {{"amount": Int({most_water - t}), "most": Int({most_water})}}, '
            f'"Energy": {{"amount": Int({most_energy - h}), "most": Int({most_energy})}}, '
            f'"Rest": {{"amount": Int({most_rest - r}), "most": Int({most_rest})}}, {TILE}}})'
        )
    for i, ((x, y), (t, h, r)) in enumerate([] if drawn else zip(dwarves, needs)):
        dwarf = f"dwarf-{i}"
        entities.append(
            f'(id: "{dwarf}", at: ({x}, {y}), components: {{"Mind": {{"aid": Signal(None), "tool": {ref(f"pick-{i}") if kit[i]["pick"] else none}}}, "Thought": {{{NO_THOUGHT}}}, '
            f'"Water": {{"amount": Int({most_water - t}), "most": Int({most_water})}}, "Sweat": {{"amount": Int(1), "every": Int({body["sweat"]})}}, '
            f'"Rest": {{"amount": Int({most_rest - r}), "most": Int({most_rest})}}, "Drink": {{"from": Signal(None)}}, "Lie": {{}}, '
            f'"Leisure": {{"amount": Int({LEISURE[i % 5]}), "most": Int(6000)}}, '
            f'"Temper": {{"work": Int({tempers[i][0]}), "care": Int({tempers[i][1]}), "thrift": Int({tempers[i][2]}), '
            f'"sloth": Int({tempers[i][3]}), "talk": Int({tempers[i][4] if len(tempers[i]) > 4 else 1000})}}, {nature_component(natures[i])}"Sex": {{"number": Int({sexes[i]})}}, "Mood": {{}}, "Light": {{"radius": Int({TUNING["lamp_light"]}), "fuel": Int({TUNING["lamp_fuel"]}), "most": Int({TUNING["lamp_fuel"]})}}, {'' if scene else '"Skill": {}, '}'
            f'"Energy": {{"amount": Int({most_energy - h}), "most": Int({most_energy})}}, '
            f'"Exertion": {{}}, "Toil": {{}}, "Crafting": {{}}, "Errand": {{}}, "Intent": {{}}, "Account": {{"balance": Int({balances[i]})}}, "Role": {{"held": Int({held(roles[i])}), "whom": Signal(None)}}, "Shove": {{}}, "Barter": {{}}, {age_of(i)}, "Name": {{"index": Int({i})}}, {looks_of(i)}, "Chatter": {{"company": Int(1000), "most": Int(1000), "last": Signal(None)}}, '
            f'"Walker": {{"x": X(0), "y": Y(0), "period": Int(5)}}, "Destination": {{}}, {POSITION}}})'
        )
        entities += anatomy(dwarf, True, strength=(natures[i] or {}).get("strength", 100))
        # What shows how it feels: its face, and a heart near a friend (D-83).
        entities.append(f'(id: "{dwarf}-face", at: ({x}, {y}), components: {{"Face": {{"look": Int(2)}}, {attached(dwarf, 1)}, {POSITION}}})')
        entities.append(
            f'(id: "{dwarf}-fond", at: ({x}, {y}), components: {{"Fond": {{}}, "Hide": {{"hidden": Bool(true)}}, {attached(dwarf, 1)}, {POSITION}}})'
        )
        # What it knows of its own things to start with (D-78).
        for owned, holder in [(f"pick-{i}", f"{dwarf}-hand-1")] if kit[i]["pick"] else []:
            entities.append(
                f'(id: "{dwarf}-knows-{owned}", at: ({x}, {y}), components: {{"Recall": {{"who": {ref(dwarf)}, '
                f'"what": {ref(owned)}, "by": {ref(holder)}, "x": X(0), "y": Y(0), "how": Int(2), "mine": Bool(true)}}}})'
            )
        # Things weigh, in grams (D-107); the coins are one stack (D-106).
        # Its own things are its, as all see (D-164).
        mine = f', "Owner": {{"by": {ref(dwarf)}}}'
        # The diligent first dwarf has a steel pick, the others plain ones
        # (D-114).
        if not kit[i]["pick"]:
            continue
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
    # The founders set out together (D-522): each thinks well of the others.
    entities += [
        f'(id: "regard-{i}-{j}", components: {{"Regard": {{"who": {ref(f"dwarf-{i}")}, "whom": {ref(f"dwarf-{j}")}, "warmth": Int(150)}}}})'
        for i in range(len(dwarves)) for j in range(len(dwarves)) if wide and not drawn and i != j
    ]
    entities += [f'(id: "pool-{i}", at: ({x}, {y}), components: {{"Pool": {{}}, {offer("pools")}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, '
                 f'"Seep": {{"rate": Int(3)}}, "Basin": {{}}, "Solid": {{}}, {TILE}, {POSITION}}})' for i, (x, y) in enumerate(pool)]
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
            # In its pack, or, with none, round its neck (D-516).
            where = (f"backpack-{treasurer}", 3) if kit[treasurer]["pick"] else (f"dwarf-{treasurer}", 4)
            spot = coffer if kit[treasurer]["pick"] else dwarves[treasurer]
            entities.append(thing("coffer-key", spot, "key", *where, f', "Opens": {{"lock": {ref("coffer")}}}'))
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
    # The grand caverns through them (D-537), and the water that lies in the
    # caves; neither in a scene. The air of each level, over what is open
    # under it.
    airs, shut = {}, {}
    grand = [] if scene else caverns(width, height)
    waters_below = [] if scene else list(lakes(width, height))
    for cavern in grand:
        for k, slice_ in enumerate(cavern["slices"]):
            z = cavern["z"] + k
            carved = [list(row) for row in levels[z]]
            for x, y in slice_:
                carved[y][x] = "."
            levels[z] = ["".join(row) for row in carved]
            airs[z] = cavern["air"][k]
            shut.setdefault(z, set()).update(cavern["air"][k], cavern["stairs"][k:k + 1], cavern["stairs"][max(k - 1, 0):k])
        if cavern["lake"]:
            waters_below.append((cavern["z"] + len(cavern["slices"]) - 1, cavern["lake"]))
    for z, tiles in waters_below:
        shut.setdefault(z, set()).update(tiles)
    # The caves' passages between levels, stairs worn in the rock: from
    # the surface down, and here and there deeper (D-150); and those down the
    # ledges of the caverns.
    taken = set(dwarves + pool + beds + mushrooms + workshops + ([market] if market else []))
    ways = [] if scene else passages(levels, width, height, taken, (ox, oy) if wide else None, shut)
    ways += [(cavern["z"] + k, at) for cavern in grand for k, at in enumerate(cavern["stairs"])]
    for number, (z, (x, y)) in enumerate(ways):
        entities.append(
            f'(id: "passage-{number}", at: ({x}, {y}), components: {{"Stair": {{}}, '
            f'"Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, '
            f'"Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}})'
        )
    for z, tiles in waters_below:
        entities += [
            f'(id: "spring-{z}-{i}", at: ({sx}, {sy}), components: {{"Pool": {{}}, {offer("pools")}, '
            f'"Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Basin": {{}}, "Solid": {{}}, '
            f'"Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, '
            f'"Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}})'
            for i, (sx, sy) in enumerate(tiles)
        ]
    # What the caverns are, for who finds them (D-538).
    entities += [
        f'(id: "cavern-{number}", components: {{"Cavern": {{"number": Int({number}), "x": Int({cavern["at"][0]}), "y": Int({cavern["at"][1]}), '
        f'"z": Int({cavern["z"]}), "rx": Int({cavern["round"][0] + 1}), "ry": Int({cavern["round"][1] + 1}), "high": Int({len(cavern["slices"])})}}}})'
        for number, cavern in enumerate(grand)
    ]
    if scene and scene.get("lair"):
        # A scene's hall as a cavern of one level, not found yet (D-538).
        entities.append(f'(id: "cavern-0", components: {{"Cavern": {{"number": Int(0), "x": Int({width // 2}), "y": Int({height // 2}), '
                        f'"z": Int(0), "rx": Int({width}), "ry": Int({height}), "high": Int(1), "found": Int(0)}}}})')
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
            # A row with no bit set is left out: a field not given is
            # zero (D-455), and most of the earth's rows of air and ore.
            # A scene's are all written, for the tests that edit them.
            if bits or scene:
                words.append(f', "row{row}": Int({bits})')
        return "".join(words)

    nothing = "".join(f', "row{row}": Int(0)' for row in range(16)) if scene else ""
    for z, level in levels.items():
        for cy in range((height + 15) // 16):
            for cx in range((width + 15) // 16):
                at = f'"cx": Int({cx}), "cy": Int({cy}), "z": Int({z})'
                name = f"{cx}-{cy}" if z == 0 else f"{cx}-{cy}-{z}"
                entities.append(f'(id: "chunk-{name}", components: {{"Chunk": {{{at}{chunk_rows(level, cx, cy, "#$", beyond=True)}}}}})')
                ore = chunk_rows(level, cx, cy, "$")
                # A chunk with no ore has no lode.
                if ore != nothing or z <= 1 and scene:
                    entities.append(f'(id: "lode-{name}", components: {{"Lode": {{{at}{ore}}}}})')
                holes = airs.get(z, set())
                hollow_air = "".join(
                    f', "row{row}": Int({bits})' for row in range(16)
                    if (bits := sum(1 << column for column in range(16) if (cx * 16 + column, cy * 16 + row) in holes)))
                entities.append(f'(id: "air-{name}", components: {{"Air": {{{at}{hollow_air or nothing}}}}})')
                # A scene's colony knows its ground, unless it says not
                # (D-293); the colony itself knows none until it looks.
                if scene and scene.get("known", True):
                    everything = ", ".join(f'"row{row}": Int(65535)' for row in range(16))
                    entities.append(f'(id: "known-{name}", components: {{"Known": {{{at}, {everything}}}}})')
                # Below the surface, the caves' natural floor (D-151).
                hollow = chunk_rows(level, cx, cy, ".")
                if z > 0 and not scene and hollow != nothing:
                    entities.append(f'(id: "hollow-{name}", components: {{"Hollow": {{{at}{hollow}}}}})')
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
    marks = {"bed": 1, "site": 2, "well": 4, "door": 5, "wall": 6, "floor": 10, "torch": 12, "hospital": 13, "coffer": 14, "smooth": 15, "cistern": 17, "drain": 18,
             "pipe": 19, "valve": 20, "pump": 21, "plot": 22, "grave": 23}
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
            # Its parts, up to six kinds (D-414, D-583).
            parts = workshop.get("parts", [])
            assert len(parts) <= len(PART_FIELDS), workshop["name"]
            fields = "".join(
                f', "{field}": Int({KIND[kind]}), "{field}_count": Int({count})'
                for field, (kind, count) in zip(PART_FIELDS, parts)
            )
            entities.append(
                f'(id: "blueprint-{workshop["name"]}", components: {{"Blueprint": {{"mark": Int({marks["site"]}), '
                f'"number": Int({number}), "blocks": Int({workshop.get("blocks", 0)}){fields}}}}})'
            )
    # Beds and wells, as `content/builds.ron` says (D-157).
    for build in content("builds"):
        # Of its parts, those a scene with the first catalogue has.
        parts = [] if first else build.get("parts", [])
        fields = "".join(
            f', "{field}": Int({KIND[kind]}), "{field}_count": Int({count})'
            for field, (kind, count) in zip(PART_FIELDS, parts)
        )
        entities.append(
            f'(id: "blueprint-{build["name"]}", components: {{"Blueprint": {{"mark": Int({marks[build["mark"]]}), '
            f'"blocks": Int({build["blocks"]}), "water": Int({build.get("water", 0)}), "seep": Int({build.get("seep", 0)}){fields}}}}})'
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
    if not scene or scene.get("lair"):
        entities += breeds()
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
    # Its top level is the surface, under the open sky; a scene's is a
    # cavern like the rest (D-463).
    sky = 0 if scene else 1
    return world("colony", comment, rows, entities, instances, {"width": width, "height": height, "sky": sky})


def appearance():
    """The colony's appearance with its lists of kinds and workshops
    written from its content (D-127): each kind's tile, then its label,
    and each workshop's tile, so that adding one is done in one place."""
    path = "packages/games/colony/data/appearance.ron"
    with open(path) as file:
        text = file.read()
    # What the caverns are called (D-538).
    called = ", ".join(f'"{name}"' for name in content("caverns", "names"))
    text = re.sub(r'(component: "Cavern", field: "number", values: \[)[^\]]*\]', lambda found: found.group(1) + called + "]", text)
    # What the dwarves think (D-527), each thought's three ways of putting it.
    said = ", ".join(f'"{says}"' for thought in content("thoughts") for says in thought["says"])
    text = re.sub(r'(component: "Musing", by: "who", fields: \[\(field: "when", clock: 15, then: "  "\), \(field: "what", values: \[)[^\]]*\]',
                  lambda found: found.group(1) + said + "]", text)
    # And what lies behind a thought and before it (D-553), after none.
    for field, name in (("past", "pasts"), ("hope", "hopes")):
        said = ", ".join(['""'] + [f'"{says}"' for thought in content(name) for says in thought["says"]])
        text, count = re.subn(rf'(\(field: "{field}", values: \[)[^\]]*\]', lambda found: found.group(1) + said + "]", text)
        assert count == 1, name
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

    # A floor laid of stone is drawn by a rule of its own, by the floors
    # round it and under all else (D-460): that rule is told its kind's
    # number, and the kind is no thing drawn again over it.
    laid = next(number for number, kind in enumerate(kinds) if kind["name"] == "stone-floor")
    text, count = re.subn(r'(on: "paved", autotile: true, only: Some\(\(field: "kind", values: \[)\d+(\]\)\))', rf"\g<1>{laid}\g<2>", text)
    assert count == 1, "the paved floor's rule"
    # And a wall of rock smoothed, likewise, by the walls round it (D-465).
    smoothed = next(number for number, kind in enumerate(kinds) if kind["name"] == "smoothed-wall")
    text, count = re.subn(r'(on: "smooth", autotile: true, joins: \["Wall", "Door"\], only: Some\(\(field: "kind", values: \[)\d+(\]\)\))', rf"\g<1>{smoothed}\g<2>", text)
    assert count == 1, "the smoothed wall's rule"
    # What each stockpile is kept for, by its mark's sort (D-493).
    kept = ", ".join(f'"{name}"' for name in ["anything"] + [sort["name"] for sort in SORTS])
    text, count = re.subn(r'(field: "what", when: \[\("Mark", "kind", \[3\]\)\], values: \[)[^\]]*(\])', rf"\g<1>{kept}\g<2>", text)
    assert count == 1, "what a stockpile is kept for"
    # What furnishes a place, a tile large where the art draws its shape so
    # (D-498).
    with open("packages/games/colony/data/art/placed.txt") as file:
        shapes = set(re.findall(r"^placed-(\S+)", file.read(), flags=re.M))
    def placed(kind):
        shape = (kind.get("look") or [kind["name"]])[0]
        return "fitted-" + kind["name"] if shape in shapes else kind.get("tile", kind["name"])
    furnishing = listed([placed(kind) if first_of(FITTINGS, kind) is not None else "empty" for kind in kinds], " " * 12)
    text, count = re.subn(r'(component: "Fitted", field: "kind", values: \[\n)[^\]]*(\n\s*\])', lambda found: found.group(1) + furnishing + found.group(2), text)
    assert count == 2, "the rules for furniture"
    # What a stockpile is packed in, drawn over what lies in it (D-493).
    for packed in ("bin", "drinks-barrel"):
        at = next(number for number, kind in enumerate(kinds) if kind["name"] == packed)
        text, count = re.subn(rf'(on: "{packed}", only: Some\(\(field: "kind", values: \[)\d+(\]\)\))', rf"\g<1>{at}\g<2>", text)
        assert count == 1, "a rule for what is packed"
    lists = re.split(r'(\(component: "Stack", field: "kind", values: \[\n)(.*?)(\n\s*\](?:, without: \[[^\]]*\])?\))', text, flags=re.S)
    assert len(lists) == 9, "two lists of kinds"
    lists[2] = listed(["empty" if number in (laid, smoothed) else kind.get("tile", kind["name"]) for number, kind in enumerate(kinds)], " " * 12)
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
    # A deal's tie (D-467): the number of the task that is dealing.
    deal = [task["name"] for task in task_list].index("deal")
    text, count = re.subn(r'(when: \("Mind", "task", \[)\d+(\]\), toward: "aid")', rf"\g<1>{deal}\g<2>", text)
    assert count == 1, "the deal's tie"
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
    # Made first, so a mistake in the map leaves the old file whole.
    text = colony()
    with open("packages/games/colony/data/world.ron", "w") as file:
        file.write(text)
    # The colony on its camp's ground alone, 40 by 30 (D-455): for the
    # tests that play it long, or anew each tick.
    with open("packages/games/colony/data/scenes/camp.ron", "w") as file:
        file.write(colony(size=CAMP))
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