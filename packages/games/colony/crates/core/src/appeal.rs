//! How desirable each place is to be at (D-499): what being there does to
//! a dwarf's mood, tile by tile, for the player to see on a map and for
//! whatever weighs a place.

use super::*;

/// Where an Appeal's cells start in its words, the tiles in one, and the
/// bits each takes; and the value of a place neither good nor bad.
/// Not tuning: how the words are laid out (D-390).
pub const CELLS: usize = 3;
/// Not tuning: how the words are laid out (D-390).
pub const TILES_A_CELL: i32 = 4;
/// Not tuning: how the words are laid out (D-390).
pub const BITS: i32 = 8;
/// Not tuning: how the words are laid out (D-390).
pub const EVEN: i64 = 128;

antwika_abi::reads! {
    /// The components `appeal` reads.
    pub struct AppealReads {
        known: crate::Known,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        size: crate::Size,
        tile: crate::Tile,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        decor: crate::Decor,
        mark: crate::Mark,
        recipe: crate::Recipe,
        stows: crate::Stows,
        bed: crate::Bed,
        door: crate::Door,
        wall: crate::Wall,
        blood: crate::Blood,
        puddle: crate::Puddle,
        torch: crate::Torch,
        light: crate::Light,
    }
}

antwika_abi::writes! {
    /// The components `appeal` writes, and spawns.
    pub struct AppealWrites {
        appeal: crate::Appeal,
    }
}

/// The byte `mood`, in thousandths of a point a tick, is kept as, a point
/// of mood every `ticks` ticks to one: at least one either way if it is
/// anything, and never none.
pub fn byte(mood: i64, ticks: i64) -> u32 {
    let steps = mood.saturating_mul(ticks);
    let whole = steps.checked_div(1000).unwrap_or(0);
    let off = if whole == 0 { mood.signum() } else { whole };
    let kept = EVEN.saturating_add(off.clamp(-127, 127));
    u32::try_from(kept).unwrap_or(0)
}

/// Where the tile `at` of its chunk is kept: the word, and how far up it.
pub fn cell((x, y, _): Spot) -> (usize, u32) {
    let within = y
        .rem_euclid(SIDE)
        .saturating_mul(SIDE)
        .saturating_add(x.rem_euclid(SIDE));
    let word = within.checked_div(TILES_A_CELL).unwrap_or(0);
    let up = within.rem_euclid(TILES_A_CELL).saturating_mul(BITS);
    (
        CELLS.saturating_add(usize::try_from(word).unwrap_or(0)),
        u32::try_from(up).unwrap_or(0),
    )
}

/// What being at `at` does to a dwarf's mood, as `words` keeps it, more or
/// less than nothing; none where nothing is kept.
pub fn at(words: &[u32], at: Spot) -> Option<i64> {
    let (word, up) = cell(at);
    let kept = words.get(word)?.checked_shr(up)? & 0xff;
    (kept > 0).then(|| i64::from(kept).saturating_sub(EVEN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tiles_byte_says_how_good_it_is_and_is_found_again() {
        // A point of mood every twenty ticks is one; a little is one, and
        // the most and the least all a byte holds.
        let bytes = [0, 6000, -700, 3, -3, 90_000, -90_000].map(|mood| byte(mood, 20));
        assert_eq!(bytes, [128, 248, 114, 129, 127, 255, 1]);
        let mut words = vec![0; Appeal::WORDS];
        for (spot, mood) in [((17, -3, 2), 6000), ((31, 15, 2), -700)] {
            let (word, up) = cell(spot);
            words[word] |= byte(mood, 20) << up;
        }
        assert_eq!(at(&words, (17, -3, 2)), Some(120));
        assert_eq!(at(&words, (31, 15, 2)), Some(-14));
        assert_eq!(at(&words, (16, 0, 2)), None);
    }
}
