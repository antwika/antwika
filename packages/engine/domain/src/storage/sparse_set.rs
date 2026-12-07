//! One component's values, sorted by owning slot.

use super::{ABSENT, ColumnRef};
use crate::convert::{to_u32, to_usize};
use std::cmp::Ordering;

/// A sparse set whose dense arrays stay sorted by slot (D-45), so joins
/// are linear merges and iteration order never changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseSet {
    words: u32,
    slots: Vec<u32>,
    values: Vec<u32>,
    sparse: Vec<u32>,
}

/// Why storage refused data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// Slots are not strictly ascending.
    UnsortedSlots,
    /// The number of value words does not match the slots.
    ValueLength,
    /// A slot is [`ABSENT`], which is reserved.
    ReservedSlot,
}

impl SparseSet {
    /// An empty set of values that are `words` words long.
    #[must_use]
    pub fn new(words: u32) -> Self {
        Self {
            words,
            slots: Vec::new(),
            values: Vec::new(),
            sparse: Vec::new(),
        }
    }

    /// Rebuilds a set from sorted slots and their values.
    ///
    /// # Errors
    ///
    /// Slots that are not strictly ascending, the reserved slot, or a
    /// value count that does not match.
    pub fn from_parts(words: u32, slots: Vec<u32>, values: Vec<u32>) -> Result<Self, StorageError> {
        if slots.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(StorageError::UnsortedSlots);
        }
        if slots.last() == Some(&ABSENT) {
            return Err(StorageError::ReservedSlot);
        }
        if Some(values.len()) != slots.len().checked_mul(to_usize(words)) {
            return Err(StorageError::ValueLength);
        }
        let mut set = Self {
            words,
            slots,
            values,
            sparse: Vec::new(),
        };
        set.rebuild_sparse();
        Ok(set)
    }

    /// Words per value.
    #[must_use]
    pub fn words(&self) -> u32 {
        self.words
    }

    /// How many values the set holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the set holds no values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The owning slots, ascending.
    #[must_use]
    pub fn slots(&self) -> &[u32] {
        &self.slots
    }

    /// The values, in slot order.
    #[must_use]
    pub fn values(&self) -> &[u32] {
        &self.values
    }

    /// The values, for a writer to change in place. The set of slots
    /// cannot change this way.
    pub fn values_mut(&mut self) -> &mut [u32] {
        &mut self.values
    }

    /// The slots and, for a writer to change in place, the values.
    pub fn split_mut(&mut self) -> (&[u32], &mut [u32]) {
        (&self.slots, &mut self.values)
    }

    /// A read-only view.
    #[must_use]
    pub fn view(&self) -> ColumnRef<'_> {
        ColumnRef {
            words: self.words,
            slots: &self.slots,
            values: &self.values,
            sparse: &self.sparse,
        }
    }

    /// A slot's value.
    #[must_use]
    pub fn get(&self, slot: u32) -> Option<&[u32]> {
        self.view().get(slot)
    }

    /// Whether a slot has a value.
    #[must_use]
    pub fn contains(&self, slot: u32) -> bool {
        self.view().dense_index(slot).is_some()
    }

    /// Removes and inserts values in one linear merge. Both lists must be
    /// sorted by slot without duplicates. An insert for a slot that has a
    /// value replaces it; a removal of a slot without one is ignored.
    ///
    /// # Errors
    ///
    /// Unsorted input, a reserved slot, or a value of the wrong length.
    /// The set is unchanged on error.
    pub fn merge(
        &mut self,
        removes: &[u32],
        inserts: &[(u32, Vec<u32>)],
    ) -> Result<(), StorageError> {
        if removes.windows(2).any(|pair| pair[0] >= pair[1])
            || inserts.windows(2).any(|pair| pair[0].0 >= pair[1].0)
        {
            return Err(StorageError::UnsortedSlots);
        }
        if inserts.iter().any(|(slot, _)| *slot == ABSENT) {
            return Err(StorageError::ReservedSlot);
        }
        if inserts
            .iter()
            .any(|(_, value)| value.len() != to_usize(self.words))
        {
            return Err(StorageError::ValueLength);
        }
        let words = to_usize(self.words);
        let mut slots = Vec::with_capacity(self.slots.len().saturating_add(inserts.len()));
        let mut values = Vec::with_capacity(slots.capacity().saturating_mul(words));
        // The old values between changes are copied a stretch at a time
        // (D-136); `from` is the first not yet copied, and `first` where
        // the slots first change.
        let (mut from, mut first): (usize, Option<usize>) = (0, None);
        let mut removes = removes.iter().copied().peekable();
        let mut inserts = inserts.iter().peekable();
        loop {
            let next = match (removes.peek(), inserts.peek()) {
                (Some(&removed), Some((inserted, _))) => removed.min(*inserted),
                (Some(&removed), None) => removed,
                (None, Some((inserted, _))) => *inserted,
                (None, None) => break,
            };
            let upto = from.saturating_add(self.slots[from..].partition_point(|&slot| slot < next));
            slots.extend_from_slice(&self.slots[from..upto]);
            values.extend_from_slice(
                &self.values[from.saturating_mul(words)..upto.saturating_mul(words)],
            );
            first = first.or(Some(upto));
            // An old value there goes, removed or replaced.
            from = upto.saturating_add(usize::from(self.slots.get(upto) == Some(&next)));
            let removed = removes.next_if_eq(&next).is_some();
            let inserted = inserts.next_if(|(slot, _)| *slot == next);
            if let Some((slot, value)) = inserted.filter(|_| !removed) {
                slots.push(*slot);
                values.extend_from_slice(value);
            }
        }
        slots.extend_from_slice(&self.slots[from..]);
        values.extend_from_slice(&self.values[from.saturating_mul(words)..]);
        // Only the slots from the first change on move.
        let first = first.unwrap_or(self.slots.len());
        for &slot in &self.slots[first..] {
            self.sparse[to_usize(slot)] = ABSENT;
        }
        self.slots = slots;
        self.values = values;
        let size = self
            .slots
            .last()
            .map_or(0, |&slot| to_usize(slot).saturating_add(1));
        self.sparse.resize(size, ABSENT);
        for (index, &slot) in self.slots.iter().enumerate().skip(first) {
            self.sparse[to_usize(slot)] = to_u32(index);
        }
        Ok(())
    }

    fn rebuild_sparse(&mut self) {
        let size = self
            .slots
            .last()
            .map_or(0, |&slot| to_usize(slot).saturating_add(1));
        self.sparse.clear();
        self.sparse.resize(size, ABSENT);
        for (index, &slot) in self.slots.iter().enumerate() {
            self.sparse[to_usize(slot)] = to_u32(index);
        }
    }
}

impl PartialOrd for SparseSet {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SparseSet {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.words, &self.slots, &self.values).cmp(&(other.words, &other.slots, &other.values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    fn set(entries: &[(u32, u32)]) -> SparseSet {
        SparseSet::from_parts(
            1,
            entries.iter().map(|e| e.0).collect(),
            entries.iter().map(|e| e.1).collect(),
        )
        .unwrap()
    }

    #[test]
    fn looks_up_values() {
        let set = set(&[(2, 20), (5, 50)]);
        assert_eq!(set.get(5), Some(&[50][..]));
        assert!(set.contains(2));
        assert!(!set.contains(3));
        assert_eq!(set.len(), 2);
        assert!(!set.is_empty());
        assert!(SparseSet::new(1).is_empty());
        assert_eq!(set.words(), 1);
        assert_eq!(set.view().sparse, &[ABSENT, ABSENT, 0, ABSENT, ABSENT, 1]);
    }

    #[test]
    fn merges_removes_and_inserts_in_order() {
        let mut set = set(&[(1, 10), (3, 30), (5, 50)]);
        set.merge(&[3, 4], &[(0, vec![0]), (5, vec![55]), (7, vec![70])])
            .unwrap();
        assert_eq!(set.slots(), &[0, 1, 5, 7]);
        assert_eq!(set.values(), &[0, 10, 55, 70]);
        assert_eq!(set.get(5), Some(&[55][..]));
    }

    #[test]
    fn a_removal_wins_over_an_insert_of_the_same_slot() {
        let mut set = set(&[(1, 10)]);
        set.merge(&[1, 2], &[(2, vec![20])]).unwrap();
        assert!(set.is_empty());
    }

    #[test]
    fn markers_have_no_words() {
        let mut set = SparseSet::new(0);
        set.merge(&[], &[(1, vec![]), (4, vec![])]).unwrap();
        set.merge(&[1], &[(2, vec![])]).unwrap();
        assert_eq!(set.slots(), &[2, 4]);
        assert!(set.values().is_empty());
    }

    #[test]
    fn values_change_in_place() {
        let mut set = set(&[(1, 10)]);
        set.values_mut()[0] = 11;
        let (slots, values) = set.split_mut();
        assert_eq!(slots, &[1]);
        values[0] = 11;
        assert_eq!(set.get(1), Some(&[11][..]));
    }

    #[test]
    fn refuses_bad_input() {
        let mut set = set(&[(1, 10)]);
        assert_eq!(set.merge(&[2, 1], &[]), Err(StorageError::UnsortedSlots));
        assert_eq!(
            set.merge(&[], &[(2, vec![]), (1, vec![])]),
            Err(StorageError::UnsortedSlots)
        );
        assert_eq!(
            set.merge(&[], &[(ABSENT, vec![1])]),
            Err(StorageError::ReservedSlot)
        );
        assert_eq!(
            set.merge(&[], &[(2, vec![1, 2])]),
            Err(StorageError::ValueLength)
        );
        assert_eq!(
            SparseSet::from_parts(1, vec![2, 1], vec![0, 0]),
            Err(StorageError::UnsortedSlots)
        );
        assert_eq!(
            SparseSet::from_parts(1, vec![ABSENT], vec![0]),
            Err(StorageError::ReservedSlot)
        );
        assert_eq!(
            SparseSet::from_parts(1, vec![1], vec![]),
            Err(StorageError::ValueLength)
        );
    }

    #[test]
    fn orders_by_contents() {
        assert!(set(&[(1, 1)]) < set(&[(1, 2)]));
        assert_eq!(
            set(&[(1, 1)]).partial_cmp(&set(&[(1, 1)])),
            Some(Ordering::Equal)
        );
    }

    proptest! {
        #[test]
        fn merging_matches_a_map(
            start in proptest::collection::btree_map(0u32..64, any::<u32>(), 0..32),
            removes in proptest::collection::btree_set(0u32..64, 0..16),
            inserts in proptest::collection::btree_map(0u32..64, any::<u32>(), 0..16),
        ) {
            let mut set = SparseSet::from_parts(
                1,
                start.keys().copied().collect(),
                start.values().copied().collect(),
            ).unwrap();
            let removes: Vec<u32> = removes.into_iter().collect();
            let insert_list: Vec<(u32, Vec<u32>)> =
                inserts.iter().map(|(&k, &v)| (k, vec![v])).collect();
            set.merge(&removes, &insert_list).unwrap();

            let mut expected: BTreeMap<u32, u32> = start;
            expected.extend(inserts);
            for slot in &removes {
                expected.remove(slot);
            }
            let slots: Vec<u32> = expected.keys().copied().collect();
            let values: Vec<u32> = expected.values().copied().collect();
            prop_assert_eq!(set.slots(), slots.as_slice());
            prop_assert_eq!(set.values(), values.as_slice());
            for (slot, value) in &expected {
                prop_assert_eq!(set.get(*slot), Some(&[*value][..]));
            }
            // The same as built anew, where each slot is found too.
            prop_assert_eq!(&set, &SparseSet::from_parts(1, slots, values).unwrap());
        }
    }
}
