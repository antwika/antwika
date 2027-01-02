//! Where the dead are laid to rest (D-695): a graveyard of its own, where they lie
//! in rows, apart from where the colony lives, works and goes by. Above, on soil,
//! if there is such a place; else on a quiet floor below.

use super::super::*;
use super::Offer;

/// How far the middle of a graveyard keeps from beds, workshops, stairs, wells,
/// coffers and stockpiles, in tiles; and how far if there is no place so quiet.
/// Not tuning: out of earshot, and a bay and a tile past it.
const QUIET: [u32; 2] = [10, 6];
/// How far about each grave nothing else is laid out, in tiles: room for more.
/// Not tuning: a row more and the way round it.
const ROOM: i32 = 3;
/// How many graves there must be room for where a graveyard is begun.
/// Not tuning: of the fifteen of three rows of five, more than half.
const ROOMY: usize = 8;

/// What the mark of a grave that is none of the graveyard's is for, and how far it
/// keeps from the beds, if it can, in tiles. Not tuning: a number that names it, and a
/// bay and a tile past it.
pub const CORNER: u32 = 1;
const APART: u32 = 4;

/// The ground about the graves of `yard`, where nothing but graves is laid out.
pub fn hallowed(yard: &BTreeSet<Spot>) -> BTreeSet<Spot> {
    yard.iter().flat_map(|&at| square(at, ROOM)).collect()
}

impl Survey {
    /// A grave for each of the dead that has none (D-524), a must-have: in the next
    /// places of the graveyard, every other tile of every other row; the first
    /// where it is begun. Shut in with no place for one, as in a cave not dug out yet,
    /// the first of them is laid in a corner, [`CORNER`], of its own.
    pub fn grave(&self, _: Spot) -> Vec<Offer> {
        let Some(&dead) = self.dead.first() else {
            return Vec::new();
        };
        let places = match self.yard.first() {
            Some(&first) => self.next_graves(first),
            None => self.graveyard(dead),
        };
        let places: Vec<(u32, u32, Spot)> = places
            .into_iter()
            .take(self.dead.len())
            .map(|at| (GRAVE_MARK, 0, at))
            .collect();
        let corner = || {
            let fits = |at: &Spot| self.grave_fits(*at);
            let lived = |at: &Spot| {
                let near = self.beds.iter().filter(|bed| bed.2 == at.2);
                let mut near = near.map(|bed| bed.0.abs_diff(at.0).max(bed.1.abs_diff(at.1)));
                near.any(|far| far < APART)
            };
            let at = self.nearest(dead).filter(fits).find(|at| !lived(at));
            at.or_else(|| self.nearest(dead).find(fits))
                .map(|at| (GRAVE_MARK, CORNER, at))
        };
        let places = if places.is_empty() {
            corner().into_iter().collect()
        } else {
            places
        };
        let offer = (!places.is_empty()).then(|| Self::offer(places, 0, true));
        offer.into_iter().collect()
    }

    /// Whether a grave fits at `at`: floor with nothing on it nor laid out there,
    /// that the colony reaches, off the avenues, and that cuts no way off.
    fn grave_fits(&self, at: Spot) -> bool {
        self.bare(at)
            && !self.avenue(at)
            && !self.strewn.contains(&at)
            && self.reached_kept(at.2).contains(&at)
            && self.keeps_joined(at)
    }

    /// The places for more graves beside those there are, the nearest to the
    /// `first` of them first, row by row.
    fn next_graves(&self, first: Spot) -> Vec<Spot> {
        let beside = self.yard.iter().flat_map(|&(x, y, z)| {
            [(-2, 0), (2, 0), (0, -2), (0, 2)]
                .map(|(dx, dy): (i32, i32)| (x.saturating_add(dx), y.saturating_add(dy), z))
        });
        let fits = beside.filter(|at| !self.yard.contains(at) && self.grave_fits(*at));
        let mut fits: Vec<Spot> = fits.collect::<BTreeSet<Spot>>().into_iter().collect();
        let far = |at: &Spot| {
            let (across, down) = (at.0.abs_diff(first.0), at.1.abs_diff(first.1));
            (across.max(down.saturating_mul(2)), at.1, at.0)
        };
        fits.sort_unstable_by_key(far);
        fits
    }

    /// The places of a graveyard to begin (D-695), the first in its middle: on the
    /// ground above, nearest the stair down from there, where it is quiet and with
    /// room for more; else on a level below, the nearest to where `dead` lies.
    fn graveyard(&self, dead: Spot) -> Vec<Spot> {
        let deepest = self.stairs.iter().map(|at| at.2.saturating_add(1)).max();
        let mut levels: Vec<i32> = (0..=deepest.unwrap_or(0).max(dead.2)).collect();
        levels.sort_by_key(|&z| (z > 0, z.abs_diff(dead.2)));
        let lived_by: Vec<Spot> = [&self.beds, &self.wells]
            .into_iter()
            .flatten()
            .chain(self.shops.iter().map(|(_, at)| at))
            .chain(&self.coffers)
            .chain(&self.tidy.piles)
            .copied()
            .chain(self.stairs.iter().flat_map(|&(x, y, z)| {
                // Both its ends.
                [(x, y, z), (x, y, z.saturating_add(1))]
            }))
            .collect();
        let quiet = |at: Spot, apart: u32| {
            let near = lived_by.iter().filter(|by| by.2 == at.2);
            let mut near = near.map(|by| by.0.abs_diff(at.0).max(by.1.abs_diff(at.1)));
            near.all(|far| far >= apart)
        };
        let rows = |(x, y, z): Spot| -> Vec<Spot> {
            let places = [0_i32, -2, 2]
                .into_iter()
                .flat_map(|dy| [0_i32, -2, 2, -4, 4].map(|dx| (dx, dy)));
            let places = places.map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z));
            places.filter(|&at| self.grave_fits(at)).collect()
        };
        let sought = QUIET
            .into_iter()
            .flat_map(|apart| levels.iter().map(move |&z| (apart, z)));
        for (apart, z) in sought {
            let stair = self.stairs.iter().find(|at| at.2 == z);
            let from = stair.map_or((dead.0, dead.1, z), |&(x, y, _)| (x, y, z));
            let places = self
                .nearest(from)
                .filter(|&at| quiet(at, apart) && self.grave_fits(at))
                .map(rows)
                .find(|places| places.len() >= ROOMY);
            if let Some(places) = places {
                return places;
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::survey;
    use super::super::tests::marks;
    use super::*;

    /// A field of floor, 30 by 20, its stair at one end.
    fn field() -> Survey {
        let open: Vec<(i32, i32)> = (1..19).flat_map(|y| (1..29).map(move |x| (x, y))).collect();
        let mut plan = survey(&open, &[]);
        (plan.width, plan.height) = (30, 20);
        plan.stairs.insert((3, 9, 0));
        plan.table = (2, 9, 0);
        plan.forget();
        plan
    }

    fn graves(plan: &Survey) -> Vec<Spot> {
        let offers = plan.grave((0, 0, 0));
        assert!(offers.iter().all(|offer| offer.must));
        let marks = offers.iter().flat_map(|offer| marks(&offer.step));
        marks
            .inspect(|mark| assert_eq!(mark.0, GRAVE_MARK))
            .map(|mark| mark.2)
            .collect()
    }

    #[test]
    fn a_graveyard_is_begun_apart_and_grows_in_rows() {
        let mut plan = field();
        assert!(graves(&plan).is_empty(), "nobody dead");
        plan.beds.push((3, 4, 0));
        plan.dead = vec![(5, 5, 0), (6, 5, 0)];
        let two = graves(&plan);
        assert_eq!(two.len(), 2, "one for each");
        let far = |a: Spot, b: Spot| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
        assert!(far(two[0], (3, 4, 0)) >= QUIET[0] && far(two[0], (3, 9, 0)) >= QUIET[0]);
        assert_eq!(far(two[0], two[1]), 2, "{two:?}");
        // More beside them, and nothing else there.
        plan.yard = two.iter().copied().collect();
        plan.marked = plan.yard.clone();
        plan.hallowed = hallowed(&plan.yard);
        for nth in 0..10 {
            let next = graves(&plan);
            assert_eq!(next.len(), 2, "{nth}");
            assert!(
                next.iter()
                    .all(|at| plan.yard.iter().any(|by| far(*at, *by) == 2))
            );
            assert!(next.iter().all(|&at| !plan.free(at)));
            plan.yard.extend(&next);
            plan.marked.extend(next);
            plan.hallowed = hallowed(&plan.yard);
        }
        let low = plan.yard.iter().map(|at| at.1).min().unwrap();
        assert!(plan.yard.iter().all(|at| (at.1 - low) % 2 == 0), "in rows");
    }

    #[test]
    fn with_no_quiet_place_it_is_nearer_and_with_none_they_wait() {
        let mut plan = field();
        plan.dead = vec![(5, 5, 0)];
        // Beds all along: nowhere is ten tiles off.
        plan.beds = vec![(3, 2, 0), (26, 2, 0), (26, 17, 0), (14, 17, 0)];
        plan.forget();
        let near = graves(&plan);
        assert!(near.len() == 1, "{near:?}");
        plan.beds = (1..29).step_by(4).map(|x| (x, 9, 0)).collect();
        plan.beds.extend((1..29).step_by(4).map(|x| (x, 3, 0)));
        plan.beds.extend((1..29).step_by(4).map(|x| (x, 15, 0)));
        plan.forget();
        // None above, it is on the floor below; with no way down, nowhere.
        assert!(graves(&plan).iter().all(|at| at.2 == 1));
        plan.stairs.clear();
        plan.forget();
        let corner = plan.grave((0, 0, 0)).pop().unwrap();
        let (_, what, at) = marks(&corner.step)[0];
        assert_eq!((what, at.2), (CORNER, 0));
        plan.solid = (1..19)
            .flat_map(|y| (1..29).map(move |x| (x, y, 0)))
            .collect();
        plan.forget();
        assert!(plan.grave((0, 0, 0)).is_empty(), "nor there");
    }
}
