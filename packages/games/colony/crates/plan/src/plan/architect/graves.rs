//! Where the dead are laid to rest (D-524).

use super::super::*;
use super::Offer;

/// How far a grave keeps from where dwarves sleep and work, in tiles.
/// Not tuning: a bay and a tile past it.
const APART: u32 = 4;

impl Survey {
    /// A grave for the first of the dead that has none: free floor on the
    /// level it lies on, the nearest that cuts no way off, off the avenues,
    /// and apart from the beds and the workshops if there is such. A
    /// must-have: till then it lies where it fell.
    pub fn grave(&self, _: Spot) -> Vec<Offer> {
        let Some(&dead) = self.dead.first() else {
            return Vec::new();
        };
        let lived_by = self.beds.iter().chain(self.shops.iter().map(|(_, at)| at));
        let lived_by: Vec<Spot> = lived_by.copied().filter(|at| at.2 == dead.2).collect();
        let quiet = |at: Spot| {
            lived_by
                .iter()
                .all(|by| by.0.abs_diff(at.0).max(by.1.abs_diff(at.1)) >= APART)
        };
        let fit = |at: Spot| {
            self.free(at) && !self.avenue(at) && !self.strewn.contains(&at) && self.keeps_joined(at)
        };
        self.nearest(dead)
            .find(|&at| quiet(at) && fit(at))
            .or_else(|| self.nearest(dead).find(|&at| fit(at)))
            .map(|at| Self::offer(vec![(GRAVE_MARK, 0, at)], 0, true))
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{hall, marks};
    use super::*;

    #[test]
    fn a_grave_is_marked_for_the_dead_apart_from_the_beds_if_it_can_be() {
        let mut plan = hall();
        assert!(plan.grave((0, 0, 0)).is_empty(), "nobody dead");
        plan.dead = vec![(5, 5, 0)];
        let grave = |plan: &Survey| {
            let offer = plan.grave((0, 0, 0)).pop().unwrap();
            assert!(offer.must);
            marks(&offer.step)[0]
        };
        let (kind, _, near) = grave(&plan);
        assert_eq!(kind, GRAVE_MARK);
        plan.beds.push((5, 4, 0));
        plan.forget();
        let (_, _, at) = grave(&plan);
        assert!(at.0.abs_diff(5) >= APART, "{at:?}, at first {near:?}");
    }
}
