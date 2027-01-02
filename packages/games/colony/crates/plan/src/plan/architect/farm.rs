//! The colony's farms (D-511): below the surface nothing grows but on
//! fertile soil, made of its waste on a heap, laid out and sown; so the
//! architect lays out plots by where the colony eats, as many as it has
//! soil for and mouths to feed.

use super::super::*;
use super::{Marks, Offer};
use colony_core::district::FOOD;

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
}

impl Survey {
    /// Plots for the soil there is (D-511), while there are fewer than one
    /// for every `each` dwarves: on free floor beside those there are, or in
    /// a room dug for them by where the colony eats. Each room of one crop,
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
            .filter(|&at| bare(at) && !self.avenue(at) && self.past_line(at).is_some())
            .collect();
        let laid = |at: Spot| (PLOT_MARK, crop, at);
        let marks: Marks = if beside.len() >= 2 {
            beside.into_iter().take(wanted).map(laid).collect()
        } else {
            let Some((middle, gates)) = self.square_room(self.table, FOOD, 0) else {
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
}
