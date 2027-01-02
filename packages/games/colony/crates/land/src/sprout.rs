//! The `sprout` system.

use colony_core::sprout::{SproutReads, SproutWrites, below, crowded, crowding};
#[allow(unused_imports)]
use colony_core::*;

/// The sprout kernel. Settings: the cave's `width` and `height`; each
/// run is a chance of a crop for every so many odds its crops have, one
/// for the mushroom alone, so `every` sets how often.
pub struct Sprout;

impl CpuKernel for Sprout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SproutReads::of(kernel);
        // From the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (width, height): (u32, u32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        // A try for each `try_odds` of the crops' odds (D-139).
        let try_odds: u32 = tuned(kernel, "try_odds")?;
        let crowding = crowding(kernel)?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let (solids, tiles) = (reading.solid, reading.tile);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        // The crops of the catalogue, each with its odds; with none, the
        // mushroom (D-137).
        let crops: Vec<(u32, u32)> = reading
            .kind
            .slots
            .iter()
            .zip(reading.kind.values.chunks(Kind::WORDS))
            .filter_map(|(&slot, words)| {
                let odds = Sprouts::read(reading.sprouts.get(slot)?).odds;
                Some((Kind::read(words).number, odds))
            })
            .collect();
        // A try for each so many odds the cave's crops have, the more the
        // more crops it has: one for the mushroom alone (D-139).
        let all: u32 = crops
            .iter()
            .map(|&(_, odds)| odds)
            .fold(0, u32::saturating_add);
        // More in spring and in autumn, hardly any in winter (D-662).
        let tries = all
            .div_ceil(try_odds)
            .max(1)
            .saturating_mul(colony_core::season::share(kernel, "sprouts")?)
            .saturating_add(random_u32(seed, tick, 0, 13).checked_rem(100).unwrap_or(0))
            .checked_div(100)
            .unwrap_or(0);
        let ground = Terrain::new(reading.chunk, solids.slots, tiles, reading.size, &[], None);
        // What grows on the surface, each crop and mushroom where it lies,
        // and what sprouts this run.
        let kinds_growing: Vec<u32> = crops
            .iter()
            .map(|&(kind, _)| kind)
            .chain([MUSHROOM])
            .collect();
        let mut growing: Vec<Spot> = reading
            .stack
            .slots
            .iter()
            .filter(|&&thing| kinds_growing.iter().any(|&kind| catalogue.is(thing, kind)))
            .filter_map(|&thing| {
                let tile = Tile::read(reading.tile.get(thing)?);
                (tile.z == 0).then_some((tile.x, tile.y, 0))
            })
            .collect();
        // The trees standing on the surface, the beds made and the doors
        // built, where nothing sprouts (D-348).
        let trees: BTreeSet<(i32, i32)> = reading
            .tree
            .slots
            .iter()
            .chain(reading.bed.slots)
            .chain(reading.door.slots)
            .filter_map(|&tree| reading.tile.get(tree).map(Tile::read))
            .filter(|tile| tile.z == 0)
            .map(|tile| (tile.x, tile.y))
            .collect();
        // Nor about a bed (D-653), where it would only be to clear away.
        let beds: Vec<Spot> = reading
            .bed
            .slots
            .iter()
            .filter_map(|&bed| reading.tile.get(bed).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        let abed = colony_core::district::round_beds(&beds, tuned(kernel, "ward_reach")?);
        let space = colony_core::space::Space::of(&colony_core::space::Fixtures {
            tile: reading.tile,
            workshop: reading.workshop,
            stair: reading.stair,
            bed: reading.bed,
            wall: reading.wall,
            door: reading.door,
            coffer: reading.coffer,
            pool: reading.pool,
            basin: reading.basin,
            pump: reading.pump,
            pipe: reading.pipe,
            valve: reading.valve,
            soil: reading.soil,
            torch: reading.torch,
            fitted: reading.fitted,
            mark: reading.mark,
        });
        let mut commands: Vec<PluginCommand> = Vec::new();
        for attempt_of in 0..tries {
            // The one that sprouts this try, by its odds; with no crops,
            // the mushroom.
            let mut draw = random_u32(seed, tick, attempt_of, 6)
                .checked_rem(all.max(1))
                .unwrap_or(0);
            let crop = crops
                .iter()
                .find(|&&(_, odds)| {
                    let here = draw < odds;
                    draw = draw.saturating_sub(odds);
                    here
                })
                .map_or(MUSHROOM, |&(kind, _)| kind);
            // A crop that is food starts empty, and grows.
            let food = catalogue.food(crop);
            // Not under a tree's crown, in a bed or a doorway either
            // (D-348).
            // Nor on what is built, or held for it (D-405, D-419): a
            // workshop's bay, a wall, a stair.
            let taken = |(x, y): (i32, i32)| {
                !ground.open((x, y, 0))
                    || crowded((x, y, 0), &growing, crowding)
                    || trees.contains(&(x, y))
                    || abed.contains(&(x, y, 0))
                    || !space.free((x, y, 0))
            };
            // A few tries at a tile inside the border, open and bare.
            let spot = (0..8).find_map(|attempt| {
                let random = random_u32(
                    seed,
                    tick,
                    attempt_of.saturating_mul(8).saturating_add(attempt),
                    2,
                );
                let pick = |value: u32, size: u32| {
                    i32::try_from(value.checked_rem(size.saturating_sub(2)).unwrap_or(0))
                        .unwrap_or(0)
                        .saturating_add(1)
                };
                let tile = (pick(random & 0xffff, width), pick(random >> 16, height));
                (!taken(tile)).then_some(tile)
            });
            let grows = food.map(|food| {
                [
                    (
                        SproutWrites::energy,
                        Energy {
                            amount: 0,
                            most: food.energy,
                        }
                        .to_words(),
                    ),
                    (SproutWrites::grow, Grow { rate: food.grow }.to_words()),
                ]
            });
            let one = Stack {
                kind: crop,
                count: 1,
            };
            if let Some((x, y)) = spot {
                growing.push((x, y, 0));
                let parts = vec![
                    (SproutWrites::stack, one.to_words()),
                    (SproutWrites::attached, Attached::default().to_words()),
                    (SproutWrites::tile, Tile::at(x, y).to_words()),
                    (SproutWrites::position, Position::at(x, y).to_words()),
                ];
                commands.push(PluginCommand::Spawn(
                    parts
                        .into_iter()
                        .chain(grows.into_iter().flatten())
                        .collect(),
                ));
            }
        }
        commands.extend(below(&reading, &catalogue));
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
