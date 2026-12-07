//! Moving a conserved quantity between the things that hold it, each
//! holding an amount of at most its most (D-79, D-80). Every move takes
//! from one what it gives another, so the total stays what it was.

/// What each thing holds: its amount, and the most it can, in an array
/// by slot, as every pour asks of two (D-135).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stores(Vec<Option<(u32, u32)>>);

impl Stores {
    /// The stores of `slots`, as `(slot, amount, most)`.
    pub fn new(stores: impl IntoIterator<Item = (u32, u32, u32)>) -> Self {
        // A slot, 32 bits, always fits.
        let at = |slot: u32| usize::try_from(slot).unwrap_or_default();
        let stores: Vec<(u32, u32, u32)> = stores.into_iter().collect();
        let size = stores
            .iter()
            .map(|&(slot, ..)| at(slot).saturating_add(1))
            .max()
            .unwrap_or(0);
        let mut held = vec![None; size];
        for (slot, amount, most) in stores {
            held[at(slot)] = Some((amount, most));
        }
        Self(held)
    }

    /// What `slot` holds, and the most it can.
    pub fn get(&self, slot: u32) -> Option<(u32, u32)> {
        self.0.get(usize::try_from(slot).ok()?).copied().flatten()
    }

    /// Sets what `slot` holds, and the most it can, if it holds any.
    pub fn set(&mut self, slot: u32, store: (u32, u32)) {
        let at = usize::try_from(slot).unwrap_or_default();
        self.0
            .get_mut(at)
            .into_iter()
            .for_each(|entry| *entry = Some(store));
    }

    /// The slots that hold anything, in order.
    pub fn slots(&self) -> Vec<u32> {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, store)| store.is_some())
            .filter_map(|(at, _)| u32::try_from(at).ok())
            .collect()
    }

    /// Moves up to `most` from `from` to `to`: no more than `from` holds
    /// and, when `filling`, no more than `to` has room for; nothing
    /// between a thing and itself. Returns how much moved.
    pub fn pour(&mut self, from: u32, to: u32, most: u32, filling: bool) -> u32 {
        let (Some(mut giver), Some(mut taker)) = (self.get(from), self.get(to)) else {
            return 0;
        };
        if from == to {
            return 0;
        }
        let moved = flow(&mut giver, &mut taker, most, filling);
        self.set(from, giver);
        self.set(to, taker);
        moved
    }
}

/// Moves up to `most` from one store, `(amount, most)`, to another, as
/// [`Stores::pour`] does. Returns how much moved.
pub fn flow(giver: &mut (u32, u32), taker: &mut (u32, u32), most: u32, filling: bool) -> u32 {
    let room = if filling {
        taker.1.saturating_sub(taker.0)
    } else {
        u32::MAX.saturating_sub(taker.0)
    };
    let moved = most.min(giver.0).min(room);
    giver.0 = giver.0.saturating_sub(moved);
    taker.0 = taker.0.saturating_add(moved);
    moved
}

impl Stores {}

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
