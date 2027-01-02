//! From a world to a grid of keys.
//!
//! Positions and wires are read once, when the scene is built; levels
//! are read every frame by [`Scene::update`]. A dynamic scene draws each
//! rule's entities on a layer of their own, so a sprite shows what lies
//! under it (D-66). There, an entity between tiles, or moved since the
//! last tick, is a [`Sprite`] instead, drawn on its layer where it is
//! between where it was and where it is (D-74).

use crate::appearance::Appearance;
use crate::figure::Book;
use crate::figure::cast::{Cast, Stage};
use crate::figure::cells::FIGURE;
use crate::stroll::{Open, Stroll};
use crate::tileset::Tileset;
use crate::{Key, key};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// The tiles a scene covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    /// The leftmost tile.
    pub x: i32,
    /// The topmost tile.
    pub y: i32,
    /// Tiles across.
    pub width: u32,
    /// Tiles down.
    pub height: u32,
}

impl Bounds {
    /// These tiles and `by` more each way.
    #[must_use]
    pub fn grown(self, by: u32) -> Self {
        Self {
            x: self.x.saturating_sub_unsigned(by),
            y: self.y.saturating_sub_unsigned(by),
            width: self.width.saturating_add(by.saturating_mul(2)),
            height: self.height.saturating_add(by.saturating_mul(2)),
        }
    }

    /// Those of these tiles that are among `other`'s: none across or
    /// down where they do not meet.
    #[must_use]
    pub fn within(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let end = |from: i32, span: u32| from.saturating_add_unsigned(span);
        let right = end(self.x, self.width).min(end(other.x, other.width));
        let bottom = end(self.y, self.height).min(end(other.y, other.height));
        Self {
            x,
            y,
            width: u32::try_from(right.saturating_sub(x)).unwrap_or(0),
            height: u32::try_from(bottom.saturating_sub(y)).unwrap_or(0),
        }
    }
}

/// A rule, resolved to component ids and tile indices.
#[derive(Clone, Debug)]
struct Rule {
    component: u32,
    field: Option<usize>,
    off: u16,
    on: u16,
    values: Vec<u16>,
    size: (u32, u32),
    /// Of one picture its size over, centred on its tile (D-292): each of
    /// its tiles by its pieces, row by row; and how far its corner is up
    /// and left of its tile.
    pieces: BTreeMap<u16, Vec<u16>>,
    shift: (i64, i64),
    /// Drawn by its neighbours (D-241): its tiles by mask and variant,
    /// and the period of its variants.
    joined: Option<(Vec<u16>, usize)>,
    /// The other rules whose entities count as its neighbours (D-350).
    joins: Vec<usize>,
    /// Read through another entity (D-373): the word of its own
    /// component's entity field, and the other's component it reads
    /// `field` of.
    through: Option<(usize, u32)>,
    /// Drawn where another is (D-374): the word of its component's
    /// entity field, and the rows above.
    follow: Option<(usize, i64)>,
    /// Of all drawn over one entity by such rules, only the entity with the
    /// highest word here of its component (D-375).
    newest: Option<usize>,
    /// Drawn only while the word of its component's field is one of these
    /// (D-374).
    only: Option<(usize, Vec<u32>)>,
    /// Its value read by its sign (D-374).
    sign: bool,
    /// Its tile's picture fitted into a box, in tiles: as wide and high
    /// at most as the first, its middle at the second and third from the
    /// corner it is drawn at, never larger than it is (D-375).
    fit: Option<(f32, f32, f32)>,
    /// The components whose entities it does not draw (D-243).
    without: Vec<u32>,
    /// Its tiles drawn otherwise over another rule's: its tile, the other
    /// rule, and the tile drawn instead (D-243).
    over: Vec<(u16, usize, u16)>,
    /// The tiles it draws walking north, east, west and south, if not
    /// its own (D-243, D-416).
    facing: [Option<u16>; 4],
    /// The field of its component set once its entity has come to where
    /// it goes: until then it is drawn walking (D-416).
    pose: Option<usize>,
    /// The component and field that say till what tick it is to stand
    /// (D-476).
    hop: Option<(u32, usize)>,
    /// How many levels below its entity's own it draws on: none, or one,
    /// a rule's `below`, drawn where its entity reaches down (D-419).
    deeper: i32,
    /// The component and field its looks differ by, and each of its tiles
    /// in each look, by the tile, the first the tile itself (D-419).
    variety: Option<Looks>,
    /// The component and field that, set, have it drawn with the tile,
    /// whatever its pose (D-491).
    while_set: Option<(u32, usize, u16)>,
    /// The word of its component's entity field, and the tile drawn once
    /// that entity is gone (D-491).
    gone: Option<(usize, u16)>,
    /// The bits whose set tiles count as its neighbours (D-505).
    ground: Option<Bits>,
    /// What it turns towards (D-505): the component, the field and what it
    /// is one of; and its tiles turned north, east, south and west, by the
    /// tile.
    toward: Option<Toward>,
    /// The figures its entities are drawn as, by its value (D-559).
    figures: Vec<String>,
    /// Whether a creature on one of its tiles is behind it (D-561).
    behind: bool,
}

/// What a rule's entities turn towards, resolved (D-505).
#[derive(Clone, Debug)]
struct Toward {
    component: u32,
    field: usize,
    values: Vec<u32>,
    tiles: BTreeMap<u16, [u16; 4]>,
}

/// Where a component's bits are: the component and the offsets of its
/// `cx`, `cy`, `z` and first row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bits {
    component: u32,
    cx: usize,
    cy: usize,
    z: usize,
    rows: usize,
}

/// A terrain rule, resolved: its bits, and its tile; or, drawn by its
/// neighbours, its tiles by mask and variant, the bits that set the
/// mask, and the period of its variants (D-147).
#[derive(Clone, Debug)]
struct Ground {
    bits: Bits,
    tiles: Vec<u16>,
    joins: Option<Bits>,
    period: usize,
    /// Whether it is drawn where its bits are not set (D-706).
    beside: bool,
}

/// What a rule's entities differ in looks by (D-419, D-469): each field,
/// its component and how many looks it tells apart; and each tile's
/// looks, by the tile, the last field's changing the quickest.
#[derive(Clone, Debug)]
struct Looks {
    fields: Vec<(u32, usize, usize)>,
    tiles: BTreeMap<u16, Vec<u16>>,
}

/// The looks of the tiles `names` by `variety`: each name with a suffix of
/// each of its fields in turn, where the tileset has it, without the ones
/// it lacks.
fn looks(
    world: &World,
    tileset: &Tileset,
    variety: &crate::appearance::Variety,
    names: Vec<&String>,
) -> Result<Looks, SceneError> {
    let mut fields = Vec::new();
    let mut suffixes: Vec<&Vec<String>> = Vec::new();
    let mut next = Some(variety);
    while let Some(variety) = next {
        let (component, field) = field_index(world, &variety.component, &variety.field)?;
        fields.push((component, field, variety.suffixes.len()));
        suffixes.push(&variety.suffixes);
        next = variety.then.as_deref();
    }
    let mut tiles: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for name in names.into_iter().filter(|name| !name.is_empty()) {
        let own = tile(tileset, name)?;
        let named = suffixes
            .iter()
            .fold(vec![(name.clone(), own)], |named, suffixes| {
                named
                    .iter()
                    .flat_map(|(name, own)| {
                        suffixes.iter().map(move |suffix| {
                            let with = format!("{name}{suffix}");
                            match tileset.index(&with) {
                                Some(tile) => (with, tile),
                                None => (name.clone(), *own),
                            }
                        })
                    })
                    .collect()
            });
        let drawn = named.into_iter().map(|(_, tile)| tile).collect();
        tiles.entry(own).or_insert(drawn);
    }
    Ok(Looks { fields, tiles })
}

/// A floor, resolved: its tiles by mask and variant, the bits that set
/// the mask, and the period of its variants (D-147).
#[derive(Clone, Debug)]
struct Floor {
    tiles: Vec<u16>,
    /// Those of the surface, level 0, if drawn otherwise (D-150).
    surface: Option<Vec<u16>>,
    joins: Bits,
    period: usize,
}

/// The corners of a mask: the bit of each, those of the two sides at it, and where
/// the tile beyond it is.
const CORNERS: [(usize, usize, (i64, i64)); 4] = [
    (16, 3, (1, -1)),
    (32, 6, (1, 1)),
    (64, 12, (-1, 1)),
    (128, 9, (-1, -1)),
];

/// The tiles of a neighbour-aware rule, `{name}-{mask}-{variant}`, by
/// mask then variant (D-147). Of a family with corners, its tile for every
/// mask of four sides and four corners (D-599), a corner that lacks one of its
/// sides not counted. Of one alike whatever is beside it, its tile of the mask 0
/// for every mask (D-706).
fn autotiles(tileset: &Tileset, name: &str, period: usize) -> Result<Vec<u16>, SceneError> {
    let has = |mask: usize| tileset.index(&format!("{name}-{mask}-0")).is_some();
    let (corners, alike) = (has(255), !(1..16).any(has));
    (0..if corners { 256 } else { 16 })
        .map(|mask| {
            let lacks = CORNERS.iter().filter(|it| mask & it.1 != it.1);
            lacks.fold(mask, |mask, it| mask & !it.0)
        })
        .map(|mask| if alike { 0 } else { mask })
        .flat_map(|mask| {
            (0..period * period).map(move |variant| format!("{name}-{mask}-{variant}"))
        })
        .map(|named| tile(tileset, &named))
        .collect()
}

/// Where `component`'s bits are, in `world`.
fn bits(world: &World, component: &str) -> Result<Bits, SceneError> {
    let at = |field| field_index(world, component, field);
    Ok(Bits {
        component: at("cx")?.0,
        cx: at("cx")?.1,
        cy: at("cy")?.1,
        z: at("z")?.1,
        rows: at("row0")?.1,
    })
}

/// A chunk's side, in tiles.
const SIDE: i64 = 16;

/// A drawn entity.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    slot: u32,
    rule: usize,
    tile: usize,
}

/// The farthest, in tiles, an entity is drawn moving in one tick; one
/// that jumps farther is drawn where it is now.
const SNAP: f32 = 2.0;

/// How high, of a tile, what walks rises at each step (D-404).
const BOB: f32 = 0.1;

/// How high, of a tile, what is told to stand a moment hops, and for how
/// many ticks (D-474, D-476): a third of a second of play.
const HOP: f32 = 0.24;
const HOP_TICKS: u64 = 5;

/// The steps what walks takes to cross a tile (D-404).
const STEPS_PER_TILE: f32 = 2.0;

/// One tile of an entity drawn between tiles: its tile, and its top left
/// corner, in tiles, at the last tick and now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// The tile index to draw.
    pub tile: u16,
    /// Where it was drawn at the tick before.
    pub from: (f32, f32),
    /// Where it is drawn now.
    pub to: (f32, f32),
    /// How large, of a tile: one, or less for a tile fitted into a box
    /// (D-375).
    pub scale: f32,
    /// How far it is drawn from where what it is drawn for stands, in
    /// tiles: a bubble over its speaker, a thing fitted in the bubble, a
    /// piece of a larger picture. It steps as that does, in time with it
    /// (D-419).
    pub offset: (f32, f32),
    /// How far through a hop it was at the tick before, and is now
    /// (D-474), of all of it: none, both nothing.
    pub hop: (f32, f32),
    /// Whether it neither steps nor hops with what it is over (D-622): one of
    /// pieces steps in its own way, and what is said over it is read.
    pub still: bool,
}

impl Sprite {
    /// Where it is drawn `blend` of the way from the tick before to now.
    #[must_use]
    pub fn at(&self, blend: f32) -> (f32, f32) {
        let blend = blend.clamp(0.0, 1.0);
        (
            self.from.0 + (self.to.0 - self.from.0) * blend,
            self.from.1 + (self.to.1 - self.from.1) * blend,
        )
    }

    /// How far above where it is it is drawn, `blend` of the way from the
    /// tick before to now (D-404): moving, it steps, rising and falling
    /// twice a tile it crosses, by the distance it has walked, so that a
    /// slow walker steps slowly; standing, not at all. The step goes by
    /// the tiles it crosses along its way: along a row, a column, or
    /// either diagonal.
    #[must_use]
    pub fn bob(&self, blend: f32) -> f32 {
        if self.still {
            return 0.0;
        }
        // Hopping, it stands where it is, and rises and falls once.
        if self.hop.1 > 0.0 {
            let along = self.hop.0 + (self.hop.1 - self.hop.0) * blend.clamp(0.0, 1.0);
            return HOP * 4.0 * along * (1.0 - along);
        }
        let (dx, dy) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        // A creature of pieces steps in its own way (D-559).
        if (dx == 0.0 && dy == 0.0) || self.tile & FIGURE != 0 {
            return 0.0;
        }
        let (x, y) = self.at(blend);
        let (x, y) = (x - self.offset.0, y - self.offset.1);
        // Along its way, a tile a tile crossed: on a diagonal, a row and a
        // column at once.
        let along = if dx * dy < 0.0 { x - y } else { x + y };
        let walked = along * dx.abs().max(dy.abs()) / (dx.abs() + dy.abs());
        BOB * (std::f32::consts::PI * STEPS_PER_TILE * walked).sin().abs()
    }
}

/// How far through a hop begun at the tick `began` an entity is at `tick`,
/// of all of it (D-474).
fn risen(began: u64, tick: u64) -> f32 {
    let since = tick.saturating_add(1).saturating_sub(began).min(HOP_TICKS);
    since as f32 / HOP_TICKS as f32
}

/// Where an entity is: its corner, in tiles, and its level.
type Place = ((f32, f32), i32);

/// What a dynamic scene draws in one frame.
struct Frame {
    layers: Vec<Vec<Key>>,
    top: Vec<Key>,
    sprites: Vec<Vec<Sprite>>,
    points: BTreeMap<Entity, (f32, f32)>,
    /// Its creatures of pieces (D-559).
    stages: Vec<Stage>,
    /// The tiles such a creature is behind, each where it is (D-561).
    fronts: Vec<((f32, f32), u16)>,
}

/// Fog, resolved (D-293): its tiles by mask and variant, the bits of
/// what is known, and the period of its variants.
#[derive(Clone, Debug)]
struct Fog {
    tiles: Vec<u16>,
    known: Bits,
    period: usize,
}

/// How those that walk are drawn off the tiles they go by, resolved (D-670): the
/// component that says where to, and its words of across, down, the level and
/// whether it does; the bits of ground that is none; and what stands in the way.
#[derive(Clone, Debug)]
struct Strolling {
    way: u32,
    to: [usize; 4],
    ground: Vec<Bits>,
    stands: Vec<Stands>,
}

/// What stands in the way: a component, and how many tiles of what has it are so,
/// across and down, from where off its own.
#[derive(Clone, Copy, Debug)]
struct Stands {
    component: u32,
    size: (i32, i32),
    from: (i32, i32),
}

/// A signal source and every wire tile it lights, once per wire.
#[derive(Clone, Debug)]
struct Source {
    entity: Entity,
    tiles: Vec<usize>,
}

/// A world's drawing: what is where, how to read its levels, and the keys
/// of the last state seen, updated tile by tile.
#[derive(Clone, Debug)]
pub struct Scene {
    bounds: Bounds,
    /// The tiles the view shows first (D-455).
    start: Bounds,
    /// Where each tile's picture is in its square, in tiles: its left, top,
    /// width and height; all of it if the tileset says not (D-375).
    pictures: Vec<(f32, f32, f32, f32)>,
    /// Whether every update redraws entities from their positions.
    dynamic: bool,
    /// The position component and the offsets of its `x` and `y`.
    position: (u32, usize, usize),
    /// The offsets of its `dx` and `dy`, if it has them.
    nudge: Option<(usize, usize)>,
    /// The offset of its `z`, if it has one, and the level shown: a
    /// dynamic scene draws only what is on it (D-84).
    level_at: Option<usize>,
    level: i32,
    /// The tick the points below were read at.
    tick: Option<u64>,
    /// Where each drawn entity's top left corner is now, in tiles, and
    /// where it was at the tick before.
    points: BTreeMap<Entity, (f32, f32)>,
    before: BTreeMap<Entity, (f32, f32)>,
    /// Till what tick each entity that may hop is to stand, where it was
    /// when last looked at, and whether it is still to hop (D-476).
    minded: BTreeMap<Entity, (u64, Place, bool)>,
    /// Those hopping: how far through it each was when looked at before,
    /// and is now, and the tick it began.
    hops: BTreeMap<Entity, ((f32, f32), u64)>,
    /// How those that walk are drawn off the tiles they go by (D-670), and each
    /// that does, by its slot.
    strolls: Option<Strolling>,
    strolling: BTreeMap<u32, Stroll>,
    /// The component by which one entity is carried by another, and the
    /// field that names it: what a hopping dwarf holds hops with it.
    carried: Option<(u32, usize)>,
    /// In a dynamic scene, the sprites of each layer.
    sprites: Vec<Vec<Sprite>>,
    /// Its creatures of pieces, if it has any (D-559), and how many of the
    /// sprites on their layer are not theirs.
    cast: Option<Cast>,
    others: usize,
    rules: Vec<Rule>,
    /// In a dynamic scene, the ground drawn from bits, under the rules,
    /// and the floor under that, if any (D-147).
    ground: Vec<Ground>,
    floor: Option<Floor>,
    /// Over all else, fog where nothing is known (D-293).
    fog: Option<Fog>,
    drawn: Vec<Drawn>,
    rule_of_slot: Vec<Option<usize>>,
    sources: Vec<Source>,
    wire_tiles: (u16, u16),
    /// Wires crossing each tile.
    wired: Vec<u32>,
    /// The entity drawn on each tile, which hides wires there.
    cover: Vec<Option<usize>>,
    /// Lit wires crossing each tile.
    lit: Vec<u32>,
    source_lit: Vec<bool>,
    drawn_on: Vec<bool>,
    /// The keys of each layer, bottom first: one layer for a static
    /// scene, one a rule for a dynamic one.
    layers: Vec<Vec<Key>>,
    /// In a dynamic scene, the topmost key of each tile.
    top: Vec<Key>,
    fresh: bool,
}

/// Why a world could not be drawn with an appearance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneError {
    /// The appearance names a component the world lacks.
    UnknownComponent(String),
    /// The appearance names a field the component lacks.
    UnknownField(String),
    /// The appearance names a tile the tileset lacks.
    UnknownTile(String),
    /// The appearance names a tile group the tileset lacks.
    UnknownGroup(String),
}

pub(crate) fn field_index(
    world: &World,
    component: &str,
    field: &str,
) -> Result<(u32, usize), SceneError> {
    let id = world
        .component_id(component)
        .ok_or_else(|| SceneError::UnknownComponent(component.to_string()))?;
    let schema = &world.schemas()[usize::try_from(id).unwrap_or(usize::MAX)];
    let (offset, _) = schema
        .field(field)
        .ok_or_else(|| SceneError::UnknownField(format!("{component}.{field}")))?;
    Ok((id, usize::try_from(offset).unwrap_or(usize::MAX)))
}

fn tile(tileset: &Tileset, name: &str) -> Result<u16, SceneError> {
    tileset
        .index(name)
        .ok_or_else(|| SceneError::UnknownTile(name.to_string()))
}

impl Scene {
    /// Reads positions and wires from `world`.
    ///
    /// # Errors
    ///
    /// An appearance that does not match the world or the tileset.
    pub fn new(
        world: &World,
        appearance: &Appearance,
        tileset: &Tileset,
    ) -> Result<Self, SceneError> {
        let (position_id, _) = field_index(world, &appearance.position, "x")?;
        let (_, y_offset) = field_index(world, &appearance.position, "y")?;
        let (_, x_offset) = field_index(world, &appearance.position, "x")?;
        let nudge = field_index(world, &appearance.position, "dx")
            .and_then(|(_, dx)| Ok((dx, field_index(world, &appearance.position, "dy")?.1)))
            .ok();
        let level_at = field_index(world, &appearance.position, "z")
            .ok()
            .map(|(_, z)| z);
        let positions = world.set(position_id).map(|set| set.view());
        let position = |slot: u32| {
            positions
                .and_then(|column| column.get(slot))
                .map(|words| (words[x_offset].cast_signed(), words[y_offset].cast_signed()))
        };
        let rules = appearance
            .tiles
            .iter()
            .map(|rule| {
                let (component, field, through) = if let Some(through) = &rule.through {
                    let (component, at) = field_index(world, &rule.component, &through.field)?;
                    let (other, field) = field_index(world, &through.component, &rule.field)?;
                    (component, Some(field), Some((at, other)))
                } else if rule.field.is_empty() {
                    let component = world
                        .component_id(&rule.component)
                        .ok_or_else(|| SceneError::UnknownComponent(rule.component.clone()))?;
                    (component, None, None)
                } else {
                    let (component, field) = field_index(world, &rule.component, &rule.field)?;
                    (component, Some(field), None)
                };
                let names = if rule.group.is_empty() {
                    &rule.values
                } else {
                    tileset
                        .groups
                        .get(&rule.group)
                        .ok_or_else(|| SceneError::UnknownGroup(rule.group.clone()))?
                };
                let size = rule.size.unwrap_or((1, 1));
                // A picture in pieces is named by its first (D-292).
                let mut pieces = BTreeMap::new();
                let mut drawn_as = |tileset: &Tileset, name: &str| {
                    if !rule.pieces {
                        return tile(tileset, name);
                    }
                    let all = (0..size.0 * size.1)
                        .map(|piece| tile(tileset, &format!("{name}.{piece}")))
                        .collect::<Result<Vec<_>, _>>()?;
                    pieces.insert(all[0], all.clone());
                    Ok(all[0])
                };
                let values = names
                    .iter()
                    .map(|name| drawn_as(tileset, name))
                    .collect::<Result<Vec<_>, _>>()?;
                let (off, on) = match values.first() {
                    Some(&first) => (first, first),
                    // A marker is always on.
                    None if field.is_none() => {
                        let on = drawn_as(tileset, &rule.on)?;
                        (on, on)
                    }
                    None => (drawn_as(tileset, &rule.off)?, drawn_as(tileset, &rule.on)?),
                };
                let shift = if rule.pieces {
                    (-i64::from(size.0 / 2), -i64::from(size.1 / 2))
                } else {
                    (0, 0)
                };
                let period = usize::try_from(rule.period.max(1)).unwrap_or(1);
                let joined = if rule.autotile {
                    Some((autotiles(tileset, &rule.on, period)?, period))
                } else {
                    None
                };
                let without = rule
                    .without
                    .iter()
                    .map(|name| {
                        world
                            .component_id(name)
                            .ok_or_else(|| SceneError::UnknownComponent(name.clone()))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let over = rule
                    .over
                    .iter()
                    .map(|over| {
                        let other = appearance
                            .tiles
                            .iter()
                            .position(|other| other.component == over.rule)
                            .ok_or_else(|| SceneError::UnknownComponent(over.rule.clone()))?;
                        Ok((
                            tile(tileset, &over.tile)?,
                            other,
                            tile(tileset, &over.draws)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, SceneError>>()?;
                let (facing, pose) = match &rule.facing {
                    Some(facing) => {
                        let named = |name: &String| {
                            (!name.is_empty()).then(|| tile(tileset, name)).transpose()
                        };
                        let pose = (!facing.pose.is_empty())
                            .then(|| field_index(world, &rule.component, &facing.pose))
                            .transpose()?
                            .map(|(_, at)| at);
                        (
                            [
                                named(&facing.north)?,
                                named(&facing.east)?,
                                named(&facing.west)?,
                                named(&facing.south)?,
                            ],
                            pose,
                        )
                    }
                    None => ([None; 4], None),
                };
                let hop = rule
                    .facing
                    .as_ref()
                    .and_then(|facing| facing.hop.as_ref())
                    .filter(|_| appearance.dynamic)
                    .map(|(component, field)| field_index(world, component, field))
                    .transpose()?;
                // Each of its tiles in each look (D-419): the names it draws
                // with, each with each suffix, where the tileset has it.
                let variety = match rule.variety.as_ref().filter(|_| appearance.dynamic) {
                    Some(variety) => {
                        let mut names: Vec<&String> = rule.values.iter().collect();
                        names.extend([&rule.on, &rule.off]);
                        names.extend(rule.over.iter().map(|over| &over.draws));
                        if let Some(facing) = &rule.facing {
                            names.extend([
                                &facing.north,
                                &facing.east,
                                &facing.west,
                                &facing.south,
                            ]);
                        }
                        Some(looks(world, tileset, variety, names)?)
                    }
                    None => None,
                };
                let while_set = rule
                    .while_set
                    .as_ref()
                    .filter(|_| appearance.dynamic)
                    .map(|set| {
                        let (other, at) = field_index(world, &set.component, &set.field)?;
                        Ok::<_, SceneError>((other, at, tile(tileset, &set.tile)?))
                    })
                    .transpose()?;
                let gone = rule
                    .gone
                    .as_ref()
                    .map(|gone| {
                        let (_, at) = field_index(world, &rule.component, &gone.field)?;
                        Ok::<_, SceneError>((at, tile(tileset, &gone.tile)?))
                    })
                    .transpose()?;
                let joins = rule
                    .joins
                    .iter()
                    .map(|name| {
                        appearance
                            .tiles
                            .iter()
                            .position(|other| &other.component == name)
                            .ok_or_else(|| SceneError::UnknownComponent(name.clone()))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let follow = rule
                    .follow
                    .as_ref()
                    .map(|follow| {
                        let (_, at) = field_index(world, &rule.component, &follow.field)?;
                        Ok::<_, SceneError>((at, i64::from(follow.up)))
                    })
                    .transpose()?;
                let only = rule
                    .only
                    .as_ref()
                    .map(|only| {
                        let (_, at) = field_index(world, &rule.component, &only.field)?;
                        Ok::<_, SceneError>((at, only.values.clone()))
                    })
                    .transpose()?;
                let newest = rule
                    .follow
                    .as_ref()
                    .filter(|follow| !follow.newest.is_empty())
                    .map(|follow| {
                        Ok::<_, SceneError>(field_index(world, &rule.component, &follow.newest)?.1)
                    })
                    .transpose()?;
                let fit = rule.fit.as_ref().map(|fit| {
                    let size = tileset.tile_size.max(1) as f32;
                    (
                        fit.size as f32 / size,
                        fit.x as f32 / size,
                        fit.y as f32 / size,
                    )
                });
                let ground = (!rule.ground.is_empty())
                    .then(|| bits(world, &rule.ground))
                    .transpose()?;
                let toward = rule
                    .toward
                    .as_ref()
                    .filter(|_| appearance.dynamic)
                    .map(|toward| {
                        let (component, field) =
                            field_index(world, &toward.component, &toward.field)?;
                        let names = rule.values.iter().chain([&rule.on]);
                        let mut tiles = BTreeMap::new();
                        for name in names.filter(|name| !name.is_empty()) {
                            let own = tile(tileset, name)?;
                            let turned = ["n", "e", "s", "w"].map(|side| {
                                tileset.index(&format!("{name}-{side}")).unwrap_or(own)
                            });
                            tiles.insert(own, turned);
                        }
                        Ok::<_, SceneError>(Toward {
                            component,
                            field,
                            values: toward.values.clone(),
                            tiles,
                        })
                    })
                    .transpose()?;
                Ok(Rule {
                    ground,
                    toward,
                    fit,
                    follow,
                    newest,
                    only,
                    sign: rule.sign,
                    component,
                    field,
                    off,
                    on,
                    values,
                    size,
                    pieces,
                    shift,
                    joined,
                    joins,
                    through,
                    without,
                    over,
                    facing,
                    pose,
                    hop,
                    deeper: 0,
                    variety,
                    while_set,
                    gone,
                    figures: rule.figures.clone(),
                    behind: rule.behind,
                })
            })
            .collect::<Result<Vec<_>, SceneError>>()?;
        // A rule drawing below its entity's level is a rule of its own, after
        // the others, so drawn under them (D-419): its tile, drawn alone.
        let mut rules = rules;
        let lower = appearance
            .tiles
            .iter()
            .zip(&rules)
            .filter(|(rule, _)| appearance.dynamic && !rule.below.is_empty())
            .map(|(rule, own)| {
                let below = tile(tileset, &rule.below)?;
                Ok(Rule {
                    on: below,
                    off: below,
                    values: Vec::new(),
                    over: Vec::new(),
                    facing: [None; 4],
                    pose: None,
                    joined: None,
                    joins: Vec::new(),
                    pieces: BTreeMap::new(),
                    deeper: 1,
                    variety: None,
                    while_set: None,
                    gone: None,
                    ground: None,
                    toward: None,
                    figures: Vec::new(),
                    ..own.clone()
                })
            })
            .collect::<Result<Vec<_>, SceneError>>()?;
        rules.extend(lower);
        let ground = appearance
            .terrain
            .iter()
            .filter(|_| appearance.dynamic)
            .map(|rule| {
                let period = usize::try_from(rule.period.max(1)).unwrap_or(1);
                let (tiles, joins) = if rule.autotile {
                    let joins = if rule.joins.is_empty() {
                        &rule.component
                    } else {
                        &rule.joins
                    };
                    (
                        autotiles(tileset, &rule.tile, period)?,
                        Some(bits(world, joins)?),
                    )
                } else {
                    (vec![tile(tileset, &rule.tile)?], None)
                };
                Ok(Ground {
                    bits: bits(world, &rule.component)?,
                    tiles,
                    joins,
                    period,
                    beside: rule.beside,
                })
            })
            .collect::<Result<Vec<_>, SceneError>>()?;
        let floor = appearance
            .floor
            .as_ref()
            .filter(|_| appearance.dynamic)
            .map(|rule| {
                let period = usize::try_from(rule.period.max(1)).unwrap_or(1);
                Ok(Floor {
                    tiles: autotiles(tileset, &rule.tile, period)?,
                    surface: rule
                        .surface
                        .as_ref()
                        .map(|surface| autotiles(tileset, surface, period))
                        .transpose()?,
                    joins: bits(world, &rule.joins)?,
                    period,
                })
            })
            .transpose()?;
        let fog = appearance
            .fog
            .as_ref()
            .filter(|_| appearance.dynamic)
            .map(|rule| {
                let period = usize::try_from(rule.period.max(1)).unwrap_or(1);
                Ok(Fog {
                    tiles: autotiles(tileset, &rule.tile, period)?,
                    known: bits(world, &rule.component)?,
                    period,
                })
            })
            .transpose()?;
        let slots = world.entities().generations().len();
        let mut rule_of_slot = vec![None; slots];
        let mut drawn = Vec::new();
        for slot in 0..u32::try_from(slots).unwrap_or(u32::MAX) {
            let Some(at) = position(slot) else { continue };
            let rule = rules.iter().position(|rule| {
                world
                    .set(rule.component)
                    .is_some_and(|set| set.contains(slot))
            });
            if let Some(rule) = rule {
                rule_of_slot[usize::try_from(slot).unwrap_or(usize::MAX)] = Some(rule);
                drawn.push((slot, rule, at));
            }
        }
        let mut wires = Vec::new();
        let mut wire_tiles = (0, 0);
        if let Some(rule) = appearance.wires.as_ref().filter(|_| !appearance.dynamic) {
            wire_tiles = (tile(tileset, &rule.off)?, tile(tileset, &rule.on)?);
            for source in &rule.sources {
                let (id, offset) = field_index(world, &source.component, &source.field)?;
                let Some(set) = world.set(id) else { continue };
                let words = usize::try_from(set.words()).unwrap_or(1).max(1);
                for (&slot, words) in set.slots().iter().zip(set.values().chunks(words)) {
                    let entity =
                        Entity::from_words([words[offset], words[offset.saturating_add(1)]]);
                    if let (Some(to), Some(from)) = (position(slot), position(entity.slot)) {
                        wires.push((entity, path(from, to)));
                    }
                }
            }
        }
        let points = drawn.iter().map(|d: &(u32, usize, (i32, i32))| d.2).chain(
            wires
                .iter()
                .flat_map(|w: &(Entity, Vec<(i32, i32)>)| w.1.iter().copied()),
        );
        let sized = drawn
            .iter()
            .map(|&(_, rule, at): &(u32, usize, (i32, i32))| {
                let (w, h) = rules[rule].size;
                let (sx, sy) = rules[rule].shift;
                (
                    at.0.saturating_add_unsigned(w.saturating_sub(1))
                        .saturating_add(i32::try_from(sx).unwrap_or(0)),
                    at.1.saturating_add_unsigned(h.saturating_sub(1))
                        .saturating_add(i32::try_from(sy).unwrap_or(0)),
                )
            });
        // As wide and high as the world's settings say, if the appearance
        // names them and the world has them (D-455).
        let setting = |key: &String| {
            let given = world
                .systems()
                .iter()
                .find_map(|system| system.config.get(key));
            given.and_then(|&value| u32::try_from(value).ok())
        };
        let of_world = appearance
            .sized
            .as_ref()
            .and_then(|(across, down)| Some((0, 0, setting(across)?, setting(down)?)));
        let bounds = of_world.or(appearance.bounds).map_or_else(
            || bounds(points.chain(sized.collect::<Vec<_>>())),
            |(x, y, width, height)| Bounds {
                x,
                y,
                width,
                height,
            },
        );
        // What the view shows first: the box round what the appearance
        // says to start on, grown, within the bounds (D-455).
        let start = appearance
            .start
            .as_ref()
            .and_then(|(component, margin)| {
                let set = world.set(world.component_id(component)?)?;
                let round = self::bounds(set.slots().iter().filter_map(|&slot| position(slot)));
                (round.width > 0).then(|| round.grown(*margin).within(bounds))
            })
            .unwrap_or(bounds);
        if appearance.dynamic {
            drawn.clear();
        }
        let width = usize::try_from(bounds.width).unwrap_or(0);
        let tiles = width.saturating_mul(usize::try_from(bounds.height).unwrap_or(0));
        // Every drawn tile and wire tile is inside the bounds, which are
        // computed from them.
        let index = |(x, y): (i32, i32)| {
            let column = usize::try_from(x.saturating_sub(bounds.x)).unwrap_or(0);
            let row = usize::try_from(y.saturating_sub(bounds.y)).unwrap_or(0);
            row.saturating_mul(width).saturating_add(column)
        };
        let drawn: Vec<Drawn> = drawn
            .into_iter()
            .map(|(slot, rule, at)| Drawn {
                slot,
                rule,
                tile: index(at),
            })
            .collect();
        let mut by_source: BTreeMap<Entity, Vec<usize>> = BTreeMap::new();
        let mut wired = vec![0u32; tiles];
        for (source, path) in wires {
            for tile in path {
                let tile = index(tile);
                wired[tile] = wired[tile].saturating_add(1);
                by_source.entry(source).or_default().push(tile);
            }
        }
        let mut cover = vec![None; tiles];
        for (i, entity) in drawn.iter().enumerate() {
            cover[entity.tile] = Some(i);
        }
        let sources: Vec<Source> = by_source
            .into_iter()
            .map(|(entity, tiles)| Source { entity, tiles })
            .collect();
        let layers = if appearance.dynamic {
            rules
                .len()
                .max(1)
                .saturating_add(ground.len())
                .saturating_add(usize::from(floor.is_some()))
                .saturating_add(usize::from(fog.is_some()))
        } else {
            1
        };
        let size = tileset.tile_size.max(1) as f32;
        let pictures = tileset
            .tiles
            .iter()
            .map(|info| {
                info.bounds
                    .map_or((0.0, 0.0, 1.0, 1.0), |(x0, y0, x1, y1)| {
                        (
                            f32::from(x0) / size,
                            f32::from(y0) / size,
                            (f32::from(x1.saturating_sub(x0)) + 1.0) / size,
                            (f32::from(y1.saturating_sub(y0)) + 1.0) / size,
                        )
                    })
            })
            .collect();
        // What hangs from what, as the inspector reads it, if the world
        // has it.
        let links = appearance.inspect.as_ref().map(|inspect| &inspect.links);
        let carried = links.and_then(|links| field_index(world, &links.component, &links.to).ok());
        Ok(Self {
            pictures,
            bounds,
            start,
            dynamic: appearance.dynamic,
            position: (position_id, x_offset, y_offset),
            nudge,
            level_at,
            level: 0,
            tick: None,
            points: BTreeMap::new(),
            before: BTreeMap::new(),
            minded: BTreeMap::new(),
            hops: BTreeMap::new(),
            strolls: None,
            strolling: BTreeMap::new(),
            carried,
            sprites: vec![Vec::new(); layers],
            cast: None,
            others: 0,
            rules,
            ground,
            floor,
            fog,
            rule_of_slot,
            wire_tiles,
            lit: vec![0; tiles],
            source_lit: vec![false; sources.len()],
            drawn_on: vec![false; drawn.len()],
            layers: vec![vec![key(0); tiles]; layers],
            top: if appearance.dynamic {
                vec![key(0); tiles]
            } else {
                Vec::new()
            },
            wired,
            cover,
            sources,
            drawn,
            fresh: true,
        })
    }

    /// This scene, its creatures drawn of the pieces in `book` (D-559), as
    /// the rules of `appearance` with `figures` say.
    ///
    /// # Errors
    ///
    /// A component, a field or a figure there is not.
    pub fn figured(
        mut self,
        world: &World,
        appearance: &Appearance,
        tileset: &Tileset,
        book: Rc<Book>,
    ) -> Result<Self, SceneError> {
        let mut named = self.rules.iter().flat_map(|rule| &rule.figures);
        if let Some(none) = named.find(|name| !book.file.figures.contains_key(*name)) {
            return Err(SceneError::UnknownTile(none.clone()));
        }
        // What each kind of thing is drawn as, by the rule with the most.
        let kinds = |component: &str| {
            let rules = appearance.tiles.iter();
            let rules = rules.filter(|rule| rule.component == component);
            let names = rules.map(|rule| &rule.values).max_by_key(|it| it.len());
            let names = names.map_or(&[][..], Vec::as_slice).iter();
            names
                .map(|name| (name.clone(), tileset.index(name).unwrap_or(0)))
                .collect()
        };
        let strolls = book.file.strolls.as_ref().map(|by| {
            let field = |field: &str| field_index(world, &by.way, field);
            let (x, y, z) = (field(&by.to.0)?, field(&by.to.1)?, field(&by.to.2)?);
            let ground = by.ground.iter().map(|component| bits(world, component));
            let stands = by.stands.iter().map(|component| {
                let id = world.component_id(component);
                let id = id.ok_or_else(|| SceneError::UnknownComponent(component.clone()))?;
                let rule = self.rules.iter().find(|rule| rule.component == id);
                let (size, from) = rule.map_or(((1, 1), (0, 0)), |rule| (rule.size, rule.shift));
                let size = (size.0.cast_signed(), size.1.cast_signed());
                Ok(Stands {
                    component: id,
                    size,
                    from: (from.0 as i32, from.1 as i32),
                })
            });
            Ok::<_, SceneError>(Strolling {
                way: x.0,
                to: [x.1, y.1, z.1, field(&by.set)?.1],
                ground: ground.collect::<Result<_, _>>()?,
                stands: stands.collect::<Result<_, SceneError>>()?,
            })
        });
        self.strolls = strolls.transpose()?;
        self.cast = Some(Cast::new(world, book, self.position, kinds)?);
        Ok(self)
    }

    /// How each creature of pieces on the level shown is drawn off where it is,
    /// `ticks` after that was last asked (D-670, D-672).
    fn stroll(&self, world: &World, ticks: u64) -> BTreeMap<u32, Stroll> {
        let (id, x, y) = self.position;
        let word = |component: u32, slot: u32, at: usize| {
            let words = world.set(component)?.get(slot)?;
            words.get(at).map(|word| word.cast_signed())
        };
        let level = |slot: u32| self.level_at.and_then(|z| word(id, slot, z));
        let here = |slot: &u32| level(*slot).is_none_or(|level| level == self.level);
        let mut open = Open {
            bounds: self.bounds,
            closed: vec![false; self.top.len()],
        };
        for bits in self.strolls.iter().flat_map(|by| &by.ground) {
            let set = self.set_bits(world, *bits).into_iter();
            let all = open.closed.iter_mut().zip(set);
            all.for_each(|(closed, set)| *closed |= set);
        }
        for stands in self.strolls.iter().flat_map(|by| &by.stands) {
            let ((w, h), (dx, dy)) = (stands.size, stands.from);
            let component = stands.component;
            let slots = world.set(component).map_or(&[][..], |set| set.slots());
            for slot in slots.iter().copied().filter(|slot| here(slot)) {
                let at = word(id, slot, x).zip(word(id, slot, y));
                for ((x, y), nth) in at
                    .into_iter()
                    .flat_map(|at| (0..w * h).map(move |n| (at, n)))
                {
                    open.close((x + dx + nth % w, y + dy + nth / w));
                }
            }
        }
        let mut now = BTreeMap::new();
        let rules = self.rules.iter().enumerate();
        for (index, rule) in rules.filter(|rule| !rule.1.figures.is_empty()) {
            let slots = world.set(rule.component).map_or(&[][..], |set| set.slots());
            let drawn = slots.iter().copied().filter(|slot| here(slot));
            let drawn = drawn.filter_map(|slot| {
                let at = world.set(id).and_then(|set| set.get(slot))?;
                Some((slot, self.figure(world, index, slot)?, at))
            });
            for (slot, figure, at) in drawn {
                let whole = (at[x].cast_signed() as f32, at[y].cast_signed() as f32);
                let more = self.nudge.map_or((0.0, 0.0), |(dx, dy)| {
                    let fraction = |at: u32| at.cast_signed() as f32 / 65536.0;
                    (fraction(at[dx]), fraction(at[dy]))
                });
                let place = (whole.0 + more.0, whole.1 + more.1);
                // To where its way leads straight, or to the tile it is coming to.
                let to = self.strolls.as_ref().and_then(|by| {
                    let [x, y, z, set] = by.to.map(|at| word(by.way, slot, at));
                    let on = set? != 0 && level(slot).is_none_or(|level| z == Some(level));
                    on.then_some((x? as f32, y? as f32))
                });
                let cast = self.cast.as_ref();
                let nearer = cast.and_then(|cast| cast.nearer(world, figure, slot));
                let was = self.strolling.get(&slot).cloned();
                let was = was.unwrap_or_else(|| Stroll::new(place));
                let own = was.next(
                    place,
                    to.unwrap_or(whole),
                    nearer.unwrap_or_default(),
                    &open,
                    ticks,
                );
                now.insert(slot, own);
            }
        }
        now
    }

    /// How far from where it is the entity in `slot` is drawn: as it walks itself, or
    /// what carries it.
    fn strolled(&self, world: &World, slot: u32) -> (f32, f32) {
        let mut by = self.carriers(world, world.entities().entity_at(slot));
        by.find_map(|at| self.strolling.get(&at.slot))
            .map_or((0.0, 0.0), |it| it.off)
    }

    /// The figure the rule `rule` draws the entity in `slot` as, if any.
    fn figure(&self, world: &World, rule: usize, slot: u32) -> Option<&String> {
        let own = &self.rules[rule];
        let cast = self.cast.as_ref()?;
        let last = own.figures.len().checked_sub(1)?;
        let value = own.field.and_then(|field| {
            let words = world.set(own.component)?.get(slot)?;
            words.get(field).copied()
        });
        let value = usize::try_from(value.unwrap_or(0)).unwrap_or(last);
        let figure = own.figures.get(value.min(last))?;
        Some(cast.grown(world, figure, slot))
    }

    /// The layer all creatures of pieces are on: that of the first rule with
    /// any.
    fn stage(&self) -> Option<usize> {
        let first = self
            .rules
            .iter()
            .position(|rule| !rule.figures.is_empty())?;
        Some(self.layer(first))
    }

    /// The layer creatures are on, over all that lies on the floor: what lies
    /// there and is no thing, blood, is drawn just under it (D-573). Over all
    /// layers, in a scene with none.
    #[must_use]
    pub fn floor(&self) -> usize {
        self.stage().unwrap_or(self.layers.len())
    }

    /// The layer of the rule `rule`.
    fn layer(&self, rule: usize) -> usize {
        (self.layers.len().saturating_sub(1))
            .saturating_sub(usize::from(self.fog.is_some()))
            .saturating_sub(rule)
    }

    /// Draws the creatures of pieces as they are `blend` of the way from the
    /// tick before to now (D-559), before [`Self::sprites`] are asked for.
    pub fn pose(&mut self, blend: f32) {
        let stage = self.stage();
        let Some((cast, stage)) = self.cast.as_mut().zip(stage) else {
            return;
        };
        let layer = &mut self.sprites[stage];
        layer.truncate(self.others);
        layer.extend(cast.sprites(blend.clamp(0.0, 1.0)));
    }

    /// The one in `slot`, on its guard or as it strikes, close up (D-589), facing
    /// `way`; none, if it is no creature of pieces, or till it is drawn, some more of
    /// it each time this is asked.
    #[must_use]
    pub fn large(
        &self,
        world: &World,
        (slot, strikes): (u32, bool),
        way: u8,
    ) -> Option<crate::figure::large::Large> {
        let rules = self.rules.iter().enumerate();
        let mut of = rules.filter(|(_, rule)| {
            let set = world.set(rule.component);
            !rule.figures.is_empty() && set.is_some_and(|set| set.contains(slot))
        });
        let figure = of.find_map(|(rule, _)| self.figure(world, rule, slot))?;
        let cast = self.cast.as_ref()?;
        cast.large(world, figure, (slot, strikes), way)
    }

    /// Lets go of those that were asked for close up.
    pub fn let_go(&self) {
        self.cast.iter().for_each(Cast::let_go);
    }

    /// The pictures of creatures made since this was last asked, each with its
    /// cell of their texture (D-559).
    #[must_use]
    pub fn fresh(&self) -> Vec<(u16, Vec<u8>)> {
        self.cast.as_ref().map_or_else(Vec::new, Cast::fresh)
    }

    /// All the pictures of creatures drawn since [`Self::pose`], each with its
    /// cell.
    #[must_use]
    pub fn pictured(&self) -> Vec<(u16, Vec<u8>)> {
        self.cast.as_ref().map_or_else(Vec::new, Cast::used)
    }

    /// The level shown (D-84).
    #[must_use]
    pub fn shown_level(&self) -> i32 {
        self.level
    }

    /// Shows level `level` from the next update on.
    pub fn show_level(&mut self, level: i32) {
        self.level = level;
    }

    /// The tiles the scene covers.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// The tiles the view shows first: those the appearance says to
    /// start on, or all of them (D-455).
    #[must_use]
    pub fn start(&self) -> Bounds {
        self.start
    }

    fn level(&self, world: &World, slot: u32, rule: usize) -> bool {
        let rule = &self.rules[rule];
        world
            .set(rule.component)
            .and_then(|set| set.get(slot))
            .is_some_and(|words| {
                rule.field
                    .is_none_or(|field| words.get(field).is_some_and(|&word| word != 0))
            })
    }

    /// The tile `rule` draws for `tile` at `slot` walking from `from` to
    /// `to` (D-243): its tile for the way it walks most, north, east,
    /// west or south; still, its own, unless the rule's pose is not yet
    /// set, or it is still `sliding` between tiles: then it is drawn
    /// walking south, as it shows what it does only where it does it,
    /// once it is drawn there (D-416, D-419).
    fn facing(
        &self,
        world: &World,
        (rule, slot): (usize, u32),
        tile: u16,
        (from, to): ((f32, f32), (f32, f32)),
        sliding: bool,
    ) -> u16 {
        let rule = &self.rules[rule];
        let [north, east, west, south] = rule.facing;
        let (across, down) = (to.0 - from.0, to.1 - from.1);
        let arrived = rule.pose.is_none_or(|at| {
            !sliding
                && world
                    .set(rule.component)
                    .and_then(|set| set.get(slot))
                    .and_then(|words| words.get(at).copied())
                    .is_some_and(|value| value != 0)
        });
        let way = if across.abs() > down.abs() {
            if across > 0.0 { east } else { west }
        } else if down < 0.0 {
            north
        } else if down > 0.0 || !arrived {
            south
        } else {
            None
        };
        // A way it has no tile for is drawn walking south, while it is on
        // its way: never its task's own tile before it is there (D-426).
        way.or(south.filter(|_| !arrived)).unwrap_or(tile)
    }

    /// `tile` as `slot` looks, by `rule`'s variety, if it has one and a
    /// look of the tile (D-419).
    fn look(&self, world: &World, rule: usize, slot: u32, tile: u16) -> u16 {
        let found = self.rules[rule]
            .variety
            .as_ref()
            .and_then(|looks| Some((&looks.fields, looks.tiles.get(&tile)?)));
        let Some((fields, tiles)) = found else {
            return tile;
        };
        // Its look among them all: by each field in turn, round as many as
        // that field tells apart.
        let at = fields.iter().fold(0, |at, &(component, field, count)| {
            let value = world
                .set(component)
                .and_then(|set| set.get(slot))
                .and_then(|words| words.get(field).copied())
                .unwrap_or(0);
            let value = usize::try_from(value).unwrap_or(0);
            at * count + value.checked_rem(count).unwrap_or(0)
        });
        tiles.get(at).copied().unwrap_or(tile)
    }

    fn tile_of(&self, world: &World, slot: u32, rule: usize) -> u16 {
        let Some(last) = self.rules[rule].values.len().checked_sub(1) else {
            return if self.level(world, slot, rule) {
                self.rules[rule].on
            } else {
                self.rules[rule].off
            };
        };
        let rule = &self.rules[rule];
        let (component, slot) = match rule.through {
            Some((_, other)) => (other, self.through(world, slot, rule).unwrap_or(u32::MAX)),
            None => (rule.component, slot),
        };
        let value = world
            .set(component)
            .and_then(|set| set.get(slot))
            .zip(rule.field)
            .and_then(|(words, field)| words.get(field).copied())
            .unwrap_or(0);
        // By its sign (D-374): below nothing, nothing, above.
        let value = if rule.sign {
            match value.cast_signed().cmp(&0) {
                std::cmp::Ordering::Less => 0,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Greater => 2,
            }
        } else {
            value
        };
        rule.values[usize::try_from(value).unwrap_or(usize::MAX).min(last)]
    }

    /// The rows a lift of `up` thirty-seconds of a tile comes to, the nearest.
    fn rows(up: i64) -> i64 {
        up.saturating_add(16).div_euclid(32)
    }

    /// The slot of the entity `rule` reads through, from `slot`'s
    /// component, if it lives and has the component read (D-373).
    fn through(&self, world: &World, slot: u32, rule: &Rule) -> Option<u32> {
        let (at, other) = rule.through?;
        let words = world.set(rule.component)?.get(slot)?;
        let entity = Entity::new(*words.get(at)?, *words.get(at.saturating_add(1))?);
        (world.entities().is_alive(entity)
            && world
                .set(other)
                .is_some_and(|set| set.contains(entity.slot)))
        .then_some(entity.slot)
    }

    fn source_level(&self, world: &World, entity: Entity) -> bool {
        world.entities().is_alive(entity)
            && self
                .rule_of_slot
                .get(usize::try_from(entity.slot).unwrap_or(usize::MAX))
                .copied()
                .flatten()
                .is_some_and(|rule| self.level(world, entity.slot, rule))
    }

    fn tile_key(&self, tile: usize) -> Key {
        let (off, on) = self.wire_tiles;
        match self.cover[tile] {
            Some(i) => {
                let rule = &self.rules[self.drawn[i].rule];
                key(if self.drawn_on[i] { rule.on } else { rule.off })
            }
            // Only tiles with an entity or a wire are ever updated.
            None => key(if self.lit[tile] > 0 { on } else { off }),
        }
    }

    /// Reads the current state and updates the keys of the tiles whose
    /// entities or wires changed; returns those tiles. The first call
    /// computes every tile. Wires are drawn under entities, and a tile on
    /// several wires is lit if any is.
    pub fn update(&mut self, world: &World) -> Vec<usize> {
        if self.dynamic {
            if self.tick != Some(world.tick()) {
                self.before = std::mem::take(&mut self.points);
                let was = self.tick.unwrap_or(world.tick());
                self.tick = Some(world.tick());
                self.hop(world);
                if let Some(mut cast) = self.cast.take() {
                    let drawn = |slot| {
                        let rule = self.own_rule(world, slot);
                        rule.is_some_and(|rule| !self.rules[rule].figures.is_empty())
                    };
                    cast.read(world, drawn);
                    self.cast = Some(cast);
                    self.strolling = self.stroll(world, world.tick().saturating_sub(was));
                }
            }
            let frame = self.draw_all(world);
            let changed = (0..frame.top.len())
                .filter(|&tile| {
                    frame
                        .layers
                        .iter()
                        .zip(&self.layers)
                        .any(|(now, before)| now[tile] != before[tile])
                })
                .collect();
            (self.layers, self.top) = (frame.layers, frame.top);
            (self.sprites, self.points) = (frame.sprites, frame.points);
            self.others = self.stage().map_or(0, |stage| self.sprites[stage].len());
            if let Some(cast) = &mut self.cast {
                cast.enter(world, frame.stages, frame.fronts);
            }
            return changed;
        }
        let mut touched: Vec<usize> = Vec::new();
        if self.fresh {
            touched.extend(
                (0..self.layers[0].len())
                    .filter(|&tile| self.wired[tile] > 0 || self.cover[tile].is_some()),
            );
        }
        for i in 0..self.sources.len() {
            let lit = self.source_level(world, self.sources[i].entity);
            if lit != self.source_lit[i] {
                self.source_lit[i] = lit;
                for &tile in &self.sources[i].tiles {
                    self.lit[tile] = if lit {
                        self.lit[tile].saturating_add(1)
                    } else {
                        self.lit[tile].saturating_sub(1)
                    };
                    touched.push(tile);
                }
            }
        }
        for i in 0..self.drawn.len() {
            let on = self.level(world, self.drawn[i].slot, self.drawn[i].rule);
            if on != self.drawn_on[i] {
                self.drawn_on[i] = on;
                touched.push(self.drawn[i].tile);
            }
        }
        self.fresh = false;
        touched.sort_unstable();
        touched.dedup();
        touched.retain(|&tile| {
            let key = self.tile_key(tile);
            let changed = key != self.layers[0][tile];
            self.layers[0][tile] = key;
            changed
        });
        touched
    }

    /// How far through a hop the entity in `slot` is drawn, at the tick
    /// before and now: its own, or that of what carries it, through however
    /// many carry each other.
    fn hopping(&self, world: &World, slot: u32) -> (f32, f32) {
        if self.hops.is_empty() {
            return (0.0, 0.0);
        }
        self.carriers(world, world.entities().entity_at(slot))
            .find_map(|at| self.hops.get(&at))
            .map_or((0.0, 0.0), |&(risen, _)| risen)
    }

    /// `entity`, what carries it, what carries that, and so on.
    fn carriers<'a>(
        &'a self,
        world: &'a World,
        entity: Option<Entity>,
    ) -> impl Iterator<Item = Entity> + 'a {
        let carrier = move |at: &Entity| {
            let (component, field) = self.carried?;
            let words = world.set(component)?.get(at.slot)?;
            let by = Entity::new(*words.get(field)?, *words.get(field + 1)?);
            world.entities().is_alive(by).then_some(by)
        };
        // A thing in a pack, in a hand, on an arm, on a body: few.
        std::iter::successors(entity, carrier).take(16)
    }

    /// Notes who is told to stand a moment, to hop as soon as it stands
    /// still, and how far through it each hopping is (D-476).
    fn hop(&mut self, world: &World) {
        let (id, x_offset, y_offset) = self.position;
        let now = world.tick();
        let mut minded = BTreeMap::new();
        let hops = self.rules.iter().filter_map(|rule| {
            let (component, field) = rule.hop?;
            let sets = world.set(rule.component)?.slots();
            Some((rule, field, sets, world.set(component)?, world.set(id)?))
        });
        for (rule, field, slots, holds, positions) in hops {
            for &slot in slots {
                let without = |&other: &u32| world.set(other).is_some_and(|set| set.contains(slot));
                let found = world
                    .entities()
                    .entity_at(slot)
                    .zip(holds.get(slot))
                    .zip(positions.get(slot));
                let Some(((entity, words), at)) =
                    found.filter(|_| !rule.without.iter().any(without))
                else {
                    continue;
                };
                let fraction = |offset: Option<usize>| {
                    let bits = offset.and_then(|offset| at.get(offset));
                    bits.map_or(0.0, |bits| bits.cast_signed() as f32 / 65536.0)
                };
                let place = (
                    (
                        at[x_offset].cast_signed() as f32 + fraction(self.nudge.map(|at| at.0)),
                        at[y_offset].cast_signed() as f32 + fraction(self.nudge.map(|at| at.1)),
                    ),
                    self.level_at
                        .and_then(|z| at.get(z))
                        .map_or(0, |z| z.cast_signed()),
                );
                let hold = u64::from(words.get(field).copied().unwrap_or(0));
                let before = self.minded.get(&entity).copied();
                let still = before.is_some_and(|(_, was, _)| was == place);
                // Told anew, it is to hop; but not once it may go again.
                let told = before.is_some_and(|(was, _, waits)| waits || was != hold);
                let waits = told && now < hold;
                if !still {
                    // Shoved, or off already.
                    self.hops.remove(&entity);
                } else if waits {
                    self.hops.insert(entity, ((0.0, 0.0), now));
                }
                minded.insert(entity, (hold, place, waits && !still));
            }
        }
        // Each a tick, or as many as were passed over, farther through it,
        // till it is through.
        self.hops.retain(|entity, (along, began)| {
            *along = (along.1, risen(*began, now));
            minded.contains_key(entity) && along.0 < 1.0
        });
        self.minded = minded;
    }

    /// Every entity with a position, drawn where it is now by every rule
    /// that matches it, each on its rule's layer: rules listed first on the layers above, later
    /// slots over earlier ones, clipped to the bounds. One between tiles,
    /// or moved since the tick before, is a sprite on its layer instead.
    /// Returns the layers, bottom first, the topmost key of each tile,
    /// counting sprites on their tiles, the sprites of each layer, and
    /// where each entity is now.
    #[allow(clippy::too_many_lines)]
    fn draw_all(&self, world: &World) -> Frame {
        let tiles = self.top.len();
        let mut frame = Frame {
            layers: vec![vec![key(0); tiles]; self.layers.len()],
            top: vec![key(0); tiles],
            sprites: vec![Vec::new(); self.layers.len()],
            points: BTreeMap::new(),
            stages: Vec::new(),
            fronts: Vec::new(),
        };
        self.draw_ground(world, &mut frame);
        let (id, x_offset, y_offset) = self.position;
        let Some(positions) = world.set(id) else {
            return frame;
        };
        let generations = world.entities().generations();
        let width = i64::from(self.bounds.width);
        let height = i64::from(self.bounds.height);
        let level = self.level;
        let on_level = move |at: &[u32]| {
            self.level_at
                .is_none_or(|z| at.get(z).is_some_and(|&z| z.cast_signed() == level))
        };
        let word = |component: u32, slot: u32, at: usize| {
            world
                .set(component)
                .and_then(|set| set.get(slot))
                .and_then(|words| words.get(at).copied())
        };
        // Where an entity followed is (D-374).
        let followed = |rule: &Rule, slot: u32| -> Option<&[u32]> {
            let (at, _) = rule.follow?;
            let other = Entity::new(
                word(rule.component, slot, at)?,
                word(rule.component, slot, at.saturating_add(1))?,
            );
            world
                .entities()
                .is_alive(other)
                .then(|| positions.get(other.slot))
                .flatten()
                .filter(|at| on_level(at))
        };
        // On the level shown, or, for a rule that draws below its entity,
        // on the one above it (D-419).
        let on_level_of = move |at: &[u32], deeper: i32| {
            self.level_at.is_none_or(|z| {
                at.get(z)
                    .is_some_and(|&z| z.cast_signed().saturating_add(deeper) == level)
            })
        };
        // Every rule that matches, each on its own layer: each rule's own
        // entities looked at, those of its component, not every entity
        // with a place asked of every rule (D-455); put in order below.
        let mut drawn: Vec<(usize, u32, &[u32], i64)> = self
            .rules
            .iter()
            .enumerate()
            .flat_map(|(index, rule)| {
                let has = |component: u32, slot: u32| {
                    world.set(component).is_some_and(|set| set.contains(slot))
                };
                world
                    .set(rule.component)
                    .into_iter()
                    .flat_map(|set| set.slots().iter().copied())
                    .filter_map(move |slot| Some((slot, positions.get(slot)?)))
                    .filter(move |&(slot, at)| {
                        on_level_of(at, rule.deeper)
                            && !rule.without.iter().any(|&other| has(other, slot))
                            && (rule.through.is_none() || self.through(world, slot, rule).is_some())
                            && rule.only.as_ref().is_none_or(|(at, values)| {
                                word(rule.component, slot, *at)
                                    .is_some_and(|value| values.contains(&value))
                            })
                    })
                    .filter_map(move |(slot, at)| match rule.follow {
                        Some((_, up)) => Some((index, slot, followed(rule, slot)?, up)),
                        None => Some((index, slot, at, 0)),
                    })
            })
            .collect();
        // Of all drawn over one entity by rules keeping the newest, only
        // the newest entity's (D-375): the one followed known by where it
        // is, its position's words.
        let mut newest: BTreeMap<*const u32, (u32, u32)> = BTreeMap::new();
        for &(rule, slot, at, _) in &drawn {
            if let Some(field) = self.rules[rule].newest {
                let when = word(self.rules[rule].component, slot, field).unwrap_or(0);
                let kept = newest.entry(at.as_ptr()).or_insert((when, slot));
                if (when, slot) > *kept {
                    *kept = (when, slot);
                }
            }
        }
        drawn.retain(|&(rule, slot, at, _)| {
            self.rules[rule].newest.is_none()
                || newest
                    .get(&at.as_ptr())
                    .is_some_and(|&(_, kept)| kept == slot)
        });
        // Rules listed first are drawn last, on top.
        drawn.sort_by_key(|&(rule, slot, _, _)| (std::cmp::Reverse(rule), slot));
        let cell_of = |x: i64, y: i64| {
            let (column, row) = (x - i64::from(self.bounds.x), y - i64::from(self.bounds.y));
            ((0..width).contains(&column) && (0..height).contains(&row)).then(|| {
                (
                    column,
                    row,
                    usize::try_from(row * width + column).unwrap_or(0),
                )
            })
        };
        // The tiles each rule drawn by its neighbours covers (D-241), and
        // each rule another's tiles are drawn otherwise over (D-243).
        let needed = |index: usize| {
            self.rules[index].joined.is_some()
                || self.rules.iter().any(|rule| rule.joins.contains(&index))
                || self
                    .rules
                    .iter()
                    .any(|rule| rule.over.iter().any(|&(_, other, _)| other == index))
        };
        let covered: Vec<Option<Vec<bool>>> = (0..self.rules.len())
            .map(|index| {
                needed(index).then(|| {
                    let mut set = vec![false; tiles];
                    let (w, h) = self.rules[index].size;
                    let (sx, sy) = self.rules[index].shift;
                    for &(_, _, at, up) in drawn.iter().filter(|&&(rule, _, _, _)| rule == index) {
                        let (left, top) = (
                            i64::from(at[x_offset].cast_signed()) + sx,
                            i64::from(at[y_offset].cast_signed()) + sy - Self::rows(up),
                        );
                        for y in top..top + i64::from(h) {
                            for x in left..left + i64::from(w) {
                                if let Some((_, _, cell)) = cell_of(x, y) {
                                    set[cell] = true;
                                }
                            }
                        }
                    }
                    set
                })
            })
            .collect();
        // Each autotiled rule's neighbours: its own, and those of the
        // rules it joins (D-350).
        let joined: Vec<Option<Vec<bool>>> = (0..self.rules.len())
            .map(|index| {
                let own = covered[index].clone()?;
                let ground = self.rules[index]
                    .ground
                    .map(|bits| self.set_bits(world, bits));
                let theirs = self.rules[index]
                    .joins
                    .iter()
                    .filter_map(|&other| covered[other].as_ref())
                    .chain(ground.as_ref());
                Some(theirs.fold(own, |set, theirs| {
                    set.iter()
                        .zip(theirs)
                        .map(|(&mine, &on)| mine || on)
                        .collect()
                }))
            })
            .collect();
        // What each rule that turns turns towards, by tile (D-505).
        let beside: Vec<Option<BTreeSet<(i32, i32)>>> = self
            .rules
            .iter()
            .map(|rule| {
                let toward = rule.toward.as_ref()?;
                let set = world.set(toward.component)?;
                let there = set.slots().iter().filter_map(|&slot| {
                    let value = word(toward.component, slot, toward.field)?;
                    let at = positions.get(slot).filter(|at| on_level(at))?;
                    let place = (at[x_offset].cast_signed(), at[y_offset].cast_signed());
                    toward.values.contains(&value).then_some(place)
                });
                Some(there.collect())
            })
            .collect();
        let strolls = self.strolling.values().any(|it| it.off != (0.0, 0.0));
        for (rule, slot, at, up) in drawn {
            let tile = self.tile_of(world, slot, rule);
            let tile = self.turned(rule, tile, at, beside[rule].as_ref());
            let layer = self.layer(rule);
            let (left, top) = (
                i64::from(at[x_offset].cast_signed()),
                i64::from(at[y_offset].cast_signed()) - Self::rows(up),
            );
            // Fixed point, 16 bits of fraction.
            let (dx, dy) = self.nudge.map_or((0, 0), |(dx, dy)| {
                (at[dx].cast_signed(), at[dy].cast_signed())
            });
            let fraction = |bits: i32| bits as f32 / 65536.0;
            // A rule drawn where another is, so many thirty-seconds of a
            // tile above it, between rows as need be (D-374).
            // Where it stands, kept between ticks unlifted: the rules drawn
            // over one entity are lifted each its own way, and the point
            // the last of them kept moved the others from its height,
            // so a bubble jittered up and down over its speaker.
            let raise = up as f32 / 32.0;
            // Hopping (D-474), what it carries and what is over it with it.
            let speaker = self.rules[rule]
                .follow
                .and_then(|(field, _)| word(self.rules[rule].component, slot, field));
            let whose = speaker.unwrap_or(slot);
            // But not over one of pieces, which hops and steps in its own way, or
            // does not, at work or in a fight: a bubble over it, hopping and
            // stepping as tiles do, went up and down alone (D-622).
            let still = speaker.is_some_and(|speaker| {
                let own = self.own_rule(world, speaker);
                own.is_some_and(|own| self.figure(world, own, speaker).is_some())
            });
            let hop = self.hopping(world, whose);
            let off = strolls.then(|| self.strolled(world, whose));
            let off = off.unwrap_or_default();
            let stands = (
                left as f32 + fraction(dx) + off.0,
                top as f32 + Self::rows(up) as f32 + fraction(dy) + off.1,
            );
            let to = (stands.0, stands.1 - raise);
            let generation = generations.get(slot as usize).copied().unwrap_or(0);
            let entity = Entity::new(slot, generation);
            frame.points.insert(entity, stands);
            // What is over another comes from where that does, and not from where it
            // was itself: what is just said was nowhere yet, and stood a tick where
            // its speaker was only on its way to (D-622).
            let over = speaker.and_then(|speaker| world.entities().entity_at(speaker));
            let from = over
                .and_then(|over| self.before.get(&over))
                .or_else(|| self.before.get(&entity))
                .copied()
                .filter(|from| {
                    (from.0 - stands.0).abs() <= SNAP && (from.1 - stands.1).abs() <= SNAP
                })
                .map_or(to, |from| (from.0, from.1 - raise));
            let moving = from != to
                || hop.1 > 0.0
                || dx != 0
                || dy != 0
                || off != (0.0, 0.0)
                || self.rules[rule].follow.is_some();
            let set = self.rules[rule]
                .while_set
                .and_then(|(component, at, tile)| {
                    word(component, slot, at)
                        .filter(|&word| word != 0)
                        .map(|_| tile)
                });
            let gone = self.rules[rule].gone.and_then(|(at, tile)| {
                let component = self.rules[rule].component;
                let named = Entity::new(
                    word(component, slot, at)?,
                    word(component, slot, at.saturating_add(1))?,
                );
                (!world.entities().is_alive(named)).then_some(tile)
            });
            let tile = set.or(gone).unwrap_or_else(|| {
                self.facing(world, (rule, slot), tile, (from, to), dx != 0 || dy != 0)
            });
            // In a hand or worn, it is drawn with who has it (D-559).
            if self.cast.as_ref().is_some_and(|cast| cast.hides(slot)) {
                continue;
            }
            // A creature of pieces, but where it lies in another's tile.
            if let Some(figure) = self.figure(world, rule, slot) {
                let cell = cell_of(left, top);
                let within = |other: usize, cell: usize| {
                    covered[other].as_ref().is_some_and(|set| set[cell])
                };
                let over = cell.is_some_and(|(_, _, cell)| {
                    let mut over = self.rules[rule].over.iter();
                    over.any(|&(own, other, _)| own == tile && within(other, cell))
                });
                // Not before it is there (D-576): still on its way over the
                // last tile, it slid into bed lying down.
                let over = over && from == to;
                if let Some((_, _, cell)) = cell.filter(|_| !over) {
                    frame.top[cell] = key(self.look(world, rule, slot, tile));
                    let figure = figure.clone();
                    frame.stages.push(Stage {
                        entity,
                        figure,
                        from,
                        to,
                        goes: from != to
                            && self.strolling.get(&slot).is_none_or(|it| it.still == 0),
                        hop,
                    });
                }
                if !over {
                    continue;
                }
            }
            let (w, h) = self.rules[rule].size;
            // A picture in pieces from its corner, up and left of its tile
            // (D-292).
            let (sx, sy) = self.rules[rule].shift;
            let pieces = self.rules[rule].pieces.get(&tile);
            for y in top + sy..top + sy + i64::from(h) {
                for x in left + sx..left + sx + i64::from(w) {
                    if let Some((column, row, cell)) = cell_of(x, y) {
                        let piece = (y - top - sy) * i64::from(w) + (x - left - sx);
                        let tile = pieces
                            .and_then(|pieces| pieces.get(usize::try_from(piece).ok()?))
                            .copied()
                            .unwrap_or(tile);
                        let tile = match (&self.rules[rule].joined, &joined[rule]) {
                            (Some((tiles, period)), Some(set)) => {
                                self.by_neighbours(tiles, set, *period, (column, row))
                            }
                            _ => tile,
                        };
                        // Over another rule's tile, perhaps drawn otherwise
                        // (D-243).
                        let tile = self.rules[rule]
                            .over
                            .iter()
                            .find(|&&(own, other, _)| {
                                own == tile && covered[other].as_ref().is_some_and(|set| set[cell])
                            })
                            .map_or(tile, |&(_, _, draws)| draws);
                        // In its own look (D-419).
                        let tile = self.look(world, rule, slot, tile);
                        frame.top[cell] = key(tile);
                        if self.rules[rule].behind {
                            frame.fronts.push(((x as f32, y as f32), tile));
                        }
                        if let Some((size, middle_x, middle_y)) = self.rules[rule].fit {
                            // Fitted into a box, its middle where the box's is
                            // (D-375).
                            let (px, py, width, height) = self
                                .pictures
                                .get(usize::from(tile))
                                .copied()
                                .unwrap_or((0.0, 0.0, 1.0, 1.0));
                            let scale = (size / width.max(height)).min(1.0);
                            let shift = (
                                middle_x - (px + width / 2.0) * scale,
                                middle_y - (py + height / 2.0) * scale,
                            );
                            frame.sprites[layer].push(Sprite {
                                tile,
                                from: (from.0 + shift.0, from.1 + shift.1),
                                to: (to.0 + shift.0, to.1 + shift.1),
                                scale,
                                offset: (shift.0, shift.1 - raise),
                                hop,
                                still,
                            });
                        } else if moving {
                            let (across, down) = ((x - left) as f32, (y - top) as f32);
                            frame.sprites[layer].push(Sprite {
                                tile,
                                from: (from.0 + across, from.1 + down),
                                to: (to.0 + across, to.1 + down),
                                scale: 1.0,
                                offset: (across, down - raise),
                                hop,
                                still,
                            });
                        } else {
                            frame.layers[layer][cell] = key(tile);
                        }
                    }
                }
            }
        }
        self.draw_fog(world, &mut frame);
        frame
    }

    /// Fog on the top layer over every tile of the level shown that is
    /// not known, drawn by its neighbours under fog too (D-293).
    fn draw_fog(&self, world: &World, frame: &mut Frame) {
        let Some(fog) = &self.fog else { return };
        let width = i64::from(self.bounds.width);
        let fogged: Vec<bool> = self
            .set_bits(world, fog.known)
            .into_iter()
            .map(|known| !known)
            .collect();
        let top = self.layers.len().saturating_sub(1);
        for (cell, _) in fogged.iter().enumerate().filter(|&(_, &set)| set) {
            let at = i64::try_from(cell).unwrap_or(0);
            let tile =
                self.by_neighbours(&fog.tiles, &fogged, fog.period, (at % width, at / width));
            frame.layers[top][cell] = key(tile);
            frame.top[cell] = key(tile);
        }
    }

    /// Which tiles within the bounds `bits` sets on the level shown, row
    /// by row.
    fn set_bits(&self, world: &World, bits: Bits) -> Vec<bool> {
        let (width, height) = (i64::from(self.bounds.width), i64::from(self.bounds.height));
        let mut set = vec![false; usize::try_from(width * height).unwrap_or(0)];
        // A component no entity has sets nothing.
        let column = world.set(bits.component);
        let words = column.map_or(1, |column| {
            usize::try_from(column.words()).unwrap_or(1).max(1)
        });
        for chunk in column
            .map_or(&[][..], |column| column.values())
            .chunks(words)
        {
            let word = |offset: usize| i64::from(chunk[offset].cast_signed());
            if word(bits.z) != i64::from(self.level) {
                continue;
            }
            let (left, top) = (word(bits.cx) * SIDE, word(bits.cy) * SIDE);
            for (row, &line) in chunk[bits.rows..bits.rows + 16].iter().enumerate() {
                for bit in (0..16).filter(|bit| line >> bit & 1 == 1) {
                    let x = left + i64::from(bit) - i64::from(self.bounds.x);
                    let y = top + row as i64 - i64::from(self.bounds.y);
                    if (0..width).contains(&x) && (0..height).contains(&y) {
                        set[usize::try_from(y * width + x).unwrap_or(0)] = true;
                    }
                }
            }
        }
        set
    }

    /// The tile `tile` of the rule `rule` at `at`, turned towards the first
    /// side of it, north, east, south or west, that is of `beside` (D-505).
    fn turned(
        &self,
        rule: usize,
        tile: u16,
        at: &[u32],
        beside: Option<&BTreeSet<(i32, i32)>>,
    ) -> u16 {
        let (_, x, y) = self.position;
        let (x, y) = (at[x].cast_signed(), at[y].cast_signed());
        let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let turned = self.rules[rule]
            .toward
            .as_ref()
            .and_then(|toward| toward.tiles.get(&tile));
        turned
            .zip(beside)
            .and_then(|(turned, beside)| {
                let side = sides.iter().position(|(dx, dy)| {
                    beside.contains(&(x.saturating_add(*dx), y.saturating_add(*dy)))
                })?;
                Some(turned[side])
            })
            .unwrap_or(tile)
    }

    /// The tile of `tiles` for the tile at `(x, y)` within the bounds, by
    /// which of its neighbours `joined` sets, past the edge set, those at its
    /// corners too if the family has such tiles, and its place in a square of `period` (D-147).
    fn by_neighbours(
        &self,
        tiles: &[u16],
        joined: &[bool],
        period: usize,
        (x, y): (i64, i64),
    ) -> u16 {
        let (width, height) = (i64::from(self.bounds.width), i64::from(self.bounds.height));
        let set = |x: i64, y: i64| {
            !(0..width).contains(&x)
                || !(0..height).contains(&y)
                || joined[usize::try_from(y * width + x).unwrap_or(0)]
        };
        let mask = usize::from(set(x, y - 1))
            | usize::from(set(x + 1, y)) << 1
            | usize::from(set(x, y + 1)) << 2
            | usize::from(set(x - 1, y)) << 3;
        let corners = CORNERS
            .iter()
            .filter(|_| tiles.len() > 16 * period * period)
            .filter(|(.., (dx, dy))| set(x + dx, y + dy));
        let mask = corners.fold(mask, |mask, it| mask | it.0);
        let wrap = |at: i64| {
            usize::try_from(at.rem_euclid(i64::try_from(period).unwrap_or(1))).unwrap_or(0)
        };
        let (wx, wy) = (x + i64::from(self.bounds.x), y + i64::from(self.bounds.y));
        let variant = wrap(wx) + period * wrap(wy);
        tiles
            .get(mask * period * period + variant)
            .copied()
            .unwrap_or(0)
    }

    /// The ground on the level shown, on the bottom layers: the floor on
    /// every tile, if there is one, then each set bit of a terrain rule's
    /// chunks, within the bounds, or each not set of one drawn `beside`
    /// them; a rule drawn by its neighbours by them (D-147).
    fn draw_ground(&self, world: &World, frame: &mut Frame) {
        let width = i64::from(self.bounds.width);
        let below = usize::from(self.floor.is_some());
        if let Some(floor) = &self.floor {
            let joined = self.set_bits(world, floor.joins);
            let tiles = floor
                .surface
                .as_ref()
                .filter(|_| self.level == 0)
                .unwrap_or(&floor.tiles);
            for (cell, slot) in frame.layers[0].iter_mut().enumerate() {
                let at = i64::try_from(cell).unwrap_or(0);
                let tile =
                    self.by_neighbours(tiles, &joined, floor.period, (at % width, at / width));
                *slot = key(tile);
                frame.top[cell] = key(tile);
            }
        }
        let layers = self.ground.len();
        // Rules listed first are drawn last, on top.
        for (index, ground) in self.ground.iter().enumerate().rev() {
            let layer = below + layers.saturating_sub(1).saturating_sub(index);
            let own = self.set_bits(world, ground.bits);
            let joined = ground
                .joins
                .filter(|&joins| joins != ground.bits)
                .map(|joins| self.set_bits(world, joins));
            for (cell, _) in own
                .iter()
                .enumerate()
                .filter(|&(_, &set)| set != ground.beside)
            {
                let at = i64::try_from(cell).unwrap_or(0);
                let tile = match ground.joins {
                    Some(_) => self.by_neighbours(
                        &ground.tiles,
                        joined.as_deref().unwrap_or(&own),
                        ground.period,
                        (at % width, at / width),
                    ),
                    None => ground.tiles[0],
                };
                // Nothing of what is laid over the ground is seen here.
                if tile != 0 {
                    frame.layers[layer][cell] = key(tile);
                    frame.top[cell] = key(tile);
                }
            }
        }
    }

    /// The topmost key of each tile in the last state [`Scene::update`]
    /// read, row by row.
    #[must_use]
    pub fn keys(&self) -> &[Key] {
        if self.dynamic {
            &self.top
        } else {
            &self.layers[0]
        }
    }

    /// The keys of every layer, bottom first, each row by row.
    #[must_use]
    pub fn layers(&self) -> &[Vec<Key>] {
        &self.layers
    }

    /// The sprites of every layer, bottom first: none in a scene that is
    /// not dynamic.
    #[must_use]
    pub fn sprites(&self) -> &[Vec<Sprite>] {
        &self.sprites
    }

    /// The tile `slot` is drawn as by the first rule that draws it on its
    /// own, wherever it is, in a pack or a hand (D-427): what an inventory
    /// shows of it. None if no rule draws it so.
    #[must_use]
    pub fn icon(&self, world: &World, slot: u32) -> Option<u16> {
        let rule = self.own_rule(world, slot)?;
        Some(self.tile_of(world, slot, rule))
    }

    /// `slot` as it looks standing, wherever it is and whatever it is at: its
    /// own of the looks there are, a portrait (D-546). None if no rule draws it.
    #[must_use]
    pub fn face(&self, world: &World, slot: u32) -> Option<u16> {
        let rule = self.own_rule(world, slot)?;
        if let Some((cast, figure)) = self.cast.as_ref().zip(self.figure(world, rule, slot)) {
            return Some(cast.portrait(world, figure, slot));
        }
        let [.., south] = self.rules[rule].facing;
        let tile = south.unwrap_or_else(|| self.tile_of(world, slot, rule));
        Some(self.look(world, rule, slot, tile))
    }

    /// The first rule that draws `slot` on its own.
    fn own_rule(&self, world: &World, slot: u32) -> Option<usize> {
        let has = |component: u32| world.set(component).is_some_and(|set| set.contains(slot));
        let word = |component: u32, at: usize| {
            world
                .set(component)
                .and_then(|set| set.get(slot))
                .and_then(|words| words.get(at).copied())
        };
        self.rules.iter().position(|rule| {
            rule.follow.is_none()
                && rule.through.is_none()
                && has(rule.component)
                && !rule.without.iter().any(|&other| has(other))
                && rule.only.as_ref().is_none_or(|(at, values)| {
                    word(rule.component, *at).is_some_and(|value| values.contains(&value))
                })
        })
    }

    /// The tiles of the picture in pieces whose first is `tile`, row by row, as
    /// many across as down; none, if it is one tile alone (D-292).
    #[must_use]
    pub fn pieces(&self, tile: u16) -> &[u16] {
        let mut rules = self.rules.iter();
        let found = rules.find_map(|rule| rule.pieces.get(&tile));
        found.map_or(&[], Vec::as_slice)
    }

    /// Where in its tile the picture of `tile` is: its left and top, and
    /// how wide and high, each as a share of the tile (D-461). The whole
    /// tile, for one the tileset says nothing of.
    #[must_use]
    pub fn picture(&self, tile: u16) -> (f32, f32, f32, f32) {
        self.pictures
            .get(usize::from(tile))
            .copied()
            .unwrap_or((0.0, 0.0, 1.0, 1.0))
    }

    /// The tile a thing whose `component`'s drawn field is `value` is
    /// drawn with, by the first rule that draws `component` by a field:
    /// a kind's look, with no thing of it to look at (D-442).
    #[must_use]
    pub fn icon_of(&self, world: &World, component: &str, value: u32) -> Option<u16> {
        let id = world.component_id(component)?;
        let rule = self.rules.iter().find(|rule| {
            rule.component == id
                && rule.follow.is_none()
                && rule.through.is_none()
                && rule.field.is_some()
                && !rule.values.is_empty()
        })?;
        let last = rule.values.len().checked_sub(1)?;
        rule.values
            .get(usize::try_from(value).unwrap_or(usize::MAX).min(last))
            .copied()
    }

    /// Where `entity`'s top left corner is drawn `blend` of the way from
    /// the tick before to now, as its sprites are; none if it is not
    /// drawn. A camera that follows it looks here, so that it and what it
    /// follows move together, frame by frame (D-289).
    #[must_use]
    pub fn drawn_at(&self, entity: Entity, blend: f32) -> Option<(f32, f32)> {
        let to = *self.points.get(&entity)?;
        let from = self
            .before
            .get(&entity)
            .copied()
            .filter(|from| (from.0 - to.0).abs() <= SNAP && (from.1 - to.1).abs() <= SNAP)
            .unwrap_or(to);
        Some(
            Sprite {
                tile: 0,
                from,
                to,
                scale: 1.0,
                offset: (0.0, 0.0),
                hop: (0.0, 0.0),
                still: false,
            }
            .at(blend),
        )
    }
}

/// The tiles between two entities: along the source's row, then down the
/// reader's column, without either end.
#[must_use]
pub fn path(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let mut tiles = Vec::new();
    let step = |a: i32, b: i32| if b >= a { 1 } else { -1 };
    let (mut x, y) = from;
    while x != to.0 {
        x = x.saturating_add(step(x, to.0));
        tiles.push((x, y));
    }
    let mut y = y;
    while y != to.1 {
        y = y.saturating_add(step(y, to.1));
        tiles.push((x, y));
    }
    tiles.retain(|&tile| tile != to);
    tiles
}

fn bounds(points: impl Iterator<Item = (i32, i32)>) -> Bounds {
    let mut range: Option<(i32, i32, i32, i32)> = None;
    for (x, y) in points {
        range = Some(match range {
            None => (x, y, x, y),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
        });
    }
    range.map_or(Bounds::default(), |(x0, y0, x1, y1)| Bounds {
        x: x0,
        y: y0,
        width: x1.abs_diff(x0).saturating_add(1),
        height: y1.abs_diff(y0).saturating_add(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{TerrainRule, TileRule, parse_appearance};
    use crate::tileset::parse_tileset;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};

    fn schema(name: &str, fields: &[(&str, FieldKind)]) -> ComponentSchema {
        ComponentSchema {
            name: name.into(),
            version: 1,
            fields: fields
                .iter()
                .map(|(n, k)| FieldSchema {
                    name: (*n).into(),
                    kind: *k,
                    merge: None,
                    conserved: false,
                })
                .collect(),
        }
    }

    fn tileset() -> Tileset {
        parse_tileset(include_str!("../tests/data/tiles.ron")).unwrap()
    }

    fn appearance() -> Appearance {
        parse_appearance(include_str!("../tests/data/appearance.ron")).unwrap()
    }

    /// A lit gate at (0, 0), a gate at (3, 2) reading it, and a gate
    /// without position.
    fn world() -> World {
        let entity = |kind| (kind, FieldKind::Entity);
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("NandOut", &[("level", FieldKind::Bool)]),
                schema("SegmentLit", &[("level", FieldKind::Bool)]),
                schema("InputA", &[entity("source")]),
                schema("InputB", &[entity("source")]),
                schema("SegmentInput", &[entity("source")]),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (pos, nand, input_a, input_b) =
            (id("Position"), id("NandOut"), id("InputA"), id("InputB"));
        let clock_entity = world
            .spawn(vec![(pos, vec![0, 0]), (nand, vec![1])])
            .unwrap();
        world
            .spawn(vec![
                (pos, vec![3, 2]),
                (nand, vec![0]),
                (input_a, clock_entity.to_words().to_vec()),
                (input_b, Entity::NONE.to_words().to_vec()),
            ])
            .unwrap();
        world.spawn(vec![(nand, vec![1])]).unwrap();
        // Placed, but no rule draws it.
        world
            .spawn(vec![
                (pos, vec![1, 1]),
                (input_a, Entity::NONE.to_words().to_vec()),
            ])
            .unwrap();
        world
    }

    #[test]
    fn draws_entities_over_lit_wires() {
        let world = world();
        let scene = Scene::new(&world, &appearance(), &tileset()).unwrap();
        assert_eq!(
            scene.bounds(),
            Bounds {
                x: 0,
                y: 0,
                width: 4,
                height: 3
            }
        );
        let mut scene = scene;
        scene.update(&world);
        let keys = scene.keys();
        let at = |x: usize, y: usize| crate::index(keys[y * 4 + x]);
        let tiles = tileset();
        assert_eq!(at(0, 0), tiles.index("nand-on").unwrap());
        assert_eq!(at(3, 2), tiles.index("nand-off").unwrap());
        assert_eq!(at(1, 0), tiles.index("wire-on").unwrap());
        assert_eq!(at(3, 1), tiles.index("wire-on").unwrap());
        assert_eq!(at(1, 1), 0);
    }

    #[test]
    fn a_tile_on_a_lit_and_an_unlit_wire_is_lit() {
        let mut world = world();
        let id = |w: &World, name| w.component_id(name).unwrap();
        let (pos, nand, input_a) = (
            id(&world, "Position"),
            id(&world, "NandOut"),
            id(&world, "InputA"),
        );
        // An unlit gate at (0, 2) and a reader at (3, 0): its wire runs
        // along row 2 and up column 3, crossing the lit wire.
        let dark = world
            .spawn(vec![(pos, vec![0, 2]), (nand, vec![0])])
            .unwrap();
        world
            .spawn(vec![
                (pos, vec![3, 0]),
                (nand, vec![0]),
                (input_a, dark.to_words().to_vec()),
            ])
            .unwrap();
        let mut scene = Scene::new(&world, &appearance(), &tileset()).unwrap();
        scene.update(&world);
        let keys = scene.keys();
        let wire_on = tileset().index("wire-on").unwrap();
        assert_eq!(crate::index(keys[4 + 3]), wire_on);
        assert_eq!(
            crate::index(keys[2 * 4 + 1]),
            tileset().index("wire-off").unwrap()
        );
    }

    #[test]
    fn updates_only_the_tiles_that_changed() {
        let mut world = world();
        let mut scene = Scene::new(&world, &appearance(), &tileset()).unwrap();
        // The first update computes the gates and wire tiles.
        assert_eq!(scene.update(&world).len(), 6);
        assert!(scene.update(&world).is_empty());
        // The lit gate at (0, 0) goes dark: it and its four wire tiles change.
        let nand = world.component_id("NandOut").unwrap() as usize;
        let slot = world.sets()[nand].view().dense_index(0).unwrap() as usize;
        world.sets_mut()[nand].values_mut()[slot] = 0;
        let changed = scene.update(&world);
        assert_eq!(changed, vec![0, 1, 2, 3, 7]);
        let tiles = tileset();
        assert_eq!(
            crate::index(scene.keys()[1]),
            tiles.index("wire-off").unwrap()
        );
        assert_eq!(
            crate::index(scene.keys()[0]),
            tiles.index("nand-off").unwrap()
        );
        world.sets_mut()[nand].values_mut()[slot] = 1;
        assert_eq!(scene.update(&world), vec![0, 1, 2, 3, 7]);
        assert_eq!(
            crate::index(scene.keys()[1]),
            tiles.index("wire-on").unwrap()
        );
    }

    #[test]
    fn a_dynamic_scene_redraws_entities_where_they_are_now() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Wall", &[]),
                schema("NandOut", &[("level", FieldKind::Bool)]),
            ],
            0,
        )
        .unwrap();
        let id = |w: &World, name| w.component_id(name).unwrap();
        let (pos, wall, nand) = (
            id(&world, "Position"),
            id(&world, "Wall"),
            id(&world, "NandOut"),
        );
        // A wall two tiles wide, half outside the bounds; a gate at (3, 2);
        // a position without a rule.
        world
            .spawn(vec![
                (pos, vec![(-1i32).cast_unsigned(), 0]),
                (wall, vec![]),
            ])
            .unwrap();
        let gate = world
            .spawn(vec![(nand, vec![0]), (pos, vec![3, 2])])
            .unwrap();
        world.spawn(vec![(pos, vec![1, 1])]).unwrap();
        let rule = |component: &str, field: &str, size| TileRule {
            component: component.into(),
            field: field.into(),
            off: "nand-off".into(),
            on: "nand-on".into(),
            values: Vec::new(),
            group: String::new(),
            size,
            pieces: false,
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: None,
            only: None,
            sign: false,
            fit: None,
            period: 0,
            without: Vec::new(),
            over: Vec::new(),
            below: String::new(),
            variety: None,
            facing: None,
            while_set: None,
            gone: None,
            ground: String::new(),
            toward: None,
            figures: Vec::new(),
            behind: false,
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![
                rule("Wall", "", Some((2, 1))),
                rule("NandOut", "level", None),
            ],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 4, 3)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset()).unwrap();
        let tiles = tileset();
        assert_eq!(scene.update(&world), vec![0, 11]);
        assert_eq!(
            crate::index(scene.keys()[0]),
            tiles.index("nand-on").unwrap(),
            "a marker is on"
        );
        assert_eq!(
            crate::index(scene.keys()[11]),
            tiles.index("nand-off").unwrap()
        );
        let column = world.sets()[pos as usize]
            .view()
            .dense_index(gate.slot)
            .unwrap() as usize;
        world.sets_mut()[pos as usize].values_mut()[column * 2] = 2;
        assert_eq!(scene.update(&world), vec![10, 11]);
        // Listed values pick the tile, the last one past the end.
        let mut by_value = appearance.clone();
        by_value.tiles[1].values = vec!["nand-off".into(), "wire-off".into(), "wire-on".into()];
        let mut scene = Scene::new(&world, &by_value, &tiles).unwrap();
        let nand_column = world.sets()[nand as usize]
            .view()
            .dense_index(gate.slot)
            .unwrap() as usize;
        for (value, name) in [(0, "nand-off"), (1, "wire-off"), (9, "wire-on")] {
            world.sets_mut()[nand as usize].values_mut()[nand_column] = value;
            scene.update(&world);
            assert_eq!(crate::index(scene.keys()[10]), tiles.index(name).unwrap());
        }
        by_value.tiles[1].values = vec!["nope".into()];
        assert_eq!(
            Scene::new(&world, &by_value, &tiles).err(),
            Some(SceneError::UnknownTile("nope".into()))
        );
        // Or a group of the tileset gives them.
        let mut grouped = tiles.clone();
        grouped
            .groups
            .insert("levels".into(), vec!["nand-off".into(), "wire-on".into()]);
        by_value.tiles[1].group = "levels".into();
        let mut scene = Scene::new(&world, &by_value, &grouped).unwrap();
        scene.update(&world);
        assert_eq!(
            crate::index(scene.keys()[10]),
            tiles.index("wire-on").unwrap()
        );
        by_value.tiles[1].group = "none".into();
        assert_eq!(
            Scene::new(&world, &by_value, &grouped).err(),
            Some(SceneError::UnknownGroup("none".into()))
        );
        // A world without positions draws nothing.
        assert_eq!(scene.update(&World::new(vec![], 0).unwrap()), vec![0, 10]);
    }

    #[test]
    fn rules_listed_first_draw_on_top_and_markers_need_no_off_tile() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Wall", &[]),
                schema("Cursor", &[]),
            ],
            0,
        )
        .unwrap();
        let id = |w: &World, name| w.component_id(name).unwrap();
        let (pos, wall, cursor) = (
            id(&world, "Position"),
            id(&world, "Wall"),
            id(&world, "Cursor"),
        );
        // One entity, both a wall and a cursor: drawn by both rules.
        world
            .spawn(vec![(pos, vec![0, 0]), (wall, vec![]), (cursor, vec![])])
            .unwrap();
        let marker = |component: &str, on: &str| TileRule {
            component: component.into(),
            field: String::new(),
            off: String::new(),
            on: on.into(),
            values: Vec::new(),
            group: String::new(),
            size: None,
            pieces: false,
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: None,
            only: None,
            sign: false,
            fit: None,
            period: 0,
            without: Vec::new(),
            over: Vec::new(),
            below: String::new(),
            variety: None,
            facing: None,
            while_set: None,
            gone: None,
            ground: String::new(),
            toward: None,
            figures: Vec::new(),
            behind: false,
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![marker("Cursor", "wire-on"), marker("Wall", "nand-off")],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 1, 1)),
        };
        let tiles = tileset();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        assert_eq!(
            crate::index(scene.keys()[0]),
            tiles.index("wire-on").unwrap()
        );
        // Each rule on a layer of its own, the first rule's on top, so
        // the wall still shows under the cursor.
        let layers: Vec<u16> = scene
            .layers()
            .iter()
            .map(|layer| crate::index(layer[0]))
            .collect();
        assert_eq!(
            layers,
            vec![
                tiles.index("nand-off").unwrap(),
                tiles.index("wire-on").unwrap()
            ]
        );
    }

    #[test]
    fn a_marker_drawn_by_its_neighbours_joins_the_others_of_its_rule() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Pool", &[]),
                schema("Gate", &[]),
            ],
            0,
        )
        .unwrap();
        let (pos, pool, gate) = (
            world.component_id("Position").unwrap(),
            world.component_id("Pool").unwrap(),
            world.component_id("Gate").unwrap(),
        );
        // Water at tiles 0 and 1 of a row of three, and past the bounds.
        for x in [0, 1, 7] {
            world
                .spawn(vec![(pos, vec![x, 0]), (pool, vec![])])
                .unwrap();
        }
        let names: Vec<String> = ["empty".to_string(), "water".to_string()]
            .into_iter()
            .chain((0..16).map(|mask| format!("water-{mask}-0")))
            .collect();
        let tiles = Tileset {
            tiles: names
                .iter()
                .map(|name| crate::tileset::TileInfo {
                    cell: None,
                    name: name.clone(),
                    color: (0, 0, 0, 0),
                    bounds: None,
                    stands: false,
                })
                .collect(),
            ..tileset()
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Pool".into(),
                field: String::new(),
                off: String::new(),
                on: "water".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: true,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 1)),
        };
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let named = |name: &str| key(tiles.index(name).unwrap());
        // Tile 0 has water east and the edge round it; tile 1, open east.
        assert_eq!(
            scene.keys(),
            &[named("water-15-0"), named("water-13-0"), key(0)]
        );
        // Without its tiles, it cannot draw it.
        let short = Tileset {
            tiles: tiles.tiles[..11].to_vec(),
            ..tiles.clone()
        };
        assert!(Scene::new(&world, &appearance, &short).is_err());
        // A gate at tile 2, its rule joined by the water's (D-350): tile 1
        // now has a neighbour east, and is drawn closed all round.
        world
            .spawn(vec![(pos, vec![2, 0]), (gate, vec![])])
            .unwrap();
        let mut joining = appearance.clone();
        joining.tiles[0].joins = vec!["Gate".into()];
        joining.tiles.push(TileRule {
            component: "Gate".into(),
            on: "empty".into(),
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: None,
            only: None,
            sign: false,
            fit: None,
            ..joining.tiles[0].clone()
        });
        let mut scene = Scene::new(&world, &joining, &tiles).unwrap();
        scene.update(&world);
        assert_eq!(
            scene.keys()[..2],
            [named("water-15-0"), named("water-15-0")]
        );
        // Joining a rule there is none of, it cannot draw it.
        joining.tiles[0].joins = vec!["Nope".into()];
        assert!(Scene::new(&world, &joining, &tiles).is_err());
    }

    #[test]
    fn a_rule_through_another_entity_draws_by_that_ones_field() {
        // D-373: a bubble at each of tiles 0, 1 and 2, about a thing of
        // kind 1, about a body with no kind, and about a thing gone: the
        // first drawn as kind 1's tile, the others not at all.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Said", &[("about", FieldKind::Entity)]),
                schema("Item", &[("kind", FieldKind::U32)]),
            ],
            0,
        )
        .unwrap();
        let (pos, said, item) = (
            world.component_id("Position").unwrap(),
            world.component_id("Said").unwrap(),
            world.component_id("Item").unwrap(),
        );
        let thing = world.spawn(vec![(item, vec![1])]).unwrap();
        let body = world.spawn(vec![]).unwrap();
        let gone = world.spawn(vec![(item, vec![0])]).unwrap();
        for (x, about) in [(0, thing), (1, body), (2, gone)] {
            world
                .spawn(vec![
                    (pos, vec![x, 0]),
                    (said, vec![about.slot, about.generation]),
                ])
                .unwrap();
        }
        world.apply(vec![antwika_domain::command::Command::Despawn(gone)]);
        let names = ["empty", "kind-a", "kind-b"];
        let tiles = Tileset {
            tiles: names
                .iter()
                .map(|name| crate::tileset::TileInfo {
                    cell: None,
                    name: (*name).to_string(),
                    color: (0, 0, 0, 0),
                    bounds: None,
                    stands: false,
                })
                .collect(),
            ..tileset()
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Said".into(),
                field: "kind".into(),
                off: String::new(),
                on: String::new(),
                values: vec!["kind-a".into(), "kind-b".into()],
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: Some(crate::appearance::Through {
                    field: "about".into(),
                    component: "Item".into(),
                }),
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 1)),
        };
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let named = |name: &str| key(tiles.index(name).unwrap());
        assert_eq!(scene.keys(), &[named("kind-b"), key(0), key(0)]);
        // A kind's look with no thing of it (D-442): by a rule drawn by its
        // own component's field, past the last value the last; none by one
        // read through another, nor of a component there is not.
        assert_eq!(scene.icon_of(&world, "Said", 1), None);
        let mut own = appearance.clone();
        own.tiles[0].through = None;
        own.tiles[0].component = "Item".into();
        let drawn = Scene::new(&world, &own, &tiles).unwrap();
        let index = |name: &str| tiles.index(name).unwrap();
        assert_eq!(drawn.icon_of(&world, "Item", 0), Some(index("kind-a")));
        assert_eq!(drawn.icon_of(&world, "Item", 9), Some(index("kind-b")));
        assert_eq!(drawn.icon_of(&world, "Nope", 0), None);
        // By a rule of its own, a frame round what is said of, but another
        // once that is gone (D-491): an empty frame before.
        let mut framed = appearance.clone();
        framed.tiles[0].through = None;
        framed.tiles[0].field = String::new();
        framed.tiles[0].values = Vec::new();
        framed.tiles[0].on = "kind-a".into();
        framed.tiles[0].gone = Some(crate::appearance::Gone {
            field: "about".into(),
            tile: "kind-b".into(),
        });
        let mut frames = Scene::new(&world, &framed, &tiles).unwrap();
        frames.update(&world);
        let (there, not) = (named("kind-a"), named("kind-b"));
        assert_eq!(frames.keys(), &[there, there, not]);
        framed.tiles[0].gone.as_mut().unwrap().field = "nope".into();
        assert!(Scene::new(&world, &framed, &tiles).is_err());
        // A field the other component has not, refused.
        let mut bad = appearance.clone();
        bad.tiles[0].field = "nope".into();
        assert!(Scene::new(&world, &bad, &tiles).is_err());
    }

    #[test]
    fn a_rule_follows_another_entity_and_draws_only_for_some_values_by_sign() {
        // D-374: speakers at (0, 2), (1, 2) and (2, 2), each with a gossip
        // said at (0, 0), cold, even and warm; a chat; and a gossip by one
        // gone. Drawn: the gossips only, each a tile and a half above its
        // speaker, between rows, by its feeling's sign.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema(
                    "Said",
                    &[
                        ("speaker", FieldKind::Entity),
                        ("topic", FieldKind::U32),
                        ("feeling", FieldKind::I32),
                    ],
                ),
            ],
            0,
        )
        .unwrap();
        let (pos, said) = (
            world.component_id("Position").unwrap(),
            world.component_id("Said").unwrap(),
        );
        let speakers: Vec<Entity> = (0..3)
            .map(|x| world.spawn(vec![(pos, vec![x, 2])]).unwrap())
            .collect();
        let gone = world.spawn(vec![(pos, vec![2, 1])]).unwrap();
        let cold = (-5_i32).cast_unsigned();
        for (who, topic, feeling) in [
            (speakers[0], 4, cold),
            (speakers[1], 4, 0),
            (speakers[2], 4, 7),
            (speakers[0], 3, cold),
            (gone, 4, 7),
        ] {
            world
                .spawn(vec![
                    (pos, vec![0, 0]),
                    (said, vec![who.slot, who.generation, topic, feeling]),
                ])
                .unwrap();
        }
        world.apply(vec![antwika_domain::command::Command::Despawn(gone)]);
        let names = ["empty", "cold", "even", "warm"];
        let tiles = Tileset {
            tiles: names
                .iter()
                .map(|name| crate::tileset::TileInfo {
                    cell: None,
                    name: (*name).to_string(),
                    color: (0, 0, 0, 0),
                    bounds: None,
                    stands: false,
                })
                .collect(),
            ..tileset()
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Said".into(),
                field: "feeling".into(),
                off: String::new(),
                on: String::new(),
                values: vec!["cold".into(), "even".into(), "warm".into()],
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: Some(crate::appearance::Follow {
                    field: "speaker".into(),
                    up: 48,
                    newest: String::new(),
                }),
                only: Some(crate::appearance::Only {
                    field: "topic".into(),
                    values: vec![4],
                }),
                sign: true,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 3)),
        };
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let drawn: Vec<(u16, (f32, f32))> = scene
            .sprites()
            .iter()
            .flatten()
            .map(|sprite| (sprite.tile, sprite.to))
            .collect();
        let named = |name: &str| tiles.index(name).unwrap();
        assert_eq!(
            drawn,
            vec![
                (named("cold"), (0.0, 0.5)),
                (named("even"), (1.0, 0.5)),
                (named("warm"), (2.0, 0.5)),
            ]
        );
        // Following or looking at a field there is not, refused.
        let mut bad = appearance.clone();
        bad.tiles[0].follow.as_mut().unwrap().field = "nope".into();
        assert!(Scene::new(&world, &bad, &tiles).is_err());
        let mut bad = appearance.clone();
        bad.tiles[0].only.as_mut().unwrap().field = "nope".into();
        assert!(Scene::new(&world, &bad, &tiles).is_err());
    }

    #[test]
    fn what_follows_a_speaker_at_two_heights_moves_with_it_steadily() {
        // A speaker at (1, 1), a thing it said drawn by two rules over it,
        // a quarter and a tile and a quarter above; the speaker steps a
        // tile south: each moves a tile from where it was drawn. Before,
        // the point kept between ticks was the last rule's, lifted its
        // way, and the other moved from that height: a bubble jittered.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Said", &[("speaker", FieldKind::Entity)]),
            ],
            0,
        )
        .unwrap();
        let (pos, said) = (
            world.component_id("Position").unwrap(),
            world.component_id("Said").unwrap(),
        );
        let speaker = world.spawn(vec![(pos, vec![1, 1])]).unwrap();
        world
            .spawn(vec![
                (pos, vec![0, 0]),
                (said, vec![speaker.slot, speaker.generation]),
            ])
            .unwrap();
        let rule = |up: u32| TileRule {
            component: "Said".into(),
            field: String::new(),
            off: String::new(),
            on: "wire-on".into(),
            values: Vec::new(),
            group: String::new(),
            size: None,
            pieces: false,
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: Some(crate::appearance::Follow {
                field: "speaker".into(),
                up,
                newest: String::new(),
            }),
            only: None,
            sign: false,
            fit: None,
            period: 0,
            without: Vec::new(),
            over: Vec::new(),
            below: String::new(),
            variety: None,
            facing: None,
            while_set: None,
            gone: None,
            ground: String::new(),
            toward: None,
            figures: Vec::new(),
            behind: false,
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![rule(8), rule(40)],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 4, 4)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset()).unwrap();
        scene.update(&world);
        world.sets_mut()[pos as usize].values_mut()[1] = 2;
        world.set_tick(world.tick() + 1);
        scene.update(&world);
        let mut moved: Vec<(f32, f32)> = scene
            .sprites()
            .iter()
            .flatten()
            .map(|sprite| (sprite.to.1, sprite.to.1 - sprite.from.1))
            .collect();
        moved.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(moved, vec![(2.0 - 1.25, 1.0), (2.0 - 0.25, 1.0)]);
    }

    #[test]
    fn of_what_is_said_over_one_only_the_newest_is_drawn_fitted_into_its_box() {
        // D-375: a speaker at (1, 1), two things said by it, at ticks 5 and
        // 9, of kinds 0 and 1: only the one said at 9 drawn, its tile, whose
        // picture fills its square, fitted into a box half a tile a side,
        // its middle at the middle of the speaker's tile; the tile of kind
        // 0, a quarter of a tile in its middle, drawn as it is.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema(
                    "Said",
                    &[
                        ("speaker", FieldKind::Entity),
                        ("kind", FieldKind::U32),
                        ("said", FieldKind::U32),
                    ],
                ),
            ],
            0,
        )
        .unwrap();
        let (pos, said) = (
            world.component_id("Position").unwrap(),
            world.component_id("Said").unwrap(),
        );
        let speaker = world.spawn(vec![(pos, vec![1, 1])]).unwrap();
        for (kind, when) in [(0, 5), (1, 9)] {
            world
                .spawn(vec![
                    (pos, vec![0, 0]),
                    (said, vec![speaker.slot, speaker.generation, kind, when]),
                ])
                .unwrap();
        }
        let info = |name: &str, bounds| crate::tileset::TileInfo {
            cell: None,
            name: name.to_string(),
            color: (0, 0, 0, 0),
            bounds,
            stands: false,
        };
        let tiles = Tileset {
            tiles: vec![
                info("empty", None),
                info("small", Some((8, 8, 15, 15))),
                info("large", None),
            ],
            ..tileset()
        };
        let mut appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Said".into(),
                field: "kind".into(),
                off: String::new(),
                on: String::new(),
                values: vec!["small".into(), "large".into()],
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: Some(crate::appearance::Follow {
                    field: "speaker".into(),
                    up: 0,
                    newest: "said".into(),
                }),
                only: None,
                sign: false,
                fit: Some(crate::appearance::Fit {
                    size: tileset().tile_size / 2,
                    x: tileset().tile_size / 2,
                    y: tileset().tile_size / 2,
                }),
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 3)),
        };
        let drawn = |appearance: &Appearance| {
            let mut scene = Scene::new(&world, appearance, &tiles).unwrap();
            scene.update(&world);
            scene
                .sprites()
                .iter()
                .flatten()
                .map(|sprite| (sprite.tile, sprite.to, sprite.scale))
                .collect::<Vec<_>>()
        };
        let large = tiles.index("large").unwrap();
        assert_eq!(drawn(&appearance), vec![(large, (1.25, 1.25), 0.5)]);
        // Without keeping the newest, both; the small as it is.
        appearance.tiles[0].follow.as_mut().unwrap().newest = String::new();
        let small = tiles.index("small").unwrap();
        let mut both = drawn(&appearance);
        both.sort_by_key(|&(tile, ..)| tile);
        let quarter = 8.0 / tileset().tile_size as f32;
        assert_eq!(
            both[0],
            (small, (1.5 - 1.5 * quarter, 1.5 - 1.5 * quarter), 1.0)
        );
        assert_eq!(both[1], (large, (1.25, 1.25), 0.5));
        // Keeping the newest by a field there is not, refused.
        appearance.tiles[0].follow.as_mut().unwrap().newest = "nope".into();
        assert!(Scene::new(&world, &appearance, &tiles).is_err());
    }

    #[test]
    fn walks_wires_along_the_row_then_the_column() {
        assert_eq!(path((0, 0), (2, 2)), vec![(1, 0), (2, 0), (2, 1)]);
        assert_eq!(path((2, 2), (0, 1)), vec![(1, 2), (0, 2)]);
        assert!(path((1, 1), (1, 1)).is_empty());
        assert_eq!(bounds(std::iter::empty()), Bounds::default());
    }

    #[test]
    fn refuses_appearances_that_do_not_fit() {
        let world = world();
        let mut bad = appearance();
        bad.position = "Nope".into();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownComponent("Nope".into()))
        );
        let mut bad = appearance();
        bad.tiles[0].field = "nope".into();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownField("NandOut.nope".into()))
        );
        let mut bad = appearance();
        bad.tiles[0].component = "Nope".into();
        bad.tiles[0].field = String::new();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownComponent("Nope".into()))
        );
        let mut bad = appearance();
        bad.tiles[0].on = "nope".into();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownTile("nope".into()))
        );
        let mut bad = appearance();
        bad.tiles[0].ground = "Nope".into();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownComponent("Nope".into()))
        );
        let mut bad = appearance();
        bad.dynamic = true;
        bad.tiles[0].toward = Some(crate::appearance::Toward {
            component: "Nope".into(),
            field: "x".into(),
            values: Vec::new(),
        });
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownComponent("Nope".into()))
        );
        let mut no_wires = appearance();
        no_wires.wires = None;
        let mut scene = Scene::new(&world, &no_wires, &tileset()).unwrap();
        scene.update(&world);
        assert_eq!(
            scene
                .keys()
                .iter()
                .filter(|k| crate::index(**k) != 0)
                .count(),
            2
        );
    }

    #[test]
    fn fog_lies_over_what_is_not_known_drawn_by_its_neighbours() {
        // D-293: a row of four, the west two known: fog on the east two,
        // on the top layer, each by which of its neighbours are fog too,
        // past the edge counting as fog.
        let mut tiles = String::from(r#"(name: "empty", color: (0, 0, 0, 0)),"#);
        for mask in 0..16 {
            tiles.push_str(&format!(r#"(name: "f-{mask}-0", color: (0, 0, 0, 0)),"#));
        }
        let tileset = parse_tileset(&format!(
            "(tile_size: 16, columns: 16, image: \"x.png\", tiles: [{tiles}])"
        ))
        .unwrap();
        let rows: Vec<(String, FieldKind)> = ["cx", "cy", "z"]
            .into_iter()
            .map(|name| (name.to_string(), FieldKind::I32))
            .chain((0..16).map(|row| (format!("row{row}"), FieldKind::U32)))
            .collect();
        let fields: Vec<(&str, FieldKind)> = rows
            .iter()
            .map(|(name, kind)| (name.as_str(), *kind))
            .collect();
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Known", &fields),
            ],
            0,
        )
        .unwrap();
        let known = world.component_id("Known").unwrap();
        let mut words = vec![0; 19];
        words[3] = 0b0011;
        world.spawn(vec![(known, words)]).unwrap();
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: Vec::new(),
            terrain: Vec::new(),
            floor: None,
            fog: Some(crate::appearance::FogRule {
                tile: "f".into(),
                component: "Known".into(),
                period: 0,
            }),
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 4, 1)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset).unwrap();
        scene.update(&world);
        let top = scene.layers().last().unwrap();
        let drawn: Vec<u16> = top.iter().map(|&key| crate::index(key)).collect();
        let fog = |mask: u32| tileset.index(&format!("f-{mask}-0")).unwrap();
        assert_eq!(drawn, vec![0, 0, fog(1 + 2 + 4), fog(15)]);
        // Fog of tiles the tileset lacks cannot be drawn.
        let mut lacking = appearance;
        lacking.fog = Some(crate::appearance::FogRule {
            tile: "g".into(),
            component: "Known".into(),
            period: 0,
        });
        assert!(Scene::new(&world, &lacking, &tileset).is_err());
    }

    #[test]
    fn a_picture_in_pieces_is_drawn_round_its_tile() {
        // D-292: a rule of three by three in pieces draws `w.0` … `w.8`
        // from the tile up and left of its entity's, row by row.
        let mut tiles = String::from(r#"(name: "empty", color: (0, 0, 0, 0)),"#);
        for piece in 0..9 {
            tiles.push_str(&format!(r#"(name: "w.{piece}", color: (0, 0, 0, 0)),"#));
        }
        let tileset = parse_tileset(&format!(
            "(tile_size: 16, columns: 16, image: \"x.png\", tiles: [{tiles}])"
        ))
        .unwrap();
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Shop", &[]),
            ],
            0,
        )
        .unwrap();
        let (pos, shop) = (
            world.component_id("Position").unwrap(),
            world.component_id("Shop").unwrap(),
        );
        world
            .spawn(vec![(pos, vec![2, 2]), (shop, vec![])])
            .unwrap();
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Shop".into(),
                field: String::new(),
                off: "w".into(),
                on: "w".into(),
                values: Vec::new(),
                group: String::new(),
                size: Some((3, 3)),
                pieces: true,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 5, 5)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset).unwrap();
        scene.update(&world);
        let drawn = |x: usize, y: usize| crate::index(scene.layers()[0][y * 5 + x]);
        for piece in 0..9 {
            let (x, y) = (1 + piece % 3, 1 + piece / 3);
            assert_eq!(drawn(x, y), tileset.index(&format!("w.{piece}")).unwrap());
        }
        assert_eq!(drawn(0, 0), 0);
        assert_eq!(drawn(4, 4), 0);
        // Without its pieces, a picture cannot be drawn.
        let unpieced = Appearance {
            tiles: vec![TileRule {
                off: "v".into(),
                on: "v".into(),
                ..appearance.tiles[0].clone()
            }],
            ..appearance
        };
        assert!(Scene::new(&world, &unpieced, &tileset).is_err());
    }

    #[test]
    fn what_is_drawn_over_a_walker_steps_in_time_with_it() {
        // A walker crossing a tile, and its bubble, raised by most of a
        // tile and shifted a little: both rise and fall together (D-419).
        let walker = Sprite {
            tile: 0,
            from: (1.0, 2.0),
            to: (1.5, 2.0),
            scale: 1.0,
            offset: (0.0, 0.0),
            hop: (0.0, 0.0),
            still: false,
        };
        let bubble = Sprite {
            from: (1.3, 1.2),
            to: (1.8, 1.2),
            offset: (0.3, -0.8),
            ..walker
        };
        for blend in [0.1, 0.3, 0.6, 0.9] {
            assert!(
                (walker.bob(blend) - bubble.bob(blend)).abs() < 1e-5,
                "{blend}"
            );
        }
    }

    #[test]
    fn things_between_tiles_or_moving_are_sprites_drawn_between() {
        let mut world = World::new(
            vec![
                schema(
                    "Position",
                    &[
                        ("x", FieldKind::I32),
                        ("y", FieldKind::I32),
                        ("dx", FieldKind::Fx),
                        ("dy", FieldKind::Fx),
                    ],
                ),
                schema("Wall", &[]),
            ],
            0,
        )
        .unwrap();
        let (pos, wall) = (
            world.component_id("Position").unwrap(),
            world.component_id("Wall").unwrap(),
        );
        let half = 1u32 << 15;
        // A wall half a tile right of (1, 0), one resting on (3, 0), and
        // one on (0, 2) that will jump.
        for at in [[1, 0, half, 0], [3, 0, 0, 0], [0, 2, 0, 0]] {
            world
                .spawn(vec![(pos, at.to_vec()), (wall, vec![])])
                .unwrap();
        }
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Wall".into(),
                field: String::new(),
                off: "nand-on".into(),
                on: "nand-on".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 8, 3)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset()).unwrap();
        let gate = tileset().index("nand-on").unwrap();
        scene.update(&world);
        let sprite = |from, to| Sprite {
            tile: gate,
            from,
            to,
            scale: 1.0,
            offset: (0.0, 0.0),
            hop: (0.0, 0.0),
            still: false,
        };
        assert_eq!(scene.sprites(), &[vec![sprite((1.5, 0.0), (1.5, 0.0))]]);
        // D-404: standing, it does not step; walking, it rises at the
        // quarter of a tile, a step's middle, and is down at the half, in
        // any direction.
        assert!(sprite((1.5, 0.0), (1.5, 0.0)).bob(0.5).abs() < f32::EPSILON);
        for to in [(2.0, 0.0), (1.0, 1.0), (2.0, 1.0), (2.0, -1.0)] {
            let walking = sprite((1.0, 0.0), to);
            assert!((walking.bob(0.25) - BOB).abs() < 1e-4, "{to:?}");
            assert!(walking.bob(0.5) < 1e-4, "{to:?}");
        }
        // Every wall counts on its tile; only the resting ones are on the
        // grid.
        assert_eq!(crate::index(scene.keys()[1]), gate);
        assert_eq!(crate::index(scene.layers()[0][1]), 0);
        assert_eq!(crate::index(scene.layers()[0][3]), gate);
        // A tick later the resting wall has moved a tile and the third
        // five: the first slides, the second is drawn where it is now.
        let values = world.sets_mut()[pos as usize].values_mut();
        (values[4], values[8]) = (4, 5);
        world.set_tick(1);
        scene.update(&world);
        assert_eq!(
            scene.sprites(),
            &[vec![
                sprite((1.5, 0.0), (1.5, 0.0)),
                sprite((3.0, 0.0), (4.0, 0.0)),
            ]]
        );
        assert_eq!(crate::index(scene.layers()[0][2 * 8 + 5]), gate);
        assert_eq!(scene.sprites()[0][1].at(0.25), (3.25, 0.0));
        assert_eq!(scene.sprites()[0][1].at(2.0), (4.0, 0.0));
        // Where each is drawn, between the ticks, as its sprite: the one
        // that jumped where it is now; none for what is not there.
        let drawn = |slot| scene.drawn_at(Entity::new(slot, 0), 0.25);
        assert_eq!(drawn(1), Some((3.25, 0.0)));
        assert_eq!(drawn(2), Some((5.0, 2.0)));
        assert_eq!(drawn(9), None);
        // Drawn again in the same tick, it still slides from where it was.
        scene.update(&world);
        assert_eq!(scene.sprites()[0].len(), 2);
    }

    #[test]
    fn a_rule_skips_some_draws_otherwise_over_another_and_faces_its_way() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Mind", &[]),
                schema("Bed", &[]),
                schema("Goat", &[]),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (pos, mind, bed, goat) = (id("Position"), id("Mind"), id("Bed"), id("Goat"));
        // A bed at (0, 1) with a dwarf on it, a goat at (2, 1), a dwarf at
        // (4, 1).
        world.spawn(vec![(pos, vec![0, 1]), (bed, vec![])]).unwrap();
        world
            .spawn(vec![(pos, vec![0, 1]), (mind, vec![])])
            .unwrap();
        world
            .spawn(vec![(pos, vec![2, 1]), (mind, vec![]), (goat, vec![])])
            .unwrap();
        world
            .spawn(vec![(pos, vec![4, 1]), (mind, vec![])])
            .unwrap();
        let marker = |component: &str, on: &str| TileRule {
            component: component.into(),
            field: String::new(),
            off: String::new(),
            on: on.into(),
            values: Vec::new(),
            group: String::new(),
            size: None,
            pieces: false,
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: None,
            only: None,
            sign: false,
            fit: None,
            period: 0,
            without: Vec::new(),
            over: Vec::new(),
            below: String::new(),
            variety: None,
            facing: None,
            while_set: None,
            gone: None,
            ground: String::new(),
            toward: None,
            figures: Vec::new(),
            behind: false,
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![
                TileRule {
                    without: vec!["Goat".into()],
                    over: vec![crate::appearance::Over {
                        tile: "nand-on".into(),
                        rule: "Bed".into(),
                        draws: "segment-on".into(),
                    }],
                    below: String::new(),
                    variety: None,
                    facing: Some(crate::appearance::Facing {
                        north: "segment-off".into(),
                        east: "wire-on".into(),
                        west: "wire-off".into(),
                        ..crate::appearance::Facing::default()
                    }),
                    ..marker("Mind", "nand-on")
                },
                marker("Bed", "nand-off"),
            ],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 6, 2)),
        };
        let tiles = tileset();
        let named = |name: &str| tiles.index(name).unwrap();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let top = |scene: &Scene, x: usize| crate::index(scene.keys()[6 + x]);
        // The dwarf on the bed is drawn in it; the goat is not drawn as a
        // mind; the other dwarf, still, shows its own tile.
        assert_eq!(top(&scene, 0), named("segment-on"));
        assert_eq!(top(&scene, 2), 0);
        assert_eq!(top(&scene, 4), named("nand-on"));
        // Walking east, west and north, it shows each way's tile.
        let mut walk = |world: &mut World, x: u32, y: u32| {
            let values = world.sets_mut()[pos as usize].values_mut();
            (values[6], values[7]) = (x, y);
            let tick = world.tick() + 1;
            world.set_tick(tick);
            scene.update(world);
            scene.sprites()[1][0].tile
        };
        assert_eq!(walk(&mut world, 5, 1), named("wire-on"));
        assert_eq!(walk(&mut world, 4, 1), named("wire-off"));
        assert_eq!(walk(&mut world, 4, 0), named("segment-off"));
        // A rule over a component no rule selects is an error.
        let mut stray = appearance.clone();
        stray.tiles[0].over[0].rule = "Goat".into();
        assert!(Scene::new(&world, &stray, &tiles).is_err());
        // So is a component without that the world does not know.
        let mut stray = appearance.clone();
        stray.tiles[0].without = vec!["Nope".into()];
        assert!(Scene::new(&world, &stray, &tiles).is_err());
    }

    #[test]
    fn one_told_to_stand_hops_once_it_is_still_with_what_it_carries() {
        // D-474, D-476.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Mind", &[]),
                schema("Destination", &[("hold", FieldKind::U32)]),
                schema(
                    "Held",
                    &[("to", FieldKind::Entity), ("how", FieldKind::U32)],
                ),
            ],
            0,
        )
        .unwrap();
        let id = |name: &str| world.component_id(name).unwrap();
        let (pos, mind, to, held) = (id("Position"), id("Mind"), id("Destination"), id("Held"));
        let dwarf = world
            .spawn(vec![(pos, vec![1, 1]), (mind, vec![]), (to, vec![0])])
            .unwrap();
        let [slot, generation] = dwarf.to_words();
        world
            .spawn(vec![(pos, vec![1, 1]), (held, vec![slot, generation, 2])])
            .unwrap();
        // One lying about, carried by nobody.
        let nobody = Entity::NONE.to_words();
        world
            .spawn(vec![
                (pos, vec![0, 0]),
                (held, vec![nobody[0], nobody[1], 0]),
            ])
            .unwrap();
        let rules = r#"(position: "Position", tileset: "", dynamic: true, bounds: Some((0, 0, 9, 4)), background: (0, 0, 0), tiles: [
            (component: "Mind", field: "", on: "nand-on", facing: Some((south: "wire-on", hop: Some(("Destination", "hold"))))),
            (component: "Held", field: "", on: "wire-off"),
        ], inspect: Some((links: (component: "Held", to: "to", how: "how", part: 1, held: 2, inside: 3, worn: 4), select: [], names: [], sections: [])))"#;
        let appearance = crate::appearance::parse_appearance(rules).unwrap();
        let tiles = tileset();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        // `by` ticks on, at column `x`, told to stand till `hold`: how far
        // through a hop each thing drawn hopping was, and is.
        let mut play = |x: u32, hold: u32, by: u64| {
            world.sets_mut()[to as usize].values_mut()[0] = hold;
            let at = world.sets_mut()[pos as usize].values_mut();
            (at[0], at[2]) = (x, x);
            let tick = world.tick() + by;
            world.set_tick(tick);
            scene.update(&world);
            let sprites = scene.sprites().iter().flatten();
            let hops: Vec<(f32, f32)> = sprites.map(|s| s.hop).filter(|hop| hop.1 > 0.0).collect();
            hops
        };
        assert!(play(1, 0, 1).is_empty(), "told nothing");
        // Told as it comes to the end of a step, not till it is still.
        assert!(play(2, 20, 1).is_empty());
        // It and what it carries, not the other, once, and no more.
        for along in [(0.0, 0.2), (0.2, 0.4), (0.4, 0.6), (0.6, 0.8), (0.8, 1.0)] {
            assert_eq!(play(2, 20, 1), vec![along; 2]);
        }
        assert!(play(2, 20, 1).is_empty());
        assert!(play(2, 20, 1).is_empty());
        // Ticks passed over, fast-forwarding, it is so much farther on.
        assert_eq!(play(2, 60, 1), vec![(0.0, 0.2); 2]);
        assert_eq!(play(2, 60, 3), vec![(0.2, 0.8); 2]);
        // Shoved off its tile, it hops no more.
        assert!(play(3, 60, 1).is_empty());
        assert!(play(3, 60, 1).is_empty());
        // Told to stand till a tick gone by, not at all.
        assert!(play(3, 2, 1).is_empty());
        // Halfway through, it is as high as it gets.
        let sprite = Sprite {
            tile: 0,
            from: (0.0, 0.0),
            to: (0.0, 0.0),
            scale: 1.0,
            offset: (0.0, 0.0),
            hop: (0.4, 0.6),
            still: false,
        };
        assert!((sprite.bob(0.5) - HOP).abs() < 1e-6 && sprite.bob(0.0) < HOP);
        // A field the component lacks is an error.
        let mut stray = appearance.clone();
        stray.tiles[0].facing.as_mut().unwrap().hop = Some(("Destination".into(), "nope".into()));
        assert!(Scene::new(&world, &stray, &tiles).is_err());
    }

    #[test]
    fn what_has_not_come_where_it_goes_is_drawn_walking_even_standing() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema(
                    "Mind",
                    &[("task", FieldKind::U32), ("working", FieldKind::Bool)],
                ),
            ],
            0,
        )
        .unwrap();
        let (pos, mind) = (
            world.component_id("Position").unwrap(),
            world.component_id("Mind").unwrap(),
        );
        // A dwarf at (1, 0) on its way, not yet working.
        world
            .spawn(vec![(pos, vec![1, 0]), (mind, vec![0, 0])])
            .unwrap();
        let rule = TileRule {
            ground: String::new(),
            toward: None,
            figures: Vec::new(),
            behind: false,
            while_set: None,
            gone: None,
            component: "Mind".into(),
            field: String::new(),
            off: String::new(),
            on: "nand-on".into(),
            values: Vec::new(),
            group: String::new(),
            size: None,
            pieces: false,
            autotile: false,
            joins: Vec::new(),
            through: None,
            follow: None,
            only: None,
            sign: false,
            fit: None,
            period: 0,
            without: Vec::new(),
            over: Vec::new(),
            below: String::new(),
            variety: None,
            facing: Some(crate::appearance::Facing {
                south: "wire-on".into(),
                pose: "working".into(),
                ..crate::appearance::Facing::default()
            }),
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![rule],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 3)),
        };
        let tiles = tileset();
        let named = |name: &str| tiles.index(name).unwrap();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        let top = |scene: &Scene| crate::index(scene.keys()[1]);
        // Standing, not yet where it goes: walking, facing the viewer.
        scene.update(&world);
        assert_eq!(top(&scene), named("wire-on"));
        // Walking south, the same.
        let step = |world: &mut World, y: u32, working: u32| {
            world.sets_mut()[pos as usize].values_mut()[1] = y;
            world.sets_mut()[mind as usize].values_mut()[1] = working;
            let tick = world.tick() + 1;
            world.set_tick(tick);
        };
        step(&mut world, 1, 0);
        scene.update(&world);
        assert_eq!(scene.sprites()[0][0].tile, named("wire-on"));
        // Come where it goes, at work: its own tile.
        step(&mut world, 1, 1);
        scene.update(&world);
        assert_eq!(crate::index(scene.keys()[4]), named("nand-on"));
        // Walking east, a way it has no tile for, on its way again: walking
        // still, never its own tile before it is there (D-426).
        world.sets_mut()[pos as usize].values_mut()[0] = 2;
        step(&mut world, 1, 0);
        scene.update(&world);
        assert_eq!(scene.sprites()[0][0].tile, named("wire-on"));
        // Asleep, it lies, though it is at no task (D-491): before, it stood
        // in its bed, but for a tick now and then.
        let mut lying = appearance.clone();
        lying.tiles[0].while_set = Some(crate::appearance::WhileSet {
            component: "Mind".into(),
            field: "task".into(),
            tile: "wire-off".into(),
        });
        let mut asleep = Scene::new(&world, &lying, &tiles).unwrap();
        asleep.update(&world);
        let still = |scene: &Scene| crate::index(scene.keys()[5]);
        assert_eq!(still(&asleep), named("wire-on"), "awake");
        world.sets_mut()[mind as usize].values_mut()[0] = 1;
        asleep.update(&world);
        assert_eq!(still(&asleep), named("wire-off"));
        lying.tiles[0].while_set.as_mut().unwrap().field = "nope".into();
        assert!(Scene::new(&world, &lying, &tiles).is_err());
        // A pose naming a field the component lacks is an error.
        let mut stray = appearance.clone();
        stray.tiles[0].facing = Some(crate::appearance::Facing {
            pose: "nope".into(),
            ..crate::appearance::Facing::default()
        });
        assert!(Scene::new(&world, &stray, &tiles).is_err());
    }

    #[test]
    fn a_thing_has_the_icon_its_first_rule_draws_it_as() {
        // D-427: a dwarf drawn by its Mind's rule, as it is in the world;
        // a thing no rule draws, none.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Mind", &[("task", FieldKind::U32)]),
            ],
            0,
        )
        .unwrap();
        let (pos, mind) = (
            world.component_id("Position").unwrap(),
            world.component_id("Mind").unwrap(),
        );
        let dwarf = world
            .spawn(vec![(pos, vec![0, 0]), (mind, vec![0])])
            .unwrap();
        let bare = world.spawn(vec![(pos, vec![1, 0])]).unwrap();
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Mind".into(),
                field: String::new(),
                off: String::new(),
                on: "nand-on".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 3)),
        };
        let tiles = tileset();
        let scene = Scene::new(&world, &appearance, &tiles).unwrap();
        assert_eq!(
            scene.icon(&world, dwarf.slot),
            Some(tiles.index("nand-on").unwrap())
        );
        assert_eq!(scene.icon(&world, bare.slot), None);
        // Where in its tile a tile's picture is (D-461): one the tileset
        // has, within the tile; one it has not, the whole of it.
        let (x, y, wide, high) = scene.picture(tiles.index("nand-on").unwrap());
        assert!(x >= 0.0 && y >= 0.0 && wide > 0.0 && high > 0.0);
        assert!(x + wide <= 1.0 && y + high <= 1.0);
        assert_eq!(scene.picture(u16::MAX), (0.0, 0.0, 1.0, 1.0));
        // A rule only for one task: the dwarf at task 0 drawn by it, at
        // task 1 by none.
        let mut only = appearance.clone();
        only.tiles[0].only = Some(crate::appearance::Only {
            field: "task".into(),
            values: vec![0],
        });
        let scene = Scene::new(&world, &only, &tiles).unwrap();
        assert!(scene.icon(&world, dwarf.slot).is_some());
        world.sets_mut()[mind as usize].values_mut()[0] = 1;
        assert_eq!(scene.icon(&world, dwarf.slot), None);
    }

    #[test]
    fn a_dynamic_scene_shows_one_level_at_a_time() {
        let mut world = World::new(
            vec![
                schema(
                    "Position",
                    &[
                        ("x", FieldKind::I32),
                        ("y", FieldKind::I32),
                        ("z", FieldKind::I32),
                    ],
                ),
                schema("Wall", &[]),
            ],
            0,
        )
        .unwrap();
        let (pos, wall) = (
            world.component_id("Position").unwrap(),
            world.component_id("Wall").unwrap(),
        );
        // A wall at (0, 0) on level 0 and one at (1, 0) on level 1.
        for at in [[0, 0, 0], [1, 0, 1]] {
            world
                .spawn(vec![(pos, at.to_vec()), (wall, vec![])])
                .unwrap();
        }
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Wall".into(),
                field: String::new(),
                off: "nand-on".into(),
                on: "nand-on".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 2, 1)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset()).unwrap();
        let drawn = |scene: &Scene| {
            scene
                .keys()
                .iter()
                .map(|&key| crate::index(key) != 0)
                .collect::<Vec<_>>()
        };
        scene.update(&world);
        assert_eq!((scene.shown_level(), drawn(&scene)), (0, vec![true, false]));
        scene.show_level(1);
        scene.update(&world);
        assert_eq!(drawn(&scene), vec![false, true]);
    }

    #[test]
    fn walkers_look_as_their_field_picks_where_the_tileset_has_the_look() {
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Name", &[("index", FieldKind::U32)]),
            ],
            0,
        )
        .unwrap();
        let (pos, name) = (
            world.component_id("Position").unwrap(),
            world.component_id("Name").unwrap(),
        );
        // Names 0, 1 and 2, at (0, 0), (1, 0) and (2, 0) (D-419).
        for index in 0..3_u32 {
            world
                .spawn(vec![(pos, vec![index, 0]), (name, vec![index])])
                .unwrap();
        }
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
                while_set: None,
                gone: None,
                component: "Name".into(),
                field: String::new(),
                off: String::new(),
                on: "look".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                facing: None,
                below: String::new(),
                // "look-v1" is in the tileset, "look-v2" is not.
                variety: Some(crate::appearance::Variety {
                    component: "Name".into(),
                    field: "index".into(),
                    suffixes: vec![String::new(), "-v1".into(), "-v2".into()],
                    then: None,
                }),
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 1)),
        };
        // Two tiles of the gates' named as a look and one of its looks.
        let tiles = parse_tileset(
            &include_str!("../tests/data/tiles.ron")
                .replace("\"segment-off\"", "\"look\"")
                .replace("\"segment-on\"", "\"look-v1\""),
        )
        .unwrap();
        let named = |name: &str| tiles.index(name).unwrap();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let drawn: Vec<u16> = scene.keys().iter().map(|&key| crate::index(key)).collect();
        assert_eq!(drawn, vec![named("look"), named("look-v1"), named("look")]);
        // A field the component lacks is an error.
        let mut stray = appearance.clone();
        stray.tiles[0].variety = Some(crate::appearance::Variety {
            component: "Name".into(),
            field: "nope".into(),
            suffixes: Vec::new(),
            then: None,
        });
        assert!(Scene::new(&world, &stray, &tiles).is_err());
        // Two fields (D-469): the second's suffix after the first's, and
        // a look the tileset lacks drawn without that suffix.
        let mut both = appearance.clone();
        both.tiles[0].variety = Some(crate::appearance::Variety {
            component: "Name".into(),
            field: "index".into(),
            suffixes: vec!["-v1".into(), String::new()],
            then: Some(Box::new(crate::appearance::Variety {
                component: "Name".into(),
                field: "index".into(),
                suffixes: vec!["-f".into(), String::new()],
                then: None,
            })),
        });
        let mut scene = Scene::new(&world, &both, &tiles).unwrap();
        scene.update(&world);
        let drawn: Vec<u16> = scene.keys().iter().map(|&key| crate::index(key)).collect();
        assert_eq!(
            drawn,
            vec![named("look-v1"), named("look"), named("look-v1")]
        );
    }

    #[test]
    fn a_stair_is_drawn_up_on_the_level_below_its_own() {
        let mut world = World::new(
            vec![
                schema(
                    "Position",
                    &[
                        ("x", FieldKind::I32),
                        ("y", FieldKind::I32),
                        ("z", FieldKind::I32),
                    ],
                ),
                schema("Stair", &[]),
            ],
            0,
        )
        .unwrap();
        let (pos, stair) = (
            world.component_id("Position").unwrap(),
            world.component_id("Stair").unwrap(),
        );
        // A stair down at (1, 0) on level 0 (D-419).
        world
            .spawn(vec![(pos, vec![1, 0, 0]), (stair, vec![])])
            .unwrap();
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
                while_set: None,
                gone: None,
                component: "Stair".into(),
                field: String::new(),
                off: String::new(),
                on: "nand-on".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                facing: None,
                below: "nand-off".into(),
                variety: None,
            }],
            terrain: Vec::new(),
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 2, 1)),
        };
        let tiles = tileset();
        let named = |name: &str| tiles.index(name).unwrap();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        let top = |scene: &Scene| crate::index(*scene.keys().last().unwrap());
        // On its own level, down; on the one below, up; on the next, none.
        scene.update(&world);
        assert_eq!(top(&scene), named("nand-on"));
        scene.show_level(1);
        scene.update(&world);
        assert_eq!(top(&scene), named("nand-off"));
        scene.show_level(2);
        scene.update(&world);
        assert_eq!(top(&scene), 0);
        // A tile below the tileset lacks is an error.
        let mut stray = appearance.clone();
        stray.tiles[0].below = "nope".into();
        assert!(Scene::new(&world, &stray, &tiles).is_err());
    }

    #[test]
    fn a_dynamic_scene_draws_ground_from_chunk_bits_under_everything() {
        let mut fields = vec![
            ("cx", FieldKind::I32),
            ("cy", FieldKind::I32),
            ("z", FieldKind::I32),
        ];
        let rows: Vec<String> = (0..16).map(|row| format!("row{row}")).collect();
        fields.extend(rows.iter().map(|row| (row.as_str(), FieldKind::U32)));
        let mut world = World::new(
            vec![
                schema(
                    "Position",
                    &[
                        ("x", FieldKind::I32),
                        ("y", FieldKind::I32),
                        ("z", FieldKind::I32),
                    ],
                ),
                schema("Wall", &[]),
                schema("Chunk", &fields),
                schema("Lode", &fields),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (pos, wall, chunk, lode) = (id("Position"), id("Wall"), id("Chunk"), id("Lode"));
        // Rock at tiles 0 and 1 of the first row of chunk (0, 0), ore in
        // tile 1; rock at 2 on level 1, and in a chunk past the bounds; a
        // wall over tile 0.
        let bits = |cx: u32, z: u32, row0: u32| {
            let mut words = vec![cx, 0, z, row0];
            words.extend([0; 15]);
            words
        };
        world.spawn(vec![(chunk, bits(0, 0, 0b11))]).unwrap();
        world.spawn(vec![(chunk, bits(0, 1, 0b100))]).unwrap();
        world.spawn(vec![(chunk, bits(5, 0, 1))]).unwrap();
        world.spawn(vec![(lode, bits(0, 0, 0b10))]).unwrap();
        world
            .spawn(vec![(pos, vec![0, 0, 0]), (wall, vec![])])
            .unwrap();
        let ground = |component: &str, tile: &str| TerrainRule {
            component: component.into(),
            tile: tile.into(),
            ..TerrainRule::default()
        };
        let appearance = Appearance {
            position: "Position".into(),
            tileset: String::new(),
            tiles: vec![TileRule {
                component: "Wall".into(),
                field: String::new(),
                off: "nand-on".into(),
                on: "nand-on".into(),
                values: Vec::new(),
                group: String::new(),
                size: None,
                pieces: false,
                autotile: false,
                joins: Vec::new(),
                through: None,
                follow: None,
                only: None,
                sign: false,
                fit: None,
                period: 0,
                without: Vec::new(),
                over: Vec::new(),
                below: String::new(),
                variety: None,
                facing: None,
                while_set: None,
                gone: None,
                ground: String::new(),
                toward: None,
                figures: Vec::new(),
                behind: false,
            }],
            terrain: vec![ground("Lode", "nand-off"), ground("Chunk", "wire-off")],
            floor: None,
            fog: None,
            wires: None,
            background: (0, 0, 0),
            brighten: 0,
            figures: String::new(),
            dynamic: true,
            inspect: None,
            seasons: None,
            sized: None,
            start: None,
            bounds: Some((0, 0, 3, 1)),
        };
        let mut scene = Scene::new(&world, &appearance, &tileset()).unwrap();
        let tiles = tileset();
        let named = |name| key(tiles.index(name).unwrap());
        scene.update(&world);
        assert_eq!(scene.layers().len(), 3);
        assert_eq!(scene.keys(), &[named("nand-on"), named("nand-off"), key(0)]);
        assert_eq!(scene.layers()[0][..2], [named("wire-off"); 2]);
        scene.show_level(1);
        scene.update(&world);
        assert_eq!(scene.keys(), &[key(0), key(0), named("wire-off")]);
        // A terrain rule needs a chunk's fields.
        let broken = Appearance {
            terrain: vec![ground("Wall", "wire-off")],
            floor: None,
            fog: None,
            ..appearance.clone()
        };
        assert!(Scene::new(&world, &broken, &tileset()).is_err());
        // Drawn by their neighbours (D-147): rock by the rock round it, ore
        // by the rock, in a pattern two tiles wide, and a floor under all,
        // by the rock beside it; past the edge counts as rock.
        let mut names = vec!["empty".to_string()];
        for prefix in ["rock", "ore", "floor", "grass"] {
            for mask in 0..16 {
                for variant in 0..4 {
                    names.push(format!("{prefix}-{mask}-{variant}"));
                }
            }
        }
        let auto = Tileset {
            tiles: names
                .iter()
                .map(|name| crate::tileset::TileInfo {
                    cell: None,
                    name: name.clone(),
                    color: (0, 0, 0, 0),
                    bounds: None,
                    stands: false,
                })
                .collect(),
            ..tileset()
        };
        let by_neighbours = |component: &str, tile: &str, joins: &str| TerrainRule {
            component: component.into(),
            tile: tile.into(),
            autotile: true,
            joins: joins.into(),
            period: 2,
            beside: false,
        };
        let joined = Appearance {
            tiles: Vec::new(),
            terrain: vec![
                by_neighbours("Lode", "ore", "Chunk"),
                by_neighbours("Chunk", "rock", ""),
            ],
            floor: Some(crate::appearance::FloorRule {
                tile: "floor".into(),
                joins: "Chunk".into(),
                period: 2,
                surface: None,
            }),
            ..appearance.clone()
        };
        let mut scene = Scene::new(&world, &joined, &auto).unwrap();
        scene.update(&world);
        let named = |name: &str| key(auto.index(name).unwrap());
        assert_eq!(scene.layers().len(), 4, "floor, rock, ore, one rule");
        // Tile 0: rock all round; tile 1, open east; tile 2, floor, rock
        // to its west and past the edges.
        assert_eq!(
            scene.layers()[0],
            vec![
                named("floor-15-0"),
                named("floor-13-1"),
                named("floor-15-0")
            ]
        );
        assert_eq!(
            scene.layers()[1][..2],
            [named("rock-15-0"), named("rock-13-1")]
        );
        assert_eq!(scene.layers()[2][1], named("ore-13-1"));
        // The surface drawn otherwise (D-150): grass on level 0, the
        // floor below it.
        let grassy = Appearance {
            floor: Some(crate::appearance::FloorRule {
                tile: "floor".into(),
                joins: "Chunk".into(),
                period: 2,
                surface: Some("grass".into()),
            }),
            ..joined.clone()
        };
        // Without its tiles, it cannot draw it.
        let grassless = Tileset {
            tiles: auto.tiles[..193].to_vec(),
            ..auto.clone()
        };
        assert!(Scene::new(&world, &grassy, &grassless).is_err());
        let mut scene = Scene::new(&world, &grassy, &auto).unwrap();
        scene.update(&world);
        assert_eq!(scene.layers()[0][1], named("grass-13-1"));
        scene.show_level(1);
        scene.update(&world);
        assert_eq!(scene.layers()[0][1], named("floor-7-1"));
        // What rock casts is laid on what is beside it, and on no rock (D-706):
        // nothing where there is none beside; and ground alike whatever is
        // beside it has tiles of the mask 0 alone.
        let mut laid: Vec<_> = auto.tiles[..1].to_vec();
        let like = |name: String| crate::tileset::TileInfo {
            name,
            ..auto.tiles[0].clone()
        };
        laid.extend((0..4).map(|variant| like(format!("floor-0-{variant}"))));
        laid.extend((0..16).map(|mask| {
            let none = crate::tileset::TileInfo {
                cell: Some(0),
                ..like(format!("shade-{mask}-0"))
            };
            if mask & 8 == 0 {
                none
            } else {
                like(format!("shade-{mask}-0"))
            }
        }));
        let laid = Tileset {
            tiles: laid,
            ..auto.clone()
        };
        let shaded = Appearance {
            terrain: vec![TerrainRule {
                period: 1,
                beside: true,
                ..by_neighbours("Chunk", "shade", "")
            }],
            ..joined.clone()
        };
        let mut scene = Scene::new(&world, &shaded, &laid).unwrap();
        scene.update(&world);
        let named = |name: &str| key(laid.index(name).unwrap());
        let floors = ["floor-0-0", "floor-0-1", "floor-0-0"].map(named);
        assert_eq!(scene.layers()[0], floors);
        assert_eq!(scene.layers()[1], [key(0), key(0), named("shade-15-0")]);
        scene.show_level(1);
        scene.update(&world);
        assert_eq!(scene.layers()[1][0], named("shade-13-0"));
        assert_eq!(scene.layers()[1][1], key(0));
        // A tile it lacks, it cannot draw.
        let short = Tileset {
            tiles: auto.tiles[..10].to_vec(),
            ..auto.clone()
        };
        assert!(Scene::new(&world, &joined, &short).is_err());
        let floorless = Appearance {
            terrain: Vec::new(),
            ..joined
        };
        assert!(Scene::new(&world, &floorless, &short).is_err());
    }

    #[test]
    fn a_seat_is_turned_to_the_table_beside_it() {
        // D-505: a rule's tile with `-n`, `-e`, `-s` or `-w` after it, by the
        // side the table is on, where the tileset has it.
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("Fitted", &[("fitting", FieldKind::U32)]),
            ],
            0,
        )
        .unwrap();
        let (pos, fitted) = (
            world.component_id("Position").unwrap(),
            world.component_id("Fitted").unwrap(),
        );
        // A table at (1, 1), a seat on each side of it and one off alone.
        for (x, y, fitting) in [
            (1, 1, 0),
            (1, 0, 1),
            (0, 1, 1),
            (2, 1, 1),
            (1, 2, 1),
            (3, 3, 1),
        ] {
            world
                .spawn(vec![(pos, vec![x, y]), (fitted, vec![fitting])])
                .unwrap();
        }
        let info = |name: &str| crate::tileset::TileInfo {
            cell: None,
            name: name.to_string(),
            color: (0, 0, 0, 0),
            bounds: None,
            stands: false,
        };
        let names = ["empty", "table", "seat", "seat-n", "seat-e", "seat-w"];
        let tiles = Tileset {
            tiles: names.map(info).to_vec(),
            ..tileset()
        };
        let appearance: Appearance = crate::appearance::parse_appearance(
            r#"(position: "Position", tileset: "", tiles: [
                (component: "Fitted", field: "fitting", values: ["table", "seat"],
                 toward: Some((component: "Fitted", field: "fitting", values: [0]))),
            ], background: (0, 0, 0), dynamic: true, bounds: Some((0, 0, 4, 4)))"#,
        )
        .unwrap();
        let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
        scene.update(&world);
        let at = |x: usize, y: usize| scene.top[y * 4 + x];
        let named = |name: &str| key(tiles.index(name).unwrap());
        assert_eq!(at(1, 1), named("table"));
        assert_eq!(at(0, 1), named("seat-e"));
        assert_eq!(at(1, 2), named("seat-n"));
        assert_eq!(at(2, 1), named("seat-w"));
        assert_eq!(at(1, 0), named("seat"), "as it is, to the south");
        assert_eq!(at(3, 3), named("seat"), "by no table");
    }

    #[test]
    fn a_door_in_rock_is_drawn_by_the_rock_beside_it() {
        // D-505: the bits of a chunk count as its neighbours.
        let names = ["Position", "Chunk", "Door"];
        let i32s = |names: &[&'static str]| -> Vec<(&'static str, FieldKind)> {
            names.iter().map(|&name| (name, FieldKind::I32)).collect()
        };
        let mut rows = i32s(&["cx", "cy", "z"]);
        let named = [
            "row0", "row1", "row2", "row3", "row4", "row5", "row6", "row7", "row8", "row9",
            "row10", "row11", "row12", "row13", "row14", "row15",
        ];
        rows.extend(named.map(|name| (name, FieldKind::U32)));
        let mut world = World::new(
            vec![
                schema(names[0], &i32s(&["x", "y"])),
                schema(names[1], &rows),
                schema(names[2], &[]),
            ],
            0,
        )
        .unwrap();
        let [pos, chunk, door] = names.map(|name| world.component_id(name).unwrap());
        // Rock at (1, 0) and (1, 2), north and south of the door at (1, 1).
        let mut words = vec![0; 19];
        (words[3], words[5]) = (0b10, 0b10);
        world.spawn(vec![(chunk, words)]).unwrap();
        world
            .spawn(vec![(pos, vec![1, 1]), (door, vec![])])
            .unwrap();
        let info = |name: String| crate::tileset::TileInfo {
            cell: None,
            name,
            color: (0, 0, 0, 0),
            bounds: None,
            stands: false,
        };
        let doors = (0..16).map(|mask| format!("door-{mask}-0"));
        let tiles = Tileset {
            tiles: std::iter::once("empty".to_string())
                .chain(["door".to_string()])
                .chain(doors)
                .map(info)
                .collect(),
            ..tileset()
        };
        let drawn = |ground: &str| {
            let text = format!(
                r#"(position: "Position", tileset: "", tiles: [
                    (component: "Door", field: "", on: "door", autotile: true, ground: "{ground}"),
                ], background: (0, 0, 0), dynamic: true, bounds: Some((0, 0, 3, 3)))"#
            );
            let appearance = crate::appearance::parse_appearance(&text).unwrap();
            let mut scene = Scene::new(&world, &appearance, &tiles).unwrap();
            scene.update(&world);
            scene.top[4]
        };
        assert_eq!(drawn("Chunk"), key(tiles.index("door-5-0").unwrap()));
        assert_eq!(drawn(""), key(tiles.index("door-0-0").unwrap()));
    }
}
