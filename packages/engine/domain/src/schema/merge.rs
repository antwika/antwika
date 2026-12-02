//! How the contributions of several systems to one field combine (D-71).

use super::FieldKind;
use serde::{Deserialize, Serialize};

/// A merged field's rule. Each combines contributions the same way in
/// any order, so systems may contribute in parallel and on the GPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Merge {
    /// The sum, added up exactly and limited to the field's range at the
    /// end.
    Sum,
    /// The smallest contribution.
    Min,
    /// The largest contribution.
    Max,
    /// Whether any contribution is true.
    Any,
    /// Whether every contribution is true.
    All,
}

impl Merge {
    /// The number written to snapshots and hashed, never 0.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Sum => 1,
            Self::Min => 2,
            Self::Max => 3,
            Self::Any => 4,
            Self::All => 5,
        }
    }

    /// The rule a code stands for.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Sum),
            2 => Some(Self::Min),
            3 => Some(Self::Max),
            4 => Some(Self::Any),
            5 => Some(Self::All),
            _ => None,
        }
    }

    /// Whether the rule fits a kind: numbers sum, take the least or the
    /// most; booleans any or all; entity references do not merge.
    #[must_use]
    pub const fn fits(self, kind: FieldKind) -> bool {
        matches!(
            (self, kind),
            (
                Self::Sum | Self::Min | Self::Max,
                FieldKind::U32 | FieldKind::I32 | FieldKind::Fx
            ) | (Self::Any | Self::All, FieldKind::Bool)
        )
    }

    /// The value that changes nothing: what a field holds before any
    /// contribution.
    #[must_use]
    pub const fn identity(self, kind: FieldKind) -> u32 {
        let signed = !matches!(kind, FieldKind::U32);
        match self {
            Self::Sum | Self::Any => 0,
            Self::All => 1,
            Self::Min if signed => i32::MAX.cast_unsigned(),
            Self::Min => u32::MAX,
            Self::Max if signed => i32::MIN.cast_unsigned(),
            Self::Max => 0,
        }
    }

    /// Two contributions combined; a sum saturates at the field's range.
    #[must_use]
    pub fn combine(self, kind: FieldKind, a: u32, b: u32) -> u32 {
        self.total(kind, [a, b])
    }

    /// Every contribution combined; a sum is added up exactly, then
    /// limited to the field's range.
    #[must_use]
    pub fn total(self, kind: FieldKind, values: impl IntoIterator<Item = u32>) -> u32 {
        let signed = !matches!(kind, FieldKind::U32);
        let number = |value: u32| {
            if signed {
                i64::from(value.cast_signed())
            } else {
                i64::from(value)
            }
        };
        let values = values.into_iter();
        match self {
            Self::Sum => {
                let sum = values.fold(0i64, |sum, value| sum.saturating_add(number(value)));
                limit(sum, signed)
            }
            Self::Min => values
                .map(number)
                .min()
                .map_or(self.identity(kind), |least| limit(least, signed)),
            Self::Max => values
                .map(number)
                .max()
                .map_or(self.identity(kind), |most| limit(most, signed)),
            Self::Any => u32::from(values.into_iter().any(|value| value != 0)),
            Self::All => u32::from(values.into_iter().all(|value| value != 0)),
        }
    }

    /// How a word of a merged field is told to a kernel's host: the rule
    /// in the low byte, the field's kind above it; 0 for a word that is
    /// not merged.
    #[must_use]
    pub const fn word_code(merge: Option<Self>, kind: FieldKind) -> u32 {
        match merge {
            Some(merge) => merge.code() | (kind.code() << 8),
            None => 0,
        }
    }

    /// The rule and kind of a word code; `None` for 0 or a bad code.
    #[must_use]
    pub const fn from_word_code(code: u32) -> Option<(Self, FieldKind)> {
        match (
            Self::from_code(code & 0xff),
            FieldKind::from_code(code >> 8),
        ) {
            (Some(merge), Some(kind)) => Some((merge, kind)),
            _ => None,
        }
    }
}

/// A sum, added up wider than a word, limited to a kind's range.
#[must_use]
pub fn limited(kind: FieldKind, sum: i64) -> u32 {
    limit(sum, !matches!(kind, FieldKind::U32))
}

/// A whole number limited to a field's range, as a word.
fn limit(value: i64, signed: bool) -> u32 {
    if signed {
        let clamped = value.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        i32::try_from(clamped).unwrap_or(0).cast_unsigned()
    } else {
        u32::try_from(value.clamp(0, i64::from(u32::MAX))).unwrap_or(0)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    const ALL: [Merge; 5] = [Merge::Sum, Merge::Min, Merge::Max, Merge::Any, Merge::All];

    #[test]
    fn codes_round_trip_and_rules_fit_their_kinds() {
        for merge in ALL {
            assert_eq!(Merge::from_code(merge.code()), Some(merge));
            let kind = if merge.fits(FieldKind::Bool) {
                FieldKind::Bool
            } else {
                FieldKind::Fx
            };
            let code = Merge::word_code(Some(merge), kind);
            assert_eq!(Merge::from_word_code(code), Some((merge, kind)));
            // The identity changes nothing.
            assert_eq!(merge.combine(kind, merge.identity(kind), 1), 1);
        }
        assert_eq!(Merge::from_code(0), None);
        assert_eq!(Merge::word_code(None, FieldKind::U32), 0);
        assert_eq!(Merge::from_word_code(0), None);
        assert!(!Merge::Sum.fits(FieldKind::Bool) && !Merge::Any.fits(FieldKind::Entity));
        assert!(!Merge::Max.fits(FieldKind::Entity));
    }

    #[test]
    fn sums_add_up_exactly_then_limit_and_extremes_compare_by_kind() {
        let signed = |values: &[i32]| values.iter().map(|v| v.cast_unsigned()).collect::<Vec<_>>();
        // Past the top and back: exact, so the order does not matter.
        let sum = Merge::Sum.total(FieldKind::I32, signed(&[i32::MAX, 5, -10]));
        assert_eq!(sum.cast_signed(), i32::MAX - 5);
        assert_eq!(
            Merge::Sum
                .total(FieldKind::I32, signed(&[i32::MIN, -1]))
                .cast_signed(),
            i32::MIN
        );
        assert_eq!(Merge::Sum.total(FieldKind::U32, [u32::MAX, 1]), u32::MAX);
        assert_eq!(
            Merge::Min
                .total(FieldKind::I32, signed(&[3, -2]))
                .cast_signed(),
            -2
        );
        assert_eq!(Merge::Max.total(FieldKind::U32, [3, u32::MAX]), u32::MAX);
        assert_eq!(Merge::Min.total(FieldKind::U32, []), u32::MAX);
        assert_eq!(
            Merge::Max.total(FieldKind::Fx, []),
            i32::MIN.cast_unsigned()
        );
        assert_eq!(Merge::Any.total(FieldKind::Bool, [0, 1]), 1);
        assert_eq!(Merge::All.total(FieldKind::Bool, [1, 0]), 0);
        assert_eq!(Merge::All.identity(FieldKind::Bool), 1);
        assert_eq!(Merge::Min.identity(FieldKind::U32), u32::MAX);
        assert_eq!(limited(FieldKind::U32, -1), 0);
        assert_eq!(limited(FieldKind::Fx, i64::MAX), i32::MAX.cast_unsigned());
    }
}
