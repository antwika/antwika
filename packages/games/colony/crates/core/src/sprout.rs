//! Mushrooms sprouting on open floor now and then (D-79); and, where the
//! catalogue has crops, any of them, by its odds (D-137).

use super::*;

/// How near, every way, what grows crowds a sprout out, and how many
/// growing that near do (D-153), as the tuning's `spacing` and `crowd`.
pub type Crowding = (u32, usize);

/// The crowding the tuning gives `kernel` (D-390).
pub fn crowding(kernel: &Kernel<'_>) -> Result<Crowding, u32> {
    use crate::tuning::tuned;
    Ok((tuned(kernel, "spacing")?, tuned(kernel, "crowd")?))
}

/// Whether `at` is too crowded for a sprout: as many growing near it, of
/// `growing`, as crowd one out at `crowding`, or one on it.
pub fn crowded(at: Spot, growing: &[Spot], (spacing, crowd): Crowding) -> bool {
    let near = |&&(x, y, z): &&Spot| {
        z == at.2 && x.abs_diff(at.0) <= spacing && y.abs_diff(at.1) <= spacing
    };
    growing.contains(&at) || growing.iter().filter(near).count() >= crowd
}

antwika_abi::reads! {
    /// The components `sprout` reads.
    pub struct SproutReads {
        kind: crate::Kind,
        stack: crate::Stack,
        solid: crate::Solid,
        tile: crate::Tile,
        chunk: crate::Chunk,
        size: crate::Size,
        edible: crate::Edible,
        tree: crate::Tree,
        bed: crate::Bed,
        door: crate::Door,
        digs: crate::Digs,
        sprouts: crate::Sprouts,
        stair: crate::Stair,
        air: crate::Air,
        hollow: crate::Hollow,
        workshop: crate::Workshop,
        wall: crate::Wall,
        coffer: crate::Coffer,
        pool: crate::Pool,
        basin: crate::Basin,
        pump: crate::Pump,
        torch: crate::Torch,
        fitted: crate::Fitted,
        mark: crate::Mark,
    }
}

antwika_abi::writes! {
    /// The components `sprout` writes, and those it spawns with.
    pub struct SproutWrites {
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
    }
}

/// A mushroom, now and then, on the natural floor of a cave, a Hollow's,
/// of each level below the surface that the colony reaches, where it
/// is not crowded (D-153): food for the dwarves who dig there (D-151).
pub fn below(
    reading: &SproutReads<'_>,
    ground: &Terrain,
    catalogue: &Catalogue<'_>,
    (width, height): (u32, u32),
    (seed, tick): (u64, u64),
    crowding: Crowding,
) -> Vec<PluginCommand> {
    let place_of = |slot: u32| {
        let tile = Tile::read(reading.tile.get(slot)?);
        Some((tile.x, tile.y, tile.z))
    };
    let stairs: Vec<Spot> = reading
        .stair
        .slots
        .iter()
        .filter_map(|&slot| place_of(slot))
        .collect();
    let food = catalogue.food(MUSHROOM);
    // The mushrooms lying loose below the surface.
    let lying: Vec<Spot> = reading
        .stack
        .slots
        .iter()
        .copied()
        .filter(|&thing| catalogue.is(thing, MUSHROOM))
        .filter_map(place_of)
        .filter(|&(_, _, z)| z > 0)
        .collect();
    let pick = |value: u32, size: u32| {
        i32::try_from(value.checked_rem(size.saturating_sub(2)).unwrap_or(0))
            .unwrap_or(0)
            .saturating_add(1)
    };
    reached_levels(&stairs, reading.air)
        .into_iter()
        .filter(|&z| z > 0)
        .filter_map(|z| {
            let level = z.cast_unsigned();
            let hollows: Vec<&[u32]> = on_levels(reading.hollow, &[z])
                .map(|(_, words)| words)
                .collect();
            let cave = |at: Spot| {
                hollows.iter().any(|words| {
                    words.get(..2)
                        == Some(
                            &[at.0.div_euclid(SIDE), at.1.div_euclid(SIDE)].map(i32::cast_unsigned)
                                [..],
                        )
                        && has_bit(words, 3, at)
                })
            };
            (0..8).find_map(|attempt| {
                let random = random_u32(seed, tick, level.wrapping_mul(8).wrapping_add(attempt), 8);
                let at = (pick(random & 0xffff, width), pick(random >> 16, height), z);
                (cave(at) && ground.open(at) && !crowded(at, &lying, crowding)).then_some(at)
            })
        })
        .filter_map(|(x, y, z)| {
            let food = food?;
            Some(PluginCommand::Spawn(vec![
                (
                    SproutWrites::stack,
                    Stack {
                        kind: MUSHROOM,
                        count: 1,
                    }
                    .to_words(),
                ),
                (SproutWrites::attached, Attached::default().to_words()),
                (SproutWrites::tile, Tile { x, y, z }.to_words()),
                (
                    SproutWrites::position,
                    Position {
                        z,
                        ..Position::at(x, y)
                    }
                    .to_words(),
                ),
                (
                    SproutWrites::energy,
                    Energy {
                        amount: 0,
                        most: food.energy,
                    }
                    .to_words(),
                ),
                (SproutWrites::grow, Grow { rate: food.grow }.to_words()),
            ]))
        })
        .collect()
}
