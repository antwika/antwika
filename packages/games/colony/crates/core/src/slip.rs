//! Slipping (D-217): a step onto wet floor, or with wet feet, may slip,
//! and the body falls on its hips, a hand or its head, and hurts it.
//!
//! The walk system notes each step a walker takes (D-218); the tick
//! after, `slip` rolls for it, by the colony's seed, as `dig` rolls for a
//! cut hand (D-95). The odds, in millionths, grow with the water lying on
//! the tile, by `wet_odds` a point, and with the water on the feet, the
//! boots' or the bare feet's, by `feet_odds` a point; by `pile_odds` over
//! what lies on a stockpile (D-517); with the load the
//! body carries, by `load_odds` thousandths more a kilogram; and fall
//! with the grip of the boots worn, in thousandths (D-218). A fall harms
//! the part it lands on by `harm`, and `harm_load` thousandths of a point
//! more a kilogram carried; the health system takes it from the part's
//! health, and it mends as any harm does (D-90). Each fall is noted.

//!
//! And falling (D-694): one that fell from level to level is hurt the tick after it
//! landed, by how many they were: its shins and feet first, so that one level up
//! breaks a leg as often as not, and the farther the more of it, its hips, its
//! hands and at last its head; and so is whoever it landed on.

use super::*;

/// What a slip's odds and harm read, as the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Footing {
    pub wet_odds: u64,
    pub feet_odds: u64,
    pub load_odds: u64,
    pub pile_odds: u64,
    pub harm: u64,
    pub harm_load: u64,
}

/// Grams in a kilogram, and the millionths of a chance that are sure.
/// Not tuning: a unit numbers are counted in (D-390).
pub const KILOGRAM: u64 = 1000;
/// Not tuning: a unit numbers are counted in (D-390).
pub const SURE: u64 = 1_000_000;

impl Footing {
    /// The odds, in millionths, that a step slips: onto a tile holding
    /// `floor` water, with `feet` water on its feet, carrying `grams`, in
    /// boots that grip `grip` thousandths better than bare feet; and over
    /// what lies on a stockpile there, if it is `piled` (D-517).
    pub fn odds(&self, (floor, piled): (u32, bool), feet: u32, grams: u64, grip: u32) -> u64 {
        let wet = u64::from(floor)
            .saturating_mul(self.wet_odds)
            .saturating_add(u64::from(feet).saturating_mul(self.feet_odds))
            .saturating_add(u64::from(piled).saturating_mul(self.pile_odds));
        let per = |value: u64| value.checked_div(KILOGRAM).unwrap_or(0);
        let laden = KILOGRAM.saturating_add(per(grams.saturating_mul(self.load_odds)));
        let slipping = KILOGRAM.saturating_sub(u64::from(grip).min(KILOGRAM));
        per(per(wet.saturating_mul(laden)).saturating_mul(slipping))
    }

    /// The harm of a fall carrying `grams`.
    pub fn harm(&self, grams: u64) -> u32 {
        let more = grams
            .saturating_mul(self.harm_load)
            .checked_div(KILOGRAM.saturating_mul(KILOGRAM))
            .unwrap_or(0);
        u32::try_from(self.harm.saturating_add(more)).unwrap_or(u32::MAX)
    }
}

/// What a fall hits: a shin or a foot, on the side it lands on or the other, its
/// hips, a thigh or its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Shin(bool),
    Foot(bool),
    Hips,
    Head,
    Thigh(bool),
}

impl Hit {
    /// The kind of limb that is, but for a foot, which is none; and on which side.
    pub fn limb(self) -> (Option<u32>, bool) {
        match self {
            Self::Shin(side) => (Some(SHIN), side),
            Self::Foot(side) => (None, side),
            Self::Hips => (Some(HIPS), false),
            Self::Head => (Some(HEAD), false),
            Self::Thigh(side) => (Some(THIGH), side),
        }
    }
}

/// What one that fell `levels` levels hits as it lands, and how hard, each by `roll`
/// of its own number: `each` a level, and up to `luck` more (D-694). Two of it for
/// each level, its legs first.
pub fn lands_on(
    levels: u32,
    (each, luck): (u32, u32),
    roll: &dyn Fn(u32) -> u32,
) -> Vec<(Hit, u32)> {
    let side = roll(0).is_multiple_of(2);
    // Each, how much less hard than the first of them, in hundredths of `each`, and
    // the share of the luck it has: a foot is stood on, and hardly breaks.
    let hits = [
        (Hit::Shin(side), 0, 100),
        (Hit::Foot(!side), 60, 40),
        (Hit::Shin(!side), 20, 100),
        (Hit::Hips, 100, 100),
        (Hit::Head, 200, 100),
        (Hit::Thigh(side), 120, 100),
    ];
    let many = usize::try_from(levels.saturating_mul(2)).unwrap_or(usize::MAX);
    let whole = each.saturating_mul(levels);
    (1_u32..)
        .zip(hits)
        .take(many)
        .map(|(nth, (hit, less, share))| {
            let more = roll(nth).checked_rem(luck.saturating_add(1)).unwrap_or(0);
            let hard = whole.saturating_sub(each.saturating_mul(less) / 100);
            (hit, hard.saturating_add(more.saturating_mul(share) / 100))
        })
        .collect()
}

antwika_abi::reads! {
    /// The components `slip` reads.
    pub struct SlipReads {
        walker: crate::Walker,
        puddle: crate::Puddle,
        water: crate::Water,
        tile: crate::Tile,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        sole: crate::Sole,
        film: crate::Film,
        mark: crate::Mark,
        limb: crate::Limb,
        hand: crate::Hand,
        age: crate::Age,
        note: crate::Note,
        foot: crate::Foot,
        health: crate::Health,
    }
}

antwika_abi::writes! {
    /// The components `slip` writes.
    pub struct SlipWrites {
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

/// What a body has on its feet to wet (D-218): the boots it wears, each
/// with a Sole, and the film of water on its bare feet, if any.
pub fn feet_of(
    links: &Links,
    (soles, films): (ColumnRef<'_>, ColumnRef<'_>),
    body: u32,
) -> Vec<u32> {
    let worn = links
        .worn(body)
        .into_iter()
        .filter(|&thing| soles.get(thing).is_some());
    let film = films
        .slots
        .iter()
        .zip(films.values.chunks(Film::WORDS))
        .find(|&(_, words)| Film::read(words).on.slot == body)
        .map(|(&film, _)| film);
    worn.chain(film).collect()
}

/// The kinds of limb a fall lands on besides a hand, of the Limb schema's
/// numbers: the hips and the head.
/// Not tuning: a number that names it (D-390).
pub const HIPS: u32 = 4;
/// Not tuning: a number that names it (D-390).
pub const HEAD: u32 = 0;
/// And those of its legs. Not tuning: numbers that name them.
pub const THIGH: u32 = 7;
pub const SHIN: u32 = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fall_hits_the_legs_first_and_the_farther_the_harder_and_the_more() {
        let of = |levels, salt: u32| {
            let roll = |nth: u32| crate::random_u32(7, 1, salt, nth);
            lands_on(levels, (10, 30), &roll)
        };
        // A bone breaks from 25 on: one level up, as often as not.
        let broken = |levels| {
            let all = (0..400).filter(|&salt| {
                let hits = of(levels, salt);
                hits.iter().any(|&(_, hard)| hard >= 25)
            });
            all.count()
        };
        assert!((160..260).contains(&broken(1)), "{}", broken(1));
        assert!(broken(2) > 340 && broken(3) == 400);
        let heads = |levels| of(levels, 1).iter().any(|it| it.0 == Hit::Head);
        assert_eq!([1, 2, 3, 9].map(heads), [false, false, true, true]);
        assert_eq!([1, 2, 3, 9].map(|levels| of(levels, 1).len()), [2, 4, 6, 6]);
        assert!(of(0, 1).is_empty());
        // From high enough, every kind of limb there is to hit, and the feet.
        let limbs: Vec<Option<u32>> = of(9, 1).iter().map(|it| it.0.limb().0).collect();
        let kinds: std::collections::BTreeSet<&Option<u32>> = limbs.iter().collect();
        assert_eq!((limbs.len(), kinds.len()), (6, 5), "{limbs:?}");
        assert!(
            of(1, 1)
                .iter()
                .all(|it| !matches!(it.0, Hit::Foot(_)) || it.1 < 25)
        );
    }
}
