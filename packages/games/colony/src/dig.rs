//! Digging (D-100): what a dwarf the tasks set to mining, and found at
//! its rock with its pick in hand, does to the rock, on any level; and
//! the ways between levels (D-116): channelling a floor, which opens the
//! tile to the level below and digs out the rock there, channelling a
//! roof from a stool, which digs out the rock above and opens its floor,
//! and building a stair, of stone blocks from the dwarf's pack, where a
//! tile was opened. `tasks` decides;
//! `dig` does it a tick later, and keeps the colony's counts. A cut
//! hand, a mined tile and gold struck are each noted (D-102).

use super::*;
use crate::space::Fixture;

/// The dig kernel. Settings: the cave's `width`, for the luck of each
/// mined tile; and what digging is like (D-103), each defaulting to the
/// constant of its name: `dig`, the ticks a tile takes; `dig_work`, the
/// exertion of a tick of it; `accident`, one tick in so many the pick
/// slips; `cut`, the harm it does the hand; `mushroom_odds`, one mined tile in so many turns up a
/// mushroom; `stone_odds`, one tile of rock in so many leaves a stone,
/// and `gem_odds`, a rough gem (D-121); `knack` and `fumble`, the pace,
/// in hundredths, of a miner born to it and of one fumbling it (D-162).
/// A tile of ore leaves a lump of ore (D-110), and no coins: coins are
/// minted (D-172).
pub struct Dig;

antwika_abi::reads! {
    /// The components `dig` reads.
    pub struct DigReads {
        dwarf: crate::Mind,
        destination: crate::Destination,
        energy: crate::Energy,
        attached: crate::Attached,
        hand: crate::Hand,
        health: crate::Health,
        kind: crate::Kind,
        stack: crate::Stack,
        market: crate::Market,
        tile: crate::Tile,
        edible: crate::Edible,
        digs: crate::Digs,
        container: crate::Container,
        stratum: crate::Stratum,
        nature: crate::Nature,
        workshop: crate::Workshop,
        stair: crate::Stair,
        bed: crate::Bed,
        wall: crate::Wall,
        door: crate::Door,
        coffer: crate::Coffer,
        pool: crate::Pool,
        torch: crate::Torch,
        skill: crate::Skill,
        mark: crate::Mark,
        vein: crate::Vein,
    }
}

antwika_abi::writes! {
    /// The components `dig` writes, and those it spawns with.
    pub struct DigWrites {
        toil: crate::Toil,
        chunk: crate::Chunk,
        lode: crate::Lode,
        colony: crate::Colony,
        number: crate::Number,
        exertion: crate::Exertion,
        harm: crate::Harm,
        air: crate::Air,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
        note: crate::Note,
        stair: crate::Stair,
        vein: crate::Vein,
    }
}

/// What a tile of rock is made of: the stone, the ore and the gem it
/// leaves (D-137).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MadeOf {
    pub(crate) stone: u32,
    pub(crate) ore: u32,
    pub(crate) gem: u32,
}

/// What the rock of the tile `at` is made of, by its level's strata and
/// the patch it lies in: of the kinds they name, the one the patch draws;
/// with none, the catalogue's stone, ore and rough gem (D-137). A patch
/// of one stone is `stone_patch` tiles across and down, of one ore or gem
/// `ore_patch`.
pub(crate) fn rock_of(
    strata: &[Stratum],
    (x, y, z): Spot,
    (stone_patch, ore_patch): (i32, i32),
) -> MadeOf {
    let plain = MadeOf {
        stone: STONE,
        ore: ORE,
        gem: ROUGH_GEM,
    };
    // A stratum runs from its level down to the next's (D-150): every
    // stratum of the deepest level at or above this one adds its kinds.
    let top = strata
        .iter()
        .map(|stratum| stratum.level)
        .filter(|&level| level <= z)
        .max();
    let level: Vec<&Stratum> = strata
        .iter()
        .filter(|stratum| Some(stratum.level) == top)
        .collect();
    // The same draw everywhere in a patch, a different one from patch to
    // patch.
    let draw = |size: i32, salt: u32, kinds: &dyn Fn(&Stratum) -> [u32; 3]| {
        let named: Vec<u32> = level
            .iter()
            .flat_map(|stratum| kinds(stratum))
            .filter(|&kind| kind != u32::MAX)
            .collect();
        let patch = (x.div_euclid(size), y.div_euclid(size));
        let random = random_u32(
            u64::from(salt),
            u64::from(z.cast_unsigned()),
            patch.0.cast_unsigned().wrapping_mul(73_856_093) ^ patch.1.cast_unsigned(),
            5,
        );
        let count = u32::try_from(named.len()).unwrap_or(1).max(1);
        named
            .get(usize::try_from(random.checked_rem(count).unwrap_or(0)).unwrap_or(0))
            .copied()
    };
    MadeOf {
        stone: draw(stone_patch, 1, &|s| [s.stone, s.stone2, s.stone3]).unwrap_or(plain.stone),
        ore: draw(ore_patch, 2, &|s| [s.ore, s.ore2, s.ore3]).unwrap_or(plain.ore),
        gem: draw(ore_patch, 3, &|s| [s.gem, s.gem2, s.gem3]).unwrap_or(plain.gem),
    }
}

impl CpuKernel for Dig {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DigReads::of(kernel);
        let strata: Vec<Stratum> = tasks::entries(reading.stratum)
            .map(|(_, words)| Stratum::read(words))
            .collect();
        // Every setting from the composition, none in the code (D-390).
        use crate::tuning::tuned;
        let width: i32 = tuned(kernel, "width")?;
        let (dig, dig_work, accident): (u32, u32, u32) = (
            tuned(kernel, "dig")?,
            tuned(kernel, "dig_work")?,
            tuned(kernel, "accident")?,
        );
        let (cut_harm, odds): (u32, u32) = (tuned(kernel, "cut")?, tuned(kernel, "mushroom_odds")?);
        let (stone_odds, gem_odds): (u32, u32) =
            (tuned(kernel, "stone_odds")?, tuned(kernel, "gem_odds")?);
        let paces: (u32, u32) = (tuned(kernel, "knack")?, tuned(kernel, "fumble")?);
        let practice: (u32, u32) = (tuned(kernel, "skill_step")?, tuned(kernel, "skill_most")?);
        let (bare_hands, stair_work, stair_blocks): (u32, u32, u32) = (
            tuned(kernel, "bare_hands")?,
            tuned(kernel, "stair_work")?,
            tuned(kernel, "stair_blocks")?,
        );
        let patches: (i32, i32) = (tuned(kernel, "stone_patch")?, tuned(kernel, "ore_patch")?);
        // A weak miner digs only now and then (D-142).
        let (weak_below, weak_pace): (u32, u64) =
            (tuned(kernel, "weak_below")?, tuned(kernel, "weak_pace")?);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let DigReads {
            dwarf: dwarves,
            destination: destinations,
            energy: energies,
            hand: hands,
            health: healths,
            kind: kinds,
            stack: stacks,
            market: markets,
            tile: tiles,
            edible: edibles,
            digs,
            container: containers,
            ..
        } = reading;
        let catalogue = Catalogue::new(kinds, stacks, edibles, digs);
        // The hand that works: the last whole one (D-90).
        let worker = |body: u32| {
            links
                .parts_of(body)
                .iter()
                .copied()
                .rev()
                .find(|&part| hands.get(part).is_some() && works(&links, healths, part))
        };
        // The coins the dwarves carry, in purses or packs (D-174), and the
        // stall's price and stock, for the readouts: the world as it is.
        let purse_gold: u64 = stacks
            .slots
            .iter()
            .filter(|&&item| reading.dwarf.get(links.root(item).0).is_some())
            .filter_map(|&item| catalogue.count(item, COIN))
            .map(u64::from)
            .sum();
        let stall = tiles_of(markets.slots, tiles)
            .into_iter()
            .next()
            .and_then(|(slot, _)| {
                let market = Market::read(markets.get(slot)?);
                Some((market.price, count(&links.inside(market.larder.slot))))
            });
        let Some(DigWrites {
            toil: toils,
            chunk: chunks,
            lode: lodes,
            colony: colonies,
            number: numbers,
            exertion: exertions,
            harm: harms,
            air: airs,
            ..
        }) = DigWrites::of(kernel)
        else {
            return Err(1);
        };
        // The chunks, lodes and air of every level, each by where it is
        // (D-84, D-116): only the tile dug is looked at, in its own, so
        // that the depth of the earth costs nothing (D-150).
        let chunk_at = headers(chunks.entries());
        // What rock each patch is, for the player (D-424): the patches of
        // the first chunk with none laid out yet, a chunk a tick.
        let veined: BTreeSet<Spot> = tasks::entries(reading.vein)
            .map(|(_, words)| {
                let vein = Vein::read(words);
                (vein.x, vein.y, vein.z)
            })
            .collect();
        let size = patches.0.max(1);
        let unveined = chunk_at.keys().copied().find_map(|(cx, cy, z)| {
            let (x0, y0) = (cx.saturating_mul(SIDE), cy.saturating_mul(SIDE));
            let corners: Vec<Spot> = (0..SIDE)
                .step_by(usize::try_from(size).unwrap_or(1))
                .flat_map(|dy| {
                    (0..SIDE)
                        .step_by(usize::try_from(size).unwrap_or(1))
                        .map(move |dx| {
                            let at = (x0.saturating_add(dx), y0.saturating_add(dy));
                            (
                                at.0.div_euclid(size).saturating_mul(size),
                                at.1.div_euclid(size).saturating_mul(size),
                                z,
                            )
                        })
                })
                .filter(|corner| !veined.contains(corner))
                .collect();
            (!corners.is_empty()).then_some(corners)
        });
        let mut veins = Vec::new();
        for (x, y, z) in unveined.into_iter().flatten() {
            let stone = rock_of(&strata, (x, y, z), patches).stone;
            veins.push(PluginCommand::Spawn(vec![(
                DigWrites::vein,
                Vein {
                    x,
                    y,
                    z,
                    size,
                    stone,
                }
                .to_words(),
            )]));
        }
        let lode_at = headers(lodes.entries());
        let air_of: BTreeMap<Spot, u32> = airs
            .entries()
            .map(|(slot, words)| {
                let layer = Air::read(words);
                ((layer.cx, layer.cy, layer.z), slot)
            })
            .collect();
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = veins;
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // Of what happened to a dwarf (D-102).
        let noted = |slot, what, amount| {
            let written = note(entity(generations, slot), what, Entity::NONE, when, amount);
            PluginCommand::Spawn(vec![(DigWrites::note, written.to_words())])
        };
        // What stands where (D-405): a stair built claims its two tiles.
        let mut space = crate::space::Space::of(&crate::space::Fixtures {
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
        for (slot, value) in toils.entries() {
            let dwarf = dwarves.get(slot).map_or(Mind::default(), Mind::read);
            let target = destinations
                .get(slot)
                .map_or(Destination::default(), Destination::read);
            if !(dwarf.working && dwarf.task == MINE && target.set) {
                continue;
            }
            // The tile it works: its rock, as it heads for it, or the tile
            // it channels or builds a stair on (D-116).
            let at: Spot = if dwarf.act == ROCK {
                (target.x, target.y, target.z)
            } else {
                (dwarf.wx, dwarf.wy, dwarf.wz)
            };
            let mut toil = Toil::read(value);
            if (toil.x, toil.y, toil.z) != at {
                toil = Toil {
                    progress: 0,
                    x: at.0,
                    y: at.1,
                    z: at.2,
                    began: when,
                    ..toil
                };
            }
            // Weak, it digs at half pace; digging is exertion. A tick's
            // digging is as many hundredths as the pick in its hand digs,
            // a plain one a hundred (D-114); with its hand empty, as with
            // no pick left, what bare hands dig (D-142); with anything else
            // in it, as for a tick before it puts it down, none. A stair it
            // builds with its hands, at a plain pick's pace.
            let weak = energies.get(slot).map(Energy::read).is_some_and(|energy| {
                energy.amount.saturating_mul(100) < energy.most.saturating_mul(weak_below)
            });
            let speed = if dwarf.act == STAIRS {
                PLAIN_PICK
            } else {
                worker(slot).map_or(0, |hand| {
                    links
                        .held_by(hand)
                        .map_or(bare_hands, |pick| catalogue.digs(pick).unwrap_or(0))
                })
            };
            // At the pace the miner's nature has it (D-162).
            let nature = reading.nature.get(slot).map(Nature::read);
            let speed = nature::paced(speed, nature::pace(nature, roles::MINER, paces));
            // And by its practice at mining (D-428).
            let jobs = crate::practice::jobs(reading.skill.get(slot), roles::MINER);
            let speed = crate::practice::skilled(speed, jobs, practice);
            if !weak || tick.is_multiple_of(weak_pace.max(1)) {
                toil.progress = toil.progress.saturating_add(speed);
            }
            value_mut(exertions, slot)
                .into_iter()
                .for_each(|words| Exertion { amount: dig_work }.write(words));
            // Now and then the pick slips, and cuts the hand (D-95).
            let slipped = random_u32(seed, tick, slot, 3).is_multiple_of(accident.max(1));
            let cut = worker(slot)
                .filter(|_| slipped && dwarf.act != STAIRS)
                .and_then(|hand| value_mut(harms, hand));
            if let Some(words) = cut {
                Harm { amount: cut_harm }.write(words);
                commands.push(noted(slot, chronicle::CUT, 0));
            }
            let work = if dwarf.act == STAIRS { stair_work } else { dig };
            if toil.progress < work.saturating_mul(PLAIN_PICK) {
                toil.write(value);
                continue;
            }
            // How long the tile took, for the colony to learn (D-153).
            toil.progress = 0;
            toil.took = when.wrapping_sub(toil.began).saturating_add(1);
            toil.done = when.wrapping_add(1);
            // Opens or floors `tile` (D-88): sets or clears its air.
            let mut floor = |tile: Spot, open: bool| {
                air_of
                    .get(&chunk_of(tile))
                    .and_then(|&layer| value_mut(airs, layer))
                    .into_iter()
                    .for_each(|words| put_bit(words, 3, (tile.0, tile.1), open));
            };
            let (x, y, z) = at;
            // What it digs out, and where what turns up from it lies.
            let dug: Option<(Spot, Spot)> = match dwarf.act {
                ROCK => Some((at, at)),
                FLOOR => {
                    floor(at, true);
                    let below = (x, y, z.saturating_add(1));
                    Some((below, below))
                }
                ROOF => {
                    floor(at, true);
                    Some((at, (x, y, z.saturating_add(1))))
                }
                // A stair only where nothing stands at either end, but its
                // own place, marked (D-405).
                _ if !space.claim(
                    Fixture::Stair,
                    at,
                    slot,
                    space
                        .taker(at)
                        .filter(|taker| taker.fixture == Fixture::Mark(crate::STAIR_MARK))
                        .map(|taker| taker.slot),
                ) =>
                {
                    None
                }
                _ => {
                    // A stair, of the stone blocks in its pack, where a
                    // tile was opened: the stair is the floor now.
                    let blocks =
                        supply(&links, stacks, containers, slot, STONE_BLOCK, stair_blocks);
                    for (pack, stack, held) in blocks.into_iter() {
                        commands.push(PluginCommand::Despawn(entity(generations, stack)));
                        let left = Stack {
                            kind: STONE_BLOCK,
                            count: held.saturating_sub(stair_blocks),
                        };
                        let inside = Attached {
                            to: entity(generations, pack),
                            how: INSIDE,
                        };
                        if left.count > 0 {
                            commands.push(PluginCommand::Spawn(vec![
                                (DigWrites::stack, left.to_words()),
                                (DigWrites::attached, inside.to_words()),
                                (DigWrites::tile, Tile::default().to_words()),
                                (DigWrites::position, Position::hidden().to_words()),
                            ]));
                        }
                        floor(at, false);
                        commands.push(PluginCommand::Spawn(vec![
                            (DigWrites::tile, Tile { x, y, z }.to_words()),
                            (
                                DigWrites::position,
                                Position {
                                    z,
                                    ..Position::at(x, y)
                                }
                                .to_words(),
                            ),
                            (DigWrites::stair, Vec::new()),
                        ]));
                    }
                    None
                }
            };
            if let Some((tile, lies)) = dug {
                // Its rock, if it is still rock: the bit of its chunk.
                let rocky = chunk_at
                    .get(&chunk_of(tile))
                    .and_then(|&chunk| value_mut(chunks, chunk))
                    .filter(|words| has_bit(words, 4, tile))
                    .map(|words| set_rock(words, tile, false));
                for _ in rocky.as_slice() {
                    let lode = lode_at
                        .get(&chunk_of(tile))
                        .and_then(|&lode| value_mut(lodes, lode))
                        .filter(|words| has_bit(words, 3, tile))
                        .map(|words| clear_bit(words, 3, (tile.0, tile.1)));
                    // What turns up is the tile's own luck.
                    let mined = u32::try_from(tile.1.saturating_mul(width).saturating_add(tile.0))
                        .unwrap_or(0)
                        .wrapping_add(tile.2.cast_unsigned().wrapping_mul(7919));
                    colony.mined = colony.mined.saturating_add(1);
                    commands.push(noted(slot, chronicle::MINED, 1));
                    // A thing lying where what turns up lies, with `more`.
                    let (lx, ly, lz) = lies;
                    let lying = |kind, words, more: &[(u32, Vec<u32>)]| {
                        let parts = vec![
                            (kind, words),
                            (DigWrites::attached, Attached::default().to_words()),
                            (
                                DigWrites::tile,
                                Tile {
                                    x: lx,
                                    y: ly,
                                    z: lz,
                                }
                                .to_words(),
                            ),
                            (
                                DigWrites::position,
                                Position {
                                    z: lz,
                                    ..Position::at(lx, ly)
                                }
                                .to_words(),
                            ),
                        ];
                        PluginCommand::Spawn([parts, more.to_vec()].concat())
                    };
                    // Ore leaves a lump of it, no coins: coins are minted
                    // (D-172).
                    let ore = lode.is_some();
                    // The ore tiles dug, of all the rock: what the colony
                    // learns the earth holds (D-395).
                    colony.gold = colony.gold.saturating_add(u32::from(ore));
                    // What is left of the rock: a lump of ore from ore, and
                    // now and then a stone from rock (D-110), of what the
                    // level's rock is made of where the tile lies (D-137).
                    let made_of = rock_of(&strata, tile, patches);
                    let stone = random_u32(seed, tick, mined, 3).is_multiple_of(stone_odds.max(1));
                    let left = if ore {
                        Some(made_of.ore)
                    } else {
                        stone.then_some(made_of.stone)
                    };
                    // And now and then a rough gem from rock (D-121).
                    let gem =
                        !ore && random_u32(seed, tick, mined, 4).is_multiple_of(gem_odds.max(1));
                    for kind in left.into_iter().chain(gem.then_some(made_of.gem)) {
                        let one = Stack { kind, count: 1 };
                        commands.push(lying(DigWrites::stack, one.to_words(), &[]));
                    }
                    // A mushroom, as the catalogue has it, starts empty and
                    // grows.
                    let lucky = random_u32(seed, tick, mined, 0).is_multiple_of(odds.max(1));
                    if let Some(food) = catalogue.food(MUSHROOM).filter(|_| lucky) {
                        let empty = Energy {
                            amount: 0,
                            most: food.energy,
                        };
                        let one = Stack {
                            kind: MUSHROOM,
                            count: 1,
                        };
                        commands.push(lying(
                            DigWrites::stack,
                            one.to_words(),
                            &[
                                (DigWrites::energy, empty.to_words()),
                                (DigWrites::grow, Grow { rate: food.grow }.to_words()),
                            ],
                        ));
                    }
                }
            }
            toil.write(value);
        }
        colony.write(state);
        let shown = [
            u64::from(colony.mined),
            purse_gold,
            u64::from(stall.map_or(0, |(price, _)| price)),
            u64::from(stall.map_or(0, |(_, stock)| stock)),
        ];
        for (_, value) in numbers.entries() {
            let mut number = Number::read(value);
            (number.low, number.high) = split(
                shown
                    .get(usize::try_from(number.source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0),
            );
            number.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod strata_tests {
    use super::*;

    /// The patches `dig`'s settings give (D-390).
    fn patches() -> (i32, i32) {
        let patch =
            |key| i32::try_from(crate::tuning::given::setting("dig", key).unwrap()).unwrap();
        (patch("stone_patch"), patch("ore_patch"))
    }

    #[test]
    fn rock_is_made_of_what_its_levels_strata_name_by_patch() {
        let none = u32::MAX;
        let stratum = |level, stone, stone2| Stratum {
            level,
            stone,
            stone2,
            stone3: none,
            ore: 40,
            ore2: none,
            ore3: none,
            gem: none,
            gem2: none,
            gem3: none,
        };
        let strata = [
            stratum(0, 30, 31),
            stratum(0, 32, none),
            stratum(1, 33, none),
        ];
        let plain = rock_of(&[], (0, 0, 0), patches());
        assert_eq!((plain.stone, plain.ore, plain.gem), (STONE, ORE, ROUGH_GEM));
        // On level 0, stones of the three named, the same across a patch.
        let stones: BTreeSet<u32> = (0..40)
            .flat_map(|x| (0..40).map(move |y| (x, y)))
            .map(|(x, y)| rock_of(&strata, (x, y, 0), patches()).stone)
            .collect();
        assert_eq!(stones, BTreeSet::from([30, 31, 32]));
        assert_eq!(
            rock_of(&strata, (0, 0, 0), patches()),
            rock_of(&strata, (7, 7, 0), patches())
        );
        let deep = rock_of(&strata, (3, 3, 1), patches());
        assert_eq!((deep.stone, deep.ore, deep.gem), (33, 40, ROUGH_GEM));
        // A stratum runs down to the next (D-150): level 9 is level 1's,
        // and above the first, the catalogue's plain rock.
        assert_eq!(rock_of(&strata, (3, 3, 9), patches()), deep);
        assert_eq!(rock_of(&strata, (3, 3, -1), patches()), plain);
    }
}
