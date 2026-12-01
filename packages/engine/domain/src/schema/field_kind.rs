//! The kinds of field a component may have.

use serde::{Deserialize, Serialize};

/// A field's kind. Every kind is one 32-bit word, except an entity
/// reference, which is two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FieldKind {
    /// An unsigned 32-bit integer.
    U32,
    /// A signed 32-bit integer.
    I32,
    /// A Q16.16 fixed-point number.
    Fx,
    /// `0` or `1`.
    Bool,
    /// An entity reference: slot, then generation.
    Entity,
}

impl FieldKind {
    /// How many 32-bit words the field takes.
    #[must_use]
    pub const fn words(self) -> u32 {
        match self {
            Self::Entity => 2,
            Self::U32 | Self::I32 | Self::Fx | Self::Bool => 1,
        }
    }

    /// The number written to snapshots and hashed.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::U32 => 0,
            Self::I32 => 1,
            Self::Fx => 2,
            Self::Bool => 3,
            Self::Entity => 4,
        }
    }

    /// The kind a snapshot code stands for.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::U32),
            1 => Some(Self::I32),
            2 => Some(Self::Fx),
            3 => Some(Self::Bool),
            4 => Some(Self::Entity),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for kind in [
            FieldKind::U32,
            FieldKind::I32,
            FieldKind::Fx,
            FieldKind::Bool,
            FieldKind::Entity,
        ] {
            assert_eq!(FieldKind::from_code(kind.code()), Some(kind));
        }
        assert_eq!(FieldKind::from_code(99), None);
        assert_eq!(FieldKind::Entity.words(), 2);
        assert_eq!(FieldKind::Bool.words(), 1);
    }
}
