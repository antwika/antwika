//! What the dug tiles bear (D-518): the roof over each hangs between what
//! holds it up, the rock, the walls and the pillars nearest it, and the
//! farther those are, and the more lies on it, the harder it presses. Past
//! what it bears, it may come down.

use super::*;
use crate::content::kinds::{GNEISS_PILLAR, MARBLE_PILLAR};

/// The kinds that hold a roof up where one stands.
pub const PILLARS: [u32; 2] = [GNEISS_PILLAR, MARBLE_PILLAR];

antwika_abi::reads! {
    /// The components `strain` reads.
    pub struct StrainReads {
        known: crate::Known,
        chunk: crate::Chunk,
        hollow: crate::Hollow,
        tile: crate::Tile,
        wall: crate::Wall,
        workshop: crate::Workshop,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
    }
}

antwika_abi::writes! {
    /// The components `strain` writes, and spawns.
    pub struct StrainWrites {
        strain: crate::Strain,
    }
}

/// How a roof bears, as the settings say, all in thousandths of what it
/// can: a tile more to the nearest support, `step`; `thin`, for a roof
/// that is another level's floor, with no rock over it; `works`, a
/// workshop standing on it; `ton`, a ton of things lying on it; and
/// `deep`, each level the more of rock above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bearing {
    pub step: u32,
    pub thin: u32,
    pub works: u32,
    pub ton: u32,
    pub deep: u32,
}

/// What lies on the roof of a tile: whether it is floor dug, a level up,
/// whether a workshop stands there, and the grams lying there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Above {
    pub floor: bool,
    pub works: bool,
    pub grams: u64,
}

impl Bearing {
    /// How hard it presses on a tile of level `z` whose nearest support is
    /// `far` tiles off, with `above` on its roof, in thousandths of what it
    /// bears. Beside a support, all is borne.
    pub fn strain(&self, far: u32, z: i32, above: Above) -> u32 {
        /// Not tuning: a unit numbers are counted in (D-390).
        const TON: u64 = 1_000_000;
        if far <= 1 {
            return 0;
        }
        let load = u64::from(self.ton)
            .saturating_mul(above.grams)
            .checked_div(TON)
            .unwrap_or(0);
        let levels = u32::try_from(z.saturating_sub(1)).unwrap_or(0);
        [
            far.saturating_mul(self.step),
            levels.saturating_mul(self.deep),
            u32::from(above.floor).saturating_mul(self.thin),
            u32::from(above.works).saturating_mul(self.works),
            u32::try_from(load).unwrap_or(u32::MAX),
        ]
        .into_iter()
        .fold(0, u32::saturating_add)
    }
}

/// What a roof bears, in thousandths of itself.
/// Not tuning: a unit numbers are counted in (D-390).
pub const BORNE: u32 = 1000;

/// How far a support is looked for, in tiles.
/// Not tuning: past it, every roof is past what it bears (D-390).
pub const LOOKED: i32 = 9;

/// How far `at` is from the nearest tile that `holds` its roof up, of
/// those within [`LOOKED`], a step to any side or corner; [`LOOKED`] and
/// one, with none.
pub fn far_from((x, y, z): Spot, holds: impl Fn(Spot) -> bool) -> u32 {
    let ring = |far: i32| {
        (far.saturating_neg()..=far)
            .flat_map(move |by| (far.saturating_neg()..=far).map(move |on| (on, by)))
            .filter(move |&(on, by)| on.abs().max(by.abs()) == far)
    };
    (0..=LOOKED)
        .find(|&far| {
            ring(far).any(|(on, by)| holds((x.saturating_add(on), y.saturating_add(by), z)))
        })
        .and_then(|far| u32::try_from(far).ok())
        .unwrap_or(LOOKED.unsigned_abs().saturating_add(1))
}

/// The thousandths of what a roof bears that one step of the byte it is
/// kept as is.
/// Not tuning: how finely it is kept (D-390).
pub const GRAIN: u32 = 16;

/// The byte `strain` is kept as.
pub fn kept(strain: u32) -> u32 {
    let steps = i64::from(strain).checked_div(i64::from(GRAIN)).unwrap_or(0);
    appeal::byte(steps.saturating_mul(1000), 1)
}

/// How hard it presses on `at`, as `words`, the Strain of its chunk, has
/// it, in thousandths of what it bears; none where nothing is known.
pub fn on(words: &[u32], at: Spot) -> Option<u32> {
    let steps = u32::try_from(appeal::at(words, at)?).unwrap_or(0);
    Some(steps.saturating_mul(GRAIN))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEARING: Bearing = Bearing {
        step: 200,
        thin: 100,
        works: 150,
        ton: 200,
        deep: 20,
    };

    #[test]
    fn a_roof_presses_the_harder_the_farther_its_support_and_the_more_is_on_it() {
        let bare = Above::default();
        assert_eq!(BEARING.strain(1, 1, bare), 0, "beside a wall");
        assert_eq!(BEARING.strain(2, 1, bare), 400);
        assert_eq!(BEARING.strain(4, 3, bare), 840, "two levels deeper");
        let laden = Above {
            floor: true,
            works: true,
            grams: 500_000,
        };
        assert_eq!(BEARING.strain(4, 1, laden), 1150);
    }

    #[test]
    fn the_nearest_support_is_found_round_about() {
        assert_eq!(far_from((0, 0, 1), |at| at == (0, 0, 1)), 0);
        assert_eq!(far_from((0, 0, 1), |at| at == (3, 2, 1)), 3);
        assert_eq!(far_from((0, 0, 1), |_| false), 10);
    }

    #[test]
    fn a_strain_is_kept_a_byte_a_tile() {
        let mut words = vec![0; Strain::WORDS];
        let (word, up) = appeal::cell((5, 6, 1));
        words[word] = kept(1200) << up;
        assert_eq!(on(&words, (5, 6, 1)), Some(1200));
        assert_eq!(on(&words, (6, 6, 1)), None);
        assert_eq!(kept(0), 128);
    }
}
