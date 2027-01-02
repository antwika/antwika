# Pixel art as data

The colony's tiles are drawn in PNG sheets, one a family, coloured from
one shared palette of ramps, compiled into tiles, linted, and previewed in
place (D-241, D-244). `scripts/tileset.py` draws every tile of the colony's
atlas from the compiled sprites: the ground, the dwarves, the furniture
and the workshops, the trader, the goat and the trees, every thing by its
look (D-242), the interface and the font (D-243). There is no other way
to draw a colony tile.

**What lies in the world is modelled** (D-596): every sheet but the interface's, the
fog's and the font's is painted from 3D models, `data/art/models/SHEET.glb`, by
`cargo xtask art`, and the check fails if it is not. Change the model, as
[MODELS.md](MODELS.md) says; what is below of drawing pixels is for the other three.

## How it works

```
packages/games/colony/data/art/
  palette.txt        named ramps, shadow to highlight; the outline; the light;
                     how a ramp is derived from one colour
  palette.gpl        the palette for pixel editors (made from palette.txt)
  autotiles.txt      which sprites draw the renderer's masked families
  looks.txt          the content whose things and workshops are drawn by
                     their looks
  ground.png/.txt    rock, a block of 4 by 4 patterns, and flagstones, one of
                     8 by 8, as the cave's floor and the grass are; the
                     rock's faces and edges and what it casts on the ground,
                     laid over them; water and its banks (32 px)
  veins.png/.txt     the rock's veins of gold, the ore (32 px)
  cave.png/.txt      the caves' own floor (32 px)
  grass.png/.txt     grass on the surface (32 px)
  pits.png/.txt      a hole, stairs down, a puddle (32 px)
  dwarf.png/.txt     the dwarf's parts and its poses (32 px)
  furniture.png/.txt bed, table, barrel, chest (32 px)
  placed.png/.txt    furniture put to use, by shape, a tile large (32 px)
  workshops.png/.txt the workshops' shapes, and the forge, the anvil, the
                     mason's bench, the hearth, the still, the jeweller's
                     bench and the drafting table (3 by 3 cells of 32 px)
  folk.png/.txt      the trader, its stall and the goat (32 px)
  trees.png/.txt     a sapling, a young tree and a tree (32 px)
  interface.png/.txt faces, speech bubbles, a heart and the plan's marks
                     (32 px, flat)
  font.png/.txt      the readout's digits and letters (16 px, flat)
  items.png/.txt     pick, mushroom, meal, ale, key, coins, and the first
                     catalogue's other things, by name (16 px)
  ores.png/.txt      the ores' lumps and flecks, the gems, and the ores and
                     gems drawn from them (16 px)
  things.png/.txt    the shapes of things drawn by their looks (16 px)
  scene.txt          a mock colony, for the in-place preview
scripts/art/
  sprites.py         the compiler: sheets -> tiles (and an atlas); the .gpl
  lint.py            palette, sheet, family and contrast checks
  preview.py         the sheets, contact sheets, close-ups, before/after,
                     the scene
  pngio.py           PNG read and write, standard library only
  test_art.py        unittest tests of the above
```

**The palette** (`palette.txt`) is a list of ramps. Each has 3 to 5 steps
from shadow (step 0) to highlight (D-591): step 2 is its colour, step 1 that in
shade, which leans to violet, step 3 in the light, which is warm, and step 4 a
glint. Step 0 is the line about a thing of it. There are
ramps for the cave (`crag`, the rock; `flags`, the flagstones; `scree`,
the caves' floor; `turf`, grass; `pool`, water; and `stone`, worked stone), the dwarf
(`skin`, `beard`, `helm`, `tunic`, `boot`), beasts (`fleece`, `hide`), materials (`wood`, `iron`,
`copper`, `bronze`, `gold`, `tin`, `silver`, `rust`, `malachite`, `coal`,
`fire`), cloth, food, drink and plants (`red`, `green`, `linen`, `straw`,
`cap`, `stew`, `ale`, `foam`), gems (`ruby`, `emerald`, `sapphire`,
`amethyst`), and `main` and `accent`, the neutral stand-ins the shapes of
things are drawn in (below). There are two single colours: `ink`, the line below a
thing and the dark within it, a violet near-black; and `glint`. The light comes from the top left in every
sprite (`light: top-left`).

**A sheet** is a PNG of cells of one size, 16 or 32 pixels a side, a
family of sprites side by side, so that their shading and proportions can
be kept alike. Each pixel is a colour of the palette, at any opacity:
alpha 0 is clear, and a shadow is `ink` at 40% (alpha 102) stored as it
is. A pixel's colour says which step of which ramp it is, as no colour is
in the palette twice (`palette.txt` fails if one is).

Beside each sheet is its **index**, a text file of the same name
(`ores.png`, `ores.txt`): the size of its cells, and each sprite's name,
its cell by column and row (from 0, at the top left) if it has pixels of
its own, and what is not pixels:

```
# Comments are lines that start with '#'.
size: 16

olump 0 0            a sprite with the pixels of cell (0, 0)
  tags: layer        a part of other sprites, not a tile of its own
copper-ore           a sprite of layers alone, with no cell
  tags: item
  from: olump ofleck-blotch[gold=malachite] ofleck-nugget[gold=copper]
iron-ore
  tags: item
  from: olump-angular ofleck-nugget[gold=iron]
  swap: stone=rust
```

and in `ground.txt`:

```
size: 32

rim 6 5
  tags: ground
  sides: s=face-s n=edge-n e=edge-e w=edge-w
```

These are a sprite's fields, each on a line of its own, indented under
its name:

| field | meaning |
|---|---|
| `tags: ...` | `layer` (not a tile), `ground` (not checked for contrast on the ground), `overlay` (seen through, laid on the ground: not checked for that or its light), `item`, `furniture` |
| `from: A B[x=y]` | layers drawn under the cell's pixels, bottom first; each can swap ramps of its own, `B[x=y,z=w]` |
| `swap: a=b ...` | every pixel of a step of ramp `a`, in the cell and the layers, takes ramp `b`'s; the step moves to the same place along `b` if the two differ in length, and the pixel keeps its opacity. `b` may be `#rrggbb`, the ramp the palette's `derive:` makes of that colour. A swap to a ramp that is swapped in turn follows on, so a layer's `[stone=main]` and its sprite's `main=#c87846` draw the stone in the derived ramp |
| `sides: s=A n=B ...` | a tile for every set of these sides, `NAME-{sides}` in "nesw" order: the sprite with the layer of each of those sides over it, in the order given (see "Ground by its neighbours") |
| `span: C R` | the sprite's picture is `C` cells across and `R` down, its cell the top left one; the compiler cuts it into a tile for each cell, `NAME.0`, `NAME.1`, ... across then down (a workshop of 3 by 3 is `forge.0` to `forge.8`, `forge.4` its middle). Its layers span as it does; a sprite of layers alone, as a look, spans as its first layer |
| `model: NAME` | the model it is painted from, if not that of its own name |
| `figure: ...` | a creature painted in it, as `examples/tiles.rs` of `render-wgpu` tells |
| `old: NAME` | the live atlas tile it replaces, for the before/after sheet (default: its own name; `none` to leave it out) |

The loader fails a sheet that is not a whole number of cells, a cell
named outside the sheet or named twice, a drawn cell that no name points
at, a sprite with neither a cell nor layers, and a field it does not know.
A sprite's name is unique across the sheets.

**Reuse.** The ores are one lump in two shapes (`olump`,
`olump-angular`) and a few flecks (`ofleck-nugget`, `-vein`, `-crystal`,
`-blotch`, `-glint`), all drawn in `stone` and `gold`. Each ore names a
shape and a fleck and swaps the ramps: copper is malachite blotches and
copper nuggets on grey stone, tin is dark crystals on pale tin, iron is
the angular lump in rust with iron specks, silver is bright veins in dark
rock, coal is the angular lump in coal with glints. So ores differ in
shape and fleck as well as colour. Gems are one `ogem-rough` and one
`ogem-cut` cell in `ruby`, swapped to `emerald` and `sapphire`. Each pose
of the dwarf is its feet (`odwarf-feet-stand` or `-walk`) and its body
(`odwarf-front` or `-back`) with a cell of its arms and what it holds; for
the pick there is also a layer behind the head. A change to the dwarf's
face therefore shows in every pose. The ore in the rock is the rock's own
patterns with gold set in them (`veins`, `veins-b`, ... `veins-r`).

**Things by their looks** (D-242). A kind in the content
(`data/content/kinds.ron`) with `look: ("SHAPE", (R, G, B), (R, G, B))`
is drawn by the sprite `look-SHAPE` of `things.png`, its ramps `main`
and `accent` swapped for ramps derived from the look's main colour and its
accent (or its main colour, if it has none). `looks.txt` names the
content files to read; a sprite drawn by the kind's own name wins over
its look, as the 16 things approved with the style do. A line `from FILE
as PATTERN` draws that file's looks by the sprite PATTERN names instead:
the workshops (`data/content/workshops.ron`) are drawn by
`workshop-{shape}` of `workshops.png`, a picture of 3 by 3 cells cut
into nine tiles (`smelter.0` to `smelter.8`), in the same stand-in ramps, so that a workshop's shape and a thing's of the same
name (`wheel`, `stove`) differ (D-243). So a new kind
needs only a look, and a new shape one sprite, `look-{shape}`, in the
stand-in ramps. The palette's `derive:` line says how a ramp is made of a
colour, a step at a time: how far its lightness moves toward black or
white, how many degrees its hue turns toward a cool blue (the shadows) or
a warm yellow (the light), and how much saturation it gains or loses. The
colour is the step that moves none of these; a grey, with no hue to turn,
takes the hue it turns toward, so its shadows are cool too. So a thing's
shading leans as the palette's own ramps do, and its colours are all
derived from its content's: the lint still checks every colour against
the palette, the derived ramps among it.

Things of one shape differ by more than colour. Each shape names its
form: an ore's fleck (`ore-nugget`, `ore-vein`, `ore-crystal`,
`ore-glint`, the lump of `ores.png` with its fleck layer), a cut
gem's cut (`gem-cut`, `gem-step`, `gem-cabochon`), a rough one's habit
(`gem-rough`, `gem-nodule`, `gem-cube`), a stone's lump (`lump`,
`lump-angular`, mottled in its accent), and a metal's sheen, the bar's lit
top and glint in its accent. Each shape shows its top, lit from the top
left, a front a step or two darker below it, an ink outline, and a short
contact shadow to the bottom right.

**Sizes.** Tiles of 32 (dwarves, furniture, ground, the interface) are
drawn whole. Tiles of 16 (things, the font) sit in the middle of a 32
tile, as the colony draws its things (D-148). A workshop is 3 by 3 tiles
(`span: 3 3`), drawn as one picture of 96 pixels and cut into nine.

**The interface** (D-243) is flat, not oblique, so that it reads at a
glance, but in the palette's colours and outlined in ink: a face in the
top right corner of its dwarf's tile, a heart in the top left, a speech
bubble above. A mark of the plan is told by its shape (D-675): a dashed
frame and a plus over a faint blue for what is to be built, a cross in a
striped frame for what is to be taken apart, and a bracket in each corner
with strokes aslant for rock to dig; the ground still shows through.

## The style

One three-quarter top-down view: the camera about 45 degrees above, so
that everything shows its top and some of its south face. Every sprite
fits its 32 (or 16) tile, as the engine draws them.

- **Ramps.** The rock's cap takes the low steps of `crag` and its lit
  face the high ones; the flagstones (`flags`) sit between them in value,
  and the caves' floor (`scree`) is cooler and a little lighter. So the
  floor reads as walkable, and things on it still pass the lint's
  contrast check.
- **Rock** is a calm, violet cap of a few large slabs, some folded once. Where its
  south neighbour is open, `face-s` (or `face-s-b`) draws a lit front face, pleated,
  over the bottom 14 rows of the same tile, with no overlap onto the floor
  below: the walls read as ledges. `edge-n`, `-e` and `-w` draw a lit rim
  and thin sides. **Ore** is the rock with gold set into it: a cluster or
  two of nuggets in a patch of pale quartz, each nugget lit at its top
  left and sunk in a socket shadowed at its bottom right, inside its own
  tile, so that one tile of ore reads as ore; and a few nuggets in its
  face.
- **Floor** is violet-grey flagstones seen from above, cut by hand, a corner
  of some folded over a tone lighter. It has a soft
  shadow from rock to its north and west (`shade-n`, `shade-w`), as have
  the caves' floor and the grass.
- **Water** has a far bank (`bank-n`), a near lip (`lip-s`) and thin
  sides, shown only at the pool's edges.
- **Patterns.** Rock, ore, floor, the caves' floor and grass each come in
  sixteen patterns, `NAME`, `-b`, `-c`, ... `-r` (no `-e`, `-n`, `-s` or
  `-w`, which name sides), cut from one block of four tiles a side
  (D-242). The renderer lays them by each cell's place in such a block
  (D-147, the appearance's `period: 4`), so they join without a seam, and
  repeat only every 128 pixels, too far apart to read as a grid. The
  rock's slabs are of uneven size, some grainy, some cracked.
- **Furniture** shows its top, lit, and its front, a step darker. The bed
  is seen from its foot, with a low headboard.
- **Workshops** are walk-through areas of 3 by 3 tiles, every tile floor,
  the worker at the middle one: a faint worked floor under the whole
  picture (flagstones or planks, translucent, so that it sits on grass
  and on the caves' floor), the main machine at the back, larger than a
  dwarf, and a few props beside it (the forge's coal heap, quench barrel
  and tongs rack; the loom's yarn basket). The middle tile's lower half
  and the outer edge are left mostly floor, so that the worker and the
  next workshop read apart.
- **Dwarves** are pictures of those in the world, which are drawn of folded
  sheets, modelled in 3D (`MODELS.md`, D-590, D-593): a large head on a small body. Their poses face
  south; walking, a dwarf shows `dwarf-walk-n`,
  `-e` or `-w` by the way it walks (the appearance's `facing`, D-243). A
  dwarf asleep on a bed is drawn in it, `bed-sleeping` (the appearance's
  `over`).
- **The goat** faces west, and `goat-e` east as it walks; **the trader** wears a
  wide hat and a green tunic. They and the other beasts are pictures of those in
  the world.
- **Trees** are tiers of folded leaves, a bluer green than the grass, on a
  trunk, the grown tree filling its tile. They and most furniture were drawn of
  sheets by the code that draws the creatures.
- **Things** show their tops and sit on a contact shadow.
- **Shadows** are translucent ink, short, toward the bottom right. The
  lint does not count them as part of a silhouette.

The ground was laid out once by throwaway scripts, using Voronoi slabs for
the rock and the caves' floor, squares with their corners moved for the
flagstones, and folded leaves for the grass. The sheets are
the source. Nothing needs the scripts to compile, lint or preview the
art, and running them again would overwrite edits made by hand. The
sheets of the ground lay each block of patterns out whole, four by four
of the rock and eight by eight of the floors and grass (D-706), as the renderer lays them, so that a block can be drawn as one
picture and its seams seen as they will be.

## Ground by its neighbours

The renderer draws rock, ore, floor, the caves' floor, grass and pools by
their neighbours (D-147): the tile `{family}-{mask}-{variant}`, its mask
which of its four neighbours are set (north 1, east 2, south 4, west 8;
past the edge, set), its variant its place in a square of `period` tiles
a side, across and then down. What "set" means is the appearance's: for
rock and ore, rock beside it; for a pool, a pool beside it.

Rock, the floors and grass are alike whatever is beside them, and what
is beside them is laid over, a family of its own (D-706): `rim`, the
faces and edges of rock that is open, and `shade`, what rock casts on any
ground by it. So a pattern takes a cell of the atlas for each variant, and
not for each mask of each.

The art draws a tile per set of sides instead, by name: a pattern's
`sides:` makes `rim-b-ns`, the pattern `rim-b` with its north and south
sides open. `autotiles.txt` joins the two, one line a family:

```
# family  sides  draws  patterns
stone     open   -      rock rock-b rock-c rock-d
rim       open   nesw   rim rim-b rim rim-b
shade     set    nw     shade
floor     set    -      floor.0..63
```

`sides` says which neighbours give a sprite a side: `open` those not set
(rock shows its face toward the floor), `set` those set (the ground takes
a shadow from the rock). `draws` is the sides the sprites draw; a side
not drawn is left out of the name, so the ground's eastern neighbour does
not matter; with `-`, none, the family has tiles for the mask 0 alone.
`patterns` is the sprite of each variant, `period` squared of them, and
`floor.0..63` the sixty-four tiles of the picture `floor`. So `rim-11-1`,
rock with its south open in the second variant, is `rim-b-s`, and
`shade-9-0`, ground with rock to its north and west, is `shade-nw`. The
compiler and the lint fail a family whose tile no sprite draws.

## Editing a sprite in Aseprite

1. Open the sheet, say `packages/games/colony/data/art/things.png`
   (File > Open). It opens in RGB colour mode, with alpha: keep it so.
2. Load the palette: in the Palette panel's menu, Load Palette, and pick
   `palette.gpl` beside the sheet. Each colour is named as the art names
   it (`stone.2`, `ink`). Draw only in these colours: the lint fails any
   other, at its sheet, cell and pixel.
3. Show the cells: View > Grid > Grid Settings, width and height the
   sheet's `size:` (16 or 32), then View > Show > Grid. The index says
   which sprite is in which cell, by column and row from the top left;
   `python3 scripts/art/preview.py sheets` draws every sheet enlarged with
   each cell's name under it.
4. Draw. Keep each sprite inside its cell. Clear is alpha 0. A shadow is
   `ink` at 40% opacity: pick `ink` and set the colour's alpha to 102
   (Aseprite's alpha slider, or the RGBA field `26182c66`); its pixels
   are stored as they are, translucent. Don't anti-alias or blend: a
   blended pixel's colour is not the palette's (the pencil, at full
   opacity, keeps to it).
5. A sprite drawn in the stand-in ramps (`main` and `accent` in
   `things.png` and `workshops.png`, `stone` and `gold` in `ores.png`,
   `ruby` for the gems) is recoloured by its swaps: draw it in those
   ramps and its swaps take care of the rest.
6. Save as PNG (File > Export As, or Save As with a .png name; not .aseprite).
   Then look at it (step 3 of the next section).

Any pixel editor that saves 8-bit RGBA PNG and loads a .gpl palette
(GIMP, LibreSprite, Pixelorama) does as well.

## Adding a sprite

1. Pick the family's sheet, or add a family (below). Its index's header
   comment says what is drawn in it and how.
2. Draw the sprite in a free cell, or make the sheet larger by whole
   cells (Sprite > Canvas Size, to the right or the bottom, so that the
   cells already named stay where they are). Then name it in the index:
   a line `NAME COLUMN ROW`, then its `tags` and any other field,
   indented. Its name is the atlas tile it draws: the names are in
   `packages/games/colony/data/appearance.ron` and the atlas's index,
   `packages/games/colony/data/tilesets/colony.ron`. Draw the outline
   yourself, in step 0 of what it is about, and in `ink` below. Light the top and left edges with the high steps and
   shade the bottom and right with the low ones. You can also reuse a
   shape with `from:` and `swap:`, and give the sprite no cell.
3. Look at it close up, then in place, then against the live atlas's
   tile:

   ```
   python3 scripts/art/preview.py contact NAME [NAME ...]   # focus.png, 8x
   python3 scripts/art/preview.py scene                    # scene.png
   python3 scripts/art/preview.py compare                  # before-after.png
   ```

   Open the PNGs, fix the sheet, and repeat.
4. Run `python3 scripts/tileset.py`, which draws the atlas anew from the
   art, and see it in the game:

   ```
   cargo build --release -p antwika-desktop
   ./target/release/antwika-desktop --composition \
       packages/games/colony/compositions/colony.ron \
       --screenshot out.png --ticks 200 --zoom 32 --size 1280x992 [--level 1]
   ```

   The atlas is read when the game starts, so a new atlas needs no build.
   A tile is in the atlas only if a tile rule of the appearance draws
   with it: by `on`, `off`, a terrain's `tile`, an `over`'s `tile` or
   `draws`, a `facing`'s, or among its `values`, as the things' rule
   lists every thing by its kind (D-242); and every tile of the families.
   The names the inspector's labels quote are not tiles (D-243). A tile a
   rule names that no sprite draws fails `tileset.py`. A sprite in no
   rule is left out of the atlas, as are `barrel-standing`, `chest` and
   `table`, kept for when placed things are drawn whole. A name the
   appearance gives that a sprite of several cells draws brings in its
   cells' tiles, `NAME.0` and on (the workshops' `forge.0` to `forge.8`).

   **The atlas** is 32 tiles across, 1,024 pixels, and stores tiles drawn
   alike once (D-243): the floor-like families draw the same tile for
   every mask with the same north and west, so a later name of the same
   pixels has no cell of its own and its entry in the RON index names the
   cell it shares, `cell: Some(N)`. So the atlas stays under the 2,048
   pixels a side WebGL 2 promises.

   The desktop app cannot load a look viewer's snapshot: to see a later
   colony, play more ticks with `--ticks` (90,000 take about two minutes).
5. Of a modelled sheet, run `cargo xtask art` instead of drawing. Then run the lint
   and the tests (below), or `cargo xtask check-art`.

To add a colour, add it to a ramp in `palette.txt`, or add a new ramp of
3 to 5 steps, a colour that is in no other, and run `python3
scripts/art/sprites.py --palette` to write `palette.gpl` anew (the lint
fails one that is not the palette's). A sprite cannot use a colour that
is not in the palette.

## Adding a family

A family of sprites drawn at one size and seen side by side, such as the
animals or the crops, gets a sheet of its own:

1. Make a new PNG in the art folder, a whole number of cells of 16 or 32
   pixels a side, RGBA, clear (`animals.png`).
2. Write its index beside it, `animals.txt`: a header comment on what the
   family is and how it is drawn, then `size: 32`, then a sprite a line
   as above.
3. Draw, name, preview and lint as for a sprite. Every PNG in the art
   folder is a sheet and needs its index; a sheet in a subfolder is not
   read with the folder (a subfolder is art of its own, sharing its
   parent's palette, for a family drawn on trial).

## Commands

Run these from the repository root:

```
python3 scripts/art/preview.py all          # contact, ground, before-after, scene, sheets
python3 scripts/art/preview.py sheets       # each sheet as it is, enlarged, its cells named (sheets/)
python3 scripts/art/preview.py contact      # every tile, 4x, named (ground by sides aside)
python3 scripts/art/preview.py contact A B  # a few, 8x (focus.png)
python3 scripts/art/preview.py ground       # every ground tile, by its sides
python3 scripts/art/preview.py old A B      # tiles of the live atlas, 6x (old.png)
python3 scripts/art/preview.py compare      # before-after.png: the live atlas's tile and the art's
python3 scripts/art/preview.py scene        # scene.png, and scene-compare.png beside the live atlas
python3 scripts/art/sprites.py              # art.png + .ron: an atlas of the compiled tiles
python3 scripts/art/sprites.py --palette    # palette.gpl, the palette for pixel editors
python3 scripts/art/lint.py                 # errors fail; warnings are reported
python3 scripts/art/lint.py --strict        # warnings fail too
python3 scripts/art/lint.py --report        # each tile's contrast with floor and rock, and its light
python3 -m unittest discover -s scripts/art # the tests
python3 scripts/tileset.py --check          # fails if an atlas is not what tileset.py draws
cargo xtask art                             # paints the sheets from their models, and the atlas
cargo xtask check-art                       # the lint (strict), the tests, and that all is as its models
```

Images go to `$ART_OUT`. If that is not set, they go to the scratchpad
folder named in `sprites.OUT`. The contact sheets show clear pixels on a
dark checker, with a grid every 16 pixels and each tile's name in a 3×5 pixel
font. The scene (`scene.txt`) is a cave of rock, ore and flagstones, a
pool, a patch of the caves' floor, a hole and stairs, a forge, an anvil, a
mason's bench, a hearth, a bed, dwarves at each task, and things lying
about. It is drawn as the renderer draws it, by the families' masks and
variants: the floor under everything, then the ground, then the things
back to front by row. It is drawn once from the art as it is now and
once from the live atlas, so that `scene-compare.png` shows what running
`tileset.py` will change.

### What the lint checks

- **Errors**: a pixel of a sheet whose colour is not in the palette (at
  any opacity), named by its sprite, cell and place in the cell; a swap
  to a ramp that is not in the palette; a compiled opaque pixel whose
  colour is not in the palette (sprites with translucent layers are
  exempt, as blending makes new colours on purpose); a sheet that is not
  whole cells, a cell named outside its sheet or twice, a drawn cell no
  name points at, a field the index does not know; a missing layer; a
  family of `autotiles.txt` with a tile no sprite draws; a look whose
  shape no sprite draws; a swap to a colour in a palette with no
  `derive:`; a `palette.gpl` that is not what `palette.txt` makes. Each
  broken sprite is reported, not only the first.
- **Warnings**:
  - A tile (not ground, not a layer) whose silhouette contrasts too
    little with `floor`, `rock`, `cave` (the caves' lighter floor) or
    `grass`, every thing drawn by its look among them. For each pixel on
    the outer edge, the
    lint takes the larger lightness difference (CIE L\*) from the ground
    of either that pixel or the pixel just inside it, then averages
    these. So a dark outline on a dark floor counts for nothing, but a
    light body inside it does. The threshold is `MIN_CONTRAST`, 18.
  - A tile that is lighter just inside its bottom-right edges than its
    top-left ones, which means it is lit from the wrong side.

`cargo xtask check` runs the lint with `--strict`, the tests, and
`tileset.py --check` (D-241).

## How it was brought over

The ground came first (phase 1, D-241), with the first dwarves, furniture
and things the style was approved with; then every thing by its look
(phase 2, D-242), when `items16.py` went; then the workshops, the trader,
the goat, the trees, the interface and the font (phase 3, D-243), when
`colony32.py`, `items.py` and the colony's part of `tileset.py` went.
For each family, `compare` and `scene` were looked at before moving on.

Then the art moved from text grids (`*.sprites`, a character a pixel and
a key per file) to PNG sheets with text indexes (D-244), so that it can
be drawn in a pixel editor and a family seen side by side. Each sheet was
written from the sprites as they compiled, a cell for each grid, its
layers, swaps and sides kept in its index, not baked in; the atlases
`tileset.py --check` compares were byte for byte the same after, and the
grid parser went. A change to a sheet shows in `git diff` only as a
binary change: look at it with `preview.py sheets` and `compare`, and
let the lint and `tileset.py --check` say what it did.
