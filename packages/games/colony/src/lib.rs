//! The dwarf colony: dwarves that grow thirsty, hungry and tired, and see
//! to the worst need past its limit by walking to water, a meal or a
//! free bed; otherwise they mine, gold ore first if they can reach some.
//! Mined rock opens the cave and now and then turns up a mushroom; mined
//! ore drops gold coins (D-75).
//!
//! Dwarves and the trader are bodies with hands, and everything they
//! carry is a thing held in a hand or put in a container (D-76). A dwarf
//! holds its purse in one hand and its pick in the other. It mines only
//! with the pick in hand. To gather coins it puts the pick down, takes a
//! coin and puts it in the purse its other hand holds. To buy a meal it
//! takes coins from the purse one by one and puts them in the trader's
//! till; the trader takes a meal from its larder and hands it over, and
//! the dwarf eats it from its hand. A dwarf that cannot pay picks up a
//! mushroom if there is one. With fewer than two hands, a dwarf cannot
//! hold its purse and use it; with none, it cannot hold anything.
//!
//! The colony decides; the shared systems do the rest (D-70). Its three
//! systems:
//!
//! - `needs` raises each dwarf's thirst, hunger and tiredness, and lowers
//!   them while it drinks, eats or sleeps.
//! - `tasks` is the dwarves' and the trader's minds: it picks each
//!   dwarf's task and where it heads, mines, and asks every hand for
//!   what it should do next (its Grip).
//! - `market` brings meals into the trader's larder now and then, and
//!   sets the price by how many the larder has.
//!
//! The shared `grasp` does what hands are asked, as bodies can, `walk`
//! moves the dwarves, `place` draws everything and `readout` shows the
//! numbers. Settings of `tasks`: the cave's `width` and `height`; its
//! border cannot be mined.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use antwika_domain::storage::ColumnRef;
use common_components::grid::{Grid, beside, reached};
use common_components::hold::{INSIDE, LOOSE, Links, PUT, TAKE, alive, near};
use common_components::rules::{entity, split, value_mut};
use common_components::{
    Attached, Deed, Destination, Food, Grip, Hand, Number, Position, Solid, Tile, Walker, Wall,
};
use components::{Bed, Coin, Colony, Dwarf, Market, Meal, Needs, Ore, Pick, Purse, Trader, Water};

/// Tasks.
const MINE: u32 = 0;
const DRINK: u32 = 1;
const EAT: u32 = 2;
const SLEEP: u32 = 3;

/// Ticks to mine a tile and to eat.
const DIG: u32 = 45;
const MEAL: u32 = 60;
/// When a need sends a dwarf off, and how fast drinking and sleep help.
const THIRSTY: u32 = 1200;
const HUNGRY: u32 = 1500;
const TIRED: u32 = 2400;
const SIP: u32 = 25;
const REST: u32 = 5;
/// One mined tile in this many turns up a mushroom.
const MUSHROOM_ODDS: u32 = 12;
/// Coins a mined tile of ore drops.
const ORE_GOLD: u32 = 6;
/// The most meals the larder holds, and ticks between two the trader
/// brings in.
const MAX_STOCK: u32 = 6;
const RESTOCK: u32 = 600;
/// A meal's price with the larder full, and how much more each meal
/// short of full makes it.
const BASE_PRICE: u32 = 3;
const SCARCITY: u32 = 2;

/// What a meal costs with `stock` meals left.
fn price(stock: u32) -> u32 {
    MAX_STOCK
        .saturating_sub(stock)
        .saturating_mul(SCARCITY)
        .saturating_add(BASE_PRICE)
}

/// How many things are in a list, as a count.
fn count<T>(list: &[T]) -> u32 {
    u32::try_from(list.len()).unwrap_or(u32::MAX)
}

/// The market kernel.
pub struct Trade;

impl CpuKernel for Trade {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let attached = kernel.read(0);
        let generations = kernel.generations();
        let links = Links::new(attached.slots, attached.values, generations);
        let [markets] = kernel.writes() else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (_, value) in markets.entries() {
            let mut market = Market::read(value);
            let mut stock = count(&links.inside(market.larder.slot));
            market.restock = market.restock.saturating_sub(1);
            if market.restock == 0 {
                market.restock = RESTOCK;
                if stock < MAX_STOCK && alive(generations, market.larder) {
                    stock = stock.saturating_add(1);
                    let into = Attached {
                        to: market.larder,
                        how: INSIDE,
                    };
                    commands.push(PluginCommand::Spawn(vec![
                        (TRADE_MEAL, vec![]),
                        (TRADE_ATTACHED, into.to_words()),
                        (TRADE_TILE, Tile::default().to_words()),
                        (TRADE_POSITION, Position::hidden().to_words()),
                    ]));
                }
            }
            market.price = price(stock);
            market.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The needs kernel.
pub struct SeeToNeeds;

impl CpuKernel for SeeToNeeds {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let tick = kernel.tick();
        let dwarves = kernel.read(0);
        let [needs] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in needs.entries() {
            let mut need = Needs::read(value);
            let dwarf = dwarves.get(slot).map_or(Dwarf::default(), Dwarf::read);
            need.thirst = need.thirst.saturating_add(1);
            need.hunger = need
                .hunger
                .saturating_add(u32::from(tick.is_multiple_of(2)));
            need.tiredness = need.tiredness.saturating_add(1);
            match dwarf.task {
                DRINK if dwarf.working => need.thirst = need.thirst.saturating_sub(SIP),
                EAT if dwarf.working && dwarf.progress >= MEAL => need.hunger = 0,
                SLEEP if dwarf.working => need.tiredness = need.tiredness.saturating_sub(REST),
                _ => {}
            }
            need.write(value);
        }
        Ok(())
    }
}

/// The tasks kernel.
pub struct Tasks;

/// Where the entities of `slots` are, by their Tile.
fn tiles_of(slots: &[u32], tiles: ColumnRef<'_>) -> Vec<(u32, (i32, i32))> {
    slots
        .iter()
        .filter_map(|&slot| {
            let tile = Tile::read(tiles.get(slot)?);
            Some((slot, (tile.x, tile.y)))
        })
        .collect()
}

/// The task a need past its limit calls for, the worst first, if any.
fn called_for(need: &Needs, food: bool) -> Option<u32> {
    [
        (DRINK, need.thirst, THIRSTY),
        (EAT, need.hunger, HUNGRY),
        (SLEEP, need.tiredness, TIRED),
    ]
    .into_iter()
    .filter(|&(task, value, limit)| value >= limit && (task != EAT || food))
    .max_by_key(|&(_, value, limit)| value.saturating_mul(100).checked_div(limit))
    .map(|(task, ..)| task)
}

/// Asks nothing of a hand.
const IDLE: Grip = Grip {
    act: 0,
    item: Entity::NONE,
    into: Entity::NONE,
};

/// The trader's stall as `tasks` sees it this tick.
#[derive(Clone, Copy)]
struct Stall {
    tile: (i32, i32),
    market: Market,
    stock: u32,
}

impl CpuKernel for Tasks {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let [
            needs,
            walkers,
            solids,
            tiles,
            rocks,
            waters,
            beds,
            foods,
            ores,
            markets,
            attached,
            deeds,
            hands,
            coins,
            meals,
            traders,
        ] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15].map(|index| kernel.read(index));
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let thing = |slot| entity(generations, slot);
        let links = Links::new(attached.slots, attached.values, generations);
        let loose = |slot: &(u32, (i32, i32))| {
            links
                .of(slot.0)
                .is_some_and(|attached| attached.how == LOOSE)
        };
        let hands_of = |body| -> Vec<u32> {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| hands.get(part).is_some())
                .collect()
        };
        let mut grid = Grid::new(width, height);
        for (_, tile) in tiles_of(solids.slots, tiles) {
            grid.set_blocked(tile, true);
        }
        let mut rock = tiles_of(rocks.slots, tiles);
        let pools = tiles_of(waters.slots, tiles);
        let bed_at = tiles_of(beds.slots, tiles);
        let mut mushrooms: Vec<_> = tiles_of(foods.slots, tiles)
            .into_iter()
            .filter(loose)
            .collect();
        let ground_coins: Vec<_> = tiles_of(coins.slots, tiles)
            .into_iter()
            .filter(loose)
            .collect();
        let ore: Vec<(i32, i32)> = tiles_of(ores.slots, tiles)
            .into_iter()
            .map(|(_, tile)| tile)
            .collect();
        let stall = tiles_of(markets.slots, tiles)
            .into_iter()
            .next()
            .and_then(|(slot, tile)| {
                let market = Market::read(markets.get(slot)?);
                let stock = count(&links.inside(market.larder.slot));
                Some(Stall {
                    tile,
                    market,
                    stock,
                })
            });
        let till = stall.map_or(Entity::NONE, |stall| stall.market.till);
        let [dwarves, destinations, colonies, numbers, grips] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = Vec::new();
        let mut asked: Vec<(u32, Grip)> = Vec::new();
        // Dwarves at the stall that have paid and hold out an empty hand.
        let mut buyers: Vec<u32> = Vec::new();
        let mut held_gold = 0u64;
        let inner = |(x, y): (i32, i32)| {
            x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
        };
        let is = |column: ColumnRef<'_>, item: Option<u32>| {
            item.is_some_and(|item| column.get(item).is_some())
        };
        // Where every dwarf is headed, so two do not pick the same tile.
        let mut claimed: Vec<(u32, (i32, i32))> = destinations
            .slots
            .iter()
            .zip(destinations.values.chunks(Destination::WORDS))
            .map(|(&slot, words)| (slot, Destination::read(words)))
            .filter(|(_, destination)| destination.set)
            .map(|(slot, destination)| (slot, (destination.x, destination.y)))
            .collect();
        for (slot, value) in dwarves.entries() {
            let (Some(walker), Some(target_words)) = (
                walkers.get(slot).map(Walker::read),
                value_mut(destinations, slot),
            ) else {
                continue;
            };
            let need = needs.get(slot).map_or(Needs::default(), Needs::read);
            let mut dwarf = Dwarf::read(value);
            let mut target = Destination::read(target_words);
            let here = (walker.x, walker.y);
            // Its hands: the last does the work, the first holds the
            // purse while there are two or more.
            let its_hands = hands_of(slot);
            let worker = its_hands.last().copied();
            let keeper = its_hands.first().copied().filter(|_| its_hands.len() >= 2);
            let in_hand = worker.and_then(|hand| links.held_by(hand));
            let purse = dwarf.purse.slot;
            let purse_held = alive(generations, dwarf.purse)
                && keeper.is_some_and(|hand| links.held_by(hand) == Some(purse));
            let wallet: Vec<u32> = links
                .inside(purse)
                .into_iter()
                .filter(|&item| coins.get(item).is_some())
                .collect();
            held_gold = held_gold.saturating_add(u64::from(count(&wallet)));
            let usable = if purse_held { wallet } else { Vec::new() };
            // A coin the hand put in the till last tick has been paid.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            if deed.done && deed.act == PUT && deed.into == till && is(coins, Some(deed.item.slot))
            {
                dwarf.paid = dwarf.paid.saturating_add(1);
            }
            let food_held = in_hand.filter(|&item| is(meals, Some(item)) || is(foods, Some(item)));
            // A meal handed over settles what was paid for it.
            if is(meals, food_held) && dwarf.price > 0 {
                dwarf.paid = dwarf.paid.saturating_sub(dwarf.price);
                dwarf.price = 0;
            }
            let can_buy = stall
                .filter(|stall| {
                    stall.stock > 0 && worker.is_some() && count(&usable) >= stall.market.price
                })
                .map(|stall| (stall.tile, stall.market.price));
            let stop = |dwarf: &mut Dwarf, target: &mut Destination, task: u32| {
                *dwarf = Dwarf {
                    task,
                    progress: 0,
                    working: false,
                    ..*dwarf
                };
                target.set = false;
            };
            // The worst need past its limit takes over from mining.
            if dwarf.task == MINE {
                let food = can_buy.is_some() || (worker.is_some() && !mushrooms.is_empty());
                called_for(&need, food)
                    .into_iter()
                    .for_each(|task| stop(&mut dwarf, &mut target, task));
            }
            // Its pick, if it lies somewhere: a miner fetches it first.
            let pick = dwarf.pick.slot;
            let pick_lies = alive(generations, dwarf.pick)
                && links.of(pick).is_some_and(|attached| attached.how == LOOSE);
            let pick_at = tiles.get(pick).map(Tile::read).map(|tile| (tile.x, tile.y));
            let near_coins: Vec<u32> = ground_coins
                .iter()
                .filter(|(_, at)| near(*at, here))
                .map(|&(coin, _)| coin)
                .collect();
            let gathering = dwarf.task == MINE
                && purse_held
                && worker.is_some()
                && (!near_coins.is_empty() || is(coins, in_hand));
            let fetching = dwarf.task == MINE
                && worker.is_some()
                && in_hand != Some(pick)
                && pick_lies
                && !gathering
                && pick_at.is_some_and(|at| !near(at, here));
            if fetching {
                let (x, y) = pick_at.unwrap_or(here);
                target = Destination { x, y, set: true };
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            let taken = |tile: (i32, i32)| {
                claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            let at_stall = target.set && stall.is_some_and(|stall| stall.tile == at);
            // A target that went away, or none yet: the nearest free one.
            let gone = !fetching
                && match dwarf.task {
                    MINE => !rock.iter().any(|(_, tile)| *tile == at),
                    EAT => {
                        food_held.is_none()
                            && !at_stall
                            && !mushrooms.iter().any(|(_, tile)| *tile == at)
                    }
                    _ => !target.set,
                };
            if gone {
                let free = |tiles: &[(u32, (i32, i32))], tile: (i32, i32)| {
                    tiles.iter().any(|(_, at)| *at == tile) && !taken(tile)
                };
                // The nearest free rock it can mine, of those `worth` it.
                let dig = |worth: &dyn Fn((i32, i32)) -> bool| {
                    let fits = |tile: (i32, i32), stand| {
                        worth(tile) && inner(tile) && beside(tile, stand) && !taken(tile)
                    };
                    grid.route(here, |stand| {
                        rock.iter().any(|(_, tile)| fits(*tile, stand))
                    })
                    .and_then(|(_, stand)| {
                        rock.iter()
                            .map(|(_, tile)| *tile)
                            .find(|tile| fits(*tile, stand))
                    })
                };
                let found = match dwarf.task {
                    // Ore it can reach first, then any rock.
                    MINE => dig(&|tile| ore.contains(&tile)).or_else(|| dig(&|_| true)),
                    DRINK => pools.first().map(|(_, pool)| *pool),
                    EAT => match can_buy {
                        Some((tile, cost)) => {
                            (dwarf.paid, dwarf.price) = (0, cost);
                            Some(tile)
                        }
                        None => grid
                            .route(here, |tile| free(&mushrooms, tile))
                            .map(|(_, tile)| tile),
                    },
                    _ => grid
                        .route(here, |tile| free(&bed_at, tile))
                        .map(|(_, tile)| tile),
                };
                target = found.map_or(Destination::default(), |(x, y)| Destination {
                    x,
                    y,
                    set: true,
                });
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            let at_stall = target.set && stall.is_some_and(|stall| stall.tile == at);
            let arrived = target.set && reached(&grid, here, at);
            let put = |item: u32, into: Entity| Grip {
                act: PUT,
                item: thing(item),
                into,
            };
            let take = |item: u32| Grip {
                act: TAKE,
                item: thing(item),
                into: Entity::NONE,
            };
            let down = |item: u32| put(item, Entity::NONE);
            let paying = dwarf.task == EAT && at_stall && arrived && food_held.is_none();
            // What the working hand does next.
            let mut work = IDLE;
            if food_held.is_some() {
                // Eating from the hand.
            } else if paying && dwarf.paid < dwarf.price {
                match in_hand {
                    Some(coin) if is(coins, Some(coin)) => work = put(coin, till),
                    Some(other) => work = down(other),
                    None => work = usable.first().map_or(IDLE, |&coin| take(coin)),
                }
            } else if paying {
                // Paid: an empty hand held out for the meal.
                work = in_hand.map_or(IDLE, down);
                buyers.extend(worker.filter(|_| in_hand.is_none()));
            } else if dwarf.task == EAT && arrived {
                match in_hand {
                    Some(other) => work = down(other),
                    None => {
                        let mushroom = mushrooms.iter().find(|(_, tile)| *tile == at);
                        work = mushroom.map_or(IDLE, |&(mushroom, _)| take(mushroom));
                    }
                }
            } else if gathering {
                work = match in_hand {
                    Some(coin) if is(coins, Some(coin)) => put(coin, dwarf.purse),
                    Some(other) => down(other),
                    None => near_coins.first().map_or(IDLE, |&coin| take(coin)),
                };
            } else if dwarf.task == MINE {
                // The pick in hand, or anything else put down for it.
                work = match in_hand {
                    Some(_) => in_hand.filter(|&held| held != pick).map_or(IDLE, down),
                    None if pick_lies && pick_at.is_some_and(|at| near(at, here)) => take(pick),
                    None => IDLE,
                };
            }
            worker.into_iter().for_each(|hand| asked.push((hand, work)));
            // The other hand keeps hold of the purse, taking it up again
            // if it lies within reach.
            let purse_lies = links
                .of(purse)
                .is_some_and(|attached| attached.how == LOOSE)
                && tiles
                    .get(purse)
                    .map(Tile::read)
                    .is_some_and(|tile| near((tile.x, tile.y), here));
            if let Some(hand) = keeper {
                let grab = links.held_by(hand).is_none() && purse_lies;
                asked.push((hand, if grab { take(purse) } else { IDLE }));
            }
            dwarf.working = match dwarf.task {
                EAT => food_held.is_some(),
                MINE => arrived && in_hand == Some(pick) && !gathering && !fetching,
                _ => arrived,
            };
            if dwarf.working {
                dwarf.progress = dwarf.progress.saturating_add(1);
            }
            match dwarf.task {
                MINE if dwarf.progress >= DIG => {
                    for (mined, tile) in rock.extract_if(.., |(_, tile)| *tile == at) {
                        commands.push(PluginCommand::Despawn(entity(generations, mined)));
                        colony.mined = colony.mined.saturating_add(1);
                        let lying = |kind, words| {
                            PluginCommand::Spawn(vec![
                                (kind, words),
                                (SPAWN_ATTACHED, Attached::default().to_words()),
                                (
                                    SPAWN_TILE,
                                    Tile {
                                        x: tile.0,
                                        y: tile.1,
                                    }
                                    .to_words(),
                                ),
                                (SPAWN_POSITION, Position::at(tile.0, tile.1).to_words()),
                            ])
                        };
                        if ore.contains(&tile) {
                            colony.gold = colony.gold.saturating_add(ORE_GOLD);
                            commands.extend(
                                (0..ORE_GOLD)
                                    .map(|mark| lying(SPAWN_COIN, Coin { mark }.to_words())),
                            );
                        }
                        if random_u32(seed, tick, mined, 0).is_multiple_of(MUSHROOM_ODDS) {
                            commands.push(lying(SPAWN_FOOD, Vec::new()));
                        }
                    }
                    stop(&mut dwarf, &mut target, MINE);
                }
                DRINK if need.thirst == 0 => stop(&mut dwarf, &mut target, MINE),
                EAT if need.hunger == 0 => {
                    food_held.into_iter().for_each(|eaten| {
                        commands.push(PluginCommand::Despawn(entity(generations, eaten)));
                        mushrooms.retain(|&(mushroom, _)| mushroom != eaten);
                    });
                    stop(&mut dwarf, &mut target, MINE);
                }
                SLEEP if need.tiredness == 0 => stop(&mut dwarf, &mut target, MINE),
                _ => {}
            }
            claimed.retain(|(other, _)| *other != slot);
            if target.set {
                claimed.push((slot, (target.x, target.y)));
            }
            dwarf.write(value);
            target.write(target_words);
        }
        // The trader serves the first dwarf that has paid: takes a meal
        // from the larder, then hands it over.
        let larder = stall.map_or(Entity::NONE, |stall| stall.market.larder);
        for hand in traders
            .slots
            .iter()
            .filter_map(|&trader| hands_of(trader).first().copied())
        {
            let serve = match (links.held_by(hand), buyers.first()) {
                (Some(meal), Some(&buyer)) if meals.get(meal).is_some() => Grip {
                    act: PUT,
                    item: thing(meal),
                    into: thing(buyer),
                },
                (None, Some(_)) => links
                    .inside(larder.slot)
                    .first()
                    .map_or(IDLE, |&meal| Grip {
                        act: TAKE,
                        item: thing(meal),
                        into: Entity::NONE,
                    }),
                _ => IDLE,
            };
            asked.push((hand, serve));
        }
        for (hand, value) in grips.entries() {
            let grip = asked
                .iter()
                .find(|(asked, _)| *asked == hand)
                .map_or(IDLE, |(_, grip)| *grip);
            grip.write(value);
        }
        colony.write(state);
        let shown = [
            u64::from(colony.mined),
            held_gold,
            u64::from(stall.map_or(0, |stall| stall.market.price)),
            u64::from(stall.map_or(0, |stall| stall.stock)),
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

/// The components `tasks` spawns mushrooms and coins with, by their
/// place after its writes.
const SPAWN_FOOD: u32 = 5;
const SPAWN_COIN: u32 = 6;
const SPAWN_ATTACHED: u32 = 7;
const SPAWN_TILE: u32 = 8;
const SPAWN_POSITION: u32 = 9;
/// The components `market` spawns meals with.
const TRADE_MEAL: u32 = 1;
const TRADE_ATTACHED: u32 = 2;
const TRADE_TILE: u32 = 3;
const TRADE_POSITION: u32 = 4;

static NEEDS_READS: [FfiStr; 1] = [FfiStr::new(Dwarf::NAME)];
static NEEDS_WRITES: [FfiStr; 1] = [FfiStr::new(Needs::NAME)];
static TASKS_READS: [FfiStr; 16] = [
    FfiStr::new(Needs::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Wall::NAME),
    FfiStr::new(Water::NAME),
    FfiStr::new(Bed::NAME),
    FfiStr::new(Food::NAME),
    FfiStr::new(Ore::NAME),
    FfiStr::new(Market::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Deed::NAME),
    FfiStr::new(Hand::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Meal::NAME),
    FfiStr::new(Trader::NAME),
];
static TASKS_WRITES: [FfiStr; 5] = [
    FfiStr::new(Dwarf::NAME),
    FfiStr::new(Destination::NAME),
    FfiStr::new(Colony::NAME),
    FfiStr::new(Number::NAME),
    FfiStr::new(Grip::NAME),
];
static TASKS_SPAWNS: [FfiStr; 5] = [
    FfiStr::new(Food::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
];
static MARKET_READS: [FfiStr; 1] = [FfiStr::new(Attached::NAME)];
static MARKET_WRITES: [FfiStr; 1] = [FfiStr::new(Market::NAME)];
static MARKET_SPAWNS: [FfiStr; 4] = [
    FfiStr::new(Meal::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
];
static SCHEMAS: [SchemaEntry; 24] = [
    Dwarf::SCHEMA,
    Needs::SCHEMA,
    Colony::SCHEMA,
    Water::SCHEMA,
    Bed::SCHEMA,
    Walker::SCHEMA,
    Destination::SCHEMA,
    Solid::SCHEMA,
    Tile::SCHEMA,
    Wall::SCHEMA,
    Food::SCHEMA,
    Number::SCHEMA,
    Position::SCHEMA,
    Ore::SCHEMA,
    Market::SCHEMA,
    Attached::SCHEMA,
    Deed::SCHEMA,
    Hand::SCHEMA,
    Grip::SCHEMA,
    Coin::SCHEMA,
    Meal::SCHEMA,
    Trader::SCHEMA,
    Pick::SCHEMA,
    Purse::SCHEMA,
];
static SYSTEMS: [SystemEntry; 3] = [
    SystemEntry {
        name: FfiStr::new("needs"),
        reads: FfiSlice::new(&NEEDS_READS),
        writes: FfiSlice::new(&NEEDS_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<SeeToNeeds>,
    },
    SystemEntry {
        name: FfiStr::new("tasks"),
        reads: FfiSlice::new(&TASKS_READS),
        writes: FfiSlice::new(&TASKS_WRITES),
        spawns: FfiSlice::new(&TASKS_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Tasks>,
    },
    SystemEntry {
        name: FfiStr::new("market"),
        reads: FfiSlice::new(&MARKET_READS),
        writes: FfiSlice::new(&MARKET_WRITES),
        spawns: FfiSlice::new(&MARKET_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Trade>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_colony"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, empty, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system(index: usize) -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(index)
    }

    #[test]
    fn fail_without_their_written_columns_and_tasks_wait_for_a_colony() {
        for index in 0..3 {
            assert!(run_system(system(index).as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        }
        let mut writes = empty(&[
            Dwarf::WORDS,
            Destination::WORDS,
            Colony::WORDS,
            Number::WORDS,
            Grip::WORDS,
        ]);
        let reads: Vec<_> = (0..16).map(|_| column(0, &[])).collect();
        run_system(system(1).as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn the_worst_need_past_its_limit_calls_unless_there_is_no_food() {
        let need = |thirst, hunger, tiredness| Needs {
            thirst,
            hunger,
            tiredness,
        };
        assert_eq!(called_for(&need(0, 0, 0), true), None);
        assert_eq!(called_for(&need(THIRSTY, HUNGRY * 2, 0), true), Some(EAT));
        assert_eq!(
            called_for(&need(THIRSTY, HUNGRY * 2, 0), false),
            Some(DRINK)
        );
    }

    #[test]
    fn dwarves_without_a_walker_or_destination_are_left_alone() {
        let colony = Colony::default().to_words();
        let dwarf = Dwarf::default().to_words();
        let reads: Vec<_> = (0..16).map(|_| column(0, &[])).collect();
        let mut writes = [
            column(Dwarf::WORDS as u32, &[(0, &dwarf)]),
            column(Destination::WORDS as u32, &[]),
            column(Colony::WORDS as u32, &[(1, &colony)]),
            column(Number::WORDS as u32, &[]),
            column(Grip::WORDS as u32, &[]),
        ];
        run_system(system(1).as_ref(), &reads, &mut writes, 2, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].get(0).unwrap(), &dwarf[..]);
    }

    #[test]
    fn the_trader_brings_meals_into_its_larder_and_prices_by_them() {
        let market = |restock, larder| {
            Market {
                price: 0,
                restock,
                larder: Entity::new(larder, 0),
                till: Entity::NONE,
            }
            .to_words()
        };
        let inside = Attached {
            to: Entity::new(9, 0),
            how: INSIDE,
        }
        .to_words();
        // Market 0's larder 9 has two meals and gets a third; market 1's
        // larder is gone, so nothing comes.
        let reads = [column(
            Attached::WORDS as u32,
            &[(3, &inside), (4, &inside)],
        )];
        let mut writes = [column(
            Market::WORDS as u32,
            &[(0, &market(1, 9)), (1, &market(1, 99))],
        )];
        let commands = run_system(
            system(2).as_ref(),
            &reads,
            &mut writes,
            10,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(commands.len(), 1);
        let read = |slot| Market::read(writes[0].get(slot).unwrap());
        assert_eq!(
            (read(0).price, read(0).restock),
            (BASE_PRICE + 3 * SCARCITY, RESTOCK)
        );
        assert_eq!(read(1).price, BASE_PRICE + MAX_STOCK * SCARCITY);
    }
}
