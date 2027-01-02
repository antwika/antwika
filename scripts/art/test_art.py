"""Tests of the sheet loader, the compiler, the lint and the PNG reader.
Run from the repository root: python3 -m unittest discover -s scripts/art"""
import colorsys
import contextlib
import io
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lint  # noqa: E402
import pngio  # noqa: E402
import preview  # noqa: E402
import sprites  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CLEAR = (0, 0, 0, 0)

PALETTE = """
light: top-left
color ink: 101010
ramp grey: 202020 606060 a0a0a0
ramp red: 400000 800000 c00000 ff0000
ramp dirt: 302020 403030 504040
"""


def rgba(ref, palette=PALETTE):
    """The colour a reference names in `palette`: `ramp.step` or a single
    colour, either with `/percent` opacity, as a sheet stores it."""
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "palette.txt")
        with open(path, "w") as file:
            file.write(palette)
        found = sprites.load_palette(path)
    name, _, percent = ref.partition("/")
    alpha = round(255 * int(percent) / 100) if percent else 255
    ramp, dot, step = name.partition(".")
    return (found.steps(ramp)[int(step)] if dot else found.singles[name]) + (alpha,)


def cell(rows, key, size=16, palette=PALETTE):
    """A cell of `size` drawn from `rows` of characters, each keyed to a
    reference (see `rgba`), '.' clear; on top, '.' below and to the right."""
    colors = {char: rgba(ref, palette) for char, ref in key.items()}
    rows = [row.ljust(size, ".") for row in rows] + ["." * size] * (size - len(rows))
    return [[colors[c] if c != "." else CLEAR for c in row] for row in rows]


def write_sheet(folder, name, index, image):
    """A sheet `name` in `folder`: its index's text and its image's rows."""
    with open(os.path.join(folder, f"{name}.txt"), "w") as file:
        file.write(index)
    pngio.write(os.path.join(folder, f"{name}.png"), image)


def art(entries=(), palette=PALETTE, size=16):
    """A folder of art holding `palette`, its palette.gpl and one sheet of
    `entries`, each `(name, rows, key, fields)`: a sprite with a cell drawn
    from `rows` (see `cell`), in a row of them, or none if `rows` is None,
    and `fields`, its index's lines."""
    folder = tempfile.TemporaryDirectory()
    with open(os.path.join(folder.name, "palette.txt"), "w") as file:
        file.write(palette)
    try:
        text = sprites.gpl_text(folder.name)
    except sprites.ArtError:
        folder.cleanup()
        raise
    with open(sprites.gpl_path(folder.name), "w") as file:
        file.write(text)
    index, cells = [f"size: {size}", ""], []
    for name, rows, key, fields in entries:
        index.append(name if rows is None else f"{name} {len(cells)} 0")
        index += [f"  {line}" for line in fields.split("\n") if line]
        if rows is not None:
            cells.append(cell(rows, key, size, palette))
    if entries:
        image = [[p for c in cells for p in c[y]] for y in range(size)] if cells else [[CLEAR] * size for _ in range(size)]
        write_sheet(folder.name, "test", "\n".join(index) + "\n", image)
    return folder


def compiled(entries, palette=PALETTE):
    with art(entries, palette) as folder:
        tiles, _, _ = sprites.compile_all(folder)
    return tiles


GREY = {"a": "grey.2"}


class CompilerTest(unittest.TestCase):
    def test_a_pixel_draws_its_colour(self):
        tiles = compiled([("s", ["a"], GREY, "")])
        self.assertEqual(tiles["s"][0][0], (0xa0, 0xa0, 0xa0, 255))

    def test_a_clear_pixel_is_transparent(self):
        tiles = compiled([("s", [".a"], GREY, "")])
        self.assertEqual(tiles["s"][0][0][3], 0)

    def test_a_swap_moves_a_ramp_to_the_same_place_along_another(self):
        # grey has 3 steps and red 4: grey's last is red's last.
        tiles = compiled([("base", ["012"], {"0": "grey.0", "1": "grey.1", "2": "grey.2"}, "tags: layer"),
                          ("s", None, None, "from: base\nswap: grey=red")])
        self.assertEqual([p[0] for p in tiles["s"][0][:3]], [0x40, 0xc0, 0xff])

    def test_a_swap_keeps_a_pixels_opacity(self):
        tiles = compiled([("s", ["ab"], {"a": "grey.0/50", "b": "ink/40"}, "swap: grey=red ink=red")])
        self.assertEqual(tiles["s"][0][:2], [(0x40, 0, 0, 128), (0x10, 0x10, 0x10, 102)])

    def test_a_layer_takes_swaps_of_its_own(self):
        tiles = compiled([("dot", ["a"], {"a": "grey.0"}, "tags: layer"), ("s", None, None, "from: dot[grey=red]")])
        self.assertEqual(tiles["s"][0][0], (0x40, 0, 0, 255))

    def test_a_cell_is_drawn_over_its_layers(self):
        tiles = compiled([("under", ["aa"], {"a": "grey.0"}, "tags: layer"),
                          ("s", [".b"], {"b": "red.3"}, "from: under")])
        self.assertEqual(tiles["s"][0][0], (0x20, 0x20, 0x20, 255))
        self.assertEqual(tiles["s"][0][1], (0xff, 0, 0, 255))

    def test_layers_are_not_tiles(self):
        tiles = compiled([("under", ["a"], GREY, "tags: layer")])
        self.assertNotIn("under", tiles)

    def test_a_ramp_of_too_many_steps_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, "3 to 5 steps"):
            with art((), PALETTE + "ramp long: 000000 111111 222222 333333 444444 555555\n") as folder:
                sprites.load(folder)

    def test_a_colour_in_two_places_in_the_palette_is_an_error(self):
        # A pixel names its ramp by its colour, so the colour must be one step.
        with self.assertRaisesRegex(sprites.ArtError, "both grey.2 and pale.0"):
            with art((), PALETTE + "ramp pale: a0a0a0 b0b0b0 c0c0c0\n") as folder:
                sprites.load(folder)


class SheetTest(unittest.TestCase):
    """How a sheet and its index are read (D-244)."""

    def load(self, index, width=32, height=16, draw=()):
        """The sprites of a sheet of `width` by `height` with `index`, a
        pixel drawn at each of `draw`."""
        image = [[CLEAR] * width for _ in range(height)]
        for x, y in draw:
            image[y][x] = rgba("grey.1")
        with art() as folder:
            write_sheet(folder, "s", index, image)
            return {s.name: s for s in sprites.load(folder)[1].values()}

    def test_a_sprite_takes_the_pixels_of_the_cell_its_index_names(self):
        found = self.load("size: 16\na 0 0\nb 1 0\n", draw=[(17, 2)])
        self.assertEqual((found["b"].pixels[2][1], found["a"].pixels[2][1]), (rgba("grey.1"), CLEAR))
        self.assertEqual((len(found["b"].pixels), found["b"].size), (16, 16))

    def test_a_name_pointing_outside_the_sheet_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, r"s.txt:3: b: cell 2 0 is outside the sheet, 2 cells by 1"):
            self.load("size: 16\na 0 0\nb 2 0\n")

    def test_two_names_on_one_cell_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, "cell 1 0 is a's too"):
            self.load("size: 16\na 1 0\nb 1 0\n")

    def test_a_sheet_that_is_not_whole_cells_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, "40 by 16 pixels is not a whole number of cells of 16"):
            self.load("size: 16\na 0 0\n", width=40)

    def test_an_unknown_index_key_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, r"s.txt:3: a field is one of"):
            self.load("size: 16\na 0 0\n  outline: auto\n")

    def test_a_drawn_cell_that_no_name_points_at_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, "cell 1 0 is drawn but its index names no sprite there"):
            self.load("size: 16\na 0 0\n", draw=[(20, 3)])

    def test_a_sprite_with_neither_a_cell_nor_layers_is_an_error(self):
        with self.assertRaisesRegex(sprites.ArtError, "neither a cell nor layers"):
            self.load("size: 16\na\n  tags: item\n")

    def test_a_sheets_cells_are_16_or_32_given_before_its_sprites(self):
        with self.assertRaisesRegex(sprites.ArtError, "16 or 32 pixels, not '8'"):
            self.load("size: 8\n")
        with self.assertRaisesRegex(sprites.ArtError, "`size:` comes before the sprites"):
            self.load("a 0 0\n")

    def test_a_sheet_without_its_index_is_an_error(self):
        with art() as folder:
            pngio.write(os.path.join(folder, "lost.png"), [[CLEAR] * 16 for _ in range(16)])
            with self.assertRaisesRegex(sprites.ArtError, "without its index, lost.txt"):
                sprites.load(folder)

    def test_a_hash_in_a_field_is_a_colour_and_a_line_of_its_own_a_comment(self):
        found = self.load("size: 16\n# a comment\na\n  # another\n  from: b\n  swap: grey=#102030\nb 0 0\n")
        self.assertEqual((found["a"].swaps, found["a"].layers), ({"grey": "#102030"}, ["b"]))


class ShapeAndFolderTest(unittest.TestCase):
    def test_a_small_tile_is_placed_in_the_middle_of_a_tile_of_32(self):
        small = sprites.placed([[(1, 2, 3, 255)] * 16 for _ in range(16)])
        self.assertEqual((len(small), len(small[0]), small[8][8][3], small[7][7][3]), (32, 32, 255, 0))

    def test_art_in_a_subfolder_takes_its_parents_palette_and_is_not_read_with_it(self):
        with art([("s", ["a"], GREY, "")]) as folder:
            sub = os.path.join(folder, "sub")
            os.mkdir(sub)
            write_sheet(sub, "t", "size: 16\nt 0 0\n", cell(["a"], {"a": "red.3"}))
            inner, _, _ = sprites.compile_all(sub)
            outer, _, _ = sprites.compile_all(folder)
        self.assertEqual(inner["t"][0][0], (0xff, 0, 0, 255))
        self.assertEqual(list(outer), ["s"])

    def test_cells_of_32_make_tiles_of_32(self):
        with art([("s", ["a"], GREY, "")], size=32) as folder:
            tiles, _, _ = sprites.compile_all(folder)
        self.assertEqual(len(tiles["s"]), 32)


class SidesTest(unittest.TestCase):
    PARTS = [("base", ["aaa"], {"a": "grey.1"}, "tags: ground\nsides: s=low n=high"),
             ("low", ["bb"], {"b": "red.0"}, "tags: layer"),
             ("high", ["c"], {"c": "red.3"}, "tags: layer")]

    def test_sides_make_a_tile_for_every_set_of_them_named_in_nesw_order(self):
        tiles = compiled(self.PARTS)
        self.assertEqual(sorted(tiles), ["base", "base-n", "base-ns", "base-s"])

    def test_a_sides_tile_lays_its_sides_over_the_sprite_in_the_order_given(self):
        tiles = compiled(self.PARTS)
        # `low` is given first, so `high` is drawn over it where both draw.
        self.assertEqual((tiles["base-ns"][0][0], tiles["base-ns"][0][1], tiles["base-ns"][0][2]),
                         ((0xff, 0, 0, 255), (0x40, 0, 0, 255), (0x60, 0x60, 0x60, 255)))

    def test_a_side_that_is_not_a_compass_side_is_an_error(self):
        parts = [(self.PARTS[0][:3] + ("sides: x=low",))] + self.PARTS[1:]
        with self.assertRaisesRegex(sprites.ArtError, "side=layer"):
            compiled(parts)


class FamilyTest(unittest.TestCase):
    def family(self, sides, draws, patterns=("p",)):
        return sprites.Family("f", sides, draws, list(patterns), "here")

    def test_open_sides_are_those_whose_neighbour_is_not_set(self):
        # North and west set (1 + 8): east and south are open.
        self.assertEqual(self.family("open", "nesw").sides_of(9), "es")

    def test_set_sides_are_those_whose_neighbour_is_set(self):
        self.assertEqual(self.family("set", "nesw").sides_of(9), "nw")

    def test_a_side_the_sprites_do_not_draw_is_left_out(self):
        self.assertEqual(self.family("set", "nw").sides_of(2 + 4 + 8), "w")

    def test_each_mask_and_variant_names_the_pattern_with_its_sides(self):
        named = self.family("open", "nesw", ["p", "p-b", "p-c", "p-d"]).tiles()
        tiles = {name: source for name, source, _ in named}
        self.assertEqual(len(tiles), 64)
        self.assertEqual((tiles["f-15-0"], tiles["f-11-1"], tiles["f-0-3"]), ("p", "p-b-s", "p-d-nesw"))

    def test_a_family_that_draws_no_side_has_tiles_for_the_mask_0_alone(self):
        with self.table("f set - p.0..3\n") as folder:
            (family,) = sprites.load_families(folder)
        tiles = {name: source for name, source, _ in family.tiles()}
        self.assertEqual(tiles, {"f-0-0": "p.0", "f-0-1": "p.1", "f-0-2": "p.2", "f-0-3": "p.3"})

    def test_corners_are_laid_over_where_both_their_sides_are_set(self):
        family = sprites.Family("f", "set", "nesw", ["p"], "here", corners=True)
        tiles = {name: rest for name, *rest in family.tiles()}
        # As many as there are ways to lie beside one another.
        self.assertEqual(len(tiles), 47)
        self.assertEqual(tiles["f-19-0"], ["p-ne", ("p-corner-ne",)])
        self.assertNotIn("f-17-0", tiles)

    def test_a_family_with_corners_is_one_shape_with_one_edge(self):
        # A tile of one colour but for a hole: what is beside the hole is darker.
        entries = [("p", ["a" * 32] * 9 + ["a" * 8 + "." + "a" * 23] + ["a" * 32] * 22, {"a": "grey.1"}, "")]
        entries += [(f"p-corner-{at}", ["a" * 32] * 32, {"a": "grey.1"}, "") for at in ("ne", "se", "sw", "nw")]
        with self.table("f set +  p\n", entries, 32) as folder:
            _, families = sprites.atlas_tiles(folder)
        whole, open_ = families["f-255-0"], families["f-0-0"]
        self.assertEqual(len({color for row in whole for color in row if color[3]}), 1)
        self.assertEqual(len({color for row in open_ for color in row if color[3]}), 2)

    def test_only_a_family_of_set_sides_has_corners(self):
        with self.table("f open nesw+ p\n") as folder:
            with self.assertRaisesRegex(sprites.ArtError, "has corners"):
                sprites.load_families(folder)

    def table(self, text, entries=(("p", ["a"], {"a": "grey.1"}, ""),), size=16):
        folder = art(entries, size=size)
        with open(os.path.join(folder.name, sprites.FAMILIES), "w") as file:
            file.write(text)
        return folder

    def test_a_family_whose_tile_no_sprite_draws_is_an_error(self):
        with self.table("f open nesw p\n") as folder:
            with self.assertRaisesRegex(sprites.ArtError, "f-0-0 is p-nesw, which no sprite draws"):
                sprites.atlas_tiles(folder)

    def test_patterns_that_are_not_a_square_are_an_error(self):
        with self.table("f set nw p p p\n") as folder:
            with self.assertRaisesRegex(sprites.ArtError, "not a square"):
                sprites.load_families(folder)

    def test_a_family_draws_its_tiles_from_its_patterns_sprites(self):
        with self.table("f set n p\n", [("p", ["a"], {"a": "grey.1"}, "sides: n=shade"),
                                        ("shade", ["b"], {"b": "red.0"}, "tags: layer")]) as folder:
            drawn, families = sprites.atlas_tiles(folder)
        self.assertEqual((families["f-1-0"], families["f-0-0"]), (drawn["p-n"], drawn["p"]))


class SceneTest(unittest.TestCase):
    GROUND = ["###", "#,#", "#,#"]

    def test_a_mask_sets_the_bits_of_the_neighbours_joined_and_past_the_edge(self):
        # The floor at (1, 1): rock east and west (2 + 8), floor south,
        # rock north (1).
        self.assertEqual(preview.mask_of(self.GROUND, 1, 1, "#"), 11)
        self.assertEqual(preview.mask_of(self.GROUND, 0, 0, "#"), 15)

    def test_a_family_tile_takes_its_variant_from_its_place_in_the_period(self):
        tiles = {f"f-{mask}-{v}": None for v in range(4) for mask in range(16)}
        self.assertEqual(preview.family_tile(tiles, "f", self.GROUND, 1, 2, "~"), "f-4-1")
        # One alike whatever is beside it has tiles for the mask 0 alone.
        alike = {f"w-0-{v}": None for v in range(4)}
        self.assertEqual(preview.family_tile(alike, "w", self.GROUND, 1, 2, "~"), "w-0-1")

    def test_what_is_laid_over_the_ground_is_drawn_on_its_own_characters(self):
        red, grey = (255, 0, 0, 255), (96, 96, 96, 255)
        side = [[red if x < 4 else (0, 0, 0, 0) for x in range(32)] for _ in range(32)]
        tiles = {"floor-0-0": [[grey] * 32 for _ in range(32)]}
        tiles |= {f"shade-{mask}-0": side if mask & 8 else [[(0, 0, 0, 0)] * 32] * 32 for mask in range(16)}
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "scene.txt")
            with open(path, "w") as file:
                file.write("floor: floor #\nover: shade , #\nkey:\nground:\n#,,\nthings:\n")
            img = preview.scene(tiles, scale=1, path=path)
        self.assertEqual((img[9][0], img[9][33], img[9][65]), (grey, red, grey))

    def test_things_are_drawn_back_to_front(self):
        cells = [(0, 2, "near"), (5, 0, "far"), (1, 1, "mid-right"), (0, 1, "mid-left")]
        self.assertEqual([n for _, _, n in preview.depth_sorted(cells)], ["far", "mid-left", "mid-right", "near"])

    def test_a_thing_is_drawn_over_the_ground_in_its_own_cell(self):
        red, grey = (255, 0, 0, 255), (96, 96, 96, 255)
        thing = [[red if 8 <= x < 24 else (0, 0, 0, 0) for x in range(32)] for _ in range(32)]
        tiles = {"floor": [[grey] * 32 for _ in range(32)], "thing": thing}
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "scene.txt")
            with open(path, "w") as file:
                file.write("key:\n  , floor\n  T thing\nground:\n,\n,\nthings:\n_\nT\n")
            img = preview.scene(tiles, scale=1, path=path)
        self.assertEqual((img[40][10], img[40][2], img[20][10]), (red, grey, grey))

    def test_a_sheet_is_shown_as_it_is_with_each_cell_named(self):
        with art([("s", ["a"], GREY, ""), ("t", [".a"], GREY, "")]) as folder:
            img = preview.sheet_image(os.path.join(folder, "test.png"), os.path.join(folder, "test.txt"), scale=2)
        # Two cells of 32 a side, the second's pixel at (1, 0) its (2, 0) to (3, 1).
        self.assertEqual((len(img[0]), img[1][34 + 1][:3], img[1][1][:3]), (65, (0xa0,) * 3, (0xa0,) * 3))


class LintTest(unittest.TestCase):
    def lint(self, entries):
        with art(entries) as folder:
            return lint.lint(folder)

    def test_clean_art_has_no_errors(self):
        errors, _ = self.lint([("s", ["a"], GREY, "")])
        self.assertEqual(errors, [])

    def test_a_pixel_not_in_the_palette_fails_naming_its_place(self):
        image = cell(["a"], GREY)
        image[3][5] = (1, 2, 3, 255)
        with art() as folder:
            write_sheet(folder, "s", "size: 16\nt 0 0\n", image)
            errors, _ = lint.lint(folder)
        self.assertTrue(any("t: pixel (5, 3) of cell 0 0 is #010203" in e for e in errors), errors)

    def test_a_swap_to_a_ramp_not_in_the_palette_fails(self):
        errors, _ = self.lint([("s", ["a"], GREY, "swap: grey=teal")])
        self.assertTrue(any("no ramp named 'teal'" in e for e in errors), errors)

    def test_each_broken_sprite_is_reported_not_only_the_first(self):
        errors, _ = self.lint([("s", ["a"], GREY, "swap: grey=teal"), ("t", ["a"], GREY, "from: nothing")])
        self.assertEqual(len(errors), 2, errors)

    def test_a_palette_for_pixel_editors_that_is_not_the_palettes_fails(self):
        with art([("s", ["a"], GREY, "")]) as folder:
            self.assertEqual(lint.lint(folder)[0], [])
            with open(os.path.join(folder, "palette.txt"), "a") as file:
                file.write("ramp new: 010101 020202 030303\n")
            errors, _ = lint.lint(folder)
            self.assertTrue(any("palette.gpl is not the palette's" in e for e in errors), errors)
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(sprites.main(["sprites.py", "--palette", folder]), 0)
            self.assertEqual(lint.lint(folder)[0], [])

    def test_the_palette_for_pixel_editors_names_every_colour_of_the_palette(self):
        with art() as folder:
            text = sprites.gpl_text(folder)
        self.assertTrue(text.startswith("GIMP Palette\n"))
        self.assertIn(" 16  16  16\tink\n", text)
        self.assertIn("255   0   0\tred.3\n", text)
        self.assertEqual(len([line for line in text.split("\n") if "\t" in line]), 1 + 3 + 4 + 3)

    def test_a_sprite_as_dark_as_the_floor_is_reported(self):
        errors, warnings = self.lint([
            ("floor", ["c" * 16] * 16, {"c": "dirt.1"}, "tags: ground"),
            ("lost", ["", ".dd", ".dd"], {"d": "dirt.2"}, ""),
            ("seen", ["", ".dd", ".dd"], {"d": "grey.2"}, "")])
        self.assertEqual(errors, [])
        self.assertTrue(any("lost" in w and "floor" in w for w in warnings), warnings)
        self.assertFalse(any(": seen:" in w for w in warnings), warnings)

    def test_a_cast_shadow_is_not_part_of_the_silhouette(self):
        _, warnings = self.lint([
            ("floor", ["c" * 16] * 16, {"c": "dirt.1"}, "tags: ground"),
            ("seen", ["", ".dd", ".dds", "..ss"], {"d": "grey.2", "s": "ink/40"}, "")])
        self.assertFalse(any(": seen:" in w and "silhouette" in w for w in warnings), warnings)

    def test_a_family_whose_tile_no_sprite_draws_fails(self):
        with art([("p", ["a"], GREY, "")]) as folder:
            with open(os.path.join(folder, sprites.FAMILIES), "w") as file:
                file.write("f set n p\n")
            errors, _ = lint.lint(folder)
        self.assertTrue(any("f-1-0 is p-n" in e for e in errors), errors)

    def test_a_sprite_lit_from_the_bottom_right_is_reported(self):
        _, warnings = self.lint([("s", ["000", "001", "012"], {"0": "grey.0", "1": "grey.1", "2": "grey.2"}, "")])
        self.assertTrue(any("bottom right" in w for w in warnings), warnings)


# A palette that derives ramps of five steps from a single colour (D-242).
DERIVING = PALETTE + "derive: light -50 -25 0 30 60, hue -20 -10 0 10 20, saturation 0 0 0 0 0, cool 240, warm 60\n" + \
    "ramp main: 121212 323232 525252 727272 929292\n"
MAIN = {str(i): f"main.{i}" for i in range(5)}


def hue(color):
    return colorsys.rgb_to_hls(*(c / 255 for c in color[:3]))[0] * 360


def lightness_of(color):
    return colorsys.rgb_to_hls(*(c / 255 for c in color[:3]))[1]


class DeriveTest(unittest.TestCase):
    def ramp(self, color):
        with art((), DERIVING) as folder:
            palette = sprites.load_palette(os.path.join(folder, "palette.txt"))
        return palette.steps("#" + bytes(color).hex())

    def test_a_derived_ramp_has_the_colour_at_its_unchanged_step(self):
        self.assertEqual(self.ramp((200, 120, 70))[2], (200, 120, 70))

    def test_a_derived_ramp_darkens_below_and_lightens_above_the_colour(self):
        steps = [lightness_of(c) for c in self.ramp((200, 120, 70))]
        self.assertEqual(steps, sorted(steps))
        self.assertEqual(len(set(steps)), 5)

    def test_its_shadows_turn_toward_cool_and_its_lights_toward_warm(self):
        steps = self.ramp((200, 120, 70))  # an orange, hue 23
        self.assertAlmostEqual(hue(steps[0]), 3, delta=1)    # 20 degrees on toward 240, the short way
        self.assertAlmostEqual(hue(steps[4]), 43, delta=1)   # 20 degrees toward 60

    def test_a_turn_stops_at_the_hue_it_turns_toward(self):
        steps = self.ramp((70, 100, 200))  # a blue, hue 226: 14 degrees short of 240
        self.assertAlmostEqual(hue(steps[0]), 240, delta=1)

    def test_a_grey_takes_the_hue_it_turns_toward(self):
        with art((), DERIVING.replace("saturation 0 0 0 0 0", "saturation 20 0 0 0 0")) as folder:
            palette = sprites.load_palette(os.path.join(folder, "palette.txt"))
        shadow = palette.steps("#808080")[0]
        self.assertAlmostEqual(hue(shadow), 240, delta=2)

    def test_a_swap_to_a_colour_draws_the_ramp_derived_from_it(self):
        with art([("s", ["01234"], MAIN, "swap: main=#c87846")], DERIVING) as folder:
            tiles, _, palette = sprites.compile_all(folder)
        self.assertEqual([p[:3] for p in tiles["s"][0][:5]], palette.steps("#c87846"))

    def test_a_swap_to_a_colour_needs_a_derive_in_the_palette(self):
        with art([("s", ["a"], {"a": "grey.0"}, "swap: grey=#c87846")]) as folder:
            with self.assertRaises(sprites.ArtError):
                sprites.compile_all(folder)

    def test_a_derive_without_a_value_for_each_step_is_an_error(self):
        with self.assertRaises(sprites.ArtError):
            with art((), PALETTE + "derive: light -50 0 50, hue 0 0, saturation 0 0 0, cool 240, warm 60\n"):
                pass

    def test_a_swap_to_a_ramp_that_is_swapped_in_turn_follows_on(self):
        tiles = compiled([("dot", ["a"], {"a": "dirt.0"}, "tags: layer"),
                          ("s", None, None, "from: dot[dirt=grey]\nswap: grey=red")])
        self.assertEqual(tiles["s"][0][0], (0x40, 0, 0, 255))


class LooksTest(unittest.TestCase):
    CONTENT = ('(kinds: [\n'
               '    (name: "copper-bar", weight: 1, look: ("bar", (200, 120, 70), (235, 170, 120))),\n'
               '    (name: "plain", look: ("bar", (90, 90, 90))),\n'
               '])\n')
    PALETTE = DERIVING + "ramp accent: 0a0a0a 2a2a2a 4a4a4a 6a6a6a 8a8a8a\n"
    SHAPES = [("look-bar", ["01"], {"0": "main.2", "1": "accent.2"}, "tags: layer")]

    def compile(self, shapes=SHAPES, content=CONTENT):
        with art(shapes, self.PALETTE) as folder:
            with open(os.path.join(folder, "kinds.ron"), "w") as file:
                file.write(content)
            with open(os.path.join(folder, "looks.txt"), "w") as file:
                file.write("from kinds.ron\n")
            return sprites.compile_all(folder)

    def test_a_look_draws_its_shape_in_ramps_derived_from_its_colours(self):
        tiles, found, _ = self.compile()
        self.assertEqual(tiles["copper-bar"][0][:2], [(200, 120, 70, 255), (235, 170, 120, 255)])
        self.assertIn("item", found["copper-bar"].tags)

    def test_a_look_without_an_accent_draws_the_accent_in_its_main_colour(self):
        tiles, _, _ = self.compile()
        self.assertEqual(tiles["plain"][0][:2], [(90, 90, 90, 255)] * 2)

    def test_a_sprite_of_the_things_name_wins_over_its_look(self):
        tiles, _, _ = self.compile(self.SHAPES + [("plain", ["a"], {"a": "grey.0"}, "")])
        self.assertEqual(tiles["plain"][0][0], (0x20, 0x20, 0x20, 255))

    def test_a_look_of_a_shape_no_sprite_draws_is_an_error(self):
        with self.assertRaises(sprites.ArtError):
            self.compile(content='(kinds: [(name: "odd", look: ("blob", (1, 2, 3)))])\n')

    def test_looks_read_as_a_pattern_are_drawn_by_its_sprite_at_its_size(self):
        with art(self.SHAPES, self.PALETTE) as folder:
            write_sheet(folder, "shops", "size: 32\nworkshop-bar 0 0\n  tags: layer\n",
                        cell(["0"], {"0": "main.2"}, 32, self.PALETTE))
            for name, text in (("kinds.ron", self.CONTENT), ("shops.ron", '(shops: [(name: "smithy", look: ("bar", (200, 120, 70)))])\n')):
                with open(os.path.join(folder, name), "w") as file:
                    file.write(text)
            with open(os.path.join(folder, "looks.txt"), "w") as file:
                file.write("from kinds.ron\nfrom shops.ron as workshop-{shape}\n")
            tiles, found, _ = sprites.compile_all(folder)
        self.assertEqual((len(tiles["smithy"]), tiles["smithy"][0][0]), (32, (200, 120, 70, 255)))
        self.assertNotIn("item", found["smithy"].tags)
        self.assertEqual(len(tiles["copper-bar"]), 16)

    def test_a_pattern_without_its_shape_is_an_error(self):
        with art(self.SHAPES, self.PALETTE) as folder:
            with open(os.path.join(folder, "looks.txt"), "w") as file:
                file.write("from kinds.ron as workshop\n")
            with self.assertRaises(sprites.ArtError):
                sprites.load_looks(folder)


class SpanTest(unittest.TestCase):
    """A picture of several cells, as a workshop of 3 by 3 (D-243)."""

    def sheet(self, folder, index, width=48, height=32, draw=()):
        """A sheet of 16-pixel cells, `draw` pixels (x, y, ref) on it."""
        image = [[CLEAR] * width for _ in range(height)]
        for x, y, ref in draw:
            image[y][x] = rgba(ref)
        write_sheet(folder, "s", index, image)

    def test_a_span_takes_the_pixels_of_its_cells(self):
        with art() as folder:
            self.sheet(folder, "size: 16\nbig 0 0\n  span: 2 2\nsmall 2 0\n", draw=[(17, 18, "grey.1"), (40, 4, "red.2")])
            found = sprites.load(folder)[1]
        self.assertEqual((len(found["big"].pixels[0]), len(found["big"].pixels)), (32, 32))
        self.assertEqual(found["big"].pixels[18][17], rgba("grey.1"))

    def test_a_cell_a_span_covers_cannot_be_named_again(self):
        with art() as folder:
            self.sheet(folder, "size: 16\nbig 0 0\n  span: 2 2\nsmall 1 1\n")
            with self.assertRaisesRegex(sprites.ArtError, "cell 1 1 is big's too"):
                sprites.load(folder)

    def test_a_span_past_the_sheets_edge_is_an_error(self):
        with art() as folder:
            self.sheet(folder, "size: 16\nbig 2 0\n  span: 2 1\n")
            with self.assertRaisesRegex(sprites.ArtError, "cell 3 0 is outside the sheet"):
                sprites.load(folder)

    def test_a_span_is_two_counts(self):
        with art() as folder:
            self.sheet(folder, "size: 16\nbig 0 0\n  span: 3\n")
            with self.assertRaisesRegex(sprites.ArtError, "a span is `COLUMNS ROWS`"):
                sprites.load(folder)

    def test_layers_of_another_span_are_an_error(self):
        with art() as folder:
            self.sheet(folder, "size: 16\nbig 0 0\n  span: 2 2\nsmall 2 0\n  from: big\n")
            with self.assertRaisesRegex(sprites.ArtError, "layers of sizes"):
                sprites.compile_all(folder)

    def test_a_span_is_cut_into_its_cells_tiles_across_then_down(self):
        # Cells of 32, a picture of 3 by 3: a pixel in each cell's corner,
        # a shade of grey or red for each.
        refs = ["grey.0", "grey.1", "grey.2", "red.0", "red.1", "red.2", "red.3", "dirt.0", "dirt.1"]
        draw = [((k % 3) * 32, (k // 3) * 32, ref) for k, ref in enumerate(refs)]
        with art() as folder:
            self.sheet(folder, "size: 32\nshop 0 0\n  span: 3 3\n  swap: red=grey\n", 96, 96, draw)
            drawn, _ = sprites.atlas_tiles(folder)
        self.assertNotIn("shop", drawn)
        self.assertEqual(sorted(n for n in drawn if n.startswith("shop")), [f"shop.{k}" for k in range(9)])
        self.assertEqual({len(drawn[f"shop.{k}"]) for k in range(9)}, {32})
        self.assertEqual(drawn["shop.4"][0][0], rgba("grey.1"))  # red.1, swapped
        self.assertEqual(drawn["shop.8"][0][0], rgba("dirt.1"))
        self.assertEqual(drawn["shop.2"][0][0], rgba("grey.2"))

    def test_a_look_of_a_spanned_shape_is_cut_as_its_shape(self):
        palette = PALETTE + "derive: light -40 0 40, hue 0 0 0, saturation 0 0 0, cool 235, warm 50\nramp main: 111111 222222 333333\n"
        with art((), palette) as folder:
            image = [[CLEAR] * 64 for _ in range(32)]
            image[0][32] = rgba("main.1", palette)
            write_sheet(folder, "shops", "size: 16\nworkshop-bar 0 0\n  span: 4 2\n  tags: layer\n", image)
            with open(os.path.join(folder, "shops.ron"), "w") as file:
                file.write('(shops: [(name: "smithy", look: ("bar", (200, 120, 70)))])\n')
            with open(os.path.join(folder, "looks.txt"), "w") as file:
                file.write("from shops.ron as workshop-{shape}\n")
            drawn, _ = sprites.atlas_tiles(folder)
        self.assertEqual(sorted(n for n in drawn if n.startswith("smithy")), [f"smithy.{k}" for k in range(8)])
        self.assertEqual(drawn["smithy.2"][8][8][:3], (200, 120, 70))

    def test_the_tileset_draws_the_cells_of_a_workshop_its_rules_name(self):
        sys.path.insert(0, os.path.join(ROOT, "scripts"))
        import tileset  # noqa: E402
        appearance = '(tiles: [(component: "W", field: "n", values: ["shop"])], terrain: [])'
        with art() as folder:
            self.sheet(folder, "size: 16\nshop 0 0\n  span: 2 2\n", 32, 32, [(0, 0, "grey.1")])
            tiles = tileset.art_tileset(folder, appearance, {})
        self.assertEqual([name for name, _ in tiles], ["empty", "shop.0", "shop.1", "shop.2", "shop.3"])


class ArtTest(unittest.TestCase):
    def test_the_colonys_art_compiles_and_lints_without_errors(self):
        errors, _ = lint.lint(os.path.join(ROOT, sprites.ART))
        self.assertEqual(errors, [])


class TilesetCheckTest(unittest.TestCase):
    def test_a_tileset_written_otherwise_or_missing_is_stale(self):
        sys.path.insert(0, os.path.join(ROOT, "scripts"))
        import tileset  # noqa: E402
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "t.png"), "wb") as file:
                file.write(b"png")
            with open(os.path.join(folder, "t.ron"), "w") as file:
                file.write("old")
            self.assertEqual(tileset.stale(folder, "t", b"png", "old"), [])
            self.assertEqual(tileset.stale(folder, "t", b"png", "new"), [f"{folder}/t.ron"])
            self.assertEqual(tileset.stale(folder, "u", b"png", "new"), [f"{folder}/u.png", f"{folder}/u.ron"])


class ArtTilesetTest(unittest.TestCase):
    """How scripts/tileset.py draws a game with art (D-243)."""

    APPEARANCE = ('(tiles: [(component: "A", field: "", on: "a"), (component: "B", field: "n", values: ["b", "a"])],'
                  ' terrain: [], inspect: Some((names: [(component: "C", name: "label")])))')
    SPRITES = [("a", ["1"], {"1": "grey.2"}, ""), ("b", [".1"], {"1": "grey.2"}, ""), ("label", ["1"], {"1": "red.2"}, "")]

    def tileset(self):
        sys.path.insert(0, os.path.join(ROOT, "scripts"))
        import tileset  # noqa: E402
        return tileset

    def test_only_the_tiles_its_rules_name_are_drawn_not_its_labels(self):
        with art(self.SPRITES) as folder:
            tiles = self.tileset().art_tileset(folder, self.APPEARANCE, {})
        self.assertEqual([name for name, _ in tiles], ["empty", "a", "b"])

    def test_a_tile_its_rules_name_that_no_sprite_draws_is_an_error(self):
        with art(self.SPRITES) as folder:
            with self.assertRaises(sprites.ArtError):
                self.tileset().art_tileset(folder, self.APPEARANCE.replace('"b"', '"c"'), {})

    def test_tiles_drawn_alike_share_one_cell_named_by_the_others(self):
        tileset = self.tileset()
        one, two = [[(1, 2, 3, 255)]], [[(4, 5, 6, 255)]]
        tiles = [("empty", [[(0, 0, 0, 0)]]), ("a", one), ("b", two), ("c", one)]
        self.assertEqual([(n, c) for n, _, c in tileset.shared(tiles)], [("empty", None), ("a", None), ("b", None), ("c", 1)])
        image, index = tileset.rendered("t", tiles, {}, size=1, columns=2, share=True)
        self.assertIn('(name: "c", color: (1, 2, 3, 255), cell: Some(1)),', index)
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "t.png")
            with open(path, "wb") as file:
                file.write(image)
            self.assertEqual(len(pngio.read(path)), 2)
        # Without sharing, as the other games' atlases, each has its cell.
        _, index = tileset.rendered("t", tiles, {}, size=1, columns=2)
        self.assertNotIn("cell:", index)


class PngTest(unittest.TestCase):
    def test_what_is_written_reads_back(self):
        rows = [[(x * 16, y * 16, 7, 255 - x) for x in range(5)] for y in range(3)]
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "t.png")
            pngio.write(path, rows)
            self.assertEqual(pngio.read(path), rows)


if __name__ == "__main__":
    unittest.main()
