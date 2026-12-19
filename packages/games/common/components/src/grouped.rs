//! Rows of a column grouped by a slot they name, such as whose a memory
//! is (D-453): a lookup table built in one pass, by counting, where a
//! map of lists cost a push and a search for each of tens of thousands
//! of rows, every tick, in every system that read them.

/// The rows of a column, by the slot each names, each group in column
/// order: the same lists, in the same order, as pushing each row onto a
/// map's list for its slot.
#[derive(Debug, Default, Clone)]
pub struct Grouped {
    /// Where each slot's rows begin in `rows`; one more than the slots.
    starts: Vec<u32>,
    /// The rows' indices, by slot, each slot's in column order.
    rows: Vec<u32>,
}

impl Grouped {
    /// The rows of `values`, `words` words each, by the slot `key`
    /// reads from a row.
    #[must_use]
    pub fn by(values: &[u32], words: usize, key: impl Fn(&[u32]) -> u32) -> Self {
        let keys: Vec<usize> = values
            .chunks(words.max(1))
            .map(|row| usize::try_from(key(row)).unwrap_or(usize::MAX))
            .collect();
        let most = keys.iter().copied().filter(|&k| k != usize::MAX).max();
        let slots = most.map_or(0, |most| most.saturating_add(1));
        let mut starts = vec![0_u32; slots.saturating_add(1)];
        for &k in &keys {
            starts
                .get_mut(k.saturating_add(1))
                .into_iter()
                .for_each(|start| *start = start.saturating_add(1));
        }
        for at in 1..starts.len() {
            let before = starts.get(at.saturating_sub(1)).copied().unwrap_or(0);
            starts
                .get_mut(at)
                .into_iter()
                .for_each(|start| *start = start.saturating_add(before));
        }
        let mut next = starts.clone();
        let mut rows = vec![0_u32; starts.last().copied().map_or(0, to_usize)];
        for (row, &k) in keys.iter().enumerate() {
            let at = next.get_mut(k).map(|at| {
                let was = *at;
                *at = at.saturating_add(1);
                to_usize(was)
            });
            at.and_then(|at| rows.get_mut(at))
                .into_iter()
                .for_each(|place| *place = u32::try_from(row).unwrap_or(u32::MAX));
        }
        Self { starts, rows }
    }

    /// The indices of the rows naming `slot`, in column order.
    #[must_use]
    pub fn rows(&self, slot: u32) -> &[u32] {
        let at = to_usize(slot);
        match (self.starts.get(at), self.starts.get(at.saturating_add(1))) {
            (Some(&from), Some(&to)) => self.rows.get(to_usize(from)..to_usize(to)).unwrap_or(&[]),
            _ => &[],
        }
    }

    /// Each slot named by more than `least` rows, in order, with the
    /// indices of its rows (D-455).
    pub fn over(&self, least: usize) -> impl Iterator<Item = (u32, &[u32])> {
        (0_u32..)
            .zip(self.starts.windows(2))
            .filter(move |(_, ends)| to_usize(ends[1].saturating_sub(ends[0])) > least)
            .map(|(slot, _)| (slot, self.rows(slot)))
    }

    /// The rows naming `slot`, as words, in column order.
    pub fn of<'v>(
        &self,
        slot: u32,
        values: &'v [u32],
        words: usize,
    ) -> impl Iterator<Item = &'v [u32]> {
        self.rows(slot).iter().filter_map(move |&row| {
            let from = to_usize(row).saturating_mul(words);
            values.get(from..from.saturating_add(words))
        })
    }
}

fn to_usize(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::Grouped;
    use std::collections::BTreeMap;

    #[test]
    fn rows_grouped_by_their_slot_are_as_a_map_of_lists_has_them() {
        // Rows of two words, the first the slot each names.
        let values = [5, 10, 2, 11, 5, 12, 9, 13, 2, 14, 5, 15];
        let grouped = Grouped::by(&values, 2, |row| row[0]);
        let mut map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for row in values.chunks(2) {
            map.entry(row[0]).or_default().push(row[1]);
        }
        for slot in 0..12 {
            let mine: Vec<u32> = grouped.of(slot, &values, 2).map(|row| row[1]).collect();
            assert_eq!(
                mine,
                map.get(&slot).cloned().unwrap_or_default(),
                "slot {slot}"
            );
        }
        assert_eq!(grouped.rows(2), &[1, 4]);
        let crowded: Vec<(u32, Vec<u32>)> = grouped
            .over(1)
            .map(|(slot, rows)| (slot, rows.to_vec()))
            .collect();
        assert_eq!(crowded, vec![(2, vec![1, 4]), (5, vec![0, 2, 5])]);
        assert!(Grouped::by(&[], 2, |row| row[0]).rows(0).is_empty());
    }
}
