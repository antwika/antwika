//! The water the colony leads (D-503): a well stands over a shaft sunk into
//! the rock below it, its sump, which fills only with what the dwarves lead
//! there; so the architect plans the well and the pipes to it as one, from a
//! spring of its level, tapped by a valve that shuts itself before the
//! spring runs dry and once the sumps are full, or, with the springs of its
//! level spent, from a pump over a spring of the level below.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::*;
use super::{Marks, Offer};

/// What the colony has to lead water with, and what it asks of it.
#[derive(Clone, Debug, Default)]
pub struct Waterworks {
    /// The springs and cisterns: where each is, and the water in it and
    /// the most it holds.
    pub springs: Vec<(Spot, u32, u32)>,
    /// Where pipes and valves are, built or marked, and the valves of them.
    pub pipes: BTreeSet<Spot>,
    pub valves: BTreeSet<Spot>,
    /// Where pumps are.
    pub pumps: BTreeSet<Spot>,
    /// Whether the wells hold less than half of what they could.
    pub low: bool,
    /// How many pipes a well may take, at most.
    pub pipe_most: u32,
    /// The blocks a valve and a pump take.
    pub valve_blocks: u32,
    pub pump_blocks: u32,
}

impl Waterworks {
    /// The springs of level `z` over half full, that can be drawn on.
    fn fresh(&self, z: i32) -> impl Iterator<Item = Spot> + '_ {
        self.springs
            .iter()
            .filter(move |&&(at, held, most)| at.2 == z && held.saturating_mul(2) > most)
            .map(|&(at, ..)| at)
    }

    /// The pipes and valves that join those at `from`, with them.
    fn joined(&self, from: BTreeSet<Spot>) -> BTreeSet<Spot> {
        let mut seen = from;
        let mut look: Vec<Spot> = seen.iter().copied().collect();
        while let Some(at) = look.pop() {
            for next in around(at) {
                if self.pipes.contains(&next) && seen.insert(next) {
                    look.push(next);
                }
            }
        }
        seen
    }

    /// The pipes of level `z` that water comes to: from a valve by a spring
    /// not spent, or a pump over one.
    fn fed(&self, z: i32) -> BTreeSet<Spot> {
        let fresh: BTreeSet<Spot> = self.fresh(z).collect();
        let below: BTreeSet<Spot> = self.fresh(z.saturating_add(1)).collect();
        let tapped = self
            .valves
            .iter()
            .copied()
            .filter(|&at| around(at).iter().any(|side| fresh.contains(side)));
        let pumped = self
            .pumps
            .iter()
            .filter(|&&(x, y, z)| below.contains(&(x, y, z.saturating_add(1))))
            .flat_map(|&at| around(at))
            .filter(|at| self.pipes.contains(at));
        self.joined(tapped.chain(pumped).collect())
    }
}

impl Survey {
    /// A well while they run low or are few (D-153, D-466), worth clean
    /// water's mood to every dwarf (D-322), and what leads water to it
    /// (D-503); or, a well there is that no water comes to, what leads it
    /// there.
    pub fn well(&self, _: Spot) -> Vec<Offer> {
        if !self.parched {
            return Vec::new();
        }
        let its = &self.water;
        let z = self.table.2;
        let fed = its.fed(z);
        let dry: Vec<Spot> = self
            .wells
            .iter()
            .copied()
            .filter(|well| well.2 == z && !around(*well).iter().any(|side| fed.contains(side)))
            .collect();
        if dry.is_empty() && its.low && self.wells.iter().any(|well| well.2 == z) {
            // Water is on its way.
            return Vec::new();
        }
        let laid = self.tapped(z, &fed, &dry).or_else(|| self.pumped(z, &dry));
        let worth = self.mood_worth(self.economy.clean_mood, self.dwarves);
        // Its first where it lives, and one gone dry, before all that is
        // only worth its work: with its pipes a well is a good deal of it,
        // and rooms were worth more for the work at every turn.
        let must = !self.settling && (!dry.is_empty() || self.wells.iter().all(|well| well.2 != z));
        laid.map(|marks| Self::offer(marks, worth, must))
            .into_iter()
            .collect()
    }

    /// Water led from the pipes it comes to already, `fed`, or from beside
    /// a spring of level `z` not spent, through a valve.
    fn tapped(&self, z: i32, fed: &BTreeSet<Spot>, dry: &[Spot]) -> Option<Marks> {
        let none = BTreeSet::new();
        let taps: BTreeSet<Spot> = self
            .water
            .fresh(z)
            .flat_map(around)
            .filter(|&at| self.pipeable(at, &none))
            .collect();
        let starts = fed.union(&taps).copied().collect();
        let (first, mut marks) = self.led(z, &starts, &none, dry)?;
        if taps.contains(&first) && !self.water.valves.contains(&first) {
            marks.retain(|mark| mark.2 != first);
            marks.push((VALVE_MARK, 0, first));
        }
        Some(marks)
    }

    /// Water led from a pump over a spring of the level below `z`, on its
    /// floor or in its rock, a way dug to it: the nearest to the table that
    /// can be.
    fn pumped(&self, z: i32, dry: &[Spot]) -> Option<Marks> {
        let far = |at: Spot| {
            let (x, y, _) = self.table;
            at.0.abs_diff(x).max(at.1.abs_diff(y))
        };
        let mut places: Vec<Spot> = self
            .water
            .fresh(z.saturating_add(1))
            .map(|(x, y, _)| (x, y, z))
            .filter(|at| !self.water.pumps.contains(at))
            .collect();
        places.sort_by_key(|&at| (far(at), at));
        places.into_iter().find_map(|at| {
            let way = self.way_to(at)?;
            let starts = around(at)
                .into_iter()
                .filter(|&side| self.pipeable(side, &way))
                .collect();
            let (_, piped) = self.led(z, &starts, &way, dry)?;
            let dug = way.iter().chain([&at]);
            let dug = dug.filter(|at| self.rock.contains(at));
            Some(
                dug.map(|&at| (DIG_MARK, 0, at))
                    .chain([(PUMP_MARK, 0, at)])
                    .chain(piped)
                    .collect(),
            )
        })
    }

    /// Whether a pipe can lie at `at`: in floor known, or that `way` digs,
    /// nothing else marked there, no stair.
    fn pipeable(&self, at: Spot, way: &BTreeSet<Spot>) -> bool {
        self.water.pipes.contains(&at)
            || ((self.floor(at) || way.contains(&at))
                && !self.marked.contains(&at)
                && !self.stairs.contains(&at))
    }

    /// The fewest pipes that lead from one of `starts` to the side of one of
    /// the wells `dry`, or, with none, to a well to build: on free floor
    /// nearest the table that cuts no way off, over rock to sink its shaft
    /// in. With where they start; the pipes there are cost none.
    fn led(
        &self,
        z: i32,
        starts: &BTreeSet<Spot>,
        way: &BTreeSet<Spot>,
        dry: &[Spot],
    ) -> Option<(Spot, Marks)> {
        let laid = |at: Spot| self.water.pipes.contains(&at);
        let cost = |at: Spot| u32::from(!laid(at));
        // Each tile come to, by how many pipes, and from where.
        let mut came: BTreeMap<Spot, (u32, Spot)> = BTreeMap::new();
        let mut look: VecDeque<(u32, Spot, Spot)> = VecDeque::new();
        for &start in starts {
            if laid(start) {
                look.push_front((0, start, start));
            } else {
                look.push_back((1, start, start));
            }
        }
        while let Some((pipes, at, from)) = look.pop_front() {
            if pipes > self.water.pipe_most || came.contains_key(&at) {
                continue;
            }
            came.insert(at, (pipes, from));
            for next in around(at) {
                if came.contains_key(&next) || !self.pipeable(next, way) {
                    continue;
                }
                let then = pipes.saturating_add(cost(next));
                if laid(next) {
                    look.push_front((then, next, at));
                } else {
                    look.push_back((then, next, at));
                }
            }
        }
        let side_of = |well: Spot| {
            around(well)
                .into_iter()
                .filter_map(|side| came.get(&side).map(|&(pipes, _)| (pipes, side)))
                .min()
        };
        let (mut at, built) = if dry.is_empty() {
            let site = self.nearest((self.table.0, self.table.1, z)).find(|&at| {
                self.free(at)
                    && !way.contains(&at)
                    && side_of(at).is_some()
                    && self.well_apart(at)
                    && self.shaft(at)
                    && self.keeps_joined(at)
            })?;
            (side_of(site)?.1, Some((WELL_MARK, 0, site)))
        } else {
            let sides = dry.iter().filter_map(|&well| side_of(well));
            (sides.min()?.1, None)
        };
        let mut marks: Marks = Vec::new();
        loop {
            if !laid(at) {
                marks.push((PIPE_MARK, 0, at));
            }
            let (_, from) = came.get(&at).copied()?;
            if from == at {
                break;
            }
            at = from;
        }
        marks.extend(built);
        Some((at, marks))
    }

    /// Whether a shaft can be sunk under `at`: rock below, and all round
    /// it, that nothing is marked in, for its water to stand in.
    fn shaft(&self, at: Spot) -> bool {
        let below = (at.0, at.1, at.2.saturating_add(1));
        self.unmarked_rock(below) && around(below).iter().all(|side| self.rock.contains(side))
    }

    /// The rock to dig, one tile wide, to come from floor the colony
    /// reaches to beside `to`: none where it is free floor already.
    /// Nothing where there is no straight way, or `to` can't be built on.
    pub fn way_to(&self, to: Spot) -> Option<BTreeSet<Spot>> {
        if !self.unmarked_rock(to) {
            return (self.free(to) && self.keeps_joined(to)).then(BTreeSet::new);
        }
        let reached = self.reached_kept(to.2);
        let way = self.straight_way(&reached, &BTreeSet::from([to]))?;
        // One wide will do, and none of it beyond, where whoever dug it
        // would be shut in.
        let mut walked: BTreeSet<Spot> = BTreeSet::new();
        loop {
            let from = |side: &Spot| reached.contains(side) || walked.contains(side);
            let next: Vec<Spot> = way
                .iter()
                .copied()
                .filter(|at| !walked.contains(at) && around(*at).iter().any(from))
                .collect();
            if next.is_empty() {
                return Some(walked);
            }
            walked.extend(next);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::{hall, marks};
    use super::*;

    /// The hall, dry, on rock, a spring at its east end, the table at its
    /// west.
    fn dry_hall() -> Survey {
        let mut plan = hall();
        dry(&mut plan, (12, 5, 0));
        plan
    }

    /// Makes `plan` short of water, on rock, with a spring at `spring`.
    pub fn dry(plan: &mut Survey, spring: Spot) {
        let (width, height) = (plan.width, plan.height);
        let below = (0..height).flat_map(|y| (0..width).map(move |x| (x, y, 1)));
        plan.rock.extend(below);
        plan.solid.insert(spring);
        plan.parched = true;
        plan.water = Waterworks {
            springs: vec![(spring, 2000, 2000)],
            low: true,
            pipe_most: 20,
            valve_blocks: 1,
            pump_blocks: 2,
            ..Waterworks::default()
        };
    }

    fn of(drawn: &[(u32, u32, Spot)], kind: u32) -> Vec<Spot> {
        let mine = drawn.iter().filter(|mark| mark.0 == kind);
        mine.map(|mark| mark.2).collect()
    }

    fn drawn(plan: &Survey) -> Marks {
        let offer = plan.well((0, 0, 0)).pop();
        offer.map(|offer| marks(&offer.step)).unwrap_or_default()
    }

    #[test]
    fn a_well_is_planned_with_the_pipes_from_a_springs_valve_to_it() {
        let mut plan = dry_hall();
        let laid = drawn(&plan);
        let (well, valve) = (of(&laid, WELL_MARK), of(&laid, VALVE_MARK));
        assert_eq!((well.len(), valve.len()), (1, 1), "{laid:?}");
        assert!(around(valve[0]).contains(&(12, 5, 0)), "{laid:?}");
        // They join: from the valve, pipe by pipe, to beside the well.
        let pipes: BTreeSet<Spot> = of(&laid, PIPE_MARK)
            .into_iter()
            .chain(valve.clone())
            .collect();
        let works = Waterworks {
            pipes,
            valves: valve.iter().copied().collect(),
            ..plan.water.clone()
        };
        let fed = works.fed(0);
        assert!(around(well[0]).iter().any(|side| fed.contains(side)));
        assert_eq!(fed.len(), works.pipes.len());
        // The well there and fed, but low, its water is on its way; a pipe
        // short, that one is laid.
        plan.wells = well;
        plan.water = works;
        assert_eq!(drawn(&plan), []);
        let lost = of(&laid, PIPE_MARK)[0];
        plan.water.pipes.remove(&lost);
        assert_eq!(drawn(&plan), [(PIPE_MARK, 0, lost)]);
        // Too far for as many pipes as it may take, none; nor over floor
        // the shaft would come out in.
        let mut plan = dry_hall();
        plan.water.pipe_most = 1;
        let near = of(&drawn(&plan), WELL_MARK);
        assert!(near.iter().all(|at| at.0 >= 9), "{near:?}");
        plan.rock = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| !((1..=13).contains(&x) && (4..=6).contains(&y)))
            .collect();
        assert_eq!(drawn(&plan), []);
    }

    #[test]
    fn with_its_springs_spent_a_pump_draws_on_the_level_below() {
        let mut plan = dry_hall();
        // Its own nearly dry, a full one below the hall's middle.
        plan.water.springs = vec![((12, 5, 0), 500, 2000), ((8, 5, 1), 2000, 2000)];
        plan.rock.remove(&(8, 5, 1));
        let laid = drawn(&plan);
        assert_eq!(of(&laid, PUMP_MARK), [(8, 5, 0)], "{laid:?}");
        assert_eq!(of(&laid, WELL_MARK).len(), 1);
        assert_eq!(of(&laid, VALVE_MARK), []);
        // Under rock beside the hall, a way is dug to where it stands.
        plan.water.springs = vec![((8, 9, 1), 2000, 2000)];
        let laid = drawn(&plan);
        assert_eq!(of(&laid, PUMP_MARK), [(8, 9, 0)], "{laid:?}");
        let dug = of(&laid, DIG_MARK);
        let way = [(8, 7, 0), (8, 8, 0), (8, 9, 0)];
        assert!(way.iter().all(|at| dug.contains(at)), "{dug:?}");
        // Of two, the one nearer the table, unless a pump is over it.
        plan.water.springs.push(((5, 5, 1), 2000, 2000));
        assert_eq!(of(&drawn(&plan), PUMP_MARK), [(5, 5, 0)]);
        plan.water.pumps.insert((5, 5, 0));
        assert_eq!(of(&drawn(&plan), PUMP_MARK), [(8, 9, 0)]);
        // No spring anywhere, no well.
        plan.water.springs.clear();
        assert_eq!(drawn(&plan), []);
    }
}
