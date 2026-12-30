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
        temper: crate::Temper,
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

/// How hard one is: by what it cares, kind, neither, or hard, as its hopes
/// are put (D-553).
pub fn hardness(care: u32) -> u32 {
    match care {
        600.. => 0,
        300..=599 => 1,
        _ => 2,
    }
}

/// What lies between a dwarf and whom it thinks of, and beyond that (D-553).
#[derive(Clone, Copy, Debug)]
pub struct Between {
    pub regard: Regard,
    /// The friend whose side it took against that one, if it still lives.
    pub sided: Option<Entity>,
    /// One dead that both of them mourn.
    pub lost: Option<Entity>,
}

/// All that may lie behind the thought `number` of one that `between` is of,
/// from what was done and what was once felt: each the number of a past, and
/// whom that names, if any. `fond` and `hated` are as `feel` has them.
pub fn behind(number: u32, between: &Between, (fond, hated): (i32, i32)) -> Vec<(u32, Entity)> {
    use crate::content::{pasts, thoughts};
    use common_components::chronicle;
    let regard = &between.regard;
    let mut found: Vec<(u32, Entity)> = Vec::new();
    let mut so = |holds: bool, past: u32| found.extend(holds.then_some((past, Entity::NONE)));
    match number {
        thoughts::FOE | thoughts::QUARREL => {
            so(regard.best >= fond, pasts::TURNED);
            so(regard.bad >= 3, pasts::FEUD);
            so(regard.last == chronicle::STOLE, pasts::ROBBED);
            so(regard.last == chronicle::SHOVED, pasts::SHOVED);
            let row = regard.last == chronicle::ARGUED && number == thoughts::FOE;
            so(row, pasts::ROW);
            found.extend(between.sided.map(|friend| (pasts::SIDED, friend)));
        }
        thoughts::FRIEND | thoughts::MISSES | thoughts::NEW_FRIEND => {
            so(regard.worst <= hated, pasts::MADE_UP);
            so(regard.last == chronicle::FED, pasts::FED);
            let old = regard.good >= 3 || regard.warmth >= fond.saturating_mul(7);
            so(old && number != thoughts::NEW_FRIEND, pasts::OLD_FRIENDS);
            found.extend(between.lost.map(|lost| (pasts::SAME_LOSS, lost)));
        }
        thoughts::GRIEF | thoughts::MOURNS | thoughts::UNBURIED | thoughts::MISSING => {
            let quarrelled = regard.last == chronicle::ARGUED || regard.warmth < 0;
            so(quarrelled, pasts::DEAD_ROW);
            so(regard.warmth >= fond.saturating_mul(3), pasts::DEAD_FRIEND);
        }
        _ => {}
    }
    found
}

/// The hope that goes with the thought `number`, if one does.
pub fn before(number: u32) -> Option<u32> {
    use crate::content::{hopes, thoughts as t};
    Some(match number {
        t::FOE | t::QUARREL => hopes::FOE,
        t::FRIEND | t::NEW_FRIEND => hopes::FRIEND,
        t::MISSES => hopes::MISSES,
        t::PARENT | t::NEWBORN => hopes::CHILD,
        t::GRIEF | t::MOURNS => hopes::GRAVE,
        t::UNBURIED | t::MISSING => hopes::BURY,
        t::THIRSTY | t::HUNGRY | t::TIRED => hopes::NEED,
        t::LONELY | t::BORED => hopes::COMPANY,
        t::PAIN | t::AILING | t::SLIPPED | t::CAVE_IN => hopes::BODY,
        t::UNPAID | t::WISHES => hopes::COIN,
        t::NO_PICK | t::WORE_OUT | t::WORN_OUT => hopes::TOOL,
        t::BUILT | t::BUILDING | t::DRAFTING | t::OWN_IDEA | t::BEAUTY | t::CONTENT => hopes::BUILD,
        t::OLD => hopes::YEARS,
        t::ROBBED => hopes::THEFT,
        t::DARK => hopes::DARK,
        t::MISERABLE => hopes::DESPAIR,
        t::CHILD => hopes::YOUNG,
        t::CRAFTING | t::LIKES_WORK | t::DRESSED => hopes::CRAFT,
        _ => return None,
    })
}

/// One of the ways of putting the past or the hope numbered `number`, as a
/// thought keeps it: 0 is none.
pub fn put(number: u32, way: u32) -> u32 {
    number
        .saturating_mul(WAYS)
        .saturating_add(way.min(WAYS.saturating_sub(1)))
        .saturating_add(1)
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

    #[test]
    fn what_lies_behind_a_thought_is_what_was_done_and_what_was_felt() {
        use crate::content::pasts;
        use common_components::chronicle;
        let friend = Entity::new(9, 0);
        let of = |number: u32, regard: Regard, other: Option<Entity>| {
            let between = Between {
                regard,
                sided: other,
                lost: other,
            };
            let found = behind(number, &between, (100, -400));
            found.into_iter().map(|(past, _)| past).collect::<Vec<_>>()
        };
        let felt = |warmth: i32, last: u32| Regard {
            warmth,
            last,
            ..Regard::default()
        };
        let foe = thoughts::FOE;
        assert_eq!(of(foe, felt(-500, chronicle::ARGUED), None), [pasts::ROW]);
        assert_eq!(of(foe, felt(-500, chronicle::STOLE), None), [pasts::ROBBED]);
        let old = Regard {
            best: 200,
            bad: 4,
            ..felt(-500, chronicle::SHOVED)
        };
        assert_eq!(
            of(foe, old, Some(friend)),
            [pasts::TURNED, pasts::FEUD, pasts::SHOVED, pasts::SIDED]
        );
        let made_up = Regard {
            worst: -600,
            good: 3,
            ..felt(300, chronicle::FED)
        };
        assert_eq!(
            of(thoughts::FRIEND, made_up, Some(friend)),
            [
                pasts::MADE_UP,
                pasts::FED,
                pasts::OLD_FRIENDS,
                pasts::SAME_LOSS
            ]
        );
        let mourns = thoughts::MOURNS;
        assert_eq!(of(mourns, felt(400, 0), None), [pasts::DEAD_FRIEND]);
        assert_eq!(of(mourns, felt(-40, 0), None), [pasts::DEAD_ROW]);
        assert!(of(thoughts::IDLE, felt(400, 0), None).is_empty());
    }

    #[test]
    fn a_hope_is_put_as_kindly_as_one_is() {
        assert_eq!([700, 400, 100].map(hardness), [0, 1, 2]);
        let hoped = (0..=thoughts::IDLE).filter_map(before);
        let hoped: BTreeSet<u32> = hoped.collect();
        assert_eq!(hoped.len(), 18, "each hope goes with some thought");
        assert_eq!(before(thoughts::IDLE), None);
        assert_eq!((put(0, 0), put(2, 7)), (1, 9));
    }
}
