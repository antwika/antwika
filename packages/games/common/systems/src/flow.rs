//! Moving a conserved quantity between the things that hold it, each
//! holding an amount of at most its most (D-79, D-80). Every move takes
//! from one what it gives another, so the total stays what it was.

use std::collections::BTreeMap;

/// What each thing holds: its amount, and the most it can.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stores(BTreeMap<u32, (u32, u32)>);

impl Stores {
    /// The stores of `slots`, as `(slot, amount, most)`.
    pub fn new(stores: impl IntoIterator<Item = (u32, u32, u32)>) -> Self {
        Self(
            stores
                .into_iter()
                .map(|(slot, amount, most)| (slot, (amount, most)))
                .collect(),
        )
    }

    /// What `slot` holds, and the most it can.
    pub fn get(&self, slot: u32) -> Option<(u32, u32)> {
        self.0.get(&slot).copied()
    }

    /// The slots that hold anything, in order.
    pub fn slots(&self) -> Vec<u32> {
        self.0.keys().copied().collect()
    }

    /// Moves up to `most` from `from` to `to`: no more than `from` holds
    /// and, when `filling`, no more than `to` has room for; nothing
    /// between a thing and itself. Returns how much moved.
    pub fn pour(&mut self, from: u32, to: u32, most: u32, filling: bool) -> u32 {
        let (Some(giver), Some(taker)) = (self.get(from), self.get(to)) else {
            return 0;
        };
        let room = if filling {
            taker.1.saturating_sub(taker.0)
        } else {
            u32::MAX.saturating_sub(taker.0)
        };
        let moved = if from == to {
            0
        } else {
            most.min(giver.0).min(room)
        };
        self.0
            .insert(from, (giver.0.saturating_sub(moved), giver.1));
        self.0.insert(to, (taker.0.saturating_add(moved), taker.1));
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pours_what_there_is_into_what_room_there_is() {
        let mut stores = Stores::new([(1, 10, 10), (2, 5, 8), (3, 0, 0)]);
        assert_eq!(stores.pour(1, 2, 100, true), 3, "room for 3");
        assert_eq!(stores.pour(2, 3, 100, false), 8, "heat needs no room");
        assert_eq!(stores.pour(1, 1, 5, true), 0, "not into itself");
        assert_eq!(stores.pour(1, 9, 5, true), 0, "nothing there");
        assert_eq!([1, 2, 3].map(|slot| stores.get(slot).unwrap().0), [7, 0, 8]);
        assert_eq!(stores.slots(), vec![1, 2, 3]);
    }
}
