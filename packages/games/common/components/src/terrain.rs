//! The ground (D-84): chunks of solid rock, 16 by 16 tiles a level, the
//! solid things standing on it, stairs between levels, and air, where a
//! tile has no floor (D-88). Every system
//! that needs to know where a body can stand, walk or see asks a
//! [`Terrain`] built from the same columns.

use crate::{Air, Chunk, Size, Tile};
use antwika_abi::kernel::Shared;
use antwika_domain::storage::ColumnRef;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The ground and air of the frame being run, as the senses take it,
/// worked out once (D-99).
static SENSED: Shared<Arc<Terrain>> = Shared::new();

/// The ground last sensed, and the words it was sensed from (D-240).
static LAST_SENSED: std::sync::Mutex<Option<(Vec<u32>, Arc<Terrain>)>> =
    std::sync::Mutex::new(None);

/// A chunk's side, in tiles.
pub const SIDE: i32 = 16;
/// A tile on a level: across, down, level.
pub type Spot = (i32, i32, i32);
/// The cost of a step across or down, and of one corner to corner.
pub const STRAIGHT: u32 = 10;
pub const DIAGONAL: u32 = 14;

/// Where the rows of a chunk start in its words.
const ROWS: usize = 4;
/// Where the rows of an Air start in its words.
const AIR_ROWS: usize = 3;

/// How a body moves (D-88).
pub type Gait = u8;
/// On foot: on floors, up and down stairs, falling through air.
pub const WALK: Gait = 0;
/// On wings: over air too, and up and down through it.
pub const FLY: Gait = 1;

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
    /// The rows of air of each chunk that has any, and the Air column as
    /// last read.
    air: BTreeMap<Spot, [u32; 16]>,
    air_slots: Vec<u32>,
    air_values: Vec<u32>,
    /// The least and greatest chunk coordinates, each axis on its own.
    extent: Option<(Spot, Spot)>,
    /// All of it again, in an array of chunks, when there are chunks,
    /// for what is asked of a tile most (D-136).
    cells: Option<Cells>,
}

/// The most chunks [`Cells`] holds; ground farther flung is asked of
/// the maps.
const MOST_CELLS: i64 = 1 << 16;

/// A chunk's rock, the solid things standing in it, its air and its
/// stairs, a row of bits each, by row.
#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    chunk: bool,
    rock: [u32; 16],
    things: [u32; 16],
    air: [u32; 16],
    stairs: [u32; 16],
}

/// The box of chunks with anything in them, in an array: chunk by chunk
/// along a row, row by row down a level, then level by level.
#[derive(Clone, Debug, Default)]
struct Cells {
    low: Spot,
    span: Spot,
    cells: Vec<Cell>,
}

impl Cells {
    /// Where the chunk `chunk` is in the array, if it is in the box.
    fn index(&self, (cx, cy, z): Spot) -> Option<usize> {
        let (x, y, z) = (
            cx.checked_sub(self.low.0)?,
            cy.checked_sub(self.low.1)?,
            z.checked_sub(self.low.2)?,
        );
        let within = |at: i32, span: i32| (0..span).contains(&at);
        if !(within(x, self.span.0) && within(y, self.span.1) && within(z, self.span.2)) {
            return None;
        }
        let at = z
            .checked_mul(self.span.1)?
            .checked_add(y)?
            .checked_mul(self.span.0)?
            .checked_add(x)?;
        usize::try_from(at).ok()
    }

    /// The cell of the chunk the tile `at` is in, if it is in the box.
    fn of(&self, at: Spot) -> Option<&Cell> {
        self.cells.get(self.index(chunk_of(at))?)
    }

    /// The cell of the chunk `chunk`, which is in the box.
    fn cell(&mut self, chunk: Spot) -> &mut Cell {
        let at = self.index(chunk).unwrap_or(usize::MAX);
        &mut self.cells[at]
    }
}

/// Whether the bit of `at` is set in `rows`.
fn bit(rows: &[u32; 16], at: Spot) -> bool {
    let (row, column) = inside(at);
    rows[row] >> column & 1 == 1
}

/// Sets the bit of `at` in `rows`.
fn set_bit(rows: &mut [u32; 16], at: Spot) {
    let (row, column) = inside(at);
    rows[row] |= 1 << column;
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
    /// The ground of a tick's frozen columns with its air, unbounded and
    /// with no stairs, as sight and hearing take it: worked out once a
    /// frame and shared by every system of the plugin that asks (D-99).
    #[must_use]
    pub fn sensed(
        frame: u64,
        chunks: ColumnRef<'_>,
        solids: &[u32],
        tiles: ColumnRef<'_>,
        sizes: ColumnRef<'_>,
        air: ColumnRef<'_>,
    ) -> Arc<Self> {
        let sensed = SENSED.get(frame, || {
            // All it is sensed from, word for word: the chunks, the air,
            // and each solid thing's tile and size.
            let mut from: Vec<u32> = Vec::new();
            for column in [chunks, air] {
                from.extend(u32::try_from(column.slots.len()));
                from.extend_from_slice(column.slots);
                from.extend_from_slice(column.values);
            }
            for &solid in solids {
                for column in [tiles, sizes] {
                    let value = column.get(solid).unwrap_or_default();
                    from.extend(u32::try_from(value.len()));
                    from.extend_from_slice(value);
                }
            }
            let last = || {
                LAST_SENSED
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
            };
            let kept = last()
                .as_ref()
                .filter(|(of, _)| *of == from)
                .map(|(_, kept)| Arc::clone(kept));
            kept.unwrap_or_else(|| {
                // Built outside the lock, so that worlds run side by side
                // do not wait on each other.
                let mut terrain = Self::new(chunks, solids, tiles, sizes, &[], None);
                terrain.refresh_air(air);
                let terrain = Arc::new(terrain);
                *last() = Some((from, Arc::clone(&terrain)));
                terrain
            })
        });
        Arc::clone(&sensed)
    }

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
            // Only the rows that differ are read and kept again (D-455):
            // a wide earth's chunks are megabytes, copied whole each tick.
            let pairs = self
                .values
                .chunks_mut(words)
                .zip(chunks.values.chunks(words));
            for (before, now) in pairs.filter(|(before, now)| before[..] != now[..]) {
                let (old, _) = read(before);
                let (spot, value) = read(now);
                self.chunks.remove(&old);
                self.chunks.insert(spot, value);
                dirty.extend([old, spot]);
                before.copy_from_slice(now);
            }
        } else {
            let fresh: BTreeMap<Spot, ([u32; 16], u32)> =
                chunks.values.chunks(words).map(read).collect();
            let changed = |spot: &&Spot| self.chunks.get(spot) != fresh.get(spot);
            dirty.extend(self.chunks.keys().chain(fresh.keys()).filter(changed));
            self.chunks = fresh;
            self.slots = chunks.slots.to_vec();
            self.values = chunks.values.to_vec();
        }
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
        self.reindex(&dirty);
        dirty
    }

    /// Brings the [`Cells`] of the chunks `dirty` up to date, in place
    /// (D-455); or puts all of it in them anew, when there are none yet,
    /// or one of the chunks is outside their box. A cell with nothing in
    /// it answers as no cell does, so a box wider than it need be is the
    /// same ground. Before, every tick put every chunk of the earth in
    /// its cell again, twice, whatever had changed.
    fn reindex(&mut self, dirty: &BTreeSet<Spot>) {
        let boxed = matches!(self.edge, Edge::Chunks)
            && self
                .cells
                .as_ref()
                .is_some_and(|cells| dirty.iter().all(|&chunk| cells.index(chunk).is_some()));
        if !boxed {
            self.index();
            return;
        }
        for cells in self.cells.iter_mut() {
            for &chunk in dirty {
                let mut cell = Cell::default();
                (cell.chunk, cell.rock) = self
                    .chunks
                    .get(&chunk)
                    .map_or((false, [0; 16]), |&(rows, _)| (true, rows));
                cell.air = self.air.get(&chunk).copied().unwrap_or_default();
                for &at in self.by_chunk.get(&chunk).into_iter().flatten() {
                    if self.things.contains(&at) {
                        set_bit(&mut cell.things, at);
                    }
                    if self.stairs.contains(&at) {
                        set_bit(&mut cell.stairs, at);
                    }
                }
                *cells.cell(chunk) = cell;
            }
        }
    }

    /// Puts all of it in [`Cells`] anew, when there are chunks and the
    /// box of them is not too big.
    fn index(&mut self) {
        let things = self
            .things
            .iter()
            .chain(&self.stairs)
            .map(|&at| chunk_of(at));
        let spots = self
            .chunks
            .keys()
            .chain(self.air.keys())
            .copied()
            .chain(things);
        let extent = spots.fold(None, |extent: Option<(Spot, Spot)>, (x, y, z)| {
            let ((lx, ly, lz), (hx, hy, hz)) = extent.unwrap_or(((x, y, z), (x, y, z)));
            Some((
                (lx.min(x), ly.min(y), lz.min(z)),
                (hx.max(x), hy.max(y), hz.max(z)),
            ))
        });
        let span = |low: i32, high: i32| {
            i64::from(high)
                .saturating_sub(i64::from(low))
                .saturating_add(1)
        };
        let boxed = extent
            .filter(|_| matches!(self.edge, Edge::Chunks))
            .and_then(|(low, high)| {
                let spans = [
                    span(low.0, high.0),
                    span(low.1, high.1),
                    span(low.2, high.2),
                ];
                let count = spans
                    .iter()
                    .fold(1_i64, |count, &span| count.saturating_mul(span));
                let [x, y, z] = spans.map(|span| i32::try_from(span).unwrap_or(i32::MAX));
                let count = usize::try_from(count)
                    .ok()
                    .filter(|_| count <= MOST_CELLS)?;
                Some(Cells {
                    low,
                    span: (x, y, z),
                    cells: vec![Cell::default(); count],
                })
            });
        self.cells = boxed.map(|mut cells| {
            for (&chunk, &(rows, _)) in &self.chunks {
                let cell = cells.cell(chunk);
                (cell.chunk, cell.rock) = (true, rows);
            }
            for (&chunk, &rows) in &self.air {
                cells.cell(chunk).air = rows;
            }
            for &at in &self.things {
                set_bit(&mut cells.cell(chunk_of(at)).things, at);
            }
            for &at in &self.stairs {
                set_bit(&mut cells.cell(chunk_of(at)).stairs, at);
            }
            cells
        });
    }

    /// Whether `at` is a stair's tile.
    fn stair(&self, at: Spot) -> bool {
        match &self.cells {
            Some(cells) => cells.of(at).is_some_and(|cell| bit(&cell.stairs, at)),
            None => self.stairs.contains(&at),
        }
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
        if let Some(cells) = &self.cells {
            return cells
                .of(at)
                .is_none_or(|cell| !cell.chunk || bit(&cell.rock, at));
        }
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

    /// Whether a body can be on `at`: no rock, and no solid thing.
    #[must_use]
    pub fn open(&self, at: Spot) -> bool {
        match &self.cells {
            Some(cells) => cells
                .of(at)
                .is_some_and(|cell| cell.chunk && !bit(&cell.rock, at) && !bit(&cell.things, at)),
            None => !self.rock(at) && !self.things.contains(&at),
        }
    }

    /// Brings the air kept from an earlier tick up to the Air column
    /// `air` (D-88), and says which chunks' air changed.
    pub fn refresh_air(&mut self, air: ColumnRef<'_>) -> BTreeSet<Spot> {
        let words = Air::WORDS;
        let read = |value: &[u32]| {
            let layer = Air::read(value);
            let mut rows = [0; 16];
            rows.iter_mut()
                .zip(value.iter().skip(AIR_ROWS))
                .for_each(|(row, &bits)| *row = bits);
            ((layer.cx, layer.cy, layer.z), rows)
        };
        let mut dirty = BTreeSet::new();
        if self.air_slots == air.slots && self.air_values.len() == air.values.len() {
            let pairs = self
                .air_values
                .chunks_mut(words)
                .zip(air.values.chunks(words));
            for (before, now) in pairs.filter(|(before, now)| before[..] != now[..]) {
                let (old, _) = read(before);
                let (spot, rows) = read(now);
                self.air.remove(&old);
                self.air.insert(spot, rows);
                dirty.extend([old, spot]);
                before.copy_from_slice(now);
            }
        } else {
            let fresh: BTreeMap<Spot, [u32; 16]> = air.values.chunks(words).map(read).collect();
            let changed = |spot: &&Spot| self.air.get(spot) != fresh.get(spot);
            dirty.extend(self.air.keys().chain(fresh.keys()).filter(changed));
            self.air = fresh;
            self.air_slots = air.slots.to_vec();
            self.air_values = air.values.to_vec();
        }
        self.reindex(&dirty);
        dirty
    }

    /// Whether `at` has no floor, so that what cannot fly falls through
    /// it to the level below (D-88).
    #[must_use]
    pub fn air(&self, at: Spot) -> bool {
        if let Some(cells) = &self.cells {
            return cells.of(at).is_some_and(|cell| bit(&cell.air, at));
        }
        self.air
            .get(&chunk_of(at))
            .is_some_and(|rows| bit(rows, at))
    }

    /// Whether a body moving by `gait` can stop on `at`: on foot, an
    /// open tile with a floor, or one opened over rock not dug yet, not one
    /// over a pool or a tree, which it falls beside (D-547); on wings, any
    /// open tile.
    #[must_use]
    pub fn passable(&self, at: Spot, gait: Gait) -> bool {
        let below = (at.0, at.1, at.2.saturating_add(1));
        self.open(at) && (gait == FLY || !self.air(at) || self.rock(below))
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
    pub fn steps(&self, at: Spot, gait: Gait) -> Vec<(Spot, u32)> {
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
            if self.passable(to, gait) && sides_open {
                steps.push((to, if corner { DIAGONAL } else { STRAIGHT }));
            }
        }
        let below = (x, y, z.saturating_add(1));
        let above = (x, y, z.saturating_sub(1));
        let wings = gait == FLY;
        let down = self.stair(at) || (wings && self.air(at));
        if down && self.passable(below, gait) {
            steps.push((below, STRAIGHT));
        }
        let up = self.stair(above) || (wings && self.air(above));
        if up && self.passable(above, gait) {
            steps.push((above, STRAIGHT));
        }
        steps
    }

    /// Whether nothing blocks sight, or sound, between two tiles, not
    /// counting them: neither rock nor anything solid on the line
    /// between, and, where the line goes from one level to the next, no
    /// floor (D-89, D-92).
    #[must_use]
    pub fn sees(&self, from: Spot, to: Spot) -> bool {
        let delta = |a: i32, b: i32| i64::from(b).saturating_sub(i64::from(a));
        let (dx, dy, dz) = (
            delta(from.0, to.0),
            delta(from.1, to.1),
            delta(from.2, to.2),
        );
        let steps = dx.abs().max(dy.abs()).max(dz.abs());
        // The tile `i` of `steps` along, rounded to the nearest.
        let along = |start: i32, delta: i64, i: i64| {
            let twice = delta
                .saturating_mul(i)
                .saturating_mul(2)
                .saturating_add(steps);
            let offset = twice.div_euclid(steps.saturating_mul(2).max(1));
            i32::try_from(i64::from(start).saturating_add(offset)).unwrap_or(start)
        };
        let point = |i: i64| {
            (
                along(from.0, dx, i),
                along(from.1, dy, i),
                along(from.2, dz, i),
            )
        };
        let end = |at: Spot| at == from || at == to;
        (1..=steps).all(|i| {
            let (before, at) = (point(i.saturating_sub(1)), point(i));
            // Down or up a level, through the upper tile's missing floor.
            let upper = (at.0, at.1, before.2.min(at.2));
            let level = before.2 == at.2 || (self.air(upper) && (end(upper) || self.open(upper)));
            level && (end(at) || self.open(at))
        })
    }

    /// Whether a body moving by `gait` can go straight from `from` to
    /// `to` without searching: on one level, each step of the line
    /// between them, drawn as Bresenham draws it, is one it can take; on
    /// wings, so is each step straight up or down a column of air.
    #[must_use]
    pub fn clear(&self, from: Spot, to: Spot, gait: Gait) -> bool {
        if from.2 != to.2 {
            let column = (from.0, from.1) == (to.0, to.1);
            let dz = to.2.saturating_sub(from.2).signum();
            let mut at = from;
            while column && at != to {
                let next = (at.0, at.1, at.2.saturating_add(dz));
                if !self.steps(at, gait).iter().any(|&(spot, _)| spot == next) {
                    return false;
                }
                at = next;
            }
            return column;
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
            if !self.steps(at, gait).iter().any(|&(spot, _)| spot == next) {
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
    fn the_ground_is_sensed_again_only_once_it_changes() {
        let chunk = |rows: [u32; 16]| {
            let mut words = Chunk::default().to_words();
            words[ROWS..ROWS + 16].copy_from_slice(&rows);
            words
        };
        let chunks = column(Chunk::WORDS as u32, &[(0, chunk([1; 16]))]);
        let tiles = column(Tile::WORDS as u32, &[(5, Tile::at(8, 8).to_words())]);
        let (sizes, air) = (
            column(Size::WORDS as u32, &[]),
            column(Air::WORDS as u32, &[]),
        );
        let sense = |frame, chunks: &SparseSet, tiles: &SparseSet| {
            Terrain::sensed(
                frame,
                chunks.view(),
                &[5],
                tiles.view(),
                sizes.view(),
                air.view(),
            )
        };
        // Frames far from any a world runs.
        let first = sense(u64::MAX - 20, &chunks, &tiles);
        let same = sense(u64::MAX - 21, &chunks, &tiles);
        assert!(Arc::ptr_eq(&first, &same), "kept while it is the same");
        let dug = column(Chunk::WORDS as u32, &[(0, chunk([0; 16]))]);
        let after = sense(u64::MAX - 22, &dug, &tiles);
        assert!(!after.rock((0, 0, 0)) && first.rock((0, 0, 0)));
        let moved = column(Tile::WORDS as u32, &[(5, Tile::at(9, 8).to_words())]);
        let shifted = sense(u64::MAX - 23, &dug, &moved);
        assert!(shifted.open((8, 8, 0)) && !shifted.open((9, 8, 0)));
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
    fn ground_flung_too_far_for_one_array_is_asked_of_the_maps() {
        // Rock at (5, 3) in a chunk at (0, 0), and another chunk far off.
        let chunk = |cx, cy| {
            let mut words = Chunk {
                cx,
                cy,
                ..Chunk::default()
            }
            .to_words();
            words[ROWS + 3] = 1 << 5;
            words
        };
        let chunks = column(
            Chunk::WORDS as u32,
            &[(0, chunk(0, 0)), (1, chunk(300, 300))],
        );
        let empty = SparseSet::new(1);
        let ground = Terrain::new(chunks.view(), &[], empty.view(), empty.view(), &[], None);
        assert!(ground.cells.is_none());
        assert!(ground.rock((5, 3, 0)) && !ground.rock((4, 3, 0)) && ground.rock((20, 0, 0)));
        assert!(ground.open((4, 3, 0)) && !ground.air((4, 3, 0)));
        // Air at (4, 3).
        let mut ground = ground;
        let mut air = Air::default().to_words();
        air[AIR_ROWS + 3] = 1 << 4;
        ground.refresh_air(column(Air::WORDS as u32, &[(2, air)]).view());
        assert!(ground.cells.is_none());
        assert!(ground.air((4, 3, 0)) && !ground.air((5, 3, 0)));
    }

    #[test]
    fn a_chunk_outside_the_box_puts_all_the_ground_in_its_cells_anew() {
        // D-455: what changes inside the box of chunks is brought up to
        // date in its cell; a chunk come outside it makes the box anew,
        // with the air there was. Air at (4, 3), then a chunk beside the
        // first, open.
        let mut ground = terrain();
        let mut air = Air::default().to_words();
        air[AIR_ROWS + 3] = 1 << 4;
        ground.refresh_air(column(Air::WORDS as u32, &[(2, air)]).view());
        assert!(ground.air((4, 3, 0)) && ground.rock((20, 3, 0)));
        let chunk = |cx, z| {
            Chunk {
                cx,
                z,
                ..Chunk::default()
            }
            .to_words()
        };
        let chunks = column(
            Chunk::WORDS as u32,
            &[(0, chunk(0, 0)), (1, chunk(0, 1)), (7, chunk(1, 0))],
        );
        let empty = SparseSet::new(1);
        let changed = ground.refresh(chunks.view(), &[], empty.view(), empty.view(), &[], None);
        assert!(changed.contains(&(1, 0, 0)));
        assert!(ground.cells.is_some());
        assert!(ground.air((4, 3, 0)) && !ground.rock((20, 3, 0)));
        // A chunk gone from inside the box leaves a cell with nothing in
        // it, which is rock, as no cell is.
        let fewer = column(Chunk::WORDS as u32, &[(0, chunk(0, 0)), (7, chunk(1, 0))]);
        ground.refresh(fewer.view(), &[], empty.view(), empty.view(), &[], None);
        assert!(ground.rock((4, 3, 1)) && !ground.open((4, 3, 1)));
    }

    #[test]
    fn steps_go_eight_ways_round_corners_and_down_stairs() {
        let ground = terrain();
        let from = |at| {
            let mut steps: Vec<Spot> = ground
                .steps(at, WALK)
                .into_iter()
                .map(|(spot, _)| spot)
                .collect();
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
        assert!(
            ground
                .steps((1, 1, 0), WALK)
                .contains(&((2, 2, 0), DIAGONAL))
        );
    }

    #[test]
    fn straight_walks_are_clear_only_past_nothing_solid() {
        let ground = terrain();
        assert!(ground.clear((0, 5, 0), (12, 6, 0), WALK));
        assert!(
            !ground.clear((0, 5, 0), (0, 0, 0), WALK),
            "through the rock row"
        );
        assert!(ground.clear((5, 6, 0), (5, 0, 0), WALK), "through the gap");
        assert!(
            !ground.clear((6, 8, 0), (10, 8, 0), WALK),
            "the thing at (8, 8)"
        );
        assert!(
            !ground.clear((0, 0, 0), (0, 0, 1), WALK),
            "not between levels"
        );
        assert!(ground.clear((3, 3, 1), (3, 3, 1), WALK));
        let mut words = Chunk::default().to_words();
        assert!(!set_rock(&mut words, (17, 1, 0), true));
        assert!(set_rock(&mut words, (1, 1, 0), false));
        assert_eq!(Chunk::read(&words).version, 2);
        assert!(!set_rock(&mut words, (1, 1, 0), false), "open already");
        assert_eq!(Chunk::read(&words).version, 2, "nothing changed");
        assert!(!set_rock(&mut words[..2], (1, 1, 0), true), "no rows");
    }

    #[test]
    fn air_lets_wings_up_and_down_and_feet_not_onto_it() {
        let mut ground = terrain();
        // Air at (4, 4) on level 0, open to level 1 below.
        let mut rows = [0u32; 16];
        rows[4] = 1 << 4;
        let layer = |rows: &[u32; 16]| {
            let mut words = Air::default().to_words();
            words[AIR_ROWS..].copy_from_slice(rows);
            words
        };
        let air = column(Air::WORDS as u32, &[(9, layer(&rows))]);
        assert_eq!(ground.refresh_air(air.view()), BTreeSet::from([(0, 0, 0)]));
        assert!(ground.air((4, 4, 0)) && !ground.air((4, 4, 1)) && !ground.air((40, 4, 0)));
        assert!(ground.passable((4, 4, 0), FLY) && !ground.passable((4, 4, 0), WALK));
        // Over the rock of a level with no chunk, air is no drop.
        let mut bare = Terrain::new(
            column(
                Chunk::WORDS as u32,
                &[(0, {
                    let mut words = Chunk::default().to_words();
                    words[ROWS..].fill(0);
                    words
                })],
            )
            .view(),
            &[],
            column(Tile::WORDS as u32, &[]).view(),
            column(Size::WORDS as u32, &[]).view(),
            &[],
            None,
        );
        bare.refresh_air(air.view());
        assert!(bare.passable((4, 4, 0), WALK));
        let to = |gait| -> Vec<Spot> {
            ground
                .steps((4, 4, 0), gait)
                .into_iter()
                .map(|(at, _)| at)
                .collect()
        };
        assert!(to(FLY).contains(&(4, 4, 1)), "down through the air");
        assert!(!to(WALK).contains(&(4, 4, 1)));
        assert!(
            !ground
                .steps((3, 4, 0), WALK)
                .iter()
                .any(|&(at, _)| at == (4, 4, 0)),
            "feet keep off air"
        );
        assert!(
            ground
                .steps((4, 4, 1), FLY)
                .iter()
                .any(|&(at, _)| at == (4, 4, 0)),
            "and back up"
        );
        assert!(ground.clear((4, 4, 0), (4, 4, 1), FLY) && ground.clear((4, 4, 1), (4, 4, 0), FLY));
        assert!(!ground.clear((4, 4, 0), (4, 4, 1), WALK));
        assert!(!ground.clear((4, 4, 0), (5, 4, 1), FLY), "not aslant");
        // Unchanged, then moved, then gone.
        assert_eq!(ground.refresh_air(air.view()), BTreeSet::new());
        rows[4] = 1 << 5;
        let moved = column(Air::WORDS as u32, &[(9, layer(&rows))]);
        assert_eq!(
            ground.refresh_air(moved.view()),
            BTreeSet::from([(0, 0, 0)])
        );
        assert!(ground.air((5, 4, 0)) && !ground.air((4, 4, 0)));
        let none = column(Air::WORDS as u32, &[]);
        assert_eq!(ground.refresh_air(none.view()), BTreeSet::from([(0, 0, 0)]));
        assert!(!ground.air((5, 4, 0)));
    }
}
