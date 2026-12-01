//! A generational entity reference.

use serde::{Deserialize, Serialize};

/// An entity: a slot that may be reused, and the generation that tells
/// one use of the slot from the next.
#[repr(C)]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Entity {
    /// The storage slot.
    pub slot: u32,
    /// How many times the slot has been freed before this use.
    pub generation: u32,
}

impl Entity {
    /// A reference to no entity. Its slot is never allocated.
    pub const NONE: Self = Self {
        slot: u32::MAX,
        generation: 0,
    };

    /// Builds a reference.
    #[must_use]
    pub const fn new(slot: u32, generation: u32) -> Self {
        Self { slot, generation }
    }

    /// The two words a component field stores: slot, then generation.
    #[must_use]
    pub const fn to_words(self) -> [u32; 2] {
        [self.slot, self.generation]
    }

    /// Reads the two words of a component field.
    #[must_use]
    pub const fn from_words(words: [u32; 2]) -> Self {
        Self::new(words[0], words[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip() {
        let entity = Entity::new(4, 9);
        assert_eq!(Entity::from_words(entity.to_words()), entity);
        assert_eq!(Entity::NONE.slot, u32::MAX);
        assert_eq!(Entity::default(), Entity::new(0, 0));
    }
}
