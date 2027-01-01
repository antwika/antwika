//! The `dig` system.

use colony_core::dig::{DigReads, DigWrites, rock_of};
use colony_core::space::Fixture;
#[allow(unused_imports)]
use colony_core::*;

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

impl CpuKernel for Dig {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DigReads::of(kernel);
        let strata: Vec<Stratum> = tasks::entries(reading.stratum)
            .map(|(_, words)| Stratum::read(words))
            .collect();
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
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
        // Of a roof past what it bears, how likely it is to come down, the
        // stones it leaves and the harm it does (D-518).
        let (cave_odds, cave_stones, cave_harm): (u32, u32, u32) = (
            tuned(kernel, "cave_odds")?,
            tuned(kernel, "cave_stones")?,
            tuned(kernel, "cave_harm")?,
        );
        // A weak miner digs only now and then (D-142).
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let (weak_below, weak_pace): (u32, u64) =
            (tuned(kernel, "weak_below")?, tuned(kernel, "weak_pace")?);
        let (tick, seed, lineage) = (kernel.tick(), kernel.seed(), kernel.lineage());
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
            dent: dent_column,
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
        let chunk_at = headers_kept(lineage, 0, chunks.entries());
        // What rock each patch is, for the player (D-424): the patches of
        // the first chunk with none laid out yet, a chunk a tick.
        let size = patches.0.max(1);
        let corner_of = |slot: u32| {
            let vein = Vein::read(reading.vein.get(slot)?);
            Some((vein.x, vein.y, vein.z))
        };
        let unveined = unveined(lineage, &chunk_at, size, reading.vein.slots, corner_of);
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
        let lode_at = headers_kept(lineage, 1, lodes.entries());
        let air_of = headers_kept(lineage, 2, airs.entries());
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
        let mut space = colony_core::space::Space::of(&colony_core::space::Fixtures {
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
        // Tiles dug part way and left (D-520), those gone on with this tick or
        // whose rock is gone, and those left now.
        let dents: Vec<(u32, Dent)> = dent_column
            .entries()
            .map(|(slot, words)| (slot, Dent::read(words)))
            .collect();
        let mut gone_on: BTreeSet<u32> = BTreeSet::new();
        for &(slot, dent) in dents.iter().filter(|(_, dent)| dent.act == ROCK) {
            let at = (dent.x, dent.y, dent.z);
            let dug = chunk_at
                .get(&chunk_of(at))
                .and_then(|&chunk| value_mut(chunks, chunk))
                .is_some_and(|words| !has_bit(words, 4, at));
            gone_on.extend(dug.then_some(slot));
        }
        // Or where the floor is open already, or a stair stands.
        let stairs: BTreeSet<Spot> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&stair| tiles.get(stair).map(Tile::read))
            .map(|at| (at.x, at.y, at.z))
            .collect();
        for &(slot, dent) in dents.iter().filter(|(_, dent)| dent.act != ROCK) {
            let at = (dent.x, dent.y, dent.z);
            let open = air_of
                .get(&chunk_of(at))
                .and_then(|&layer| value_mut(airs, layer))
                .is_some_and(|words| has_bit(words, 3, at));
            let done = stairs.contains(&at) || (open && dent.act != STAIRS);
            gone_on.extend(done.then_some(slot));
        }
        let mut lefts: Vec<Dent> = Vec::new();
        let left_of = |toil: Toil| Dent {
            x: toil.x,
            y: toil.y,
            z: toil.z,
            act: toil.act,
            progress: toil.progress,
        };
        for (slot, value) in toils.entries() {
            let dwarf = dwarves.get(slot).map_or(Mind::default(), Mind::read);
            let target = destinations
                .get(slot)
                .map_or(Destination::default(), Destination::read);
            if !(dwarf.working && dwarf.task == MINE && target.set) {
                // Gone on to something else, what it dug stays dug (D-520).
                let mut toil = Toil::read(value);
                if dwarf.task != MINE && toil.progress > 0 {
                    lefts.push(left_of(toil));
                    toil.progress = 0;
                }
                toil.needs = 0;
                toil.write(value);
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
            if (toil.x, toil.y, toil.z) != at || toil.act != dwarf.act || toil.progress == 0 {
                lefts.extend((toil.progress > 0).then(|| left_of(toil)));
                // As far as whoever was here before got (D-520).
                let here = |dent: &Dent| ((dent.x, dent.y, dent.z), dent.act) == (at, dwarf.act);
                let dent = dents.iter().find(|(_, dent)| here(dent));
                gone_on.extend(dent.map(|&(slot, _)| slot));
                let moved = (toil.x, toil.y, toil.z) != at || toil.act != dwarf.act;
                toil = Toil {
                    progress: dent.map_or(0, |(_, dent)| dent.progress),
                    act: dwarf.act,
                    x: at.0,
                    y: at.1,
                    z: at.2,
                    began: if moved { when } else { toil.began },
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
            // And by its years (D-536).
            let years = reading
                .age
                .get(slot)
                .map_or(0, |words| Age::read(words).years);
            let lost = reading.maimed.get(slot).map(Maimed::read);
            let able = colony_core::injury::handed(lost, frailty.vigour(years));
            let speed = nature::paced(speed, able);
            // And by its practice at mining (D-428).
            let jobs = colony_core::practice::jobs(reading.skill.get(slot), roles::MINER);
            let speed = colony_core::practice::skilled(speed, jobs, practice);
            if !weak || tick.is_multiple_of(weak_pace.max(1)) {
                toil.progress = toil.progress.saturating_add(speed);
            }
            value_mut(exertions, slot)
                .into_iter()
                .for_each(|words| Exertion { amount: dig_work }.write(words));
            // Now and then the pick slips, and cuts the hand (D-95): bare
            // hands scrape no deeper (D-516).
            let slipped = random_u32(seed, tick, slot, 3).is_multiple_of(accident.max(1));
            let cut = worker(slot)
                .filter(|_| slipped && dwarf.act != STAIRS)
                .filter(|&hand| links.held_by(hand).is_some())
                .and_then(|hand| value_mut(harms, hand));
            if let Some(words) = cut {
                Harm { amount: cut_harm }.write(words);
                commands.push(noted(slot, chronicle::CUT, 0));
            }
            let work = if dwarf.act == STAIRS { stair_work } else { dig };
            toil.needs = work.saturating_mul(PLAIN_PICK);
            if toil.progress < toil.needs {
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
                        .filter(|taker| taker.fixture == Fixture::Mark(colony_core::STAIR_MARK))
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
                        let walker = reading.walker.get(slot).map(Walker::read);
                        let inside = Attached {
                            to: entity(generations, pack),
                            how: INSIDE,
                        };
                        if left.count > 0 && containers.get(pack).is_some() {
                            commands.push(PluginCommand::Spawn(vec![
                                (DigWrites::stack, left.to_words()),
                                (DigWrites::attached, inside.to_words()),
                                (DigWrites::tile, Tile::default().to_words()),
                                (DigWrites::position, Position::hidden().to_words()),
                            ]));
                        } else if left.count > 0 {
                            // Held, what is over is laid down (D-525).
                            commands.extend(walker.map(|at| {
                                fallen_things(STONE_BLOCK, left.count, (at.x, at.y, at.z))
                            }));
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
        // A roof past what it bears may come down (D-518): a chunk a tick,
        // by turns, the likelier the farther past. Where nothing stands and
        // nobody is, the tile is rock again, all that lay there under it;
        // elsewhere its stones fall, and strike whoever is there.
        let turn = tick
            .checked_rem(u64::try_from(reading.strain.slots.len()).unwrap_or(u64::MAX))
            .and_then(|turn| usize::try_from(turn).ok());
        let strained = turn.and_then(|turn| tasks::entries(reading.strain).nth(turn));
        if let Some((_, strains)) = strained {
            let [cx, cy, z] = [0, 1, 2].map(|at| strains[at].cast_signed());
            let tiles_of = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
            let past = tiles_of
                .map(|(x, y)| {
                    let from = |chunk: i32, at: i32| chunk.saturating_mul(SIDE).saturating_add(at);
                    (from(cx, x), from(cy, y), z)
                })
                .filter_map(|at| {
                    let past = strain::on(strains, at)?.checked_sub(strain::BORNE)?;
                    (past > 0).then_some((at, past))
                });
            for (at, past) in past {
                let luck =
                    at.1.saturating_mul(width)
                        .saturating_add(at.0)
                        .cast_unsigned();
                let roll = random_u32(seed, tick, luck, 13)
                    .checked_rem(1_000_000)
                    .unwrap_or(0);
                if roll >= past.saturating_mul(cave_odds) {
                    continue;
                }
                let under: Vec<u32> = tasks::entries(reading.walker)
                    .filter(|(_, words)| {
                        let walker = Walker::read(words);
                        (walker.x, walker.y, walker.z) == at
                    })
                    .map(|(slot, _)| slot)
                    .collect();
                if under.is_empty() && space.taker(at).is_none() {
                    chunk_at
                        .get(&chunk_of(at))
                        .and_then(|&chunk| value_mut(chunks, chunk))
                        .into_iter()
                        .for_each(|words| {
                            set_rock(words, at, true);
                        });
                    continue;
                }
                let stone = rock_of(&strata, at, patches).stone;
                commands.push(fallen_things(stone, cave_stones, at));
                for body in under {
                    // On its head.
                    let parts = links.parts_of(body);
                    let head = |part: &u32| {
                        let limb = reading.limb.get(*part).map(Limb::read);
                        limb.is_some_and(|limb| limb.kind == slip::HEAD)
                    };
                    let struck = parts.iter().copied().find(head);
                    struck
                        .and_then(|part| value_mut(harms, part))
                        .into_iter()
                        .for_each(|words| Harm { amount: cave_harm }.write(words));
                    commands.push(noted(body, chronicle::CAVED_IN, 0));
                }
            }
        }
        // The smooth face of rock (D-465) goes with the rock (D-496): left
        // lying where it was dug out, it was drawn as a wall in the way,
        // and a door there was built to the last stroke and never hung, as
        // nothing may lie where one is to stand.
        let mut rock_at = |tile: Spot| {
            chunk_at
                .get(&chunk_of(tile))
                .and_then(|&chunk| value_mut(chunks, chunk))
                .is_none_or(|words| has_bit(words, 4, tile))
        };
        commands.extend(
            stacks
                .slots
                .iter()
                .filter(|&&face| catalogue.is(face, content::kinds::SMOOTHED_WALL))
                .filter(|&&face| {
                    tiles
                        .get(face)
                        .map(Tile::read)
                        .is_some_and(|at| !rock_at((at.x, at.y, at.z)))
                })
                .map(|&face| PluginCommand::Despawn(entity(generations, face))),
        );
        // And what hung on a wall dug out or taken apart falls: it lies
        // there, a thing like any other (D-498).
        let walled: BTreeSet<Spot> = reading
            .wall
            .slots
            .iter()
            .filter_map(|&wall| tiles.get(wall).map(Tile::read))
            .map(|at| (at.x, at.y, at.z))
            .collect();
        let hung = fittings::fitted(reading.fitted, tiles, &links);
        let fallen = hung
            .into_iter()
            .filter(|&(_, (fitting, at))| {
                fitting == fittings::HANGING && !walled.contains(&at) && !rock_at(at)
            })
            .filter_map(|(thing, (_, at))| Some((thing, catalogue.kind(thing)?, at)));
        for (thing, kind, (x, y, z)) in fallen {
            commands.push(PluginCommand::Despawn(entity(generations, thing)));
            commands.push(fallen_thing(kind, (x, y, z)));
        }
        // A door with a wall on no more than one side of it has nothing to
        // hang between (D-507): it comes loose, and lies there, a thing like
        // any other. A wall the plan still has to build beside it counts.
        let planned: BTreeSet<Spot> = reading
            .mark
            .slots
            .iter()
            .zip(reading.mark.values.chunks(Mark::WORDS))
            .filter(|(_, words)| Mark::read(words).kind == WALL_MARK)
            .filter_map(|(&mark, _)| tiles.get(mark).map(Tile::read))
            .map(|at| (at.x, at.y, at.z))
            .collect();
        let doors = reading.door.slots.iter();
        let doors = doors.filter_map(|&door| Some((door, Tile::read(tiles.get(door)?))));
        for (door, Tile { x, y, z }) in doors {
            let held = [(0, -1), (1, 0), (0, 1), (-1, 0)]
                .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z))
                .into_iter()
                .filter(|&side| walled.contains(&side) || planned.contains(&side) || rock_at(side))
                .count();
            if held < 2 {
                commands.push(PluginCommand::Despawn(entity(generations, door)));
                let kind = catalogue.kind(door).unwrap_or(content::kinds::STONE_DOOR);
                commands.push(fallen_thing(kind, (x, y, z)));
            }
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
        commands.extend(
            gone_on
                .into_iter()
                .map(|slot| PluginCommand::Despawn(entity(generations, slot))),
        );
        commands.extend(
            lefts
                .into_iter()
                .map(|left| PluginCommand::Spawn(vec![(DigWrites::dent, left.to_words())])),
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// One of `kind` lying loose at `(x, y)` on level `z`, come down from where
/// it hung.
fn fallen_thing(kind: u32, at: Spot) -> PluginCommand {
    fallen_things(kind, 1, at)
}

/// `count` of `kind` lying loose there, come down.
fn fallen_things(kind: u32, count: u32, (x, y, z): Spot) -> PluginCommand {
    let position = Position {
        z,
        ..Position::at(x, y)
    };
    PluginCommand::Spawn(vec![
        (DigWrites::stack, Stack { kind, count }.to_words()),
        (DigWrites::attached, Attached::default().to_words()),
        (DigWrites::tile, Tile { x, y, z }.to_words()),
        (DigWrites::position, position.to_words()),
    ])
}
