//! The dungeon generator: wave function collapse on a grid of cells, a
//! few cells a tick so it can be watched. Every cell starts as any of the
//! tiles that fit its place; the cell with the fewest left is collapsed
//! to one of them, picked by weight, and its neighbors lose the tiles
//! whose edges no longer match. A cell left with none is a contradiction,
//! and the attempt starts over. A finished dungeon stays a while, then a
//! new one grows; input kind 0 starts one at once. Settings: `width` and
//! `height` in cells, `speed` in cells a tick, `pause` in ticks. A
//! cell is where its Tile says; the shared `place` draws it (D-70).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::rng::random_u32;
use common_components::Tile;
use components::{Dungeon, DungeonTile};

/// The dungeon kernel.
pub struct DungeonGenerator;

/// What a tile's edge touches. Edges fit when they are the same, except
/// that a wall's inner face fits only floor, and a corner's end of a wall
/// fits the wall running on but not another corner, so every room has
/// floor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// Solid rock, or the outside of a room.
    Rock,
    /// A room's floor.
    Floor,
    /// A wall's inner face.
    Inner,
    /// A corridor's opening.
    Corridor,
    /// North and south walls running on.
    North,
    South,
    /// East and west walls running on.
    East,
    West,
    /// The same, at a corner.
    NorthEnd,
    SouthEnd,
    EastEnd,
    WestEnd,
}

use Edge::{
    Corridor as C, East, EastEnd, Floor as F, Inner as I, North, NorthEnd, Rock as R, South,
    SouthEnd, West, WestEnd,
};

/// The tiles, in the tileset's order: edges north, east, south and west,
/// and weight.
const TILES: [([Edge; 4], u32); 25] = [
    ([R, R, R, R], 40),
    ([F, F, F, F], 32),
    ([R, North, I, North], 3),
    ([I, South, R, South], 3),
    ([East, R, East, I], 3),
    ([West, I, West, R], 3),
    ([R, NorthEnd, WestEnd, R], 2),
    ([R, R, EastEnd, NorthEnd], 2),
    ([WestEnd, SouthEnd, R, R], 2),
    ([EastEnd, R, R, SouthEnd], 2),
    ([C, North, I, North], 1),
    ([I, South, C, South], 1),
    ([East, C, East, I], 1),
    ([West, I, West, C], 1),
    ([R, C, R, C], 6),
    ([C, R, C, R], 6),
    ([C, C, R, R], 2),
    ([C, R, R, C], 2),
    ([R, C, C, R], 2),
    ([R, R, C, C], 2),
    ([C, C, R, C], 1),
    ([R, C, C, C], 1),
    ([C, C, C, R], 1),
    ([C, R, C, C], 1),
    ([C, C, C, C], 1),
];

/// Glyphs past the tiles: unknown cells, darker the more they may be.
const UNKNOWN: u32 = 25;

fn fits(a: Edge, b: Edge) -> bool {
    let run = |edge| match edge {
        NorthEnd => North,
        SouthEnd => South,
        EastEnd => East,
        WestEnd => West,
        other => other,
    };
    match (a, b) {
        (I, I) => false,
        (I, F) | (F, I) => true,
        _ if a != run(a) && b != run(b) => false,
        _ => run(a) == run(b),
    }
}

/// For each tile and direction (north, east, south, west), the tiles that
/// may lie that way.
fn neighbors() -> [[u32; 4]; 25] {
    let mut allowed = [[0u32; 4]; 25];
    for (tile, (edges, _)) in TILES.iter().enumerate() {
        for (direction, mask) in allowed[tile].iter_mut().enumerate() {
            let facing = direction ^ 2;
            for (other, (theirs, _)) in TILES.iter().enumerate() {
                if fits(edges[direction], theirs[facing]) {
                    *mask |= 1 << other;
                }
            }
        }
    }
    allowed
}

/// The grid being collapsed.
struct Wave {
    width: usize,
    height: usize,
    cells: Vec<u32>,
    allowed: [[u32; 4]; 25],
}

impl Wave {
    /// Every cell as any tile that shows rock to the grid's edges, then
    /// narrowed; `false` on a contradiction.
    fn reset(&mut self) -> bool {
        let (width, height) = (self.width, self.height);
        for (index, cell) in self.cells.iter_mut().enumerate() {
            let (x, y) = (
                index.checked_rem(width).unwrap_or(0),
                index.checked_div(width).unwrap_or(0),
            );
            let outer = [
                y == 0,
                x.saturating_add(1) == width,
                y.saturating_add(1) == height,
                x == 0,
            ];
            *cell = (0..25)
                .filter(|&tile| (0..4).all(|side| !outer[side] || TILES[tile].0[side] == R))
                .fold(0, |mask, tile| mask | 1 << tile);
        }
        self.propagate((0..self.cells.len()).collect())
    }

    fn neighbor(&self, index: usize, direction: usize) -> Option<usize> {
        let (x, y) = (
            index.checked_rem(self.width)?,
            index.checked_div(self.width)?,
        );
        let (x, y) = match direction {
            0 => (x, y.checked_sub(1)?),
            1 => (x.saturating_add(1), y),
            2 => (x, y.saturating_add(1)),
            _ => (x.checked_sub(1)?, y),
        };
        (x < self.width && y < self.height).then(|| y.saturating_mul(self.width).saturating_add(x))
    }

    /// Takes from the neighbors of `changed` the tiles that no longer fit,
    /// and so on; `false` on a contradiction.
    fn propagate(&mut self, mut changed: Vec<usize>) -> bool {
        while let Some(index) = changed.pop() {
            for direction in 0..4 {
                let Some(next) = self.neighbor(index, direction) else {
                    continue;
                };
                let fit = (0..25)
                    .filter(|&tile| self.cells[index] & (1 << tile) != 0)
                    .fold(0, |mask, tile| mask | self.allowed[tile][direction]);
                let narrowed = self.cells[next] & fit;
                if narrowed != self.cells[next] {
                    if narrowed == 0 {
                        return false;
                    }
                    self.cells[next] = narrowed;
                    changed.push(next);
                }
            }
        }
        true
    }

    /// Collapses the undecided cell with the fewest tiles left, ties
    /// broken by `noise`; `None` when every cell is decided, `Some(false)`
    /// on a contradiction.
    fn collapse(&mut self, noise: impl Fn(usize) -> u32, random: u32) -> Option<bool> {
        let index = (0..self.cells.len())
            .filter(|&index| self.cells[index].count_ones() > 1)
            .min_by_key(|&index| (self.cells[index].count_ones(), noise(index)))?;
        let options: Vec<usize> = (0..25)
            .filter(|&tile| self.cells[index] & (1 << tile) != 0)
            .collect();
        let total: u32 = options.iter().map(|&tile| TILES[tile].1).sum();
        let mut pick = random.checked_rem(total).unwrap_or(0);
        let chosen = options.iter().copied().find(|&tile| {
            let weight = TILES[tile].1;
            let found = pick < weight;
            pick = pick.saturating_sub(weight);
            found
        });
        self.cells[index] = 1 << chosen.unwrap_or(0);
        Some(self.propagate(vec![index]))
    }
}

/// What a cell shows: its tile once decided, otherwise how undecided.
fn glyph(options: u32) -> u32 {
    match options.count_ones() {
        1 => options.trailing_zeros(),
        0 | 17.. => UNKNOWN,
        9.. => UNKNOWN + 1,
        4.. => UNKNOWN + 2,
        _ => UNKNOWN + 3,
    }
}

antwika_abi::reads! {
    /// The components `dungeon` reads.
    pub struct DungeonGeneratorReads {
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `dungeon` writes.
    pub struct DungeonGeneratorWrites {
        dungeon: crate::Dungeon,
        dungeon_tile: crate::DungeonTile,
    }
}

impl CpuKernel for DungeonGenerator {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DungeonGeneratorReads::of(kernel);
        let width = usize::try_from(kernel.setting("width", 48)).unwrap_or(48);
        let height = usize::try_from(kernel.setting("height", 32)).unwrap_or(32);
        let speed = kernel.setting("speed", 12).max(1);
        let pause = u64::try_from(kernel.setting("pause", 240)).unwrap_or(240);
        let positions = reading.tile;
        let restart = kernel
            .inputs()
            .any(|(kind, words)| kind == 0 && words.first() == Some(&1));
        let (tick, seed) = (kernel.tick(), kernel.seed());
        // Each cell's place in the grid, by slot.
        let places: Vec<(u32, usize)> = positions
            .slots
            .iter()
            .zip(positions.values.chunks(Tile::WORDS))
            .filter_map(|(&slot, words)| {
                let at = Tile::read(words);
                let (x, y) = (usize::try_from(at.x).ok()?, usize::try_from(at.y).ok()?);
                (x < width && y < height)
                    .then_some((slot, y.saturating_mul(width).saturating_add(x)))
            })
            .collect();
        let Some(DungeonGeneratorWrites {
            dungeon: generators,
            dungeon_tile: tiles,
            ..
        }) = DungeonGeneratorWrites::of(kernel)
        else {
            return Err(1);
        };
        let Some(state) = generators.values.get_mut(..Dungeon::WORDS) else {
            return Ok(());
        };
        let mut dungeon = Dungeon::read(state);
        let mut wave = Wave {
            width,
            height,
            cells: vec![0; width.saturating_mul(height)],
            allowed: neighbors(),
        };
        let mut index_of = Vec::new();
        let mut fresh = false;
        for (slot, value) in tiles.entries() {
            let index = places
                .binary_search_by_key(&slot, |(placed, _)| *placed)
                .ok()
                .map(|found| places[found].1);
            if let Some(index) = index {
                wave.cells[index] = DungeonTile::read(value).options;
                fresh |= wave.cells[index] == 0;
            }
            index_of.push(index);
        }
        let waited = tick.saturating_sub(u64::from(dungeon.done));
        let mut ok = true;
        if fresh || restart || (dungeon.done > 0 && waited >= pause) {
            dungeon.generation = dungeon.generation.saturating_add(u32::from(!fresh));
            dungeon.attempt = 0;
            dungeon.done = 0;
            ok = wave.reset();
        }
        let mut step = 0u32;
        while ok && dungeon.done == 0 && i64::from(step) < speed {
            step = step.saturating_add(1);
            let salt = dungeon
                .generation
                .wrapping_mul(1000)
                .wrapping_add(dungeon.attempt);
            let noise = |index: usize| {
                random_u32(seed, u64::from(salt), u32::try_from(index).unwrap_or(0), 1)
            };
            match wave.collapse(noise, random_u32(seed, tick, step, salt)) {
                None => dungeon.done = u32::try_from(tick).unwrap_or(u32::MAX).max(1),
                Some(fine) => ok = fine,
            }
        }
        if !ok {
            dungeon.attempt = dungeon.attempt.saturating_add(1);
            wave.reset();
        }
        for ((_, value), index) in tiles.entries().zip(index_of) {
            let options = index.map_or(0, |index| wave.cells[index]);
            DungeonTile {
                options,
                glyph: glyph(options),
            }
            .write(value);
        }
        dungeon.write(state);
        Ok(())
    }
}

static SCHEMAS: [SchemaEntry; 3] = [Tile::SCHEMA, Dungeon::SCHEMA, DungeonTile::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("dungeon"),
    reads: FfiSlice::new(&DungeonGeneratorReads::NAMES),
    writes: FfiSlice::new(&DungeonGeneratorWrites::NAMES),
    spawns: FfiSlice::new(&DungeonGeneratorWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<DungeonGenerator>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_dungeon"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(
            run_system(
                system().as_ref(),
                &[column(Tile::WORDS as u32, &[])],
                &mut [],
                0,
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn waits_without_a_generator() {
        let mut writes = [
            column(Dungeon::WORDS as u32, &[]),
            column(DungeonTile::WORDS as u32, &[]),
        ];
        assert!(
            run_system(
                system().as_ref(),
                &[column(2, &[])],
                &mut writes,
                0,
                &BTreeMap::new()
            )
            .is_ok()
        );
    }

    #[test]
    fn starts_over_after_a_contradiction() {
        // Rock or floor west of a door facing west: neither fits. Tile 2
        // has no place in the grid.
        let reads = [column(
            Tile::WORDS as u32,
            &[
                (0, &Tile::at(0, 0).to_words()),
                (1, &Tile::at(1, 0).to_words()),
            ],
        )];
        let mut writes = [
            column(Dungeon::WORDS as u32, &[(3, &[0, 0, 0])]),
            column(
                DungeonTile::WORDS as u32,
                &[(0, &[0b11, 0]), (1, &[1 << 13, 0]), (2, &[5, 0])],
            ),
        ];
        let config = BTreeMap::from([
            ("width".to_string(), 2),
            ("height".to_string(), 1),
            ("speed".to_string(), 1),
        ]);
        run_system(system().as_ref(), &reads, &mut writes, 4, &config).unwrap();
        assert_eq!(writes[0].get(3), Some(&[1, 0, 0][..]), "attempt 1");
        assert_eq!(writes[1].get(2), Some(&[0, UNKNOWN][..]));
        // Started over: on two cells walled in by rock, only rock fits.
        assert_eq!(writes[1].get(1), Some(&[1, 0][..]));
    }
}
