#!/usr/bin/env python3
"""Draws the tilesets: PNG atlases 16 tiles wide of 16x16 tiles, each
with a RON index giving every tile's name and average color (D-40).
The renderer's test tiles and the engine fixture's lamps are drawn here.
A game with art kept as data, the colony, is drawn from it alone: every
tile its appearance's rules name, compiled from its sheets by
scripts/art/sprites.py, 32 tiles of 32 pixels across, tiles drawn alike
stored once (D-241 to D-243).

Run from the repository root: python3 scripts/tileset.py
With --check it writes nothing, and fails if a tileset written is not
what it draws (D-241).
"""
import itertools
import math
import os
import re
import struct
import sys
import zlib

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "art"))
import models  # noqa: E402
import sprites  # noqa: E402

SIZE = 16
COLUMNS = 16


def blank():
    return [[(0, 0, 0, 0) for _ in range(SIZE)] for _ in range(SIZE)]


def gate(body, edge):
    tile = blank()
    for y in range(SIZE):
        for x in range(SIZE):
            cx, cy = x + 0.5, y + 0.5
            in_box = 2 <= cx <= 9 and 3 <= cy <= 13
            in_arc = (cx - 9) ** 2 + (cy - 8) ** 2 <= 25
            in_bubble = (cx - 14.5) ** 2 + (cy - 8) ** 2 <= 2.3
            inner = (3 <= cx <= 9 and 4 <= cy <= 12) or (cx - 9) ** 2 + (cy - 8) ** 2 <= 16
            if in_bubble:
                tile[y][x] = edge
            elif in_box or in_arc:
                tile[y][x] = body if inner else edge
    return tile


def segment(color):
    tile = blank()
    for y in range(1, 15):
        for x in range(1, 15):
            corner = (x in (1, 14)) and (y in (1, 14))
            if not corner:
                tile[y][x] = color
    return tile


def wire(color):
    tile = blank()
    for i in range(SIZE):
        for j in (7, 8):
            tile[j][i] = color
            tile[i][j] = color
    return tile


GATES = [
    ("empty", blank()),
    ("nand-off", gate((40, 52, 70, 255), (110, 130, 160, 255))),
    ("nand-on", gate((60, 200, 110, 255), (170, 255, 200, 255))),
    ("segment-off", segment((55, 22, 22, 255))),
    ("segment-on", segment((255, 90, 40, 255))),
    ("wire-off", wire((70, 78, 92, 255))),
    ("wire-on", wire((90, 220, 255, 255))),
]




def disc(color, radius, center=(8, 8)):
    tile = blank()
    for y in range(SIZE):
        for x in range(SIZE):
            if (x + 0.5 - center[0]) ** 2 + (y + 0.5 - center[1]) ** 2 <= radius ** 2:
                tile[y][x] = color
    return tile


def block(fill, edge, inset=0):
    tile = blank()
    for y in range(inset, SIZE - inset):
        for x in range(inset, SIZE - inset):
            border = x in (inset, SIZE - 1 - inset) or y in (inset, SIZE - 1 - inset)
            tile[y][x] = edge if border else fill
    return tile


def head():
    tile = block((90, 230, 110, 255), (40, 150, 60, 255), 1)
    for x, y in [(5, 5), (10, 5)]:
        for dx in (0, 1):
            for dy in (0, 1):
                tile[y + dy][x + dx] = (20, 30, 20, 255)
    return tile


def food():
    tile = disc((230, 60, 60, 255), 6, (8, 9))
    for y in range(1, 4):
        tile[y][8] = (80, 160, 60, 255)
        tile[y][9] = (80, 160, 60, 255)
    return tile


TILES = [
    ("empty", blank()),
    ("wall", block((90, 96, 110, 255), (130, 136, 150, 255))),
    ("paddle", block((200, 240, 255, 255), (120, 200, 230, 255))),
    ("ball", disc((250, 250, 250, 255), 5)),
    ("brick", block((240, 140, 60, 255), (170, 80, 30, 255))),
    ("point", disc((250, 220, 70, 255), 4)),
    ("snake-head", head()),
    ("snake-body", block((60, 190, 80, 255), (40, 150, 60, 255), 1)),
    ("food", food()),
]

# A 5 by 7 pixel font, drawn twice as large.
FONT = {
    "0": ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "2": ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
    "3": ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
    "4": ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
    "5": ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
    "6": ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
    "7": ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
    "8": ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
    "9": ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
    ".": ["00000", "00000", "00000", "00000", "00000", "01100", "01100"],
    "K": ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "B": ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "Q": ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
}


def glyph(char, color, background=None):
    tile = blank() if background is None else [[background] * SIZE for _ in range(SIZE)]
    for row, bits in enumerate(FONT[char]):
        for column, bit in enumerate(bits):
            if bit == "1":
                for dy in (0, 1):
                    for dx in (0, 1):
                        tile[1 + row * 2 + dy][3 + column * 2 + dx] = color
    return tile


def framed(tile, color):
    for i in range(SIZE):
        for j in (0, 1, SIZE - 2, SIZE - 1):
            tile[j][i] = color
            tile[i][j] = color
    return tile


def sudoku():
    paper, cursor, solved = (232, 228, 216, 255), (250, 214, 110, 255), (156, 222, 164, 255)
    ink = {"given": (28, 30, 40, 255), "entered": (40, 92, 200, 255), "conflict": (210, 40, 40, 255)}
    styles = [
        ("given", paper, ink["given"]),
        ("entered", paper, ink["entered"]),
        ("conflict", paper, ink["conflict"]),
        ("cursor-given", cursor, ink["given"]),
        ("cursor-entered", cursor, ink["entered"]),
        ("cursor-conflict", cursor, ink["conflict"]),
        ("solved", solved, (20, 70, 36, 255)),
    ]
    tiles = []
    for name, background, color in styles:
        for digit in range(10):
            if digit == 0:
                tile = block(background, (200, 194, 180, 255)) if background == paper else [[background] * SIZE for _ in range(SIZE)]
            else:
                tile = glyph(str(digit), color, background)
            tiles.append((f"sudoku-{name}-{digit}", tile))
    return tiles


def castle():
    tile = block((150, 150, 160, 255), (100, 100, 112, 255))
    for x in range(0, SIZE, 4):
        for y in range(0, 3):
            for dx in (0, 1):
                tile[y][x + dx] = (0, 0, 0, 0)
    for y in range(9, 15):
        for x in range(6, 10):
            tile[y][x] = (70, 45, 30, 255)
    return tile


def tower():
    tile = disc((120, 110, 100, 255), 6)
    inner = disc((170, 160, 140, 255), 3)
    for y in range(SIZE):
        for x in range(SIZE):
            if inner[y][x][3]:
                tile[y][x] = inner[y][x]
    return tile


def creature(body, eyes=(250, 250, 250, 255), radius=5):
    tile = disc(body, radius, (8, 9))
    for x in (6, 10):
        tile[7][x] = eyes
    return tile


def heart():
    tile = blank()
    for y in range(SIZE):
        for x in range(SIZE):
            cx, cy = x + 0.5, y + 0.5
            if (cx - 5.5) ** 2 + (cy - 6) ** 2 <= 9 or (cx - 10.5) ** 2 + (cy - 6) ** 2 <= 9 or (cy >= 6 and abs(cx - 8) <= 13 - cy):
                tile[y][x] = (230, 50, 70, 255)
    return tile


def flag():
    tile = blank()
    for y in range(2, 15):
        tile[y][4] = (200, 200, 200, 255)
    for y in range(2, 8):
        for x in range(5, 13):
            tile[y][x] = (60, 120, 230, 255)
    return tile


def coin():
    tile = disc((240, 200, 60, 255), 6)
    for y in range(5, 11):
        tile[y][8] = (180, 140, 30, 255)
    return tile


DEFENSE = [
    ("castle", castle()),
    ("tower", tower()),
    ("cursor", framed(blank(), (250, 230, 90, 255))),
    ("cursor-poor", framed(blank(), (230, 70, 60, 255))),
    ("goblin", creature((90, 180, 70, 255), radius=4)),
    ("orc", creature((170, 60, 50, 255))),
    ("bolt", disc((255, 240, 140, 255), 2)),
    ("heart", heart()),
    ("coin", coin()),
    ("flag", flag()),
]


ROCK, STONE, BRICK, MORTAR = (36, 32, 40, 255), (120, 112, 100, 255), (150, 84, 60, 255), (90, 60, 50, 255)


def rock():
    tile = [[ROCK] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            if (x * 7 + y * 13) % 17 == 0:
                tile[y][x] = (52, 46, 58, 255)
    return tile


def floor():
    tile = [[STONE] * SIZE for _ in range(SIZE)]
    for i in range(SIZE):
        tile[i][0] = tile[0][i] = (100, 94, 84, 255)
        tile[i][8] = tile[8][i] = (100, 94, 84, 255)
    return tile


def bricks():
    tile = [[BRICK] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            offset = 4 if (y // 4) % 2 else 0
            if y % 4 == 3 or (x + offset) % 8 == 7:
                tile[y][x] = MORTAR
    return tile


def door(side):
    tile = bricks()
    for y in range(SIZE):
        for x in range(SIZE):
            across = x if side in "ns" else y
            if 5 <= across <= 10:
                tile[y][x] = (120, 80, 40, 255) if across in (5, 10) else (160, 110, 60, 255)
    return tile


def corridor(sides):
    tile = rock()
    for y in range(SIZE):
        for x in range(SIZE):
            middle = 5 <= x <= 10 and 5 <= y <= 10
            if middle or ("n" in sides and 5 <= x <= 10 and y < 5) or ("s" in sides and 5 <= x <= 10 and y > 10) \
                    or ("w" in sides and 5 <= y <= 10 and x < 5) or ("e" in sides and 5 <= y <= 10 and x > 10):
                tile[y][x] = STONE
    return tile


def unknown(level):
    shade = 18 + level * 14
    tile = [[(shade, shade, shade + 8, 255)] * SIZE for _ in range(SIZE)]
    for y in range(0, SIZE, 4):
        for x in range(0, SIZE, 4):
            tile[y + 1][x + 1] = (shade + 24, shade + 24, shade + 34, 255)
    return tile


# The dungeon's tiles in the order of the WFC system's tile list.
DUNGEON = [
    ("rock", rock()),
    ("floor", floor()),
    ("wall-n", bricks()), ("wall-s", bricks()), ("wall-e", bricks()), ("wall-w", bricks()),
    ("corner-nw", bricks()), ("corner-ne", bricks()), ("corner-sw", bricks()), ("corner-se", bricks()),
    ("door-n", door("n")), ("door-s", door("s")), ("door-e", door("e")), ("door-w", door("w")),
    ("corridor-ew", corridor("ew")), ("corridor-ns", corridor("ns")),
    ("corridor-ne", corridor("ne")), ("corridor-nw", corridor("nw")),
    ("corridor-se", corridor("se")), ("corridor-sw", corridor("sw")),
    ("corridor-new", corridor("new")), ("corridor-sew", corridor("sew")),
    ("corridor-nse", corridor("nse")), ("corridor-nsw", corridor("nsw")),
    ("corridor-nsew", corridor("nsew")),
] + [(f"unknown-{level}", unknown(level)) for level in range(4)]


def tier(index, dim):
    colors = [(200, 200, 210), (230, 170, 90), (150, 110, 70), (120, 170, 220), (240, 210, 60), (200, 90, 220)]
    r, g, b = colors[index]
    if dim:
        r, g, b = r // 3, g // 3, b // 3
    tile = block((r, g, b, 255), (r // 2 + 20, g // 2 + 20, b // 2 + 20, 255), 1)
    marks = [[(7, 4)], [(5, 5), (10, 5)], [(4, 10), (11, 10), (7, 5)], [(7, 3), (7, 7), (7, 11)],
             [(4, 4), (11, 4), (4, 11), (11, 11)], [(7, 7), (4, 4), (11, 4), (4, 11), (11, 11)]][index]
    for x, y in marks:
        for dx in (0, 1):
            for dy in (0, 1):
                tile[y + dy][x + dx] = (20, 20, 24, 255)
    return tile


IDLE = [(f"tier-{i}", tier(i, False)) for i in range(6)] + [(f"tier-{i}-dim", tier(i, True)) for i in range(6)]

FONT_TILES = [(f"font-{'dot' if c == '.' else c}", glyph(c, (240, 240, 230, 255))) for c in FONT]


def stone():
    tile = [[(96, 84, 72, 255)] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            if (x * 5 + y * 3) % 11 == 0:
                tile[y][x] = (120, 106, 92, 255)
            elif (x * 3 + y * 7) % 13 == 0:
                tile[y][x] = (72, 62, 54, 255)
    return tile


# The ants' stone; the colony draws its own from its art (D-242).
ROCKS = [("stone", stone())]

def sprite(rows, palette):
    assert len(rows) == SIZE and all(len(row) == SIZE for row in rows), rows
    return [[palette.get(c, (0, 0, 0, 0)) for c in row] for row in rows]


def mirrored(tile):
    return [list(reversed(row)) for row in tile]


HERO_COLORS = {"o": (232, 132, 44, 255), "w": (250, 240, 225, 255), "k": (44, 30, 26, 255),
               "t": (40, 172, 168, 255), "b": (112, 72, 42, 255)}
HERO_HEAD = [
    "................",
    "...kk.....kk....",
    "..kook...kook...",
    "..koookkkoook...",
    "..kooooooooook..",
    "..kooooooowkok..",
    "..koowwwwwwwwkk.",
    "...kowwwwwwwkk..",
    "....kkkkkkkkk...",
    "...ktttttttttk..",
    "..koktwwwwwkok..",
    "..koowwwwwwook..",
    "...kowwwwwwok...",
]
HERO_LEGS = {
    "stand": ["....kookkook....", "....kbbkkbbk....", "....kkk..kkk...."],
    "run": ["...kook..kook...", "..kbbk....kbbk..", "..kkk......kkk.."],
    "jump": ["....kookkook....", "...kbbkkkkbbk...", "................"],
}


def hero(legs, cheer=False):
    rows = HERO_HEAD + HERO_LEGS[legs]
    if cheer:
        rows = [row[:1] + "ko" + row[3:13] + "ok" + row[15:] if 6 <= y <= 9 else row for y, row in enumerate(rows)]
    return sprite(rows, HERO_COLORS)


def beetle(frame):
    tile = blank()
    shell, shine, dark = (130, 70, 170, 255), (190, 140, 230, 255), (50, 26, 66, 255)
    for y in range(SIZE):
        for x in range(SIZE):
            dx, dy = (x + 0.5 - 8) / 7, (y + 0.5 - 12) / 7.5
            if y < 12 and dx * dx + dy * dy <= 1:
                tile[y][x] = dark if dx * dx + dy * dy > 0.78 else shell
    for x, y in [(5, 7), (6, 6), (7, 6)]:
        tile[y][x] = shine
    for x in (9, 12):
        tile[9][x] = (250, 250, 250, 255)
        tile[10][x] = (20, 20, 20, 255)
    feet = [(3, 4), (11, 12)] if frame == 0 else [(4, 5), (10, 11)]
    for pair in feet:
        for x in pair:
            tile[12][x] = tile[13][x] = dark
    return tile


def flat_beetle():
    tile = blank()
    for y in range(11, 14):
        for x in range(2, 14):
            tile[y][x] = (130, 70, 170, 255) if y == 12 else (50, 26, 66, 255)
    return tile


def soil(grass):
    tile = [[(140, 92, 52, 255)] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            if (x * 7 + y * 5) % 13 == 0:
                tile[y][x] = (110, 70, 40, 255)
    if grass:
        for x in range(SIZE):
            for y in range(4 + (x * 3) % 2):
                tile[y][x] = (90, 190, 70, 255) if y < 3 else (60, 150, 50, 255)
    return tile


def masonry():
    tile = [[(196, 110, 70, 255)] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            offset = 4 if (y // 4) % 2 else 0
            if y % 4 == 3 or (x + offset) % 8 == 7:
                tile[y][x] = (110, 56, 36, 255)
    return tile


def crate(spent):
    wood, edge = ((150, 120, 90, 255), (90, 70, 50, 255)) if spent else ((226, 170, 60, 255), (140, 90, 30, 255))
    tile = block(wood, edge)
    for i in range(2, 14):
        tile[i][i] = tile[i][15 - i] = edge
    if not spent:
        for x, y in [(7, 6), (8, 6), (6, 7), (7, 7), (8, 7), (9, 7), (7, 8), (8, 8), (7, 9), (8, 9)]:
            tile[y][x] = (255, 244, 170, 255)
    return tile


def slab():
    tile = block((150, 150, 160, 255), (96, 96, 110, 255))
    for i in range(2, 6):
        tile[i][2] = tile[2][i] = (200, 200, 210, 255)
    return tile


def pole():
    tile = blank()
    for y in range(SIZE):
        for x in (7, 8):
            tile[y][x] = (230, 230, 230, 255) if x == 7 else (170, 170, 170, 255)
    return tile


def pennant():
    tile = pole()
    for y in range(2, 10):
        for x in range(9, 9 + 6 - abs(y - 6) * 3 // 2):
            tile[y][x] = (60, 200, 110, 255)
    for x in (6, 7, 8, 9):
        tile[0][x] = tile[1][x] = (250, 210, 60, 255)
    return tile


def cloud():
    tile = blank()
    for cx, cy, r in [(5, 10, 4), (10, 9, 5), (14, 11, 3)]:
        for y in range(SIZE):
            for x in range(SIZE):
                if (x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2 <= r * r and y <= 13:
                    tile[y][x] = (250, 252, 255, 255)
    return tile


def bush():
    tile = blank()
    for cx, cy, r in [(4, 12, 4), (9, 10, 5), (13, 12, 3)]:
        for y in range(SIZE):
            for x in range(SIZE):
                if (x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2 <= r * r:
                    tile[y][x] = (50, 150, 60, 255) if (x + y) % 5 else (90, 190, 80, 255)
    return tile


PLATFORMER = [
    ("hero-right", hero("stand")),
    ("hero-left", mirrored(hero("stand"))),
    ("hero-run-right", hero("run")),
    ("hero-run-left", mirrored(hero("run"))),
    ("hero-jump-right", hero("jump")),
    ("hero-jump-left", mirrored(hero("jump"))),
    ("hero-hurt", list(reversed(hero("stand")))),
    ("hero-cheer", hero("stand", cheer=True)),
    ("beetle-0", beetle(0)),
    ("beetle-1", beetle(1)),
    ("beetle-flat", flat_beetle()),
    ("grass", soil(True)),
    ("soil", soil(False)),
    ("masonry", masonry()),
    ("crate", crate(False)),
    ("crate-spent", crate(True)),
    ("slab", slab()),
    ("pole", pole()),
    ("pennant", pennant()),
    ("cloud", cloud()),
    ("bush", bush()),
]


def car(color, heading):
    tile = blank()
    angle = math.radians(heading * 45)
    ux, uy = math.cos(angle), math.sin(angle)
    for y in range(SIZE):
        for x in range(SIZE):
            px, py = x + 0.5 - 8, y + 0.5 - 8
            u, v = px * ux + py * uy, -px * uy + py * ux
            if abs(v) <= 4.6 and 2 <= abs(u) <= 5:
                tile[y][x] = (24, 24, 28, 255)
            if abs(v) <= 3.3 and abs(u) <= 6.5:
                tile[y][x] = color
                if 0.5 <= u <= 3:
                    tile[y][x] = (40, 60, 90, 255)
                elif abs(v) <= 0.9 and u < 0.5:
                    tile[y][x] = (250, 250, 250, 255)
    return tile


CARS = [(220, 50, 50, 255), (50, 110, 230, 255), (240, 200, 40, 255), (150, 80, 200, 255)]


def finish():
    return [[(245, 245, 245, 255) if (x // 4 + y // 4) % 2 else (24, 24, 24, 255) for x in range(SIZE)] for y in range(SIZE)]


def turf():
    tile = [[(70, 140, 60, 255)] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            if (x * 5 + y * 9) % 17 == 0:
                tile[y][x] = (86, 160, 72, 255)
    return tile


def on_turf(tile):
    ground = turf()
    return [[p if p[3] else ground[y][x] for x, p in enumerate(row)] for y, row in enumerate(tile)]


def barrier():
    tile = blank()
    for cx, cy in [(4, 4), (12, 4), (4, 12), (12, 12)]:
        ring = disc((30, 30, 34, 255), 4, (cx, cy))
        hole = disc((200, 40, 40, 255) if (cx + cy) % 16 else (240, 240, 240, 255), 2, (cx, cy))
        for y in range(SIZE):
            for x in range(SIZE):
                if hole[y][x][3]:
                    tile[y][x] = hole[y][x]
                elif ring[y][x][3]:
                    tile[y][x] = ring[y][x]
    return tile


def lamp(color):
    tile = block((30, 30, 34, 255), (60, 60, 66, 255))
    light = disc(color, 5)
    for y in range(SIZE):
        for x in range(SIZE):
            if light[y][x][3]:
                tile[y][x] = light[y][x]
    return tile


def tree():
    tile = disc((40, 110, 50, 255), 7)
    inner = disc((70, 150, 70, 255), 4, (7, 7))
    for y in range(SIZE):
        for x in range(SIZE):
            if inner[y][x][3]:
                tile[y][x] = inner[y][x]
    return tile


def clock():
    tile = disc((240, 240, 230, 255), 7)
    edge = disc((40, 40, 48, 255), 7)
    face = disc((240, 240, 230, 255), 6)
    for y in range(SIZE):
        for x in range(SIZE):
            tile[y][x] = face[y][x] if face[y][x][3] else edge[y][x]
    for y in range(4, 9):
        tile[y][8] = (40, 40, 48, 255)
    for x in range(8, 12):
        tile[8][x] = (40, 40, 48, 255)
    return tile


def trophy():
    tile = blank()
    gold = (240, 196, 50, 255)
    for y in range(2, 9):
        for x in range(4 + (y - 2) // 3, 12 - (y - 2) // 3):
            tile[y][x] = gold
    for y in range(3, 6):
        tile[y][2] = tile[y][13] = gold
    for y in range(9, 12):
        tile[y][7] = tile[y][8] = gold
    for x in range(4, 12):
        tile[12][x] = tile[13][x] = (150, 100, 40, 255)
    return tile


RACE = [(f"car-{i}-{h}", car(color, h)) for i, color in enumerate(CARS) for h in range(8)] + [
    ("turf", turf()),
    ("finish", finish()),
    ("barrier", on_turf(barrier())),
    ("lamp-off", lamp((50, 50, 56, 255))),
    ("lamp-red", lamp((240, 40, 40, 255))),
    ("lamp-green", lamp((60, 230, 90, 255))),
    ("tree", on_turf(tree())),
    ("clock", clock()),
    ("trophy", trophy()),
]


GEM_COLORS = [(230, 50, 60), (245, 140, 40), (245, 220, 60), (60, 200, 90), (60, 140, 240), (170, 80, 220)]


def gem_shape(kind, x, y):
    cx, cy = x + 0.5 - 8, y + 0.5 - 8
    if kind == 0:
        return cx * cx + cy * cy <= 36
    if kind == 1:
        return abs(cx) <= 5 and abs(cy) <= 5
    if kind == 2:
        return -5.5 <= cy <= 5.5 and abs(cx) <= (cy + 5.5) * 0.6
    if kind == 3:
        return abs(cx) + abs(cy) <= 7
    if kind == 4:
        return abs(cx) <= 6 and abs(cy) <= 7.5 - abs(cx) * 0.6
    return (cx / 4.5) ** 2 + (cy / 6.5) ** 2 <= 1


def gem(kind, look):
    r, g, b = GEM_COLORS[kind]
    tile = blank()
    for y in range(SIZE):
        for x in range(SIZE):
            if gem_shape(kind, x, y):
                inside = all(gem_shape(kind, x + dx, y + dy) for dx, dy in [(1, 0), (-1, 0), (0, 1), (0, -1)])
                color = (r, g, b) if inside else (r * 3 // 5, g * 3 // 5, b * 3 // 5)
                if look == "clear":
                    color = tuple(c + (255 - c) * 2 // 3 for c in color)
                tile[y][x] = (*color, 255)
    shine = (255, 255, 255, 255)
    tile[5][6] = tile[6][6] = tile[5][7] = shine
    if look == "star":
        for i in range(3, 13):
            tile[8][i] = tile[i][8] = shine
        for i in range(SIZE):
            for j in (0, SIZE - 1):
                if i % 3 != 1:
                    tile[j][i] = tile[i][j] = (255, 240, 160, 255)
    if look == "clear":
        for x, y in [(2, 3), (13, 2), (3, 13), (12, 12), (8, 1), (1, 8)]:
            tile[y][x] = shine
    return tile


def cursor(tile, held):
    color = (250, 210, 60, 255) if held else (240, 240, 250, 255)
    tile = framed([row[:] for row in tile], color)
    if held:
        for i in range(2, SIZE - 2):
            for j in (2, SIZE - 3):
                if i % 4 < 2:
                    tile[j][i] = tile[i][j] = color
    return tile


def star():
    tile = blank()
    points = [(8 + 7 * math.sin(i * math.pi / 5) * (1 if i % 2 == 0 else 0.45),
               8 - 7 * math.cos(i * math.pi / 5) * (1 if i % 2 == 0 else 0.45)) for i in range(10)]
    for y in range(SIZE):
        for x in range(SIZE):
            px, py, inside = x + 0.5, y + 0.5, False
            for i in range(10):
                (x1, y1), (x2, y2) = points[i], points[(i + 1) % 10]
                if (y1 > py) != (y2 > py) and px < (x2 - x1) * (py - y1) / (y2 - y1) + x1:
                    inside = not inside
            if inside:
                tile[y][x] = (250, 210, 60, 255)
    return tile


def swap():
    tile = blank()
    ink = (230, 230, 240, 255)
    for x in range(3, 13):
        tile[5][x] = tile[10][x] = ink
    for i in range(3):
        tile[5 - i][12 - i] = tile[5 + i][12 - i] = ink
        tile[10 - i][3 + i] = tile[10 + i][3 + i] = ink
    return tile


# In the order of a gem's look: kind, then star or cleared. The cursor
# frames are drawn on a layer above the gems (D-66).
GEMS = [(f"gem-{kind}{'' if look == 'plain' else '-' + look}", gem(kind, look))
        for look in ("plain", "star", "clear") for kind in range(6)] + [
    ("pick", cursor(blank(), False)),
    ("pick-held", cursor(blank(), True)),
    ("star", star()),
    ("swap", swap()),
]


def ant(carrying):
    tile = blank()
    body = (40, 24, 16, 255)
    for cx, cy, r in [(5, 8, 1.6), (8, 8, 1.4), (11, 8, 2.2)]:
        part = disc(body, r, (cx, cy))
        for y in range(SIZE):
            for x in range(SIZE):
                if part[y][x][3]:
                    tile[y][x] = part[y][x]
    for x in (6, 8, 10):
        tile[6][x - 1] = tile[10][x - 1] = tile[5][x] = tile[11][x] = body
    if carrying:
        for x, y in [(2, 7), (3, 7), (2, 8), (3, 8)]:
            tile[y][x] = (250, 250, 245, 255)
    return tile


def nest():
    tile = disc((92, 64, 40, 255), 7)
    hole = disc((30, 20, 12, 255), 2)
    for y in range(SIZE):
        for x in range(SIZE):
            if hole[y][x][3]:
                tile[y][x] = hole[y][x]
    return tile


def sugar():
    tile = blank()
    for ox, oy in [(3, 8), (8, 5), (9, 10)]:
        for y in range(oy, oy + 4):
            for x in range(ox, ox + 4):
                tile[y][x] = (250, 250, 245, 255) if (x + y) % 3 else (210, 214, 225, 255)
    return tile


def scent(color, strength):
    alpha = 40 + strength * 35
    return [[(*color, alpha) if (x + y) % 2 == 0 else (*color, alpha // 2) for x in range(SIZE)] for y in range(SIZE)]


ANTS = [("ant", ant(False)), ("ant-sugar", ant(True)), ("nest", nest()), ("sugar", sugar())] + [
    (f"home-{level}", scent((80, 140, 230), level)) for level in range(1, 5)
] + [(f"food-{level}", scent((240, 190, 60), level)) for level in range(1, 5)]

TILES += FONT_TILES + sudoku() + DEFENSE + DUNGEON + IDLE + ROCKS + PLATFORMER + RACE + GEMS + ANTS
_named = [name for name, _ in TILES]
assert len(_named) == len(set(_named)), sorted({n for n in _named if _named.count(n) > 1})

# Named lists of tiles an appearance rule can pick from by value (D-67).
GROUPS = {
    "readout": ["empty"] + [name for name, _ in FONT_TILES],
    "gems": [name for name, _ in GEMS if name.startswith("gem-")],
    "cars": [name for name, _ in RACE if name.startswith("car-")],
}

GAMES = ["colony"]


# Where a game's art is kept as data, its sheets (D-241, D-244). A game
# with art has every tile drawn from it, at 32 pixels (D-147).
ART = "packages/games/{game}/data/art"
ART_SIZE = 32
# Tiles across the atlas of a game with art: 32 of 32 pixels, an atlas
# 1,024 wide, so that its height stays under the 2,048 pixels WebGL 2
# promises a texture can be (D-243).
ART_COLUMNS = 32
# The keys of the appearance's tile rules whose value is a tile's name,
# and its lists of them (D-243).
TILE_KEYS = re.compile(r'\b(?:on|off|tile|draws|north|east|west|south|below):\s*"([^"]*)"')
TILE_LISTS = re.compile(r'\bvalues:\s*\[([^\]]*)\]')


def frozen(pixel):
    """A pixel of water as ice."""
    red, green, blue, solid = pixel
    light = (red + green + blue) / 3
    return tuple(min(255, round(base + light * 0.35)) for base in (150, 176, 196)) + (solid,)


def art_tileset(folder, text, groups):
    """The tiles of a game with art in `folder` (D-241, D-243), every one
    drawn from its sheets, for its appearance's `text`: "empty", every tile its appearance's tile rules name, by
    `on`, `off`, a terrain's `tile`, a tile drawn `over` another or a
    `facing`, or among the `values` of a rule (as the things' rule lists
    every thing by its kind, and the workshops' every workshop), each with
    the tiles of its cells if it spans several (`forge.0` to `forge.8`),
    and the members of its groups; then every tile of its families drawn by their
    neighbours; and a bubble with a thing in it, `bubble-{thing}`, for any
    such name, composed (D-373); and a coin with a price, `sign-coin-{n}`, or a
    question mark, `sign-coin-q` (D-375). Names the inspector's labels quote are not tiles. A tile
    named that the art does not draw is an error, as one way to draw a
    tile is all there is."""
    drawn, families = sprites.atlas_tiles(folder)
    # A pool frozen over (D-662) is its water, paler, with snow up to its edge.
    if "water" in drawn:
        drawn["ice"] = [[frozen(pixel) for pixel in row] for row in drawn["water"]]
    rules = text[text.index("tiles: ["):text.index("inspect:")] if "inspect:" in text else text
    named = TILE_KEYS.findall(rules)
    for values in TILE_LISTS.findall(rules[:rules.index("terrain: [")] if "terrain: [" in rules else rules):
        named += re.findall(r'"([^"]*)"', values)
    named += [member for members in groups.values() for member in members]
    # A rule's looks (D-419): each tile it names with each suffix its
    # variety lists, where the art draws it.
    for listed in re.findall(r'\bsuffixes:\s*\[([^\]]*)\]', rules):
        suffixes = [suffix for suffix in re.findall(r'"([^"]*)"', listed) if suffix]
        named += [name + suffix for name in list(named) for suffix in suffixes if name + suffix in drawn]
    # A rule's tiles turned towards what is beside them (D-505), where the
    # art draws them so.
    if "toward:" in rules:
        named += [f"{name}-{side}" for name in list(named) for side in "nesw" if f"{name}-{side}" in drawn and name.startswith("fitted-")]
    starts = {re.sub(r"-\d+-\d+$", "", name) for name in families}
    tiles, known = [("empty", [[(0, 0, 0, 0)] * ART_SIZE for _ in range(ART_SIZE)])], {"empty"}
    for name in named:
        if name in known or (name in starts and name not in drawn):
            continue
        # A bubble with a thing in it, for every thing the appearance
        # names one of (D-373).
        if name.startswith("bubble-") and name not in drawn and name[len("bubble-"):] in drawn:
            drawn[name] = sprites.bubbled(drawn["bubble-frame"], drawn[name[len("bubble-"):]])
        # A coin with a price beside it, or a question mark (D-375).
        if name.startswith("sign-coin-") and name not in drawn:
            drawn[name] = sprites.priced(drawn["sign-offer"], name[len("sign-coin-"):])
        # A picture of several cells is a tile of each, `forge.0` to
        # `forge.8` (sprites.pieces), drawn with its name.
        parts = list(itertools.takewhile(lambda part: part in drawn, (f"{name}.{k}" for k in itertools.count())))
        if name not in drawn and not parts:
            raise sprites.ArtError(f"the appearance names {name!r}, which no sprite in {folder} draws")
        tiles += [(each, drawn[each]) for each in ([name] if name in drawn else []) + parts]
        known.add(name)
        known.update(parts)
    return tiles + list(families.items())


def game_tileset(game):
    """The tiles and groups a game's appearance names, "empty" first, its
    tile size, its atlas's columns and whether tiles drawn alike share a
    cell (D-243): for a game with art, all drawn from
    it (`art_tileset`); for the others, those of TILES it names, directly
    or by group (D-68)."""
    with open(f"packages/games/{game}/data/appearance.ron") as file:
        text = file.read()
    named = set(re.findall(r'"([^"]*)"', text))
    groups = {group: members for group, members in GROUPS.items() if group in named}
    out = f"packages/games/{game}/data/tilesets"
    if os.path.isdir(ART.format(game=game)):
        return out, art_tileset(ART.format(game=game), text, groups), groups, ART_SIZE, ART_COLUMNS, True
    named |= {member for members in groups.values() for member in members}
    tiles = [(name, tile) for name, tile in TILES if name == "empty" or name in named]
    return out, tiles, groups, SIZE, COLUMNS, False


LAMPS = [
    ("empty", blank()),
    ("lamp-off", gate((40, 52, 70, 255), (110, 130, 160, 255))),
    ("lamp-on", gate((60, 200, 110, 255), (170, 255, 200, 255))),
    ("wire-off", wire((70, 78, 92, 255))),
    ("wire-on", wire((90, 220, 255, 255))),
]

TILESETS = {
    # The renderer's own test tiles, and the engine fixture's lamps.
    "tiles": ("packages/adapters/render-wgpu/tests/data", GATES, {}, SIZE, COLUMNS, False),
    "lamps": ("packages/fixture/data/tilesets", LAMPS, {}, SIZE, COLUMNS, False),
}
TILESETS.update({game: game_tileset(game) for game in GAMES})


def average(tile):
    pixels = [p for row in tile for p in row]
    return tuple(round(sum(p[i] for p in pixels) / len(pixels)) for i in range(4))


def png(width, height, rows):
    raw = b"".join(b"\x00" + bytes(c for p in row for c in p) for row in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def shared(tiles):
    """`tiles` with those drawn alike stored once (D-243): each tile whose
    pixels an earlier one has moves to the end, with the index of that
    one's cell in the atlas; the rest keep their order, each in a cell of
    its own. As (name, tile, cell or None)."""
    first, own, alias = {}, [], []
    for name, tile in tiles:
        pixels = tuple(p for row in tile for p in row)
        if pixels in first:
            alias.append((name, tile, first[pixels]))
        else:
            first[pixels] = len(own)
            own.append((name, tile, None))
    return own + alias


def bounds(tile):
    """The box round the pixels of `tile` not clear: its first and last
    column and row, or None if all are clear (D-375)."""
    filled = [(x, y) for y, row in enumerate(tile) for x, pixel in enumerate(row) if pixel[3]]
    if not filled:
        return None
    xs, ys = [x for x, _ in filled], [y for _, y in filled]
    return (min(xs), min(ys), max(xs), max(ys))


# The sheets whose models stand on the floor, those of them that are not laid flat.
STAND = ("furniture", "items", "ores", "placed", "things", "trees")


def standing(folder):
    """The sprites of the art in `folder` that stand up from the floor, and so throw
    shadows (D-599): of one cell, a part of whose model is neither laid flat nor hung,
    or drawn of layers of which one is so."""
    made = models.sheets(os.path.join(folder, "models"), f"{folder}/palette.txt")
    made = {name: made_of for name, made_of in made.items() if name in STAND}
    own = {name for sheet in made.values() for name, text in sheet.items()
           if "cells: (1, 1)" in text and "(at: " in text and
           any("above: true" not in part and "floats: true" not in part
               for part in re.findall(r"\(at: \([^)]*\)[^\[]*", text))}
    _, all_ = sprites.load(folder)
    return {name for name, sprite in all_.items() if name in own or
            any(sprites.layer_swaps(layer, sprite)[0] in own for layer in sprite.layers)}


def rendered(name, tiles, groups, size=SIZE, columns=COLUMNS, share=False, stand=()):
    """A tileset's atlas, as PNG bytes, and its RON index, as text: a
    cell of the atlas for each tile; with `share`, one for tiles drawn
    alike, the others naming its `cell` (D-243)."""
    entries = shared(tiles) if share else [(n, tile, None) for n, tile in tiles]
    cells = [tile for _, tile, cell in entries if cell is None]
    rows_of_tiles = math.ceil(len(cells) / columns)
    width, height = columns * size, rows_of_tiles * size
    atlas = [[(0, 0, 0, 0)] * width for _ in range(height)]
    for index, tile in enumerate(cells):
        assert len(tile) == size and all(len(row) == size for row in tile), (name, index)
        ox, oy = (index % columns) * size, (index // columns) * size
        for y in range(size):
            for x in range(size):
                atlas[oy + y][ox + x] = tile[y][x]
    lines = [
        "// Generated by scripts/tileset.py. Do not edit; change the script.",
        "// A tile's index is its position in `tiles`; `color` is its average,",
        "// drawn when a tile is smaller than a pixel (D-21, D-40).",
        "(",
        f"    tile_size: {size},",
        f"    columns: {columns},",
        f'    image: "{name}.png",',
        "    tiles: [",
    ]
    if len(cells) < len(entries):
        lines[3:3] = ["// A tile with a `cell` is drawn alike with the one at that index,",
                      "// and has no cell of its own in the atlas (D-243)."]
    for tile_name, tile, cell in entries:
        also = "" if cell is None else f", cell: Some({cell})"
        # Where its picture is in its square, if not all of it (D-375), for
        # a rule that fits a tile into a box, with art's tiles.
        box = bounds(tile) if share else None
        if box is not None and box != (0, 0, size - 1, size - 1):
            also += f", bounds: Some({box})"
        if tile_name in stand:
            also += ", stands: true"
        lines.append(f'        (name: "{tile_name}", color: {average(tile)}{also}),')
    lines.append("    ],")
    if groups:
        names = {tile_name for tile_name, _ in tiles}
        lines.append("    groups: {")
        for group, members in groups.items():
            assert all(member in names for member in members), group
            listed = ", ".join(f'"{member}"' for member in members)
            lines.append(f'        "{group}": [{listed}],')
        lines.append("    },")
    lines += [")", ""]
    return png(width, height, atlas), "\n".join(lines)


def stale(out, name, image, index):
    """The files of the tileset `name` in `out` that differ from `image`
    and `index`, as rendered, or are missing."""
    found = []
    for path, want in ((f"{out}/{name}.png", image), (f"{out}/{name}.ron", index.encode())):
        try:
            with open(path, "rb") as file:
                same = file.read() == want
        except FileNotFoundError:
            same = False
        if not same:
            found.append(path)
    return found


def main(argv):
    """Writes every tileset; with `--check`, writes nothing and fails if
    any written one is not what this script draws (D-241)."""
    check = "--check" in argv
    behind = []
    for name, (out, tiles, groups, size, columns, share) in TILESETS.items():
        art = ART.format(game=name)
        stand = standing(art) if os.path.isdir(f"{art}/models") else ()
        image, index = rendered(name, tiles, groups, size, columns, share, stand)
        if check:
            behind += stale(out, name, image, index)
            continue
        os.makedirs(out, exist_ok=True)
        with open(f"{out}/{name}.png", "wb") as file:
            file.write(image)
        with open(f"{out}/{name}.ron", "w") as file:
            file.write(index)
    for path in behind:
        print(f"{path} is not what scripts/tileset.py draws: run it", file=sys.stderr)
    return 1 if behind else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
