#!/usr/bin/env python3
"""Draws the tilesets: PNG atlases 16 tiles wide of 16x16 tiles, each
with a RON index giving every tile's name and average color (D-40).

Run from the repository root: python3 scripts/tileset.py
"""
import math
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


ARCADE = [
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


def tower(frame=None):
    tile = disc((120, 110, 100, 255), 6)
    inner = disc((170, 160, 140, 255), 3)
    for y in range(SIZE):
        for x in range(SIZE):
            if inner[y][x][3]:
                tile[y][x] = inner[y][x]
    return framed(tile, frame) if frame else tile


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
    ("cursor-tower", tower((250, 230, 90, 255))),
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
    skin, beard, tunic = (240, 190, 150, 255), (200, 120, 50, 255), [(70, 110, 200, 255), (60, 150, 210, 255), (90, 170, 80, 255), (120, 110, 160, 255)][task]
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
    else:
        for x, y in [(11, 1), (12, 1), (13, 1), (12, 2), (11, 3), (12, 3), (13, 3)]:
            tile[y][x] = (240, 240, 255, 255)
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


COLONY = [(f"dwarf-{name}", dwarf(i)) for i, name in enumerate(["mine", "drink", "eat", "sleep"])] + [
    ("water", water()),
    ("bed", bed()),
    ("mushroom", mushroom()),
    ("stone", stone()),
]

ARCADE += FONT_TILES + sudoku() + DEFENSE + DUNGEON + IDLE + COLONY

TILESETS = {
    "gates": ("packages/games/logic-gates/data/tilesets", GATES),
    "arcade": ("packages/games/arcade/data/tilesets", ARCADE),
}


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


def write(name, out, tiles):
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
    lines += ["    ],", ")", ""]
    with open(f"{out}/{name}.ron", "w") as file:
        file.write("\n".join(lines))


def main():
    for name, (out, tiles) in TILESETS.items():
        write(name, out, tiles)


if __name__ == "__main__":
    main()
