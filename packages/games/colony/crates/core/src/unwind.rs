//! Leisure (D-143): work wears a dwarf down, and it unwinds. Each tick it
//! works at a job its leisure runs down; each tick it talks, or passes
//! the time with a pastime it carries or before decor, it builds up. A
//! game is played only with another beside it that is not at work, who
//! enjoys it as much; music, all in earshot enjoy, half as much.

use super::*;

/// How a pastime is passed, besides alone, 0: with another beside, or
/// played to all in earshot (D-143).
/// Not tuning: a number that names it (D-390).
pub const TOGETHER: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub const PLAYED: u32 = 2;

antwika_abi::reads! {
    /// The components `unwind` reads.
    pub struct UnwindReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        pastime: crate::Pastime,
        decor: crate::Decor,
        nature: crate::Nature,
    }
}

antwika_abi::writes! {
    /// The components `unwind` writes.
    pub struct UnwindWrites {
        leisure: crate::Leisure,
    }
}

/// What the thing in `item` is to pass the time with, if anything.
pub fn pastime_of(
    catalogue: &Catalogue<'_>,
    pastimes: ColumnRef<'_>,
    item: u32,
) -> Option<Pastime> {
    pastimes
        .get(catalogue.entity(catalogue.kind(item)?)?)
        .map(Pastime::read)
}
