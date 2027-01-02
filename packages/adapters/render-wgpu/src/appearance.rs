//! How a game's entities look: the appearance file.

use crate::tongue::{first, last, told};
use serde::Deserialize;

/// One rule: entities with `component` are drawn with `off` while
/// `field` is zero and `on` otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TileRule {
    /// The component that selects the rule.
    pub component: String,
    /// The field whose level picks the tile; empty for a marker, which is
    /// always drawn with `on`.
    pub field: String,
    /// The tile while the field is zero.
    #[serde(default)]
    pub off: String,
    /// The tile otherwise.
    #[serde(default)]
    pub on: String,
    /// The tile for each value of the field, in place of `off` and `on`:
    /// value 0 draws the first, and values past the end the last. Only in
    /// a dynamic appearance.
    #[serde(default)]
    pub values: Vec<String>,
    /// A group of the tileset to take `values` from, instead of listing
    /// them.
    #[serde(default)]
    pub group: String,
    /// Tiles across and down the entity covers, from its position; only
    /// in a dynamic appearance. One tile if unset.
    #[serde(default)]
    pub size: Option<(u32, u32)>,
    /// Whether its `size` is one picture, centred on the entity's tile:
    /// each tile `{name}` it would draw is drawn as the pieces
    /// `{name}.0`, `{name}.1` … of the tileset, row by row (D-292).
    #[serde(default)]
    pub pieces: bool,
    /// Whether a marker is drawn by its neighbours (D-241), as an
    /// autotiled terrain rule is (D-147): with the tile
    /// `{on}-{mask}-{variant}`, its mask which of its four neighbours,
    /// north 1, east 2, south 4, west 8, another entity of the rule
    /// covers on the level shown, past the edge set, and, if the tileset
    /// has such tiles, those at its corners, north-east 16, south-east 32,
    /// south-west 64, north-west 128, each only with both its sides
    /// (D-599); its variant its
    /// place in a square of `period` tiles. Only in a dynamic appearance.
    #[serde(default)]
    pub autotile: bool,
    /// Tiles a side of the square its variants repeat in; one if 0.
    #[serde(default)]
    pub period: u32,
    /// The entity its `field` is read from, if not its own (D-373): its
    /// component's entity field `field` names, read in that entity's
    /// `component`; an entity without it, or gone, is not drawn by the
    /// rule. A bubble so shows what is said of.
    #[serde(default)]
    pub through: Option<Through>,
    /// Drawn where another entity is, its component's entity field
    /// `field` names, `up` thirty-seconds of a tile above it (D-374): a
    /// bubble over its speaker as it walks, a sign over the bubble. Not
    /// drawn while that one is gone or on another level.
    #[serde(default)]
    pub follow: Option<Follow>,
    /// Drawn only while its component's `field` is one of `values`
    /// (D-374): a rule for one topic of what is said.
    #[serde(default)]
    pub only: Option<Only>,
    /// Its value read by its sign (D-374): below nothing the first of its
    /// `values`, nothing the second, above it the third.
    #[serde(default)]
    pub sign: bool,
    /// Its tile's picture fitted into a box (D-375): a thing's picture in a
    /// bubble, small ones as they are, large ones made smaller.
    #[serde(default)]
    pub fit: Option<Fit>,
    /// With `autotile`, the components of other rules whose entities
    /// count as its own neighbours too (D-350): a wall runs into a door
    /// beside it as into another wall.
    #[serde(default)]
    pub joins: Vec<String>,
    /// Components whose entities this rule does not draw, though they
    /// have its own (D-243): a goat has a mind, but is drawn as a goat
    /// and not as a dwarf as well.
    #[serde(default)]
    pub without: Vec<String>,
    /// Tiles drawn in place of this rule's where its entity lies on one
    /// that another rule draws (D-243), as a dwarf asleep on a bed is
    /// drawn in it. Only in a dynamic appearance.
    #[serde(default)]
    pub over: Vec<Over>,
    /// Tiles drawn in place of this rule's while its entity walks, by the
    /// way it walks (D-243). Only in a dynamic appearance.
    #[serde(default)]
    pub facing: Option<Facing>,
    /// A tile its entity is drawn with on the level below its own, where
    /// it reaches down to, as a stair's foot is (D-419); none if empty.
    /// Only in a dynamic appearance.
    #[serde(default)]
    pub below: String,
    /// Looks its entities differ by (D-419): each drawn with its tiles'
    /// names and one of these suffixes, picked by a field. Only in a
    /// dynamic appearance.
    #[serde(default)]
    pub variety: Option<Variety>,
    /// Drawn with another tile while its entity's `field` of `component`
    /// is set, whatever its own field and pose say (D-491): a dwarf
    /// asleep, however it fell asleep. Only in a dynamic appearance.
    #[serde(default)]
    pub while_set: Option<WhileSet>,
    /// Drawn with another tile once what its component's entity field
    /// `field` names is gone (D-491): a bubble about a thing since eaten
    /// is one of talk, not an empty frame.
    #[serde(default)]
    pub gone: Option<Gone>,
    /// With `autotile`, a component with a chunk's bits whose set tiles
    /// count as its neighbours too (D-505): a door in a wall of rock turns
    /// by the rock as by a wall built.
    #[serde(default)]
    pub ground: String,
    /// Turned towards what stands beside it (D-505): drawn with its tile's
    /// name and `-n`, `-e`, `-s` or `-w`, where the tileset has it, by the
    /// side the first of these is on. Only in a dynamic appearance.
    #[serde(default)]
    pub toward: Option<Toward>,
    /// The creatures of pieces its entities are drawn as (D-559), by its
    /// value, the last for all above, in place of its tiles: figures of the
    /// appearance's `figures`. Its tiles are still drawn where it has another
    /// `over` another rule's. Only in a dynamic appearance.
    #[serde(default)]
    pub figures: Vec<String>,
    /// Whether a creature of pieces on one of its tiles is behind what is
    /// solid there, from the waist down (D-561): furniture walked through.
    #[serde(default)]
    pub behind: bool,
}

/// What a rule's entities turn towards (D-505): those with one of `values`
/// in `field` of `component`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Toward {
    /// The component of what they turn towards.
    pub component: String,
    /// Its field.
    pub field: String,
    /// What the field is, one of these.
    pub values: Vec<u32>,
}

/// What a rule draws while a field of its entity is set (D-491).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct WhileSet {
    /// The component with the field.
    pub component: String,
    /// The field.
    pub field: String,
    /// The tile drawn while it is set.
    pub tile: String,
}

/// What a rule draws once an entity it names is gone (D-491).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Gone {
    /// The entity field of the rule's own component.
    pub field: String,
    /// The tile drawn once that entity is gone.
    pub tile: String,
}

/// Looks a rule's entities differ by (D-419): the suffix of the field
/// `field` of `component` by its value, round the list, put after each
/// tile's name; a name with it that the tileset lacks is drawn as it is.
/// The first suffix is mostly empty: the tile as named.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Variety {
    /// The component with the field.
    pub component: String,
    /// The field whose value picks the suffix.
    pub field: String,
    /// The suffixes, in order.
    pub suffixes: Vec<String>,
    /// Looks they differ by besides (D-469): their suffix after this
    /// one's.
    #[serde(default)]
    pub then: Option<Box<Variety>>,
}

/// A tile drawn in place of a rule's where its entity lies on another
/// rule's (D-243).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Over {
    /// The rule's tile it is drawn in place of.
    pub tile: String,
    /// The component of the first rule that selects it whose entity it
    /// must lie on.
    pub rule: String,
    /// The tile drawn instead, over the other rule's.
    pub draws: String,
}

/// Where a rule draws its entity (D-374): at the entity its component's
/// entity field `field` names, `up` thirty-seconds of a tile above.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Follow {
    /// The entity field of the rule's own component.
    pub field: String,
    /// The thirty-seconds of a tile above it.
    #[serde(default)]
    pub up: u32,
    /// Of the entities drawn over one by rules giving this, only the one
    /// this field of its component is the highest in, if given (D-375): of
    /// what a speaker said, only the latest.
    #[serde(default)]
    pub newest: String,
}

/// A box a rule's tile is fitted into (D-375), in thirty-seconds of a tile:
/// as wide and high as `size` at most, its middle at `x` and `y` from the
/// corner the tile is drawn at; a picture is never drawn larger than it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Fit {
    /// The most width and height.
    pub size: u32,
    /// Where its middle is, across and down.
    pub x: u32,
    pub y: u32,
}

/// When a rule draws (D-374): while its component's `field` is one of
/// `values`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Only {
    /// The field of the rule's own component.
    pub field: String,
    /// The values it draws for.
    pub values: Vec<u32>,
}

/// Where a rule reads its field (D-373): through its component's entity
/// field `field`, in the `component` of the entity that names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Through {
    /// The entity field of the rule's own component.
    pub field: String,
    /// The component of the entity it names, whose field the rule reads.
    pub component: String,
}

/// The tiles drawn while an entity walks north, east, south or west, in
/// place of its rule's (D-243); still, it shows its rule's own, which
/// faces south. One left empty is its rule's own. With a `pose`, it is
/// drawn walking until that field is set, even standing (D-416).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Facing {
    /// Walking up the screen: its back.
    #[serde(default)]
    pub north: String,
    /// Walking right.
    #[serde(default)]
    pub east: String,
    /// Walking left.
    #[serde(default)]
    pub west: String,
    /// Walking down the screen.
    #[serde(default)]
    pub south: String,
    /// A field of the rule's component, set once it has come to where it
    /// is going (a dwarf's `working`): until then it is drawn walking, so
    /// that it shows what it does only there (D-416). None: standing, it
    /// shows its rule's own tile.
    #[serde(default)]
    pub pose: String,
    /// The component and field that say till what tick it is to stand
    /// where it is (D-476), a dwarf's `hold`: given a new one, it hops
    /// once, as soon as it stands still.
    #[serde(default)]
    pub hop: Option<(String, String)>,
}

/// Ground drawn from bits (D-84): every entity with `component`, which has
/// a chunk's `cx`, `cy` and `z` and its sixteen rows from `row0` on, is
/// drawn with `tile` on each tile whose bit is set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct TerrainRule {
    /// The component with the bits.
    pub component: String,
    /// The tile a set bit is drawn with; with `autotile`, the start of
    /// the names of its tiles.
    pub tile: String,
    /// Whether a tile is drawn by its neighbours (D-147): the tile named
    /// `{tile}-{mask}-{variant}`, its mask the neighbours set, north 1,
    /// east 2, south 4, west 8, in `joins`' bits, or the rule's own; past
    /// the edge, set. Its variant is its place in a square of `period`
    /// tiles a side, across and then down, so that a pattern `period`
    /// tiles wide joins up. A family alike whatever is beside it has tiles
    /// of the mask 0 alone (D-706).
    #[serde(default)]
    pub autotile: bool,
    /// The component whose bits set the mask, if not this rule's.
    #[serde(default)]
    pub joins: String,
    /// Tiles a side of the square its variants repeat in; one if 0.
    #[serde(default)]
    pub period: u32,
    /// Whether it is drawn on the tiles whose bits are not set, in place of
    /// those whose are (D-706): what rock casts on the ground beside it.
    #[serde(default)]
    pub beside: bool,
}

/// A floor drawn on every tile of the level shown, under all else
/// (D-147): the tile `{tile}-{mask}-{variant}`, its mask the neighbours
/// set in `joins`' bits, as an autotiled terrain rule's; on the surface,
/// level 0, `{surface}-{mask}-{variant}` if it says (D-150).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct FloorRule {
    /// The start of the names of its tiles.
    pub tile: String,
    /// The component whose bits set the mask.
    pub joins: String,
    /// Tiles a side of the square its variants repeat in; one if 0.
    #[serde(default)]
    pub period: u32,
    /// The start of the names of the tiles drawn instead on level 0, the
    /// surface, if it is drawn otherwise (D-150).
    #[serde(default)]
    pub surface: Option<String>,
}

/// Fog over what is not known (D-293): on every tile whose bit in
/// `component`'s chunks is not set, over all else, the tile
/// `{tile}-{mask}-{variant}`, its mask its neighbours under fog too, as
/// an autotiled terrain rule's. A level with none of its chunks is all
/// fog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct FogRule {
    /// The start of the names of its tiles.
    pub tile: String,
    /// The component whose bits say what is known.
    pub component: String,
    /// Tiles a side of the square its variants repeat in; one if 0.
    #[serde(default)]
    pub period: u32,
}

/// A component field that names a signal's source.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct SourceField {
    /// The component.
    pub component: String,
    /// Its entity field.
    pub field: String,
}

/// How wires are drawn: from every source field's entity to the entity
/// holding the field.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct WireRule {
    /// The fields that name sources.
    pub sources: Vec<SourceField>,
    /// The tile while the source is low.
    pub off: String,
    /// The tile while it is high.
    pub on: String,
}

/// How a character sheet shows what an entity is (D-93): what a click
/// can pick, how things are named, and the sheet's sections.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Inspect {
    /// The components that make an entity worth picking.
    pub select: Vec<String>,
    /// How entities are named: the first that fits names it.
    #[serde(default)]
    pub names: Vec<Naming>,
    /// The sheet, section by section.
    pub sections: Vec<Section>,
    /// How things hang from one another, for parts and what is held.
    #[serde(default)]
    pub links: Links,
    /// How many things one entity is, when it stands for many, as a
    /// stack does (D-106); one each, if none.
    #[serde(default)]
    pub count: Option<Counting>,
    /// What a glance at one shows, under the cursor (D-146).
    #[serde(default)]
    pub brief: Vec<Row>,
    /// Sheets for other things, each for what it selects, tried in turn
    /// after the first (D-146).
    #[serde(default)]
    pub sheets: Vec<Sheet>,
    /// Where a thing's kind is described, for rows read from it (D-146).
    #[serde(default)]
    pub kinds: Option<Kinds>,
    /// Lists of the world, each opened by a key (D-146).
    #[serde(default)]
    pub boards: Vec<Board>,
    /// Maps over the ground a key shows, each tile tinted by a value
    /// (D-420).
    #[serde(default)]
    pub heats: Vec<Heat>,
    /// The key that shows the bar's figures over time, as graphs, if any
    /// (D-420).
    #[serde(default)]
    pub graphs: String,
    /// How full a thing carried is, its component and its field, in
    /// hundredths, said after it where a sheet lists it held or worn
    /// (D-424).
    #[serde(default)]
    pub fill: Option<(String, String)>,
    /// The places of what a thing carries, drawn as boxes beside its
    /// sheet (D-427): if set, its parts with `hand` hold a thing each,
    /// and what it wears with `capacity` holds as many as that field says.
    #[serde(default)]
    pub inventory: Option<Inventory>,
    /// What a thing at work makes, drawn beside its sheet as what goes in
    /// and what comes out (D-442).
    #[serde(default)]
    pub making: Option<Making>,
    /// What lights the world below a level, and how dark it is where no
    /// light reaches (D-427).
    #[serde(default)]
    pub lighting: Option<Lighting>,
    /// What the ground under the pointer is called, where nothing else is
    /// (D-424).
    #[serde(default)]
    pub ground: Option<GroundNaming>,
    /// What the bar along the top counts (D-146).
    #[serde(default)]
    pub status: Vec<Stat>,
    /// The season, told in that bar (D-662): a component, its field, and what it
    /// is called for each value.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub season: Option<(String, String, Vec<String>)>,
    /// Where what is picked is headed, marked on the map (D-291).
    #[serde(default)]
    pub aim: Option<Aim>,
    /// The ties drawn between two entities on the map (D-467).
    #[serde(default)]
    pub ties: Vec<Tie>,
    /// What is worth an alert, and how the world is told of as live
    /// television (D-540, D-541), if it is.
    #[serde(default)]
    pub broadcast: Option<Broadcast>,
}

/// A tie between two entities (D-467): a dotted line in `color` from
/// each entity whose component and field `when` names has one of its
/// values to what its field `toward` names, or to who carries that, and
/// the thing named drawn sliding along the line to it. A deal, the buyer
/// tied to its seller while it goes on, the ware on its way.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Tie {
    /// The component, its field, and the values of it that tie.
    pub when: (String, String, Vec<u32>),
    /// The field of the component that names the thing it is tied by.
    pub toward: String,
    /// The line's colour.
    pub color: (u8, u8, u8),
}

/// What lights the world (D-427): the component and field of a light's
/// radius, in tiles; the levels deeper than `below` are dark where no
/// light reaches, `dark` of opaque at most.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Lighting {
    pub component: String,
    pub radius: String,
    pub below: i32,
    pub dark: u8,
    /// The field a light burns while it has any of, if it burns (D-428):
    /// out of it, it gives none.
    #[serde(default)]
    pub fuel: String,
}

/// What a thing at work makes (D-442): while the field `task` of the
/// component `when` is one of `tasks`, the recipe its field `recipe` names,
/// the entity of the component `of` whose field `number` is that; what it
/// `takes` and `makes`, each a field of the kind and one of how many, none
/// where it is none; the component and field whose value a kind is drawn
/// by, as a thing of it is; and how far along it is, a component's
/// `progress` of its `needs`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Making {
    pub when: (String, String, Vec<u32>),
    pub recipe: String,
    pub of: (String, String),
    pub takes: Vec<(String, String)>,
    pub makes: Vec<(String, String)>,
    pub kind: (String, String),
    #[serde(default)]
    pub progress: Option<(String, String, String)>,
    /// Work with no recipe, of which how far along it is alone is shown
    /// (D-477).
    #[serde(default)]
    pub jobs: Vec<Job>,
}

/// Work with no recipe (D-477): the task it is, what it is called, and
/// how far along it is, a component's `progress` of its `needs`; it is
/// worked at while it needs any.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Job {
    pub task: u32,
    #[serde(deserialize_with = "told")]
    pub title: String,
    pub progress: (String, String, String),
    /// Only while a component's field is this, a step of the work.
    #[serde(default)]
    pub when: Option<(String, String, u32)>,
    /// Read of what a component's field names, not of the worker: the
    /// thing it works on, as a cask it fills.
    #[serde(default)]
    pub through: Option<(String, String)>,
}

/// What an inventory reads (D-427): the component its parts that hold a
/// thing each have, and the component and field of what it wears that
/// says how many things it holds.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Inventory {
    pub hand: String,
    pub capacity: (String, String),
}

/// Where a thing is headed: the tile `x`, `y` on level `z` of its
/// `component`, while its field `set` is (D-291).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Aim {
    /// The component.
    pub component: String,
    /// The field that says it is headed there.
    pub set: String,
    /// The entity it is headed for, if a field names one: its component
    /// and the field (D-466). One that moves is pointed at where it is
    /// drawn as it moves, not at the tile it was on.
    #[serde(default)]
    pub toward: Option<(String, String)>,
}

/// A sheet for what has one of `select`: its sections, and what a
/// glance shows (D-146).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Sheet {
    /// The components that make an entity this sheet's.
    pub select: Vec<String>,
    /// Its sections.
    #[serde(default)]
    pub sections: Vec<Section>,
    /// What a glance shows.
    #[serde(default)]
    pub brief: Vec<Row>,
    /// How many tiles each way round its place a click finds it, as a
    /// workshop three by three is found from any of its tiles (D-292).
    #[serde(default)]
    pub span: u32,
}

/// How a thing's kind is found: its `component`'s field `field` is the
/// number of the entity whose `kind`'s field `number` is that (D-146).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Kinds {
    /// The thing's component.
    pub component: String,
    /// Its field naming its kind's number.
    pub field: String,
    /// The kind entities' component.
    pub kind: String,
    /// Its field with the kind's number.
    pub number: String,
}

/// A list of the world, opened by `key` (D-146): each entity with
/// `select`, by name if `own`, then `columns`; in `order` if given, those
/// `skip` names left out, at most `last` if not 0. A line leads to the
/// entity, or, not `own`, to the first entity it names.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Board {
    /// Its title.
    #[serde(deserialize_with = "told")]
    pub title: String,
    /// The key that opens it.
    pub key: String,
    /// The component of what it lists.
    pub select: String,
    /// What each line shows.
    pub columns: Vec<Row>,
    /// Whether each line starts with the entity's name.
    #[serde(default)]
    pub own: bool,
    /// How it is ordered, if not by slot.
    #[serde(default)]
    pub order: Option<Order>,
    /// What it leaves out.
    #[serde(default)]
    pub skip: Vec<Skip>,
    /// How many lines at most; all if 0.
    #[serde(default)]
    pub last: usize,
    /// What it sums its entities by, a line for each value, if anything
    /// (D-420).
    #[serde(default)]
    pub group: Option<Group>,
}

/// What a board sums its entities by (D-420): a line for each value of
/// its component's `field`, named as the appearance names that field, and
/// the sum of `count` over them, or how many there are if `count` is
/// empty; the most first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Group {
    /// The field whose value groups them.
    pub field: String,
    /// The field summed; empty, each counts one.
    #[serde(default)]
    pub count: String,
    /// Names for its values, in place of the appearance's naming of the
    /// field; past the end, the last.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub values: Vec<String>,
}

/// A map over the ground (D-420): every entity with `component` tinted
/// on its tile, by `field`, the most of it the deepest, or by being there
/// if `field` is empty; its tile read from `place`'s `x`, `y` and `z`, or
/// the component's own if `place` is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Heat {
    /// Its title, said on the bar while it is shown.
    #[serde(deserialize_with = "told")]
    pub title: String,
    /// The key that shows it, and hides it again.
    pub key: String,
    /// The component of what it tints.
    pub component: String,
    /// The field it tints by; empty, by being there.
    #[serde(default)]
    pub field: String,
    /// The component its tile is read from; empty, its own.
    #[serde(default)]
    pub place: String,
    /// The tint, red, green and blue.
    pub color: (u8, u8, u8),
    /// Whether a value is a chunk of tiles (D-499): the tiles 16 `cx` to 16
    /// `cx` + 15 across and as many down from 16 `cy`, on level `z`, a byte
    /// each, four to a word, the first the lowest, across and then down,
    /// from `field` on; 128 for nothing either way, 0 for no tile.
    #[serde(default)]
    pub chunk: bool,
    /// The tint of what is less than nothing, the least of it the deepest.
    #[serde(default)]
    pub below: Option<(u8, u8, u8)>,
    /// What each byte of a chunk names, from 1 on, and its tint (D-501): a
    /// map of kinds, not of more and less.
    #[serde(default)]
    #[serde(deserialize_with = "first")]
    pub kinds: Vec<(String, (u8, u8, u8))>,
}

/// What the ground of a tile is called (D-424): the first of `bits` whose
/// chunk of bits (`cx`, `cy`, `z`, `row0` to `row15`) has the tile's bit
/// set, its word; else `open`; not known, by `known`'s bits, `unknown`;
/// and of what, by the entity of `stuff` whose patch (`x`, `y`, `z`,
/// `size`) holds the tile, its field named as the appearance names the
/// last two: a component and its field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct GroundNaming {
    /// Each bits component and the word for a tile set in it.
    #[serde(deserialize_with = "last")]
    pub bits: Vec<(String, String)>,
    /// The word for a tile set in none.
    #[serde(deserialize_with = "told")]
    pub open: String,
    /// The bits of what is known, and the word for what is not.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub known: Option<(String, String)>,
    /// The patches, their field, and the naming it is named by.
    #[serde(default)]
    pub stuff: Option<(String, String, String, String)>,
}

/// How a board is ordered: by a component's field, highest first, or
/// farthest from nothing first.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Order {
    /// Highest first.
    Newest(String, String),
    /// Farthest from nothing first.
    Strongest(String, String),
}

/// What a board leaves out: those whose `component`'s `field` is one of
/// `values`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Skip {
    /// The component.
    pub component: String,
    /// The field.
    pub field: String,
    /// The values left out.
    pub values: Vec<u32>,
}

/// One count in the bar along the top (D-146).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Stat {
    /// How many entities have every one of `with` and none of `without`.
    Count {
        /// What it is.
        #[serde(deserialize_with = "told")]
        label: String,
        /// What they have.
        with: Vec<String>,
        /// What they have not.
        #[serde(default)]
        without: Vec<String>,
    },
    /// The sum of `component`'s `field`, over those whose field `only`
    /// names is that value, if given.
    Sum {
        /// What it is.
        #[serde(deserialize_with = "told")]
        label: String,
        /// The component.
        component: String,
        /// The field summed.
        field: String,
        /// A field and the value it must have.
        #[serde(default)]
        only: Option<(String, u32)>,
    },
    /// The mean of `component`'s `field`, a signed number.
    Mean {
        /// What it is.
        #[serde(deserialize_with = "told")]
        label: String,
        /// The component.
        component: String,
        /// The field.
        field: String,
    },
}

impl Stat {
    /// What it is called.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Count { label, .. } | Self::Sum { label, .. } | Self::Mean { label, .. } => label,
        }
    }
}

/// Where the number of things an entity stands for is: the field
/// `field` of `component`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Counting {
    /// The component.
    pub component: String,
    /// The field.
    pub field: String,
}

/// How things hang from one another (D-76): a component naming what a
/// thing hangs from in `to` and how in `how`, as a part, held, inside or
/// worn (D-111). Games' Attached, by default.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Links {
    /// The component.
    pub component: String,
    /// The field naming what it hangs from.
    pub to: String,
    /// The field saying how.
    pub how: String,
    /// How a part hangs from its body.
    pub part: u32,
    /// How a thing hangs from what holds it.
    pub held: u32,
    /// How a thing hangs from what it is inside.
    pub inside: u32,
    /// How a thing hangs from the body that wears it.
    pub worn: u32,
}

impl Default for Links {
    fn default() -> Self {
        Self {
            component: "Attached".into(),
            to: "to".into(),
            how: "how".into(),
            part: 1,
            held: 2,
            inside: 3,
            worn: 4,
        }
    }
}

/// One way of naming an entity: those with `component` are called
/// `name`, or, if `values` are listed, the value of `field` picks one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Naming {
    /// The component.
    pub component: String,
    /// The field whose value picks from `values`.
    #[serde(default)]
    pub field: String,
    /// Names by the field's value; past the end, the last.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub values: Vec<String>,
    /// The name, when no values are listed.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub name: String,
    /// Names as the naming of this component lists them, not its own: a
    /// kind of thing is called what the things of it are.
    #[serde(default)]
    pub like: String,
}

/// A field shown: its value, a word for it from `values` if listed, or
/// the name of the entity it names; then `then`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Field {
    /// The field.
    pub field: String,
    /// Words by value; past the end, the last.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub values: Vec<String>,
    /// What follows it.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub then: String,
    /// Words by how high a number is: the first whose least the value
    /// reaches, listed from the highest (D-146).
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub bands: Vec<(i32, String)>,
    /// Ticks a second, if the number is a tick, to show it as minutes and
    /// seconds (D-146).
    #[serde(default)]
    pub clock: u32,
    /// Whether the number is a set of bits, each naming the word of
    /// `values` at its place, to show as a list of them (D-152).
    #[serde(default)]
    pub flags: bool,
    /// Whether a band shows its number too, as "glad (612)"; the word
    /// alone if not (D-291).
    #[serde(default)]
    pub exact: bool,
    /// The component the field is of, if not the row's (D-410).
    #[serde(default)]
    pub component: String,
    /// Shown only while each of these components' fields is one of its
    /// values: the component, the field, the values; read where the field
    /// is read, through what `through` names if it says (D-410).
    #[serde(default)]
    pub when: Vec<(String, String, Vec<u32>)>,
    /// Read not on the thing but on the entity its component's field
    /// names: the component, the field; nothing if it names nothing
    /// (D-410).
    #[serde(default)]
    pub through: Option<(String, String)>,
    /// The value the number of an entity of a component, shown as that
    /// entity's field instead: the component, its field with the number,
    /// the field shown (D-410).
    #[serde(default)]
    pub via: Option<(String, String, String)>,
    /// Words by value taken from how the things of this component are
    /// named, if `values` lists none (D-410).
    #[serde(default)]
    pub named: String,
}

/// A line of an entity's own: `label`, then fields of `component`; of
/// its kind's, if `kind` (D-146).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Row {
    /// What the line is.
    #[serde(deserialize_with = "told")]
    pub label: String,
    /// The component.
    pub component: String,
    /// Its fields shown.
    pub fields: Vec<Field>,
    /// Whether the component is on the thing's kind.
    #[serde(default)]
    pub kind: bool,
    /// Two fields of the component, shown as a bar filled as far as the
    /// first is of the second, before the fields (D-291).
    #[serde(default)]
    pub gauge: Option<(String, String)>,
}

/// What a section lists.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Rows {
    /// Lines of the entity's own components.
    Fields(Vec<Row>),
    /// Each of its parts with `component`, by name, with those fields;
    /// if `less` names two fields, only those whose first is less than
    /// the second, as health below its most.
    Parts {
        /// The component a part must have to be listed.
        component: String,
        /// Its fields shown.
        fields: Vec<Field>,
        /// Two fields: only parts with the first less than the second.
        #[serde(default)]
        less: Option<(String, String)>,
    },
    /// What its parts hold, and what is inside that.
    Held,
    /// Every part of it, as a tree, each with what of `columns` it has
    /// (D-146).
    Body(Vec<Row>),
    /// What it holds or has inside it, but its parts (D-146).
    Inside,
    /// What it hangs from, and that from, up to what holds it all
    /// (D-146).
    Holder,
    /// Each entity whose `component` names it in the field `by`, newest
    /// first by the field `newest` if named, at most `last` if not 0.
    Refers {
        /// The component.
        component: String,
        /// The field that names the entity.
        by: String,
        /// The fields shown.
        fields: Vec<Field>,
        /// The field to list them by, highest first.
        #[serde(default)]
        newest: String,
        /// How many to list at most; all if 0.
        #[serde(default)]
        last: usize,
        /// Whether each line starts with the name of what names it.
        #[serde(default)]
        own: bool,
    },
}

/// One section of a character sheet.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Section {
    /// Its heading.
    #[serde(deserialize_with = "told")]
    pub title: String,
    /// The tab it is shown under; sections of no tab are shown under
    /// every one (D-291).
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub tab: String,
    /// Not of a thing with any of these components: what the dead need,
    /// say (D-531).
    #[serde(default)]
    pub without: Vec<String>,
    /// What it lists.
    pub rows: Rows,
}

/// What happens in the world told as it happens (D-540, D-541): alerts of
/// what is out of the ordinary, and a channel that shows it all as live
/// television, a camera going from one thing to the next with a word on
/// each. In every text, `{who}`, `{other}`, `{level}`, `{where}`, `{amount}`
/// and `{ago}` stand for what they say, and `{the}` for `{who}` with a `the`
/// if it has no name of its own; a text that names an `{other}` there is
/// none of is not used.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Broadcast {
    /// What the channel is called.
    #[serde(deserialize_with = "told")]
    pub channel: String,
    /// The key that turns it on and off.
    pub key: String,
    /// The key that goes to the latest alert, and again to the one before.
    pub alerts: String,
    /// The ticks a second, for how long ago a thing was.
    pub clock: u32,
    /// Where what happened is written.
    pub notes: Notes,
    /// What is told of it, each by its number.
    pub stories: Vec<Story>,
    /// What goes on, told of between whiles.
    #[serde(default)]
    pub scenes: Vec<Happening>,
    /// What those shown think, said in their own words.
    #[serde(default)]
    pub quotes: Option<Quotes>,
    /// The component of the places that have a name: its fields `x`, `y`,
    /// `z`, `rx`, `ry` and `high` say which tiles.
    #[serde(default)]
    pub places: String,
    /// How the show opens, one or another.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub opening: Vec<String>,
    /// How it goes from one thing to the next.
    pub links: ShowLinks,
    /// How it opens a part with one it stays with (D-551).
    #[serde(default)]
    pub follow: Follows,
    /// What more there is to tell of whoever is shown (D-554), each a line
    /// said only if all it names is so: beside what every text may name,
    /// `{holds}`, `{pack}`, `{packs}`, `{worn}`, `{wornby}`, `{making}`,
    /// `{takes}`, `{done}`, `{use}`, `{stock}`, `{years}`, `{trade}`, `{jobs}`,
    /// `{coins}`, `{debt}`, `{friend}`, `{foe}` and `{hurt}`.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub details: Vec<String>,
    /// How the colony's things, bodies and works are read, for the reports.
    #[serde(default)]
    pub report: Option<Report>,
    /// Who the people it is about are, and what is between them (D-545).
    #[serde(default)]
    pub people: Option<People>,
    /// What is counted of the whole over time, whose turns are told of.
    #[serde(default)]
    pub measures: Vec<Measure>,
    /// What makes one of them unhappy, and what happy: the reasons it gives.
    #[serde(default)]
    pub sorrows: Vec<Reason>,
    #[serde(default)]
    pub joys: Vec<Reason>,
    /// How something is spread over them, shown as bars.
    #[serde(default)]
    pub shares: Vec<Share>,
    /// What it says of all that.
    #[serde(default)]
    pub analysis: Analysis,
    /// What it looks deeper into, takes a tour of and boasts of (D-563).
    #[serde(default)]
    pub deeper: Option<Deeper>,
    /// What bursts out where something happens (D-562): of a note's number,
    /// what, and how much of it.
    #[serde(default)]
    pub bursts: Vec<(u32, Burst, u32)>,
    /// And out of one that is at something (D-644): the component that says so, its
    /// field and the number there, and the field that says it is at it now; what, how
    /// much of it, and each how many ticks.
    #[serde(default)]
    pub throws: Vec<(AtIt, Burst, (u32, u32))>,
    /// How much of it, at the least, a note of this number says before any blood
    /// flies (D-576): a bruise, or what bad food does to a stomach, draws none.
    #[serde(default)]
    pub draws: Vec<(u32, u32)>,
    /// What stops what flies, beside the ground's bits: a component, and that of
    /// its place (D-573).
    #[serde(default)]
    pub walls: Option<(String, String)>,
    /// The component whose bits are the tiles that are known, all others lying
    /// under fog: it looks at nothing else (D-575).
    #[serde(default)]
    pub known: Option<String>,
    /// What is shown again (D-581), if anything is.
    #[serde(default)]
    pub replays: Option<Replays>,
    /// What bursts out over the one shown, by its tone.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub stamps: Vec<(Tone, Vec<String>)>,
    /// And over one with much blood in it, whatever its tone (D-603).
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub gory: Vec<String>,
    /// What a variety show adds to its pictures (D-587).
    #[serde(default)]
    pub variety: VarietyShow,
}

/// What is shown again once it is told (D-606): only what is plain to see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Replays {
    /// The numbers of the notes, each with how many times.
    pub of: Vec<(u32, u32)>,
    /// How many seconds there are between one and the next, at the least.
    pub apart: u32,
}

/// Who is at something (D-644): a component, its field and the number there, and the
/// field that says it is at it now.
pub type AtIt = (String, String, u32, String);

/// What bursts out of one something happens to (D-562).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Burst {
    Blood,
    /// Pieces of whoever it was (D-603).
    Gibs,
    Dust,
    Chips,
    Sparks,
    Teeth,
    Hair,
    /// Splashed about, and soon dry (D-644).
    Water,
}

/// What the channel looks deeper into (D-563), beside its reports: how fights
/// are read, whose things are and what they are worth, why one does what it
/// does, what a thing is good for, where a tour goes, which maps it shows, what
/// it says of the game itself, and what it puts in between. What is said of it
/// all is in the report's words.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Deeper {
    /// A fight between two, still there once it is over: its component and its
    /// fields for the one and the other, the note it came of, when it began and
    /// ended, and for each of the two the blows it struck and the harm in them.
    pub fights: Fights,
    /// Whose a thing is, and what one of a kind is worth, on the kind.
    pub owner: (String, String),
    pub worth: (String, String),
    /// A room: its component, the field for the door whose owner has it, and
    /// what it is worth.
    pub room: (String, String, String),
    /// What one has weighed: a component, and the fields for each thing it
    /// thought of doing and how much it wanted to, the first what it does.
    pub wants: (String, Vec<(String, String)>),
    /// What a kind is good for, by a component it has: the first that holds.
    #[serde(deserialize_with = "last")]
    pub purposes: Vec<(String, String)>,
    /// Where a tour of the whole goes, and one of a place with a name that was
    /// just found (D-564): there, only to what is within it.
    #[serde(default)]
    pub tour: Vec<Stop>,
    #[serde(default)]
    pub found: Vec<Stop>,
    /// And one of its districts (D-564): the key of the map that has them, and
    /// for each of its kinds, in order, what it is and what is said of it,
    /// `{count}` its tiles.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub districts: Option<(String, Vec<Quarter>)>,
    /// What is written over a part of the place now and then, faint and brief
    /// (D-617).
    #[serde(default)]
    pub zones: Option<Zones>,
    /// The maps it lays over a level, each by its key, and what is said of it.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub maps: Vec<(String, Vec<String>)>,
    /// What there is of the game's own works, each counted, and as it is told, which is
    /// said as it is shown: by its last word the words of it ask for it.
    #[serde(default)]
    pub figures: Vec<(Figure, String)>,
    /// What it says for the game between two parts.
    #[serde(default)]
    pub adverts: Vec<Advert>,
    /// How a deal between two is read, and how what is being built is (D-575).
    #[serde(default)]
    pub deal: Option<Deal>,
    #[serde(default)]
    pub sites: Option<Sites>,
    /// How the game itself works, now and then (D-631).
    #[serde(default)]
    pub works: Option<Works>,
}

/// What is read to show how the game itself works (D-631): the component that says
/// where there is no floor to walk on, and the one that says where a walker heads next
/// on its way, its tile, where the way goes, and whether it is so; how a mind's rules are written; and the
/// core's ports, each with what is plugged into it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Works {
    pub air: String,
    pub route: (String, [String; 3], [String; 3], String),
    pub mind: Weighs,
    pub ports: Vec<(String, Vec<String>)>,
}

/// How a mind is written in the world (D-632): a rule's component, with the fields
/// for its number and whose kind's it is, and those that name its expressions; a step
/// of one, with the fields for which it is of, what it does and with what; and the
/// number of what it does that reads a sense.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Weighs {
    pub rule: (String, String, String),
    pub exprs: Vec<String>,
    pub step: (String, String, String, String),
    pub reads: u32,
}

/// A deal between two (D-575): while one's component has a field so, it buys the
/// thing its field `ware` names, of whoever has that on it, for `price` coins;
/// or, while another component of it has a field so, for the thing a field of
/// that names. `coin` is the kind coins are.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Deal {
    pub when: (String, String, u32),
    pub ware: String,
    pub price: String,
    pub goods: (String, String, u32, String),
    pub coin: u32,
    /// The number of the note of one made: its amount is a thousand for each
    /// number of the kind that was bought, and the coins it was bought for.
    pub note: u32,
}

/// What is being built (D-575): while one's component has a field so, a component
/// of it names what it works `on`, how far it is and how much it `needs`. That
/// has a component with a field for what sort of thing is built, each as `names`
/// says, and one for which shop, if it is of the sort `shop`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Sites {
    pub when: (String, String, u32),
    pub job: (String, String, String, String),
    pub mark: (String, String, String),
    pub shop: u32,
    #[serde(deserialize_with = "last")]
    pub names: Vec<(u32, String)>,
}

/// See [`Deeper::zones`]: what each kind of the map of districts is called, in order;
/// what the ground round some things is, by a component they have; and how many seconds
/// there are between two.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Zones {
    #[serde(deserialize_with = "told")]
    pub areas: Vec<String>,
    #[serde(deserialize_with = "last")]
    pub round: Vec<(String, String)>,
    pub apart: u32,
}

/// See [`Deeper::fights`].
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Fights {
    pub component: String,
    /// Which fight one is in, and on which side.
    pub fight: String,
    pub side: String,
    /// The one it is at.
    #[serde(default)]
    pub foe: String,
    pub over: String,
    pub began: String,
    pub ended: String,
    /// The blows one has landed, the harm in them, and when it was last hit.
    pub struck: String,
    pub harm: String,
    pub hit: String,
    /// What each note's number is as the cause of one that is told of: one with
    /// the wild is told of otherwise.
    #[serde(deserialize_with = "last")]
    pub causes: Vec<(u32, String)>,
    /// Who is by one and not in it (D-687): a component, its fields for which fight
    /// and for what it does, and what each number of that is.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub by: Option<(String, String, String, Vec<String>)>,
    /// What one has lost for good: a component, and each field with what it is.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub lost: Option<(String, Vec<(String, String)>)>,
    /// How one meant it as it came (D-655): a field, and its numbers in words.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub meant: Option<(String, Vec<String>)>,
    /// What one did in the end, if it did not fight on: a field, and each number of it
    /// that is told of, in words.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub ways: Option<(String, Vec<(u32, String)>)>,
    /// What is called out beside a blow (D-688).
    #[serde(default)]
    pub calls: Calls,
}

/// What is called out beside those who fight, as each blow lands (D-688).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Calls {
    /// The field of the move one makes, one more than its place among the moves, and
    /// that of the tick it is through with it.
    pub act: String,
    pub until: String,
    /// The file of the moves there are, each with its name and whether it strikes.
    pub listed: String,
    /// What is called for one, by its name: with nothing here, its name.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub words: std::collections::BTreeMap<String, Vec<String>>,
    /// For one that lands on nothing, and for one that was got out of the way of, by
    /// the name of the move that does.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub missed: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub dodged: (String, Vec<String>),
    /// How bad it was, by how many hundredths of the part it took at the least, the
    /// most first.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub harms: Vec<(u32, String)>,
    /// The moves, as read of that file.
    #[serde(skip)]
    pub moves: Vec<Strike>,
}

/// A move of a fight, as far as it is told of: what it is called, and whether it
/// strikes.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Strike {
    pub name: String,
    #[serde(default)]
    pub strikes: u32,
}

/// The moves a file lists.
///
/// # Errors
///
/// What is no list of moves.
pub fn parse_moves(text: &str) -> Result<Vec<Strike>, String> {
    #[derive(Deserialize)]
    struct Moves {
        moves: Vec<Strike>,
    }
    let listed: Moves = ron::from_str(text).map_err(|error| error.to_string())?;
    Ok(listed.moves)
}

/// A kind of district: what it is called, and what is said of it.
pub type Quarter = (String, Vec<String>);

/// A stop on a tour of the place (D-563): where the most things with `of` are
/// near each other, with its field so, if it says; `{count}` in what is said is
/// how many.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Stop {
    pub of: String,
    #[serde(default)]
    pub only: Option<(String, u32)>,
    #[serde(deserialize_with = "told")]
    pub title: String,
    #[serde(deserialize_with = "told")]
    pub say: Vec<String>,
}

/// Something of the game's own works that is counted (D-563).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Figure {
    /// All there is in the world.
    Things,
    /// The kinds of parts things are made of, and the systems that move them.
    Components,
    Systems,
    /// How many have a component.
    Having(String),
    /// How many words a sheet has for a field: the rules of a mind.
    Named(String, String),
    /// How many ticks it has gone on.
    Ticks,
}

/// A word for the game itself (D-563): over it, in large, under that, and what
/// is said meanwhile.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Advert {
    #[serde(deserialize_with = "told")]
    pub title: String,
    #[serde(deserialize_with = "told")]
    pub big: String,
    #[serde(deserialize_with = "told")]
    pub small: String,
    #[serde(deserialize_with = "told")]
    pub say: Vec<String>,
}

/// The people of a broadcast (D-545): those `with` a component and none of
/// `without`; the component and field of how each fares, from -1000 to 1000;
/// what each feels for each, as a component and its fields who, for whom and
/// how much; who is whose child, a component and its fields parent and child;
/// and the notes, by number, that a court is made of: a wrong, a judgement.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct People {
    pub with: String,
    #[serde(default)]
    pub without: Vec<String>,
    pub mood: (String, String),
    pub ties: (String, String, String, String),
    pub kin: (String, String, String),
    pub court: Vec<u32>,
}

/// Something counted of the whole (D-545): what it is called in a sentence and
/// over a graph, how much of a change is worth telling of, and whether running
/// out of it is; of no `stat`, how the people fare, on the average.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Measure {
    #[serde(default)]
    pub stat: Option<Stat>,
    #[serde(deserialize_with = "told")]
    pub name: String,
    #[serde(deserialize_with = "told")]
    pub title: String,
    pub least: i64,
    #[serde(default)]
    pub scarce: bool,
    /// Whether the reasons people give explain it.
    #[serde(default)]
    pub felt: bool,
}

/// A reason one has to be glad or sorry: the sign of it, what is said of one it
/// is so of, after its name, and of how many, after a number; and how much it
/// weighs beside the others.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Reason {
    pub sign: Sign,
    #[serde(deserialize_with = "told")]
    pub say: String,
    #[serde(deserialize_with = "told")]
    pub many: String,
    pub weight: i32,
}

/// How it is seen that something is so of one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Sign {
    /// Its component's field is less than so many thousandths of another.
    Low(String, String, String, i64),
    /// Its component's field is at the most, or at the least, so much.
    Under(String, String, i64),
    Over(String, String, i64),
    /// A thing with the component names it in the first field, and another in
    /// the second, if one is named; the third, if named, being between the two.
    Tie(String, String, String, Option<(String, i64, i64)>),
}

/// How something is spread over the people: over a graph, what it is; how it is
/// read; and what is said, `{top}`, `{bottom}`, `{high}`, `{low}`, `{count}` and
/// `{all}` standing for the greatest and the least, how much, and how many.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Share {
    #[serde(deserialize_with = "told")]
    pub title: String,
    pub of: Spread,
    #[serde(deserialize_with = "told")]
    pub say: Vec<String>,
}

/// How a share is read.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Spread {
    /// How many have a field so high, by bands, the highest first.
    Bands(
        String,
        String,
        #[serde(deserialize_with = "last")] Vec<(i32, String)>,
    ),
    /// How many have each of a field's bits set, by its word.
    Flags(
        String,
        String,
        #[serde(deserialize_with = "told")] Vec<String>,
    ),
    /// Each by how much it has, the most first.
    Ranks(String, String),
}

/// What the channel says of what it has worked out, one line or another in
/// turn, by what it is of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Analysis {
    /// Over such: `IN DEPTH`.
    #[serde(deserialize_with = "told")]
    pub title: String,
    /// Of a measure that fell, rose, or runs out.
    #[serde(deserialize_with = "told")]
    pub falls: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub rises: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub ends: Vec<String>,
    /// Of a sudden jump or drop, `{times}` its usual step; and of
    /// one that stands far apart from the rest (D-569).
    #[serde(deserialize_with = "told")]
    pub jumps: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub drops: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub apart: Vec<String>,
    /// What lies behind it, by the reasons, by what happened; or nothing.
    #[serde(deserialize_with = "told")]
    pub because: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub after: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub puzzled: Vec<String>,
    /// Why one is as it is, or did what it did; and what two have between them.
    #[serde(deserialize_with = "told")]
    pub sorry: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub glad: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub motive: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub before: Vec<String>,
    /// Who cannot stand whom, both ways, one way, or most of all.
    #[serde(deserialize_with = "told")]
    pub feud: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub scorn: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub outcast: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub ties_title: String,
    /// Whose family it is, and how large.
    #[serde(deserialize_with = "told")]
    pub family: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub founder: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub family_title: String,
    /// What the court has done.
    #[serde(deserialize_with = "told")]
    pub court: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub again: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub court_title: String,
}

/// What a variety show adds to its pictures (D-587): the drawings that say what
/// one feels, by the tone, one lot or another, each `heart`, `sweat`, `vein`,
/// `star`, `sparkle`, `cloud`, `flower`, `note` or `coin`; what
/// one who saw it has to say to that; and what is said each time it is shown
/// again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct VarietyShow {
    pub feels: Vec<(Tone, Vec<Vec<String>>)>,
    #[serde(deserialize_with = "last")]
    pub gasps: Vec<(Tone, Vec<String>)>,
    #[serde(deserialize_with = "told")]
    pub again: Vec<String>,
    /// Which fights are opened as a bout is (D-589), if any.
    pub versus: Option<Bouts>,
}

/// Which fights are opened as a bout is (D-589), the picture cut in two and each
/// side seen close up: of the notes `what`, those between two of whom one feels
/// `hate` or worse for the other, or that have fought before; and any with one of the
/// wild in it, or more than two; none within `apart` seconds of another.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Bouts {
    pub what: Vec<u32>,
    pub hate: i32,
    pub apart: u32,
    /// What is cried as more jump into one that is on (D-690), and how many seconds
    /// there are between two such, at the least.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub joins: Vec<String>,
    #[serde(default)]
    pub rests: u32,
}

/// What the channel says as it goes on to a thing: about the one it just
/// showed, one it has shown before, something on another level, or anything
/// else; and when something cuts in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ShowLinks {
    #[serde(deserialize_with = "told")]
    pub still: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub back: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub level: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub else_: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub breaking: Vec<String>,
    /// How it goes from `{from}`, whom it was with, to one that has to do with that
    /// one (D-684): who was in what just happened, one of its family, a friend, one it
    /// cannot stand; and to one close by.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub too: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub kin: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub dear: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub foe: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub near: Vec<String>,
    /// As it cuts back to a moment ago, and on to a later one (D-585).
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub earlier: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub later: Vec<String>,
    /// Before what it recalls of the one it shows.
    #[serde(deserialize_with = "told")]
    pub recall: Vec<String>,
    /// Of what happened to the same one before, the `{nth}` time; and of the
    /// `{nth}` of its kind, whoever it happened to, `{recap}` the last (D-568).
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub nth_who: Vec<String>,
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub nth_kind: Vec<String>,
    /// Before the story so far.
    #[serde(deserialize_with = "told")]
    pub recap: Vec<String>,
}

/// How what a colony has is read (D-554), each a component and its fields.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Report {
    /// The sort a kind of thing is, on the kind, and what each sort is called.
    #[serde(deserialize_with = "last")]
    pub sorts: (String, String, Vec<String>),
    /// Where a thing lies: its tile's `x`, `y` and `z`.
    pub place: (String, String, String, String),
    /// The tiles of the stockpiles: a component, its field, and its value.
    pub pile: (String, String, u32),
    /// A place where things are made, and its number.
    pub shop: (String, String),
    /// What such a place takes to be built: its number, the field and value
    /// that say it is one, and the kinds it takes, each with how many.
    #[allow(clippy::type_complexity)]
    pub plan: (String, String, (String, u32), Vec<(String, String)>),
    /// Where a recipe is made, the inspection's `making` saying the rest; and
    /// the fields that say it makes nothing new.
    pub at: String,
    pub not_new: Vec<String>,
    /// How worn a thing is, and how long its kind lasts.
    pub wear: ((String, String), (String, String)),
    /// How well a part of a body is, of how much; and its wound, by its words.
    pub health: (String, String, String),
    #[serde(deserialize_with = "last")]
    pub wound: (String, String, Vec<String>),
    /// The wound one bleeds to death of, and the field that says it was seen to
    /// (D-571).
    #[serde(default)]
    pub bleeds: Option<(u32, String)>,
    /// What a body needs, each by its name: how much it has, of how much.
    #[serde(deserialize_with = "first")]
    pub needs: Vec<(String, String, String, String)>,
    pub years: (String, String),
    /// How many jobs one has done, a field for each trade.
    pub practice: String,
    pub purse: (String, String),
    /// Of what is felt: the warmest and the coldest it was, the good and the
    /// ill turns, and through whom.
    pub past: (String, String, String, String, String),
    /// How it is governed (D-556), if it is.
    #[serde(default)]
    pub govern: Option<Govern>,
    /// How much of something is said in words and not by a bare number (D-686), by its
    /// name: each from how much on, the most first.
    #[serde(default)]
    #[serde(deserialize_with = "last")]
    pub scales: std::collections::BTreeMap<String, Vec<(i32, String)>>,
    /// What of all that has happened is counted in the sum of it all (D-685): its key
    /// in the words, what it is called, and the numbers of its notes.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub tally: Vec<(String, String, Vec<u32>)>,
    /// What is said of it all, by what it is of.
    #[serde(deserialize_with = "told")]
    pub words: std::collections::BTreeMap<String, Vec<String>>,
}

/// How a colony is governed (D-556): its offices, each its name and the
/// component and field that say who holds it, one not to be had by whom an
/// earlier was given; its laws, each its name, its component and field, and
/// whether it is in thousandths; how many ticks there are from one vote to the
/// next; and the components of those too young to vote.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Govern {
    #[serde(deserialize_with = "first")]
    pub offices: Vec<(String, String, String)>,
    #[serde(deserialize_with = "first")]
    pub laws: Vec<(String, String, String, bool)>,
    pub term: u32,
    #[serde(default)]
    pub young: Vec<String>,
}

/// What the channel says as it begins to stay with one (D-551): whom it has not
/// shown yet, `{role}` standing for what that one does, and whom it has; and,
/// when it knows something is to come of it, a hint to stay.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Follows {
    #[serde(deserialize_with = "told")]
    pub title: String,
    #[serde(deserialize_with = "told")]
    pub meet: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub again: Vec<String>,
    /// What is another with one it was with before, `{what}` from `{from}` to
    /// `{to}` (D-568).
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub since: Vec<String>,
    #[serde(deserialize_with = "told")]
    pub soon: Vec<String>,
}

/// The component what happened is written in, and its fields: to whom, what,
/// with whom, when and how much.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Notes {
    pub component: String,
    pub who: String,
    pub what: String,
    pub other: String,
    pub when: String,
    pub amount: String,
}

/// The component of thoughts, and its fields: whose, and when; told in the
/// words a sheet's section has for it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Quotes {
    pub component: String,
    pub who: String,
    pub when: String,
}

/// How a thing is told, which colours it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Tone {
    #[default]
    Plain,
    Tense,
    Sad,
    Funny,
    Warm,
    Grand,
}

/// What is told of a note: of `what`, how much it weighs against all else,
/// and what is said of it, one line or another in turn.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Story {
    /// The report that comes after it, if one does (D-554): `works`, `polity`.
    #[serde(default)]
    pub report: String,
    pub what: u32,
    /// Whether what may have moved it to that is told too (D-545).
    #[serde(default)]
    pub why: bool,
    /// Whether that was the end of it: once told, nothing from before is told of the
    /// same one any more (D-684).
    #[serde(default)]
    pub ends: bool,
    /// Not of those that have one of these.
    #[serde(default)]
    pub without: Vec<String>,
    /// Over the words, in capitals.
    #[serde(deserialize_with = "told")]
    pub title: String,
    pub weight: i32,
    #[serde(default)]
    pub tone: Tone,
    #[serde(deserialize_with = "told")]
    pub say: Vec<String>,
    /// What the one it is of feels, if not what its tone says (D-587).
    #[serde(default)]
    pub feels: Vec<String>,
    /// What it was, told later.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub recap: String,
    /// What an alert of it says; none, no alert.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub alert: String,
    /// How many tiles high the view of it is.
    #[serde(default = "near")]
    pub tiles: u32,
    /// How hard it shakes the view, in hundredths.
    #[serde(default)]
    pub shake: u32,
}

/// What goes on: those whose component `when.0` has in `when.1` one of the
/// numbers `when.2`, and so each of `also`; with the one `other` names.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Happening {
    pub when: (String, String, Vec<u32>),
    #[serde(default)]
    pub also: Vec<(String, String, Vec<u32>)>,
    /// Those with one of these are not it.
    #[serde(default)]
    pub without: Vec<String>,
    #[serde(default)]
    pub other: Option<(String, String)>,
    #[serde(deserialize_with = "told")]
    pub title: String,
    pub weight: i32,
    #[serde(default)]
    pub tone: Tone,
    #[serde(deserialize_with = "told")]
    pub say: Vec<String>,
    /// More of it (D-554), said after, of what it is at, as `details` are.
    #[serde(default)]
    #[serde(deserialize_with = "told")]
    pub more: Vec<String>,
    #[serde(default = "near")]
    pub tiles: u32,
}

/// How many tiles high a view is, unless it says.
fn near() -> u32 {
    11
}

/// The appearance file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Appearance {
    /// The component with `x` and `y`, in tiles.
    pub position: String,
    /// The tileset index, relative to this file.
    pub tileset: String,
    /// Tile rules, first match wins.
    pub tiles: Vec<TileRule>,
    /// Ground drawn from bits, under everything else, first listed on
    /// top; only in a dynamic appearance.
    #[serde(default)]
    pub terrain: Vec<TerrainRule>,
    /// A floor under the terrain, if drawn; only in a dynamic appearance
    /// (D-147).
    #[serde(default)]
    pub floor: Option<FloorRule>,
    /// Fog over what is not known, if drawn; only in a dynamic appearance
    /// (D-293).
    #[serde(default)]
    pub fog: Option<FogRule>,
    /// Wires, if drawn.
    #[serde(default)]
    pub wires: Option<WireRule>,
    /// The background color, sRGB.
    pub background: (u8, u8, u8),
    /// How much brighter than drawn the tiles are, in hundredths: their
    /// middle tones the most, black and white as they are (D-544).
    #[serde(default)]
    pub brighten: u32,
    /// The figures its rules' `figures` name (D-559), a file relative to this
    /// one; none, if it has no creatures of pieces.
    #[serde(default)]
    pub figures: String,
    /// Whether entities move, spawn and despawn: then every frame redraws
    /// them from their positions, and wires are not drawn.
    #[serde(default)]
    pub dynamic: bool,
    /// The tiles drawn: left, top, across, down. Computed from the first
    /// state if unset.
    #[serde(default)]
    pub bounds: Option<(i32, i32, u32, u32)>,
    /// The settings of the world that say how many tiles it is across
    /// and down (D-455): where its systems are given both, the tiles
    /// drawn are those, from the corner, whatever `bounds` says. A game
    /// whose worlds are of different sizes is drawn each at its own.
    #[serde(default)]
    pub sized: Option<(String, String)>,
    /// What the view shows first (D-455): the box round every entity
    /// with this component, and so many tiles more each way, within the
    /// tiles drawn. All the tiles drawn if unset, or nothing has it.
    #[serde(default)]
    pub start: Option<(String, u32)>,
    /// The character sheet, if things can be picked and looked at.
    #[serde(default)]
    pub inspect: Option<Inspect>,
    /// What the seasons make of the tiles of the land above (D-662).
    #[serde(default)]
    pub seasons: Option<crate::season::Seasons>,
}

/// Parses an appearance file.
///
/// # Errors
///
/// Text that is not an appearance file.
pub fn parse_appearance(text: &str) -> Result<Appearance, String> {
    ron::from_str(text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_game_appearance() {
        let text = include_str!("../tests/data/appearance.ron");
        let appearance = parse_appearance(text).unwrap();
        assert_eq!(appearance.position, "Position");
        assert_eq!(appearance.tiles[0].on, "nand-on");
        assert_eq!(appearance.wires.unwrap().sources.len(), 3);
        assert!(parse_appearance("(").is_err());
    }

    #[test]
    fn the_moves_of_a_fight_are_read_by_their_names() {
        let text = include_str!("../../../games/colony/data/content/moves.ron");
        let moves = parse_moves(text).unwrap();
        assert!(moves[0].name == "punch" && moves[0].strikes == 1);
        assert!(moves.iter().any(|it| it.strikes == 0));
        assert!(parse_moves("(").is_err());
    }
}
