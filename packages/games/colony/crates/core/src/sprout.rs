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
        workshop: crate::Workshop,
        wall: crate::Wall,
        coffer: crate::Coffer,
        pool: crate::Pool,
        basin: crate::Basin,
        pump: crate::Pump,
        pipe: crate::Pipe,
        valve: crate::Valve,
        torch: crate::Torch,
        fitted: crate::Fitted,
        mark: crate::Mark,
        soil: crate::Soil,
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

/// Below the surface nothing grows but on fertile soil laid out for it
/// (D-511): what each bare tile of it, with nothing lying there, is sown
/// with comes up again. Before, mushrooms sprouted on any cave's floor.
pub fn below(reading: &SproutReads<'_>, catalogue: &Catalogue<'_>) -> Vec<PluginCommand> {
    let place_of = |slot: u32| {
        let tile = Tile::read(reading.tile.get(slot)?);
        Some((tile.x, tile.y, tile.z))
    };
    let lying: BTreeSet<Spot> = reading
        .stack
        .slots
        .iter()
        .filter_map(|&slot| place_of(slot))
        .collect();
    entries(reading.soil)
        .filter_map(|(slot, words)| Some((place_of(slot)?, Soil::read(words).crop)))
        .filter(|(at, _)| !lying.contains(at))
        .filter_map(|((x, y, z), kind)| {
            let food = catalogue.food(kind)?;
            let position = Position {
                z,
                ..Position::at(x, y)
            };
            let empty = Energy {
                amount: 0,
                most: food.energy,
            };
            Some(PluginCommand::Spawn(vec![
                (SproutWrites::stack, Stack { kind, count: 1 }.to_words()),
                (SproutWrites::attached, Attached::default().to_words()),
                (SproutWrites::tile, Tile { x, y, z }.to_words()),
                (SproutWrites::position, position.to_words()),
                (SproutWrites::energy, empty.to_words()),
                (SproutWrites::grow, Grow { rate: food.grow }.to_words()),
            ]))
        })
        .collect()
}
