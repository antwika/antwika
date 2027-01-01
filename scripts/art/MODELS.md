# Modelling the creatures

The creatures and the things they hold are ordinary 3D models (D-593). Each is a
glTF file in `packages/games/colony/data/art/models/`, which Blender and most other
3D programs open: `dwarf.glb`, `child.glb`, `goat.glb`, `stalker.glb`,
`tortoise.glb`, `troll.glb`, and `tools.glb`, the things held. The game paints them
as small pixel pictures, from eight sides and in every movement, so one hat modelled
once is on every dwarf, in all it does.

## With Blender

Blender 4.2 or later, from the repository's root:

```
blender --python scripts/art/blender.py -- dwarf
```

Press N in the 3D view and pick the `Colony` tab. It has a button for each look a
piece asks for: pick `helm` under `hat`, and the helmet is on it. What is hidden is
still there. `Save the model` writes the file and makes the game's data of it; if the
game cannot use something, it says what. Then start the game, or draw a picture:

```
cargo run --release -p antwika-render-wgpu --example figures -- \
    out.png dwarf hat=helm hair=rust beard=long right=pick
```

With another program: open the `.glb`, export it under the same name as glTF Binary,
with custom properties ("extras") and without compression, and run
`python3 scripts/art/models.py`.

Commit the `.glb` and `data/models.ron` together. A check fails if they do not go
with each other.

## The style

- **Flat pieces.** As if cut of paper: flat, with a sharp fold here and there. A
  face is one tone all over, so a soft curve of many small faces turns to noise.
- **Large shapes.** A dwarf is some twenty-five pixels high. What is thinner than
  about 0.06 units, a pixel, comes and goes as it turns.
- **Overlap.** Leaves laid over one another, each a little farther out than the next,
  and nothing cutting through.
- **Look at the picture**, not only at the model: only it tells what is seen.

## How a model is laid out

- **Size and way.** A unit, a metre in Blender, is sixteen pixels. It stands at the
  origin and looks along Blender's -Y (glTF's +Z).
- **Joints** are the empties: `body`, `head`, `hand-right`, and so on. Each piece is
  the child of one and moves with it. Do not rename them: the movements are by their
  names. Moving one in the model moves what hangs on it in the model only.
- **Pieces** are the meshes. Their names are for you, but must differ. Modifiers are
  applied as it is saved.
- **Guides**, the arms and legs in wire, show where limbs go. The game draws those
  itself, from `figures.ron`, and does not read them here.
- **The eyes**, brows, cheeks and mouth are pieces of the head like any other, but
  `drawn` (below) and with shape keys.
- **Things held** in `tools.glb` are each a mesh of its own about the hand, which is
  at the origin: its haft along up, its edge ahead. Apply its location (Ctrl+A).

A piece's custom properties (Object Properties > Custom Properties):

| property | meaning | example |
|---|---|---|
| `when` | the looks it is there in; without it, always. `\|` is or, `;` is and, `!=` is not, and nothing after it means no such look | `hat=helm\|cap; cut!=bald` |
| `swings` | the movement it swings by, about its own origin | `hair`, `cloak` |
| `drawn` | it is drawn on what is behind it, as an eye is: see below | `true` |
| `grows` | how much larger it is for each step a pack is fuller | `0.07` |

**Drawn pieces** are of two or three pixels, so the game fits each to whole pixels
and paints it flat, over the hair too. Seen from before, an eye is two pixels wide and
four high, and each pixel takes the colour at its middle: what lies there counts, and
the rest shows only close up. They are seen from their front alone: if one is missing
in the game, turn its faces round (Mesh > Normals > Flip). One lower than half a pixel
is drawn only close up, as the brows are at rest.

**Shape keys** (Object Data Properties > Shape Keys) are how a piece changes shape.
The `Colony` tab has a slider for each. To change how a shut eye looks, pick `shut` on
`eye right`, edit the mesh, and do the same on `eye left`. Those the game knows:

| key | when |
|---|---|
| `shut` | asleep, dead, or blinking |
| `glad`, `tired`, `worried`, `smile` | by its mood |
| `angry` | fighting |
| `look-left`, `look-right`, `look-up`, `look-down` | as a movement says; one who stands looks left now and then |

Any piece may have shape keys, a belly as well as an eye, and any name will do. What
puts one on is in `figures.ron`: `poses` by a look, or `shapes` among the keys of a
movement, from 0 to 1, eased between. A piece with shape keys cannot have modifiers
too: apply them first.

**Colours** are the materials, by their names. The game makes a colour's shadows and
its light itself.

- `skin`, `wood`, `gold`: a colour of the game's, listed under `ramps` in
  `packages/games/colony/data/figures.ron`. Changing the material's colour changes
  nothing; change it there.
- `$hair`, `$tunic`, `$metal`: a look's colour, different for each dwarf. `$helmet|helm`
  is that of `helmet`, or `helm` if it has none.
- `-` or `+` after a name, once or more: darker or lighter.
- Any other name is a new colour, the material's own base colour.

A material's custom properties: `shade`, `even` for what the light does not shade, a
face, or `ragged` for a beard, dark at its lower edge; and `glows`, for a flame.

## Things, furniture, workshops, ground

All else in the world is modelled too (D-596), a file for each sheet of the game's art:
`things.glb`, `items.glb`, `ores.glb`, `furniture.glb`, `placed.glb`, `trees.glb`,
`workshops.glb`, `folk.glb` (the trader's stall), `pits.glb`, `walls.glb`, `ground.glb`,
`cave.glb`, `grass.glb`, `veins.glb`. Open one as a creature:

```
blender --python scripts/art/blender.py -- workshops
```

and when it is saved, paint the sheets and the atlas:

```
cargo xtask art
```

- **A sprite** is an empty of its name, as in `data/art/SHEET.txt`; where it stands
  among the others does not matter. What is under it, each mesh or empty, is a thing
  in the picture, painted with its own line and shadow, the farther behind the nearer.
- **Where.** The sprite's empty is the middle of the ground it is on. What stands in a
  cell alone stands a little nearer than that. A tile is 2 units, and a thing that lies
  about 1, its cell being 16 pixels.
- **Colours** are ramps of the palette (`data/art/palette.txt`) by name, `-` and `+` a
  step down or up; `main` and `accent` are the two colours of a thing's look; `ink`,
  and `glint`. A material's alpha is how much is seen of it, if `plain`.
- The materials' `shade` `even` keeps one tone, whatever the light, and is never lost,
  were it but a pixel.

| property, of a thing | meaning |
|---|---|
| `above` | it is seen from straight above, as what lies does; without it, from before, as creatures are |
| `plain` | it is painted to the pixel, with no line: ground, floors, water |
| `floats` | it casts no shadow |

| property, of a sprite | meaning |
|---|---|
| `cells` | how many cells across and down its picture takes: `3 3` of a workshop, `4 4` of a block of ground |
| `wraps` | what reaches over its edge comes in at the other, as ground that repeats does |

A new sprite needs a line in the sheet's `.txt`, with a free cell. The dwarf's poses,
the beasts and sleepers in beds are painted from the creatures' models, by the line
`figure:` there. The interface, the fog and the font are drawn, not modelled.

## The isometric view

The same models are painted once more as that view has them (D-597), turned an eighth
and from higher up, by `cargo xtask art`. What is made to be seen from straight above
may look flat from there: give it a second model named as it is with ` iso` after, as
`bed iso`, which is used for that view alone.

## What is not here

The movements, when a garment makes which look, and the lengths of arms and legs are
in `packages/games/colony/data/figures.ron`, as text. A new creature needs its joints
and movements there first; a new garment, a line under `wears`.
