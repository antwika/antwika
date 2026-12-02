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

mod faces;
mod market;
/// A dwarf's inner life: its temper and mood (D-82).
mod mind;
mod sprout;
mod talk;
mod tasks;

use faces::Faces;
use market::Trade;
use sprout::Sprout;
use tasks::*;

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
use common_components::hold::{INSIDE, LOOSE, Links, PUT, TAKE, alive, lives, near, works};
use common_components::rules::{entity, split, value_mut};
use common_components::speech::{CHAT as CHAT_TALK, GOSSIP, HELP};
use common_components::terrain::{SIDE, Terrain, set_rock};
use common_components::{
    Attached, Chunk, Deed, Destination, Drink, Ear, Energy, Exertion, Food, Grip, Grow, Hand, Harm,
    Health, Heard, Hide, Lie, Mouth, Number, Position, Recall, Rest, Shove, Size, Solid, Stomach,
    Tile, Utterance, Vital, Walker, Water,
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

/// Where `tasks` writes regards, which it spawns too.
const WRITE_REGARD: u32 = 9;
/// The components `tasks` spawns mushrooms and coins with, by their
/// place after its writes.
const SPAWN_FOOD: u32 = 14;
const SPAWN_COIN: u32 = 15;
const SPAWN_ATTACHED: u32 = 16;
const SPAWN_TILE: u32 = 17;
const SPAWN_POSITION: u32 = 18;
const SPAWN_ENERGY: u32 = 19;
const SPAWN_GROW: u32 = 20;
/// How often a digging hand is cut, one tick of digging in so many, and
/// how badly (D-95).
const ACCIDENT: u32 = 500;
const CUT: u32 = 12;
/// How often a miserable dwarf may lash out at one beside it.
const LASH_EVERY: u64 = 120;
/// The components `market` spawns meals with.
const TRADE_MEAL: u32 = 1;
const TRADE_ATTACHED: u32 = 2;
const TRADE_TILE: u32 = 3;
const TRADE_POSITION: u32 = 4;
const TRADE_ENERGY: u32 = 5;
const TRADE_GROW: u32 = 6;

static TASKS_READS: [FfiStr; 26] = [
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
    FfiStr::new(Vital::NAME),
];
static TASKS_WRITES: [FfiStr; 14] = [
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
    FfiStr::new(Harm::NAME),
    FfiStr::new(Shove::NAME),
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
static SCHEMAS: [SchemaEntry; 46] = [
    Vital::SCHEMA,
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
static TALK_READS: [FfiStr; 12] = [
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
    FfiStr::new(Vital::NAME),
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
            Harm::WORDS,
            Shove::WORDS,
        ]);
        let reads: Vec<_> = (0..26).map(|_| column(0, &[])).collect();
        run_system(system(0).as_ref(), &reads, &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn a_dwarf_weighs_what_it_could_do_by_need_care_and_distance() {
        let weighing = Weighing {
            here: (0, 0),
            work: 150,
            thirsty: 300,
            starving: 400,
            weary: 50,
            lonely: 80,
            pools: vec![(2, 0)],
            meal: Some(((5, 0), 3, 18)),
            mushrooms: vec![(1, 1)],
            beds: vec![(10, 0)],
            patients: vec![(7, (3, 3), 500)],
            friend: Some((8, (4, 0))),
        };
        let scored: Vec<(u32, i32)> = weighing
            .choices()
            .iter()
            .map(|choice| (choice.task, choice.score))
            .collect();
        assert_eq!(
            scored,
            vec![
                (MINE, 150),
                (DRINK, 292),
                (EAT, 362),
                (EAT, 396),
                (SLEEP, 10),
                (FEED, 488),
                (CHAT, 64)
            ]
        );
        // The trader hands a meal over, fetches one, or waits.
        let thing = |slot| Entity::new(slot, 0);
        assert_eq!(serving(Some((4, true)), Some(9), None, thing).act, PUT);
        assert_eq!(serving(None, Some(9), Some(4), thing).act, TAKE);
        assert_eq!(serving(None, Some(9), None, thing), IDLE);
        assert_eq!(
            serving(Some((4, false)), Some(9), Some(5), thing),
            IDLE,
            "not a meal"
        );
        assert_eq!(serving(None, None, Some(4), thing), IDLE, "nobody to serve");
        // A thing of its own, lying or lost.
        let memory = |gone| Recall {
            gone,
            mine: true,
            x: 3,
            y: 4,
            ..Recall::default()
        };
        assert_eq!(
            (lying(Some(memory(false))), lost_at(Some(memory(false)))),
            (Some((3, 4)), None)
        );
        assert_eq!(
            (lying(Some(memory(true))), lost_at(Some(memory(true)))),
            (None, Some((3, 4)))
        );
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
        let reads: Vec<_> = (0..26).map(|_| column(0, &[])).collect();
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
            column(Harm::WORDS as u32, &[]),
            column(Shove::WORDS as u32, &[]),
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
        let mut reads: Vec<_> = (0..26).map(|_| column(0, &[])).collect();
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
            column(Harm::WORDS as u32, &[]),
            column(Shove::WORDS as u32, &[]),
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
        let mut reads: Vec<_> = (0..26).map(|_| column(0, &[])).collect();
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
            column(Harm::WORDS as u32, &[]),
            column(Shove::WORDS as u32, &[]),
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
