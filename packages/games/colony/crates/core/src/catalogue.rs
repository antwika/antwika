//! The colony's catalogue of things (D-109): every kind of thing is an
//! entity in the world with a Kind, and what the kind does, an Edible or
//! a Digs, on the same entity; every thing is a Stack of its kind. The
//! colony names the kinds its minds must tell apart by number; for the
//! rest it asks what a kind does.

use super::*;
use crate::content::carriers;
use common_components::kinds::Kinds;

/// The kinds the colony's code names, by their names in
/// `data/content/kinds.ron`, numbered as its world's catalogue numbers
/// them (D-156).
pub use crate::content::kinds::{
    COIN, KEY, LOG, MASH, MEAL, MUSHROOM, ORE, PURSE, ROUGH_GEM, STONE, STONE_BLOCK, STOOL,
    WATERSKIN,
};

/// Whether a thing of `kind` is worn to carry things in (D-525).
pub fn carries(kind: u32) -> bool {
    [carriers::PACKS, carriers::BELTS, carriers::POCKETS]
        .iter()
        .any(|kinds| kinds.contains(&kind))
}

/// Whether a dwarf carries its water in a thing of `kind` (D-516).
pub fn is_skin(kind: u32) -> bool {
    [WATERSKIN, crate::content::kinds::WOODEN_FLASK].contains(&kind)
}

/// The catalogue as a system reads it, and the things' stacks.
pub struct Catalogue<'a> {
    pub kinds: Kinds,
    pub stacks: ColumnRef<'a>,
    pub edibles: ColumnRef<'a>,
    pub digs: ColumnRef<'a>,
}

impl<'a> Catalogue<'a> {
    /// Reads the catalogue: the Kind column, the things' Stacks, and the
    /// Edible and Digs of the kinds' entities.
    pub fn new(
        kinds: ColumnRef<'a>,
        stacks: ColumnRef<'a>,
        edibles: ColumnRef<'a>,
        digs: ColumnRef<'a>,
    ) -> Self {
        Self {
            kinds: Kinds::new(kinds),
            stacks,
            edibles,
            digs,
        }
    }

    /// The kind of the thing in `item`, if it is a Stack.
    pub fn kind(&self, item: u32) -> Option<u32> {
        Kinds::of(self.stacks, item)
    }

    /// Whether the thing in `item` is of the kind numbered `kind`.
    pub fn is(&self, item: u32, kind: u32) -> bool {
        self.kind(item) == Some(kind)
    }

    /// Whether `item` is a belt to hang a hand tool from (D-151), of
    /// whatever it is made (D-516): it holds things, but is no pack.
    pub fn is_belt(&self, item: u32) -> bool {
        self.kind(item)
            .is_some_and(|kind| carriers::BELTS.contains(&kind))
    }

    /// Whether `item` has pockets, for small things alone (D-526).
    pub fn has_pockets(&self, item: u32) -> bool {
        self.kind(item)
            .is_some_and(|kind| carriers::POCKETS.contains(&kind))
    }

    /// Whether `item`, worn, is a pack to put anything in.
    pub fn is_pack(&self, item: u32) -> bool {
        !self.is_belt(item) && !self.has_pockets(item)
    }

    /// Whether `item` is worn to carry things in, on the back, at the belt
    /// or in its pockets (D-525).
    pub fn carries(&self, item: u32) -> bool {
        self.kind(item).is_some_and(carries)
    }

    /// Whether `item` is what a dwarf carries its water in (D-112), a
    /// skin or a wooden flask (D-516).
    pub fn is_skin(&self, item: u32) -> bool {
        self.kind(item).is_some_and(is_skin)
    }

    /// How many things the stack in `item` holds, if it is of `kind`.
    pub fn count(&self, item: u32, kind: u32) -> Option<u32> {
        self.stacks
            .get(item)
            .map(Stack::read)
            .filter(|stack| stack.kind == kind)
            .map(|stack| stack.count)
    }

    /// What the kind numbered `kind` is as food, if it is food.
    pub fn food(&self, kind: u32) -> Option<Edible> {
        let (slot, _) = self.kinds.get(kind)?;
        self.edibles.get(slot).map(Edible::read)
    }

    /// Whether the thing in `item` is food.
    pub fn edible(&self, item: u32) -> bool {
        self.kind(item).and_then(|kind| self.food(kind)).is_some()
    }

    /// How fast the thing in `item` digs, if it is a pick.
    pub fn digs(&self, item: u32) -> Option<u32> {
        self.pick(self.kind(item)?)
    }

    /// How fast a pick of the kind numbered `kind` digs, if it is one.
    pub fn pick(&self, kind: u32) -> Option<u32> {
        let (slot, _) = self.kinds.get(kind)?;
        self.digs.get(slot).map(|words| Digs::read(words).speed)
    }

    /// The slot of the entity of the kind numbered `kind`, which carries
    /// what the kind does: a Worth, a Cheer, a Bed (D-120 to D-122).
    pub fn entity(&self, kind: u32) -> Option<u32> {
        self.kinds.get(kind).map(|(slot, _)| slot)
    }

    /// Whether the thing in `slot` is held in both hands (D-342).
    pub fn both_hands(&self, item: u32) -> bool {
        self.kind(item)
            .and_then(|kind| self.kinds.get(kind))
            .is_some_and(|(_, kind)| kind.hands >= 2)
    }

    /// Whether things of the kind numbered `kind` stack.
    pub fn stacks(&self, kind: u32) -> bool {
        self.kinds.stacks(kind)
    }

    /// What one thing of the kind numbered `kind` weighs.
    pub fn each(&self, kind: u32) -> u64 {
        self.kinds.each(kind)
    }

    /// What the thing in `slot` weighs, without what is inside it.
    pub fn weight(&self, slot: u32) -> u64 {
        self.kinds.weight(self.stacks, slot)
    }
}

#[cfg(test)]
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;
    use antwika_test_kit::column;

    /// The columns a catalogue reads: kinds, things' stacks, and the
    /// kinds' Edible and Digs, each by slot.
    fn columns(
        kinds: &[(u32, Kind)],
        stacks: &[(u32, Stack)],
        edibles: &[(u32, Edible)],
        digs: &[(u32, Digs)],
    ) -> [SparseSet; 4] {
        fn set<T>(words: usize, entries: &[(u32, T)], to_words: fn(&T) -> Vec<u32>) -> SparseSet {
            let values: Vec<(u32, Vec<u32>)> = entries
                .iter()
                .map(|(slot, value)| (*slot, to_words(value)))
                .collect();
            let pairs: Vec<(u32, &[u32])> = values
                .iter()
                .map(|(slot, words)| (*slot, words.as_slice()))
                .collect();
            column(words as u32, &pairs)
        }
        [
            set(Kind::WORDS, kinds, Kind::to_words),
            set(Stack::WORDS, stacks, Stack::to_words),
            set(Edible::WORDS, edibles, Edible::to_words),
            set(Digs::WORDS, digs, Digs::to_words),
        ]
    }

    fn read(columns: &[SparseSet; 4]) -> Catalogue<'_> {
        let [kinds, stacks, edibles, digs] = columns;
        Catalogue::new(kinds.view(), stacks.view(), edibles.view(), digs.view())
    }

    fn kind(number: u32, weight: u32) -> Kind {
        Kind {
            number,
            weight,
            stacks: true,
            hands: 1,
        }
    }

    fn one(kind: u32) -> Stack {
        Stack { kind, count: 1 }
    }

    #[test]
    fn a_thing_is_of_the_kind_its_stack_names() {
        let columns = columns(&[], &[(1, one(COIN))], &[], &[]);
        let catalogue = read(&columns);
        assert!(catalogue.is(1, COIN));
        assert!(!catalogue.is(2, COIN), "no thing");
    }

    #[test]
    fn a_stack_is_counted_only_as_its_own_kind() {
        let five = Stack {
            kind: COIN,
            count: 5,
        };
        let columns = columns(&[], &[(1, five)], &[], &[]);
        let catalogue = read(&columns);
        assert_eq!(catalogue.count(1, COIN), Some(5));
        assert_eq!(catalogue.count(1, MEAL), None);
    }

    #[test]
    fn a_kind_in_the_catalogue_with_an_edible_is_food() {
        let food = Edible { energy: 1, grow: 0 };
        let columns = columns(&[(20, kind(MUSHROOM, 0))], &[], &[(20, food)], &[]);
        let catalogue = read(&columns);
        assert_eq!(catalogue.food(MUSHROOM), Some(food));
        assert_eq!(catalogue.food(MEAL), None, "not in the catalogue");
    }

    #[test]
    fn a_thing_is_edible_if_its_kind_is_food() {
        let columns = columns(
            &[(20, kind(MUSHROOM, 0)), (21, kind(COIN, 0))],
            &[(1, one(MUSHROOM)), (2, one(COIN))],
            &[(20, Edible::default())],
            &[],
        );
        let catalogue = read(&columns);
        assert!(catalogue.edible(1));
        assert!(!catalogue.edible(2), "not food");
        assert!(!catalogue.edible(3), "no thing");
    }

    #[test]
    fn a_thing_digs_as_fast_as_its_kind_if_that_is_a_pick() {
        let columns = columns(
            &[(20, kind(2, 0)), (21, kind(COIN, 0))],
            &[(1, one(2)), (2, one(COIN))],
            &[],
            &[(20, Digs { speed: 100 })],
        );
        let catalogue = read(&columns);
        assert_eq!(catalogue.digs(1), Some(100));
        assert_eq!(catalogue.digs(2), None, "no pick");
        assert_eq!(catalogue.digs(3), None, "no thing");
    }

    #[test]
    fn a_stack_weighs_one_of_its_kind_times_its_count() {
        let five = Stack {
            kind: COIN,
            count: 5,
        };
        let pick = Kind {
            hands: 2,
            ..kind(2, 0)
        };
        let columns = columns(
            &[(20, kind(COIN, 10)), (21, pick)],
            &[(1, five), (2, one(2))],
            &[],
            &[],
        );
        let catalogue = read(&columns);
        assert_eq!((catalogue.each(COIN), catalogue.weight(1)), (10, 50));
        // D-342: a pick is held in both hands, coins and nothing are not.
        assert_eq!(
            [1, 2, 3].map(|item| catalogue.both_hands(item)),
            [false, true, false]
        );
    }
}
