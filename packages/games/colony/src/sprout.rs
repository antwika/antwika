//! Mushrooms sprouting on open floor now and then (D-79).

use super::*;

/// The sprout kernel. Settings: the cave's `width` and `height`; each
/// run is one chance of a mushroom, so `every` sets how often.
pub struct Sprout;

antwika_abi::reads! {
    /// The components `sprout` reads.
    pub struct SproutReads {
        food: crate::Food,
        solid: crate::Solid,
        tile: crate::Tile,
        chunk: crate::Chunk,
        size: crate::Size,
    }
}

antwika_abi::writes! {
    /// The components `sprout` writes, and those it spawns with.
    pub struct SproutWrites {
    }
    spawns {
        food: crate::Food,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
    }
}

impl CpuKernel for Sprout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SproutReads::of(kernel);
        let setting = |key, default| u32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let (foods, solids, tiles) = (reading.food, reading.solid, reading.tile);
        if foods.slots.len() >= MOST_MUSHROOMS {
            return Ok(());
        }
        let ground = Terrain::new(reading.chunk, solids.slots, tiles, reading.size, &[], None);
        let foods = tiles_of(foods.slots, tiles);
        let taken = |(x, y): (i32, i32)| {
            !ground.open((x, y, 0)) || foods.iter().any(|&(_, food)| food == (x, y))
        };
        // A few tries at a tile inside the border, open and bare.
        let spot = (0..8).find_map(|attempt| {
            let random = random_u32(seed, tick, attempt, 2);
            let pick = |value: u32, size: u32| {
                i32::try_from(value.checked_rem(size.saturating_sub(2)).unwrap_or(0))
                    .unwrap_or(0)
                    .saturating_add(1)
            };
            let tile = (pick(random & 0xffff, width), pick(random >> 16, height));
            (!taken(tile)).then_some(tile)
        });
        let empty = Energy {
            amount: 0,
            most: MUSHROOM_ENERGY,
        };
        let commands: Vec<PluginCommand> = spot
            .map(|(x, y)| {
                PluginCommand::Spawn(vec![
                    (SproutWrites::food, vec![]),
                    (SproutWrites::attached, Attached::default().to_words()),
                    (SproutWrites::tile, Tile::at(x, y).to_words()),
                    (SproutWrites::position, Position::at(x, y).to_words()),
                    (SproutWrites::energy, empty.to_words()),
                    (
                        5,
                        Grow {
                            rate: MUSHROOM_GROWTH,
                        }
                        .to_words(),
                    ),
                ])
            })
            .into_iter()
            .collect();
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
