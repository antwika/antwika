//! The grand caverns, found (D-538): the first dwarf that sees into one finds
//! it, whatever grows there with it. Till then it costs nothing: nobody knows
//! what grows in the dark.

use super::*;

antwika_abi::reads! {
    /// The components `delve` reads.
    pub struct DelveReads {
        dwarf: crate::Mind,
        species: crate::Species,
        walker: crate::Walker,
        known: crate::Known,
        chunk: crate::Chunk,
        air: crate::Air,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
        stair: crate::Stair,
        flora: crate::Flora,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
    }
}

antwika_abi::writes! {
    /// The components `delve` writes, and spawns.
    pub struct DelveWrites {
        cavern: crate::Cavern,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
        tree: crate::Tree,
        torch: crate::Torch,
        light: crate::Light,
        solid: crate::Solid,
        note: crate::Note,
    }
}

/// Whether `at` is within `cavern`: on one of its levels, and in its round.
pub fn within(cavern: &Cavern, (x, y, z): Spot) -> bool {
    let square = |far: i32, of: i32| {
        let far = i64::from(far).saturating_mul(1000);
        let share = far.checked_div(i64::from(of.max(1))).unwrap_or(0);
        share.saturating_mul(share)
    };
    let level = z.saturating_sub(cavern.z);
    (0..cavern.high).contains(&level)
        && square(x.saturating_sub(cavern.x), cavern.rx)
            .saturating_add(square(y.saturating_sub(cavern.y), cavern.ry))
            <= 1_000_000
}

/// Every tile of the box round `cavern`, level by level.
pub fn tiles(cavern: &Cavern) -> impl Iterator<Item = Spot> {
    let (x, y, z) = (cavern.x, cavern.y, cavern.z);
    let (rx, ry, high) = (cavern.rx, cavern.ry, cavern.high);
    (0..high).flat_map(move |level| {
        (ry.saturating_neg()..=ry).flat_map(move |dy| {
            (rx.saturating_neg()..=rx).map(move |dx| {
                (
                    x.saturating_add(dx),
                    y.saturating_add(dy),
                    z.saturating_add(level),
                )
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cavern_is_round_and_so_many_levels_high() {
        let cavern = Cavern {
            x: 10,
            y: 10,
            z: 3,
            rx: 6,
            ry: 3,
            high: 2,
            ..Cavern::default()
        };
        assert!(within(&cavern, (10, 10, 3)) && within(&cavern, (16, 10, 4)));
        assert!(!within(&cavern, (10, 10, 2)) && !within(&cavern, (10, 10, 5)));
        assert!(!within(&cavern, (16, 13, 3)), "a corner of its box");
        assert_eq!(tiles(&cavern).count(), 13 * 7 * 2);
    }
}
