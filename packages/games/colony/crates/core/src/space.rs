//! Space (D-405): what stands on each tile of each level, one thing a
//! tile. A workshop takes its bay, three by three about its middle
//! (D-292); a stair, its tile on its own level and on the one below, its
//! foot; a bed, a wall, a door, the coffer and a pool, a tile each. The
//! plan's marks for what is to be built take theirs before it is: a
//! workshop's site its bay, a stair's place both its ends, a bed's, a
//! well's, a door's, a wall's, a stockpile's and a supply's place a tile.
//! Furniture the plan had put there takes its tile while it stands there
//! (D-498), but for a mat, and what hangs on a wall.
//!
//! Every system that puts something in the world asks it first, and
//! claims what it puts there: a thing goes only where nothing else is.
//! Before, each kept its own list of what it would not build on, and
//! each missed something: the plan kept one workshop's bay of a number
//! free and not the others', a dwarf opening a way down dug through a
//! workshop's bay, and a site built twice stood three potter's wheels
//! on one tile.
//!
//! Dwarves, creatures and things lying loose take no space: they walk
//! and lie through a workshop's bay, as on any floor.

use crate::tasks::entries;
use crate::{Fitted, Mark, Spot, Tile};
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;

/// What takes a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fixture {
    /// A workshop, its bay.
    Workshop,
    /// A stair, its top or its foot.
    Stair,
    /// A bed.
    Bed,
    /// A wall.
    Wall,
    /// A door.
    Door,
    /// The colony's coffer.
    Coffer,
    /// A pool, of nature or a well.
    Pool,
    /// A torch (D-428).
    Torch,
    /// Furniture standing where it was put (D-498).
    Fitting,
    /// A mark of the plan's, of its kind, for what is to be built there.
    Mark(u32),
}

/// A tile's taker: what it is, and the entity that is it, by slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Taker {
    pub fixture: Fixture,
    pub slot: u32,
}

/// The columns space is read from: each fixture's, and where each
/// stands.
pub struct Fixtures<'a> {
    pub tile: ColumnRef<'a>,
    pub workshop: ColumnRef<'a>,
    pub stair: ColumnRef<'a>,
    pub bed: ColumnRef<'a>,
    pub wall: ColumnRef<'a>,
    pub door: ColumnRef<'a>,
    pub coffer: ColumnRef<'a>,
    pub pool: ColumnRef<'a>,
    pub basin: ColumnRef<'a>,
    pub pump: ColumnRef<'a>,
    pub pipe: ColumnRef<'a>,
    pub valve: ColumnRef<'a>,
    pub soil: ColumnRef<'a>,
    pub torch: ColumnRef<'a>,
    pub fitted: ColumnRef<'a>,
    pub mark: ColumnRef<'a>,
}

/// What takes each tile taken.
#[derive(Clone, Debug, Default)]
pub struct Space {
    pub taken: BTreeMap<Spot, Taker>,
}

/// The tiles `fixture` takes standing at `at`.
pub fn footprint(fixture: Fixture, (x, y, z): Spot) -> Vec<Spot> {
    match fixture {
        Fixture::Workshop | Fixture::Mark(crate::SITE_MARK) => (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy), z)))
            .collect(),
        Fixture::Stair | Fixture::Mark(crate::STAIR_MARK) => {
            vec![(x, y, z), (x, y, z.saturating_add(1))]
        }
        _ => vec![(x, y, z)],
    }
}

/// The tile nearest `here` beside `site`, whose middle is `at`, that is none of
/// it and may be got to: where one who stands on it steps off to (D-576).
pub fn beside(
    site: &[Spot],
    at: Spot,
    here: (i32, i32),
    reachable: impl Fn((i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let about = (-2..=2_i32).flat_map(|dy| (-2..=2_i32).map(move |dx| (dx, dy)));
    about
        .map(|(dx, dy)| (at.0.saturating_add(dx), at.1.saturating_add(dy)))
        .filter(|&(x, y)| !site.contains(&(x, y, at.2)) && reachable((x, y)))
        .min_by_key(|&to| (to.0.abs_diff(here.0).max(to.1.abs_diff(here.1)), to))
}

/// Whether a mark of `kind` holds space for what is to be built: not
/// rock to dig, nor what is to be taken apart, nor a floor's slab, which
/// is walked on and stood on as floor is.
pub fn holds_space(kind: u32) -> bool {
    [
        crate::BED_MARK,
        crate::SITE_MARK,
        crate::PILE_MARK,
        crate::WELL_MARK,
        crate::DOOR_MARK,
        crate::WALL_MARK,
        crate::SUPPLY_MARK,
        crate::STAIR_MARK,
        crate::TORCH_MARK,
        crate::HOSPITAL_MARK,
        crate::COFFER_MARK,
        crate::FIT_MARK,
        crate::CISTERN_MARK,
        crate::PUMP_MARK,
        crate::PIPE_MARK,
        crate::VALVE_MARK,
        crate::PLOT_MARK,
        crate::GRAVE_MARK,
    ]
    .contains(&kind)
}

impl Space {
    /// Space as the world has it: each fixture, then each mark that holds
    /// space, the first to a tile taking it. In a world built through
    /// [`Space::claim`] no two fixtures share a tile; a mark on what is
    /// built already, as the plan has yet to rub it out, may.
    pub fn of(fixtures: &Fixtures) -> Self {
        let place = |slot: u32| {
            let tile = Tile::read(fixtures.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let mut space = Self::default();
        for (column, fixture) in [
            (fixtures.workshop, Fixture::Workshop),
            (fixtures.stair, Fixture::Stair),
            (fixtures.bed, Fixture::Bed),
            (fixtures.wall, Fixture::Wall),
            (fixtures.door, Fixture::Door),
            (fixtures.coffer, Fixture::Coffer),
            (fixtures.pool, Fixture::Pool),
            // A well's sump and a pump take theirs too (D-503).
            (fixtures.basin, Fixture::Pool),
            (fixtures.pump, Fixture::Pool),
            // And pipes and valves, which stand in the way (D-510).
            (fixtures.pipe, Fixture::Pool),
            (fixtures.valve, Fixture::Pool),
            // Soil laid out for a crop, and nothing else (D-511).
            (fixtures.soil, Fixture::Pool),
            (fixtures.torch, Fixture::Torch),
        ] {
            for &slot in column.slots {
                if let Some(at) = place(slot) {
                    let taker = Taker { fixture, slot };
                    for tile in footprint(fixture, at) {
                        space.taken.entry(tile).or_insert(taker);
                    }
                }
            }
        }
        // Furniture where it was put, but what is walked over or hangs
        // (D-498).
        for (slot, words) in entries(fixtures.fitted) {
            let put = Fitted::read(words);
            let at = (put.x, put.y, put.z);
            if place(slot) == Some(at) && !crate::fittings::lies_flat(put.fitting) {
                space.taken.entry(at).or_insert(Taker {
                    fixture: Fixture::Fitting,
                    slot,
                });
            }
        }
        for (slot, words) in entries(fixtures.mark) {
            let mark = Mark::read(words);
            if let Some(at) = place(slot).filter(|_| holds_space(mark.kind)) {
                let taker = Taker {
                    fixture: Fixture::Mark(mark.kind),
                    slot,
                };
                for tile in footprint(taker.fixture, at) {
                    space.taken.entry(tile).or_insert(taker);
                }
            }
        }
        space
    }

    /// What takes `at`, if anything does.
    pub fn taker(&self, at: Spot) -> Option<Taker> {
        self.taken.get(&at).copied()
    }

    /// Whether nothing takes `at`.
    pub fn free(&self, at: Spot) -> bool {
        !self.taken.contains_key(&at)
    }

    /// Whether `fixture` at `at` would take only tiles nothing takes, or
    /// that the mark `mark` holds for it.
    pub fn fits(&self, fixture: Fixture, at: Spot, mark: Option<u32>) -> bool {
        footprint(fixture, at).into_iter().all(|tile| {
            self.taker(tile)
                .is_none_or(|had| matches!(had.fixture, Fixture::Mark(_)) && Some(had.slot) == mark)
        })
    }

    /// Takes the tiles `fixture` at `at` stands on for `slot`, if it fits
    /// there (as [`Space::fits`]); else takes nothing, and says so.
    pub fn claim(&mut self, fixture: Fixture, at: Spot, slot: u32, mark: Option<u32>) -> bool {
        if !self.fits(fixture, at, mark) {
            return false;
        }
        for tile in footprint(fixture, at) {
            self.taken.insert(tile, Taker { fixture, slot });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_on_a_site_steps_off_to_the_nearest_tile_beside_it() {
        let at = (10, 10, 1);
        let bay = footprint(Fixture::Workshop, at);
        assert_eq!(beside(&bay, at, (11, 10), |_| true), Some((12, 9)));
        assert_eq!(beside(&bay, at, (11, 10), |to| to.0 < 9), Some((8, 8)));
        assert_eq!(beside(&bay, at, (11, 10), |_| false), None);
    }

    #[test]
    fn a_thing_takes_its_tiles_and_nothing_else_goes_there() {
        // D-405: a workshop takes its bay; a stair, its top and its foot;
        // a bed in the bay, or a stair whose foot is in it, does not fit.
        let mut space = Space::default();
        assert!(space.claim(Fixture::Workshop, (5, 5, 1), 10, None));
        assert!(!space.free((4, 6, 1)) && space.free((4, 6, 0)) && space.free((3, 5, 1)));
        assert!(!space.claim(Fixture::Bed, (6, 4, 1), 11, None));
        assert!(
            !space.claim(Fixture::Stair, (4, 4, 0), 12, None),
            "its foot"
        );
        assert!(space.claim(Fixture::Stair, (3, 4, 0), 12, None));
        assert_eq!(
            space.taker((3, 4, 1)),
            Some(Taker {
                fixture: Fixture::Stair,
                slot: 12
            })
        );
        // A second workshop on the first, not even partly.
        assert!(!space.claim(Fixture::Workshop, (7, 7, 1), 13, None));
        assert!(space.claim(Fixture::Workshop, (8, 8, 1), 13, None));
        // What its own mark holds, a site's bay, it may take; another's
        // mark, not.
        space.taken.insert(
            (20, 20, 0),
            Taker {
                fixture: Fixture::Mark(crate::SITE_MARK),
                slot: 30,
            },
        );
        assert!(!space.fits(Fixture::Bed, (20, 20, 0), Some(31)));
        assert!(space.claim(Fixture::Bed, (20, 20, 0), 32, Some(30)));
        // Marks that hold no space: rock to dig, a floor's slab.
        assert!(!holds_space(crate::DIG_MARK) && !holds_space(crate::FLOOR_MARK));
        assert!(holds_space(crate::PILE_MARK));
    }
}
