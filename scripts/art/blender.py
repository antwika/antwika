"""The creatures' models in Blender (D-593): opens one, shows it dressed in one set
of looks at a time, and saves it where the game's compiler finds it.

From the repository's root, with Blender 4.2 or later:

    blender --python scripts/art/blender.py -- dwarf

Then, in the 3D view, press N and pick the `Colony` tab. What is hidden is only
hidden: `Save the model` writes all of it. See scripts/art/MODELS.md.
"""
import os
import re
import subprocess
import sys

import bpy

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MODELS = os.path.join(ROOT, "packages/games/colony/data/art/models")
# What one wears when it is opened; any other look, nothing.
FIRST = {"cut": "spiky", "sex": "m", "beard": "short", "hat": "none"}


def conditions(piece):
    """When a piece is there: each look, whether it is that it is not, and what."""
    found = []
    for part in str(piece.get("when", "")).split(";"):
        match = re.fullmatch(r"\s*([\w-]+)\s*(!?=)\s*(.*?)\s*", part)
        if match:
            look, how, may = match.groups()
            found.append((look, how == "!=", [value.strip() for value in may.split("|")]))
    return found


def pieces():
    return [it for it in bpy.data.objects if it.type == "MESH"]


def looks():
    """Each look its pieces ask for, and all it may be, nothing first."""
    found = {}
    for piece in pieces():
        for look, _, may in conditions(piece):
            found.setdefault(look, {"": None}).update(dict.fromkeys(may))
    return {look: list(may) for look, may in sorted(found.items())}


def worn(scene):
    return {look: scene.get(f"look {look}", "") for look in looks()}


def dress(scene):
    """Shows the pieces that are there in the looks picked, and hides the others."""
    now = worn(scene)
    for piece in pieces():
        there = all((now.get(look, "") in may) != unless for look, unless, may in conditions(piece))
        piece.hide_set(not there)
        piece.hide_render = not there


def shapes():
    """The shape keys of its pieces (D-595), by name, each once: an eye shut, a brow."""
    found = {}
    for piece in pieces():
        keys = piece.data.shape_keys
        for key in keys.key_blocks[1:] if keys else ():
            found.setdefault(key.name, []).append(key)
    return found


def shaped(self, _context):
    """Puts the shape key a slider is of as much on, in every piece that has it."""
    for key in shapes().get(self.name, []):
        key.value = self.value


class Shape(bpy.types.PropertyGroup):
    """A slider for a shape key"""
    value: bpy.props.FloatProperty(min=0.0, max=1.0, update=shaped)


def opened(name):
    """Opens the model `name`, and nothing else."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    register()
    bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, f"{name}.glb"))
    scene = bpy.context.scene
    scene["model"] = name
    for look in looks():
        scene[f"look {look}"] = FIRST.get(look, "")
    for each in bpy.data.objects:
        if each.type == "EMPTY":
            each.empty_display_size = 0.08
        if each.get("guide"):
            each.hide_select = True
            each.display_type = "WIRE"
    # Each face as flat as the game paints it, in its own colour.
    for mesh in bpy.data.meshes:
        mesh.shade_flat()
    for material in bpy.data.materials:
        for node in material.node_tree.nodes if material.node_tree else ():
            if node.type == "BSDF_PRINCIPLED":
                material.diffuse_color = node.inputs["Base Color"].default_value
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == "VIEW_3D":
                    space.shading.color_type = "MATERIAL"
    scene.colony_shapes.clear()
    for shape in sorted(shapes()):
        scene.colony_shapes.add().name = shape
    dress(scene)


def saved(path=None):
    """Writes the whole model, hidden pieces too, as the compiler reads it."""
    path = path or os.path.join(MODELS, f"{bpy.context.scene['model']}.glb")
    # The exporter applies modifiers or keeps shape keys, not both: so what has
    # modifiers lends it a mesh with them applied. What has both keeps its keys.
    own, seen = {}, bpy.context.evaluated_depsgraph_get()
    for piece in pieces():
        if piece.modifiers and not piece.data.shape_keys:
            own[piece] = piece.data
            piece.data = bpy.data.meshes.new_from_object(piece.evaluated_get(seen), depsgraph=seen)
    try:
        exported(path)
    finally:
        for piece, mesh in own.items():
            lent, piece.data = piece.data, mesh
            bpy.data.meshes.remove(lent)
    return path


def exported(path):
    bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", export_extras=True, export_yup=True,
        use_selection=False, use_visible=False, use_renderable=False, export_apply=False,
        export_normals=False, export_texcoords=False, export_animations=False,
        export_skins=False, export_morph=True, export_morph_normal=False,
        export_cameras=False, export_lights=False,
    )


class Look(bpy.types.Operator):
    """Puts this on it, or takes it off"""
    bl_idname = "colony.look"
    bl_label = "Look"
    look: bpy.props.StringProperty()
    value: bpy.props.StringProperty()

    def execute(self, context):
        context.scene[f"look {self.look}"] = self.value
        dress(context.scene)
        return {"FINISHED"}


class Save(bpy.types.Operator):
    """Writes the model and makes the game's data of it, and says what is wrong if it
    cannot"""
    bl_idname = "colony.save"
    bl_label = "Save the model"

    def execute(self, context):
        saved()
        python = "python" if os.name == "nt" else "python3"
        made = subprocess.run([python, "-B", "scripts/art/models.py"], cwd=ROOT, capture_output=True, text=True)
        if made.returncode:
            self.report({"ERROR"}, made.stderr.strip())
            return {"CANCELLED"}
        self.report({"INFO"}, "Saved: start the game to see it")
        return {"FINISHED"}


class Panel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_colony"
    bl_label = "Colony"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Colony"

    def draw(self, context):
        now = worn(context.scene)
        self.layout.operator("colony.save")
        for look, may in looks().items():
            box = self.layout.box()
            box.label(text=look)
            row = box.grid_flow(columns=3, align=True)
            for value in may:
                button = row.operator("colony.look", text=value or "-", depress=now[look] == value)
                button.look, button.value = look, value
        if context.scene.colony_shapes:
            box = self.layout.box()
            box.label(text="shape keys")
            for shape in context.scene.colony_shapes:
                box.prop(shape, "value", text=shape.name, slider=True)


CLASSES = (Shape, Look, Save, Panel)


def register():
    for each in CLASSES:
        if not hasattr(bpy.types, each.__name__) and not each.is_registered:
            bpy.utils.register_class(each)
    bpy.types.Scene.colony_shapes = bpy.props.CollectionProperty(type=Shape)


if __name__ == "__main__":
    names = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    opened(names[0] if names else "dwarf")
