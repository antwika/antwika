"""Tests of the compiler of the creatures' models (D-593).
Run from the repository root: python3 -m unittest discover -s scripts/art"""
import json
import os
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import models  # noqa: E402

FIGURES = """(
    ramps: {
        "skin": "f7c9a0",
    },
    figures: {
        "man": (
            rest: {
                "body": (0.0, 0.0, 0.0),
                "head": (0.0, 0.0, 0.0),
            },
            pieces: [],
        ),
    },
)
"""
SKIN = {"name": "skin"}
SQUARE = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
HALVES = [0, 1, 2, 0, 2, 3]


def glb(nodes, meshes, materials=(SKIN,), wide=5123, **more):
    """A .glb of `nodes`, the first the scene's root, and of `meshes`, each its
    points, its triangles' corners, and its material."""
    buffer, views, accessors, made = b"", [], [], []
    for points, corners, material in meshes:
        for data, kind, count, shape in (
            (b"".join(struct.pack("<3f", *point) for point in points), 5126, len(points), "VEC3"),
            (struct.pack(f"<{len(corners)}{models.KINDS[wide]}", *corners), wide, len(corners), "SCALAR"),
        ):
            views.append({"buffer": 0, "byteOffset": len(buffer), "byteLength": len(data)})
            accessors.append({"bufferView": len(views) - 1, "componentType": kind, "count": count, "type": shape})
            buffer += data + b"\0" * (-len(data) % 4)
        primitive = {"attributes": {"POSITION": len(accessors) - 2}, "indices": len(accessors) - 1}
        made.append({"primitives": [primitive | ({} if material is None else {"material": material})]})
    document = {"scenes": [{"nodes": [0]}], "nodes": nodes, "meshes": made, "materials": list(materials),
                "accessors": accessors, "bufferViews": views} | more
    text = json.dumps(document).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(buffer), b"BIN\0") + buffer
    return b"glTF" + struct.pack("<2I", 2, 12 + len(body)) + body


def man(piece, **more):
    """A man of one piece, on his head."""
    nodes = [{"name": "man", "children": [1]}, {"name": "head", "children": [2]}, {"name": "hat", "mesh": 0} | piece]
    return glb(nodes, [(SQUARE, HALVES, 0)], **more)


def compiled(**files):
    with tempfile.TemporaryDirectory() as folder:
        for name, data in files.items():
            with open(os.path.join(folder, f"{name}.glb"), "wb") as file:
                file.write(data)
        figures = os.path.join(folder, "figures.ron")
        with open(figures, "w") as file:
            file.write(FIGURES)
        return models.compiled(folder, figures)


class Models(unittest.TestCase):
    def refused(self, says, **files):
        with self.assertRaisesRegex(models.ModelError, says):
            compiled(**files)

    def test_a_piece_is_on_its_joint_where_it_is_and_two_halves_are_one_face(self):
        text = compiled(man=man({"translation": [0.5, 2, 1]}))
        self.assertIn('(on: "head", at: (-8, 16, 32), sheets: [', text)
        # Its right is a model's left; up is up; a unit is sixteen pixels.
        self.assertIn("points: [(0, 0, 0), (-16, 0, 0), (-16, 0, 16), (0, 0, 16)]", text)
        self.assertIn('faces: [[0, 1, 2, 3]]), ramp: "skin")', text)

    def test_a_piece_turned_and_grown_is_as_it_is_seen(self):
        half = 0.5 ** 0.5
        text = compiled(man=man({"rotation": [0, 0, half, half], "scale": [2, 1, 1]}))
        self.assertIn("(0, 0, 32)", text)
        flat = compiled(man=man({"matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 1, 0, 1]}))
        self.assertIn("at: (0, 0, 16)", flat)

    def test_when_it_is_there_and_how_it_moves_is_what_it_says_of_itself(self):
        extras = {"when": "hat=helm | cap; cut!=bald;cloak!=", "swings": "hair", "grows": 0.07}
        text = compiled(man=man({"extras": extras}))
        self.assertIn('when: [("hat", ["helm", "cap"]), ("!cut", ["bald"]), ("!cloak", [""])]', text)
        self.assertIn('tips: "hair", grows: 0.07, sheets', text)
        self.refused("man.glb: hat: `when` is `a helm`", man=man({"extras": {"when": "a helm"}}))

    def test_a_colour_the_game_has_not_is_brought_and_one_twice_is_refused(self):
        lime = {"name": "$band|lime+.001", "pbrMetallicRoughness": {"baseColorFactor": [0.2159, 1, 0, 1]},
                "extras": {"shade": "Ragged", "glows": True}}
        text = compiled(man=man({}, materials=[lime]))
        self.assertIn('"lime": "80ff00"', text)
        self.assertIn('ramp: "$band|lime+", shade: Ragged, glows: true)', text)
        other = {"name": "lime"}
        nodes = [{"name": "man", "children": [1]}, {"name": "head", "children": [2, 3]},
                 {"name": "a", "mesh": 0}, {"name": "b", "mesh": 1}]
        meshes = [(SQUARE, HALVES, 0), (SQUARE, HALVES, 1)]
        self.refused("lime is #80ff00 in one place and #ffffff", man=glb(nodes, meshes, [lime, other]))
        self.refused("shaded `shiny`", man=man({}, materials=[{"name": "skin", "extras": {"shade": "shiny"}}]))

    def test_a_guide_is_for_the_eye_and_what_is_on_no_joint_is_refused(self):
        self.refused("it has no meshes", man=man({"extras": {"guide": True}}))
        loose = [{"name": "man", "children": [1]}, {"name": "hat", "mesh": 0}]
        self.refused("hat is on no joint", man=glb(loose, [(SQUARE, HALVES, 0)]))
        self.refused("hat is on no joint", man=glb([{"name": "hat", "mesh": 0}], [(SQUARE, HALVES, 0)]))
        tail = [{"name": "man", "children": [1]}, {"name": "tail.001", "children": [2]}, {"name": "hat", "mesh": 0}]
        self.refused("on `tail`, which is no joint of it: body, head", man=glb(tail, [(SQUARE, HALVES, 0)]))

    def test_what_cannot_be_read_says_what_to_do(self):
        self.refused("export it as glTF Binary", man=b"{}")
        self.refused("without compression", man=man({}, extensionsRequired=["KHR_draco_mesh_compression"]))
        self.refused("no creature of that name: man", cat=man({}))
        nodes = [{"name": "man", "children": [1]}, {"name": "head", "children": [2]}, {"name": "hat", "mesh": 0}]
        self.refused("no material", man=glb(nodes, [(SQUARE, HALVES, None)]))

    def test_tools_are_shapes_each_about_where_it_is_held(self):
        nodes = [{"name": "pick", "mesh": 0}]
        text = compiled(tools=glb(nodes, [(SQUARE, HALVES, 0)], wide=5125))
        self.assertIn('"pick": [\n        (form: Mesh(', text)
        nodes = [{"name": "pick", "children": [1]}, {"name": "head", "mesh": 0, "translation": [0, 1, 0]}]
        self.refused("pick: apply the location of head", tools=glb(nodes, [(SQUARE, HALVES, 0)]))

    def test_shape_keys_are_how_far_each_moves_the_points_it_does(self):
        # D-595. As Blender writes one: only the points it moves.
        data = man({"extras": {"drawn": True}})
        document, buffer = self.opened(data)
        up = struct.pack("<2H", 2, 3) + struct.pack("<6f", 0, 1, 0, 0, 1, 0)
        document["bufferViews"] += [{"buffer": 0, "byteOffset": len(buffer), "byteLength": 4},
                                    {"buffer": 0, "byteOffset": len(buffer) + 4, "byteLength": 24}]
        views = len(document["bufferViews"])
        document["accessors"].append({"componentType": 5126, "count": 4, "type": "VEC3", "sparse": {
            "count": 2, "indices": {"bufferView": views - 2, "componentType": 5123},
            "values": {"bufferView": views - 1}}})
        document["accessors"].append({"componentType": 5126, "count": 4, "type": "VEC3"})
        mesh = document["meshes"][0]
        mesh["primitives"][0]["targets"] = [{"POSITION": 2}, {"POSITION": 3}]
        self.refused("its shape keys have no names", man=self.written(document, buffer + up))
        mesh["extras"] = {"targetNames": ["up", "still"]}
        text = compiled(man=self.written(document, buffer + up))
        self.assertIn("drawn: true, sheets", text)
        # Every triangle is kept, and a key that moves nothing is none.
        self.assertIn("faces: [[0, 1, 2], [0, 2, 3]], "
                      'keys: {"up": [(2, (0, 0, 16)), (3, (0, 0, 16))]}), ramp: "skin")', text)
        # One that is drawn on but has none is kept so too.
        self.assertIn("faces: [[0, 1, 2], [0, 2, 3]]), ramp", compiled(man=data))

    def opened(self, data):
        with tempfile.NamedTemporaryFile(suffix=".glb") as file:
            file.write(data)
            file.flush()
            return models.read(file.name)

    def written(self, document, buffer):
        text = json.dumps(document).encode()
        text += b" " * (-len(text) % 4)
        body = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(buffer), b"BIN\0") + buffer
        return b"glTF" + struct.pack("<2I", 2, 12 + len(body)) + body

    def test_faces_join_only_where_they_lie_flat_and_their_outline_is_one_line(self):
        fold = [(0, 0, 0), (100, 0, 0), (100, 0, 100), (0, 0, 100), (0, 100, 100)]
        flat = [(fold[0], fold[1], fold[2]), (fold[0], fold[2], fold[3])]
        self.assertEqual(len(models.joined(flat)), 1)
        # Across a fold they are two; a line is none; a ring stays as triangles.
        self.assertEqual(len(models.joined(flat + [(fold[0], fold[3], fold[4])])), 2)
        self.assertEqual(models.joined([(fold[0], fold[1], (200, 0, 0))]), [])
        outer = [(0, 0, 0), (300, 0, 0), (300, 0, 300), (0, 0, 300)]
        inner = [(100, 0, 100), (200, 0, 100), (200, 0, 200), (100, 0, 200)]
        ring = []
        for at in range(4):
            on = (at + 1) % 4
            ring += [(outer[at], outer[on], inner[at]), (outer[on], inner[on], inner[at])]
        self.assertEqual(len(models.joined(ring)), 8)
        # A point on a straight edge is left out.
        halves = [(outer[0], (150, 0, 0), outer[3]), ((150, 0, 0), outer[1], outer[3])]
        self.assertEqual(len(models.joined(halves)[0]), 3)


class Sheets(unittest.TestCase):
    """The models of things, for the sheets (D-596)."""

    STONE = {"name": "stone+"}

    def made(self, nodes, materials=(STONE,), meshes=((SQUARE, HALVES, 0),)):
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "things.glb"), "wb") as file:
                file.write(glb(nodes, meshes, materials))
            paths = {name: os.path.join(folder, name) for name in ("palette.txt", "figures.ron")}
            with open(paths["palette.txt"], "w") as file:
                file.write("ramp stone: 000000 111111 222222\n")
            with open(paths["figures.ron"], "w") as file:
                file.write(FIGURES)
            return models.sheeted(folder, paths["palette.txt"], paths["figures.ron"])

    def test_a_root_is_a_sprite_and_what_is_under_it_its_parts(self):
        nodes = [
            {"name": "pot", "children": [1, 3, 5], "translation": [9, 0, 9], "extras": {"cells": "3 2", "wraps": True}},
            {"name": "b", "translation": [1, 0, 2], "children": [2], "extras": {"above": True, "plain": True}},
            {"name": "deep", "mesh": 0, "translation": [0, 0.5, 0], "children": [4]},
            {"name": "a", "mesh": 0, "extras": {"floats": True}},
            {"name": "out", "mesh": 0, "extras": {"guide": True}},
            {"name": "also out", "mesh": 0, "extras": {"guide": True}},
        ]
        text = self.made(nodes)
        self.assertIn('"things": {\n    "pot": (cells: (3, 2), wraps: true, parts: [', text)
        # By name; where it stands, but not where the sprite does; a mesh within
        # another as far from it as it is.
        first, second = text.split("        (at: ")[1:]
        self.assertTrue(first.startswith("(0, 0, 0), floats: true, coats: ["))
        self.assertTrue(second.startswith("(-16, 32, 0), above: true, plain: true, coats: ["))
        self.assertIn("points: [(0, 0, 8), (-16, 0, 8)", second)
        self.assertEqual(text.count("(form: "), 2)

    def test_it_is_in_the_palettes_colours_as_clear_as_they_are(self):
        pot = [{"name": "pot", "mesh": 0}]
        glass = self.STONE | {"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 0.4]}}
        self.assertIn('ramp: "stone+", clear: 102)', self.made(pot, [glass]))
        for wrong, says in (
            (lambda: self.made(pot, [{"name": "lime"}]), "pot: the palette has no ramp lime"),
            (lambda: self.made([pot[0] | {"extras": {"cells": "3"}}]), "`cells` is how many"),
            (lambda: self.made([{"name": "x", "children": [1]}, {"name": "y", "mesh": 0}], [{}]), "x: "),
        ):
            with self.assertRaisesRegex(models.ModelError, says):
                wrong()


if __name__ == "__main__":
    unittest.main()
