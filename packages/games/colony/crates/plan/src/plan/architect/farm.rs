//! The colony's farms (D-511): below the surface nothing grows but on
//! fertile soil, made of its waste on a heap, laid out and sown; so the
//! architect lays out plots by where the colony eats, as many as it has
//! soil for and mouths to feed. Crops smell, so the plots keep well away from
//! beds, homes, kitchens and where the dwarves throng (D-664), and those that
//! such places have come to lie by are dug up again (see `tidy`).

use super::super::*;
use super::{Marks, Offer};
use colony_core::district::{FOOD, STORES};

/// What the colony has to grow crops on, and what it asks of it.
#[derive(Clone, Debug, Default)]
pub struct Farm {
    /// The plots laid out, or marked.
    pub soils: BTreeSet<Spot>,
    /// How much fertile soil there is that no plot marked waits for.
    pub had: usize,
    /// The kinds that grow.
    pub crops: Vec<u32>,
    /// The sort waste is of, as a stockpile kept for it is marked.
    pub waste: u32,
    /// How many dwarves there are to a plot, at least, what each is worth,
    /// in ticks of work, and how far from the table the waste heap keeps
    /// (D-512).
    pub each: usize,
    pub worth: u32,
    pub apart: u32,
    /// How far crops keep from beds, homes and kitchens, and from the tiles the
    /// dwarves throng on, in tiles; and those tiles (D-664).
    pub off: u32,
    pub off_busy: u32,
    pub busy: Vec<Spot>,
}

/// The tiles of level `z` the dwarves throng on (D-664): those walked `times`
/// as much as its walked floor is on the whole.
pub fn thronged(footfall: &[(Spot, Footfall)], z: i32, times: u64) -> Vec<Spot> {
    let walked = || {
        footfall
            .iter()
            .filter(|(at, tile)| at.2 == z && tile.steps > 0)
    };
    let all = walked().fold(0_u64, |sum, (_, tile)| {
        sum.saturating_add(u64::from(tile.steps))
    });
    let many = u64::try_from(walked().count()).unwrap_or(u64::MAX);
    let least = all.saturating_mul(times).checked_div(many).unwrap_or(0);
    walked()
        .filter(|(_, tile)| u64::from(tile.steps) >= least)
        .map(|&(at, _)| at)
        .collect()
}

/// How far `to` is from `from`, the more of across and down; none on another
/// level.
fn off((x, y, z): Spot, to: Spot) -> Option<u32> {
    (to.2 == z).then(|| x.abs_diff(to.0).max(y.abs_diff(to.1)))
}

impl Farm {
    /// How near a bed, a home or a kitchen a plot that stands there is moved, or
    /// a dwarf lays out none for itself (D-664): less than where the architect
    /// lays them out by a third, or they would be moved for ever.
    pub fn too_near(&self) -> u32 {
        self.off.saturating_mul(2).checked_div(3).unwrap_or(0)
    }
}

impl Survey {
    /// Whether nobody lives, cooks nor sleeps within `far` tiles of `at`, where
    /// crops may smell as they like (D-664).
    pub fn lonely(&self, at: Spot, far: u32) -> bool {
        let kitchens = self
            .shops
            .iter()
            .filter(|&&(number, _)| colony_core::district::of_workshop(number) == Some(FOOD));
        let places = self.beds.iter().chain(kitchens.map(|(_, at)| at));
        let mut near = places.filter_map(|&it| off(at, it));
        let home = |&(x0, y0, x1, y1, z): &(i32, i32, i32, i32, i32)| {
            off(at, (at.0.clamp(x0, x1), at.1.clamp(y0, y1), z))
        };
        !near.any(|it| it < far) && !self.rooms.iter().filter_map(home).any(|it| it < far)
    }

    /// Whether crops may be laid out at `at`: lonely, and off where the dwarves
    /// throng.
    pub fn airy(&self, at: Spot) -> bool {
        let farm = &self.farm;
        let thronged = || farm.busy.iter().filter_map(|&it| off(at, it));
        self.lonely(at, farm.off) && !thronged().any(|it| it < farm.off_busy)
    }

    /// Where a room for crops is dug: out of the way, by the stores; with no such
    /// place, if `anyhow`, where the colony eats.
    pub fn plot_room(&self, anyhow: bool) -> Option<(Spot, Vec<Spot>)> {
        let airy = |at: Spot| self.airy(at);
        self.square_room_where(self.table, STORES, 0, &airy)
            .or_else(|| {
                anyhow
                    .then(|| self.square_room(self.table, FOOD, 0))
                    .flatten()
            })
    }

    /// Plots for the soil there is (D-511), while there are fewer than one
    /// for every `each` dwarves: on free floor beside those there are, or in
    /// a room dug for them out of the way. Each room of one crop,
    /// the next in turn.
    pub fn farm(&self, _: Spot) -> Vec<Offer> {
        let its = &self.farm;
        let dwarves = usize::try_from(self.dwarves).unwrap_or(usize::MAX);
        let wanted = dwarves
            .checked_div(its.each)
            .unwrap_or(0)
            .saturating_sub(its.soils.len())
            .min(its.had);
        // Two at the least, that it is worth the walk.
        if wanted < 2 || self.settling || self.table.2 == 0 {
            return Vec::new();
        }
        let rooms = its.soils.len().checked_div(PLOTS).unwrap_or(0);
        let Some(&crop) = rooms
            .checked_rem(its.crops.len())
            .and_then(|turn| its.crops.get(turn))
        else {
            return Vec::new();
        };
        let level = self.table.2;
        let bare = |at: Spot| {
            at.2 == level && self.free(at) && !self.strewn.contains(&at) && !self.kept_clear(at)
        };
        let beside: BTreeSet<Spot> = its
            .soils
            .iter()
            .flat_map(|&at| around(at))
            .filter(|&at| {
                bare(at) && self.airy(at) && !self.avenue(at) && self.past_line(at).is_some()
            })
            .collect();
        let laid = |at: Spot| (PLOT_MARK, crop, at);
        let marks: Marks = if beside.len() >= 2 {
            beside.into_iter().take(wanted).map(laid).collect()
        } else {
            let Some((middle, gates)) = self.plot_room(true) else {
                return Vec::new();
            };
            let digs = square(middle, 1).chain(gates);
            digs.map(|at| (DIG_MARK, 0, at))
                .chain(square(middle, 1).take(wanted).map(laid))
                .collect()
        };
        let plots = marks.iter().filter(|mark| mark.0 == PLOT_MARK).count();
        let plots = u64::try_from(plots).unwrap_or(u64::MAX);
        let worth = u64::from(its.worth).saturating_mul(plots);
        vec![Self::offer(marks, worth, false)]
    }
}

/// How many plots a room has.
/// Not tuning: a square of the frame's floor (D-390).
const PLOTS: usize = 9;

#[cfg(test)]
mod tests {
    use super::super::tests::{hall, marks};
    use super::*;

    /// How many of `drawn` are of `kind`.
    fn count_of(drawn: &Marks, kind: u32) -> usize {
        drawn.iter().filter(|mark| mark.0 == kind).count()
    }

    #[test]
    fn plots_are_laid_out_for_the_soil_there_is_in_a_room_by_themselves() {
        // The hall a level down, the frame's squares of rock round it.
        let mut plan = hall();
        plan.solid = plan.solid.iter().map(|&(x, y, _)| (x, y, 1)).collect();
        plan.table.2 = 1;
        plan.rock = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 1)))
            .filter(|&(x, y, _)| !((1..=13).contains(&x) && (4..=6).contains(&y)))
            .collect();
        plan.economy.frame = 4;
        plan.dwarves = 12;
        plan.farm = Farm {
            had: 5,
            crops: vec![3, 60],
            each: 2,
            worth: 1500,
            ..Farm::default()
        };
        plan.forget();
        let drawn = marks(&plan.farm((0, 0, 0)).pop().unwrap().step);
        let plots = |drawn: &Marks| -> Vec<Spot> {
            let laid = drawn
                .iter()
                .filter(|mark| (mark.0, mark.1) == (PLOT_MARK, 3));
            laid.map(|mark| mark.2).collect()
        };
        assert_eq!(plots(&drawn).len(), 5, "as many as there is soil for");
        assert!(drawn.iter().filter(|mark| mark.0 == DIG_MARK).count() >= 9);
        // With soil for more, beside those there are.
        plan.rock.retain(|at| {
            !square((plots(&drawn)[0].0 + 1, plots(&drawn)[0].1 + 1, 1), 1).any(|it| it == *at)
        });
        plan.forget();
        plan.farm.soils = plots(&drawn).into_iter().take(2).collect();
        let more = marks(&plan.farm((0, 0, 0)).pop().unwrap().step);
        assert_eq!(count_of(&more, DIG_MARK), 0, "{more:?}");
        let beside = |at: &Spot| around(*at).iter().any(|by| plan.farm.soils.contains(by));
        assert!(plots(&more).iter().all(beside), "{more:?}");
        // One for every two dwarves and no more; none with no soil, nor
        // where nothing grows.
        plan.farm.soils = plots(&drawn).into_iter().collect();
        assert!(plan.farm((0, 0, 0)).is_empty(), "one more is not worth it");
        plan.farm.soils.clear();
        plan.farm.had = 0;
        assert!(plan.farm((0, 0, 0)).is_empty());
        plan.farm.had = 5;
        // Nor with no rock left for a room of its own.
        plan.rock = TileSet::new();
        plan.forget();
        assert!(plan.farm((0, 0, 0)).is_empty());
        plan.farm.crops.clear();
        assert!(plan.farm((0, 0, 0)).is_empty());
    }

    #[test]
    fn plots_keep_off_where_anybody_lives_cooks_or_throngs() {
        // D-664: a bed at the west end of the hall, a kitchen in its middle.
        let mut plan = hall();
        plan.beds = vec![(2, 5, 0)];
        plan.farm.off = 4;
        plan.farm.off_busy = 2;
        let airy = |plan: &Survey| {
            (1..14)
                .filter(|&x| plan.airy((x, 5, 0)))
                .collect::<Vec<i32>>()
        };
        assert_eq!(airy(&plan), (6..14).collect::<Vec<i32>>());
        plan.rooms = vec![(12, 4, 13, 6, 0)];
        assert_eq!(airy(&plan), [6, 7, 8]);
        plan.farm.busy = vec![(6, 5, 0), (13, 5, 1)];
        assert_eq!(airy(&plan), [8], "not on another level");
        let kitchen = colony_core::content::workshops::KITCHEN;
        plan.shops = vec![(kitchen, (9, 5, 0))];
        assert!(airy(&plan).is_empty());
        // The busiest of a level: thrice what is walked there on the whole.
        let step = |x, steps| {
            let tile = Footfall {
                steps,
                ..Footfall::default()
            };
            ((x, 5, 0), tile)
        };
        let walked = [
            step(1, 10),
            step(2, 10),
            step(3, 10),
            step(4, 90),
            step(5, 0),
        ];
        assert_eq!(thronged(&walked, 0, 3), [(4, 5, 0)]);
        assert!(thronged(&walked, 1, 3).is_empty());
    }
}
