//! What the colony knows of its ground (D-293): every `every` ticks,
//! each of its dwarves, awake or asleep, its eyes open or not, marks
//! known each tile within `sight` of it, round, that it sees: nothing
//! between, neither rock nor anything solid, as sight goes (D-89). The
//! rock at the edge of what it sees is seen too, its face. A stair it
//! sees it sees down, or up: the level beyond, round the stair's other
//! end, as if it stood there. What no dwarf
//! has seen is under fog, to the player and to the plan, which builds
//! and seeks ore only on what is known.

use super::*;

/// Where a Known's rows start in its words.
/// Not tuning: a number that names it (D-390).
pub const ROWS: usize = 3;

antwika_abi::reads! {
    /// The components `discover` reads.
    pub struct DiscoverReads {
        dwarf: crate::Mind,
        species: crate::Species,
        trader: crate::Trader,
        walker: crate::Walker,
        stair: crate::Stair,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
    }
}

antwika_abi::writes! {
    /// The components `discover` writes, and spawns.
    pub struct DiscoverWrites {
        known: crate::Known,
    }
}

/// The bit of `at` in its chunk's rows: the row and the mask.
pub fn bit((x, y, _): Spot) -> (usize, u32) {
    (
        usize::try_from(y.rem_euclid(SIDE)).unwrap_or(0),
        1u32 << u32::try_from(x.rem_euclid(SIDE)).unwrap_or(0),
    )
}

/// The tiles round `(x, y, z)` within `sight`, round.
pub fn round((x, y, z): Spot, sight: i32) -> impl Iterator<Item = Spot> {
    let far = sight.saturating_mul(sight);
    (sight.saturating_neg()..=sight).flat_map(move |dy| {
        (sight.saturating_neg()..=sight)
            .filter(move |&dx| dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy)) <= far)
            .map(move |dx| (x.saturating_add(dx), y.saturating_add(dy), z))
    })
}
