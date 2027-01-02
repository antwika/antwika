//! A dwarf's own ideas (D-504): now and then one of them draws something for
//! itself, whatever the architect plans, by the architect's own methods, but
//! only near where it lives or stands, for its own needs, and one thing at a
//! time: a nook to sleep in by itself, a thing for its room, a workshop of
//! its trade, a plot of a crop it likes, or a way into the rock to ore it
//! knows of. What it draws is its own, and nobody else builds or digs it.

use super::super::*;
use super::{Marks, layout};
use colony_core::district;

/// The ideas a dwarf may have.
/// Not tuning: numbers that name them, as `Venture` keeps them.
pub const NOOK: u32 = 1;
pub const FURNISH: u32 = 2;
pub const SHOP: u32 = 3;
pub const PLOT: u32 = 4;
pub const TUNNEL: u32 = 5;

/// The dwarf whose turn it is to have an idea.
#[derive(Clone, Debug, Default)]
pub struct Dreamer {
    /// Where it lives, the middle of its room, or stands.
    pub at: Spot,
    /// Its room, if it has one.
    pub home: Option<super::Walls>,
    /// The workshops its trades are worked at.
    pub trades: BTreeSet<u32>,
    /// Whether it digs for its living.
    pub digs: bool,
    /// The crop it would grow.
    pub crop: Option<u32>,
    /// How strongly it is driven to work, how much it cares and how it
    /// loves its coins, in thousandths (D-82).
    pub work: u32,
    pub care: u32,
    pub thrift: u32,
    /// What it drew from chance: which idea it has.
    pub roll: u32,
}

/// How readily ideas come, and what they are worth, from the composition.
#[derive(Clone, Copy, Debug, Default)]
pub struct Whims {
    /// How much being content as things are weighs, against each idea's
    /// weight, a thousand of the dwarf's temper each.
    pub content: u32,
    /// How far from its place it looks.
    pub reach: u32,
    /// What a workshop of its own trade, and a tile of a crop it likes, are
    /// worth to it, in ticks of work.
    pub shop: u32,
    pub crop: u32,
}

impl Survey {
    /// The idea `who` has now, if any: one it is drawn to by its needs and
    /// its temper, that can be had near its place, and is worth the work.
    pub fn idea(&self, who: &Dreamer, whims: &Whims) -> Option<(u32, Marks)> {
        let some = |wants: bool, weight: u32| if wants { weight } else { 0 };
        let weights = [
            (NOOK, some(who.home.is_none(), 1000)),
            (FURNISH, some(who.home.is_some(), 1000)),
            (SHOP, some(!who.trades.is_empty(), who.work)),
            (PLOT, some(who.crop.is_some(), who.care)),
            (TUNNEL, some(who.digs, who.thrift)),
        ];
        let all = weights.iter().fold(whims.content, |all, &(_, weight)| {
            all.saturating_add(weight)
        });
        let mut left = who.roll.checked_rem(all.max(1)).unwrap_or(0);
        let (idea, _) = weights.into_iter().find(|&(_, weight)| {
            let its = left < weight;
            left = left.saturating_sub(weight);
            its
        })?;
        let (marks, worth) = match idea {
            NOOK => self.own_nook(who, whims)?,
            FURNISH => self.own_thing(who)?,
            SHOP => self.own_shop(who, whims)?,
            PLOT => self.own_plot(who, whims)?,
            _ => self.own_tunnel(who, whims)?,
        };
        let price = self.price(&marks);
        (price.blocks <= self.spare && worth > price.work).then_some((idea, marks))
    }

    /// How far `at` is from the dwarf's place, on its level.
    fn away_from(&self, who: &Dreamer, at: Spot) -> u32 {
        if at.2 == who.at.2 {
            at.0.abs_diff(who.at.0).max(at.1.abs_diff(who.at.1))
        } else {
            u32::MAX
        }
    }

    /// A bed in a calm place by itself.
    fn own_nook(&self, who: &Dreamer, whims: &Whims) -> Option<(Marks, u64)> {
        let marks = self.calm_bed(who.at, true)?;
        let near = marks
            .iter()
            .all(|mark| self.away_from(who, mark.2) <= whims.reach.saturating_mul(2));
        let worth = self.mood_worth(self.economy.calm_mood, 1);
        near.then_some((marks, worth))
    }

    /// The thing its own room lacks that is worth most to it.
    fn own_thing(&self, who: &Dreamer) -> Option<(Marks, u64)> {
        let (x0, y0, x1, y1, z) = who.home?;
        let within = |at: Spot| {
            at.2 == z
                && (x0.saturating_sub(1)..=x1.saturating_add(1)).contains(&at.0)
                && (y0.saturating_sub(1)..=y1.saturating_add(1)).contains(&at.1)
        };
        let places = self.home_places().into_iter();
        places
            .filter(|&(_, (_, _, at))| within(at))
            .max_by_key(|&(worth, (kind, _, at))| (worth, kind, at))
            .map(|(worth, mark)| (vec![mark], worth))
    }

    /// A workshop of its own trade, that there is none of or that is always
    /// busy, in the bay nearest its place.
    fn own_shop(&self, who: &Dreamer, whims: &Whims) -> Option<(Marks, u64)> {
        let &(number, ..) = self
            .wanted
            .iter()
            .filter(|&&(number, _, blocks)| who.trades.contains(&number) && blocks <= self.spare)
            .max_by_key(|&&(number, demand, _)| (demand, std::cmp::Reverse(number)))?;
        let area = district::of_workshop(number).unwrap_or(u32::MAX);
        let bays = self.layouts(&layout::BAY, &[who.at], 2, true, area);
        let site = bays
            .iter()
            .filter(|marks| marks.iter().all(|mark| mark.0 != DIG_MARK))
            .flatten()
            .filter(|mark| mark.0 == SITE_MARK)
            .map(|mark| mark.2)
            .min_by_key(|&at| (self.away_from(who, at), at))?;
        Some((vec![(SITE_MARK, number, site)], u64::from(whims.shop)))
    }

    /// A plot of the crop it likes, two tiles a side, on quiet floor.
    fn own_plot(&self, who: &Dreamer, whims: &Whims) -> Option<(Marks, u64)> {
        let crop = who.crop?;
        let bare = |at: Spot| {
            self.free(at)
                && !self.strewn.contains(&at)
                && !self.kept_clear(at)
                && self.lonely(at, self.farm.too_near())
                && !self.avenue(at)
                && self.din.at(at) <= self.economy.din_most
        };
        let four = |(x, y, z): Spot| {
            let (right, down) = (x.saturating_add(1), y.saturating_add(1));
            [(x, y, z), (right, y, z), (x, down, z), (right, down, z)]
        };
        let reached = self.reached_kept(who.at.2);
        let first = self
            .nearest(who.at)
            .take_while(|&at| self.away_from(who, at) <= whims.reach)
            .find(|&at| {
                reached.contains(&at)
                    && (self.misplaced(district::LIVING, at) > 0
                        || self.misplaced(district::FOOD, at) == 0)
                    && four(at).into_iter().all(bare)
            })?;
        let marks: Marks = four(first).map(|at| (PLOT_MARK, crop, at)).to_vec();
        let worth = u64::from(whims.crop).saturating_mul(4);
        Some((marks, worth))
    }

    /// A way of its own into the rock, to the nearest ore it knows of.
    fn own_tunnel(&self, who: &Dreamer, whims: &Whims) -> Option<(Marks, u64)> {
        let ore = self
            .ore
            .iter()
            .copied()
            .filter(|&at| self.away_from(who, at) <= whims.reach && self.unmarked_rock(at))
            .min_by_key(|&at| (self.away_from(who, at), at))?;
        let way = self.way_to(ore)?;
        let marks: Marks = way
            .into_iter()
            .chain([ore])
            .map(|at| (DIG_MARK, 0, at))
            .collect();
        let found = marks.iter().filter(|mark| self.ore.contains(&mark.2));
        let worth = self.ore_worth(found.count());
        Some((marks, worth))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::hall;
    use super::*;

    const WHIMS: Whims = Whims {
        content: 0,
        reach: 8,
        shop: 4000,
        crop: 800,
    };

    fn kinds(marks: &[(u32, u32, Spot)]) -> Vec<u32> {
        marks.iter().map(|mark| mark.0).collect()
    }

    /// A dwarf stood in the hall's middle.
    fn dwarf() -> Dreamer {
        Dreamer {
            at: (7, 5, 0),
            ..Dreamer::default()
        }
    }

    #[test]
    fn a_dwarf_with_no_room_has_a_nook_of_its_own_dug() {
        let mut plan = hall();
        plan.economy.calm_mood = 2000;
        plan.economy.din_most = 200;
        let (idea, marks) = plan.idea(&dwarf(), &WHIMS).unwrap();
        assert_eq!((idea, kinds(&marks)), (NOOK, vec![DIG_MARK, BED_MARK]));
        // Content as things are, none; nor with no blocks to spare.
        let content = Whims {
            content: u32::MAX,
            ..WHIMS
        };
        let calm = Dreamer {
            roll: 5000,
            ..dwarf()
        };
        assert_eq!(plan.idea(&calm, &content), None);
        plan.spare = 0;
        assert_eq!(plan.idea(&dwarf(), &WHIMS), None);
    }

    #[test]
    fn a_dwarf_sites_a_workshop_of_its_own_trade_and_of_no_other() {
        let mut plan = hall();
        plan.wanted = vec![(4, 900, 2), (7, 100, 2)];
        let cook = Dreamer {
            home: Some((30, 30, 32, 32, 0)),
            trades: BTreeSet::from([7]),
            work: 1000,
            roll: 1500,
            ..dwarf()
        };
        let (idea, marks) = plan.idea(&cook, &WHIMS).unwrap();
        assert_eq!((idea, marks.len()), (SHOP, 1));
        assert_eq!((marks[0].0, marks[0].1), (SITE_MARK, 7));
        plan.wanted = vec![(4, 900, 2)];
        assert_eq!(plan.idea(&cook, &WHIMS), None);
    }

    #[test]
    fn a_dwarf_that_likes_a_crop_lays_out_a_plot_of_it() {
        let mut plan = hall();
        plan.economy.din_most = 200;
        let keen = Dreamer {
            crop: Some(33),
            care: 1000,
            home: Some((30, 30, 32, 32, 0)),
            roll: 1500,
            ..dwarf()
        };
        let (idea, marks) = plan.idea(&keen, &WHIMS).unwrap();
        assert_eq!((idea, marks.len()), (PLOT, 4));
        assert!(marks.iter().all(|mark| (mark.0, mark.1) == (PLOT_MARK, 33)));
        // Not where the dwarves pass all day.
        plan.din = std::sync::Arc::new(colony_core::calm::Din::new(
            (1..=13).flat_map(|x| {
                (4..=6).map(move |y| Footfall {
                    x,
                    y,
                    steps: 90_000,
                    ..Footfall::default()
                })
            }),
            std::iter::empty(),
            0,
        ));
        assert_eq!(plan.idea(&keen, &WHIMS), None);
    }

    #[test]
    fn a_miner_that_loves_its_coins_digs_to_ore_it_knows_of() {
        let mut plan = hall();
        plan.ore = BTreeSet::from([(7, 9, 0), (14, 14, 0)]);
        let miner = Dreamer {
            digs: true,
            thrift: 1000,
            home: Some((30, 30, 32, 32, 0)),
            roll: 1500,
            ..dwarf()
        };
        let (idea, marks) = plan.idea(&miner, &WHIMS).unwrap();
        assert_eq!(idea, TUNNEL);
        assert!(marks.contains(&(DIG_MARK, 0, (7, 9, 0))), "{marks:?}");
        assert!(kinds(&marks).iter().all(|&kind| kind == DIG_MARK));
        // Too far off, none.
        plan.ore = BTreeSet::from([(14, 14, 0)]);
        plan.economy.ore = 100_000;
        let near = Whims { reach: 3, ..WHIMS };
        assert_eq!(plan.idea(&miner, &near), None);
    }

    #[test]
    fn a_dwarf_with_a_room_wants_the_thing_for_it_worth_most() {
        let mut plan = super::super::furnish::tests::lived_in();
        plan.furniture.homes.push((5, 8, 7, 9, 0));
        let at_home = Dreamer {
            at: (6, 1, 0),
            home: Some((5, 1, 7, 2, 0)),
            ..Dreamer::default()
        };
        let (idea, marks) = plan.idea(&at_home, &WHIMS).unwrap();
        assert_eq!((idea, kinds(&marks)), (FURNISH, vec![FIT_MARK]));
        let (x, y, _) = marks[0].2;
        assert!((4..=8).contains(&x) && (0..=3).contains(&y), "its own room");
        // Nothing that would furnish it, no idea.
        plan.furniture.wares.clear();
        assert_eq!(plan.idea(&at_home, &WHIMS), None);
    }

    #[test]
    fn a_dwarf_looks_for_ore_on_its_own_level_alone() {
        let mut plan = hall();
        plan.ore = BTreeSet::from([(7, 9, 1)]);
        let miner = Dreamer {
            digs: true,
            thrift: 1000,
            home: Some((30, 30, 32, 32, 0)),
            roll: 1500,
            ..dwarf()
        };
        assert_eq!(plan.idea(&miner, &WHIMS), None);
    }
}
