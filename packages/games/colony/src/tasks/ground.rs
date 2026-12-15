//! The ground as a mind sees it (D-116, D-126, D-133, D-150): each level's
//! tiles, rock, ore and air, the bits of the chunks they are read from,
//! the levels joined to the first, and each level's ground kept between
//! ticks by what it was made of.

use super::*;

/// One level's ground as a mind sees it (D-116): where it can stand and
/// walk, its rock, by the slot of its chunk, its ore, and its air; and,
/// to look a tile up rather than search (D-126), each tile of rock by its
/// place in that list.
pub(crate) struct Ground {
    pub(crate) grid: Grid,
    pub(crate) rock: Vec<(u32, (i32, i32))>,
    pub(crate) ore: TileMap,
    pub(crate) air: TileMap,
    pub(crate) order: TileMap,
}

/// A number for some tiles of a level, looked up by tile in an array,
/// where searches ask of every tile they pass (D-135); a tile outside
/// has none.
pub(crate) struct TileMap {
    width: i32,
    height: i32,
    at: Vec<u32>,
}

impl TileMap {
    /// No number for any tile.
    /// Not tuning: a number that names it (D-390).
    const NONE: u32 = u32::MAX;

    pub(crate) fn new(width: i32, height: i32) -> Self {
        let tiles = usize::try_from(width.max(0).saturating_mul(height.max(0))).unwrap_or(0);
        Self {
            width,
            height,
            at: vec![Self::NONE; tiles],
        }
    }

    fn index(&self, (x, y): (i32, i32)) -> Option<usize> {
        ((0..self.width).contains(&x) && (0..self.height).contains(&y))
            .then(|| usize::try_from(y.saturating_mul(self.width).saturating_add(x)).ok())
            .flatten()
    }

    /// Gives `tile` the number `value`.
    pub(crate) fn insert(&mut self, tile: (i32, i32), value: usize) {
        let value = u32::try_from(value).unwrap_or(Self::NONE);
        let at = self.index(tile).unwrap_or(usize::MAX);
        self.at
            .get_mut(at)
            .into_iter()
            .for_each(|entry| *entry = value);
    }

    /// Marks `tile`, as one of a set.
    pub(crate) fn mark(&mut self, tile: (i32, i32)) {
        self.insert(tile, 0);
    }

    /// The number of `tile`, if it has one.
    pub(crate) fn get(&self, tile: &(i32, i32)) -> Option<usize> {
        self.index(*tile)
            .and_then(|at| self.at.get(at))
            .filter(|&&value| value != Self::NONE)
            .and_then(|&value| usize::try_from(value).ok())
    }

    /// Whether `tile` has a number, or is marked.
    pub(crate) fn contains(&self, tile: &(i32, i32)) -> bool {
        self.get(tile).is_some()
    }
}

/// The four tiles beside `(x, y)`.
pub(crate) fn sides((x, y): (i32, i32)) -> [(i32, i32); 4] {
    [
        (x, y.saturating_sub(1)),
        (x.saturating_sub(1), y),
        (x.saturating_add(1), y),
        (x, y.saturating_add(1)),
    ]
}

/// What the colony's opener does with its hand to open a way to another
/// level (D-116): fetch so many stone blocks of a stack from the mason's
/// store, or set its stool down where it stands.
#[derive(Clone, Copy)]
pub(crate) enum Opening {
    Fetch(u32, u32),
    Stool(u32),
}

/// A read column's entries: each slot with its value.
pub(crate) fn entries(column: ColumnRef<'_>) -> impl Iterator<Item = (u32, &[u32])> {
    let words = usize::try_from(column.words).unwrap_or(1).max(1);
    column
        .slots
        .iter()
        .copied()
        .zip(column.values.chunks(words))
}

/// The tiles [`bits`] finds, in a read column's entries, on the cave's
/// own level.
pub(crate) fn bits_of<'w>(
    entries: impl IntoIterator<Item = (u32, &'w [u32])>,
    rows: usize,
) -> Vec<(u32, (i32, i32))> {
    // Only the first level's chunks are read (D-150).
    let first = entries
        .into_iter()
        .filter(|(_, words)| words.get(2).is_some_and(|&z| z == 0));
    bits_in(first, rows)
        .into_iter()
        .map(|(slot, (x, y, _))| (slot, (x, y)))
        .collect()
}

/// The tiles set in chunk-shaped bits whose rows start at `rows`, on
/// every level (D-116): each with the slot it is in.
pub(crate) fn bits_in<'w>(
    entries: impl IntoIterator<Item = (u32, &'w [u32])>,
    rows: usize,
) -> Vec<(u32, (i32, i32, i32))> {
    let mut set = Vec::new();
    for (slot, words) in entries {
        let [cx, cy, z] = [0, 1, 2].map(|i| words.get(i).copied().unwrap_or(0).cast_signed());
        let level = words.get(rows..).unwrap_or_default().iter().take(16);
        for (row, &bits) in level.enumerate() {
            for bit in (0..16).filter(|&bit| bits >> bit & 1 == 1) {
                let x = cx.saturating_mul(SIDE).saturating_add(bit);
                let y = cy
                    .saturating_mul(SIDE)
                    .saturating_add(i32::try_from(row).unwrap_or(0));
                set.push((slot, (x, y, z)));
            }
        }
    }
    set
}

/// Whether the way the plan wants opened, to level `toward`, if it wants
/// one, lies further than the level next to `level`; and if so, of the
/// `ways` from it, the stair the opener takes toward it, once it carries
/// a stair's blocks, `blocks` of the `stair_blocks` one takes (D-150).
pub(crate) fn onward(
    ways: &[Spot],
    level: i32,
    toward: Option<i32>,
    (blocks, stair_blocks): (u32, u32),
) -> (bool, Option<Spot>) {
    let Some(toward) = toward.filter(|&toward| toward.abs_diff(level) > 1) else {
        return (false, None);
    };
    let way = ways
        .iter()
        .copied()
        .find(|&(_, _, z)| (z > level) == (toward > level))
        .filter(|_| blocks >= stair_blocks);
    (true, way)
}

/// The levels the colony reaches (D-150): the first, and each joined to
/// it level by level, a stair or a hole of `air` on each to the next;
/// caves joined deep in the earth but not to these are not reached.
pub(crate) fn reached_levels<'s>(
    stairs: impl IntoIterator<Item = &'s Spot>,
    air: ColumnRef<'_>,
) -> BTreeSet<i32> {
    // The levels with a way down from them.
    let ways: BTreeSet<i32> = stairs
        .into_iter()
        .map(|&(_, _, z)| z)
        .chain(entries(air).filter_map(|(_, words)| {
            let open = words
                .get(3..)
                .is_some_and(|rows| rows.iter().any(|&row| row != 0));
            open.then(|| words.get(2).copied().unwrap_or(0).cast_signed())
        }))
        .collect();
    let mut reached = BTreeSet::from([0]);
    let mut down = 0_i32;
    while ways.contains(&down) {
        down = down.saturating_add(1);
        reached.insert(down);
    }
    let mut up = 0_i32;
    while ways.contains(&up.saturating_sub(1)) {
        up = up.saturating_sub(1);
        reached.insert(up);
    }
    reached
}

/// The chunk-shaped entities of `column` on the levels of `levels`, in
/// order.
pub(crate) fn on_levels<'c>(
    column: ColumnRef<'c>,
    levels: &[i32],
) -> impl Iterator<Item = (u32, &'c [u32])> {
    entries(column).filter(|(_, words)| {
        words
            .get(2)
            .is_some_and(|&z| levels.binary_search(&z.cast_signed()).is_ok())
    })
}

/// Each chunk-shaped entity of `entries` by where it is: its chunk and
/// level (D-150).
pub(crate) fn headers<'w>(
    entries: impl IntoIterator<Item = (u32, &'w mut [u32])>,
) -> BTreeMap<Spot, u32> {
    entries
        .into_iter()
        .map(|(slot, words)| {
            let [cx, cy, z] = [0, 1, 2].map(|i| words.get(i).copied().unwrap_or(0).cast_signed());
            ((cx, cy, z), slot)
        })
        .collect()
}

/// Whether the bit of `tile` is set in chunk-shaped bits whose rows
/// start at `rows`.
pub(crate) fn has_bit(words: &[u32], rows: usize, tile: Spot) -> bool {
    let row = usize::try_from(tile.1.rem_euclid(SIDE)).unwrap_or(0);
    let bit = u32::try_from(tile.0.rem_euclid(SIDE)).unwrap_or(0);
    words
        .get(rows.saturating_add(row))
        .is_some_and(|bits| bits >> bit & 1 == 1)
}

/// Clears the bit of `tile` in chunk-shaped bits whose rows start at
/// `rows`.
pub(crate) fn clear_bit(words: &mut [u32], rows: usize, tile: (i32, i32)) {
    put_bit(words, rows, tile, false);
}

/// Sets or clears the bit of `tile` in chunk-shaped bits whose rows
/// start at `rows`.
pub(crate) fn put_bit(words: &mut [u32], rows: usize, tile: (i32, i32), on: bool) {
    let row = usize::try_from(tile.1.rem_euclid(SIDE)).unwrap_or(0);
    let bit = u32::try_from(tile.0.rem_euclid(SIDE)).unwrap_or(0);
    words
        .get_mut(rows.saturating_add(row))
        .into_iter()
        .for_each(|bits| {
            if on {
                *bits |= 1u32 << bit;
            } else {
                *bits &= !(1u32 << bit);
            }
        });
}

/// Where the entities of `slots` are, by their Tile.
pub(crate) fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// Adds `change` to what `who` will come to feel for `whom` this tick.
pub(crate) fn warm(warming: &mut BTreeMap<(u32, u32), i32>, key: (u32, u32), change: i32) {
    let warmth = warming.entry(key).or_default();
    *warmth = warmth.saturating_add(change);
}

/// The tile a destination names.
pub(crate) fn at_of(destination: &Destination) -> (i32, i32) {
    (destination.x, destination.y)
}

/// Each level's ground, and its regions.
pub(crate) type Levels = (
    BTreeMap<i32, std::sync::Arc<Ground>>,
    BTreeMap<i32, std::sync::Arc<Regions>>,
);

/// A level's ground and regions, by what they were made of (D-133).
pub(crate) struct KeptLevel {
    pub(crate) made_of: Vec<u32>,
    pub(crate) ground: std::sync::Arc<Ground>,
    pub(crate) regions: std::sync::Arc<Regions>,
}

/// The ground of every level and its regions, each kept by what it was
/// made of, so that a change to one level works out only that one again
/// (D-133, D-150).
#[derive(Default)]
pub(crate) struct Grounds {
    pub(crate) levels: BTreeMap<i32, KeptLevel>,
    /// The levels last worked out, with all they were made of, whole
    /// (D-239).
    pub(crate) last: Option<LastGround>,
}

/// Every level as last worked out, with the columns of chunks, lodes and
/// air and the solid things it was made of: while they are the same,
/// to the word, so is every level, with no need to sort them by level
/// to compare (D-239).
pub(crate) struct LastGround {
    columns: Vec<(Vec<u32>, Vec<u32>)>,
    solid_at: Vec<Spot>,
    pub(crate) levels: Levels,
}

impl LastGround {
    /// The levels made of `columns` and `solid_at`.
    pub(crate) fn of(columns: &[ColumnRef<'_>], solid_at: Vec<Spot>, levels: Levels) -> Self {
        Self {
            columns: columns
                .iter()
                .map(|column| (column.slots.to_vec(), column.values.to_vec()))
                .collect(),
            solid_at,
            levels,
        }
    }

    /// Whether `columns` and `solid_at` are what these levels were made of.
    pub(crate) fn same(&self, columns: &[ColumnRef<'_>], solid_at: &[Spot]) -> bool {
        self.solid_at == solid_at
            && self.columns.len() == columns.len()
            && self
                .columns
                .iter()
                .zip(columns)
                .all(|((slots, values), column)| {
                    slots.as_slice() == column.slots && values.as_slice() == column.values
                })
    }
}

/// The surface's regions a stair down from it is in or beside, where
/// one coming up from below arrives (D-184); none with no stair.
pub(crate) fn stair_regions(surface: &Regions, stairs: &[Spot]) -> BTreeSet<u32> {
    stairs
        .iter()
        .filter(|&&(_, _, z)| z == 0)
        .flat_map(|&(x, y, _)| std::iter::once((x, y)).chain(sides((x, y))))
        .filter_map(|tile| surface.of(tile))
        .collect()
}

/// Whether one coming up a stair can walk to `at` on the surface: it, or
/// a tile beside it, is in a region a stair is in or beside, or there is
/// no stair to tell by (D-184).
pub(crate) fn up_to(surface: &Regions, tops: &BTreeSet<u32>, at: (i32, i32)) -> bool {
    tops.is_empty()
        || std::iter::once(at).chain(sides(at)).any(|tile| {
            surface
                .of(tile)
                .is_some_and(|region| tops.contains(&region))
        })
}

/// Whether the tile `at`, gone, would part the floor beside it: its open
/// sides are not all joined round it by `open` tiles (D-255). A way down
/// dug there would shut in whoever is on its far side.
pub(crate) fn parts((x, y): (i32, i32), open: impl Fn((i32, i32)) -> bool) -> bool {
    // Round it, a side and a corner in turn.
    let round = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ]
    .map(|(dx, dy)| open((x.saturating_add(dx), y.saturating_add(dy))));
    let sides = round.iter().step_by(2).filter(|&&open| open).count();
    // Two sides next to each other are joined by the corner between.
    let joins = [(0, 1, 2), (2, 3, 4), (4, 5, 6), (6, 7, 0)]
        .into_iter()
        .filter(|&(side, corner, next)| round[side] && round[corner] && round[next])
        .count();
    sides > joins.saturating_add(1)
}

/// Each level's regions one can walk to from the surface by the colony's
/// `stairs`: those a stair down from the surface is in or beside, and on
/// from each, the region at the other end of any stair it holds (D-249).
/// A cave on a level a stair reaches, but walled off from it, is none.
pub(crate) fn joined_regions(
    regions: &BTreeMap<i32, std::sync::Arc<Regions>>,
    stairs: &[Spot],
) -> BTreeSet<(i32, u32)> {
    let around = |(x, y): (i32, i32), z: i32| -> Vec<(i32, u32)> {
        regions.get(&z).map_or_else(Vec::new, |level| {
            std::iter::once((x, y))
                .chain(sides((x, y)))
                .filter_map(|tile| Some((z, level.of(tile)?)))
                .collect()
        })
    };
    let ends: Vec<[Vec<(i32, u32)>; 2]> = stairs
        .iter()
        .map(|&(x, y, z)| [z, z.saturating_add(1)].map(|z| around((x, y), z)))
        .collect();
    let mut joined: BTreeSet<(i32, u32)> = ends
        .iter()
        .flatten()
        .flatten()
        .filter(|&&(z, _)| z == 0)
        .copied()
        .collect();
    loop {
        let had = joined.len();
        for [top, foot] in &ends {
            if top.iter().chain(foot).any(|region| joined.contains(region)) {
                joined.extend(top.iter().chain(foot));
            }
        }
        if joined.len() == had {
            return joined;
        }
    }
}

#[cfg(test)]
mod parts_tests {
    use super::*;

    #[test]
    fn a_tile_between_two_floors_parts_them_and_one_at_an_end_or_in_the_open_does_not() {
        let parted = |rows: [&str; 3]| {
            parts((1, 1), |(x, y)| {
                let (x, y) = (usize::try_from(x).unwrap(), usize::try_from(y).unwrap());
                rows[y].as_bytes()[x] == b'.'
            })
        };
        assert!(parted(["###", "...", "###"]), "in a corridor");
        assert!(parted(["#.#", "..#", "###"]), "at its bend");
        assert!(parted(["..#", "...", "###"]), "one side joined, one not");
        assert!(!parted(["###", "..#", "###"]), "at its end");
        assert!(!parted(["...", "...", "###"]), "along a wall");
        assert!(!parted(["...", "...", "..."]), "in the open");
    }
}

#[cfg(test)]
mod surface_tests {
    use super::*;

    #[test]
    fn food_shut_off_by_trees_is_none_one_coming_up_a_stair_can_reach() {
        // A surface of 5 by 3, a stair at (0, 1); at (4, 0) a plum shut
        // in by blocked tiles at (3, 0) and (4, 1), as trees by rock.
        let mut grid = Grid::new(5, 3);
        grid.set_blocked((3, 0), true);
        grid.set_blocked((4, 1), true);
        let regions = grid.regions();
        let tops = stair_regions(&regions, &[(0, 1, 0), (9, 9, 3)]);
        assert!(!up_to(&regions, &tops, (4, 0)), "shut in");
        assert!(up_to(&regions, &tops, (4, 2)), "open to the stair");
        // With no stair on the surface, anything.
        assert!(up_to(&regions, &BTreeSet::new(), (4, 0)));
    }
}

#[cfg(test)]
mod joined_tests {
    use super::*;

    #[test]
    fn a_cave_walled_off_from_the_stairs_is_not_joined_to_the_surface() {
        // Three levels of 5 by 1, each but the first walled at (2, 0): a
        // stair at (0, 0) down to level 1, and one from its near side on
        // to level 2, listed first; another, from its far side down to
        // level 2's, joins those two but not to the surface.
        let mut walled = Grid::new(5, 1);
        walled.set_blocked((2, 0), true);
        let regions = BTreeMap::from([
            (0, Grid::new(5, 1).regions().into()),
            (1, walled.regions().into()),
            (2, walled.regions().into()),
        ]);
        let stairs = [(1, 0, 1), (0, 0, 0), (4, 0, 1)];
        let joined = joined_regions(&regions, &stairs);
        let at = |x: i32, z: i32| {
            let region = regions.get(&z).and_then(|level| level.of((x, 0)));
            region.is_some_and(|region| joined.contains(&(z, region)))
        };
        assert!(at(4, 0) && at(0, 1) && at(0, 2), "by the stairs");
        assert!(!at(4, 1) && !at(4, 2), "walled off");
    }
}

#[cfg(test)]
mod level_tests {
    use super::*;

    /// An Air layer of the chunk at `cx`, `cy` on level `z`, with the
    /// tile at `open` open, if any.
    fn air(cx: i32, cy: i32, z: i32, open: Option<(i32, i32)>) -> Vec<u32> {
        let mut words = vec![0; Air::WORDS];
        words[..3].copy_from_slice(&[cx, cy, z].map(i32::cast_unsigned));
        if let Some(tile) = open {
            put_bit(&mut words, 3, tile, true);
        }
        words
    }

    #[test]
    fn the_levels_reached_are_those_joined_to_the_first_level_by_level() {
        // A stair down from 0 and a hole in 1's floor reach 1 and 2; a
        // stair from 5, not joined to them, and one from -2 do not.
        let values = [air(0, 0, 1, Some((3, 4))), air(0, 0, 3, None)].concat();
        let column = ColumnRef {
            words: u32::try_from(Air::WORDS).unwrap(),
            slots: &[7, 8],
            values: &values,
            sparse: &[],
        };
        let stairs = [(1, 1, 0), (2, 2, 5), (3, 3, -2)];
        assert_eq!(reached_levels(&stairs, column), BTreeSet::from([0, 1, 2]));
        // A stair from -1 reaches up to it.
        assert_eq!(
            reached_levels(&[(0, 0, -1)], column),
            BTreeSet::from([-1, 0])
        );
        // Of the chunks, those on the levels asked for.
        let on: Vec<u32> = on_levels(column, &[3]).map(|(slot, _)| slot).collect();
        assert_eq!(on, vec![8]);
    }

    #[test]
    fn the_opener_goes_onward_toward_a_way_further_than_the_next_level() {
        let ways = [(1, 1, -1), (2, 2, 1)];
        // None wanted, or to the next level: not further.
        assert_eq!(onward(&ways, 0, None, (2, 2)), (false, None));
        assert_eq!(onward(&ways, 0, Some(1), (2, 2)), (false, None));
        // Two down: the stair down, once it carries the blocks.
        assert_eq!(onward(&ways, 0, Some(2), (2, 2)), (true, Some((2, 2, 1))));
        assert_eq!(onward(&ways, 0, Some(2), (1, 2)), (true, None));
        // Two up: the stair up.
        assert_eq!(onward(&ways, 0, Some(-2), (2, 2)), (true, Some((1, 1, -1))));
    }

    #[test]
    fn chunks_are_found_by_where_they_are_and_a_tile_by_its_bit() {
        let mut first = air(1, 2, 3, Some((17, 34)));
        let mut second = air(0, 0, 0, None);
        let entries = vec![(4, first.as_mut_slice()), (9, second.as_mut_slice())];
        let found = headers(entries);
        assert_eq!(found.get(&(1, 2, 3)), Some(&4));
        assert_eq!(found.get(&(0, 0, 0)), Some(&9));
        assert!(has_bit(&first, 3, (17, 34, 3)));
        assert!(!has_bit(&first, 3, (16, 34, 3)));
    }
}
