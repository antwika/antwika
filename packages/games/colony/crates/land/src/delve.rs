//! The `delve` system.

use colony_core::delve::{DelveReads, DelveWrites, tiles, within};
use colony_core::discover::{ROWS, bit};
#[allow(unused_imports)]
use colony_core::*;

/// The delving kernel (D-538): a cavern is found once a dwarf has seen any of
/// its floor or its air, and blooms. The engine runs it every so often.
pub struct Delving;

impl CpuKernel for Delving {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DelveReads::of(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let terrain = Terrain::sensed(
            kernel.frame(),
            reading.chunk,
            reading.solid.slots,
            reading.tile,
            reading.size,
            reading.air,
        );
        let stairs: BTreeSet<Spot> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&stair| reading.tile.get(stair).map(Tile::read))
            .flat_map(|tile| {
                let foot = tile.z.saturating_add(1);
                [(tile.x, tile.y, tile.z), (tile.x, tile.y, foot)]
            })
            .collect();
        let known: BTreeMap<Spot, &[u32]> = entries(reading.known)
            .map(|(_, words)| {
                let at = |field: usize| words.get(field).copied().unwrap_or(0).cast_signed();
                ((at(0), at(1), at(2)), words)
            })
            .collect();
        let seen = |at: Spot| {
            let (row, mask) = bit(at);
            known
                .get(&chunk_of(at))
                .and_then(|words| words.get(ROWS.saturating_add(row)))
                .is_some_and(|bits| bits & mask != 0)
        };
        let flora: Vec<Flora> = entries(reading.flora)
            .map(|(_, words)| Flora::read(words))
            .collect();
        let Some(DelveWrites {
            cavern: caverns, ..
        }) = DelveWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        for (slot, words) in caverns.entries() {
            let mut cavern = Cavern::read(words);
            let open = |at: &Spot| within(&cavern, *at) && terrain.open(*at);
            if cavern.found > 0 || !tiles(&cavern).any(|at| seen(at) && open(&at)) {
                continue;
            }
            // By the dwarf nearest it.
            let finder = entries(reading.dwarf)
                .filter(|&(slot, _)| reading.species.get(slot).is_none())
                .filter_map(|(slot, _)| Some((slot, Walker::read(reading.walker.get(slot)?))))
                .min_by_key(|(slot, walker)| {
                    let level = walker.z.saturating_sub(cavern.z);
                    let above = level.saturating_neg().max(0);
                    let below = level.saturating_sub(cavern.high.saturating_sub(1)).max(0);
                    let far = walker.x.abs_diff(cavern.x).max(walker.y.abs_diff(cavern.y));
                    (above.saturating_add(below), far, *slot)
                })
                .map_or(Entity::NONE, |(slot, _)| entity(generations, slot));
            let told = note(
                finder,
                chronicle::FOUND_CAVERN,
                entity(generations, slot),
                now,
                cavern.high,
            );
            commands.push(PluginCommand::Spawn(vec![(
                DelveWrites::note,
                told.to_words(),
            )]));
            // What grows there, on its floors, off its stairs.
            let floor = |at: &Spot| open(at) && !terrain.air(*at) && !stairs.contains(at);
            for (nth, at) in (0_u32..).zip(tiles(&cavern).filter(floor)) {
                let mut roll = random_u32(seed, u64::from(slot), nth, 31)
                    .checked_rem(1000)
                    .unwrap_or(0);
                let grows = flora.iter().find(|flora| {
                    let here = roll < flora.odds;
                    roll = roll.saturating_sub(flora.odds);
                    here
                });
                commands
                    .extend(grows.map(|flora| PluginCommand::Spawn(grown(flora, at, &catalogue))));
            }
            cavern.found = now.max(1);
            cavern.write(words);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// What `flora` is at `at`: a crop, food growing if it is food, or a tree
/// that glows.
fn grown(flora: &Flora, (x, y, z): Spot, catalogue: &Catalogue<'_>) -> Vec<(u32, Vec<u32>)> {
    let place = [
        (DelveWrites::tile, Tile { x, y, z }.to_words()),
        (
            DelveWrites::position,
            Position {
                z,
                ..Position::at(x, y)
            }
            .to_words(),
        ),
    ];
    let more: Vec<(u32, Vec<u32>)> = if flora.tall {
        let tree = Tree {
            stage: colony_core::grove::GROWN,
            age: 0,
            kind: flora.kind,
        };
        // It glows for good.
        let light = Light {
            radius: flora.glow,
            fuel: u32::MAX,
            most: u32::MAX,
        };
        vec![
            (DelveWrites::tree, tree.to_words()),
            (DelveWrites::torch, Vec::new()),
            (DelveWrites::light, light.to_words()),
            (DelveWrites::solid, Vec::new()),
        ]
    } else {
        let one = Stack {
            kind: flora.kind,
            count: 1,
        };
        let food = catalogue.food(flora.kind).map(|food| {
            let energy = Energy {
                amount: 0,
                most: food.energy,
            };
            [
                (DelveWrites::energy, energy.to_words()),
                (DelveWrites::grow, Grow { rate: food.grow }.to_words()),
            ]
        });
        [
            (DelveWrites::stack, one.to_words()),
            (DelveWrites::attached, Attached::default().to_words()),
        ]
        .into_iter()
        .chain(food.into_iter().flatten())
        .collect()
    };
    place.into_iter().chain(more).collect()
}
