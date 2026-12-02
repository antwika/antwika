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
//! A dwarf's needs are its body's: hungry when low on energy, which it
//! burns living, walking and digging and gets back only by eating
//! (D-79); thirsty when low on water, which it sweats away and gets back
//! only by drinking at the pool; tired when low on rest, which it gets
//! back only asleep (D-80). A dwarf that sees another lying spent picks
//! up a mushroom and feeds it.
//!
//! The colony decides; the shared systems do the rest (D-70). Its three
//! systems:
//!
//! - `tasks` is the dwarves' and the trader's minds: it picks each
//!   dwarf's task and where it heads, mines, and asks every hand for
//!   what it should do next (its Grip).
//! - `market` brings meals into the trader's larder now and then, and
//!   sets the price by how many the larder has.
//! - `sprout` starts a mushroom growing on open floor now and then; it
//!   grows from the earth, where the heat of the dwarves' work went
//!   (D-79).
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

/// A dwarf's inner life: its temper and mood (D-82).
mod mind;
mod talk;

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use antwika_domain::storage::ColumnRef;
use common_components::grid::{Grid, beside, in_sight, reached};
use common_components::hold::{INSIDE, LOOSE, Links, PUT, TAKE, alive, near, works};
use common_components::rules::{entity, split, value_mut};
use common_components::speech::{CHAT as CHAT_TALK, GOSSIP, HELP};
use common_components::terrain::{SIDE, Terrain, set_rock};
use common_components::{
    Attached, Chunk, Deed, Destination, Drink, Ear, Energy, Exertion, Food, Grip, Grow, Hand,
    Health, Heard, Hide, Lie, Mouth, Number, Position, Recall, Rest, Size, Solid, Stomach, Tile,
    Utterance, Walker, Water,
};
use components::{
    Bed, Chatter, Coin, Colony, Dwarf, Face, Fond, Key, Lode, Market, Meal, Mood, Pick, Pool,
    Purse, Regard, Temper, Trader,
};
use std::collections::{BTreeMap, BTreeSet};

/// Tasks.
const MINE: u32 = 0;
const DRINK: u32 = 1;
const EAT: u32 = 2;
const SLEEP: u32 = 3;
const FEED: u32 = 4;
const CHAT: u32 = 5;
/// How long a cry for help is heeded after it is heard (D-92).
const CALLED: u32 = 300;
/// How far a dwarf sees another lying spent.
const SIGHT: u32 = 6;

/// Ticks to mine a tile.
const DIG: u32 = 45;
/// The energy a tick of digging takes, and that a meal and a mushroom
/// hold when grown, and draw from the earth a tick while they grow.
const DIG_WORK: u32 = 1;
const MEAL_ENERGY: u32 = 1200;
const MUSHROOM_ENERGY: u32 = 800;
const MEAL_GROWTH: u32 = 6;
const MUSHROOM_GROWTH: u32 = 4;
/// One mined tile in this many turns up a mushroom.
const MUSHROOM_ODDS: u32 = 12;
/// Ticks between two chances of a mushroom sprouting, and the most
/// mushrooms the cave holds.
const SPROUT_EVERY: u64 = 100;
const MOST_MUSHROOMS: usize = 12;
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
                        (
                            TRADE_ENERGY,
                            Energy {
                                amount: 0,
                                most: MEAL_ENERGY,
                            }
                            .to_words(),
                        ),
                        (TRADE_GROW, Grow { rate: MEAL_GROWTH }.to_words()),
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

/// The faces kernel (D-83): each dwarf's face shows its mood, and its
/// heart shows while a dwarf it thinks warmly of stands beside it.
pub struct Faces;

impl CpuKernel for Faces {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let [attached, moods, regards, walkers, fonds] =
            [0, 1, 2, 3, 4].map(|index| kernel.read(index));
        let links = Links::new(attached.slots, attached.values, kernel.generations());
        let [faces, hides] = kernel.writes() else {
            return Err(1);
        };
        let mood_of = |body: u32| moods.get(body).map_or(0, |words| Mood::read(words).level);
        let at = |body: u32| {
            walkers
                .get(body)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y))
        };
        for (part, words) in faces.entries() {
            let mood = links.body(part).map_or(0, mood_of);
            Face {
                look: mind::look(mood),
            }
            .write(words);
        }
        for (part, words) in hides.entries() {
            let body = links.body(part).filter(|_| fonds.get(part).is_some());
            let near_friend = body.is_some_and(|body| {
                regards
                    .values
                    .chunks(Regard::WORDS)
                    .map(Regard::read)
                    .any(|regard| {
                        regard.who.slot == body
                            && regard.warmth >= mind::FOND
                            && at(body)
                                .zip(at(regard.whom.slot))
                                .is_some_and(|(a, b)| near(a, b))
                    })
            });
            Hide {
                hidden: !near_friend,
            }
            .write(words);
        }
        Ok(())
    }
}

/// The sprout kernel. Settings: the cave's `width` and `height`.
pub struct Sprout;

impl CpuKernel for Sprout {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let setting = |key, default| u32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", 40), setting("height", 30));
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let (foods, solids, tiles) = (kernel.read(0), kernel.read(1), kernel.read(2));
        if !tick.is_multiple_of(SPROUT_EVERY) || foods.slots.len() >= MOST_MUSHROOMS {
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

/// The tasks kernel.
pub struct Tasks;

/// The tiles of the first level whose bits are set in a column of
/// chunk-shaped bits, rows from `rows` on, each with the slot it is in.
/// The cave's chunks set no bits past its edge.
fn bits(column: &mut WriteColumn<'_>, rows: usize) -> Vec<(u32, (i32, i32))> {
    let mut set = Vec::new();
    for (slot, words) in column.entries() {
        let [cx, cy, z] = [0, 1, 2].map(|i| words.get(i).copied().unwrap_or(0).cast_signed());
        let level = words.get(rows..).unwrap_or_default().iter().take(16);
        for (row, &bits) in level.enumerate().filter(|_| z == 0) {
            for bit in (0..16).filter(|&bit| bits >> bit & 1 == 1) {
                let x = cx.saturating_mul(SIDE).saturating_add(bit);
                let y = cy
                    .saturating_mul(SIDE)
                    .saturating_add(i32::try_from(row).unwrap_or(0));
                set.push((slot, (x, y)));
            }
        }
    }
    set
}

/// Clears the bit of `tile` in chunk-shaped bits whose rows start at
/// `rows`.
fn clear_bit(words: &mut [u32], rows: usize, tile: (i32, i32)) {
    let row = usize::try_from(tile.1.rem_euclid(SIDE)).unwrap_or(0);
    let bit = u32::try_from(tile.0.rem_euclid(SIDE)).unwrap_or(0);
    words
        .get_mut(rows.saturating_add(row))
        .into_iter()
        .for_each(|bits| *bits &= !(1u32 << bit));
}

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

/// Adds `change` to what `who` will come to feel for `whom` this tick.
fn warm(warming: &mut BTreeMap<(u32, u32), i32>, key: (u32, u32), change: i32) {
    let warmth = warming.entry(key).or_default();
    *warmth = warmth.saturating_add(change);
}

/// The tile a destination names.
fn at_of(destination: &Destination) -> (i32, i32) {
    (destination.x, destination.y)
}

/// How much a dwarf wants each thing (D-81): the drive to work of one
/// with no temper of its own, the bonus for keeping on with what it does,
/// and the cost of a tile to walk. What a coin costs it, how much it
/// cares and how tiredness weighs are its temper's (D-82).
const WORK: i32 = 150;
const INERTIA: i32 = 100;
const DISTANCE: i32 = 4;
/// The least water a pool tile must hold to be worth drinking from.
const WET: u32 = 200;
/// How much thirst and hunger weigh, in thousandths.
const THIRST: i32 = 1000;
const HUNGER: i32 = 1000;

/// How urgent a need is: the square of how empty the body is of it, in
/// thousandths of full, so a nearly empty body wants it most; weighed.
fn urgency(amount: u32, most: u32, weight: i32) -> i32 {
    let empty = i64::from(most.saturating_sub(amount))
        .saturating_mul(1000)
        .checked_div(i64::from(most))
        .unwrap_or(0);
    let wanted = empty
        .saturating_mul(empty)
        .saturating_mul(i64::from(weight))
        .checked_div(1_000_000)
        .unwrap_or(0);
    i32::try_from(wanted).unwrap_or(i32::MAX)
}

/// One thing a dwarf could do now: the task, where, whom it would feed
/// and what it would pay, and how much it wants to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    task: u32,
    at: Option<(i32, i32)>,
    aid: u32,
    price: u32,
    score: i32,
}

impl Choice {
    /// Work, which needs no place yet.
    const WORK: Self = Self {
        task: MINE,
        at: None,
        aid: u32::MAX,
        price: 0,
        score: WORK,
    };

    /// Whether this is what `doing` is already doing: the same task, the
    /// same patient when feeding, the same place for anything but work.
    fn same(&self, doing: &Self) -> bool {
        self.task == doing.task
            && match self.task {
                MINE => true,
                FEED | CHAT => self.aid == doing.aid,
                _ => self.at == doing.at,
            }
    }
}

/// The choice a dwarf makes: the one it wants most, what it is doing
/// already counting a little more; of equals, the first.
fn choose(choices: &[Choice], doing: &Choice) -> Choice {
    choices
        .iter()
        .copied()
        .rev()
        .max_by_key(|choice| {
            choice
                .score
                .saturating_add(if choice.same(doing) { INERTIA } else { 0 })
        })
        .unwrap_or(Choice::WORK)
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
            waters,
            walkers,
            solids,
            tiles,
            pool_marks,
            beds,
            foods,
            markets,
            attached,
            deeds,
            hands,
            coins,
            meals,
            traders,
            mouths,
            memories,
            purses,
            picks,
            energies,
            rests,
            tempers,
            healths,
            stomachs,
            chatters,
            heards,
        ] = [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24,
        ]
        .map(|index| kernel.read(index));
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let thing = |slot| entity(generations, slot);
        let links = Links::new(attached.slots, attached.values, generations);
        // Only parts that work are any use (D-90).
        let whole = |part: u32| works(&links, healths, part);
        let mouth_of = |body| {
            links
                .parts(body)
                .into_iter()
                .find(|&part| mouths.get(part).is_some() && whole(part))
        };
        let hands_of = |body| -> Vec<u32> {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| hands.get(part).is_some() && whole(part))
                .collect()
        };
        // What a body has eaten and not yet digested.
        let digesting = |body| -> u32 {
            links
                .parts(body)
                .into_iter()
                .filter(|&part| stomachs.get(part).is_some())
                .filter_map(|part| energies.get(part).map(|words| Energy::read(words).amount))
                .fold(0, u32::saturating_add)
        };
        let mut grid = Grid::new(width, height);
        for (_, tile) in tiles_of(solids.slots, tiles) {
            grid.set_blocked(tile, true);
        }
        let pools = tiles_of(pool_marks.slots, tiles);
        let water_in = |slot: u32| {
            waters
                .get(slot)
                .map_or(0, |words| Water::read(words).amount)
        };
        let bed_at = tiles_of(beds.slots, tiles);
        // What each dwarf heard said lately, and whose cries for help
        // (D-92).
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let heard: Vec<Heard> = heards
            .values
            .chunks(Heard::WORDS)
            .map(Heard::read)
            .collect();
        let called: BTreeSet<(u32, u32)> = heard
            .iter()
            .filter(|heard| heard.topic == HELP && now.wrapping_sub(heard.said) <= CALLED)
            .map(|heard| (heard.who.slot, heard.speaker.slot))
            .collect();
        // What each heard said last tick, by who heard it.
        let mut lately: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
        for one in heard
            .into_iter()
            .filter(|heard| now.wrapping_sub(heard.said) == 2)
        {
            lately.entry(one.who.slot).or_default().push(one);
        }
        // What each dwarf remembers, by who remembers it (D-78).
        let mut minds: BTreeMap<u32, Vec<Recall>> = BTreeMap::new();
        for words in memories.values.chunks(Recall::WORDS) {
            let memory = Recall::read(words);
            minds.entry(memory.who.slot).or_default().push(memory);
        }
        // The gold in purses, for the readout: the world as it is.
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
        let [
            dwarves,
            destinations,
            colonies,
            numbers,
            grips,
            exertions,
            drinks,
            lies,
            moods,
            regards,
            chunks,
            lodes,
        ] = kernel.writes()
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
        for &(_, tile) in &rock {
            grid.set_blocked(tile, true);
        }
        let Some(state) = colonies.values.get_mut(..Colony::WORDS) else {
            return Ok(());
        };
        let mut colony = Colony::read(state);
        let mut commands = Vec::new();
        let mut asked: Vec<(u32, Grip)> = Vec::new();
        // Dwarves at the stall that have paid and hold out an empty hand.
        let mut buyers: Vec<u32> = Vec::new();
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
        // Dwarves lying spent, where they lie, and those already being
        // fed by another.
        let fallen: Vec<(u32, (i32, i32))> = dwarves
            .slots
            .iter()
            .filter(|&&slot| {
                energies
                    .get(slot)
                    .is_some_and(|words| Energy::read(words).amount == 0)
            })
            .filter_map(|&slot| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y)))
            })
            .collect();
        // Every dwarf as it was: where, at what, working or not, and whom
        // it was feeding; and what each feels for each other (D-82).
        let others: Vec<(u32, (i32, i32), Dwarf)> = dwarves
            .slots
            .iter()
            .zip(dwarves.values.chunks(Dwarf::WORDS))
            .filter_map(|(&slot, words)| {
                let walker = Walker::read(walkers.get(slot)?);
                Some((slot, (walker.x, walker.y), Dwarf::read(words)))
            })
            .collect();
        let bonds: BTreeMap<(u32, u32), (u32, i32)> = regards
            .entries()
            .map(|(slot, words)| {
                let regard = Regard::read(words);
                ((regard.who.slot, regard.whom.slot), (slot, regard.warmth))
            })
            .collect();
        let warmth = |who: u32, whom: u32| bonds.get(&(who, whom)).map_or(0, |&(_, warmth)| warmth);
        let mut warming: BTreeMap<(u32, u32), i32> = BTreeMap::new();
        let mut aided: Vec<u32> = dwarves
            .values
            .chunks(Dwarf::WORDS)
            .map(Dwarf::read)
            .filter(|dwarf| dwarf.task == FEED)
            .map(|dwarf| dwarf.aid.slot)
            .collect();
        // What each dwarf asks of its body: to drink from, to lie down.
        let mut drinking: Vec<(u32, Entity)> = Vec::new();
        let mut lying_down: Vec<u32> = Vec::new();
        for (slot, value) in dwarves.entries() {
            let (Some(walker), Some(target_words)) = (
                walkers.get(slot).map(Walker::read),
                value_mut(destinations, slot),
            ) else {
                continue;
            };
            let mut dwarf = Dwarf::read(value);
            let mut target = Destination::read(target_words);
            let here = (walker.x, walker.y);
            // Its hands: the last does the work, the first holds the
            // purse while there are two or more. With one, the purse lies
            // on the ground within reach, and the dwarf carries it where
            // it must; with none, it holds nothing.
            let its_hands = hands_of(slot);
            // Its body's energy, water and rest, which its needs come
            // from: weak below a quarter of its energy, and with none left
            // it lies where it fell and does nothing; asleep, it does
            // nothing until it wakes.
            let energy = energies
                .get(slot)
                .map_or(Energy { amount: 1, most: 1 }, Energy::read);
            let spent = energy.amount == 0;
            let weak = energy.amount.saturating_mul(4) < energy.most;
            let water = waters
                .get(slot)
                .map_or(Water { amount: 1, most: 1 }, Water::read);
            let rest = rests.get(slot).map_or(
                Rest {
                    amount: 1,
                    most: 1,
                    asleep: false,
                },
                Rest::read,
            );
            // Its temper and mood, and what moves the mood this tick
            // (D-82): hardship, seeing another fallen, being fed.
            let temper = tempers.get(slot).map_or(mind::EVEN, Temper::read);
            let mood = value_mut(moods, slot).map_or(0, |words| Mood::read(words).level);
            let mut feeling: i32 = 0;
            let (thirsty, starving, weary) = (
                urgency(water.amount, water.most, THIRST),
                // Hunger counts what is in the stomach as eaten (D-90).
                urgency(
                    energy
                        .amount
                        .saturating_add(digesting(slot))
                        .min(energy.most),
                    energy.most,
                    HUNGER,
                ),
                urgency(
                    rest.amount,
                    rest.most,
                    i32::try_from(temper.sloth).unwrap_or(0),
                ),
            );
            // Lonely, it wants company (D-92).
            let company = chatters.get(slot).map_or(
                Chatter {
                    company: 1,
                    most: 1,
                    ..Chatter::default()
                },
                Chatter::read,
            );
            let lonely = urgency(company.company, company.most, mind::SOCIAL);
            // What it heard said to it last tick: talk warms it to the
            // speaker; gossip moves it toward the speaker's feeling for
            // another, if it thinks well of the speaker.
            let fresh = |topic: u32| {
                lately
                    .get(&slot)
                    .into_iter()
                    .flatten()
                    .filter(move |heard| heard.topic == topic)
            };
            for talk in fresh(CHAT_TALK) {
                feeling = feeling.saturating_add(mind::CHATTED);
                warm(&mut warming, (slot, talk.speaker.slot), mind::WARM_CHAT);
            }
            for talk in fresh(GOSSIP) {
                feeling = feeling.saturating_add(mind::CHATTED);
                if warmth(slot, talk.speaker.slot) >= 0 {
                    let change = talk.feeling.checked_div(mind::HEARSAY).unwrap_or(0);
                    warm(&mut warming, (slot, talk.about.slot), change);
                }
            }
            if thirsty.max(starving).max(weary).max(lonely) > mind::HARD {
                feeling = feeling.saturating_add(mind::HARDSHIP);
            }
            if fallen
                .iter()
                .any(|&(other, at)| other != slot && in_sight(&grid, here, at, SIGHT))
            {
                feeling = feeling.saturating_add(mind::DISTRESS);
            }
            let fed = links
                .parts(slot)
                .into_iter()
                .filter(|&part| mouths.get(part).is_some())
                .any(|part| links.held_by(part).is_some());
            let feeder = others
                .iter()
                .find(|(_, _, other)| other.task == FEED && other.aid.slot == slot)
                .map(|&(other, ..)| other);
            if let Some(feeder) = feeder.filter(|_| spent && fed) {
                feeling = feeling.saturating_add(mind::FED_BY_ANOTHER);
                warm(&mut warming, (slot, feeder), mind::FED_ME);
            }
            if spent || rest.asleep {
                asked.extend(its_hands.iter().map(|&hand| (hand, IDLE)));
                dwarf.working = false;
                dwarf.write(value);
                value_mut(moods, slot).into_iter().for_each(|words| {
                    Mood {
                        level: mind::moved(mood, feeling, tick),
                    }
                    .write(words)
                });
                continue;
            }
            let worker = its_hands.last().copied();
            let keeper = its_hands.first().copied().filter(|_| its_hands.len() >= 2);
            let one_handed = worker.is_some() && keeper.is_none();
            let mouth = mouth_of(slot);
            let in_hand = worker.and_then(|hand| links.held_by(hand));
            let in_mouth = mouth.and_then(|part| links.held_by(part));
            // What it remembers: its own purse and pick, and the coins
            // and mushrooms it knows of, as it last saw them. What its
            // hands and mouth hold it knows by touch.
            // What it was told by a dwarf it thinks ill of, it does not
            // believe (D-92).
            let recalled: Vec<Recall> = minds
                .remove(&slot)
                .unwrap_or_default()
                .into_iter()
                .filter(|memory| memory.told == Entity::NONE || warmth(slot, memory.told.slot) >= 0)
                .collect();
            let own = |kind: ColumnRef<'_>| {
                recalled
                    .iter()
                    .find(|memory| memory.mine && kind.get(memory.what.slot).is_some())
                    .copied()
            };
            let (my_purse, my_pick) = (own(purses), own(picks));
            let purse_entity = my_purse.map_or(Entity::NONE, |memory| memory.what);
            let purse = purse_entity.slot;
            let lies_at = |memory: Option<Recall>| {
                memory
                    .filter(|memory| memory.how == LOOSE && !memory.gone)
                    .map(|memory| (memory.x, memory.y))
            };
            // Where it last saw a thing of its own it has since lost.
            let lost = |memory: Option<Recall>| {
                memory
                    .filter(|memory| memory.gone)
                    .map(|memory| (memory.x, memory.y))
            };
            let purse_kept = keeper.is_some_and(|hand| links.held_by(hand) == Some(purse));
            let purse_carried = in_hand == Some(purse);
            let purse_at = lies_at(my_purse);
            let purse_near = purse_at.is_some_and(|at| near(at, here));
            let purse_far = purse_at.is_some() && !purse_near;
            let known = |kind: ColumnRef<'_>, how: u32, by: Entity| -> Vec<(u32, (i32, i32))> {
                recalled
                    .iter()
                    .filter(|memory| {
                        !memory.gone
                            && memory.how == how
                            && memory.by == by
                            && kind.get(memory.what.slot).is_some()
                    })
                    .map(|memory| (memory.what.slot, (memory.x, memory.y)))
                    .collect()
            };
            let wallet: Vec<u32> = known(coins, INSIDE, purse_entity)
                .into_iter()
                .map(|(coin, _)| coin)
                .collect();
            let mushrooms = known(foods, LOOSE, Entity::NONE);
            let ground_coins = known(coins, LOOSE, Entity::NONE);
            // Coins it can get at now, and coins it could bring to pay.
            let open = if purse_kept || purse_near {
                wallet.clone()
            } else {
                Vec::new()
            };
            let owned = purse_kept || purse_carried || purse_at.is_some();
            let spendable = if owned { count(&wallet) } else { 0 };
            // A coin the hand put in the till last tick has been paid.
            let deed = worker
                .and_then(|hand| deeds.get(hand))
                .map_or(Deed::default(), Deed::read);
            if deed.done && deed.act == PUT && deed.into == till && is(coins, Some(deed.item.slot))
            {
                dwarf.paid = dwarf.paid.saturating_add(1);
            }
            // What its hand did last tick that pleased it: food into its
            // mouth, a coin into its purse.
            let pleased = |kind: ColumnRef<'_>, into: Entity| {
                deed.done
                    && deed.act == PUT
                    && deed.into == into
                    && kind.get(deed.item.slot).is_some()
            };
            let own_mouth = mouth_of(slot).map_or(Entity::NONE, thing);
            for (kind, into, joy) in [
                (meals, own_mouth, mind::ATE_MEAL),
                (foods, own_mouth, mind::ATE_MUSHROOM),
                (coins, purse_entity, mind::FOUND_GOLD),
            ] {
                if pleased(kind, into) {
                    feeling = feeling.saturating_add(joy);
                }
            }
            let edible = |item: Option<u32>| {
                item.filter(|&item| is(meals, Some(item)) || is(foods, Some(item)))
            };
            let (food_in_hand, eating) = (edible(in_hand), edible(in_mouth));
            // A meal handed over settles what was paid for it.
            if (is(meals, food_in_hand) || is(meals, eating)) && dwarf.price > 0 {
                dwarf.paid = dwarf.paid.saturating_sub(dwarf.price);
                dwarf.price = 0;
            }
            let can_buy = stall
                .filter(|stall| {
                    stall.stock > 0 && worker.is_some() && spendable >= stall.market.price
                })
                .map(|stall| (stall.tile, stall.market.price));
            let stop = |dwarf: &mut Dwarf, target: &mut Destination, task: u32| {
                *dwarf = Dwarf {
                    task,
                    progress: 0,
                    working: false,
                    aid: Entity::NONE,
                    ..*dwarf
                };
                target.set = false;
            };
            // What it could do now, each scored (D-81): a need by how empty
            // its body is of it, less how far it must go and what it must
            // pay; work by a steady drive; feeding a fallen dwarf it sees,
            // by care. What it does already counts a little more, so it
            // does not flit from one thing to another, and it does not
            // leave a meal half eaten or half paid for.
            let has_food =
                in_hand.is_some_and(|item| is(foods, Some(item)) || is(meals, Some(item)));
            let away = |at: (i32, i32)| {
                i32::try_from(at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)))
                    .unwrap_or(i32::MAX)
                    .saturating_mul(DISTANCE)
            };
            let open_to_me = |tile: (i32, i32)| {
                !claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            let option = |task, at: (i32, i32), score: i32| Choice {
                task,
                at: Some(at),
                aid: u32::MAX,
                price: 0,
                score: score.saturating_sub(away(at)),
            };
            let mut choices = vec![Choice {
                score: mind::bent(temper.work, mood),
                ..Choice::WORK
            }];
            // Drinking takes a mouth, and a pool tile nearly dry is not
            // worth going to.
            choices.extend(
                pools
                    .iter()
                    .filter(|&&(pool, _)| mouth.is_some() && water_in(pool) >= WET)
                    .map(|&(_, at)| option(DRINK, at, thirsty)),
            );
            if mouth.is_some() && worker.is_some() {
                choices.extend(can_buy.map(|(at, cost)| {
                    let paying = i32::try_from(cost)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(i32::try_from(temper.thrift).unwrap_or(0));
                    Choice {
                        price: cost,
                        ..option(EAT, at, starving.saturating_sub(paying))
                    }
                }));
                // A mushroom it can see is grown: at least half full.
                let ripe = |mushroom: u32| {
                    energies
                        .get(mushroom)
                        .map(Energy::read)
                        .is_some_and(|energy| energy.amount.saturating_mul(2) >= energy.most)
                };
                choices.extend(
                    mushrooms
                        .iter()
                        .filter(|&&(mushroom, at)| ripe(mushroom) && open_to_me(at))
                        .map(|&(_, at)| option(EAT, at, starving)),
                );
            }
            choices.extend(
                bed_at
                    .iter()
                    .filter(|(_, at)| open_to_me(*at))
                    .map(|&(_, at)| option(SLEEP, at, weary)),
            );
            // A fallen dwarf it cannot see it may have heard cry out.
            let heard_of = |other: u32| called.contains(&(slot, other));
            if worker.is_some() && (has_food || !mushrooms.is_empty()) {
                choices.extend(
                    fallen
                        .iter()
                        .filter(|&&(other, at)| {
                            other != slot
                                && (dwarf.aid.slot == other || !aided.contains(&other))
                                && (in_sight(&grid, here, at, SIGHT) || heard_of(other))
                        })
                        // Care, bent by mood, and warmer for a friend.
                        .map(|&(other, at)| {
                            let care = mind::bent(temper.care, mood)
                                .saturating_add(warmth(slot, other).checked_div(2).unwrap_or(0));
                            Choice {
                                aid: other,
                                ..option(FEED, at, care)
                            }
                        }),
                );
            }
            // Company: the dwarf it thinks most warmly of, nearest first,
            // and not one it thinks ill of (D-92).
            let friend = others
                .iter()
                .filter(|&&(other, _, _)| {
                    other != slot
                        && warmth(slot, other) >= 0
                        && !fallen.iter().any(|&(down, _)| down == other)
                })
                .max_by_key(|&&(other, at, _)| {
                    (warmth(slot, other), std::cmp::Reverse(away(at)), other)
                });
            choices.extend(
                friend
                    .filter(|_| mouth.is_some())
                    .map(|&(other, at, _)| Choice {
                        aid: other,
                        ..option(CHAT, at, lonely)
                    }),
            );
            let doing = Choice {
                task: dwarf.task,
                at: target.set.then(|| at_of(&target)),
                aid: dwarf.aid.slot,
                price: dwarf.price,
                score: 0,
            };
            let woke = dwarf.task == SLEEP && rest.amount >= rest.most;
            let busy = eating.is_some()
                || (dwarf.task == EAT && (dwarf.paid > 0 || food_in_hand.is_some()));
            let chosen = choose(&choices, &doing);
            if !busy && !chosen.same(&doing) {
                stop(&mut dwarf, &mut target, chosen.task);
                if let Some((x, y)) = chosen.at.filter(|_| chosen.task != MINE) {
                    target = Destination::to(x, y);
                }
                (dwarf.paid, dwarf.price) = (0, chosen.price);
                if chosen.task == FEED {
                    dwarf.aid = thing(chosen.aid);
                    aided.push(chosen.aid);
                }
                if chosen.task == CHAT {
                    dwarf.aid = thing(chosen.aid);
                }
            }
            // Talking: it follows its friend, and stops beside it.
            let friend_at = others
                .iter()
                .find(|&&(other, _, _)| dwarf.task == CHAT && thing(other) == dwarf.aid)
                .map(|&(_, at, _)| at);
            if let Some((x, y)) = friend_at {
                target = Destination::to(x, y);
                target.set = !near((x, y), here);
            }
            // Feeding: food to the patient's mouth, or a mushroom fetched
            // first; done once the patient has food in its mouth or is up.
            let patient_at = fallen
                .iter()
                .find(|&&(other, _)| dwarf.task == FEED && thing(other) == dwarf.aid)
                .map(|&(_, at)| at);
            let patient_mouth = mouth_of(dwarf.aid.slot);
            let fed = patient_mouth.is_some_and(|part| links.held_by(part).is_some());
            let nearest_mushroom = mushrooms
                .iter()
                .min_by_key(|(_, at)| at.0.abs_diff(here.0).max(at.1.abs_diff(here.1)))
                .copied();
            if dwarf.task == FEED {
                match (patient_at.filter(|_| !fed), has_food, nearest_mushroom) {
                    (Some((x, y)), true, _) | (Some(_), false, Some((_, (x, y)))) => {
                        target = Destination::to(x, y);
                    }
                    _ => stop(&mut dwarf, &mut target, MINE),
                }
            }
            let buying = dwarf.task == EAT && dwarf.price > 0;
            let pick = my_pick.map_or(u32::MAX, |memory| memory.what.slot);
            let pick_at = lies_at(my_pick);
            let pick_near = pick_at.is_some_and(|at| near(at, here));
            let pick_far = pick_at.is_some() && !pick_near;
            // Where a one-handed miner keeps its purse: by its pick.
            let purse_by_pick = purse_at.zip(pick_at).is_some_and(|(a, b)| near(a, b));
            let near_coins: Vec<u32> = ground_coins
                .iter()
                .filter(|(_, at)| near(*at, here))
                .map(|&(coin, _)| coin)
                .collect();
            let gathering = dwarf.task == MINE
                && (purse_kept || purse_near)
                && worker.is_some()
                && (!near_coins.is_empty() || is(coins, in_hand));
            // A miner that has lost its pick or its purse looks for it
            // round where it last saw it: somewhere open there, picked
            // anew each time it gets there.
            let held = |item: u32| in_hand == Some(item) || purse_kept && item == purse;
            let missing = [(my_pick, pick), (my_purse, purse)]
                .into_iter()
                .find_map(|(memory, item)| lost(memory).filter(|_| !held(item)));
            let search = missing
                .filter(|_| dwarf.task == MINE && worker.is_some())
                .map(|last| {
                    let looking =
                        target.set && near(last, at_of(&target)) && here != at_of(&target);
                    if looking {
                        at_of(&target)
                    } else {
                        let random = random_u32(seed, tick, slot, 1);
                        let offset = |shift: u32| {
                            i32::try_from((random >> shift).checked_rem(3).unwrap_or(1))
                                .unwrap_or(0)
                                .saturating_sub(1)
                        };
                        let spot = (
                            last.0.saturating_add(offset(0)),
                            last.1.saturating_add(offset(2)),
                        );
                        if grid.open(spot) { spot } else { last }
                    }
                });
            // What it must fetch first: a one-handed dwarf its purse, to
            // keep by it or to pay with, then a miner its pick.
            let fetch = if dwarf.task == FEED {
                None
            } else if search.is_some() {
                search
            } else if one_handed && purse_far && (buying || dwarf.task == MINE) {
                purse_at
            } else if dwarf.task == MINE && !gathering && in_hand != Some(pick) && pick_far {
                pick_at
            } else {
                None
            };
            if let Some((x, y)) = fetch {
                target = Destination::to(x, y);
                dwarf.progress = 0;
            }
            let at = (target.x, target.y);
            let taken = |tile: (i32, i32)| {
                claimed
                    .iter()
                    .any(|&(other, claim)| other != slot && claim == tile)
            };
            // Work picks its own place: the nearest free rock, if the
            // one it had is gone or it has none yet.
            let gone =
                fetch.is_none() && dwarf.task == MINE && !rock.iter().any(|(_, tile)| *tile == at);
            if gone {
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
                // Ore it can reach first, then any rock.
                let found = dig(&|tile| ore.contains(&tile)).or_else(|| dig(&|_| true));
                target = found.map_or(Destination::default(), |(x, y)| Destination::to(x, y));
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
            let paying = dwarf.task == EAT && at_stall && arrived;
            // What the working hand does next.
            let mut work = IDLE;
            if dwarf.task == FEED {
                // Into the patient's mouth when beside it; otherwise the
                // mushroom it stands on taken up, anything else put down.
                let beside_patient = patient_at.is_some_and(|at| near(at, here));
                work = match (in_hand, patient_mouth) {
                    (Some(food), Some(part)) if has_food && beside_patient => {
                        put(food, thing(part))
                    }
                    (Some(_), _) if has_food => IDLE,
                    (Some(other), _) => down(other),
                    (None, _) => mushrooms
                        .iter()
                        .find(|(_, tile)| *tile == here)
                        .map_or(IDLE, |&(mushroom, _)| take(mushroom)),
                };
            } else if let Some(food) = food_in_hand {
                // Into the mouth, once it is empty.
                work = mouth
                    .filter(|_| in_mouth.is_none())
                    .map_or(IDLE, |part| put(food, thing(part)));
            } else if eating.is_some() {
                // Eating what is in its mouth.
            } else if paying && dwarf.paid < dwarf.price {
                // Coin by coin from the purse into the till, anything
                // else, the purse it carried too, put down first.
                work = match in_hand {
                    Some(coin) if is(coins, Some(coin)) => put(coin, till),
                    Some(other) => down(other),
                    None => open.first().map_or(IDLE, |&coin| take(coin)),
                };
            } else if paying {
                // Paid: an empty hand held out for the meal.
                work = in_hand.map_or(IDLE, down);
                buyers.extend(worker.filter(|_| in_hand.is_none()));
            } else if buying && one_handed && purse_near {
                // The purse in hand, to carry to the stall.
                work = in_hand.map_or(take(purse), down);
            } else if dwarf.task == EAT && arrived {
                let mushroom = mushrooms.iter().find(|(_, tile)| *tile == at);
                work = match in_hand {
                    Some(other) => down(other),
                    None => mushroom.map_or(IDLE, |&(mushroom, _)| take(mushroom)),
                };
            } else if gathering {
                work = match in_hand {
                    Some(coin) if is(coins, Some(coin)) => put(coin, purse_entity),
                    Some(other) => down(other),
                    None => near_coins.first().map_or(IDLE, |&coin| take(coin)),
                };
            } else if dwarf.task == MINE {
                // The pick in hand; a one-handed dwarf first brings its
                // purse to where the pick is and sets it down there.
                work = match in_hand {
                    Some(held) if held == purse && pick_far => IDLE,
                    Some(held) if held == purse => down(purse),
                    Some(_) if one_handed && purse_far => in_hand.map_or(IDLE, down),
                    Some(_) => in_hand.filter(|&held| held != pick).map_or(IDLE, down),
                    None if one_handed && purse_near && !purse_by_pick => take(purse),
                    None if pick_near && !(one_handed && purse_far) => take(pick),
                    None => IDLE,
                };
            }
            worker.into_iter().for_each(|hand| asked.push((hand, work)));
            // The other hand keeps hold of the purse, taking it up again
            // if it lies within reach.
            if let Some(hand) = keeper {
                let grab = links.held_by(hand).is_none() && purse_near;
                asked.push((hand, if grab { take(purse) } else { IDLE }));
            }
            // At the pool it drinks; in bed it lies down to sleep.
            if dwarf.task == DRINK && arrived {
                feeling = feeling.saturating_add(mind::DRINKING);
                let pool = pools.iter().find(|(_, tile)| *tile == at);
                drinking.extend(pool.map(|&(pool, _)| (slot, thing(pool))));
            }
            if dwarf.task == SLEEP && arrived {
                lying_down.push(slot);
            }
            dwarf.working = match dwarf.task {
                EAT => eating.is_some(),
                CHAT => friend_at.is_some_and(|at| near(at, here)),
                MINE => arrived && in_hand == Some(pick) && !gathering && fetch.is_none(),
                _ => arrived,
            };
            // Weak, it works at half pace; digging is exertion.
            if dwarf.working && (!weak || tick.is_multiple_of(2)) {
                dwarf.progress = dwarf.progress.saturating_add(1);
            }
            if dwarf.working && dwarf.task == MINE {
                value_mut(exertions, slot)
                    .into_iter()
                    .for_each(|words| Exertion { amount: DIG_WORK }.write(words));
            }
            match dwarf.task {
                MINE if dwarf.progress >= DIG => {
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
                        let mined =
                            u32::try_from(tile.1.saturating_mul(width).saturating_add(tile.0))
                                .unwrap_or(0);
                        colony.mined = colony.mined.saturating_add(1);
                        // A thing lying on the mined tile, with `more`.
                        let lying = |kind, words, more: &[(u32, Vec<u32>)]| {
                            let parts = vec![
                                (kind, words),
                                (SPAWN_ATTACHED, Attached::default().to_words()),
                                (SPAWN_TILE, Tile::at(tile.0, tile.1).to_words()),
                                (SPAWN_POSITION, Position::at(tile.0, tile.1).to_words()),
                            ];
                            PluginCommand::Spawn([parts, more.to_vec()].concat())
                        };
                        if ore.contains(&tile) {
                            colony.gold = colony.gold.saturating_add(ORE_GOLD);
                            commands.extend(
                                (0..ORE_GOLD)
                                    .map(|mark| lying(SPAWN_COIN, Coin { mark }.to_words(), &[])),
                            );
                        }
                        if random_u32(seed, tick, mined, 0).is_multiple_of(MUSHROOM_ODDS) {
                            // A mushroom starts empty and grows.
                            let empty = Energy {
                                amount: 0,
                                most: MUSHROOM_ENERGY,
                            };
                            commands.push(lying(
                                SPAWN_FOOD,
                                Vec::new(),
                                &[
                                    (SPAWN_ENERGY, empty.to_words()),
                                    (
                                        SPAWN_GROW,
                                        Grow {
                                            rate: MUSHROOM_GROWTH,
                                        }
                                        .to_words(),
                                    ),
                                ],
                            ));
                        }
                    }
                    stop(&mut dwarf, &mut target, MINE);
                }
                _ => {}
            }
            claimed.retain(|(other, _)| *other != slot);
            if target.set {
                claimed.push((slot, (target.x, target.y)));
            }
            // Woken rested in its bed, or missing its things.
            if woke {
                feeling = feeling.saturating_add(mind::WOKE_RESTED);
            }
            if missing.is_some() {
                feeling = feeling.saturating_add(mind::LOSS);
            }
            // Working beside another, it warms to it.
            if dwarf.working && dwarf.task == MINE {
                for &(other, at, them) in &others {
                    if other != slot && them.working && them.task == MINE && near(at, here) {
                        warm(&mut warming, (slot, other), mind::WORKED_BESIDE);
                    }
                }
            }
            value_mut(moods, slot).into_iter().for_each(|words| {
                Mood {
                    level: mind::moved(mood, feeling, tick),
                }
                .write(words)
            });
            dwarf.write(value);
            target.write(target_words);
        }
        // The trader serves the first dwarf that has paid: takes a meal
        // from the larder, then hands it over.
        let larder = stall.map_or(Entity::NONE, |stall| stall.market.larder);
        for (trader, hand) in traders
            .slots
            .iter()
            .filter_map(|&trader| Some((trader, hands_of(trader).first().copied()?)))
        {
            // The meals it has seen in its larder.
            let stocked: Vec<u32> = minds
                .get(&trader)
                .into_iter()
                .flatten()
                .filter(|memory| memory.how == INSIDE && memory.by == larder && !memory.gone)
                .map(|memory| memory.what.slot)
                .collect();
            let serve = match (links.held_by(hand), buyers.first()) {
                (Some(meal), Some(&buyer)) if meals.get(meal).is_some() => Grip {
                    act: PUT,
                    item: thing(meal),
                    into: thing(buyer),
                },
                (None, Some(_)) => stocked.first().map_or(IDLE, |&meal| Grip {
                    act: TAKE,
                    item: thing(meal),
                    into: Entity::NONE,
                }),
                _ => IDLE,
            };
            asked.push((hand, serve));
        }
        // What each now feels for each other: warmer or colder, or, for a
        // first time, a new regard.
        for (&(who, whom), &change) in &warming {
            match bonds.get(&(who, whom)) {
                Some(&(slot, held)) => value_mut(regards, slot).into_iter().for_each(|words| {
                    let mut regard = Regard::read(words);
                    regard.warmth = mind::warmed(held, change);
                    regard.write(words);
                }),
                None => commands.push(PluginCommand::Spawn(vec![(
                    WRITE_REGARD,
                    Regard {
                        who: thing(who),
                        whom: thing(whom),
                        warmth: mind::warmed(0, change),
                    }
                    .to_words(),
                )])),
            }
        }
        for (slot, value) in drinks.entries() {
            let from = drinking
                .iter()
                .find(|(drinker, _)| *drinker == slot)
                .map_or(Entity::NONE, |&(_, from)| from);
            Drink { from }.write(value);
        }
        for (slot, value) in lies.entries() {
            Lie {
                down: lying_down.contains(&slot),
            }
            .write(value);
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
            purse_gold,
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

/// Where `tasks` writes regards, which it spawns too.
const WRITE_REGARD: u32 = 9;
/// The components `tasks` spawns mushrooms and coins with, by their
/// place after its writes.
const SPAWN_FOOD: u32 = 12;
const SPAWN_COIN: u32 = 13;
const SPAWN_ATTACHED: u32 = 14;
const SPAWN_TILE: u32 = 15;
const SPAWN_POSITION: u32 = 16;
const SPAWN_ENERGY: u32 = 17;
const SPAWN_GROW: u32 = 18;
/// The components `market` spawns meals with.
const TRADE_MEAL: u32 = 1;
const TRADE_ATTACHED: u32 = 2;
const TRADE_TILE: u32 = 3;
const TRADE_POSITION: u32 = 4;
const TRADE_ENERGY: u32 = 5;
const TRADE_GROW: u32 = 6;

static TASKS_READS: [FfiStr; 25] = [
    FfiStr::new(Water::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Pool::NAME),
    FfiStr::new(Bed::NAME),
    FfiStr::new(Food::NAME),
    FfiStr::new(Market::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Deed::NAME),
    FfiStr::new(Hand::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Meal::NAME),
    FfiStr::new(Trader::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Recall::NAME),
    FfiStr::new(Purse::NAME),
    FfiStr::new(Pick::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Rest::NAME),
    FfiStr::new(Temper::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Stomach::NAME),
    FfiStr::new(Chatter::NAME),
    FfiStr::new(Heard::NAME),
];
static TASKS_WRITES: [FfiStr; 12] = [
    FfiStr::new(Dwarf::NAME),
    FfiStr::new(Destination::NAME),
    FfiStr::new(Colony::NAME),
    FfiStr::new(Number::NAME),
    FfiStr::new(Grip::NAME),
    FfiStr::new(Exertion::NAME),
    FfiStr::new(Drink::NAME),
    FfiStr::new(Lie::NAME),
    FfiStr::new(Mood::NAME),
    FfiStr::new(Regard::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Lode::NAME),
];
static TASKS_SPAWNS: [FfiStr; 7] = [
    FfiStr::new(Food::NAME),
    FfiStr::new(Coin::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Grow::NAME),
];
static MARKET_READS: [FfiStr; 1] = [FfiStr::new(Attached::NAME)];
static MARKET_WRITES: [FfiStr; 1] = [FfiStr::new(Market::NAME)];
static MARKET_SPAWNS: [FfiStr; 6] = [
    FfiStr::new(Meal::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Grow::NAME),
];
static SCHEMAS: [SchemaEntry; 45] = [
    Chatter::SCHEMA,
    Ear::SCHEMA,
    Heard::SCHEMA,
    Utterance::SCHEMA,
    Health::SCHEMA,
    Stomach::SCHEMA,
    Dwarf::SCHEMA,
    Water::SCHEMA,
    Rest::SCHEMA,
    Drink::SCHEMA,
    Lie::SCHEMA,
    Temper::SCHEMA,
    Mood::SCHEMA,
    Regard::SCHEMA,
    Face::SCHEMA,
    Fond::SCHEMA,
    Hide::SCHEMA,
    Colony::SCHEMA,
    Pool::SCHEMA,
    Bed::SCHEMA,
    Walker::SCHEMA,
    Destination::SCHEMA,
    Solid::SCHEMA,
    Tile::SCHEMA,
    Chunk::SCHEMA,
    Food::SCHEMA,
    Number::SCHEMA,
    Position::SCHEMA,
    Lode::SCHEMA,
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
    Mouth::SCHEMA,
    Key::SCHEMA,
    Recall::SCHEMA,
    Energy::SCHEMA,
    Exertion::SCHEMA,
    Grow::SCHEMA,
];
static SPROUT_READS: [FfiStr; 5] = [
    FfiStr::new(Food::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Size::NAME),
];
static SPROUT_SPAWNS: [FfiStr; 6] = [
    FfiStr::new(Food::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Grow::NAME),
];
static FACES_READS: [FfiStr; 5] = [
    FfiStr::new(Attached::NAME),
    FfiStr::new(Mood::NAME),
    FfiStr::new(Regard::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Fond::NAME),
];
static FACES_WRITES: [FfiStr; 2] = [FfiStr::new(Face::NAME), FfiStr::new(Hide::NAME)];
static TALK_READS: [FfiStr; 11] = [
    FfiStr::new(Dwarf::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Recall::NAME),
    FfiStr::new(Regard::NAME),
    FfiStr::new(Heard::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Food::NAME),
    FfiStr::new(Coin::NAME),
];
static TALK_WRITES: [FfiStr; 1] = [FfiStr::new(Chatter::NAME)];
static TALK_SPAWNS: [FfiStr; 3] = [
    FfiStr::new(Utterance::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Position::NAME),
];
static SYSTEMS: [SystemEntry; 5] = [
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
    SystemEntry {
        name: FfiStr::new("sprout"),
        reads: FfiSlice::new(&SPROUT_READS),
        writes: FfiSlice::new(&[]),
        spawns: FfiSlice::new(&SPROUT_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Sprout>,
    },
    SystemEntry {
        name: FfiStr::new("talk"),
        reads: FfiSlice::new(&TALK_READS),
        writes: FfiSlice::new(&TALK_WRITES),
        spawns: FfiSlice::new(&TALK_SPAWNS),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<talk::Talk>,
    },
    SystemEntry {
        name: FfiStr::new("faces"),
        reads: FfiSlice::new(&FACES_READS),
        writes: FfiSlice::new(&FACES_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Faces>,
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
    use antwika_test_kit::{column, empty, run_system, spawned};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system(index: usize) -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(index)
    }

    #[test]
    fn fail_without_their_written_columns_and_tasks_wait_for_a_colony() {
        // Sprout writes nothing, so it has nothing to miss.
        for index in [0, 1, 3, 4] {
            assert!(run_system(system(index).as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        }
        let mut writes = empty(&[
            Dwarf::WORDS,
            Destination::WORDS,
            Colony::WORDS,
            Number::WORDS,
            Grip::WORDS,
            Exertion::WORDS,
            Drink::WORDS,
            Lie::WORDS,
            Mood::WORDS,
            Regard::WORDS,
            Chunk::WORDS,
            Lode::WORDS,
        ]);
        let reads: Vec<_> = (0..25).map(|_| column(0, &[])).collect();
        run_system(system(0).as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn needs_grow_urgent_as_the_body_empties_and_dwarves_keep_on_unless_outscored() {
        assert_eq!(urgency(3000, 3000, 1000), 0);
        assert_eq!(urgency(1500, 3000, 1000), 250);
        assert_eq!(urgency(0, 3000, 700), 700);
        assert_eq!(urgency(5, 0, 1000), 0, "nothing to hold");
        let drink = Choice {
            task: DRINK,
            at: Some((1, 1)),
            score: 200,
            ..Choice::WORK
        };
        let other_pool = Choice {
            at: Some((2, 1)),
            score: 260,
            ..drink
        };
        // Mining, it goes to drink once thirst outscores work and its
        // inertia; drinking, it keeps to its pool though another scores a
        // little more.
        assert_eq!(choose(&[Choice::WORK, drink], &Choice::WORK), Choice::WORK);
        assert_eq!(
            choose(&[Choice::WORK, other_pool], &Choice::WORK),
            other_pool
        );
        assert_eq!(choose(&[Choice::WORK, drink, other_pool], &drink), drink);
        assert_eq!(choose(&[], &drink), Choice::WORK);
        let feed = |aid| Choice {
            task: FEED,
            aid,
            ..Choice::WORK
        };
        assert!(feed(3).same(&feed(3)) && !feed(3).same(&feed(4)));
    }

    #[test]
    fn dwarves_without_a_walker_or_destination_are_left_alone() {
        let colony = Colony::default().to_words();
        let dwarf = Dwarf::default().to_words();
        let reads: Vec<_> = (0..25).map(|_| column(0, &[])).collect();
        let mut writes = [
            column(Dwarf::WORDS as u32, &[(0, &dwarf)]),
            column(Destination::WORDS as u32, &[]),
            column(Colony::WORDS as u32, &[(1, &colony)]),
            column(Number::WORDS as u32, &[]),
            column(Grip::WORDS as u32, &[]),
            column(Exertion::WORDS as u32, &[]),
            column(Drink::WORDS as u32, &[]),
            column(Lie::WORDS as u32, &[]),
            column(Mood::WORDS as u32, &[]),
            column(Regard::WORDS as u32, &[]),
            column(Chunk::WORDS as u32, &[]),
            column(Lode::WORDS as u32, &[]),
        ];
        run_system(system(0).as_ref(), &reads, &mut writes, 2, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].get(0).unwrap(), &dwarf[..]);
    }

    #[test]
    fn talk_heard_warms_and_cheers_and_gossip_is_believed_of_a_friend_only() {
        // Dwarf 0 heard dwarf 1 talk and gossip about dwarf 2; it thinks
        // ill of dwarf 1, so believes it not. It heard dwarf 3 gossip
        // about dwarf 2 too, and believes that.
        let colony = Colony::default().to_words();
        let mut reads: Vec<_> = (0..25).map(|_| column(0, &[])).collect();
        reads[1] = column(Walker::WORDS as u32, &[(0, &Walker::default().to_words())]);
        let heard = |speaker, topic, feeling| {
            Heard {
                who: Entity::new(0, 0),
                speaker: Entity::new(speaker, 0),
                topic,
                about: Entity::new(2, 0),
                feeling,
                said: u32::MAX - 1,
                ..Heard::default()
            }
            .to_words()
        };
        reads[24] = column(
            Heard::WORDS as u32,
            &[
                (50, &heard(1, CHAT_TALK, 0)),
                (51, &heard(1, GOSSIP, 500)),
                (52, &heard(3, GOSSIP, 500)),
            ],
        );
        let ill = Regard {
            who: Entity::new(0, 0),
            whom: Entity::new(1, 0),
            warmth: -50,
        }
        .to_words();
        let mut writes = [
            column(Dwarf::WORDS as u32, &[(0, &Dwarf::default().to_words())]),
            column(
                Destination::WORDS as u32,
                &[(0, &Destination::default().to_words())],
            ),
            column(Colony::WORDS as u32, &[(9, &colony)]),
            column(Number::WORDS as u32, &[]),
            column(Grip::WORDS as u32, &[]),
            column(Exertion::WORDS as u32, &[]),
            column(Drink::WORDS as u32, &[]),
            column(Lie::WORDS as u32, &[]),
            column(Mood::WORDS as u32, &[(0, &Mood::default().to_words())]),
            column(Regard::WORDS as u32, &[(40, &ill)]),
            column(Chunk::WORDS as u32, &[]),
            column(Lode::WORDS as u32, &[]),
        ];
        let commands = run_system(
            system(0).as_ref(),
            &reads,
            &mut writes,
            60,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            Regard::read(writes[9].get(40).unwrap()).warmth,
            -45,
            "warmed by talk"
        );
        let spawned: Vec<Regard> = spawned(&commands)
            .iter()
            .map(|(_, words)| Regard::read(words))
            .collect();
        assert_eq!(spawned.len(), 1);
        assert_eq!((spawned[0].whom.slot, spawned[0].warmth), (2, 50));
        assert!(Mood::read(writes[8].get(0).unwrap()).level > 0, "cheered");
    }

    #[test]
    fn a_dwarf_with_food_goes_to_feed_one_it_heard_cry_out_but_cannot_see() {
        // Dwarf 0 at (1, 1) holds mushroom 6 in hand 5; dwarf 1 lies spent
        // at (30, 1), far out of sight, and cried for help.
        let colony = Colony::default().to_words();
        let mut reads: Vec<_> = (0..25).map(|_| column(0, &[])).collect();
        let walker = |x| {
            Walker {
                x,
                y: 1,
                ..Walker::default()
            }
            .to_words()
        };
        reads[1] = column(Walker::WORDS as u32, &[(0, &walker(1)), (1, &walker(30))]);
        reads[6] = column(0, &[(6, &[])]);
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        reads[8] = column(
            Attached::WORDS as u32,
            &[(5, &link(0, 1)), (6, &link(5, 2))],
        );
        reads[10] = column(0, &[(5, &[])]);
        reads[18] = column(
            Energy::WORDS as u32,
            &[(1, &Energy { amount: 0, most: 9 }.to_words())],
        );
        let cry = Heard {
            who: Entity::new(0, 0),
            speaker: Entity::new(1, 0),
            topic: HELP,
            about: Entity::new(1, 0),
            said: u32::MAX - 10,
            ..Heard::default()
        }
        .to_words();
        reads[24] = column(Heard::WORDS as u32, &[(50, &cry)]);
        let dwarf = Dwarf::default().to_words();
        let to = Destination::default().to_words();
        let mut writes = [
            column(Dwarf::WORDS as u32, &[(0, &dwarf), (1, &dwarf)]),
            column(Destination::WORDS as u32, &[(0, &to), (1, &to)]),
            column(Colony::WORDS as u32, &[(9, &colony)]),
            column(Number::WORDS as u32, &[]),
            column(Grip::WORDS as u32, &[(5, &IDLE.to_words())]),
            column(Exertion::WORDS as u32, &[]),
            column(Drink::WORDS as u32, &[]),
            column(Lie::WORDS as u32, &[]),
            column(Mood::WORDS as u32, &[]),
            column(Regard::WORDS as u32, &[]),
            column(Chunk::WORDS as u32, &[]),
            column(Lode::WORDS as u32, &[]),
        ];
        run_system(
            system(0).as_ref(),
            &reads,
            &mut writes,
            60,
            &BTreeMap::new(),
        )
        .unwrap();
        let dwarf = Dwarf::read(writes[0].get(0).unwrap());
        assert_eq!((dwarf.task, dwarf.aid.slot), (FEED, 1));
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
            system(1).as_ref(),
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
