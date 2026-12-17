//! Wear (D-142): picks and tools wear with work. Each tick a dwarf digs
//! with a pick in hand, the pick wears a tick; each tick it crafts, the
//! best tool it works with there. A thing worn as long as its kind lasts
//! is worn through: it is gone, and the scrap of its metal, if it leaves
//! any, goes into its worker's pack. A thing is mended at a recipe that
//! mends it (`craft`), which gives it back as new.

use super::*;

antwika_abi::reads! {
    /// The components `wear` reads.
    pub struct WearReads {
        dwarf: crate::Mind,
        destination: crate::Destination,
        recipe: crate::Recipe,
        attached: crate::Attached,
        hand: crate::Hand,
        health: crate::Health,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        tool: crate::Tool,
        wears: crate::Wears,
        container: crate::Container,
        walker: crate::Walker,
    }
}

antwika_abi::writes! {
    /// The components `wear` writes, and those it spawns with.
    pub struct WearWrites {
        wear: crate::Wear,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        note: crate::Note,
    }
}

/// How worn things are, and how long their kinds last.
#[derive(Clone, Copy)]
pub struct Worn<'a> {
    pub wear: ColumnRef<'a>,
    pub wears: ColumnRef<'a>,
    /// In hundredths of a thing's life, how worn it is worth mending, and
    /// soon to go, as the tuning's `worn_at` and `spent_at` (D-390).
    pub worn_at: u32,
    pub spent_at: u32,
}

impl Worn<'_> {
    /// How the kind numbered `kind` wears, if it does.
    pub fn wears(&self, catalogue: &Catalogue<'_>, kind: u32) -> Option<Wears> {
        self.wears.get(catalogue.entity(kind)?).map(Wears::read)
    }

    /// How worn the thing in `item` is, and how long it lasts, if it
    /// wears: none used if it is new.
    pub fn of(&self, catalogue: &Catalogue<'_>, item: u32) -> Option<(u32, u32)> {
        let wears = self.wears(catalogue, catalogue.kind(item)?)?;
        let used = self
            .wear
            .get(item)
            .map_or(0, |words| Wear::read(words).used);
        Some((used, wears.lasts.max(1)))
    }

    /// Whether the thing in `item` is worn `worn_at` through, worth
    /// mending.
    pub fn worn(&self, catalogue: &Catalogue<'_>, item: u32) -> bool {
        self.of(catalogue, item).is_some_and(|(used, lasts)| {
            used.saturating_mul(100) >= lasts.saturating_mul(self.worn_at)
        })
    }

    /// Whether the thing in `item` is worn `spent_at` through, soon to
    /// go: its worker counts on it no more.
    pub fn spent(&self, catalogue: &Catalogue<'_>, item: u32) -> bool {
        self.of(catalogue, item).is_some_and(|(used, lasts)| {
            used.saturating_mul(100) >= lasts.saturating_mul(self.spent_at)
        })
    }

    /// `value`, as much of it as the thing in `item` has left in it, a
    /// coin at least; all of it, for a thing that does not wear.
    pub fn left_of(&self, catalogue: &Catalogue<'_>, item: u32, value: u32) -> u32 {
        self.of(catalogue, item).map_or(value, |(used, lasts)| {
            let left = u64::from(lasts.saturating_sub(used));
            let share = u64::from(value)
                .saturating_mul(left)
                .checked_div(u64::from(lasts))
                .unwrap_or(0);
            u32::try_from(share).unwrap_or(u32::MAX).max(1)
        })
    }
}
