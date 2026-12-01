//! Q16.16 fixed point in an `i32`, saturating on overflow (D-28).

use serde::{Deserialize, Serialize};

/// A Q16.16 fixed-point number: 16 integer bits and 16 fractional bits
/// in an `i32`. Every operation saturates at [`Fx::MIN`] and [`Fx::MAX`],
/// and division rounds toward zero.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Fx(i32);

const SHIFT: u32 = 16;

impl Fx {
    /// Zero.
    pub const ZERO: Self = Self(0);
    /// One.
    pub const ONE: Self = Self(1 << SHIFT);
    /// The largest value, just under 32,768.
    pub const MAX: Self = Self(i32::MAX);
    /// The smallest value, −32,768.
    pub const MIN: Self = Self(i32::MIN);

    /// Builds a value from its raw bits.
    #[must_use]
    pub const fn from_bits(bits: i32) -> Self {
        Self(bits)
    }

    /// The raw bits, as stored in state.
    #[must_use]
    pub const fn to_bits(self) -> i32 {
        self.0
    }

    /// A whole number, saturating outside ±32,768.
    #[must_use]
    pub fn from_int(value: i32) -> Self {
        clamp(i64::from(value).wrapping_shl(SHIFT))
    }

    /// The whole part, rounded toward negative infinity.
    #[must_use]
    pub const fn floor(self) -> i32 {
        self.0.wrapping_shr(SHIFT)
    }

    /// `self + other`, saturating.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// `self - other`, saturating.
    #[must_use]
    pub const fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }

    /// `self * other`, rounded toward negative infinity, saturating.
    #[must_use]
    pub fn saturating_mul(self, other: Self) -> Self {
        clamp(
            i64::from(self.0)
                .saturating_mul(i64::from(other.0))
                .wrapping_shr(SHIFT),
        )
    }

    /// `self / other`, rounded toward zero, or `None` when `other` is zero.
    #[must_use]
    pub fn checked_div(self, other: Self) -> Option<Self> {
        i64::from(self.0)
            .wrapping_shl(SHIFT)
            .checked_div(i64::from(other.0))
            .map(clamp)
    }

    /// `self / other`, saturating. Dividing by zero gives [`Fx::MAX`] for a
    /// positive dividend, [`Fx::MIN`] for a negative one, and zero for zero.
    #[must_use]
    pub fn saturating_div(self, other: Self) -> Self {
        self.checked_div(other).unwrap_or(match self.0.signum() {
            1 => Self::MAX,
            -1 => Self::MIN,
            _ => Self::ZERO,
        })
    }

    /// `-self`, saturating.
    #[must_use]
    pub const fn saturating_neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

fn clamp(value: i64) -> Fx {
    Fx(i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn whole_numbers_round_trip() {
        assert_eq!(Fx::from_int(3).floor(), 3);
        assert_eq!(Fx::from_int(-3).floor(), -3);
        assert_eq!(Fx::from_int(1), Fx::ONE);
        assert_eq!(Fx::from_bits(5).to_bits(), 5);
    }

    #[test]
    fn whole_numbers_saturate() {
        assert_eq!(Fx::from_int(40_000), Fx::MAX);
        assert_eq!(Fx::from_int(-40_000), Fx::MIN);
    }

    #[test]
    fn floor_rounds_down() {
        let half = Fx::from_bits(1 << 15);
        assert_eq!(half.floor(), 0);
        assert_eq!(half.saturating_neg().floor(), -1);
    }

    #[test]
    fn arithmetic() {
        let two = Fx::from_int(2);
        let three = Fx::from_int(3);
        assert_eq!(two.saturating_add(three), Fx::from_int(5));
        assert_eq!(two.saturating_sub(three), Fx::from_int(-1));
        assert_eq!(two.saturating_mul(three), Fx::from_int(6));
        assert_eq!(Fx::from_int(6).checked_div(three), Some(two));
        assert_eq!(Fx::ONE.checked_div(Fx::ZERO), None);
    }

    #[test]
    fn saturation() {
        assert_eq!(Fx::MAX.saturating_add(Fx::ONE), Fx::MAX);
        assert_eq!(Fx::MIN.saturating_sub(Fx::ONE), Fx::MIN);
        assert_eq!(Fx::MAX.saturating_mul(Fx::from_int(2)), Fx::MAX);
        assert_eq!(Fx::MIN.saturating_mul(Fx::from_int(2)), Fx::MIN);
        assert_eq!(Fx::MIN.saturating_neg(), Fx::MAX);
        assert_eq!(Fx::MAX.saturating_div(Fx::from_bits(1)), Fx::MAX);
    }

    #[test]
    fn division_by_zero_saturates_by_sign() {
        assert_eq!(Fx::ONE.saturating_div(Fx::ZERO), Fx::MAX);
        assert_eq!(Fx::ONE.saturating_neg().saturating_div(Fx::ZERO), Fx::MIN);
        assert_eq!(Fx::ZERO.saturating_div(Fx::ZERO), Fx::ZERO);
    }

    proptest! {
        #[test]
        fn addition_commutes(a: i32, b: i32) {
            let (a, b) = (Fx::from_bits(a), Fx::from_bits(b));
            prop_assert_eq!(a.saturating_add(b), b.saturating_add(a));
        }

        #[test]
        fn multiplication_commutes(a: i32, b: i32) {
            let (a, b) = (Fx::from_bits(a), Fx::from_bits(b));
            prop_assert_eq!(a.saturating_mul(b), b.saturating_mul(a));
        }

        #[test]
        fn one_is_the_multiplicative_identity(a: i32) {
            let a = Fx::from_bits(a);
            prop_assert_eq!(a.saturating_mul(Fx::ONE), a);
        }

        #[test]
        fn whole_numbers_in_range_are_exact(n in -32_768i32..32_768) {
            prop_assert_eq!(Fx::from_int(n).floor(), n);
        }

        #[test]
        fn division_inverts_multiplication_for_whole_numbers(
            a in -180i32..180, b in 1i32..180
        ) {
            let product = Fx::from_int(a).saturating_mul(Fx::from_int(b));
            prop_assert_eq!(product.checked_div(Fx::from_int(b)), Some(Fx::from_int(a)));
        }
    }
}
