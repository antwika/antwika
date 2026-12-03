//! Where things are, filed by area (D-99): what sight and hearing ask
//! first, so that a body looks and listens only round itself.

use crate::hold::Links;
use crate::terrain::Spot;
use crate::{Tile, Walker};
use antwika_abi::kernel::Shared;
use antwika_domain::storage::ColumnRef;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How wide, deep and high an area is, in tiles.
pub const AREA: i32 = 8;

/// The places of the frame being run, worked out once.
static PLACES: Shared<Places> = Shared::new();

/// Every thing that walks, lies on a tile or hangs from something that
/// does, where it is, filed by area.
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
        let slots: BTreeSet<u32> = [walkers.slots, tiles.slots, attached.slots]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let mut filed: BTreeMap<Spot, Vec<(u32, Spot)>> = BTreeMap::new();
        for (slot, at) in slots
            .into_iter()
            .filter_map(|slot| Some((slot, spot(slot)?)))
        {
            filed.entry(area(at)).or_default().push((slot, at));
        }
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
