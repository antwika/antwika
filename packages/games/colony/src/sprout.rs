//! Mushrooms sprouting on open floor now and then (D-79); and, where the
//! catalogue has crops, any of them, by its odds (D-137).

use super::*;

/// How near, every way, what grows crowds a sprout out, and how many
/// growing that near do (D-153), as the tuning's `spacing` and `crowd`.
pub(crate) type Crowding = (u32, usize);

/// The crowding the tuning gives `kernel` (D-390).
pub(crate) fn crowding(kernel: &Kernel<'_>) -> Result<Crowding, u32> {
    use crate::tuning::tuned;
    Ok((tuned(kernel, "spacing")?, tuned(kernel, "crowd")?))
}

/// Whether `at` is too crowded for a sprout: as many growing near it, of
/// `growing`, as crowd one out at `crowding`, or one on it.
pub(crate) fn crowded(at: Spot, growing: &[Spot], (spacing, crowd): Crowding) -> bool {
    let near = |&&(x, y, z): &&Spot| {
        z == at.2 && x.abs_diff(at.0) <= spacing && y.abs_diff(at.1) <= spacing
    };
    growing.contains(&at) || growing.iter().filter(near).count() >= crowd
}

/// The sprout kernel. Settings: the cave's `width` and `height`; each
/// run is a chance of a crop for every so many odds its crops have, one
/// for the mushroom alone, so `every` sets how often.
pub struct Sprout;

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
        torch: crate::Torch,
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

impl CpuKernel for Sprout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SproutReads::of(kernel);
        // From the composition, none in the code (D-390).
        use crate::tuning::tuned;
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
        let tries = all.div_ceil(try_odds).max(1);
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
        let space = crate::space::Space::of(&crate::space::Fixtures {
            tile: reading.tile,
            workshop: reading.workshop,
            stair: reading.stair,
            bed: reading.bed,
            wall: reading.wall,
            door: reading.door,
            coffer: reading.coffer,
            pool: reading.pool,
            torch: reading.torch,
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
        commands.extend(below(
            &reading,
            &ground,
            &catalogue,
            (width, height),
            (seed, tick),
            crowding,
        ));
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// A mushroom, now and then, on the natural floor of a cave, a Hollow's,
/// of each level below the surface that the colony reaches, where it
/// is not crowded (D-153): food for the dwarves who dig there (D-151).
fn below(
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
