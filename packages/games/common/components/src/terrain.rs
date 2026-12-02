//! The ground (D-84): chunks of solid rock, 16 by 16 tiles a level, the
//! solid things standing on it, and stairs between levels. Every system
//! that needs to know where a body can stand, walk or see asks a
//! [`Terrain`] built from the same columns.

use crate::{Chunk, Size, Tile};
use antwika_domain::storage::ColumnRef;
use std::collections::{BTreeMap, BTreeSet};

/// A chunk's side, in tiles.
pub const SIDE: i32 = 16;
/// A tile on a level: across, down, level.
pub type Spot = (i32, i32, i32);
/// The cost of a step across or down, and of one corner to corner.
pub const STRAIGHT: u32 = 10;
pub const DIAGONAL: u32 = 14;

/// Where the rows of a chunk start in its words.
const ROWS: usize = 4;

/// The chunk a tile is in.
#[must_use]
pub fn chunk_of((x, y, z): Spot) -> Spot {
    (x.div_euclid(SIDE), y.div_euclid(SIDE), z)
}

/// A tile's place inside its chunk.
fn inside((x, y, _): Spot) -> (usize, u32) {
    (
        usize::try_from(y.rem_euclid(SIDE)).unwrap_or(0),
        u32::try_from(x.rem_euclid(SIDE)).unwrap_or(0),
    )
}

/// Makes the tile `at`, in the chunk whose words these are, rock or
/// open, and counts the change in its version; returns whether it was
/// rock.
pub fn set_rock(words: &mut [u32], at: Spot, rock: bool) -> bool {
    let (row, column) = inside(at);
    let Some(bits) = words.get_mut(ROWS.saturating_add(row)) else {
        return false;
    };
    let was = *bits >> column & 1 == 1;
    let mask = 1u32 << column;
    *bits = if rock { *bits | mask } else { *bits & !mask };
    if was != rock {
        let mut chunk = Chunk::read(words);
        chunk.version = chunk.version.wrapping_add(1);
        chunk.write(words);
    }
    was
}

/// The ground as one system sees it this tick.
#[derive(Clone, Debug, Default)]
pub struct Terrain {
    chunks: BTreeMap<Spot, ([u32; 16], u32)>,
    things: BTreeSet<Spot>,
    stairs: BTreeSet<Spot>,
    /// The things and stairs of each chunk, in order.
    by_chunk: BTreeMap<Spot, Vec<Spot>>,
    edge: Edge,
    /// The chunks' column as last read, to tell what changed.
    slots: Vec<u32>,
    values: Vec<u32>,
    /// The least and greatest chunk coordinates, each axis on its own.
    extent: Option<(Spot, Spot)>,
}

/// Where the ground ends.
#[derive(Clone, Copy, Debug, Default)]
enum Edge {
    /// Where the chunks do.
    #[default]
    Chunks,
    /// With no chunks, at this width and height.
    Bounds(i32, i32),
    /// With no chunks, nowhere.
    Endless,
}

impl Terrain {
    /// The ground from the chunks, the solid things (`solids`, with their
    /// Tile and Size) and the stairs (`stairs`, with their Tile). A world
    /// without chunks is open ground, `bounds` wide and high if given,
    /// otherwise without end.
    #[must_use]
    pub fn new(
        chunks: ColumnRef<'_>,
        solids: &[u32],
        tiles: ColumnRef<'_>,
        sizes: ColumnRef<'_>,
        stairs: &[u32],
        bounds: Option<(i32, i32)>,
    ) -> Self {
        let mut terrain = Self::default();
        terrain.refresh(chunks, solids, tiles, sizes, stairs, bounds);
        terrain
    }

    /// Brings ground kept from an earlier tick up to what [`Terrain::new`]
    /// would make of the world now, and says which chunks changed: their
    /// rock, what stands on them, or whether they are there at all. It
    /// compares the chunks' bits themselves, not their versions, and
    /// reads again only those that differ.
    pub fn refresh(
        &mut self,
        chunks: ColumnRef<'_>,
        solids: &[u32],
        tiles: ColumnRef<'_>,
        sizes: ColumnRef<'_>,
        stairs: &[u32],
        bounds: Option<(i32, i32)>,
    ) -> BTreeSet<Spot> {
        let words = Chunk::WORDS;
        let read = |value: &[u32]| {
            let chunk = Chunk::read(value);
            let mut rows = [0; 16];
            rows.iter_mut()
                .zip(value.iter().skip(ROWS))
                .for_each(|(row, &bits)| *row = bits);
            ((chunk.cx, chunk.cy, chunk.z), (rows, chunk.version))
        };
        let mut dirty = BTreeSet::new();
        if self.slots == chunks.slots && self.values.len() == chunks.values.len() {
            let pairs = self.values.chunks(words).zip(chunks.values.chunks(words));
            for (before, now) in pairs.filter(|(before, now)| before != now) {
                let (old, _) = read(before);
                let (spot, value) = read(now);
                self.chunks.remove(&old);
                self.chunks.insert(spot, value);
                dirty.extend([old, spot]);
            }
        } else {
            let fresh: BTreeMap<Spot, ([u32; 16], u32)> =
                chunks.values.chunks(words).map(read).collect();
            let changed = |spot: &&Spot| self.chunks.get(spot) != fresh.get(spot);
            dirty.extend(self.chunks.keys().chain(fresh.keys()).filter(changed));
            self.chunks = fresh;
            self.slots = chunks.slots.to_vec();
        }
        self.values.clear();
        self.values.extend_from_slice(chunks.values);
        if !dirty.is_empty() {
            self.extent = self.chunks.keys().fold(None, |extent, &(x, y, z)| {
                let ((lx, ly, lz), (hx, hy, hz)) = extent.unwrap_or(((x, y, z), (x, y, z)));
                Some((
                    (lx.min(x), ly.min(y), lz.min(z)),
                    (hx.max(x), hy.max(y), hz.max(z)),
                ))
            });
        }
        let tile = |slot: u32| tiles.get(slot).map(Tile::read);
        let things: BTreeSet<Spot> = solids
            .iter()
            .filter_map(|&slot| Some((tile(slot)?, sizes.get(slot).map(Size::read))))
            .flat_map(|(tile, size)| {
                let size = size.unwrap_or(Size { w: 1, h: 1 });
                let (w, h) = (
                    i32::try_from(size.w).unwrap_or(1),
                    i32::try_from(size.h).unwrap_or(1),
                );
                (0..h).flat_map(move |dy| {
                    (0..w).map(move |dx| {
                        (tile.x.saturating_add(dx), tile.y.saturating_add(dy), tile.z)
                    })
                })
            })
            .collect();
        let stairs: BTreeSet<Spot> = stairs
            .iter()
            .filter_map(|&slot| tile(slot).map(|tile| (tile.x, tile.y, tile.z)))
            .collect();
        self.edge = match bounds {
            _ if !self.chunks.is_empty() => Edge::Chunks,
            Some((w, h)) => Edge::Bounds(w, h),
            None => Edge::Endless,
        };
        let mut by_chunk: BTreeMap<Spot, Vec<Spot>> = BTreeMap::new();
        for &spot in things.iter().chain(&stairs) {
            by_chunk.entry(chunk_of(spot)).or_default().push(spot);
        }
        by_chunk.values_mut().for_each(|spots| {
            spots.sort_unstable();
            spots.dedup();
        });
        let moved = |chunk: &&Spot| self.by_chunk.get(chunk) != by_chunk.get(chunk);
        dirty.extend(self.by_chunk.keys().chain(by_chunk.keys()).filter(moved));
        (self.things, self.stairs, self.by_chunk) = (things, stairs, by_chunk);
        dirty
    }

    /// Whether there are chunks at all.
    #[must_use]
    pub fn chunked(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// Whether any chunk may lie in the box of chunks from `low` to
    /// `high`: whether the box meets that of all the chunks.
    #[must_use]
    pub fn holds(&self, low: Spot, high: Spot) -> bool {
        self.extent.is_some_and(|(least, most)| {
            low.0 <= most.0
                && low.1 <= most.1
                && low.2 <= most.2
                && high.0 >= least.0
                && high.1 >= least.1
                && high.2 >= least.2
        })
    }

    /// Whether `at` is solid rock: rock in its chunk, or in no chunk at
    /// all; without chunks, outside the bounds, if there are any.
    #[must_use]
    pub fn rock(&self, at: Spot) -> bool {
        match self.edge {
            Edge::Endless => false,
            Edge::Bounds(w, h) => !((0..w).contains(&at.0) && (0..h).contains(&at.1)),
            Edge::Chunks => {
                let (row, column) = inside(at);
                self.chunks
                    .get(&chunk_of(at))
                    .is_none_or(|(rows, _)| rows[row] >> column & 1 == 1)
            }
        }
    }

    /// Whether a body can stand on `at`: no rock, and no solid thing.
    #[must_use]
    pub fn open(&self, at: Spot) -> bool {
        !self.rock(at) && !self.things.contains(&at)
    }

    /// The version of the chunk `at` is in, if there is one.
    #[must_use]
    pub fn version(&self, chunk: Spot) -> Option<u32> {
        self.chunks.get(&chunk).map(|&(_, version)| version)
    }

    /// The chunks, in order.
    #[must_use]
    pub fn chunks(&self) -> Vec<Spot> {
        self.chunks.keys().copied().collect()
    }

    /// The solid things in a chunk, in order: what besides rock blocks
    /// the way there.
    #[must_use]
    pub fn things_in(&self, chunk: Spot) -> Vec<Spot> {
        self.by_chunk.get(&chunk).cloned().unwrap_or_default()
    }

    /// Where a body on `at` can step, and what each step costs: the eight
    /// tiles around it that are open, a corner only past two open sides,
    /// and down or up a stair.
    #[must_use]
    pub fn steps(&self, at: Spot) -> Vec<(Spot, u32)> {
        let (x, y, z) = at;
        let mut steps = Vec::with_capacity(10);
        for (dx, dy) in [
            (0, -1),
            (1, 0),
            (0, 1),
            (-1, 0),
            (1, -1),
            (1, 1),
            (-1, 1),
            (-1, -1),
        ] {
            let to = (x.saturating_add(dx), y.saturating_add(dy), z);
            let corner = dx != 0 && dy != 0;
            let sides_open = !corner
                || (self.open((x.saturating_add(dx), y, z))
                    && self.open((x, y.saturating_add(dy), z)));
            if self.open(to) && sides_open {
                steps.push((to, if corner { DIAGONAL } else { STRAIGHT }));
            }
        }
        let below = (x, y, z.saturating_add(1));
        let above = (x, y, z.saturating_sub(1));
        if self.stairs.contains(&at) && self.open(below) {
            steps.push((below, STRAIGHT));
        }
        if self.stairs.contains(&above) && self.open(above) {
            steps.push((above, STRAIGHT));
        }
        steps
    }

    /// Whether a body can walk straight from `from` to `to` on one level,
    /// without searching: each step of the line between them, drawn as
    /// Bresenham draws it, is one a body can take.
    #[must_use]
    pub fn clear(&self, from: Spot, to: Spot) -> bool {
        if from.2 != to.2 {
            return false;
        }
        let (dx, dy) = (
            i64::from(to.0.saturating_sub(from.0)).abs(),
            0i64.saturating_sub(i64::from(to.1.saturating_sub(from.1)).abs()),
        );
        let (sx, sy) = (
            to.0.saturating_sub(from.0).signum(),
            to.1.saturating_sub(from.1).signum(),
        );
        let mut error = dx.saturating_add(dy);
        let mut at = from;
        while at != to {
            let twice = error.saturating_mul(2);
            let mut next = at;
            if twice >= dy {
                error = error.saturating_add(dy);
                next.0 = next.0.saturating_add(sx);
            }
            if twice <= dx {
                error = error.saturating_add(dx);
                next.1 = next.1.saturating_add(sy);
            }
            if !self.steps(at).iter().any(|&(spot, _)| spot == next) {
                return false;
            }
            at = next;
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;

    fn column(words: u32, values: &[(u32, Vec<u32>)]) -> SparseSet {
        SparseSet::from_parts(
            words,
            values.iter().map(|(slot, _)| *slot).collect(),
            values.iter().flat_map(|(_, value)| value.clone()).collect(),
        )
        .unwrap()
    }

    /// One chunk at (0, 0) on level 0, rock along row 3 but for x 5, and
    /// one on level 1 all open; a solid thing at (8, 8, 0); stairs at
    /// (2, 2, 0).
    fn terrain() -> Terrain {
        let chunk = |z, rows: [u32; 16]| {
            let mut words = Chunk {
                z,
                ..Chunk::default()
            }
            .to_words();
            words[ROWS..ROWS + 16].copy_from_slice(&rows);
            words
        };
        let mut rows = [0; 16];
        rows[3] = 0xffff & !(1 << 5);
        let chunks = column(
            Chunk::WORDS as u32,
            &[(0, chunk(0, rows)), (1, chunk(1, [0; 16]))],
        );
        let tiles = column(
            Tile::WORDS as u32,
            &[
                (5, Tile::at(8, 8).to_words()),
                (6, Tile::at(2, 2).to_words()),
            ],
        );
        let sizes = column(Size::WORDS as u32, &[]);
        Terrain::new(chunks.view(), &[5], tiles.view(), sizes.view(), &[6], None)
    }

    #[test]
    fn rock_things_and_chunks_decide_where_bodies_stand() {
        let ground = terrain();
        assert!(ground.rock((0, 3, 0)) && !ground.rock((5, 3, 0)));
        assert!(ground.rock((20, 0, 0)), "no chunk there");
        assert!(!ground.open((8, 8, 0)) && ground.open((8, 8, 1)));
        assert_eq!(ground.version((0, 0, 0)), Some(0));
        assert_eq!(ground.chunks(), vec![(0, 0, 0), (0, 0, 1)]);
        assert_eq!(ground.things_in((0, 0, 0)), vec![(2, 2, 0), (8, 8, 0)]);
        assert_eq!(chunk_of((-1, 17, 2)), (-1, 1, 2));
        // Without chunks, open ground within bounds.
        let empty = SparseSet::new(1);
        let flat = Terrain::new(
            SparseSet::new(Chunk::WORDS as u32).view(),
            &[],
            empty.view(),
            empty.view(),
            &[],
            Some((4, 4)),
        );
        assert!(flat.open((3, 3, 0)) && !flat.open((4, 0, 0)));
        let endless = Terrain::new(
            SparseSet::new(Chunk::WORDS as u32).view(),
            &[],
            empty.view(),
            empty.view(),
            &[],
            None,
        );
        assert!(endless.open((-40, 900, 3)));
    }

    #[test]
    fn steps_go_eight_ways_round_corners_and_down_stairs() {
        let ground = terrain();
        let from = |at| {
            let mut steps: Vec<Spot> = ground.steps(at).into_iter().map(|(spot, _)| spot).collect();
            steps.sort_unstable();
            steps
        };
        // Below the rock row at (4, 4): no step up past it, nor its corners.
        assert!(!from((4, 4, 0)).iter().any(|&(_, y, _)| y == 3));
        // Through the gap at (5, 3): straight up and down only.
        assert_eq!(from((5, 3, 0)), vec![(5, 2, 0), (5, 4, 0)]);
        // The stairs at (2, 2) go down a level, and up again from below.
        assert!(from((2, 2, 0)).contains(&(2, 2, 1)));
        assert!(from((2, 2, 1)).contains(&(2, 2, 0)));
        assert!(ground.steps((1, 1, 0)).contains(&((2, 2, 0), DIAGONAL)));
    }

    #[test]
    fn straight_walks_are_clear_only_past_nothing_solid() {
        let ground = terrain();
        assert!(ground.clear((0, 5, 0), (12, 6, 0)));
        assert!(!ground.clear((0, 5, 0), (0, 0, 0)), "through the rock row");
        assert!(ground.clear((5, 6, 0), (5, 0, 0)), "through the gap");
        assert!(!ground.clear((6, 8, 0), (10, 8, 0)), "the thing at (8, 8)");
        assert!(!ground.clear((0, 0, 0), (0, 0, 1)), "not between levels");
        assert!(ground.clear((3, 3, 1), (3, 3, 1)));
        let mut words = Chunk::default().to_words();
        assert!(!set_rock(&mut words, (17, 1, 0), true));
        assert!(set_rock(&mut words, (1, 1, 0), false));
        assert_eq!(Chunk::read(&words).version, 2);
        assert!(!set_rock(&mut words, (1, 1, 0), false), "open already");
        assert_eq!(Chunk::read(&words).version, 2, "nothing changed");
        assert!(!set_rock(&mut words[..2], (1, 1, 0), true), "no rows");
    }
}
