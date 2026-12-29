//! What the dwarves think (D-527): now and then each has a thought, in its
//! own words, of whatever weighs on it most: a need, what just happened to
//! it, who is near, what it is at, or where it stands. Nothing decides from
//! them: they are for whoever watches over it to read.

use super::*;
use crate::content::THOUGHTS_WEIGH;

antwika_abi::reads! {
    /// The components `muse` reads.
    pub struct MuseReads {
        dwarf: crate::Mind,
        species: crate::Species,
        trader: crate::Trader,
        walker: crate::Walker,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        energy: crate::Energy,
        water: crate::Water,
        rest: crate::Rest,
        chatter: crate::Chatter,
        leisure: crate::Leisure,
        mood: crate::Mood,
        youth: crate::Youth,
        age: crate::Age,
        nature: crate::Nature,
        account: crate::Account,
        barter: crate::Barter,
        venture: crate::Venture,
        wound: crate::Wound,
        regard: crate::Regard,
        kin: crate::Kin,
        note: crate::Note,
        appeal: crate::Appeal,
        smell: crate::Smell,
        torch: crate::Torch,
        light: crate::Light,
        tile: crate::Tile,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        garb: crate::Garb,
        wear: crate::Wear,
        wears: crate::Wears,
        loss: crate::Loss,
        buried: crate::Buried,
    }
}

antwika_abi::writes! {
    /// The components `muse` writes, and spawns.
    pub struct MuseWrites {
        musing: crate::Musing,
    }
}

/// How many ways there are to put each thought.
/// Not tuning: as many as `thoughts.ron` says for each (D-390).
pub const WAYS: u32 = 3;

/// The thought that comes of those on its mind, each its number and what it
/// is about: the one that weighs most, up to as much again by the draw
/// `roll`, a little less each time it was thought of `lately`, so that no
/// one thing is thought of without end. Its number, what about, and which
/// way to put it.
pub fn thought(
    mind: &[(u32, Entity)],
    lately: &[u32],
    roll: impl Fn(u32) -> u32,
) -> Option<(u32, Entity, u32)> {
    let weighs = |number: u32| {
        let weight = usize::try_from(number)
            .ok()
            .and_then(|at| THOUGHTS_WEIGH.get(at))
            .copied()
            .unwrap_or(0);
        let again = lately.iter().filter(|&&had| had == number).count();
        let again = u32::try_from(again).unwrap_or(u32::MAX).saturating_add(1);
        let whim = roll(number).checked_rem(weight.max(1)).unwrap_or(0);
        weight
            .saturating_add(whim)
            .checked_div(again.saturating_mul(again))
            .unwrap_or(0)
    };
    mind.iter()
        .map(|&(number, about)| (weighs(number), number, about))
        .max_by_key(|&(weight, number, _)| (weight, std::cmp::Reverse(number)))
        .map(|(_, number, about)| {
            let way = roll(number.wrapping_add(1000)).checked_rem(WAYS);
            (number, about, way.unwrap_or(0))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::thoughts;

    #[test]
    fn the_weightiest_thing_comes_to_mind_first_and_then_another() {
        let none = Entity::NONE;
        let mind = [
            (thoughts::IDLE, none),
            (thoughts::PAIN, none),
            (thoughts::DARK, none),
        ];
        let still = |_: u32| 0;
        assert_eq!(thought(&mind, &[], still), Some((thoughts::PAIN, none, 0)));
        let lately = [thoughts::PAIN];
        assert_eq!(thought(&mind, &lately, still).unwrap().0, thoughts::DARK);
        assert_eq!(thought(&[], &[], still), None);
        assert_eq!(
            THOUGHTS_WEIGH.len(),
            usize::try_from(thoughts::IDLE).unwrap() + 1
        );
    }
}
