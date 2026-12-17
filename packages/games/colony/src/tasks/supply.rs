//! Supplies by the miners at work below (D-235): what each lacks, and
//! the things that would make it up, for a dwarf to carry down.
//!
//! A supply is a mark of the plan where the miners work below. It is
//! stocked with a cask of water for each dwarf at work on its level and a
//! dish or a drink from the workshops' stores for each, so that none
//! need climb to drink or eat. What it lacks of each, in thousandths, by
//! how many work there and by the climb each would make for it otherwise,
//! is what carrying a thing down to it is worth, its `want`: to a pool
//! with water, for water; to the surface, where the stores are, for
//! food. A cask is filled at the pool nearest it on the way, unless full.
//! An empty cask at the supply goes up to be filled and comes back; a
//! cask from elsewhere comes only while the supply has fewer than one a
//! worker, so that the casks a supply holds are as many as its workers.
//!
//! A supply is its tile and the eight round it on its level, as a
//! stockpile is nine (D-426): what lies on any of them is at it, and a
//! thing is set down on one with nothing lying on it.

use super::*;

/// Whether `at` is at the supply on `to` (D-426): its tile, or one of
/// the eight round it, on its level.
pub(crate) fn at_supply(at: Spot, to: Spot) -> bool {
    at.2 == to.2 && at.0.abs_diff(to.0) <= 1 && at.1.abs_diff(to.1) <= 1
}

/// What a supply's lack weighs, and the climb a level, in the walk it is
/// weighed as.
pub(crate) struct Stocking<'a> {
    /// Each supply, its mark and where it is.
    pub(crate) supplies: &'a [(u32, Spot)],
    /// How many dwarves work on each level.
    pub(crate) workers: &'a BTreeMap<i32, usize>,
    /// The casks not carried: each, where it lies or the store it is in
    /// is, and its water.
    pub(crate) casks: &'a [(u32, Spot, Water)],
    /// What those carrying things down hold, each the supply it goes to,
    /// and, a cask, the most it holds; food, none.
    pub(crate) carried: &'a [(u32, Option<u32>)],
    /// The food and drink in the workshops' stores that may go down: each,
    /// and where its store is.
    pub(crate) stored: &'a [(u32, Spot)],
    /// The food and drink lying where each lies.
    pub(crate) lying: &'a [(u32, Spot)],
    /// Where the pools with water to fill a cask at are.
    pub(crate) pools: &'a [Spot],
    /// The least water worth drinking from a thing (D-112).
    pub(crate) wet: u32,
    /// The walk a level's climb is weighed as.
    pub(crate) climb: i32,
    /// The walk a tile is weighed as.
    pub(crate) distance: i32,
    /// The most water a cask of the catalogue holds, with none made yet.
    pub(crate) cask_most: u32,
}

/// A thing to carry down to a supply (D-235).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Provision {
    /// The thing, and where it is: where it lies, or its store.
    pub(crate) item: u32,
    pub(crate) at: Spot,
    /// The supply it goes to, its mark, and where it is.
    pub(crate) supply: u32,
    pub(crate) to: Spot,
    /// What carrying it there spares the miners there.
    pub(crate) want: i32,
    /// The walk and the climb from the thing to the supply, by way of a
    /// pool for a cask to be filled.
    pub(crate) onward: i32,
}

/// The tiles between two places on their levels, and the levels.
fn apart(a: Spot, b: Spot) -> (u32, u32) {
    (a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)), a.2.abs_diff(b.2))
}

impl Stocking<'_> {
    /// The walk and the climb from `a` to `b`, as weighed.
    fn way(&self, a: Spot, b: Spot) -> i32 {
        let (tiles, levels) = apart(a, b);
        let weigh = |count: u32, each: i32| {
            i32::try_from(count)
                .unwrap_or(i32::MAX)
                .saturating_mul(each)
        };
        weigh(tiles, self.distance).saturating_add(weigh(levels, self.climb))
    }

    /// The pool nearest `at`, the fewest levels away, then the nearest.
    fn pool_near(&self, at: Spot) -> Option<Spot> {
        self.pools
            .iter()
            .copied()
            .min_by_key(|&pool| (apart(pool, at).1, apart(pool, at).0, pool))
    }

    /// The climb each worker at `to` makes otherwise to the nearest of
    /// `sources`' levels, as weighed.
    fn spared(&self, to: Spot, sources: impl Iterator<Item = i32>) -> i32 {
        let levels = sources.map(|z| z.abs_diff(to.2)).min().unwrap_or(0);
        i32::try_from(levels)
            .unwrap_or(i32::MAX)
            .saturating_mul(self.climb)
    }

    /// What it spares `workers` to make up a lack of `short` of `whole`.
    fn want(workers: usize, short: u64, whole: u64, spared: i32) -> i32 {
        let lack = short.saturating_mul(1000).checked_div(whole).unwrap_or(0);
        let workers = i64::try_from(workers).unwrap_or(i64::MAX);
        let want = workers
            .saturating_mul(i64::try_from(lack).unwrap_or(i64::MAX))
            .saturating_mul(i64::from(spared))
            .checked_div(1000)
            .unwrap_or(0);
        i32::try_from(want).unwrap_or(i32::MAX)
    }

    /// What a new cask would spare the miners at the supply that wants
    /// one most, while none lies spare, in a store or where no supply is:
    /// a supply with fewer casks than workers, by its lack of water, as
    /// [`Stocking::provisions`] weighs it.
    pub(crate) fn cask_wanted(&self) -> i32 {
        let at_any = |at: Spot| self.supplies.iter().any(|&(_, to)| at_supply(at, to));
        if self.casks.iter().any(|&(_, at, _)| !at_any(at)) {
            return 0;
        }
        let most_cask = self.most_cask();
        self.supplies
            .iter()
            .map(|&(supply, to)| {
                let workers = self.workers.get(&to.2).copied().unwrap_or(0);
                let here: Vec<&(u32, Spot, Water)> = self
                    .casks
                    .iter()
                    .filter(|&&(_, at, _)| at_supply(at, to))
                    .collect();
                let coming: Vec<u32> = self
                    .carried
                    .iter()
                    .filter(|&&(at, _)| at == supply)
                    .filter_map(|&(_, most)| most)
                    .collect();
                if here.len().saturating_add(coming.len()) >= workers {
                    return 0;
                }
                let whole = u64::try_from(workers)
                    .unwrap_or(u64::MAX)
                    .saturating_mul(u64::from(most_cask));
                let held: u64 = here
                    .iter()
                    .map(|(_, _, water)| u64::from(water.amount))
                    .sum();
                let held = held.saturating_add(coming.iter().map(|&most| u64::from(most)).sum());
                let spared = self.spared(to, self.pools.iter().map(|&(_, _, z)| z));
                Self::want(workers, whole.saturating_sub(held), whole, spared)
            })
            .max()
            .unwrap_or(0)
    }

    /// The most a cask holds: of those there are, or else a cask's of
    /// the catalogue.
    fn most_cask(&self) -> u32 {
        self.casks
            .iter()
            .map(|&(_, _, water)| water.most)
            .chain(self.carried.iter().filter_map(|&(_, most)| most))
            .chain(std::iter::once(self.cask_most))
            .max()
            .unwrap_or(0)
    }

    /// The things to carry down, each to the supply where it is wanted
    /// most for its way there.
    pub(crate) fn provisions(&self) -> Vec<Provision> {
        let mut best: BTreeMap<u32, Provision> = BTreeMap::new();
        let mut offer = |provision: Provision| {
            let worth = |it: &Provision| it.want.saturating_sub(it.onward);
            let better = best
                .get(&provision.item)
                .is_none_or(|had| worth(&provision) > worth(had));
            if better && provision.want > 0 {
                best.insert(provision.item, provision);
            }
        };
        let at_any = |at: Spot| self.supplies.iter().any(|&(_, to)| at_supply(at, to));
        let most_cask = self.most_cask();
        for &(supply, to) in self.supplies {
            let workers = self.workers.get(&to.2).copied().unwrap_or(0);
            if workers == 0 {
                continue;
            }
            let theirs: Vec<Option<u32>> = self
                .carried
                .iter()
                .filter(|&&(at, _)| at == supply)
                .map(|&(_, most)| most)
                .collect();
            // Water: a cask's worth a worker, less what its casks hold and
            // the casks on their way to it, as full.
            let here: Vec<&(u32, Spot, Water)> = self
                .casks
                .iter()
                .filter(|&&(_, at, _)| at_supply(at, to))
                .collect();
            let coming: u64 = theirs.iter().flatten().map(|&most| u64::from(most)).sum();
            let held: u64 = here
                .iter()
                .map(|(_, _, water)| u64::from(water.amount))
                .sum();
            let whole = u64::try_from(workers)
                .unwrap_or(u64::MAX)
                .saturating_mul(u64::from(most_cask));
            let short = whole.saturating_sub(held.saturating_add(coming));
            let spared = self.spared(to, self.pools.iter().map(|&(_, _, z)| z));
            let want = Self::want(workers, short, whole, spared);
            let casks_now = here.len().saturating_add(theirs.iter().flatten().count());
            for &(cask, at, water) in self.casks {
                let empty_here = at_supply(at, to) && water.amount < self.wet;
                let spare = !at_any(at) && casks_now < workers;
                if !(empty_here || spare) {
                    continue;
                }
                let onward = if water.amount < water.most {
                    let Some(pool) = self.pool_near(at) else {
                        continue;
                    };
                    self.way(at, pool).saturating_add(self.way(pool, to))
                } else {
                    self.way(at, to)
                };
                offer(Provision {
                    item: cask,
                    at,
                    supply,
                    to,
                    want,
                    onward,
                });
            }
            // Food: a dish or a drink a worker, less what lies there and
            // what is on its way to it.
            let food_here = self
                .lying
                .iter()
                .filter(|&&(_, at)| at_supply(at, to))
                .count();
            let food_coming = theirs.iter().filter(|most| most.is_none()).count();
            let short = workers.saturating_sub(food_here.saturating_add(food_coming));
            let spared = self.spared(to, std::iter::once(0));
            let want = Self::want(
                workers,
                u64::try_from(short).unwrap_or(u64::MAX),
                u64::try_from(workers).unwrap_or(u64::MAX),
                spared,
            );
            for &(item, at) in self.stored {
                offer(Provision {
                    item,
                    at,
                    supply,
                    to,
                    want,
                    onward: self.way(at, to),
                });
            }
        }
        best.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_supply_is_its_tile_and_the_eight_round_it() {
        // D-426: as a stockpile is nine tiles.
        let to = (5, 5, 2);
        assert!(at_supply((5, 5, 2), to));
        assert!(at_supply((4, 6, 2), to));
        assert!(!at_supply((3, 5, 2), to));
        assert!(!at_supply((5, 5, 1), to));
    }

    fn water(amount: u32) -> Water {
        Water { amount, most: 6000 }
    }

    fn stocking<'a>(
        workers: &'a BTreeMap<i32, usize>,
        casks: &'a [(u32, Spot, Water)],
        carried: &'a [(u32, Option<u32>)],
        stored: &'a [(u32, Spot)],
        lying: &'a [(u32, Spot)],
    ) -> Stocking<'a> {
        Stocking {
            supplies: &[(100, (5, 5, 10))],
            workers,
            casks,
            carried,
            stored,
            lying,
            pools: &[(1, 1, 0)],
            wet: 200,
            climb: 40,
            distance: 4,
            cask_most: 6000,
        }
    }

    #[test]
    fn a_supply_wants_a_cask_and_a_dish_a_worker_by_the_climb_each_spares() {
        // A supply on level 10, two at work there, a pool on the surface:
        // each would climb ten levels, 400, for a drink and for a meal.
        let workers = BTreeMap::from([(10, 2)]);
        let casks = [(7, (2, 2, 0), water(0))];
        let stored = [(8, (3, 3, 0))];
        let wanted = stocking(&workers, &casks, &[], &stored, &[]).provisions();
        // Both wholly lacking: two workers spared 400 each.
        assert_eq!(
            wanted
                .iter()
                .map(|it| (it.item, it.want))
                .collect::<Vec<_>>(),
            [(7, 800), (8, 800)]
        );
        // The empty cask, by way of the pool: a tile, then ten levels and
        // four tiles down.
        assert_eq!(wanted[0].onward, 4 + 400 + 16);
        // A dish lying there and one on its way: none lacking, none wanted.
        let lying = [(9, (5, 5, 10))];
        let carried = [(100, None)];
        let wanted = stocking(&workers, &casks, &carried, &stored, &lying).provisions();
        assert!(wanted.iter().all(|it| it.item != 8));
        // Nobody at work there: nothing wanted.
        let none = BTreeMap::new();
        assert!(
            stocking(&none, &casks, &[], &stored, &[])
                .provisions()
                .is_empty()
        );
    }

    #[test]
    fn a_supply_takes_a_cask_from_elsewhere_only_while_it_has_fewer_than_its_workers() {
        let workers = BTreeMap::from([(10, 1)]);
        // A full cask at the supply and its worker's half drunk: a cask
        // from the store is not wanted, but the empty one would be.
        let casks = [(6, (5, 5, 10), water(3000)), (7, (2, 2, 0), water(6000))];
        let wanted = stocking(&workers, &casks, &[], &[], &[]).provisions();
        assert!(wanted.is_empty());
        let casks = [(6, (5, 5, 10), water(0)), (7, (2, 2, 0), water(6000))];
        let wanted = stocking(&workers, &casks, &[], &[], &[]).provisions();
        assert_eq!(wanted.iter().map(|it| it.item).collect::<Vec<_>>(), [6]);
        // With none there, the full one from the store comes straight
        // down, filled already.
        let casks = [(7, (2, 2, 0), water(6000))];
        let wanted = stocking(&workers, &casks, &[], &[], &[]).provisions();
        assert_eq!(wanted[0].onward, 12 + 400);
    }

    #[test]
    fn a_thing_goes_to_the_supply_it_spares_most_for_its_way_and_a_cask_only_by_a_pool() {
        // Two supplies, on levels 10 and 20, one at work at each: a dish
        // on the surface spares the one on level 20 800 for a way of 800,
        // the one on 10 400 for 400; of equals, the first stays.
        let workers = BTreeMap::from([(10, 1), (20, 1)]);
        let stored = [(8, (5, 5, 0))];
        let mut deep = stocking(&workers, &[], &[], &stored, &[]);
        deep.supplies = &[(100, (5, 5, 10)), (101, (5, 5, 20))];
        let wanted = deep.provisions();
        assert_eq!(
            wanted
                .iter()
                .map(|it| (it.item, it.supply))
                .collect::<Vec<_>>(),
            [(8, 100)]
        );
        // With no pool to fill it at, an empty cask goes nowhere.
        let casks = [(7, (2, 2, 0), water(0))];
        let mut dry = stocking(&workers, &casks, &[], &[], &[]);
        dry.pools = &[];
        assert!(dry.provisions().is_empty());
    }

    #[test]
    fn a_new_cask_is_wanted_while_a_supply_lacks_one_and_none_lies_spare() {
        // Two at work on level 10, a pool on the surface: no cask at all,
        // a new one spares them as an empty one would, 800.
        let workers = BTreeMap::from([(10, 2)]);
        assert_eq!(stocking(&workers, &[], &[], &[], &[]).cask_wanted(), 800);
        // One in a store already: none wanted.
        let stored = [(7, (2, 2, 0), water(0))];
        assert_eq!(stocking(&workers, &stored, &[], &[], &[]).cask_wanted(), 0);
        // Two at the supply, one each: none wanted.
        let two = [(6, (5, 5, 10), water(0)), (7, (5, 5, 10), water(0))];
        assert_eq!(stocking(&workers, &two, &[], &[], &[]).cask_wanted(), 0);
    }
}
