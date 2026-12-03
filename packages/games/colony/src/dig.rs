//! Digging (D-100): what a dwarf the tasks set to mining, and found at
//! its rock with its pick in hand, does to the rock. `tasks` decides;
//! `dig` does it a tick later, and keeps the colony's counts. A cut
//! hand, a mined tile and gold struck are each noted (D-102).

use super::*;

/// The dig kernel. Settings: the cave's `width`, for the luck of each
/// mined tile; and what digging is like (D-103), each defaulting to the
/// constant of its name: `dig`, the ticks a tile takes; `dig_work`, the
/// exertion of a tick of it; `accident`, one tick in so many the pick
/// slips; `cut`, the harm it does the hand; `ore_gold`, the coins a tile
/// of ore holds; `mushroom_odds`, one mined tile in so many turns up a
/// mushroom.
pub struct Dig;

antwika_abi::reads! {
    /// The components `dig` reads.
    pub struct DigReads {
        dwarf: crate::Dwarf,
        destination: crate::Destination,
        energy: crate::Energy,
        attached: crate::Attached,
        hand: crate::Hand,
        health: crate::Health,
        purse: crate::Purse,
        coin: crate::Coin,
        market: crate::Market,
        tile: crate::Tile,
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
    }
    spawns {
        food: crate::Food,
        coin: crate::Coin,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
        note: crate::Note,
    }
}

impl CpuKernel for Dig {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = DigReads::of(kernel);
        let width = i32::try_from(kernel.setting("width", 40)).unwrap_or(0);
        let knob = |key, default: u32| {
            u32::try_from(kernel.setting(key, i64::from(default))).unwrap_or(default)
        };
        let (dig, dig_work, accident) = (
            knob("dig", DIG),
            knob("dig_work", DIG_WORK),
            knob("accident", ACCIDENT),
        );
        let (cut_harm, ore_gold, odds) = (
            knob("cut", CUT),
            knob("ore_gold", ORE_GOLD),
            knob("mushroom_odds", MUSHROOM_ODDS),
        );
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let DigReads {
            dwarf: dwarves,
            destination: destinations,
            energy: energies,
            hand: hands,
            health: healths,
            purse: purses,
            coin: coins,
            market: markets,
            tile: tiles,
            ..
        } = reading;
        // The hand that works: the last whole one (D-90).
        let worker = |body: u32| {
            links
                .parts(body)
                .into_iter()
                .rev()
                .find(|&part| hands.get(part).is_some() && works(&links, healths, part))
        };
        // The gold in purses and the stall's price and stock, for the
        // readouts: the world as it is.
        let purse_gold: u64 = purses
            .slots
            .iter()
            .map(|&purse| {
                let inside = links.inside(purse);
                u64::from(count(
                    &inside
                        .into_iter()
                        .filter(|&item| coins.get(item).is_some())
                        .collect::<Vec<_>>(),
                ))
            })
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
            ..
        }) = DigWrites::of(kernel)
        else {
            return Err(1);
        };
        // Rock and ore within the cave, on its one level, by the slot of
        // the chunk or lode each is in (D-84).
        let mut rock = bits(chunks, 4);
        let ore: Vec<(i32, i32)> = bits(lodes, 3).into_iter().map(|(_, tile)| tile).collect();
        let lode_of: BTreeMap<(i32, i32), u32> = bits(lodes, 3)
            .into_iter()
            .map(|(slot, tile)| (tile, slot))
            .collect();
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = Vec::new();
        let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // Of what happened to a dwarf (D-102).
        let noted = |slot, what, amount| {
            let written = note(entity(generations, slot), what, Entity::NONE, when, amount);
            PluginCommand::Spawn(vec![(DigWrites::note, written.to_words())])
        };
        for (slot, value) in toils.entries() {
            let dwarf = dwarves.get(slot).map_or(Dwarf::default(), Dwarf::read);
            let target = destinations
                .get(slot)
                .map_or(Destination::default(), Destination::read);
            if !(dwarf.working && dwarf.task == MINE && target.set) {
                continue;
            }
            let at = (target.x, target.y);
            let mut toil = Toil::read(value);
            if (toil.x, toil.y) != at {
                toil = Toil {
                    progress: 0,
                    x: at.0,
                    y: at.1,
                };
            }
            // Weak, it digs at half pace; digging is exertion.
            let weak = energies
                .get(slot)
                .map(Energy::read)
                .is_some_and(|energy| energy.amount.saturating_mul(4) < energy.most);
            if !weak || tick.is_multiple_of(2) {
                toil.progress = toil.progress.saturating_add(1);
            }
            value_mut(exertions, slot)
                .into_iter()
                .for_each(|words| Exertion { amount: dig_work }.write(words));
            // Now and then the pick slips, and cuts the hand (D-95).
            let slipped = random_u32(seed, tick, slot, 3).is_multiple_of(accident.max(1));
            let cut = worker(slot)
                .filter(|_| slipped)
                .and_then(|hand| value_mut(harms, hand));
            if let Some(words) = cut {
                Harm { amount: cut_harm }.write(words);
                commands.push(noted(slot, chronicle::CUT, 0));
            }
            if toil.progress >= dig {
                toil.progress = 0;
                for (chunk, tile) in rock.extract_if(.., |(_, tile)| *tile == at) {
                    value_mut(chunks, chunk).into_iter().for_each(|words| {
                        set_rock(words, (tile.0, tile.1, 0), false);
                    });
                    lode_of
                        .get(&tile)
                        .and_then(|&lode| value_mut(lodes, lode))
                        .into_iter()
                        .for_each(|words| clear_bit(words, 3, tile));
                    // What turns up is the tile's own luck.
                    let mined = u32::try_from(tile.1.saturating_mul(width).saturating_add(tile.0))
                        .unwrap_or(0);
                    colony.mined = colony.mined.saturating_add(1);
                    commands.push(noted(slot, chronicle::MINED, 1));
                    // A thing lying on the mined tile, with `more`.
                    let lying = |kind, words, more: &[(u32, Vec<u32>)]| {
                        let parts = vec![
                            (kind, words),
                            (DigWrites::attached, Attached::default().to_words()),
                            (DigWrites::tile, Tile::at(tile.0, tile.1).to_words()),
                            (DigWrites::position, Position::at(tile.0, tile.1).to_words()),
                        ];
                        PluginCommand::Spawn([parts, more.to_vec()].concat())
                    };
                    if ore.contains(&tile) {
                        colony.gold = colony.gold.saturating_add(ore_gold);
                        let coins = i32::try_from(ore_gold).unwrap_or(0);
                        commands.push(noted(slot, chronicle::STRUCK_GOLD, coins));
                        commands.extend(
                            (0..ore_gold)
                                .map(|mark| lying(DigWrites::coin, Coin { mark }.to_words(), &[])),
                        );
                    }
                    if random_u32(seed, tick, mined, 0).is_multiple_of(odds.max(1)) {
                        // A mushroom starts empty and grows.
                        let empty = Energy {
                            amount: 0,
                            most: MUSHROOM_ENERGY,
                        };
                        let grow = Grow {
                            rate: MUSHROOM_GROWTH,
                        };
                        commands.push(lying(
                            DigWrites::food,
                            Vec::new(),
                            &[
                                (DigWrites::energy, empty.to_words()),
                                (DigWrites::grow, grow.to_words()),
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
