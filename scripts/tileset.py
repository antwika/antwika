#!/usr/bin/env python3
"""Draws the tilesets: PNG atlases 16 tiles wide of 16x16 tiles, each
with a RON index giving every tile's name and average color (D-40).
Every game but the logic gates draws from one list of tiles, and gets an
atlas of the tiles its appearance names, directly or by group (D-68).

Run from the repository root: python3 scripts/tileset.py
"""
import math
import os
import re
import struct
import zlib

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

def dwarf(task):
    tile = blank()
    skin, beard, tunic = (240, 190, 150, 255), (200, 120, 50, 255), [(70, 110, 200, 255), (60, 150, 210, 255), (90, 170, 80, 255), (120, 110, 160, 255), (200, 140, 60, 255)][task]
    for y in range(9, 15):
        for x in range(5, 11):
            tile[y][x] = tunic
    for y in range(3, 8):
        for x in range(5, 11):
            tile[y][x] = skin
    for x in range(5, 11):
        tile[2][x] = (200, 40, 40, 255)
        tile[1][x - 1 if x > 5 else x] = (200, 40, 40, 255) if 6 <= x <= 9 else tile[1][x]
    for y in range(6, 11):
        for x in range(6, 10):
            tile[y][x] = beard
    tile[4][6] = tile[4][9] = (30, 30, 30, 255)
    if task == 0:
        for i in range(6):
            tile[3 + i][12] = (140, 100, 60, 255)
        for x in range(10, 15):
            tile[3][x] = (190, 190, 200, 255)
    elif task == 1:
        for y in range(9, 13):
            for x in range(11, 14):
                tile[y][x] = (80, 160, 240, 255)
    elif task == 2:
        tile[9][12] = tile[9][13] = tile[10][12] = tile[10][13] = (220, 60, 60, 255)
        tile[11][12] = (240, 240, 230, 255)
    elif task == 3:
        for x, y in [(11, 1), (12, 1), (13, 1), (12, 2), (11, 3), (12, 3), (13, 3)]:
            tile[y][x] = (240, 240, 255, 255)
    else:
        # Talking: an open mouth in the beard.
        for x in range(7, 9):
            tile[8][x] = (60, 30, 20, 255)
    return tile


def bubble(topic):
    """A speech bubble with what it is about: news, a cry for help, talk
    or gossip (D-92)."""
    tile = blank()
    paper, ink = (250, 250, 245, 255), (40, 40, 50, 255)
    for y in range(2, 11):
        for x in range(2, 14):
            corner = (x in (2, 13)) and (y in (2, 10))
            if not corner:
                tile[y][x] = paper
    for x, y in [(6, 11), (7, 11), (6, 12)]:
        tile[y][x] = paper
    if topic == "tell":
        for y in range(4, 7):
            tile[y][7] = tile[y][8] = (220, 170, 40, 255)
        tile[8][7] = tile[8][8] = (220, 170, 40, 255)
    elif topic == "help":
        for y in range(3, 8):
            tile[y][7] = tile[y][8] = (210, 40, 40, 255)
        tile[9][7] = tile[9][8] = (210, 40, 40, 255)
    elif topic == "chat":
        for x in (5, 8, 11):
            tile[6][x] = tile[6][x - 1] = ink
    else:
        for y in range(4, 9):
            for x in range(4, 12):
                cx, cy = x + 0.5, y + 0.5
                if (cx - 6) ** 2 + (cy - 5.5) ** 2 <= 2.3 or (cx - 10) ** 2 + (cy - 5.5) ** 2 <= 2.3 or (cy >= 5.5 and abs(cx - 8) <= 10 - cy):
                    tile[y][x] = (235, 60, 90, 255)
    return tile


def water():
    tile = [[(40, 90, 170, 255)] * SIZE for _ in range(SIZE)]
    for y in (4, 11):
        for x in range(SIZE):
            if (x // 3) % 2 == (y // 4) % 2:
                tile[y][x] = (90, 150, 230, 255)
    return tile


def bed():
    tile = blank()
    for y in range(2, 15):
        for x in range(3, 13):
            tile[y][x] = (150, 40, 40, 255) if y > 5 else (240, 240, 235, 255)
    for x in range(3, 13):
        tile[2][x] = tile[14][x] = (110, 70, 40, 255)
    return tile


def mushroom():
    tile = blank()
    for y in range(9, 14):
        for x in (7, 8):
            tile[y][x] = (240, 230, 210, 255)
    cap = disc((200, 50, 40, 255), 5, (8, 8))
    for y in range(3, 9):
        for x in range(SIZE):
            if cap[y][x][3]:
                tile[y][x] = cap[y][x]
    tile[5][6] = tile[6][10] = (250, 250, 250, 255)
    return tile


def stone():
    tile = [[(96, 84, 72, 255)] * SIZE for _ in range(SIZE)]
    for y in range(SIZE):
        for x in range(SIZE):
            if (x * 5 + y * 3) % 11 == 0:
                tile[y][x] = (120, 106, 92, 255)
            elif (x * 3 + y * 7) % 13 == 0:
                tile[y][x] = (72, 62, 54, 255)
    return tile


def ore():
    """Stone with gold in it."""
    tile = stone()
    gold, glint = (230, 180, 50, 255), (255, 235, 140, 255)
    for x, y in [(3, 3), (4, 3), (4, 4), (10, 2), (11, 3), (7, 7), (8, 7), (8, 8), (12, 10), (13, 10), (3, 11), (4, 12), (9, 13), (10, 13)]:
        tile[y][x] = gold
    for x, y in [(4, 3), (8, 7), (12, 10)]:
        tile[y][x] = glint
    return tile


def market():
    """The trader's stall: a striped awning over a counter."""
    tile = blank()
    red, white, wood, dark = (200, 50, 50, 255), (240, 235, 220, 255), (150, 100, 55, 255), (100, 65, 35, 255)
    for y in range(1, 6):
        for x in range(1, 15):
            tile[y][x] = red if (x // 2) % 2 == 0 else white
    for x in range(1, 15):
        tile[6][x] = red if x % 2 == 0 else (0, 0, 0, 0)
    for y in range(6, 15):
        tile[y][2] = tile[y][13] = dark
    for y in range(10, 15):
        for x in range(2, 14):
            tile[y][x] = wood if y > 10 else dark
    for x, color in [(5, (220, 60, 60, 255)), (8, (240, 200, 60, 255)), (11, (90, 170, 80, 255))]:
        tile[9][x] = tile[9][x + 1] = color
    return tile


def meal():
    """A bowl of stew."""
    tile = blank()
    for y in range(8, 13):
        for x in range(3 + (y - 8) // 2, 13 - (y - 8) // 2):
            tile[y][x] = (170, 110, 60, 255)
    for x in range(3, 13):
        tile[8][x] = (200, 120, 50, 255)
    for x, y in [(6, 4), (7, 3), (9, 5), (10, 4)]:
        tile[y][x] = (230, 230, 230, 255)
    return tile


def pick():
    """A pick lying on the ground."""
    tile = blank()
    for i in range(10):
        tile[13 - i][3 + i] = (140, 100, 60, 255)
    for x, y in [(8, 2), (9, 2), (10, 3), (11, 3), (12, 4), (13, 5), (13, 6), (9, 3), (8, 4), (7, 5)]:
        tile[y][x] = (190, 190, 200, 255)
    return tile


def purse():
    """A leather purse tied at the top."""
    tile = disc((150, 100, 50, 255), 5, (8, 10))
    for x in range(6, 11):
        tile[5][x] = (110, 70, 35, 255)
    for x, y in [(7, 4), (9, 4), (8, 3)]:
        tile[y][x] = (230, 200, 90, 255)
    return tile


def trader():
    """The trader, in a green apron with a hat."""
    tile = dwarf(0)
    for y in range(9, 15):
        for x in range(5, 11):
            tile[y][x] = (60, 130, 70, 255)
    for x in range(3, 13):
        tile[3][x] = (40, 40, 50, 255) if x in (3, 12) else tile[3][x]
    for y in range(0, 3):
        for x in range(5, 11):
            tile[y][x] = (40, 40, 50, 255)
    for i in range(6):
        tile[3 + i][12] = (0, 0, 0, 0)
    for x in range(10, 15):
        tile[3][x] = (0, 0, 0, 0)
    return tile


def face(look):
    """A small face in the top right corner: 0 miserable to 4 content."""
    colors = [(90, 110, 200, 255), (130, 170, 225, 255), (205, 205, 205, 255), (250, 210, 80, 255), (120, 220, 110, 255)]
    tile = disc(colors[look], 3.3, (12.5, 3.5))
    ink = (40, 30, 30, 255)
    tile[2][11] = tile[2][14] = ink
    mouth = {
        0: [(11, 5), (12, 4), (13, 4), (14, 5)],
        1: [(11, 5), (12, 4), (13, 4), (14, 5)],
        2: [(11, 5), (12, 5), (13, 5), (14, 5)],
        3: [(11, 4), (12, 5), (13, 5), (14, 4)],
        4: [(10, 4), (11, 5), (12, 5), (13, 5), (14, 5), (15, 4)],
    }[look]
    for x, y in mouth:
        tile[y][x] = ink
    if look == 0:
        tile[3][15] = (90, 170, 255, 255)
    return tile


def fond():
    """A small heart in the top left corner."""
    tile = blank()
    for y in range(7):
        for x in range(7):
            cx, cy = x + 0.5, y + 0.5
            if (cx - 2) ** 2 + (cy - 2) ** 2 <= 2.3 or (cx - 5) ** 2 + (cy - 2) ** 2 <= 2.3 or (cy >= 2 and abs(cx - 3.5) <= 6 - cy):
                tile[y][x] = (235, 60, 90, 255)
    return tile


COLONY = [(f"dwarf-{name}", dwarf(i)) for i, name in enumerate(["mine", "drink", "eat", "sleep", "chat"])] + [
    (f"bubble-{topic}", bubble(topic)) for topic in ["tell", "help", "chat", "gossip"]
] + [
    ("water", water()),
    ("bed", bed()),
    ("mushroom", mushroom()),
    ("stone", stone()),
    ("ore", ore()),
    ("market", market()),
    ("meal", meal()),
    ("mining-pick", pick()),
    ("purse", purse()),
    ("trader", trader()),
    ("fond", fond()),
] + [(f"face-{name}", face(i)) for i, name in enumerate(["miserable", "glum", "even", "glad", "content"])]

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

TILES += FONT_TILES + sudoku() + DEFENSE + DUNGEON + IDLE + COLONY + PLATFORMER + RACE + GEMS + ANTS

# Named lists of tiles an appearance rule can pick from by value (D-67).
# Named lists of tiles an appearance rule can pick from by value (D-67).
GROUPS = {
    "readout": ["empty"] + [name for name, _ in FONT_TILES],
    "gems": [name for name, _ in GEMS if name.startswith("gem-")],
    "cars": [name for name, _ in RACE if name.startswith("car-")],
}

GAMES = ["pong", "breakout", "snake", "sudoku", "defense", "dungeon", "idle", "colony", "platformer", "race", "gems", "ants"]


def game_tileset(game):
    """The tiles and groups a game's appearance names, "empty" first."""
    with open(f"packages/games/{game}/data/appearance.ron") as file:
        named = set(re.findall(r'"([^"]*)"', file.read()))
    groups = {group: members for group, members in GROUPS.items() if group in named}
    named |= {member for members in groups.values() for member in members}
    tiles = [(name, tile) for name, tile in TILES if name == "empty" or name in named]
    return f"packages/games/{game}/data/tilesets", tiles, groups


TILESETS = {"gates": ("packages/games/logic-gates/data/tilesets", GATES, {})}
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


def write(name, out, tiles, groups):
    rows_of_tiles = math.ceil(len(tiles) / COLUMNS)
    width, height = COLUMNS * SIZE, rows_of_tiles * SIZE
    atlas = [[(0, 0, 0, 0)] * width for _ in range(height)]
    for index, (_, tile) in enumerate(tiles):
        ox, oy = (index % COLUMNS) * SIZE, (index // COLUMNS) * SIZE
        for y in range(SIZE):
            for x in range(SIZE):
                atlas[oy + y][ox + x] = tile[y][x]
    with open(f"{out}/{name}.png", "wb") as file:
        file.write(png(width, height, atlas))
    lines = [
        "// Generated by scripts/tileset.py. Do not edit; change the script.",
        "// A tile's index is its position in `tiles`; `color` is its average,",
        "// drawn when a tile is smaller than a pixel (D-21, D-40).",
        "(",
        f"    tile_size: {SIZE},",
        f"    columns: {COLUMNS},",
        f'    image: "{name}.png",',
        "    tiles: [",
    ]
    for tile_name, tile in tiles:
        lines.append(f'        (name: "{tile_name}", color: {average(tile)}),')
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
    with open(f"{out}/{name}.ron", "w") as file:
        file.write("\n".join(lines))


def main():
    for name, (out, tiles, groups) in TILESETS.items():
        os.makedirs(out, exist_ok=True)
        write(name, out, tiles, groups)


if __name__ == "__main__":
    main()
