//! Where things are, filed by area (D-99): what sight and hearing ask
//! first, so that a body looks and listens only round itself.

use crate::hold::{Links, PART};
use crate::terrain::Spot;
use crate::{Tile, Walker};
use antwika_abi::kernel::Shared;
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How wide, deep and high an area is, in tiles.
pub const AREA: i32 = 8;

/// How many slots a core files at a time, and how many areas it puts in
/// order at a time (D-455). Not tuning: how work is shared among cores.
const RUN: usize = 8192;
const AREAS: usize = 64;

/// The places of the frame being run, worked out once.
static PLACES: Shared<Places> = Shared::new();

/// Every thing that walks, lies on a tile or hangs from something that
/// does, but a body's parts, where it is, filed by area.
#[derive(Clone, Debug, Default)]
pub struct Places {
    filed: BTreeMap<Spot, Vec<(u32, Spot)>>,
}

impl Places {
    /// Where everything in `walkers`, `tiles` and `attached` is: where
    /// what it finally hangs from walks or lies.
    #[must_use]
    pub fn new(
        links: &Links,
        walkers: ColumnRef<'_>,
        tiles: ColumnRef<'_>,
        attached: ColumnRef<'_>,
    ) -> Self {
        let spot = |slot: u32| -> Option<Spot> {
            let (root, _) = links.root(slot);
            walkers
                .get(root)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
                .or_else(|| {
                    tiles
                        .get(root)
                        .map(Tile::read)
                        .map(|tile| (tile.x, tile.y, tile.z))
                })
        };
        // A body's parts are where it is, and nobody asks for them by
        // place: filed, a crowd's would be most of what is near (D-126).
        let part = |slot: u32| links.of(slot).is_some_and(|link| link.how == PART);
        // Each column's slots in runs, side by side (D-455), a thing in
        // more than one column taken from the first: each run files its
        // own, by area.
        let runs: Vec<(u8, &[u32])> = [walkers.slots, tiles.slots, attached.slots]
            .into_iter()
            .zip(0_u8..)
            .flat_map(|(slots, column)| slots.chunks(RUN).map(move |run| (column, run)))
            .collect();
        // Side by side only with more than a run a column: for a few
        // things, a thread costs more than filing them.
        let crowd = runs.len() > 3;
        let apart = if crowd { 1 } else { runs.len() };
        let filed_runs = antwika_domain::cores::side_by_side(&runs, apart, |&(column, run)| {
            let first = |slot: u32| {
                (column < 1 || walkers.get(slot).is_none())
                    && (column < 2 || tiles.get(slot).is_none())
            };
            let mut filed: BTreeMap<Spot, Vec<(u32, Spot)>> = BTreeMap::new();
            let things = run
                .iter()
                .filter(|&&slot| first(slot) && !part(slot))
                .filter_map(|&slot| Some((slot, spot(slot)?)));
            for (slot, at) in things {
                filed.entry(area(at)).or_default().push((slot, at));
            }
            filed
        });
        let mut filed: BTreeMap<Spot, Vec<(u32, Spot)>> = BTreeMap::new();
        for (area, things) in filed_runs.into_iter().flatten() {
            filed.entry(area).or_default().extend(things);
        }
        // Each area's in slot order, as one pass over every slot in order
        // files them (D-136).
        let lists: Vec<std::sync::Mutex<&mut Vec<(u32, Spot)>>> =
            filed.values_mut().map(std::sync::Mutex::new).collect();
        let areas = if crowd { AREAS } else { lists.len() };
        antwika_domain::cores::side_by_side(&lists, areas, |list| {
            list.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .sort();
        });
        drop(lists);
        Self { filed }
    }

    /// The places of a tick's frozen columns, worked out once a frame
    /// and shared by every system of the plugin that asks.
    #[must_use]
    pub fn shared(
        frame: u64,
        links: &Links,
        walkers: ColumnRef<'_>,
        tiles: ColumnRef<'_>,
        attached: ColumnRef<'_>,
    ) -> Arc<Self> {
        PLACES.get(frame, || Self::new(links, walkers, tiles, attached))
    }

    /// Only the things `keep` keeps, filed as before (D-130).
    #[must_use]
    pub fn only(&self, keep: impl Fn(u32) -> bool) -> Self {
        let filed = self
            .filed
            .iter()
            .map(|(&area, things)| {
                let kept = things
                    .iter()
                    .filter(|&&(slot, _)| keep(slot))
                    .copied()
                    .collect();
                (area, kept)
            })
            .collect();
        Self { filed }
    }

    /// Every thing within `range` tiles of `at` on every axis, and where
    /// it is, in slot order.
    #[must_use]
    pub fn near(&self, at: Spot, range: u32) -> Vec<(u32, Spot)> {
        let range = i32::try_from(range).unwrap_or(i32::MAX);
        let (low, high) = (
            area((
                at.0.saturating_sub(range),
                at.1.saturating_sub(range),
                at.2.saturating_sub(range),
            )),
            area((
                at.0.saturating_add(range),
                at.1.saturating_add(range),
                at.2.saturating_add(range),
            )),
        );
        let within = |&(_, (x, y, z)): &(u32, Spot)| {
            let range = range.unsigned_abs();
            x.abs_diff(at.0) <= range && y.abs_diff(at.1) <= range && z.abs_diff(at.2) <= range
        };
        // The areas the range covers, or every area filed when that is
        // fewer.
        let span = |low: i32, high: i32| {
            usize::try_from(high.abs_diff(low))
                .unwrap_or(usize::MAX)
                .saturating_add(1)
        };
        let covered = span(low.0, high.0)
            .saturating_mul(span(low.1, high.1))
            .saturating_mul(span(low.2, high.2));
        let areas: Vec<&Vec<(u32, Spot)>> = if covered > self.filed.len() {
            self.filed.values().collect()
        } else {
            let cells = (low.0..=high.0).flat_map(|x| {
                (low.1..=high.1).flat_map(move |y| (low.2..=high.2).map(move |z| (x, y, z)))
            });
            cells.filter_map(|cell| self.filed.get(&cell)).collect()
        };
        let mut near: Vec<(u32, Spot)> = areas
            .into_iter()
            .flatten()
            .copied()
            .filter(within)
            .collect();
        near.sort_unstable();
        near
    }
}

impl Places {
    /// The thing `keep` keeps nearest `at` across, on any level, as the
    /// most of how far across and how far down it is; of those as near,
    /// the last by slot. It looks in rings of areas round `at`, out only
    /// as far as one could be nearer (D-135).
    #[must_use]
    pub fn nearest(&self, at: (i32, i32), keep: impl Fn(u32) -> bool) -> Option<(u32, Spot)> {
        let home = area((at.0, at.1, 0));
        let ring_of = |cell: &Spot| cell.0.abs_diff(home.0).max(cell.1.abs_diff(home.1));
        let farthest = self.filed.keys().map(ring_of).max()?;
        let away = |(x, y, _): Spot| x.abs_diff(at.0).max(y.abs_diff(at.1));
        let mut best: Option<(u32, u32, Spot)> = None;
        let nearer = |best: Option<(u32, u32, Spot)>, slot: u32, spot: Spot| {
            let candidate = (away(spot), slot, spot);
            let wins = best.is_none_or(|(far, last, _)| {
                candidate.0 < far || (candidate.0 == far && slot > last)
            });
            if wins && keep(slot) {
                Some(candidate)
            } else {
                best
            }
        };
        let reach = AREA.unsigned_abs();
        for ring in 0..=farthest {
            let ring_i = i32::try_from(ring).unwrap_or(i32::MAX);
            let (left, right) = (home.0.saturating_sub(ring_i), home.0.saturating_add(ring_i));
            let (top, bottom) = (home.1.saturating_sub(ring_i), home.1.saturating_add(ring_i));
            // The ring's cells: its top and bottom rows, and its sides
            // between them.
            let rows = (left..=right).flat_map(|x| [(x, top), (x, bottom)]);
            let sides = (top.saturating_add(1)..bottom).flat_map(|y| [(left, y), (right, y)]);
            let mut cells: Vec<(i32, i32)> = rows.chain(sides).collect();
            cells.dedup();
            for (x, y) in cells {
                for (_, things) in self.filed.range((x, y, i32::MIN)..=(x, y, i32::MAX)) {
                    for &(slot, spot) in things {
                        best = nearer(best, slot, spot);
                    }
                }
            }
            // Anything in the rings beyond is farther than this.
            if best.is_some_and(|(far, ..)| far <= ring.saturating_mul(reach)) {
                break;
            }
        }
        best.map(|(_, slot, spot)| (slot, spot))
    }
}

/// The area a spot lies in.
fn area((x, y, z): Spot) -> Spot {
    (x.div_euclid(AREA), y.div_euclid(AREA), z.div_euclid(AREA))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Attached;
    use crate::hold::HELD;
    use antwika_domain::entity::Entity;
    use antwika_domain::storage::SparseSet;

    #[test]
    fn finds_what_is_within_range_on_every_axis_and_what_hangs_from_it() {
        let walker = |x, y, z| Walker {
            x,
            y,
            z,
            ..Walker::default()
        };
        let walkers = SparseSet::from_parts(
            u32::try_from(Walker::WORDS).unwrap(),
            vec![1, 2, 3],
            [walker(0, 0, 0), walker(-9, 3, 0), walker(2, 2, 9)]
                .iter()
                .flat_map(Walker::to_words)
                .collect(),
        )
        .unwrap();
        let tiles = SparseSet::from_parts(
            u32::try_from(Tile::WORDS).unwrap(),
            vec![4],
            Tile::at(-1, -8).to_words(),
        )
        .unwrap();
        // A thing held by the walker in slot 2.
        let held = Attached {
            to: Entity::new(2, 0),
            how: HELD,
        };
        let attached = SparseSet::from_parts(
            u32::try_from(Attached::WORDS).unwrap(),
            vec![5],
            held.to_words(),
        )
        .unwrap();
        let links = Links::new(attached.slots(), attached.values(), &[0; 6]);
        let places = Places::new(&links, walkers.view(), tiles.view(), attached.view());
        let slots =
            |near: Vec<(u32, Spot)>| near.into_iter().map(|(slot, _)| slot).collect::<Vec<_>>();
        assert_eq!(slots(places.near((0, 0, 0), 8)), [1, 4]);
        assert_eq!(slots(places.only(|slot| slot != 4).near((0, 0, 0), 8)), [1]);
        assert_eq!(slots(places.near((0, 0, 0), 9)), [1, 2, 3, 4, 5]);
        assert_eq!(
            places.near((-9, 3, 0), 0),
            [(2, (-9, 3, 0)), (5, (-9, 3, 0))]
        );
        assert_eq!(slots(places.near((2, 2, 0), 7)), [1]);
        assert_eq!(slots(places.near((2, 2, 2), 7)), [1, 3]);
        assert_eq!(
            slots(Places::default().near((0, 0, 0), u32::MAX)),
            Vec::<u32>::new()
        );
    }
}
