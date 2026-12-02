//! Rules the arcade games share: finding a value in a written column,
//! reading the held keys, and moving a paddle.

use crate::{Held, Paddle, Position};
use antwika_abi::kernel::WriteColumn;
use antwika_domain::fixed_point::Fx;
use antwika_domain::storage::ColumnRef;

/// A slot's value in a written column.
#[must_use]
pub fn value_mut<'a>(column: &'a mut WriteColumn<'_>, slot: u32) -> Option<&'a mut [u32]> {
    let index = column.slots.binary_search(&slot).ok()?;
    let words = usize::try_from(column.words).ok()?;
    let start = index.checked_mul(words)?;
    column.values.get_mut(start..start.checked_add(words)?)
}

/// The keys held, from the first `Held` value; none if there is none.
#[must_use]
pub fn held(column: ColumnRef<'_>) -> u32 {
    column.value_at(0).map_or(0, |words| Held::read(words).bits)
}

/// Whether input bit `bit` is held.
#[must_use]
pub fn is_held(held: u32, bit: u32) -> bool {
    held.checked_shr(bit).is_some_and(|bits| bits & 1 == 1)
}

/// Moves a paddle one tile toward the held direction, every other tick,
/// within its range.
pub fn move_paddle(paddle: &Paddle, at: &mut Position, held: u32, tick: u64) {
    if !tick.is_multiple_of(2) {
        return;
    }
    let step = i32::from(is_held(held, paddle.plus))
        .saturating_sub(i32::from(is_held(held, paddle.minus)));
    let along = if paddle.axis == 0 {
        &mut at.y
    } else {
        &mut at.x
    };
    *along = along
        .saturating_add(step)
        .clamp(paddle.min, paddle.max.max(paddle.min));
}

/// A whole number as fixed point.
#[must_use]
pub fn fx(value: i32) -> Fx {
    Fx::from_int(value)
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    #[test]
    fn finds_values_in_written_columns() {
        let slots = [2, 5];
        let mut values = [20, 21, 50, 51];
        let mut column = WriteColumn {
            words: 2,
            slots: &slots,
            values: &mut values,
        };
        assert_eq!(value_mut(&mut column, 5), Some(&mut [50, 51][..]));
        assert_eq!(value_mut(&mut column, 3), None);
    }

    #[test]
    fn reads_held_keys() {
        let set = antwika_domain::storage::SparseSet::from_parts(1, vec![0], vec![0b101]).unwrap();
        assert_eq!(held(set.view()), 0b101);
        assert_eq!(held(antwika_domain::storage::SparseSet::new(1).view()), 0);
        assert!(is_held(0b100, 2));
        assert!(!is_held(0b100, 1));
        assert!(!is_held(u32::MAX, 40));
    }

    #[test]
    fn moves_paddles_within_their_range() {
        let paddle = Paddle {
            axis: 0,
            length: 3,
            minus: 0,
            plus: 1,
            min: 1,
            max: 4,
        };
        let mut at = Position { x: 2, y: 4 };
        move_paddle(&paddle, &mut at, 0b10, 0);
        assert_eq!(at.y, 4);
        move_paddle(&paddle, &mut at, 0b01, 1);
        assert_eq!(at.y, 4);
        move_paddle(&paddle, &mut at, 0b01, 2);
        assert_eq!(at.y, 3);
        let across = Paddle { axis: 1, ..paddle };
        move_paddle(&across, &mut at, 0b10, 2);
        assert_eq!(at.x, 3);
        assert_eq!(fx(2), Fx::from_int(2));
    }
}
