//! Water moving between bodies, pools and the earth, never made or lost
//! (D-80).
//!
//! Each tick, in this order: a body loses its Sweat, when due, into the
//! earth; a body that its mind has asked to Drink from a source beside
//! it, and whose mouth is free, takes a sip of it, and a vessel, a thing
//! with no parts, asked to Drink from one beside it fills by a sip, a
//! source being where what it hangs from is, so a waterskin a body
//! carries is always beside it (D-112); a working heart sends
//! a little of its body's water to every part that holds water, as it
//! does energy (D-95); a working mouth takes a sip of the water in what
//! it holds, a fruit or a drink, into its body (D-153); a source the
//! earth seeps into draws from the earth until it is full; and a thing
//! to Fill draws from it once until full, then never again (D-153).
//!
//! Water on the floor lies in puddles (D-216). Two on a tile join; a
//! thing asked to Pour pours a sip a tick into what it names beside it,
//! into the earth from anywhere, or onto the floor under it, a puddle
//! made there if none lies there (D-219); a walker that stepped onto a
//! tile last tick soaks up a little of the water lying there, into the
//! boots it wears, or else onto its bare feet, a Film made on it, and
//! with wet feet leaves a little of their water on a dry tile, a wet
//! print (D-218). Every so often each puddle, each film and each pair of
//! boots worn dries a little into the earth, as sweat goes (D-217); a
//! puddle or a film dried away is taken away. More than clings to the
//! floor runs on, as [`crate::currents`] says (D-497): to lower floor, over
//! the brim of a Basin, down holes, stairs and drains, and up again
//! under pressure where its air lets it. A seed sown gives its
//! water back to the earth, `sow_rot` a tick (D-454).
//!
//! Only this system writes Water, and the engine checks its total never
//! changes: what it puts in a puddle or a film it makes, it took from
//! what it came out of.

use crate::currents::{Bed, Rules, run as run_on};
use crate::flow::Stores;
use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::storage::ColumnRef;
use common_components::hold::{Links, WORN, alive, near, works};
use common_components::rules::entity;
use common_components::terrain::Terrain;
use common_components::{
    Air, Drink, Fill, Film, Position, Pour, Puddle, Seep, Sweat, Tile, Walker, Water,
};
use std::collections::{BTreeMap, BTreeSet};

/// A tile and its level.
type Spot = (i32, i32, i32);

/// The water kernel. Settings: `sip`, the most a body drinks a tick, and
/// the most a thing pours; `flow`, the most the blood gives each part;
/// `soak`, the most a step soaks up of the water it steps in, and
/// `track`, the most wet feet leave on a dry tile stepped on; `film`,
/// the most bare feet hold; and `dry`, the water a puddle, a film or a
/// pair of boots worn dries into the earth each `dry_every` ticks. And
/// how water on the floor runs on (D-497): `full`, the most a tile holds
/// up to its roof, none for water that lies where it is poured; `cling`,
/// what stays where it lies; `least`, the least that runs onto dry floor;
/// `fall` and `bore`, the most that falls a tick down an open way and
/// down a drain; and `shallows` and `deep`, the water from which a puddle
/// is seen as each.
pub struct Waters;

/// The puddles lying on the floor, the first on each tile, and the water
/// to be put in new ones this tick, where none lies (D-216).
#[derive(Default)]
struct Floor {
    at: BTreeMap<Spot, u32>,
    new: BTreeMap<Spot, u32>,
}

impl Floor {
    /// Pours up to `most` of `from` onto the floor at `at`: into the
    /// puddle there, or a new one. Returns how much.
    fn pour(&mut self, things: &mut Stores, from: u32, at: Spot, most: u32) -> u32 {
        if let Some(&puddle) = self.at.get(&at) {
            return things.pour(from, puddle, most, false);
        }
        let (amount, room) = things.get(from).unwrap_or_default();
        let moved = most.min(amount);
        things.set(from, (amount.saturating_sub(moved), room));
        let lying = self.new.entry(at).or_default();
        *lying = lying.saturating_add(moved);
        moved
    }
}

antwika_abi::reads! {
    /// The components `water` reads.
    pub struct WatersReads {
        sweat: crate::Sweat,
        seep: crate::Seep,
        earth: crate::Earth,
        drink: crate::Drink,
        walker: crate::Walker,
        tile: crate::Tile,
        mouth: crate::Mouth,
        attached: crate::Attached,
        health: crate::Health,
        heart: crate::Heart,
        puddle: crate::Puddle,
        film: crate::Film,
        sole: crate::Sole,
        pour: crate::Pour,
        sown: crate::Sown,
        basin: crate::Basin,
        drain: crate::Drain,
        stair: crate::Stair,
        solid: crate::Solid,
        size: crate::Size,
        chunk: crate::Chunk,
        air: crate::Air,
    }
}

antwika_abi::writes! {
    /// The components `water` writes, and those it makes puddles and
    /// films with.
    pub struct WatersWrites {
        water: crate::Water,
        fill: crate::Fill,
        puddle: crate::Puddle,
    }
    spawns {
        film_of: crate::Film,
        water_of: crate::Water,
        tile: crate::Tile,
        position: crate::Position,
    }
}

impl CpuKernel for Waters {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = WatersReads::of(kernel);
        let setting = |key, default: u32| {
            u32::try_from(kernel.setting(key, i64::from(default))).unwrap_or(default)
        };
        let (sip, flow) = (setting("sip", 25), setting("flow", 2));
        // What a sown seed gives back to the earth a tick (D-454).
        let sow_rot = setting("sow_rot", 0);
        let (soak, track, film_most) =
            (setting("soak", 0), setting("track", 0), setting("film", 0));
        let (dry, dry_every) = (setting("dry", 0), setting("dry_every", 1));
        // A body's sweat falls `sweat_slow` times as seldom as its Sweat
        // says (D-401).
        let sweat_slow = u64::from(setting("sweat_slow", 1).max(1));
        let rules = Rules {
            full: setting("full", 0),
            cling: setting("cling", 0),
            least: setting("least", 1),
            fall: setting("fall", 0),
            bore: setting("bore", 0),
        };
        let (shallows, deep) = (setting("shallows", u32::MAX), setting("deep", u32::MAX));
        let looks =
            |amount: u32| u32::from(amount >= shallows).saturating_add(u32::from(amount >= deep));
        let hearts = reading.heart;
        let (puddles, films, soles, pours) =
            (reading.puddle, reading.film, reading.sole, reading.pour);
        let WatersReads {
            sweat: sweats,
            seep: seeps,
            earth: earths,
            drink: drinks,
            walker: walkers,
            tile: tiles,
            mouth: mouths,
            attached,
            health: healths,
            ..
        } = reading;
        let generations = kernel.generations();
        let (tick, frame) = (kernel.tick(), kernel.frame());
        let links = Links::shared(frame, attached, generations);
        let Some(WatersWrites {
            water: waters,
            fill: fills,
            ..
        }) = WatersWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut things = Stores::new(waters.entries().map(|(slot, words)| {
            let water = Water::read(words);
            (slot, water.amount, water.most)
        }));
        let earth = earths
            .slots
            .iter()
            .copied()
            .find(|&slot| things.get(slot).is_some())
            .unwrap_or(u32::MAX);
        // Where a thing is, by what it hangs from: its tile and level.
        let place = |slot: u32| {
            let (slot, _) = links.root(slot);
            walkers
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
                .or_else(|| {
                    tiles
                        .get(slot)
                        .map(Tile::read)
                        .map(|tile| (tile.x, tile.y, tile.z))
                })
        };
        let spot = |slot: u32| place(slot).map(|(x, y, _)| (x, y));
        // The film of water on each body's bare feet, and where a film is,
        // on its body (D-218).
        let on_feet: BTreeMap<u32, u32> = films
            .slots
            .iter()
            .zip(films.values.chunks(Film::WORDS))
            .map(|(&film, words)| (Film::read(words).on.slot, film))
            .collect();
        let film_on = |slot: u32| films.get(slot).map(|words| Film::read(words).on.slot);
        let located = |slot: u32| place(film_on(slot).unwrap_or(slot));
        for (&body, words) in sweats.slots.iter().zip(sweats.values.chunks(Sweat::WORDS)) {
            let sweat = Sweat::read(words);
            let due = tick.is_multiple_of(u64::from(sweat.every.max(1)).saturating_mul(sweat_slow));
            things.pour(body, earth, if due { sweat.amount } else { 0 }, false);
        }
        for (&body, words) in drinks.slots.iter().zip(drinks.values.chunks(Drink::WORDS)) {
            let from = Drink::read(words).from;
            // Most drink from nothing: asked first, the cheaper (D-135).
            if !alive(generations, from) {
                continue;
            }
            let parts = links.parts_of(body);
            let mouth_free = parts.is_empty()
                || parts.iter().any(|&part| {
                    mouths.get(part).is_some()
                        && links.held_by(part).is_none()
                        && works(&links, healths, part)
                });
            let beside = spot(body)
                .zip(spot(from.slot))
                .is_some_and(|(a, b)| near(a, b));
            if mouth_free && beside {
                things.pour(from.slot, body, sip, true);
            }
        }
        // What a working mouth holds, a fruit or a drink, it sips (D-153).
        for &mouth in mouths
            .slots
            .iter()
            .filter(|&&mouth| works(&links, healths, mouth))
        {
            if let (Some(held), Some(body)) = (links.held_by(mouth), links.body(mouth)) {
                things.pour(held, body, sip, true);
            }
        }
        // Each body's hearts a body at a time, side by side: no part is
        // two bodies' (D-135).
        let mut beats: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for &heart in hearts
            .slots
            .iter()
            .filter(|&&heart| works(&links, healths, heart))
        {
            let beat = beats.entry(links.body(heart).unwrap_or(heart)).or_insert(0);
            *beat = beat.saturating_add(1);
        }
        let beating: Vec<(u32, usize)> = beats.into_iter().collect();
        let sent = antwika_domain::cores::side_by_side(&beating, 16, |&(body, beats)| {
            let Some(mut blood) = things.get(body) else {
                return Vec::new();
            };
            let mut parts: Vec<(u32, (u32, u32))> = links
                .parts_of(body)
                .iter()
                .copied()
                .filter_map(|part| Some((part, things.get(part)?)))
                .collect();
            for _ in 0..beats {
                for (_, store) in &mut parts {
                    crate::flow::flow(&mut blood, store, flow, true);
                }
            }
            parts.push((body, blood));
            parts
        });
        for (slot, store) in sent.into_iter().flatten() {
            things.set(slot, store);
        }
        for (&source, words) in seeps.slots.iter().zip(seeps.values.chunks(Seep::WORDS)) {
            things.pour(earth, source, Seep::read(words).rate, true);
        }
        // Filled once, then never again (D-153).
        for (slot, words) in fills.entries() {
            let mut fill = Fill::read(words);
            if !fill.done {
                things.pour(earth, slot, fill.rate, true);
                fill.done = things.get(slot).is_none_or(|(amount, most)| amount >= most);
                fill.write(words);
            }
        }
        // Puddles on the floor (D-216): two on one tile join, into the
        // first.
        let mut floor = Floor::default();
        let lying: Vec<(u32, Tile)> = puddles
            .slots
            .iter()
            .filter(|&&slot| things.get(slot).is_some())
            .filter_map(|&slot| Some((slot, Tile::read(tiles.get(slot)?))))
            .collect();
        for (puddle, at) in lying {
            let first = *floor.at.entry((at.x, at.y, at.z)).or_insert(puddle);
            things.pour(puddle, first, u32::MAX, false);
        }
        // Poured out a sip a tick (D-219): onto the floor under it, into the
        // earth from anywhere, or into a thing beside it while it has room.
        for (&slot, words) in pours.slots.iter().zip(pours.values.chunks(Pour::WORDS)) {
            let pour = Pour::read(words);
            if pour.floor {
                located(slot).into_iter().for_each(|at| {
                    floor.pour(&mut things, slot, at, sip);
                });
            } else if pour.into.slot == earth && alive(generations, pour.into) {
                things.pour(slot, earth, sip, false);
            } else if alive(generations, pour.into)
                && spot(slot)
                    .zip(spot(pour.into.slot))
                    .is_some_and(|(a, b)| near(a, b))
            {
                things.pour(slot, pour.into.slot, sip, true);
            }
        }
        // A seed sown gives its water back to the earth, `sow_rot` a tick,
        // till it takes root (D-454).
        for &slot in reading.sown.slots {
            things.pour(slot, earth, sow_rot, false);
        }
        // A step onto a tile (D-218): into water, the feet soak some of it
        // up, the boots worn on them, or else the bare feet; onto a dry
        // tile, wet feet leave a print.
        let mut wetted: Vec<(u32, u32)> = Vec::new();
        for (&body, words) in walkers
            .slots
            .iter()
            .zip(walkers.values.chunks(Walker::WORDS))
        {
            let walker = Walker::read(words);
            if !walker.moved {
                continue;
            }
            let at = (walker.x, walker.y, walker.z);
            let worn = links.worn(body);
            let wears = |marked: ColumnRef<'_>| {
                worn.iter()
                    .copied()
                    .find(|&thing| marked.get(thing).is_some() && things.get(thing).is_some())
            };
            let film = on_feet
                .get(&body)
                .copied()
                .filter(|&film| things.get(film).is_some());
            let feet = [wears(soles), film];
            let lying = floor
                .at
                .get(&at)
                .copied()
                .filter(|&puddle| things.get(puddle).is_some_and(|(amount, _)| amount > 0));
            match (lying, feet.iter().flatten().next()) {
                (Some(puddle), Some(&wet)) => {
                    things.pour(puddle, wet, soak, true);
                }
                (Some(puddle), None) => {
                    let (amount, most) = things.get(puddle).unwrap_or_default();
                    let taken = soak.min(film_most).min(amount);
                    things.set(puddle, (amount.saturating_sub(taken), most));
                    wetted.extend((taken > 0).then_some((body, taken)));
                }
                (None, _) => {
                    for &wet in feet.iter().flatten() {
                        floor.pour(&mut things, wet, at, track);
                    }
                }
            }
        }
        // What more than clings to the floor runs on (D-497).
        run_floor(&reading, frame, rules, &mut things, &mut floor);
        // Drying, into the earth, as sweat goes (D-217): boots only while
        // worn.
        if dry > 0 && tick.is_multiple_of(u64::from(dry_every.max(1))) {
            let worn_soles = soles
                .slots
                .iter()
                .copied()
                .filter(|&sole| links.of(sole).is_some_and(|link| link.how == WORN));
            let drying: Vec<u32> = puddles
                .slots
                .iter()
                .chain(films.slots)
                .copied()
                .chain(worn_soles)
                .collect();
            for slot in drying {
                things.pour(slot, earth, dry, false);
            }
        }
        for (slot, words) in waters.entries() {
            things
                .get(slot)
                .into_iter()
                .for_each(|(amount, most)| Water { amount, most }.write(words));
        }
        // A puddle or a film dried away is gone; what was poured onto dry
        // floor, or soaked up by bare feet, lies in one made for it.
        let mut commands: Vec<PluginCommand> = puddles
            .slots
            .iter()
            .chain(films.slots)
            .copied()
            .filter(|&slot| things.get(slot).is_some_and(|(amount, _)| amount == 0))
            .map(|slot| PluginCommand::Despawn(entity(generations, slot)))
            .collect();
        // How deep each looks (D-497).
        for (&slot, words) in puddles
            .slots
            .iter()
            .zip(puddles.values.chunks(Puddle::WORDS))
        {
            let depth = things.get(slot).map_or(0, |(amount, _)| looks(amount));
            if depth != Puddle::read(words).depth {
                commands.push(PluginCommand::Insert {
                    entity: entity(generations, slot),
                    write: WatersWrites::puddle,
                    value: Puddle { depth }.to_words(),
                });
            }
        }
        for ((x, y, z), amount) in floor.new.into_iter().filter(|&(_, amount)| amount > 0) {
            commands.push(PluginCommand::Spawn(vec![
                (
                    WatersWrites::puddle,
                    Puddle {
                        depth: looks(amount),
                    }
                    .to_words(),
                ),
                (WatersWrites::water_of, Water { amount, most: 0 }.to_words()),
                (WatersWrites::tile, Tile { x, y, z }.to_words()),
                (
                    WatersWrites::position,
                    Position {
                        z,
                        ..Position::at(x, y)
                    }
                    .to_words(),
                ),
            ]));
        }
        for (body, amount) in wetted {
            let on = Film {
                on: entity(generations, body),
            };
            commands.push(PluginCommand::Spawn(vec![
                (WatersWrites::film_of, on.to_words()),
                (
                    WatersWrites::water_of,
                    Water {
                        amount,
                        most: film_most,
                    }
                    .to_words(),
                ),
            ]));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// Runs the water on the floor and in the basins on for a tick (D-497).
/// The ground is looked at only while some of it may run: more than
/// clings lying on a tile, or a basin drained or lower than one beside it.
fn run_floor(
    reading: &WatersReads<'_>,
    frame: u64,
    rules: Rules,
    things: &mut Stores,
    floor: &mut Floor,
) {
    if rules.full == 0 {
        return;
    }
    let tile_of = |slot: u32| {
        let tile = Tile::read(reading.tile.get(slot)?);
        Some((tile.x, tile.y, tile.z))
    };
    let spots = |slots: &[u32]| -> BTreeSet<Spot> {
        slots.iter().filter_map(|&slot| tile_of(slot)).collect()
    };
    let holds = |things: &Stores, slot: u32| things.get(slot).unwrap_or_default();
    let sunk: BTreeMap<Spot, u32> = reading
        .basin
        .slots
        .iter()
        .filter_map(|&slot| Some((tile_of(slot)?, slot)))
        .collect();
    let drains = spots(reading.drain.slots);
    let level = |things: &Stores, (&(x, y, z), &slot): (&Spot, &u32)| {
        let (held, _) = holds(things, slot);
        let beside = [(x.saturating_add(1), y, z), (x, y.saturating_add(1), z)];
        !(held > 0 && drains.contains(&(x, y, z)))
            && beside
                .iter()
                .filter_map(|to| sunk.get(to))
                .all(|&to| holds(things, to).0 == held)
    };
    // A hole is looked at wherever water lies, any of it falling in.
    let lies = |things: &Stores, slot: u32| holds(things, slot).0 > 0;
    let holed = reading
        .air
        .values
        .chunks(Air::WORDS)
        .any(|layer| layer.iter().skip(3).any(|&row| row != 0));
    let runs = floor
        .at
        .values()
        .any(|&puddle| holds(things, puddle).0 > rules.cling)
        || (holed && floor.at.values().any(|&puddle| lies(things, puddle)))
        || !sunk.iter().all(|basin| level(things, basin));
    if !runs {
        return;
    }
    let terrain = Terrain::sensed(
        frame,
        reading.chunk,
        reading.solid.slots,
        reading.tile,
        reading.size,
        reading.air,
    );
    let depths: BTreeMap<Spot, u32> = sunk
        .iter()
        .map(|(&at, &slot)| (at, holds(things, slot).1))
        .collect();
    let bed = Bed {
        terrain: &terrain,
        basins: &depths,
        stairs: &spots(reading.stair.slots),
        drains: &drains,
    };
    let lying: BTreeMap<Spot, u32> = floor
        .at
        .iter()
        .chain(&sunk)
        .map(|(&at, &slot)| (at, holds(things, slot).0))
        .filter(|&(_, amount)| amount > 0)
        .collect();
    for (from, to, amount) in run_on(&bed, &lying, rules) {
        let of = |at: Spot, floor: &Floor| sunk.get(&at).or_else(|| floor.at.get(&at)).copied();
        let source = of(from, floor).unwrap_or(u32::MAX);
        match sunk.get(&to) {
            Some(&basin) => things.pour(source, basin, amount, true),
            None => floor.pour(things, source, to, amount),
        };
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_domain::entity::Entity;
    use antwika_test_kit::despawned;
    use antwika_test_kit::{Run, column, run_system};
    use common_components::hold::{HELD, PART};
    use common_components::{Attached, Health, Sole};
    use std::collections::BTreeMap;

    #[test]
    fn bodies_sweat_into_the_earth_drink_from_pools_beside_them_and_pools_seep_back() {
        assert!(run_system(system("water").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let water = |amount, most| Water { amount, most }.to_words();
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let drink = |from| Drink { from }.to_words();
        // Body 0 at (1, 1) with free mouth 1 drinks from pool 5 at (2, 1);
        // body 2 at (1, 3), its mouth 3 full of thing 4, cannot; body 6
        // far off at (9, 9) cannot reach; body 7 asks of a pool that is
        // gone. Earth 8.
        let reads = [
            column(
                Sweat::WORDS as u32,
                &[(
                    0,
                    &Sweat {
                        amount: 2,
                        every: 1,
                    }
                    .to_words(),
                )],
            ),
            column(Seep::WORDS as u32, &[(5, &[3])]),
            column(0, &[(8, &[])]),
            column(
                Drink::WORDS as u32,
                &[
                    (0, &drink(Entity::new(5, 0))),
                    (2, &drink(Entity::new(5, 0))),
                    (6, &drink(Entity::new(5, 0))),
                    (7, &drink(Entity::new(5, 4))),
                ],
            ),
            column(
                Walker::WORDS as u32,
                &[
                    (0, &walker(1, 1)),
                    (2, &walker(1, 3)),
                    (6, &walker(9, 9)),
                    (7, &walker(2, 2)),
                ],
            ),
            column(Tile::WORDS as u32, &[(5, &Tile::at(2, 1).to_words())]),
            column(0, &[(1, &[]), (3, &[])]),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (3, &link(2, PART)),
                    (4, &link(3, HELD)),
                ],
            ),
        ];
        let start = [
            (0, water(100, 1000)),
            (2, water(100, 1000)),
            (5, water(50, 60)),
            (6, water(100, 1000)),
            (7, water(100, 1000)),
            (8, water(500, 10_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [
            column(Water::WORDS as u32, &pairs),
            column(Fill::WORDS as u32, &[]),
            column(Puddle::WORDS as u32, &[]),
        ];
        let config = BTreeMap::from([("sip".to_string(), 25)]);
        run_system(system("water").as_ref(), &reads, &mut writes, 9, &config).unwrap();
        let amount = |slot| Water::read(writes[0].get(slot).unwrap()).amount;
        // Body 0 sweated 2 and drank 25; the pool, 25 down, seeped 3 back.
        assert_eq!(
            [0, 2, 5, 6, 7, 8].map(amount),
            [123, 100, 28, 100, 100, 499]
        );
        let total: u32 = start.iter().map(|(_, words)| words[0]).sum();
        assert_eq!([0, 2, 5, 6, 7, 8].map(amount).iter().sum::<u32>(), total);
        // With its mouth broken, body 0 cannot drink.
        let mut reads = reads.to_vec();
        let broken = Health { amount: 0, most: 9 }.to_words();
        reads.push(column(Health::WORDS as u32, &[(1, &broken)]));
        let mut writes = [
            column(Water::WORDS as u32, &pairs),
            column(Fill::WORDS as u32, &[]),
            column(Puddle::WORDS as u32, &[]),
        ];
        run_system(system("water").as_ref(), &reads, &mut writes, 9, &config).unwrap();
        assert_eq!(Water::read(writes[0].get(0).unwrap()).amount, 98);
    }

    #[test]
    fn a_body_drinks_from_the_skin_it_carries_and_a_skin_fills_from_a_pool_beside_it() {
        // Body 0 at (1, 1), with free mouth 1, holds skin 10 in hand 9 and
        // drinks from it; the skin fills from pool 5 at (2, 1). Skin 11,
        // carried by body 2 far off at (9, 9), cannot reach the pool.
        let water = |amount, most| Water { amount, most }.to_words();
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let drink = |from| Drink { from }.to_words();
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let reads = [
            column(Sweat::WORDS as u32, &[]),
            column(Seep::WORDS as u32, &[]),
            column(0, &[]),
            column(
                Drink::WORDS as u32,
                &[
                    (0, &drink(Entity::new(10, 0))),
                    (10, &drink(Entity::new(5, 0))),
                    (11, &drink(Entity::new(5, 0))),
                ],
            ),
            column(
                Walker::WORDS as u32,
                &[(0, &walker(1, 1)), (2, &walker(9, 9))],
            ),
            column(Tile::WORDS as u32, &[(5, &Tile::at(2, 1).to_words())]),
            column(0, &[(1, &[])]),
            column(
                Attached::WORDS as u32,
                &[
                    (1, &link(0, PART)),
                    (3, &link(2, PART)),
                    (9, &link(0, PART)),
                    (10, &link(9, HELD)),
                    (11, &link(3, HELD)),
                ],
            ),
        ];
        let start = [
            (0, water(100, 1000)),
            (5, water(500, 1000)),
            (10, water(30, 100)),
            (11, water(0, 100)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [
            column(Water::WORDS as u32, &pairs),
            column(Fill::WORDS as u32, &[]),
            column(Puddle::WORDS as u32, &[]),
        ];
        let config = BTreeMap::from([("sip".to_string(), 25)]);
        run_system(system("water").as_ref(), &reads, &mut writes, 12, &config).unwrap();
        let amount = |slot| Water::read(writes[0].get(slot).unwrap()).amount;
        assert_eq!([0, 5, 10, 11].map(amount), [125, 475, 30, 0]);
    }

    #[test]
    fn a_mouth_sips_the_water_in_what_it_holds_and_a_thing_fills_from_the_earth_once() {
        // Body 0, its mouth 1 holding plum 2, half full of water; plum 3
        // lying, filling from earth 8 at 10 a tick, with 5 to go; drink 4
        // filled once already, never again.
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let reads = [
            column(Sweat::WORDS as u32, &[]),
            column(Seep::WORDS as u32, &[]),
            column(0, &[(8, &[])]),
            column(Drink::WORDS as u32, &[]),
            column(Walker::WORDS as u32, &[]),
            column(Tile::WORDS as u32, &[]),
            column(0, &[(1, &[])]),
            column(
                Attached::WORDS as u32,
                &[(1, &link(0, PART)), (2, &link(1, HELD))],
            ),
        ];
        let water = |amount, most| Water { amount, most }.to_words();
        let fill = |done| Fill { rate: 10, done }.to_words();
        let start = [
            (0, water(100, 1000)),
            (2, water(120, 250)),
            (3, water(245, 250)),
            (4, water(0, 250)),
            (8, water(500, 10_000)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let fills = [(3, fill(false)), (4, fill(true))];
        let filling: Vec<(u32, &[u32])> = fills
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [
            column(Water::WORDS as u32, &pairs),
            column(Fill::WORDS as u32, &filling),
            column(Puddle::WORDS as u32, &[]),
        ];
        let config = BTreeMap::from([("sip".to_string(), 25)]);
        run_system(system("water").as_ref(), &reads, &mut writes, 9, &config).unwrap();
        let amount = |slot| Water::read(writes[0].get(slot).unwrap()).amount;
        // The body sipped 25 of the plum in its mouth; the lying plum took
        // the 5 it lacked and is done; the drink took none.
        assert_eq!([0, 2, 3, 4, 8].map(amount), [125, 95, 250, 0, 495]);
        assert!(Fill::read(writes[1].get(3).unwrap()).done);
    }

    #[test]
    fn things_pour_into_a_pool_beside_the_earth_or_onto_the_floor_and_puddles_join() {
        // Body 0 at (1, 1) holds in hand 9 a mop, 10, asked to pour into
        // pool 5 beside it, which has room. Thing 11 lying at (4, 4) pours
        // onto the floor, into puddle 12 there; thing 13 at (6, 6) onto dry
        // floor, a puddle made for it; thing 14 into the earth, 8. Puddles
        // 15 and 16 lie on one tile, (7, 7), and join; film 17 is dry; 18
        // pours, holding no water. Nothing dries.
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let pour = |into: Entity, floor| Pour { into, floor }.to_words();
        let tile = |x, y| Tile::at(x, y).to_words();
        let reads = [
            column(Sweat::WORDS as u32, &[]),
            column(Seep::WORDS as u32, &[]),
            column(0, &[(8, &[])]),
            column(Drink::WORDS as u32, &[]),
            column(
                Walker::WORDS as u32,
                &[(
                    0,
                    &Walker {
                        x: 1,
                        y: 1,
                        ..Walker::default()
                    }
                    .to_words(),
                )],
            ),
            column(
                Tile::WORDS as u32,
                &[
                    (5, &tile(2, 1)),
                    (11, &tile(4, 4)),
                    (12, &tile(4, 4)),
                    (13, &tile(6, 6)),
                    (15, &tile(7, 7)),
                    (16, &tile(7, 7)),
                    (18, &tile(8, 8)),
                ],
            ),
            column(0, &[]),
            column(
                Attached::WORDS as u32,
                &[(9, &link(0, PART)), (10, &link(9, HELD))],
            ),
            column(Health::WORDS as u32, &[]),
            column(0, &[]),
            column(Puddle::WORDS as u32, &[(12, &[0]), (15, &[0]), (16, &[0])]),
            column(
                Film::WORDS as u32,
                &[(
                    17,
                    &Film {
                        on: Entity::new(0, 0),
                    }
                    .to_words(),
                )],
            ),
            column(Sole::WORDS as u32, &[]),
            column(
                Pour::WORDS as u32,
                &[
                    (10, &pour(Entity::new(5, 0), false)),
                    (11, &pour(Entity::NONE, true)),
                    (13, &pour(Entity::NONE, true)),
                    (14, &pour(Entity::new(8, 0), false)),
                    (18, &pour(Entity::NONE, true)),
                ],
            ),
        ];
        let water = |amount, most| Water { amount, most }.to_words();
        let start = [
            (5, water(10, 100)),
            (8, water(500, 10_000)),
            (10, water(50, 600)),
            (11, water(30, 100)),
            (12, water(5, 0)),
            (13, water(20, 100)),
            (14, water(40, 100)),
            (15, water(3, 0)),
            (16, water(4, 0)),
            (17, water(0, 100)),
        ];
        let pairs: Vec<(u32, &[u32])> = start
            .iter()
            .map(|(slot, words)| (*slot, &words[..]))
            .collect();
        let mut writes = [
            column(Water::WORDS as u32, &pairs),
            column(Fill::WORDS as u32, &[]),
            column(Puddle::WORDS as u32, &[]),
        ];
        let config = BTreeMap::from([("sip".to_string(), 25)]);
        let commands =
            run_system(system("water").as_ref(), &reads, &mut writes, 20, &config).unwrap();
        let amount = |slot| Water::read(writes[0].get(slot).unwrap()).amount;
        assert_eq!(
            [5, 8, 10, 11, 12, 13, 14, 15, 16, 17].map(amount),
            [35, 525, 25, 5, 30, 0, 15, 7, 0, 0]
        );
        // The joined puddle and the dry film taken away; the water poured
        // onto dry floor lies in a puddle made there, so none is lost.
        assert_eq!(despawned(&commands), vec![16, 17]);
        let made: Vec<Vec<(u32, Vec<u32>)>> = commands
            .iter()
            .filter_map(|command| match command {
                Command::Spawn(components) => Some(components.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(made.len(), 1);
        assert!(made[0].contains(&(0, water(20, 0).to_vec())), "{made:?}");
    }
    #[test]
    fn a_little_water_over_a_hole_falls_in_and_clings_to_the_floor_beside_it() {
        // Two puddles of fifty, less than clings (D-497): one on floor, one
        // over a hole at (1, 0), a puddle made of it on the level below.
        // Both levels are open ground. With no hole the ground is not even
        // looked at, and both lie.
        let level = |z: u32, first: u32| {
            let mut words = vec![0, 0, z];
            words.push(first);
            words.extend([0; 15]);
            words
        };
        let ground = |z: u32| {
            let mut words = vec![0, 0, z, 0];
            words.extend([0; 16]);
            words
        };
        let water = |amount| Water { amount, most: 0 }.to_words().to_vec();
        let tile = |x| Tile::at(x, 0).to_words().to_vec();
        let run = |hole: u32| {
            let water_system = system("water");
            Run::of(water_system.as_ref())
                .with("Chunk", 20, &[(0, ground(0)), (1, ground(1))])
                .with("Air", 19, &[(0, level(0, hole)), (1, level(1, 0))])
                .with("Puddle", Puddle::WORDS, &[(2, vec![0]), (3, vec![0])])
                .with("Water", Water::WORDS, &[(2, water(50)), (3, water(50))])
                .with("Tile", Tile::WORDS, &[(2, tile(0)), (3, tile(1))])
                .run(
                    4,
                    &BTreeMap::from(
                        [("full", 2000), ("cling", 300), ("least", 10), ("fall", 200)]
                            .map(|(key, value)| (key.to_string(), value)),
                    ),
                )
                .unwrap()
        };
        let held = |ran: &antwika_test_kit::Ran, slot| ran.value("Water", slot).unwrap()[0];
        let still = run(0);
        assert_eq!((held(&still, 2), held(&still, 3)), (50, 50));
        let fell = run(1 << 1);
        assert_eq!((held(&fell, 2), held(&fell, 3)), (50, 0));
        assert_eq!(despawned(&fell.commands), vec![3], "dry");
        let below = Tile { x: 1, y: 0, z: 1 }.to_words().to_vec();
        let made = |command: &Command| match command {
            Command::Spawn(parts) => parts.iter().any(|(_, words)| *words == below),
            _ => false,
        };
        assert!(fell.commands.iter().any(made), "{:?}", fell.commands);
    }
}
