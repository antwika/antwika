//! A read-only view of one component's storage.

use super::ABSENT;
use crate::convert::to_usize;

/// A borrowed view of a sparse set: the sorted slots, their values and
/// the sparse index. This is also the shape kernels receive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnRef<'a> {
    /// Words per value.
    pub words: u32,
    /// The owning slots, ascending.
    pub slots: &'a [u32],
    /// The values, `words` words each, in slot order.
    pub values: &'a [u32],
    /// Slot to dense position, or [`ABSENT`].
    pub sparse: &'a [u32],
}

impl<'a> ColumnRef<'a> {
    /// The dense position of a slot's value.
    #[must_use]
    pub fn dense_index(&self, slot: u32) -> Option<u32> {
        self.sparse
            .get(to_usize(slot))
            .copied()
            .filter(|&index| index != ABSENT)
    }

    /// The value at a dense position.
    #[must_use]
    pub fn value_at(&self, index: u32) -> Option<&'a [u32]> {
        let words = to_usize(self.words);
        let start = to_usize(index).checked_mul(words)?;
        self.values.get(start..start.checked_add(words)?)
    }

    /// A slot's value.
    #[must_use]
    pub fn get(&self, slot: u32) -> Option<&'a [u32]> {
        self.value_at(self.dense_index(slot)?)
    }

    /// How many values the column holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the column holds no values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_by_slot() {
        let column = ColumnRef {
            words: 2,
            slots: &[1, 3],
            values: &[10, 11, 30, 31],
            sparse: &[ABSENT, 0, ABSENT, 1],
        };
        assert_eq!(column.get(3), Some(&[30, 31][..]));
        assert_eq!(column.get(2), None);
        assert_eq!(column.get(99), None);
        assert_eq!(column.value_at(5), None);
        assert_eq!(column.len(), 2);
        assert!(!column.is_empty());
    }
}
