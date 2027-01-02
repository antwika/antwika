//! The ground as sound meets it.

use antwika_domain::schema::ComponentSchema;
use antwika_domain::storage::SparseSet;
use antwika_domain::world::World;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A tile on a level: across, down, level. A level below has the greater
/// number.
pub type Spot = (i32, i32, i32);

/// A hash of a few small numbers, many times as quick as what guards against
/// keys chosen to collide, which tiles are not (D-718).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_i32(i32::from(byte));
        }
    }

    fn write_i32(&mut self, number: i32) {
        let mixed = (self.0.rotate_left(5) ^ u64::from(number.cast_unsigned()))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = mixed ^ (mixed >> 32);
    }
}

/// Something for each of some tiles.
pub(crate) type Tiles<T> = HashMap<Spot, T, BuildHasherDefault<Quick>>;

/// A chunk's side, in tiles.
const SIDE: i32 = 16;

/// A chunk: a row of bits each for its rock, the solid things in it, its
/// air, its stairs and its doors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cell {
    rock: [u32; 16],
    solid: [u32; 16],
    air: [u32; 16],
    stair: [u32; 16],
    door: [u32; 16],
}

/// What sound meets, tile by tile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Space {
    cells: Tiles<Cell>,
    /// The topmost level: above it is the sky.
    top: i32,
}

/// A component's column and its schema.
pub(crate) struct Column<'a> {
    pub set: &'a SparseSet,
    schema: &'a ComponentSchema,
}

impl<'a> Column<'a> {
    /// The column of the component `name`, if the world has it.
    pub fn of(world: &'a World, name: &str) -> Option<Self> {
        let id = world.component_id(name)?;
        let schema = world.schemas().get(usize::try_from(id).ok()?)?;
        Some(Self {
            set: world.set(id)?,
            schema,
        })
    }

    /// Where the field `name` starts in an entity's words.
    pub fn word(&self, name: &str) -> Option<usize> {
        let (word, _) = self.schema.field(name)?;
        usize::try_from(word).ok()
    }

    /// Each entity's slot and words.
    pub fn rows(&self) -> impl Iterator<Item = (u32, &'a [u32])> {
        let words = usize::try_from(self.set.words()).unwrap_or(1).max(1);
        let slots = self.set.slots().iter().copied();
        slots.zip(self.set.values().chunks(words))
    }
}

/// A word read as a signed number.
pub(crate) fn signed(words: &[u32], at: usize) -> i32 {
    words.get(at).map_or(0, |&word| word.cast_signed())
}

/// The tile an entity's `Tile` (or any column with x, y and z) has it on.
pub(crate) fn spot(column: &Column<'_>, slot: u32) -> Option<Spot> {
    let words = column.set.get(slot)?;
    let (x, y, z) = (column.word("x")?, column.word("y")?, column.word("z")?);
    Some((signed(words, x), signed(words, y), signed(words, z)))
}

fn chunk_of((x, y, z): Spot) -> Spot {
    (x.div_euclid(SIDE), y.div_euclid(SIDE), z)
}

fn inside((x, y, _): Spot) -> (usize, u32) {
    (
        y.rem_euclid(SIDE).unsigned_abs() as usize,
        x.rem_euclid(SIDE).unsigned_abs(),
    )
}

fn bit(rows: &[u32; 16], at: Spot) -> bool {
    let (row, column) = inside(at);
    rows[row] >> column & 1 == 1
}

fn set(rows: &mut [u32; 16], at: Spot, on: bool) {
    let (row, column) = inside(at);
    if on {
        rows[row] |= 1 << column;
    } else {
        rows[row] &= !(1 << column);
    }
}

impl Space {
    /// The space of `world`: its chunks' rock and air, and what stands
    /// solid, as a stair or as a door on a tile.
    #[must_use]
    pub fn of(world: &World) -> Self {
        let mut space = Self::default();
        let rows = |column: &Column<'_>, words: &[u32]| -> Option<(Spot, [u32; 16])> {
            let at = (
                signed(words, column.word("cx")?),
                signed(words, column.word("cy")?),
                signed(words, column.word("z")?),
            );
            let from = column.word("row0")?;
            let rows = words.get(from..from + 16)?.try_into().ok()?;
            Some((at, rows))
        };
        let chunks = Column::of(world, "Chunk");
        let chunks = chunks.iter().flat_map(|chunks| {
            let rows = &rows;
            chunks
                .rows()
                .filter_map(move |(_, words)| rows(chunks, words))
        });
        for (at, rock) in chunks {
            space.cells.entry(at).or_default().rock = rock;
        }
        let airs = Column::of(world, "Air");
        let airs = airs.iter().flat_map(|airs| {
            let rows = &rows;
            airs.rows().filter_map(move |(_, words)| rows(airs, words))
        });
        for (at, air) in airs {
            // Air where no ground is, is none.
            space.cells.entry(at).and_modify(|cell| cell.air = air);
        }
        let tiles = Column::of(world, "Tile");
        let sizes = Column::of(world, "Size");
        let mut mark = |name: &str, which: fn(&mut Cell) -> &mut [u32; 16], sized: bool| {
            let column = Column::of(world, name);
            let slots = column.iter().flat_map(|column| column.set.slots());
            let stood = slots.filter_map(|&slot| Some((slot, spot(tiles.as_ref()?, slot)?)));
            for (slot, (x, y, z)) in stood {
                let size = sizes.as_ref().filter(|_| sized).and_then(|sizes| {
                    let words = sizes.set.get(slot)?;
                    Some((
                        signed(words, sizes.word("w")?),
                        signed(words, sizes.word("h")?),
                    ))
                });
                let (w, h) = size.unwrap_or((1, 1));
                for (dx, dy) in (0..h.max(1)).flat_map(|dy| (0..w.max(1)).map(move |dx| (dx, dy))) {
                    space.change((x + dx, y + dy, z), which, true);
                }
            }
        };
        mark("Solid", |cell| &mut cell.solid, true);
        mark("Stair", |cell| &mut cell.stair, false);
        mark("Door", |cell| &mut cell.door, false);
        space.topped()
    }

    fn topped(mut self) -> Self {
        self.top = self.cells.keys().map(|&(_, _, z)| z).min().unwrap_or(0);
        self
    }

    /// Solid rock from `low` to `high`, both among it, to carve by hand.
    #[must_use]
    pub fn rock(low: Spot, high: Spot) -> Self {
        let mut space = Self::default();
        let (low, high) = (chunk_of(low), chunk_of(high));
        for z in low.2..=high.2 {
            for cy in low.1..=high.1 {
                for cx in low.0..=high.0 {
                    let cell = Cell {
                        rock: [u32::MAX >> 16; 16],
                        ..Cell::default()
                    };
                    space.cells.insert((cx, cy, z), cell);
                }
            }
        }
        space.topped()
    }

    fn change(&mut self, at: Spot, which: fn(&mut Cell) -> &mut [u32; 16], on: bool) {
        // Where no ground is, nothing changes.
        self.cells
            .entry(chunk_of(at))
            .and_modify(|cell| set(which(cell), at, on));
    }

    /// The tiles from `from` to `to` dug out.
    pub fn dig(&mut self, from: Spot, to: Spot) {
        for z in from.2.min(to.2)..=from.2.max(to.2) {
            for y in from.1.min(to.1)..=from.1.max(to.1) {
                for x in from.0.min(to.0)..=from.0.max(to.0) {
                    self.change((x, y, z), |cell| &mut cell.rock, false);
                }
            }
        }
    }

    /// A door put on `at`.
    pub fn hang(&mut self, at: Spot) {
        self.change(at, |cell| &mut cell.door, true);
    }

    /// A stair put on `at`, down to the level below.
    pub fn step(&mut self, at: Spot) {
        self.change(at, |cell| &mut cell.stair, true);
    }

    fn cell(&self, at: Spot) -> Option<&Cell> {
        self.cells.get(&chunk_of(at))
    }

    /// Whether a door is on `at`.
    #[must_use]
    pub fn door(&self, at: Spot) -> bool {
        self.cell(at).is_some_and(|cell| bit(&cell.door, at))
    }

    /// Whether `at` stops sound: rock, a solid thing that is no door, or
    /// ground that is not there.
    #[must_use]
    pub fn wall(&self, at: Spot) -> bool {
        self.cell(at).is_none_or(|cell| {
            bit(&cell.rock, at) || (bit(&cell.solid, at) && !bit(&cell.door, at))
        })
    }

    /// Whether nothing is between `at` and the tile under it: a stair
    /// down, or no floor.
    #[must_use]
    pub fn down(&self, at: Spot) -> bool {
        self.cell(at)
            .is_some_and(|cell| bit(&cell.stair, at) || bit(&cell.air, at))
    }

    /// The topmost level.
    #[must_use]
    pub fn top(&self) -> i32 {
        self.top
    }

    /// Whether `at` is under the sky.
    #[must_use]
    pub fn sky(&self, at: Spot) -> bool {
        at.2 <= self.top
    }

    /// The open tile nearest `at`, itself if it is open, no farther than
    /// `within` tiles on its level.
    #[must_use]
    pub fn nearest_open(&self, at: Spot, within: i32) -> Option<Spot> {
        let mut best: Option<(i32, Spot)> = None;
        for dy in -within..=within {
            for dx in -within..=within {
                let to = (at.0 + dx, at.1 + dy, at.2);
                let far = dx * dx + dy * dy;
                if !self.wall(to) && best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, to));
                }
            }
        }
        best.map(|(_, to)| to)
    }

    /// The tiles that are rock here and no longer in `newer`.
    #[must_use]
    pub fn dug(&self, newer: &Self) -> Vec<Spot> {
        let mut dug = Vec::new();
        let both = self
            .cells
            .iter()
            .filter_map(|(at, cell)| Some((at, cell, newer.cells.get(at)?)));
        for (&(cx, cy, z), cell, now) in both {
            for (row, (&was, &is)) in cell.rock.iter().zip(&now.rock).enumerate() {
                let gone = was & !is;
                for column in (0..SIDE).filter(|column| gone >> column & 1 == 1) {
                    dug.push((cx * SIDE + column, cy * SIDE + row as i32, z));
                }
            }
        }
        dug.sort_unstable();
        dug
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_beside_each_other_hash_apart_by_number_or_by_byte() {
        let of = |write: &dyn Fn(&mut Quick)| {
            let mut quick = Quick::default();
            write(&mut quick);
            quick.finish()
        };
        let all = (0..64).flat_map(|x| (0..64).map(move |y| (x, y)));
        let all = all.map(|(x, y)| {
            of(&|quick| {
                quick.write_i32(x);
                quick.write_i32(y);
            }) & 0xFFFF
        });
        let all: std::collections::HashSet<u64> = all.collect();
        assert!(all.len() > 3500, "{}", all.len());
        assert_ne!(of(&|it| it.write(b"ab")), of(&|it| it.write(b"ba")));
    }

    #[test]
    fn rock_is_wall_till_dug_and_a_door_is_none() {
        let mut space = Space::rock((0, 0, 0), (31, 31, 1));
        assert!(space.wall((5, 5, 0)));
        assert!(space.wall((-1, 5, 0)), "no ground is a wall");
        let before = space.clone();
        space.dig((4, 5, 0), (6, 5, 0));
        assert!(!space.wall((5, 5, 0)));
        assert_eq!(before.dug(&space), vec![(4, 5, 0), (5, 5, 0), (6, 5, 0)]);
        assert!(before.dug(&Space::default()).is_empty());
        // Where no ground is, there is nothing to dig.
        space.dig((-5, 5, 0), (-5, 5, 0));
        assert!(space.wall((-5, 5, 0)));
        space.hang((5, 5, 0));
        assert!(space.door((5, 5, 0)) && !space.wall((5, 5, 0)));
        assert!(space.sky((5, 5, 0)) && !space.sky((5, 5, 1)));
        space.step((4, 5, 0));
        assert!(space.down((4, 5, 0)) && !space.down((6, 5, 0)));
    }

    #[test]
    fn the_nearest_open_tile_is_found_from_inside_rock() {
        let mut space = Space::rock((0, 0, 0), (31, 31, 0));
        space.dig((10, 10, 0), (12, 10, 0));
        assert_eq!(space.nearest_open((8, 10, 0), 4), Some((10, 10, 0)));
        assert_eq!(space.nearest_open((11, 10, 0), 4), Some((11, 10, 0)));
        assert_eq!(space.nearest_open((2, 2, 0), 4), None);
    }
}
