"""Tests of the tiles of the isometric view (D-597).
Run from the repository root: python3 -m unittest discover -s scripts/art"""
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import isometric  # noqa: E402
import tileset  # noqa: E402

CLEAR, RED = (0, 0, 0, 0), (200, 0, 0, 255)


class Isometric(unittest.TestCase):
    def test_a_picture_is_as_much_of_it_as_is_filled(self):
        picture = [[CLEAR] * 5 for _ in range(4)]
        picture[1][2] = picture[3][3] = RED
        self.assertEqual(isometric.trimmed(picture), ([[RED, CLEAR], [CLEAR, CLEAR], [CLEAR, RED]], 2, 1))
        self.assertIsNone(isometric.trimmed([[CLEAR]]))

    def test_pictures_go_side_by_side_and_over_each_other_nowhere(self):
        pictures = {nth: [[RED] * (100 + nth)] * (10 + nth % 7) for nth in range(60)}
        places, high = isometric.shelved(pictures, 32)
        filled = set()
        for nth, (x, y) in places.items():
            self.assertTrue(x + len(pictures[nth][0]) <= isometric.WIDE and 32 <= y and y + len(pictures[nth]) <= high)
            corners = {(x + dx, y) for dx in range(len(pictures[nth][0]))}
            self.assertFalse(corners & filled)
            filled |= corners

    def test_a_picture_is_kept_once(self):
        cells = isometric.Cells()
        self.assertEqual([cells.number([[RED]]), cells.number([[CLEAR]]), cells.number([[RED]])], [0, 1, 0])

    def test_the_colonys_tiles_are_told_of_and_within_what_a_browser_has(self):
        with open(f"{isometric.OUT}/{isometric.NAME}.ron") as file:
            text = file.read()
        told = dict(re.findall(r"(?m)^        \d+: \((.*)\), // (\S+)$", text))
        named = {name: fields for fields, name in told.items()}
        self.assertTrue(any(name.startswith("stone-") and "face" in fields for name, fields in named.items()))
        with open(f"{isometric.OUT}/{isometric.NAME}.png", "rb") as file:
            size = file.read(24)[16:]
        self.assertTrue(int.from_bytes(size[:4], "big") <= 2048 >= int.from_bytes(size[4:], "big"))

    def test_pieces_of_two_workshops_alike_from_above_are_two(self):
        # What stands on them is not seen on that tile from above.
        tile = [[RED]]
        made = tileset.shared([("a.4", tile), ("b.4", tile), ("c", tile), ("d", tile)])
        self.assertEqual([cell for *_, cell in made], [None, None, None, 2])


if __name__ == "__main__":
    unittest.main()
