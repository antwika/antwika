//! What lies where it does not belong (D-653): the ground about the hospital's
//! beds is for the hurt, and a bedroom's floor for whoever sleeps there. No
//! stockpile, workshop or plot of soil is laid out there, and those that are,
//! as where a bed for the hurt was put in haste, are planned away, the worst
//! first and one at a time: a plot is dug up, a workshop taken apart, and laid
//! out again where they belong, as anything the colony lacks is. The mark of a
//! stockpile is rubbed out at once, and the haulers see to what lies there.

use super::super::*;
use super::{Marks, Offer};
use colony_core::district::{LIVING, round_beds};

/// The ground kept clear, and what stands about it.
#[derive(Clone, Debug, Default)]
pub struct Tidy {
    /// How far about a hospital bed its ground reaches, in tiles.
    pub reach: u32,
    /// The ground about the hospital beds, built and marked.
    pub hospital: BTreeSet<Spot>,
    /// The tiles of its stockpiles.
    pub piles: BTreeSet<Spot>,
}

impl Tidy {
    /// That about the hospital beds `wards`, `reach` tiles each way, with the
    /// stockpiles at `piles`.
    pub fn new(wards: &[Spot], reach: u32, piles: BTreeSet<Spot>) -> Self {
        Self {
            reach,
            hospital: round_beds(wards, reach),
            piles,
        }
    }
}

/// Whether `at` is on the floor of one of `rooms`.
pub fn in_room(rooms: &[(i32, i32, i32, i32, i32)], (x, y, z): Spot) -> bool {
    rooms.iter().any(|&(x0, y0, x1, y1, level)| {
        level == z && (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
    })
}

impl Survey {
    /// Whether `at` is kept for the hurt or for who sleeps there, and for no
    /// goods, work nor crops.
    pub fn kept_clear(&self, at: Spot) -> bool {
        self.tidy.hospital.contains(&at) || in_room(&self.rooms, at)
    }

    /// Whether a thing of the area `area`, a tile each way from its middle,
    /// may be laid out at `at`: none but homes where it is to be kept clear.
    pub fn belongs(&self, area: u32, at: Spot) -> bool {
        area == LIVING || !square(at, 1).any(|tile| self.kept_clear(tile))
    }

    /// Whether nothing that is not to lie by the hurt is near `at`, a bed for
    /// them there: no stockpile, workshop nor plot.
    pub fn clear_about(&self, at: Spot) -> bool {
        let reach = i32::try_from(self.tidy.reach).unwrap_or(0);
        let lies = |tile: Spot| {
            self.tidy.piles.contains(&tile)
                || self.farm.soils.contains(&tile)
                || self.bays.contains(&tile)
        };
        !square(at, reach).any(lies)
    }

    /// What is to be planned away, a must-have: a plot by a hospital bed, then
    /// one in a bedroom, then a workshop by a hospital bed; the next once that
    /// is gone. Not the drafting table, which the plan itself is drawn at.
    pub fn cleared(&self, _: Spot) -> Vec<Offer> {
        let plot = |by: &dyn Fn(Spot) -> bool| {
            let soils = self.farm.soils.iter().copied();
            soils
                .filter(|&at| self.floor(at) && by(at))
                .min()
                .map(|at| (RAZE_MARK, PLOT_MARK, at))
        };
        let shop = || {
            let shops = self.shops.iter();
            shops
                .filter(|&&(number, _)| number != DRAFTING_TABLE)
                .filter(|&&(_, at)| square(at, 1).any(|tile| self.tidy.hospital.contains(&tile)))
                .map(|&(number, at)| (APART_MARK, number, at))
                .min()
        };
        let worst = plot(&|at| self.tidy.hospital.contains(&at))
            .or_else(|| plot(&|at| in_room(&self.rooms, at)))
            .or_else(shop);
        // Marked already, it waits for that to be done.
        let marks: Marks = worst
            .into_iter()
            .filter(|(_, _, at)| !self.marked.contains(at))
            .collect();
        let offer = (!marks.is_empty()).then(|| Self::offer(marks, 0, true));
        offer.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{hall, marks};
    use super::*;

    /// The hall with a bed for the hurt at (4, 5), its ground two tiles about.
    fn ward() -> Survey {
        let mut plan = hall();
        plan.wards = vec![(4, 5, 0)];
        plan.tidy = Tidy::new(&plan.wards, 2, BTreeSet::new());
        plan
    }

    #[test]
    fn what_stands_by_the_hurt_is_planned_away_the_worst_first() {
        let mut plan = ward();
        let next = |plan: &Survey| {
            let offer = plan.cleared((0, 0, 0)).pop()?;
            assert!(offer.must);
            marks(&offer.step).first().copied()
        };
        assert_eq!(next(&plan), None);
        plan.shops = vec![(DRAFTING_TABLE, (5, 5, 0)), (3, (7, 5, 0)), (4, (11, 5, 0))];
        plan.rooms = vec![(9, 4, 10, 6, 0)];
        plan.farm.soils = BTreeSet::from([(5, 4, 0), (9, 4, 0), (12, 6, 0)]);
        // The plot by the bed, then the one in the bedroom, then the workshop;
        // neither the drafting table nor what stands farther off.
        assert_eq!(next(&plan), Some((RAZE_MARK, PLOT_MARK, (5, 4, 0))));
        plan.marked.insert((5, 4, 0));
        assert_eq!(next(&plan), None, "one at a time");
        plan.farm.soils.remove(&(5, 4, 0));
        assert_eq!(next(&plan), Some((RAZE_MARK, PLOT_MARK, (9, 4, 0))));
        plan.farm.soils.remove(&(9, 4, 0));
        assert_eq!(next(&plan), Some((APART_MARK, 3, (7, 5, 0))));
    }

    #[test]
    fn nothing_but_homes_is_laid_out_by_the_hurt_nor_in_a_bedroom() {
        let mut plan = ward();
        plan.rooms = vec![(9, 4, 10, 6, 0)];
        let work = colony_core::district::WORKS;
        assert!(!plan.belongs(work, (7, 5, 0)) && plan.belongs(LIVING, (7, 5, 0)));
        assert!(!plan.belongs(work, (11, 5, 0)) && plan.belongs(work, (12, 5, 0)));
        // A stockpile keeps off it, the nearest free tiles taken beyond.
        let tiles = plan.pile_tiles((4, 5, 0), |at| plan.free(at));
        assert!(!tiles.is_empty() && !tiles.iter().any(|&at| plan.kept_clear(at)));
        // And a bed for the hurt keeps off a stockpile, while it can.
        plan.wards.clear();
        plan.tidy = Tidy::new(&[], 2, BTreeSet::from([(4, 5, 0)]));
        assert!(!plan.clear_about((6, 5, 0)) && plan.clear_about((7, 5, 0)));
        plan.hurt = 1;
        plan.dwarves = 12;
        plan.economy.ward_each = 20;
        let bed = |plan: &Survey| marks(&plan.ward((4, 5, 0)).unwrap().step)[0].2;
        assert!(plan.clear_about(bed(&plan)), "{:?}", bed(&plan));
        plan.tidy.piles = (1..14)
            .flat_map(|x| (4..7).map(move |y| (x, y, 0)))
            .collect();
        assert_eq!(bed(&plan), (4, 5, 0), "with no such place, anywhere");
    }
}
