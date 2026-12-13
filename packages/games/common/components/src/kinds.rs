//! A game's catalogue of things (D-109): each kind of thing is an entity
//! with a [`Kind`], and every thing is a [`Stack`] of some kind, one
//! thing alone a stack of one. [`Kinds`] reads the catalogue and answers
//! what kind a thing is, what it weighs and whether it stacks.

use crate::{Kind, Stack};
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;

/// The kinds of things, by number: each kind's entity and its Kind.
#[derive(Clone, Debug, Default)]
pub struct Kinds {
    by_number: BTreeMap<u32, (u32, Kind)>,
}

impl Kinds {
    /// Reads the catalogue from the Kind column; of two entities of one
    /// number, the one in the lower slot.
    #[must_use]
    pub fn new(kinds: ColumnRef<'_>) -> Self {
        let mut by_number = BTreeMap::new();
        for (&slot, words) in kinds.slots.iter().zip(kinds.values.chunks(Kind::WORDS)) {
            let kind = Kind::read(words);
            by_number.entry(kind.number).or_insert((slot, kind));
        }
        Self { by_number }
    }

    /// The entity of the kind numbered `number`, and its Kind.
    #[must_use]
    pub fn get(&self, number: u32) -> Option<(u32, Kind)> {
        self.by_number.get(&number).copied()
    }

    /// Whether things of the kind numbered `number` stack: those of a kind
    /// with no entity do.
    #[must_use]
    pub fn stacks(&self, number: u32) -> bool {
        self.get(number).is_none_or(|(_, kind)| kind.stacks)
    }

    /// What one thing of the kind numbered `number` weighs.
    #[must_use]
    pub fn each(&self, number: u32) -> u64 {
        self.get(number)
            .map_or(0, |(_, kind)| u64::from(kind.weight))
    }

    /// What the thing in `slot` weighs, without what is inside it: as many
    /// of its kind as its Stack has; nothing, if it is no Stack.
    #[must_use]
    pub fn weight(&self, stacks: ColumnRef<'_>, slot: u32) -> u64 {
        stacks.get(slot).map(Stack::read).map_or(0, |stack| {
            self.each(stack.kind).saturating_mul(u64::from(stack.count))
        })
    }

    /// The kind of the thing in `slot`, if it is a Stack.
    #[must_use]
    pub fn of(stacks: ColumnRef<'_>, slot: u32) -> Option<u32> {
        stacks.get(slot).map(|words| Stack::read(words).kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;

    #[test]
    fn a_thing_weighs_and_stacks_as_its_kind_says() {
        let kinds = SparseSet::from_parts(
            u32::try_from(Kind::WORDS).unwrap(),
            vec![10, 11, 12],
            [
                Kind {
                    number: 0,
                    weight: 10,
                    stacks: true,
                    hands: 1,
                },
                Kind {
                    number: 1,
                    weight: 100,
                    stacks: false,
                    hands: 1,
                },
                Kind {
                    number: 1,
                    weight: 7,
                    stacks: true,
                    hands: 1,
                },
            ]
            .iter()
            .flat_map(Kind::to_words)
            .collect(),
        )
        .unwrap();
        let kinds = Kinds::new(kinds.view());
        let stacks = SparseSet::from_parts(
            2,
            vec![1, 2, 3],
            [
                Stack { kind: 0, count: 5 },
                Stack { kind: 1, count: 1 },
                Stack { kind: 9, count: 4 },
            ]
            .iter()
            .flat_map(Stack::to_words)
            .collect(),
        )
        .unwrap();
        let stacks = stacks.view();
        assert_eq!(
            kinds.get(1).map(|(slot, _)| slot),
            Some(11),
            "the lower slot"
        );
        assert_eq!(
            (kinds.weight(stacks, 1), kinds.weight(stacks, 2)),
            (50, 100)
        );
        assert_eq!(kinds.weight(stacks, 3), 0, "a kind with no entity");
        assert_eq!(kinds.weight(stacks, 4), 0, "no stack");
        assert!(kinds.stacks(0) && !kinds.stacks(1) && kinds.stacks(9));
        assert_eq!(
            (Kinds::of(stacks, 2), Kinds::of(stacks, 4)),
            (Some(1), None)
        );
    }
}
