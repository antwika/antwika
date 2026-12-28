//! The architect furnishes the colony (D-498): what made things serve as,
//! stood, laid and hung where they are of use.
//!
//! - **A table with seats round it** in a hall of its own by where the
//!   dwarves eat, a seat for every `seat_each` of them: they carry their
//!   food there and sit down to it.
//! - **A chest** in each room somebody lives in, to keep its own things.
//! - **What is looked at**: a hanging on the wall and a mat on the floor of
//!   each such room; and hangings and ornaments along the halls, where the
//!   dwarves pass most and see least.
//!
//! Each place is marked for one kind of thing: one lying about unused, the
//! most beautiful first, or else one a workshop there can make. It is made
//! and carried there as a workshop's part is (D-414), and stays.
//!
//! And **a cistern** (D-497) under a pool, on a level below with no water
//! where thirst strikes: the pool's bed is bored through, and its water
//! runs down.

use super::*;
use colony_core::fittings::{CHEST, HANGING, MAT, ORNAMENT, SEAT, TABLE};

/// How many of the tiles before a wall, those walked most, the architect
/// looks along for a bare one. Not tuning: how far it looks, not what it wants (D-390).
const LOOKED_ALONG: usize = 48;

/// A kind of thing to furnish with: how beautiful it is, the work to make
/// one, and how many lie about unused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ware {
    pub kind: u32,
    pub beauty: u32,
    pub work: u32,
    pub had: usize,
}

/// What the architect knows of the colony's furniture.
#[derive(Clone, Debug, Default)]
pub struct Furniture {
    /// What stands, lies and hangs where it was put, and is marked to: as
    /// what, and where.
    pub fitted: Vec<(u32, Spot)>,
    /// The places marked that wait for their thing: each what it is to
    /// serve as, and the kind.
    pub waiting: Vec<(u32, u32)>,
    /// The kinds to be had to furnish with, by what they serve as: those
    /// lying about first, the most beautiful first; then those that can be
    /// made, the least work for their beauty first.
    pub wares: BTreeMap<u32, Vec<Ware>>,
    /// The rooms somebody lives in.
    pub homes: Vec<Walls>,
    /// The pools of nature's and the cisterns with no drain in their beds.
    pub springs: Vec<Spot>,
    /// The blocks a cistern takes, more than there are if none is known.
    pub cistern_blocks: u32,
    /// How many dwarves share a seat at table, and how many a place of each
    /// use marked and waiting for its thing; how far apart decorations are in a hall.
    pub seat_each: u32,
    pub fit_each: u32,
    pub apart: u32,
    /// What a seat at table, and a chest of its own, lifts a dwarf's mood
    /// on the average.
    pub seat_mood: u32,
    pub chest_mood: u32,
    /// The work of setting a thing down.
    pub fit_work: u32,
}

impl Furniture {
    /// The kinds to be had to furnish with, by what they serve as, of
    /// `wares`, each what it serves as and itself.
    pub fn sorted(wares: impl Iterator<Item = (u32, Ware)>) -> BTreeMap<u32, Vec<Ware>> {
        let mut by: BTreeMap<u32, Vec<Ware>> = BTreeMap::new();
        for (fitting, ware) in wares {
            by.entry(fitting).or_default().push(ware);
        }
        for wares in by.values_mut() {
            wares.sort_by_key(|ware| {
                let dear = u64::from(ware.work)
                    .saturating_mul(1000)
                    .checked_div(u64::from(ware.beauty.max(1)));
                let made = (ware.had == 0).then_some(dear);
                (made, std::cmp::Reverse(ware.beauty), ware.kind)
            });
        }
        by
    }

    /// The kind to put as `fitting`, `many` alike: the first lying about
    /// with as many, or else one that can be made, of the few least dear
    /// by turns, `turn`, so that not every room has the same.
    fn ware(&self, fitting: u32, many: usize, turn: u64) -> Option<Ware> {
        const BY_TURNS: usize = 3;
        let wares = self.wares.get(&fitting)?;
        let had = wares.iter().find(|ware| ware.had >= many);
        had.copied().or_else(|| {
            // Not another of a kind still waited for: what is slow to
            // come is no quicker for two.
            let slow = |kind: u32| self.waiting.iter().any(|&(_, of)| of == kind);
            let made: Vec<&Ware> = wares
                .iter()
                .filter(|ware| ware.work > 0 && !slow(ware.kind))
                .collect();
            let few = u64::try_from(made.len().min(BY_TURNS)).unwrap_or(1);
            let turn = usize::try_from(turn.checked_rem(few)?).ok()?;
            made.get(turn).map(|&&ware| ware)
        })
    }

    /// The work of putting a thing of `kind` in its place, and of making it
    /// if none lies about.
    pub fn work(&self, kind: u32) -> u64 {
        let ware = self.wares.values().flatten().find(|ware| ware.kind == kind);
        let made = ware
            .filter(|ware| ware.had == 0)
            .map_or(0, |ware| ware.work);
        u64::from(self.fit_work).saturating_add(u64::from(made))
    }

    /// Whether anything put as one of `fittings` is within `apart` of `at`.
    fn near(&self, fittings: &[u32], (x, y, z): Spot, apart: u32) -> bool {
        self.fitted.iter().any(|&(fitting, (fx, fy, fz))| {
            fittings.contains(&fitting) && fz == z && fx.abs_diff(x).max(fy.abs_diff(y)) <= apart
        })
    }

    /// Whether anything put as `fitting` is in or on the wall of `room`.
    fn in_room(&self, fitting: u32, &(x0, y0, x1, y1, level): &Walls) -> bool {
        self.fitted.iter().any(|&(as_what, (x, y, z))| {
            as_what == fitting
                && z == level
                && (x0.saturating_sub(1)..=x1.saturating_add(1)).contains(&x)
                && (y0.saturating_sub(1)..=y1.saturating_add(1)).contains(&y)
        })
    }
}

/// A mark for `ware` at `at`.
fn put(ware: Ware, at: Spot) -> (u32, u32, Spot) {
    (FIT_MARK, ware.kind, at)
}

impl Survey {
    /// What looking at a thing of `beauty` is worth to whoever sees it
    /// `ticks` of the time the maps remember, all of it if none is said.
    fn beauty_worth(&self, beauty: u32, ticks: Option<u64>) -> u64 {
        let one = self.mood_worth(self.economy.finish_mood.saturating_mul(beauty), 1);
        ticks.map_or(one, |ticks| {
            one.saturating_mul(ticks)
                .checked_div(u64::from(self.economy.fade_every))
                .unwrap_or(0)
        })
    }

    /// Whether a thing hung at `at` hangs on a wall that is seen: rock or a
    /// wall, with floor before it to the south, whose face is drawn.
    fn wall_seen(&self, at: Spot) -> bool {
        let (x, y, z) = at;
        (self.rock.contains(&at) || self.walls.contains(&at))
            && self.inner(at)
            && self.knows(at)
            && !self.marked.contains(&at)
            && !self.doors.contains(&at)
            && self.floor((x, y.saturating_add(1), z))
    }

    /// Whether a thing may be set down at `at` in a room: bare floor, not
    /// before a door.
    fn room_free(&self, at: Spot) -> bool {
        self.floor(at)
            && !around(at).iter().any(|side| self.doorways.contains(side))
            && !self.beds.contains(&at)
            && !self.marked.contains(&at)
            && self.space.free(at)
            && !self.furniture.near(&[MAT], at, 0)
    }

    /// A table and seats round it (D-498), while there are fewer seats than
    /// one for every `seat_each` dwarves: in a hall dug for it, the square
    /// of rock nearest where they eat; on the surface, a free square there.
    pub fn dining(&self, _: Spot) -> Vec<Offer> {
        let its = &self.furniture;
        let seats = its.fitted.iter().filter(|&&(fitting, _)| fitting == SEAT);
        let seats = u32::try_from(seats.count()).unwrap_or(u32::MAX);
        let wanted = self
            .dwarves
            .checked_div(its.seat_each)
            .unwrap_or(0)
            .saturating_sub(seats);
        let set = |&(fitting, _): &(u32, u32)| fitting == TABLE || fitting == SEAT;
        // Two seats at the least, that nobody sits at a table alone.
        if wanted < 2 || its.waiting.iter().any(set) || self.settling {
            return Vec::new();
        }
        let turn = u64::from(seats);
        let few = usize::try_from(wanted).unwrap_or(usize::MAX).min(4);
        let Some((table, seat)) = its.ware(TABLE, 1, turn).zip(its.ware(SEAT, few, turn)) else {
            return Vec::new();
        };
        let home = self.table.2;
        let eaten = self.places.food.iter().copied().filter(|at| at.2 == home);
        let by = eaten.min_by_key(|&at| {
            let (x, y, _) = self.table;
            (x.abs_diff(at.0).max(y.abs_diff(at.1)), at)
        });
        let by = by.unwrap_or(self.table);
        let dug = (home > 0).then(|| self.square_room(by)).flatten();
        let open = || {
            self.nearest(by)
                .find(|&at| self.square_middle(at) && square(at, 1).all(|at| self.free(at)))
                .map(|middle| (middle, None))
        };
        let Some((middle, gates)) = dug.map(|(at, gates)| (at, Some(gates))).or_else(open) else {
            return Vec::new();
        };
        let digs = gates
            .into_iter()
            .flat_map(|gates| square(middle, 1).chain(gates))
            .map(|at| (DIG_MARK, 0, at));
        let marks: Marks = digs
            .chain(std::iter::once(put(table, middle)))
            .chain(around(middle).into_iter().take(few).map(|at| put(seat, at)))
            .collect();
        let served = u32::try_from(few)
            .unwrap_or(u32::MAX)
            .saturating_mul(its.seat_each);
        let worth = self.mood_worth(its.seat_mood, served);
        vec![Self::offer(marks, worth, false)]
    }

    /// What the architect draws in with whatever step it sets down
    /// (D-498), but on none of its marks, `beside`: the places furnished
    /// that are worth most to those who live by them or pass; of each use, one
    /// waiting for its thing for every `fit_each` dwarves and one more. As drawings
    /// of their own, each cheap for what it is worth, they would take the
    /// rooms' turns.
    pub fn furnished_with(&self, beside: &[(u32, u32, Spot)]) -> Vec<(u32, u32, Spot)> {
        let its = &self.furniture;
        let many = self.dwarves.checked_div(its.fit_each).unwrap_or(0);
        let many = usize::try_from(many)
            .unwrap_or(usize::MAX)
            .saturating_add(1);
        if self.settling {
            return Vec::new();
        }
        // How many places of each use may be marked yet.
        let mut room: BTreeMap<u32, usize> = BTreeMap::new();
        for &(fitting, _) in &its.waiting {
            let left = room.entry(fitting).or_insert(many);
            *left = left.saturating_sub(1);
        }
        let use_of = |kind: u32| {
            let mut uses = its.wares.iter();
            let found = uses.find(|(_, wares)| wares.iter().any(|ware| ware.kind == kind));
            found.map_or(u32::MAX, |(&fitting, _)| fitting)
        };
        let mut places = self.home_places();
        places.extend(self.hall_places());
        places.retain(|&(_, (_, _, at))| beside.iter().all(|&(_, _, mark)| mark != at));
        places.sort_by_key(|&(worth, (kind, _, at))| (std::cmp::Reverse(worth), kind, at));
        // Not more of a kind lying about than there are.
        let mut left: BTreeMap<u32, usize> = its
            .wares
            .values()
            .flatten()
            .filter(|ware| ware.had > 0)
            .map(|ware| (ware.kind, ware.had))
            .collect();
        let mut drawn: BTreeSet<Spot> = BTreeSet::new();
        places
            .into_iter()
            .filter(|&(worth, (_, kind, _))| worth > its.work(kind))
            .filter(|&(_, (_, _, at))| drawn.insert(at))
            .filter(|&(_, (_, kind, _))| {
                left.get_mut(&kind).is_none_or(|left| {
                    let any = *left > 0;
                    *left = left.saturating_sub(1);
                    any
                })
            })
            .filter(|&(_, (_, kind, _))| {
                let left = room.entry(use_of(kind)).or_insert(many);
                let any = *left > 0;
                *left = left.saturating_sub(1);
                any
            })
            .map(|(_, mark)| mark)
            .collect()
    }

    /// What each room somebody lives in lacks: a chest, a hanging on its
    /// wall and a mat, each what it is worth and its mark.
    fn home_places(&self) -> Vec<(u64, (u32, u32, Spot))> {
        let its = &self.furniture;
        let mut places = Vec::new();
        for (turn, home) in (0_u64..).zip(&its.homes) {
            let &(x0, y0, x1, y1, z) = home;
            let floor = || {
                (y0..=y1)
                    .flat_map(move |y| (x0..=x1).map(move |x| (x, y, z)))
                    .filter(|&at| self.room_free(at))
            };
            // Against a wall, a corner best.
            let walls = |&(x, y, _): &Spot| {
                let sides = [x == x0, x == x1, y == y0, y == y1];
                std::cmp::Reverse(sides.into_iter().filter(|&side| side).count())
            };
            let chest_at = floor().min_by_key(|at| (walls(at), at.1, at.0));
            let hung_at = (x0..=x1)
                .map(|x| (x, y0.saturating_sub(1), z))
                .filter(|&at| self.wall_seen(at))
                .min_by_key(|at| at.0.abs_diff(halfway(x0, x1)));
            // The mat not where the chest is to go.
            let mat_at = floor()
                .filter(|&at| its.in_room(CHEST, home) || Some(at) != chest_at)
                .min_by_key(|&(x, y, _)| {
                    x.abs_diff(halfway(x0, x1))
                        .saturating_add(y.abs_diff(halfway(y0, y1)))
                });
            for (fitting, at) in [(CHEST, chest_at), (HANGING, hung_at), (MAT, mat_at)] {
                let place = at
                    .filter(|_| !its.in_room(fitting, home))
                    .zip(its.ware(fitting, 1, turn));
                places.extend(place.map(|(at, ware)| {
                    let worth = if fitting == CHEST {
                        self.mood_worth(its.chest_mood, 1)
                    } else {
                        self.beauty_worth(ware.beauty, None)
                    };
                    (worth, put(ware, at))
                }));
            }
        }
        places
    }

    /// Where the halls are bare: along the tiles walked most, a wall to
    /// hang something on, or a wide hall's side to stand something at, with
    /// nothing else to look at `apart` about; each worth its beauty for the
    /// steps taken there.
    fn hall_places(&self) -> Vec<(u64, (u32, u32, Spot))> {
        let its = &self.furniture;
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .filter(|(at, tile)| tile.steps > 0 && !self.kept.contains(at))
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        // Of those before a wall that is seen: the busiest of all run down
        // the middle of the halls.
        let north = |(x, y, z): Spot| (x, y.saturating_sub(1), z);
        let mut busy: Vec<(Spot, u32)> = steps
            .iter()
            .map(|(&at, &steps)| (at, steps))
            .filter(|&(at, _)| self.wall_seen(north(at)))
            .collect();
        busy.sort_by_key(|&(at, steps)| (std::cmp::Reverse(steps), at));
        let reach = i32::try_from(its.apart).unwrap_or(0);
        let looked_at = [HANGING, ORNAMENT];
        let mut places: Vec<(u64, (u32, u32, Spot))> = Vec::new();
        for (at, _) in busy.into_iter().take(LOOKED_ALONG) {
            let (x, y, z) = at;
            let wall = north(at);
            let near = |&(_, (_, _, (px, py, pz))): &(u64, (u32, u32, Spot))| {
                pz == z && px.abs_diff(x).max(py.abs_diff(y)) <= its.apart
            };
            let bare = !its.near(&looked_at, at, its.apart) && !places.iter().any(near);
            if !bare {
                continue;
            }
            // By turns, hung on the wall or stood before it, if there is a
            // row of the hall left to pass by.
            let wide = self.floor((x, y.saturating_add(1), z));
            let turn = u64::try_from(its.fitted.len().saturating_add(places.len())).unwrap_or(0);
            let stands = (wide && self.free(at) && turn.is_multiple_of(2))
                .then(|| its.ware(ORNAMENT, 1, turn))
                .flatten()
                .map(|ware| (ware, at));
            let hangs = || its.ware(HANGING, 1, turn).map(|ware| (ware, wall));
            let Some((ware, place)) = stands.or_else(hangs) else {
                continue;
            };
            let passed = square(at, reach)
                .filter_map(|tile| steps.get(&tile))
                .fold(0_u64, |sum, &steps| sum.saturating_add(u64::from(steps)));
            places.push((
                self.beauty_worth(ware.beauty, Some(passed)),
                put(ware, place),
            ));
        }
        places
    }

    /// A cistern (D-497) on a level the colony reaches with no water on it,
    /// where thirst strikes: under a pool of the level above, in rock or on
    /// free floor, a way dug to it, and a drain bored through the pool's
    /// bed; worth the walk to water it spares the thirsty, as a supply is
    /// (D-235).
    pub fn cistern(&self, _: Spot) -> Vec<Offer> {
        let its = &self.furniture;
        let mut best: Option<(u64, Marks)> = None;
        for &(x, y, z) in &its.springs {
            let below = (x, y, z.saturating_add(1));
            if self.watered.contains(&below.2)
                || !self.levels_reached().contains(&below.2)
                || !(self.unmarked_rock(below) || self.free(below) && self.keeps_joined(below))
            {
                continue;
            }
            let spared = self
                .footfall
                .iter()
                .filter(|&&(at, tile)| at.2 == below.2 && tile.thirst > 0)
                .map(|&((tx, ty, _), tile)| {
                    let walk = u64::from(tile.thirst_walk);
                    let then = u64::from(tx.abs_diff(x).max(ty.abs_diff(y)))
                        .saturating_mul(u64::from(tile.thirst))
                        .checked_div(u64::from(maps::NEED))
                        .unwrap_or(0);
                    walk.saturating_sub(then)
                })
                .fold(0, u64::saturating_add);
            let worth = spared.saturating_mul(u64::from(self.weights.trips));
            if worth == 0 || best.as_ref().is_some_and(|&(had, _)| had >= worth) {
                continue;
            }
            let way = if self.unmarked_rock(below) {
                let reached = self.reached_kept(below.2);
                let Some(way) = self.straight_way(&reached, &BTreeSet::from([below])) else {
                    continue;
                };
                // One wide will do, and none of it beyond the cistern, where
                // whoever dug it would be shut in.
                let mut walked: BTreeSet<Spot> = BTreeSet::new();
                loop {
                    let next: Vec<Spot> = way
                        .iter()
                        .copied()
                        .filter(|at| !walked.contains(at))
                        .filter(|&at| {
                            let from =
                                |side: &Spot| reached.contains(side) || walked.contains(side);
                            around(at).iter().any(from)
                        })
                        .collect();
                    if next.is_empty() {
                        break;
                    }
                    walked.extend(next);
                }
                walked.into_iter().chain([below]).collect()
            } else {
                Vec::new()
            };
            let marks: Marks = way
                .into_iter()
                .map(|at| (DIG_MARK, 0, at))
                .chain([(CISTERN_MARK, 0, below), (DRAIN_MARK, 0, (x, y, z))])
                .collect();
            best = Some((worth, marks));
        }
        best.map(|(worth, marks)| Self::offer(marks, worth, false))
            .into_iter()
            .collect()
    }

    /// The levels with floor the colony reaches.
    fn levels_reached(&self) -> BTreeSet<i32> {
        self.stairs
            .iter()
            .map(|&(_, _, z)| z.saturating_add(1))
            .chain([self.table.2])
            .filter(|&z| self.floor_on(z))
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::super::tests::{framed_ground, hall, marks};
    use super::*;

    const CHAIR: u32 = 1;
    const BOARD: u32 = 2;
    const BOX: u32 = 3;
    const PICTURE: u32 = 4;
    const RUG: u32 = 5;
    const STATUE: u32 = 6;

    /// A kind that can be made, of `beauty`, or `had` of it lying about.
    fn ware(kind: u32, beauty: u32, had: usize) -> Ware {
        Ware {
            kind,
            beauty,
            work: 60,
            had,
        }
    }

    /// A colony of ten that can make one kind of each piece of furniture.
    fn furniture() -> Furniture {
        let wares = [
            (TABLE, ware(BOARD, 1, 0)),
            (SEAT, ware(CHAIR, 1, 0)),
            (CHEST, ware(BOX, 1, 0)),
            (HANGING, ware(PICTURE, 3, 0)),
            (MAT, ware(RUG, 2, 0)),
            (ORNAMENT, ware(STATUE, 4, 0)),
        ];
        Furniture {
            wares: Furniture::sorted(wares.into_iter()),
            seat_each: 5,
            fit_each: 1,
            apart: 4,
            seat_mood: 100,
            chest_mood: 150,
            fit_work: 40,
            ..Furniture::default()
        }
    }

    fn of_kind(marks: &[(u32, u32, Spot)], kind: u32) -> Vec<Spot> {
        let such = marks
            .iter()
            .filter(|mark| mark.1 == kind && mark.0 == FIT_MARK);
        such.map(|mark| mark.2).collect()
    }

    #[test]
    fn what_lies_about_is_put_to_use_before_anything_is_made() {
        let wares = [
            (SEAT, ware(9, 1, 0)),
            (SEAT, ware(8, 1, 2)),
            (SEAT, ware(7, 4, 1)),
        ];
        let its = Furniture {
            wares: Furniture::sorted(wares.into_iter()),
            fit_work: 40,
            ..Furniture::default()
        };
        // The most beautiful of those lying about; where two alike are
        // wanted, those there are two of; of four, those to be made, the
        // least work for their beauty first, by turns.
        let kind = |many, turn| its.ware(SEAT, many, turn).map(|ware| ware.kind);
        assert_eq!((kind(1, 0), kind(2, 0)), (Some(7), Some(8)));
        assert_eq!((kind(4, 0), kind(4, 2)), (Some(7), Some(9)));
        assert_eq!(its.ware(TABLE, 1, 0), None);
        assert_eq!((its.work(7), its.work(9)), (40, 100), "made or not");
    }

    #[test]
    fn a_table_with_seats_round_it_stands_where_the_dwarves_eat() {
        // On the surface, on free floor: the square three by three nearest
        // the food, its table in the middle, two seats beside it for ten.
        let mut plan = hall();
        plan.dwarves = 10;
        plan.furniture = furniture();
        plan.places.food = vec![(9, 5, 0)];
        let offer = plan.dining((0, 0, 0)).pop().unwrap();
        let drawn = marks(&offer.step);
        let table = of_kind(&drawn, BOARD)[0];
        let seats = of_kind(&drawn, CHAIR);
        assert_eq!((table, seats.len()), ((9, 5, 0), 2), "{drawn:?}");
        assert!(seats.iter().all(|seat| around(table).contains(seat)));
        assert!(offer.worth > plan.price(&drawn).work && !offer.must);
        // Seats enough, or places waiting for their things, or nothing to
        // sit on: none.
        plan.furniture.fitted = vec![(SEAT, (3, 5, 0)), (SEAT, (4, 5, 0))];
        assert_eq!(plan.dining((0, 0, 0)), vec![]);
        plan.furniture.fitted.clear();
        plan.furniture.waiting = vec![(TABLE, 9)];
        assert_eq!(plan.dining((0, 0, 0)), vec![]);
        plan.furniture.waiting.clear();
        plan.furniture.wares.remove(&SEAT);
        assert_eq!(plan.dining((0, 0, 0)), vec![]);
    }

    #[test]
    fn below_a_dining_hall_is_dug_in_a_square_of_rock() {
        let mut plan = framed_ground();
        plan.table = (5, 9, 1);
        for at in (1..14).flat_map(|y| (1..14).map(move |x| (x, y, 1))) {
            if !(8..11).contains(&at.1) {
                plan.rock.extend([at]);
            }
        }
        plan.known = None;
        plan.dwarves = 40;
        plan.furniture = furniture();
        plan.forget();
        let drawn = marks(&plan.dining((0, 0, 0)).pop().unwrap().step);
        let middle = of_kind(&drawn, BOARD)[0];
        assert_eq!(of_kind(&drawn, CHAIR).len(), 4);
        let dug = |at: Spot| drawn.contains(&(DIG_MARK, 0, at));
        assert!(square(middle, 1).all(dug), "{drawn:?}");
        // With no square of rock nor of floor free, nowhere.
        plan.rock = TileSet::new();
        plan.air = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 1)))
            .collect();
        plan.forget();
        assert_eq!(plan.dining((0, 0, 0)), vec![]);
    }

    /// [`hall`] with a room of three by two in the rock over it, its door at
    /// (6, 3), a bed in it, and somebody living there.
    fn lived_in() -> Survey {
        let mut plan = hall();
        let room = (5, 1, 7, 2, 0);
        for at in (1..=2).flat_map(|y| (5..=7).map(move |x| (x, y, 0))) {
            plan.rock.remove(&at);
        }
        plan.rock.remove(&(6, 3, 0));
        plan.doors.insert((6, 3, 0));
        plan.doorways.insert((6, 3, 0));
        plan.beds = vec![(5, 1, 0)];
        plan.rooms = vec![room];
        plan.kept = (0..=3)
            .flat_map(|y| (4..=8).map(move |x| (x, y, 0)))
            .collect();
        plan.furniture = furniture();
        plan.furniture.homes = vec![room];
        plan
    }

    #[test]
    fn a_room_lived_in_gets_a_chest_a_hanging_and_a_mat() {
        // Its walls along the map's edge: hung only where a wall is inside
        // it, so the room is let down a row.
        let mut plan = lived_in();
        plan.furniture.wares.remove(&ORNAMENT);
        let drawn = plan.furnished_with(&[]);
        let chest = of_kind(&drawn, BOX);
        assert_eq!(chest, vec![(7, 1, 0)], "the corner by no door: {drawn:?}");
        assert_eq!(of_kind(&drawn, RUG).len(), 1);
        assert!(!of_kind(&drawn, RUG).contains(&chest[0]));
        assert_eq!(of_kind(&drawn, PICTURE), vec![], "the map's edge");
        // One there already is not put again, and nothing on the marks the
        // step it comes with sets down.
        plan.furniture.fitted = vec![(CHEST, (7, 1, 0)), (MAT, (6, 1, 0))];
        assert_eq!(plan.furnished_with(&[]), vec![]);
        plan.furniture.fitted.pop();
        let rug = of_kind(&plan.furnished_with(&[]), RUG)[0];
        let beside = plan.furnished_with(&[(FLOOR_MARK, 0, rug)]);
        assert_eq!(of_kind(&beside, RUG), vec![]);
        // One off the hall's south side has a wall to hang something on.
        for at in (8..=9).flat_map(|y| (5..=7).map(move |x| (x, y, 0))) {
            plan.rock.remove(&at);
        }
        plan.furniture.homes.push((5, 8, 7, 9, 0));
        let drawn = plan.furnished_with(&[]);
        assert_eq!(of_kind(&drawn, PICTURE), vec![(6, 7, 0)], "its middle");
        // Nobody living there, nothing.
        plan.furniture.homes.clear();
        assert_eq!(plan.furnished_with(&[]), vec![]);
    }

    #[test]
    fn a_hall_is_hung_and_stood_with_things_apart_where_it_is_walked_most() {
        let mut plan = hall();
        plan.furniture = furniture();
        plan.dwarves = 1;
        plan.economy.fade_every = 5400;
        let steps = |x: i32, steps: u32| {
            let tread = Footfall {
                steps,
                ..Footfall::default()
            };
            ((x, 4, 0), tread)
        };
        // Walked most at its north side, by (5, 4) and (11, 4), and a
        // little by (7, 4), near the first.
        plan.footfall = vec![steps(5, 4000), steps(7, 3000), steps(11, 3500)];
        let drawn = plan.furnished_with(&[]);
        let places: Vec<Spot> = drawn.iter().map(|mark| mark.2).collect();
        assert_eq!(places.len(), 2, "{drawn:?}");
        let hung = of_kind(&drawn, PICTURE);
        let stood = of_kind(&drawn, STATUE);
        assert_eq!((stood, hung), (vec![(5, 4, 0)], vec![(11, 3, 0)]));
        // Only as many as may wait at once, and of what lies about no more
        // than there are.
        plan.furniture.waiting = vec![(ORNAMENT, 9), (ORNAMENT, 9)];
        assert_eq!(plan.furnished_with(&[]).len(), 1);
        plan.furniture.waiting.extend([(HANGING, 8), (HANGING, 8)]);
        assert_eq!(plan.furnished_with(&[]), vec![]);
        // Nor another of a kind still waited for.
        plan.furniture.waiting = vec![(HANGING, PICTURE), (ORNAMENT, STATUE)];
        assert_eq!(plan.furnished_with(&[]), vec![]);
        plan.furniture.waiting.clear();
        plan.furniture.wares.remove(&ORNAMENT);
        plan.furniture
            .wares
            .insert(HANGING, vec![ware(PICTURE, 3, 1)]);
        assert_eq!(plan.furnished_with(&[]).len(), 1);
        // Hardly walked, it is not worth the work.
        plan.footfall = vec![steps(5, 1)];
        assert_eq!(plan.furnished_with(&[]), vec![]);
    }

    #[test]
    fn a_cistern_is_cut_under_a_pool_where_thirst_strikes_with_no_water() {
        // Below the stair at (3, 5), a passage from its foot to (7, 5), a
        // pool above at (9, 5), and thirst at the passage's end.
        let mut plan = hall();
        plan.stairs = BTreeSet::from([(3, 5, 0)]);
        let passage = |&(x, y): &(i32, i32)| (3..=7).contains(&x) && y == 5;
        let below = (0..15).flat_map(|y| (0..15).map(move |x| (x, y)));
        plan.rock
            .extend(below.filter(|at| !passage(at)).map(|(x, y)| (x, y, 1)));
        plan.solid.insert((9, 5, 0));
        plan.furniture = furniture();
        plan.furniture.springs = vec![(9, 5, 0)];
        plan.furniture.cistern_blocks = 1;
        assert_eq!(plan.cistern((0, 0, 0)), vec![], "nobody thirsts there");
        let thirst = Footfall {
            thirst: 5 * maps::NEED,
            thirst_walk: 5 * 30,
            ..Footfall::default()
        };
        plan.footfall = vec![((7, 5, 1), thirst)];
        let offer = plan.cistern((0, 0, 0)).pop().unwrap();
        let drawn = marks(&offer.step);
        assert!(drawn.contains(&(CISTERN_MARK, 0, (9, 5, 1))), "{drawn:?}");
        assert!(drawn.contains(&(DRAIN_MARK, 0, (9, 5, 0))));
        assert!(drawn.contains(&(DIG_MARK, 0, (8, 5, 1))), "a way to it");
        assert_eq!(
            offer.worth,
            5 * (30 - 2) * u64::from(plan.weights.trips),
            "the walk spared"
        );
        assert_eq!(plan.price(&drawn).blocks, 1);
        // On the passage's end, floor already, with nothing to dig.
        plan.furniture.springs = vec![(7, 5, 0)];
        let drawn = marks(&plan.cistern((0, 0, 0)).pop().unwrap().step);
        assert_eq!(
            drawn,
            [(CISTERN_MARK, 0, (7, 5, 1)), (DRAIN_MARK, 0, (7, 5, 0))]
        );
        // With no straight way to it, none.
        plan.furniture.springs = vec![(9, 5, 0)];
        plan.kept.insert((8, 5, 1));
        plan.forget();
        assert_eq!(plan.cistern((0, 0, 0)), vec![]);
        plan.kept.clear();
        // With water there already, none.
        plan.watered.insert(1);
        assert_eq!(plan.cistern((0, 0, 0)), vec![]);
    }
}
