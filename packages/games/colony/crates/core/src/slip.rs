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
