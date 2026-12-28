//! Water running over the ground (D-497): what moves from which tile to
//! which in a tick, worked out from the water lying on each and nothing
//! else.
//!
//! A tile of floor holds at most `full` of water, up to its roof; a
//! [`Basin`](common_components::Basin), what it is deep, all of it below
//! the floor. A little, `cling`, clings to the floor where it lies.
//! Beyond that:
//!
//! - **It falls** through a hole, down a stair or a drain, as much a tick
//!   as the way lets through, while there is room below.
//! - **It evens out** with the four tiles beside it, whose air comes over
//!   to where it was, a fifth of the
//!   difference a tick, so that it never sloshes back and forth; over a
//!   basin's brim it runs in, and basins side by side stand level.
//! - **It presses.** Water standing over a body of water that fills its
//!   tiles to the roof pushes it out wherever that body meets a tile with
//!   room no higher than itself: down a corridor, or up another shaft
//!   till both stand level.
//! - **Air holds it back.** Air is not squeezed: water pushes in, from
//!   below or out of a body full to the roof, only where the air there can
//!   get away to the top level, which lies open: along the roof and up
//!   through holes and stairs, bubbling through the water in its way, but
//!   down only through tiles not full. So a chamber shut but for a way in
//!   from a flooded passage below it stays dry. What falls into a chamber
//!   from above changes places with its air.
//!
//! All moves are worked out from the water as it lay when the tick began,
//! none taking more than there is nor giving more than there is room for.

use common_components::terrain::{Spot, Terrain};
use std::collections::{BTreeMap, BTreeSet};

/// The sides of a tile water runs to.
const SIDES: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

/// One part in so many of a difference runs to a side a tick: a tile and
/// its four sides, each to end with a like share.
const SHARES: i64 = 5;

/// How water runs, from the `water` system's settings: the water that
/// fills a tile of floor to its roof, what clings to the floor, the least
/// that runs onto dry floor, and the most that falls down an open way a
/// tick, and down a drain.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub full: u32,
    pub cling: u32,
    pub least: u32,
    pub fall: u32,
    pub bore: u32,
}

/// The ground water runs over: the rock and what stands on it, how deep
/// each basin is, and where a stair or a drain leads down from.
pub struct Bed<'a> {
    pub terrain: &'a Terrain,
    pub basins: &'a BTreeMap<Spot, u32>,
    pub stairs: &'a BTreeSet<Spot>,
    pub drains: &'a BTreeSet<Spot>,
}

/// Water moved: from where, to where, and how much.
pub type Moved = (Spot, Spot, u32);

/// The tile under `at`, and the one over it.
fn under((x, y, z): Spot) -> Spot {
    (x, y, z.saturating_add(1))
}
fn over((x, y, z): Spot) -> Spot {
    (x, y, z.saturating_sub(1))
}

/// The four tiles beside `at`.
fn beside((x, y, z): Spot) -> [Spot; 4] {
    SIDES.map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z))
}

/// A tick of water running: the ground, the water as it lay and as it
/// lies now, and what has been found out about its air.
struct Tide<'a> {
    bed: &'a Bed<'a>,
    rules: Rules,
    was: &'a BTreeMap<Spot, u32>,
    now: BTreeMap<Spot, u32>,
    moved: Vec<Moved>,
    /// Whether the air of each tile asked after can get away.
    airy: BTreeMap<Spot, bool>,
    /// The ways out of each body of water asked after, by each of its
    /// tiles, each body's once.
    bodies: Vec<Vec<Spot>>,
    body_of: BTreeMap<Spot, usize>,
}

/// What runs where this tick, of the water `was` lying on each tile and
/// in each basin.
pub fn run(bed: &Bed<'_>, was: &BTreeMap<Spot, u32>, rules: Rules) -> Vec<Moved> {
    let mut tide = Tide {
        bed,
        rules,
        was,
        now: was.clone(),
        moved: Vec::new(),
        airy: BTreeMap::new(),
        bodies: Vec::new(),
        body_of: BTreeMap::new(),
    };
    for (&at, &had) in was {
        tide.sink(at, had);
        tide.spread(at, had);
    }
    tide.moved
}

impl Tide<'_> {
    /// Whether water can be at `at`: floor, or a basin.
    fn takes(&self, at: Spot) -> bool {
        self.bed.terrain.open(at) || self.bed.basins.contains_key(&at)
    }

    /// The most `at` holds.
    fn most(&self, at: Spot) -> u32 {
        self.bed.basins.get(&at).copied().unwrap_or(self.rules.full)
    }

    fn held(&self, at: Spot) -> u32 {
        self.was.get(&at).copied().unwrap_or(0)
    }

    /// Whether water fills the floor at `at` to its roof. A basin's lies
    /// under the brim, with air over it.
    fn roofed(&self, at: Spot) -> bool {
        !self.bed.basins.contains_key(&at) && self.held(at) >= self.rules.full
    }

    /// How high the water at `at` stands over its floor: below it, a
    /// basin's.
    fn stands(&self, at: Spot) -> i64 {
        let sunk = self.bed.basins.get(&at).copied().unwrap_or(0);
        i64::from(self.held(at)).saturating_sub(i64::from(sunk))
    }

    /// Whether air passes between `at` and the tile under it.
    fn holed(&self, at: Spot) -> bool {
        self.bed.terrain.air(at) || self.bed.stairs.contains(&at) || self.bed.drains.contains(&at)
    }

    /// Moves up to `most` from `from` to `to`, all but `left` of it, as
    /// far as `to` has room.
    fn pour(&mut self, from: Spot, to: Spot, most: u32, left: u32) {
        let spare = self
            .now
            .get(&from)
            .map_or(0, |had| had.saturating_sub(left));
        let there = self.now.get(&to).copied().unwrap_or(0);
        let amount = most.min(spare).min(self.most(to).saturating_sub(there));
        if amount > 0 {
            self.now
                .entry(from)
                .and_modify(|had| *had = had.saturating_sub(amount));
            self.now.insert(to, there.saturating_add(amount));
            self.moved.push((from, to, amount));
        }
    }

    /// What lies at `at` falls through the way down there, if there is
    /// one; and with no room below, presses on the water there.
    fn sink(&mut self, at: Spot, had: u32) {
        let below = under(at);
        if !self.takes(below) {
            return;
        }
        // A stair's steps hold what clings as a floor does.
        let (most, left) = if self.bed.terrain.air(at) {
            (self.rules.fall, 0)
        } else if self.bed.stairs.contains(&at) {
            (self.rules.fall, self.rules.cling)
        } else if self.bed.drains.contains(&at) {
            (self.rules.bore, 0)
        } else {
            return;
        };
        if had <= left {
            return;
        }
        if self.held(below) < self.most(below) {
            self.pour(at, below, most, left);
        } else if self.roofed(below) && !self.bed.drains.contains(&at) {
            self.press(at, below, most, left);
        }
    }

    /// The water at `at` presses on the body of water under it, at
    /// `below`: out where that body meets the lowest tile with room, no
    /// higher than `at`; on its level, till they stand level.
    fn press(&mut self, at: Spot, below: Spot, most: u32, left: u32) {
        let body = self.body(below);
        let ways = self.bodies.get(body).cloned().unwrap_or_default();
        let lowest = ways
            .into_iter()
            .filter(|&way| way != at && way.2 >= at.2)
            .min_by_key(|&way| (std::cmp::Reverse(way.2), self.stands(way), way));
        let Some(way) = lowest else { return };
        let most = if way.2 > at.2 {
            most
        } else {
            let higher = self.stands(at).saturating_sub(self.stands(way)).max(0);
            most.min(u32::try_from(higher / 2).unwrap_or(0))
        };
        self.pour(at, way, most, left);
    }

    /// The body of water filling its tiles to the roof that `from` is of,
    /// by its place in `bodies`: found with the ways out of it, each a
    /// tile with room whose air can get away, beside it, over a hole in
    /// its roof, or under one in its floor.
    fn body(&mut self, from: Spot) -> usize {
        if let Some(&body) = self.body_of.get(&from) {
            return body;
        }
        let body = self.bodies.len();
        let mut ways: BTreeSet<Spot> = BTreeSet::new();
        let mut look = vec![from];
        self.body_of.insert(from, body);
        while let Some(at) = look.pop() {
            let up = Some(over(at)).filter(|&up| self.holed(up));
            let down = self.holed(at).then(|| under(at));
            for next in beside(at).into_iter().chain(up).chain(down) {
                if !self.takes(next) {
                    continue;
                }
                if self.roofed(next) {
                    if self.body_of.insert(next, body).is_none() {
                        look.push(next);
                    }
                } else if self.airy(next) {
                    ways.insert(next);
                }
            }
        }
        self.bodies.push(ways.into_iter().collect());
        body
    }

    /// The water at `at` runs to the tiles beside it that stand lower.
    fn spread(&mut self, at: Spot, had: u32) {
        let sunk = self.bed.basins.contains_key(&at);
        let left = if sunk { 0 } else { self.rules.cling };
        if had <= left {
            return;
        }
        let height = self.stands(at);
        for to in beside(at) {
            if !self.takes(to) || (sunk && !self.bed.basins.contains_key(&to)) {
                continue;
            }
            let share = height.saturating_sub(self.stands(to)) / SHARES;
            let share = u32::try_from(share.max(0)).unwrap_or(u32::MAX);
            let dry = !self.was.contains_key(&to);
            if share == 0 || (dry && share < self.rules.least) {
                continue;
            }
            self.pour(at, to, share, left);
        }
    }

    /// Whether the air at `from`, a tile with room, can get away to the
    /// top level: along the roof to the sides and up through holes, past
    /// water too, and down only through tiles not full to the roof.
    fn airy(&mut self, from: Spot) -> bool {
        let mut pocket = BTreeSet::from([from]);
        let mut look = vec![from];
        while let Some(at) = look.pop() {
            if at.2 <= 0 || self.airy.get(&at) == Some(&true) {
                self.airy.insert(from, true);
                return true;
            }
            if self.airy.contains_key(&at) {
                continue;
            }
            let down = Some(under(at)).filter(|&to| self.holed(at) && !self.roofed(to));
            let up = Some(over(at)).filter(|&to| self.holed(to));
            for to in down.into_iter().chain(beside(at)).chain(up) {
                if self.takes(to) && pocket.insert(to) {
                    look.push(to);
                }
            }
        }
        // Shut in, and so is wherever it gets to.
        self.airy.extend(pocket.into_iter().map(|at| (at, false)));
        false
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::storage::ColumnRef;
    use common_components::{Air, Chunk};

    const RULES: Rules = Rules {
        full: 2000,
        cling: 100,
        least: 10,
        fall: 200,
        bore: 20,
    };

    /// A small world cut out of rock, its levels each a map: `.` floor,
    /// `o` a hole, `>` a stair down, `~` a basin 2,000 deep, `d` one with
    /// a drain in its bed, `D` a drain in the floor, anything else rock.
    struct Cut {
        terrain: Terrain,
        basins: BTreeMap<Spot, u32>,
        stairs: BTreeSet<Spot>,
        drains: BTreeSet<Spot>,
        water: BTreeMap<Spot, u32>,
    }

    impl Cut {
        fn new(levels: &[&[&str]]) -> Self {
            let mut basins = BTreeMap::new();
            let (mut stairs, mut drains) = (BTreeSet::new(), BTreeSet::new());
            let (mut chunks, mut airs) = (Vec::new(), Vec::new());
            for (z, rows) in levels.iter().enumerate() {
                let mut chunk = [0u32, 0, z as u32, 0].to_vec();
                chunk.extend([u32::MAX; 16]);
                let mut air = [0u32, 0, z as u32].to_vec();
                air.extend([0; 16]);
                for (y, row) in rows.iter().enumerate() {
                    for (x, tile) in row.chars().enumerate() {
                        let at = (x as i32, y as i32, z as i32);
                        if ".o>D".contains(tile) {
                            chunk[4 + y] &= !(1 << x);
                        }
                        match tile {
                            'o' => air[3 + y] |= 1 << x,
                            '>' => _ = stairs.insert(at),
                            '~' | 'd' => _ = basins.insert(at, 2000),
                            _ => {}
                        }
                        if "dD".contains(tile) {
                            drains.insert(at);
                        }
                    }
                }
                chunks.extend(chunk);
                airs.extend(air);
            }
            let slots: Vec<u32> = (0..levels.len() as u32).collect();
            let column = |values, words: usize| ColumnRef {
                slots: &slots,
                values,
                words: words as u32,
                sparse: &[],
            };
            let none = ColumnRef {
                slots: &[],
                values: &[],
                words: 1,
                sparse: &[],
            };
            let mut terrain =
                Terrain::new(column(&chunks, Chunk::WORDS), &[], none, none, &[], None);
            terrain.refresh_air(column(&airs, Air::WORDS));
            Self {
                terrain,
                basins,
                stairs,
                drains,
                water: BTreeMap::new(),
            }
        }

        fn wet(mut self, at: Spot, amount: u32) -> Self {
            self.water.insert(at, amount);
            self
        }

        /// The water after `ticks`, none made nor lost on the way, nor
        /// anywhere more than it holds.
        fn after(mut self, ticks: u32) -> Self {
            let all = |water: &BTreeMap<Spot, u32>| water.values().sum::<u32>();
            let total = all(&self.water);
            let bed = Bed {
                terrain: &self.terrain,
                basins: &self.basins,
                stairs: &self.stairs,
                drains: &self.drains,
            };
            for _ in 0..ticks {
                for (from, to, amount) in run(&bed, &self.water, RULES) {
                    *self.water.get_mut(&from).unwrap() -= amount;
                    *self.water.entry(to).or_default() += amount;
                }
                self.water.retain(|_, amount| *amount > 0);
                assert_eq!(all(&self.water), total);
                assert!(self.water.values().all(|&amount| amount <= RULES.full));
            }
            self
        }

        fn at(&self, at: Spot) -> u32 {
            self.water.get(&at).copied().unwrap_or(0)
        }
    }

    #[test]
    fn water_on_a_floor_spreads_and_evens_out() {
        // A corridor of five: 2,000 at one end stands level in the end, to
        // within what a fifth of the difference no longer moves.
        let corridor = Cut::new(&[&["....."]]).wet((0, 0, 0), 2000);
        let first = Cut::new(&[&["....."]]).wet((0, 0, 0), 2000).after(1);
        assert_eq!((first.at((0, 0, 0)), first.at((1, 0, 0))), (1600, 400));
        let even = corridor.after(400);
        for x in 0..5 {
            assert!(
                (380..=420).contains(&even.at((x, 0, 0))),
                "{:?}",
                even.water
            );
        }
    }

    #[test]
    fn what_clings_to_the_floor_stays_and_a_trickle_wets_no_dry_floor() {
        let still = Cut::new(&[&["..."]]).wet((1, 0, 0), 100).after(50);
        assert_eq!(still.at((1, 0, 0)), 100);
        // 45 has only nine to give its side.
        let rules = Rules { cling: 0, ..RULES };
        let cut = Cut::new(&[&[".."]]).wet((0, 0, 0), 45);
        let bed = Bed {
            terrain: &cut.terrain,
            basins: &cut.basins,
            stairs: &cut.stairs,
            drains: &cut.drains,
        };
        assert_eq!(run(&bed, &cut.water, rules), vec![]);
    }

    #[test]
    fn water_falls_through_a_hole_and_down_a_stair_to_the_level_below() {
        for way in ["o", ">"] {
            let cut = Cut::new(&[&[way], &["..."]]).wet((0, 0, 0), 2000);
            assert_eq!(cut.after(1).at((0, 0, 1)), 200, "a fall a tick");
            let cut = Cut::new(&[&[way], &["..."]])
                .wet((0, 0, 0), 2000)
                .after(200);
            let left = if way == "o" { 0 } else { 100 };
            assert_eq!(cut.at((0, 0, 0)), left, "{way}");
            assert!(cut.at((2, 0, 1)) > 500, "and spreads there");
        }
    }

    #[test]
    fn a_hole_over_rock_lets_nothing_through() {
        let cut = Cut::new(&[&["o"], &["#"]]).wet((0, 0, 0), 500).after(20);
        assert_eq!(cut.at((0, 0, 0)), 500);
    }

    #[test]
    fn water_on_the_floor_runs_into_a_basin_and_basins_stand_level() {
        // The floor's runs in over the brim, but for what clings; two
        // basins side by side even out; none of theirs runs out.
        let cut = Cut::new(&[&[".~~."]])
            .wet((0, 0, 0), 900)
            .wet((1, 0, 0), 1000)
            .after(400);
        assert_eq!((cut.at((0, 0, 0)), cut.at((3, 0, 0))), (100, 0));
        assert!(cut.at((1, 0, 0)).abs_diff(cut.at((2, 0, 0))) < 5);
        let brim = Cut::new(&[&["~."]]).wet((0, 0, 0), 2000).after(50);
        assert_eq!(brim.at((0, 0, 0)), 2000);
    }

    #[test]
    fn a_pool_drains_into_the_basin_below_and_its_float_shuts_the_drain_when_full() {
        // Two pools standing level, a drain in one's bed, over a cistern:
        // it fills, and floods nothing.
        let cut = Cut::new(&[&["~d"], &[".~."]])
            .wet((0, 0, 0), 2000)
            .wet((1, 0, 0), 2000);
        let cut = cut.after(1000);
        assert_eq!(cut.at((1, 0, 1)), 2000, "full");
        assert_eq!((cut.at((0, 0, 1)), cut.at((2, 0, 1))), (0, 0), "no flood");
        assert!((995..=1005).contains(&cut.at((0, 0, 0))), "{:?}", cut.water);
        // Drained over open floor, all of it runs out below.
        let out = Cut::new(&[&["d"], &["....."]])
            .wet((0, 0, 0), 2000)
            .after(600);
        assert_eq!(out.at((0, 0, 0)), 0);
    }

    #[test]
    fn water_rises_in_another_shaft_till_both_stand_level() {
        // Two shafts joined by a passage below: poured into one, the
        // passage fills, and it comes up the other.
        let levels: &[&[&str]] = &[&["o#o"], &["..."]];
        let mut cut = Cut::new(levels);
        for x in 0..3 {
            cut = cut.wet((x, 0, 1), 2000);
        }
        let cut = cut.wet((0, 0, 0), 1000).after(100);
        let (one, other) = (cut.at((0, 0, 0)), cut.at((2, 0, 0)));
        assert!(one.abs_diff(other) < 5 && one > 490, "{one} {other}");
    }

    #[test]
    fn air_with_no_way_out_keeps_water_from_rising_into_a_chamber() {
        // A shaft from the top down to a passage on level 2, and up from
        // its far end a chamber on level 1. With a hole in its roof it
        // fills as the shaft does; shut, its air stays and it is dry,
        // though the shaft beside it stands full.
        let top = |roof: &'static str| -> Cut {
            let levels: Vec<Vec<&'static str>> = vec![vec![roof], vec!["o#oo"], vec!["...."]];
            let levels: Vec<&[&str]> = levels.iter().map(Vec::as_slice).collect();
            let mut cut = Cut::new(&levels);
            for x in 0..4 {
                cut = cut.wet((x, 0, 2), 2000);
            }
            cut.wet((0, 0, 1), 2000).wet((0, 0, 0), 2000)
        };
        let shut = top("o##").after(300);
        assert_eq!((shut.at((2, 0, 1)), shut.at((3, 0, 1))), (0, 0));
        assert_eq!(shut.at((0, 0, 1)), 2000);
        let open = top("o#o").after(300);
        assert!(open.at((2, 0, 1)) > 900 && open.at((3, 0, 1)) > 900);
    }

    #[test]
    fn in_a_chamber_shut_all_round_water_still_evens_out() {
        // Its air has only to come over to where the water was.
        let cut = Cut::new(&[&["####"], &["...."]])
            .wet((0, 0, 1), 2000)
            .after(300);
        for x in 0..4 {
            assert!((480..=520).contains(&cut.at((x, 0, 1))), "{:?}", cut.water);
        }
    }

    #[test]
    fn a_dead_end_fills_as_its_air_slides_along_the_roof_and_up_the_shaft() {
        // A passage with a shaft up at one end only: water standing in the
        // shaft pushes on to the other end, its air going out over it. The
        // same passage with no way up for its air, joined from below,
        // stays dry.
        let levels: &[&[&str]] = &[&["o##"], &["..."]];
        let filled = Cut::new(levels)
            .wet((0, 0, 0), 2000)
            .wet((0, 0, 1), 2000)
            .wet((1, 0, 1), 2000)
            .after(200);
        assert_eq!(filled.at((2, 0, 1)), 2000);
        let levels: &[&[&str]] = &[&["o###"], &["o#.o"], &["...."]];
        let mut cut = Cut::new(levels).wet((0, 0, 0), 2000).wet((0, 0, 1), 2000);
        for x in 0..4 {
            cut = cut.wet((x, 0, 2), 2000);
        }
        let shut = cut.after(200);
        assert_eq!((shut.at((2, 0, 1)), shut.at((3, 0, 1))), (0, 0));
    }

    #[test]
    fn water_from_above_changes_places_with_the_air_of_a_chamber() {
        // A chamber with nothing but a hole in its roof, the water over it
        // standing to the roof: it falls in, the air bubbling up past it.
        let cut = Cut::new(&[&["."], &["o"], &["."]])
            .wet((0, 0, 1), 2000)
            .after(20);
        assert_eq!(cut.at((0, 0, 2)), 2000);
    }
}
