//! What lies where it does not belong (D-653): the ground about the hospital's
//! beds is for the hurt, and a bedroom's floor for whoever sleeps there. No
//! stockpile, workshop or plot of soil is laid out there, and those that are,
//! as where a bed for the hurt was put in haste, are planned away, the worst
//! first and one at a time: a plot is dug up, a workshop taken apart, and laid
//! out again where they belong, as anything the colony lacks is. The mark of a
//! stockpile is rubbed out at once, and the haulers see to what lies there.
//!
//! A colony grown and old minds it more (D-665): nothing but homes is laid out
//! in its living quarters any more, and the plots, workshops and stockpiles that
//! stand there are moved away too, as are plots near where anybody lives
//! (D-664); each only once there is a place for it where it belongs, so that
//! nothing is built again where it was, and worth the more the more dwarves mind
//! it and the older the colony.

use super::super::*;
use super::Offer;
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
    /// Whether the colony is grown enough to mind its living quarters, and what
    /// moving one thing out of place is worth to it, in ticks of work (D-665).
    pub late: bool,
    pub worth: u64,
    /// The sort of a stockpile in the living quarters that has no other of its
    /// sort anywhere, if any: the one there goes once it has.
    pub astray: Option<u32>,
}

impl Tidy {
    /// That about the hospital beds `wards`, `reach` tiles each way, with the
    /// stockpiles at `piles`.
    pub fn new(wards: &[Spot], reach: u32, piles: BTreeSet<Spot>) -> Self {
        Self {
            reach,
            hospital: round_beds(wards, reach),
            piles,
            ..Self::default()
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
        self.tidy.hospital.contains(&at) || in_room(&self.rooms, at) || self.quarters(at)
    }

    /// Whether `at` is in the living quarters of a colony that minds (D-665).
    pub fn quarters(&self, at: Spot) -> bool {
        self.tidy.late && self.districts.at(at) == Some(LIVING)
    }

    /// Whether a workshop of `area` could be laid out on some square of the frame
    /// on level `z` where it belongs: on rock yet to be dug, or on floor free.
    fn has_bay(&self, area: u32, z: i32) -> bool {
        let clear =
            |at: Spot| self.free(at) && !self.strewn.contains(&at) || self.unmarked_rock(at);
        self.nearest((self.table.0, self.table.1, z)).any(|at| {
            self.square_middle(at)
                && self.misplaced(area, at) == 0
                && self.belongs(area, at)
                && square(at, 1).all(clear)
        })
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
        let unmarked = |mark: &(u32, u32, Spot)| !self.marked.contains(&mark.2);
        if let Some(mark) = worst {
            let offer = unmarked(&mark).then(|| Self::offer(vec![mark], 0, true));
            return offer.into_iter().collect();
        }
        let room = || self.storeroom(self.tidy.astray?);
        let strays = self.stray_plot().or_else(|| self.stray_shop());
        let strays = strays.map(|mark| vec![mark]).or_else(room);
        let worth = self.tidy.worth;
        let offer = strays
            .filter(|marks| marks.iter().all(unmarked))
            .map(|marks| Self::offer(marks, worth, false));
        offer.into_iter().collect()
    }

    /// The plot nearest to where somebody lives, if that is too near (D-664), or
    /// in the living quarters, while there is a better place for it. Not one a
    /// little too near (see `too_near`).
    fn stray_plot(&self) -> Option<(u32, u32, Spot)> {
        let near = self.farm.too_near();
        let plots = self.farm.soils.iter().copied();
        let stray = plots
            .filter(|&at| self.floor(at))
            .filter(|&at| self.quarters(at) || !self.lonely(at, near))
            .min()?;
        self.plot_room(false)?;
        Some((RAZE_MARK, PLOT_MARK, stray))
    }

    /// A workshop in the living quarters, not at work all day, while there is a
    /// place where it belongs (D-665).
    fn stray_shop(&self) -> Option<(u32, u32, Spot)> {
        let area = |number: u32| colony_core::district::of_workshop(number);
        let mut shops: Vec<(Spot, u32, u32)> = self
            .shops
            .iter()
            .filter(|&&(number, at)| {
                number != DRAFTING_TABLE && self.quarters(at) && !self.busy.contains(&at)
            })
            .filter_map(|&(number, at)| Some((at, number, area(number)?)))
            .collect();
        shops.sort_unstable();
        let (at, number, _) = shops
            .into_iter()
            .find(|&(at, _, area)| self.has_bay(area, at.2))?;
        Some((APART_MARK, number, at))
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

    /// The hall a level down, in rock all round, its west end the living
    /// quarters and all the rest the works, as the areas' map has it.
    fn grown() -> Survey {
        let mut plan = hall();
        plan.solid = plan.solid.iter().map(|&(x, y, _)| (x, y, 1)).collect();
        plan.table.2 = 1;
        plan.rock = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 1)))
            .filter(|&(x, y, _)| !((1..=13).contains(&x) && (4..=6).contains(&y)))
            .collect();
        plan.economy.frame = 4;
        plan.economy.district = 6000;
        let mut words = vec![0; colony_core::District::WORDS];
        words[2] = 1;
        for (x, y) in (0..15).flat_map(|x| (0..15).map(move |y| (x, y))) {
            let area = if x < 7 {
                LIVING
            } else {
                colony_core::district::WORKS
            };
            let (word, up) = colony_core::appeal::cell((x, y, 1));
            words[word] |= area.saturating_add(1) << up;
        }
        let chunk = BTreeMap::from([((0, 0, 1), words)]);
        let districts = colony_core::district::Districts(chunk);
        plan.districts = std::sync::Arc::new(districts);
        plan.tidy = Tidy {
            late: true,
            worth: 4000,
            ..Tidy::default()
        };
        plan.forget();
        plan
    }

    #[test]
    fn a_grown_colony_moves_what_is_no_home_out_of_its_living_quarters() {
        // D-665: a workshop at each end, and a plot by a bed.
        let mut plan = grown();
        let smithy = colony_core::content::workshops::FORGE;
        plan.shops = vec![
            (DRAFTING_TABLE, (2, 5, 1)),
            (smithy, (5, 5, 1)),
            (smithy, (11, 5, 1)),
        ];
        let next = |plan: &Survey| {
            let offer = plan.cleared((0, 0, 0)).pop()?;
            assert!(!offer.must && offer.worth == 4000);
            marks(&offer.step).first().copied()
        };
        assert_eq!(next(&plan), Some((APART_MARK, smithy, (5, 5, 1))));
        // Nothing of the kind is laid out there any more.
        assert!(plan.kept_clear((5, 5, 1)) && !plan.kept_clear((11, 5, 1)));
        // Not while it is at work all day, nor marked already, nor by a colony
        // that is young yet.
        plan.busy = BTreeSet::from([(5, 5, 1)]);
        assert_eq!(next(&plan), None);
        plan.busy.clear();
        plan.marked.insert((5, 5, 1));
        assert_eq!(next(&plan), None);
        plan.marked.clear();
        plan.tidy.late = false;
        assert_eq!(next(&plan), None);
        // Nor with nowhere else for it: no rock nor floor of the works free.
        plan.tidy.late = true;
        plan.rock = TileSet::new();
        plan.strewn = square((11, 5, 1), 3).collect();
        plan.forget();
        assert_eq!(next(&plan), None);
    }

    #[test]
    fn a_plot_by_a_bed_is_dug_up_while_there_is_a_better_place_for_it() {
        // D-664: two plots, one by the bed, and one a way off it.
        let mut plan = grown();
        plan.tidy.late = false;
        plan.beds = vec![(1, 5, 1)];
        plan.farm.off = 6;
        plan.farm.soils = BTreeSet::from([(3, 5, 1), (6, 5, 1)]);
        let next = |plan: &Survey| {
            let offer = plan.cleared((0, 0, 0)).pop()?;
            marks(&offer.step).first().copied()
        };
        assert!(plan.plot_room(false).is_some());
        assert_eq!(next(&plan), Some((RAZE_MARK, PLOT_MARK, (3, 5, 1))));
        plan.farm.soils.remove(&(3, 5, 1));
        assert_eq!(next(&plan), None, "one a little near is left");
        plan.farm.soils.insert((3, 5, 1));
        plan.rock = TileSet::new();
        plan.forget();
        assert_eq!(next(&plan), None, "nowhere better");
    }

    #[test]
    fn a_stockpile_in_the_living_quarters_gets_another_before_it_goes() {
        let mut plan = grown();
        plan.tidy.astray = Some(3);
        let drawn = marks(&plan.cleared((0, 0, 0)).pop().unwrap().step);
        let piles: Vec<_> = drawn.iter().filter(|mark| mark.0 == PILE_MARK).collect();
        assert!(
            piles.len() == 9
                && piles
                    .iter()
                    .all(|mark| mark.1 == 3 && !plan.quarters(mark.2))
        );
    }
}
