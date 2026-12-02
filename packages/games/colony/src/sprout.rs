//! Mushrooms sprouting on open floor now and then (D-79).

use super::*;

/// The sprout kernel. Settings: the cave's `width` and `height`; each
/// run is one chance of a mushroom, so `every` sets how often.
pub struct Sprout;

impl CpuKernel for Sprout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| u32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let (foods, solids, tiles) = (kernel.read(0), kernel.read(1), kernel.read(2));
        if foods.slots.len() >= MOST_MUSHROOMS {
            return Ok(());
        }
        let ground = Terrain::new(
            kernel.read(3),
            solids.slots,
            tiles,
            kernel.read(4),
            &[],
            None,
        );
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
                    (0, vec![]),
                    (1, Attached::default().to_words()),
                    (2, Tile::at(x, y).to_words()),
                    (3, Position::at(x, y).to_words()),
                    (4, empty.to_words()),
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
