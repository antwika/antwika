//! What one subject has to do with the last (D-684): the channel goes on to one that
//! was in what just happened, to its kin, a friend or a foe of it, or to one close by,
//! sooner than to somebody else far off; and says which it is.

use super::{Director, Eyes};
use crate::sheet::{column, word};
use antwika_domain::entity::Entity;
use std::collections::{BTreeMap, BTreeSet};

/// How near one must be to be by the last, in tiles; and how much one must feel for
/// another for that to be a reason to go from the one to the other.
const NEAR: f32 = 14.0;
const FELT: i32 = 250;

/// What one has to do with the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bond {
    /// It was in what just happened.
    Too,
    Kin,
    Dear,
    Foe,
    Near,
    /// On the same level, and no more.
    Here,
    Far,
}

impl Bond {
    /// What that is worth when it is picked whom to go on to, as a story's weight.
    pub(super) fn worth(self) -> i32 {
        match self {
            Self::Too => 26,
            Self::Kin | Self::Foe => 16,
            Self::Dear => 14,
            Self::Near => 12,
            Self::Here => 2,
            Self::Far => -24,
        }
    }
}

/// Those the last has to do with, and where it was.
pub(super) struct Bonds {
    last: (Entity, Entity),
    kin: BTreeSet<u32>,
    felt: BTreeMap<u32, i32>,
    at: Option<((f32, f32), i32)>,
}

impl Bonds {
    /// What `who`, at something with `other`, `at` a place, has to do with it.
    pub(super) fn of(&self, (who, other): (Entity, Entity), at: ((f32, f32), i32)) -> Bond {
        let (last, with) = self.last;
        let is = |one: Entity, two: Entity| one != Entity::NONE && one == two;
        let felt = self.felt.get(&who.slot).copied().unwrap_or(0);
        let far = |from: (f32, f32)| (at.0.0 - from.0).hypot(at.0.1 - from.1);
        if is(who, with) || is(other, last) || is(other, with) || is(who, last) {
            Bond::Too
        } else if self.kin.contains(&who.slot) {
            Bond::Kin
        } else if felt <= -FELT {
            Bond::Foe
        } else if felt >= FELT {
            Bond::Dear
        } else {
            match self.at.filter(|it| it.1 == at.1) {
                Some((from, _)) if far(from) < NEAR => Bond::Near,
                Some(_) => Bond::Here,
                None => Bond::Far,
            }
        }
    }
}

impl Director {
    /// Those whom it was with last has to do with.
    pub(super) fn bonds(&self, eyes: &Eyes<'_>) -> Bonds {
        let last = self.last.0;
        let get = |component: &str, row: u32, field: &str| word(eyes.world, component, row, field);
        let people = eyes.cast.people.iter().filter(|_| last != Entity::NONE);
        let (mut kin, mut felt) = (BTreeSet::new(), BTreeMap::new());
        for people in people {
            let (component, parent, child) = &people.kin;
            for (row, by) in column(eyes.world, component, parent) {
                let of = get(component, row, child).unwrap_or(by);
                kin.extend((by == last.slot).then_some(of));
                kin.extend((of == last.slot).then_some(by));
            }
            let (component, from, to, warmth) = &people.ties;
            for (row, by) in column(eyes.world, component, from) {
                let much = get(component, row, warmth).unwrap_or(0).cast_signed();
                let whom = get(component, row, to).filter(|_| by == last.slot);
                felt.extend(whom.map(|whom| (whom, much)));
            }
        }
        Bonds {
            last: self.last,
            kin,
            felt,
            at: self.camera.map(|(camera, level)| (camera.center, level)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_one_has_to_do_with_the_last_is_what_is_closest_to_it() {
        let who = |slot| Entity::new(slot, 0);
        let none = Entity::NONE;
        let bonds = Bonds {
            last: (who(1), who(2)),
            kin: BTreeSet::from([3]),
            felt: BTreeMap::from([(3, 900), (4, -400), (5, 400), (6, 20)]),
            at: Some(((10.0, 10.0), 2)),
        };
        let of = |slot, other, x, level| bonds.of((who(slot), other), ((x, 10.0), level));
        assert_eq!(of(2, none, 99.0, 9), Bond::Too);
        assert_eq!(of(7, who(1), 99.0, 9), Bond::Too);
        assert_eq!(of(3, none, 99.0, 9), Bond::Kin);
        assert_eq!(of(4, none, 99.0, 9), Bond::Foe);
        assert_eq!(of(5, none, 99.0, 9), Bond::Dear);
        assert_eq!(of(6, none, 15.0, 2), Bond::Near);
        assert_eq!(of(6, none, 45.0, 2), Bond::Here);
        assert_eq!(of(6, none, 10.0, 3), Bond::Far);
        // The closer it is, the more that is worth.
        let all = [
            Bond::Too,
            Bond::Kin,
            Bond::Dear,
            Bond::Near,
            Bond::Here,
            Bond::Far,
        ];
        assert!(all.windows(2).all(|it| it[0].worth() > it[1].worth()));
    }
}
