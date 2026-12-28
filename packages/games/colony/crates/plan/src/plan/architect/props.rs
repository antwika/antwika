//! New walls where a roof wants holding up (D-518): a stretch of floor
//! dug so wide that what lies over it presses near what it can bear is
//! stood a wall in, where it is in nobody's way.

use super::super::*;
use super::{Offer, square};

/// The roofs that press hard, and what the architect makes of them.
#[derive(Clone, Debug, Default)]
pub struct Props {
    /// How hard the roof presses on each tile the colony dug, where it
    /// does by more than `from`, in thousandths of what it bears.
    pub strained: BTreeMap<Spot, u32>,
    pub from: u32,
    /// What a tile made safe is worth, in ticks of work.
    pub worth: u32,
}

impl Survey {
    /// A wall by the tile strained the most on each level, the nearest free
    /// floor to it, off the avenues first, that cuts no way off: worth each
    /// tile about it that is strained.
    pub fn propped(&self, _: Spot) -> Vec<Offer> {
        let its = &self.props;
        let mut worst: BTreeMap<i32, (u32, Spot)> = BTreeMap::new();
        for (&at, &strain) in &its.strained {
            let had = worst.entry(at.2).or_insert((strain, at));
            if strain > had.0 {
                *had = (strain, at);
            }
        }
        let stands = |at: Spot| {
            self.free(at)
                && !self.strewn.contains(&at)
                // Not one marked to be a wall a tile off already.
                && !square(at, 1).any(|by| self.walls.contains(&by))
                && self.keeps_joined(at)
        };
        worst
            .into_values()
            .filter_map(|(_, at)| {
                let far = |by: Spot| by.0.abs_diff(at.0).max(by.1.abs_diff(at.1));
                let post = square(at, 2)
                    .filter(|&by| stands(by))
                    .min_by_key(|&by| (self.avenue(by), far(by), by))?;
                let eased = square(post, 2)
                    .filter(|by| its.strained.contains_key(by))
                    .count();
                let eased = u64::try_from(eased).unwrap_or(u64::MAX);
                let worth = u64::from(its.worth).saturating_mul(eased);
                Some(Self::offer(vec![(WALL_MARK, 0, post)], worth, false))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{hall, marks};
    use super::*;

    #[test]
    fn a_wall_is_stood_where_a_roof_presses_hard_and_off_what_lies_there() {
        let mut plan = hall();
        assert_eq!(plan.propped((0, 0, 0)), vec![], "nothing strained");
        plan.props = Props {
            strained: BTreeMap::from([((7, 5, 0), 900), ((8, 5, 0), 1100)]),
            from: 850,
            worth: 100,
        };
        let offers = plan.propped((0, 0, 0));
        assert_eq!(marks(&offers[0].step), vec![(WALL_MARK, 0, (8, 5, 0))]);
        assert_eq!(offers[0].worth, 200, "both tiles eased");
        plan.strewn.insert((8, 5, 0));
        let beside = marks(&plan.propped((0, 0, 0))[0].step);
        assert_ne!(beside, vec![(WALL_MARK, 0, (8, 5, 0))]);
        // And none beside a wall there is.
        plan.walls.insert((8, 5, 0));
        plan.walls.insert((6, 5, 0));
        plan.walls.insert((10, 5, 0));
        assert_eq!(plan.propped((0, 0, 0)), vec![]);
    }
}
