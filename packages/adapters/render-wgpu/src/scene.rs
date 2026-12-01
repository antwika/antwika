//! From a world to a grid of keys.
//!
//! Positions and wires are read once, when the scene is built; levels
//! are read every frame by [`Scene::keys`].

use crate::appearance::Appearance;
use crate::tileset::Tileset;
use crate::{Key, key};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;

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

/// A rule, resolved to component ids and tile indices.
#[derive(Clone, Copy, Debug)]
struct Rule {
    component: u32,
    field: usize,
    off: u16,
    on: u16,
}

/// A drawn entity.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    slot: u32,
    rule: usize,
    at: (i32, i32),
}

/// A wire: its tiles and the entity whose level lights it.
#[derive(Clone, Debug)]
struct Wire {
    source: Entity,
    tiles: Vec<(i32, i32)>,
}

/// A world's drawing: what is where, and how to read its levels.
#[derive(Clone, Debug)]
pub struct Scene {
    bounds: Bounds,
    rules: Vec<Rule>,
    drawn: Vec<Drawn>,
    rule_of_slot: Vec<Option<usize>>,
    wires: Vec<Wire>,
    wire_tiles: (u16, u16),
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
}

fn field_index(world: &World, component: &str, field: &str) -> Result<(u32, usize), SceneError> {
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
                let (component, field) = field_index(world, &rule.component, &rule.field)?;
                Ok(Rule {
                    component,
                    field,
                    off: tile(tileset, &rule.off)?,
                    on: tile(tileset, &rule.on)?,
                })
            })
            .collect::<Result<Vec<_>, SceneError>>()?;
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
                drawn.push(Drawn { slot, rule, at });
            }
        }
        let mut wires = Vec::new();
        let mut wire_tiles = (0, 0);
        if let Some(rule) = &appearance.wires {
            wire_tiles = (tile(tileset, &rule.off)?, tile(tileset, &rule.on)?);
            for source in &rule.sources {
                let (id, offset) = field_index(world, &source.component, &source.field)?;
                let Some(set) = world.set(id) else { continue };
                let words = usize::try_from(set.words()).unwrap_or(1).max(1);
                for (&slot, words) in set.slots().iter().zip(set.values().chunks(words)) {
                    let entity =
                        Entity::from_words([words[offset], words[offset.saturating_add(1)]]);
                    if let (Some(to), Some(from)) = (position(slot), position(entity.slot)) {
                        wires.push(Wire {
                            source: entity,
                            tiles: path(from, to),
                        });
                    }
                }
            }
        }
        let points = drawn
            .iter()
            .map(|d| d.at)
            .chain(wires.iter().flat_map(|w| w.tiles.iter().copied()));
        Ok(Self {
            bounds: bounds(points),
            rules,
            drawn,
            rule_of_slot,
            wires,
            wire_tiles,
        })
    }

    /// The tiles the scene covers.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    fn level(&self, world: &World, slot: u32, rule: usize) -> bool {
        let rule = self.rules[rule];
        world
            .set(rule.component)
            .and_then(|set| set.get(slot))
            .is_some_and(|words| words.get(rule.field).is_some_and(|&word| word != 0))
    }

    /// The keys of the current state, row by row. Wires are drawn first
    /// and entities over them; a tile on several wires is lit if any is.
    #[must_use]
    pub fn keys(&self, world: &World) -> Vec<Key> {
        let width = usize::try_from(self.bounds.width).unwrap_or(0);
        let height = usize::try_from(self.bounds.height).unwrap_or(0);
        let mut keys = vec![key(0); width.saturating_mul(height)];
        // Every drawn tile and wire tile is inside the bounds, which are
        // computed from them.
        let index = |(x, y): (i32, i32)| {
            let column = usize::try_from(x.saturating_sub(self.bounds.x)).unwrap_or(0);
            let row = usize::try_from(y.saturating_sub(self.bounds.y)).unwrap_or(0);
            row.saturating_mul(width).saturating_add(column)
        };
        let (off, on) = self.wire_tiles;
        for wire in &self.wires {
            let lit = world.entities().is_alive(wire.source)
                && self
                    .rule_of_slot
                    .get(usize::try_from(wire.source.slot).unwrap_or(usize::MAX))
                    .copied()
                    .flatten()
                    .is_some_and(|rule| self.level(world, wire.source.slot, rule));
            for &tile in &wire.tiles {
                let i = index(tile);
                if lit || keys[i] != key(on) {
                    keys[i] = key(if lit { on } else { off });
                }
            }
        }
        for drawn in &self.drawn {
            let rule = self.rules[drawn.rule];
            let tile = if self.level(world, drawn.slot, drawn.rule) {
                rule.on
            } else {
                rule.off
            };
            keys[index(drawn.at)] = key(tile);
        }
        keys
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
    use crate::appearance::parse_appearance;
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
                })
                .collect(),
        }
    }

    fn tileset() -> Tileset {
        parse_tileset(include_str!(
            "../../../games/logic-gates/data/tilesets/gates.ron"
        ))
        .unwrap()
    }

    fn appearance() -> Appearance {
        parse_appearance(include_str!(
            "../../../games/logic-gates/data/appearance.ron"
        ))
        .unwrap()
    }

    /// A clock at (0, 0) lit, a gate at (3, 2) reading it, and a gate
    /// without position.
    fn world() -> World {
        let entity = |kind| (kind, FieldKind::Entity);
        let mut world = World::new(
            vec![
                schema("Position", &[("x", FieldKind::I32), ("y", FieldKind::I32)]),
                schema("NandOut", &[("level", FieldKind::Bool)]),
                schema("ClockOut", &[("level", FieldKind::Bool)]),
                schema("SegmentLit", &[("level", FieldKind::Bool)]),
                schema("InputA", &[entity("source")]),
                schema("InputB", &[entity("source")]),
                schema("SegmentInput", &[entity("source")]),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (pos, nand, clock, input_a, input_b) = (
            id("Position"),
            id("NandOut"),
            id("ClockOut"),
            id("InputA"),
            id("InputB"),
        );
        let clock_entity = world
            .spawn(vec![(pos, vec![0, 0]), (clock, vec![1])])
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
        let keys = scene.keys(&world);
        let at = |x: usize, y: usize| crate::index(keys[y * 4 + x]);
        let tiles = tileset();
        assert_eq!(at(0, 0), tiles.index("clock-on").unwrap());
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
        let scene = Scene::new(&world, &appearance(), &tileset()).unwrap();
        let keys = scene.keys(&world);
        let wire_on = tileset().index("wire-on").unwrap();
        assert_eq!(crate::index(keys[4 + 3]), wire_on);
        assert_eq!(
            crate::index(keys[2 * 4 + 1]),
            tileset().index("wire-off").unwrap()
        );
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
        bad.tiles[0].on = "nope".into();
        assert_eq!(
            Scene::new(&world, &bad, &tileset()).err(),
            Some(SceneError::UnknownTile("nope".into()))
        );
        let mut no_wires = appearance();
        no_wires.wires = None;
        let scene = Scene::new(&world, &no_wires, &tileset()).unwrap();
        assert_eq!(
            scene
                .keys(&world)
                .iter()
                .filter(|k| crate::index(**k) != 0)
                .count(),
            2
        );
    }
}
