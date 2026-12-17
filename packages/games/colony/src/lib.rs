//! The dwarf colony: dwarves that grow thirsty, hungry and tired, and see
//! to the worst need past its limit by walking to water, a meal or a
//! free bed; otherwise they mine. Mined rock opens the cave and now and
//! then turns up a mushroom; mined ore leaves a lump of ore, and coins are
//! minted of bars at the mint, for the colony's coffer (D-75, D-172).
//!
//! Dwarves and the trader are bodies with hands, and everything they
//! carry is a thing held in a hand or put in a container (D-76). Its
//! hands are each as able as another: the one that holds something works
//! with it (D-174). It keeps its coins in a purse of its own, if it has
//! one made, or else in its pack. It mines only
//! with the pick in hand, a steel one faster (D-114). Every thing is of a
//! kind in the world's catalogue, which says what it weighs and does
//! (D-109). Coins lie in stacks, one to a place, that hands split and
//! grasp merges (D-106). Mining leaves stones and lumps of ore (D-110).
//! Each dwarf wears a backpack with a waterskin it fills at the pool and
//! sips from anywhere (D-111, D-112); picked mushrooms rot (D-113).
//! It gathers ore and stone into its pack while it mines, and crafts at
//! the forge, the anvil and the mason's bench by the recipes in the
//! world: steel bars, steel picks, stone blocks (D-115). Its cave has
//! levels above and below: a dwarf with nothing to mine takes a stair to
//! rock, or opens the way, channelling a floor, or a roof from a stool,
//! and building a stair of stone blocks (D-116). To buy a meal it takes
//! what it owes from its purse or pack at once and puts it in the
//! trader's till; the trader takes a meal from its larder and hands it
//! over, and the dwarf eats it from its hand. A dwarf that cannot pay
//! picks up a mushroom if there is one. With no hand, it cannot hold
//! anything.
//!
//! A dwarf's needs are its body's: hungry when low on energy, which it
//! burns living, walking and digging and gets back only by eating
//! (D-79); thirsty when low on water, which it sweats away and gets back
//! only by drinking at the pool; tired when low on rest, which it gets
//! back only asleep (D-80). A dwarf that sees another lying spent picks
//! up a mushroom and feeds it.
//!
//! The colony decides; the shared systems do the rest (D-70). Its
//! systems:
//!
//! - `tasks` is the dwarves' and the trader's minds: it picks each
//!   dwarf's task and where it heads, and asks every hand for what it
//!   should do next (its Grip). It decides; others do (D-100):
//! - `dig` digs for a dwarf `tasks` left mining at its rock with its
//!   pick, turns up coins and mushrooms, and keeps the colony's counts.
//! - `feel` moves each dwarf's mood and what it feels for the others by
//!   what it saw, heard, was given and did, and has the miserable shove.
//! - `heed` weighs how vividly each remembers each thing, food the more
//!   the hungrier, anything by what was felt seeing it, for the shared
//!   `perceive` to forget the least vivid first (D-105).
//! - `craft` works a crafting dwarf's recipe at its workshop, taking
//!   the makings from its pack and putting what it makes in its pack or
//!   the workshop's store (D-115).
//! - `talk` and `faces` speak and show feelings (D-92, D-83).
//! - `market` brings meals into the trader's larder now and then, and
//!   sets the price by how many the larder has.
//! - `slip` rolls, for each step onto wet floor or with wet feet, whether
//!   the dwarf slips and falls, and hurts the part it lands on (D-217).
//! - `sprout` starts a mushroom growing on open floor each time it
//!   runs, which the composition has be now and then (D-97); it grows
//!   from the earth, where the heat of the dwarves' work went (D-79).
//!
//! The shared `grasp` does what hands are asked, as bodies can, `walk`
//! moves the dwarves, `place` draws everything and `readout` shows the
//! numbers. Settings of `tasks`: the cave's `width` and `height`; its
//! border cannot be mined; and what weighs in a choice (D-103):
//! `inertia`, what keeping on with a task counts; `distance`, what a
//! tile to walk costs; `wet`, the least water a pool tile is worth
//! going to; and `thirst`, `hunger` and `social`, how much each need
//! weighs, as for `feel`. Each defaults to the constant of its name.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// Taking things apart (D-163).
mod apart;
/// Newcomers: migrants and children (D-145).
mod arrive;
mod burn;
/// The colony's catalogue of things (D-109).
mod catalogue;
/// Crafting at workshops (D-115).
mod craft;
mod dig;
mod discover;
mod faces;
mod feel;
/// Trees on the surface, growing and sowing (D-153).
mod grove;
mod heed;
mod injury;
/// The architect's layouts, solved by wave function collapse (D-332).
mod layout;
/// The colony's maps: distance fields, traffic and needs (D-245).
pub mod maps;
mod market;
/// A dwarf's inner life: its temper and mood (D-82).
mod mind;
mod nature;
/// The colony's plan, drafted by its architect (D-125).
mod plan;
mod policy;
mod practice;
mod prices;
/// What dwarves own, the treasury, and how the colony governs itself
/// (D-164 to D-171).
mod slip;
mod society;
mod space;
mod sprout;
mod talk;
mod tasks;
/// The roles dwarves take up and drop as the colony needs (D-124, D-152).
mod trades;
mod tuning;
/// Leisure, and the pastimes that build it up (D-143).
mod unwind;
/// Picks and tools that wear with work (D-142).
mod wear;

use arrive::{Arrive, ArriveReads, ArriveWrites};
use burn::{Burn, BurnReads, BurnWrites};
use craft::{Craft, CraftReads, CraftWrites, makings, supply};
use dig::{Dig, DigReads, DigWrites};
use discover::{Discover, DiscoverReads, DiscoverWrites};
use faces::{Faces, FacesReads, FacesWrites};
use feel::{Feel, FeelReads, FeelWrites};
use grove::{Grove, GroveReads, GroveWrites};
use heed::{Heed, HeedReads, HeedWrites};
use injury::{Injure, InjuryReads, InjuryWrites};
use maps::{Maps, MapsReads, MapsWrites};
use market::{Trade, TradeReads, TradeWrites};
use plan::{PlanReads, PlanWrites, Planner};
use practice::{PracticeReads, PracticeWrites, Practise};
use society::{Society, SocietyReads, SocietyWrites};
use sprout::{Sprout, SproutReads, SproutWrites};
use tasks::*;
use trades::{Roles, RolesReads, RolesWrites};
use unwind::{Unwind, UnwindReads, UnwindWrites};
use wear::{WearReads, WearWrites, Wearing, Worn};

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

/// How many jobs a core takes at a time, working side by side (D-135).
/// Not tuning: how work is shared among cores, not what the colony does (D-390).
pub(crate) const SIDE_BY_SIDE: usize = 16;

/// Whether the word numbered `number` of the list `all` is among `some`,
/// a list of the vocabulary's naming words of another by name (D-156).
pub(crate) fn listed(some: &[&str], all: &[&str], number: u32) -> bool {
    usize::try_from(number)
        .ok()
        .and_then(|at| all.get(at))
        .is_some_and(|name| some.contains(name))
}

/// What may be done at a thing, as its Offer's words: be one of the
/// minds' set of places `set` (D-161).
pub(crate) fn offer(set: u32) -> Vec<u32> {
    Offer { set }.to_words()
}

/// Whether what holds `energy`, food on the ground, is ripe: grown to
/// `ripe_at` hundredths of what it holds full (D-120, D-153).
pub(crate) fn ripe(energy: Energy, ripe_at: u32) -> bool {
    energy.amount.saturating_mul(100) >= energy.most.saturating_mul(ripe_at)
}

/// The catalogue's kinds and the workshops, by name, generated from
/// `data/content` (D-156).
pub(crate) mod content {
    include!(concat!(env!("OUT_DIR"), "/content.rs"));
}

/// The words the colony's minds are written in, generated from
/// `data/minds/vocabulary.ron` (D-117).
pub(crate) mod words {
    include!(concat!(env!("OUT_DIR"), "/words.rs"));
}

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use antwika_domain::storage::ColumnRef;
use catalogue::*;
use common_components::chronicle::{self, known, note};
use common_components::grid::{Grid, Regions, beside, in_sight, reached};
use common_components::hold::{
    BEAR, HELD, INSIDE, LOOSE, Links, Living, PUT, Strength, TAKE, alive, carry, near, works,
};
use common_components::places::Places;
use common_components::rules::{entity, split, value_mut};
use common_components::speech::{CHAT as CHAT_TALK, GOSSIP, HELP, OFFER, WANT};
use common_components::terrain::{SIDE, Spot, Terrain, chunk_of, set_rock};
use common_components::{
    Air, Attached, Brawn, Chunk, Container, Deed, Destination, Drink, Ear, Earth, Energy, Exertion,
    Eye, Fat, Fill, Film, Foot, Grip, Grow, Hand, Harm, Health, Heard, Heart, Hide, Kind, Lame,
    Lie, Limb, Lock, Mouth, Note, Number, Position, Pour, Puddle, Recall, Rest, Rots, Seep, Shove,
    Size, Sole, Solid, Stack, Stair, Stomach, Sweat, Tile, Upkeep, Utterance, Vital, Vivid, Walker,
    Wall, Wary, Water,
};
use components::{
    Account, Anatomy, Arrival, Barter, Bears, Bed, Blood, Blueprint, Branch, Calling, Chatter,
    Cheer, Coffer, Colony, Crafting, Crime, Decor, Digs, Doing, Door, Draft, Draught, Edible,
    Errand, Face, Fond, Footfall, Garb, Habit, Holds, Hollow, Hospital, Intent, Kept, Kin, Known,
    Lease, Leisure, Light, Load, Lode, Mark, Market, Mind, Mood, Name, Nature, Natures, Offer, Op,
    Opens, Owner, Pastime, Physique, Piece, Plan, Polity, Pool, Recipe, Regard, Renown, Role, Room,
    Rule, Sense, Skill, Soaks, Species, Sprouts, Stored, Stratum, Temper, Thought, Timber, Toil,
    Tool, Torch, Trader, Tree, Vein, Wear, Wears, Workshop, Worth, Wound, Youth,
};
use policy::{PlaceSenses, Policy, Senses, Settings, many, so};
use std::collections::{BTreeMap, BTreeSet};
use words::{acts, holdings, objects, parts, place_sensors, places, roles, sensors, sources};

/// Tasks.
const MINE: u32 = words::tasks::MINE;
const DRINK: u32 = words::tasks::DRINK;
const EAT: u32 = words::tasks::EAT;
const SLEEP: u32 = words::tasks::SLEEP;
const ROUGH: u32 = words::tasks::ROUGH;
const STOCK: u32 = words::tasks::STOCK;
const CARRY_HELP: u32 = words::tasks::HELP;
const FEED: u32 = words::tasks::FEED;
const CHAT: u32 = words::tasks::CHAT;
const CRAFT: u32 = words::tasks::CRAFT;
const SELL: u32 = words::tasks::SELL;
const BUILD: u32 = words::tasks::BUILD;
const DRAFT: u32 = words::tasks::DRAFT;
const HAUL: u32 = words::tasks::HAUL;
const TEND: u32 = words::tasks::TEND;
const BUY: u32 = words::tasks::BUY;
const DEAL: u32 = words::tasks::DEAL;
const UNWIND: u32 = words::tasks::UNWIND;
const DIRECT: u32 = words::tasks::DIRECT;
const CHOP: u32 = words::tasks::CHOP;
const SETTLE: u32 = words::tasks::SETTLE;
const PAY: u32 = words::tasks::PAY;
/// A well kept: its tag put right and its coins carried to the coffer
/// (D-328).
const KEEP_WELL: u32 = words::tasks::KEEP;
/// A wound tended (D-427).
const HEAL: u32 = words::tasks::HEAL;
/// A wound looked at (D-428).
const DIAGNOSE: u32 = words::tasks::DIAGNOSE;
/// A lamp refilled at a torch (D-428).
const REFILL: u32 = words::tasks::REFILL;
const STORE: u32 = words::tasks::STORE;
const STEAL: u32 = words::tasks::STEAL;
const TRY: u32 = words::tasks::TRY;
/// What an axe is the tool for: felling, as if a workshop (D-153).
const FELLING: u32 = content::workshops::FELLING;
/// The steps of an errand (D-128).
/// Not tuning: a number that names it (D-390).
const FETCH: u32 = 1;
/// Not tuning: a number that names it (D-390).
const DELIVER: u32 = 2;
/// A cask carried down to a supply, on its way to a pool to be filled,
/// or at it (D-235).
/// Not tuning: a number that names it (D-390).
const FILL: u32 = 3;
/// The workshops by number (D-115, D-125): the mason's bench, whose store
/// holds stone blocks, and the drafting table, where the architect draws
/// the plan.
const MASON: u32 = content::workshops::MASON_BENCH;
const DRAFTING_TABLE: u32 = content::workshops::DRAFTING_TABLE;
/// Where coins are minted (D-172).
const MINT: u32 = content::workshops::MINT;

/// What the colony builds where its plan says (D-127, D-157), by the
/// kind of mark it is built at and the workshop's number, 0 for the
/// rest.
pub(crate) type Prints = BTreeMap<(u32, u32), Blueprint>;

/// The colony's blueprints, of the Blueprint column.
pub(crate) fn blueprints(column: ColumnRef<'_>) -> Prints {
    tasks::entries(column)
        .map(|(_, words)| Blueprint::read(words))
        .map(|print| ((print.mark, print.number), print))
        .collect()
}

/// The stone blocks building what `mark` marks takes, as its blueprint
/// says; with none, more than there are. A site's `what` is the workshop
/// its blueprint is of; any other mark's blueprint is its kind's alone,
/// as a door's `what` is the way into its room (D-191).
pub(crate) fn blocks_for(mark: &Mark, prints: &Prints) -> u32 {
    // Taking apart takes none, and gives its blocks back (D-296).
    if mark.kind == APART_MARK || mark.kind == RAZE_MARK {
        return 0;
    }
    let number = if mark.kind == SITE_MARK { mark.what } else { 0 };
    prints
        .get(&(mark.kind, number))
        .map_or(u32::MAX, |print| print.blocks)
}

/// The parts building what `mark` marks takes, each its kind and how
/// many, as its blueprint says (D-414): a workshop's, laid beside its site
/// by haulers; none for anything else.
pub(crate) fn parts_for(mark: &Mark, prints: &Prints) -> Vec<(u32, u32)> {
    if mark.kind != SITE_MARK {
        return Vec::new();
    }
    prints
        .get(&(mark.kind, mark.what))
        .map(|print| {
            [
                (print.part, print.part_count),
                (print.part2, print.part2_count),
                (print.part3, print.part3_count),
            ]
            .into_iter()
            .filter(|&(_, count)| count > 0)
            .collect()
        })
        .unwrap_or_default()
}

/// Whether a mark of `kind` is a place to build at: a bed's, a
/// workshop's site, a well's (D-153), or a door's (D-168).
pub(crate) fn to_build_at(kind: u32) -> bool {
    kind == SITE_MARK
        || kind == BED_MARK
        || kind == WELL_MARK
        || kind == DOOR_MARK
        || kind == WALL_MARK
        || kind == FLOOR_MARK
        || kind == APART_MARK
        || kind == RAZE_MARK
        || kind == TORCH_MARK
        || kind == HOSPITAL_MARK
}
/// The kinds of the plan's marks: rock to dig, a bed's place, a
/// workshop's site; the ticks of drafting a step of the plan takes; and
/// how few marks of rock to dig left it drafts more.
/// Not tuning: a number that names it (D-390).
const DIG_MARK: u32 = 0;
/// Not tuning: a number that names it (D-390).
const BED_MARK: u32 = 1;
/// Not tuning: a number that names it (D-390).
const SITE_MARK: u32 = 2;
/// Not tuning: a number that names it (D-390).
const PILE_MARK: u32 = 3;
/// A well's place (D-153): a pool dug and walled with stone blocks.
/// Not tuning: a number that names it (D-390).
const WELL_MARK: u32 = 4;
/// A door's place, in a room's doorway (D-168).
/// Not tuning: a number that names it (D-390).
const DOOR_MARK: u32 = 5;
/// A wall's place, of a room built on open ground (D-172).
/// Not tuning: a number that names it (D-390).
const WALL_MARK: u32 = 6;
/// A supply's place (D-235): food, drink and casks of water stocked by
/// the miners at work below, so that they need not climb for them.
/// Not tuning: a number that names it (D-390).
const SUPPLY_MARK: u32 = 7;
/// A stair's place (D-276): another stair between a level and the one
/// below, where the traffic would be spared more walk than its blocks'
/// fetch takes; built by the opener.
/// Not tuning: a number that names it (D-390).
const STAIR_MARK: u32 = 8;
/// A workshop to take apart (D-296), `what` its number: its stone blocks
/// laid down where it stood, and what its store held, as the plan has
/// built it anew where the dwarves now are.
/// Not tuning: a number that names it (D-390).
const APART_MARK: u32 = 9;
/// A floor's place (D-333): a floor of stone laid on the ground.
/// Not tuning: a number that names it (D-390).
const FLOOR_MARK: u32 = 10;
/// A thing built to take apart (D-335), `what` the mark it was built at:
/// a wall, a door, a bed or a floor; its blocks laid down where it stood.
/// Not tuning: a number that names it (D-390).
const RAZE_MARK: u32 = 11;
/// A torch's place (D-427): where the colony walks below, far from any
/// light, a torch built of a stone block.
/// Not tuning: a number that names it (D-390).
const TORCH_MARK: u32 = 12;
/// A hospital bed's place (D-428): a bed where the badly wounded lie,
/// stocked with bandages and splints.
/// Not tuning: a number that names it (D-390).
const HOSPITAL_MARK: u32 = 13;
/// What a mining dwarf does (D-116): digs rock, channels a floor or a
/// roof, or builds a stair.
/// Not tuning: a number that names it (D-390).
const ROCK: u32 = 0;
/// Not tuning: a number that names it (D-390).
const FLOOR: u32 = 1;
/// Not tuning: a number that names it (D-390).
const ROOF: u32 = 2;
/// Not tuning: a number that names it (D-390).
const STAIRS: u32 = 3;

/// What a plain pick digs a tick, in hundredths of a tick's worth
/// (D-114); a pick's `digs` is on the same scale.
/// Not tuning: a unit numbers are counted in (D-390).
const PLAIN_PICK: u32 = 100;
/// The trader's larder, as the market's settings have it (D-390): the
/// most meals it holds, the ticks between two the trader brings in, a
/// meal's price with it full, and how much more each meal short of full
/// makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Larder {
    most: u32,
    restock: u32,
    price: u32,
    scarcity: u32,
}

impl Larder {
    /// The larder `setting` gives; `UNTUNED` if a setting is missing.
    fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(tuning::UNTUNED)
        };
        Ok(Self {
            most: get("larder")?,
            restock: get("restock")?,
            price: get("meal_price")?,
            scarcity: get("scarcity")?,
        })
    }

    /// What a meal costs with `stock` meals left.
    fn price(self, stock: u32) -> u32 {
        self.most
            .saturating_sub(stock)
            .saturating_mul(self.scarcity)
            .saturating_add(self.price)
    }
}

/// How many things `inside` are, each as many as its stack, `count` of
/// it, or one if it is no stack (D-413): what a workshop's store holds.
pub(crate) fn items_in(inside: &[u32], count: impl Fn(u32) -> Option<u32>) -> u32 {
    inside
        .iter()
        .map(|&item| count(item).unwrap_or(1))
        .fold(0, u32::saturating_add)
}

/// How many things are in a list, as a count.
fn count<T>(list: &[T]) -> u32 {
    u32::try_from(list.len()).unwrap_or(u32::MAX)
}

/// The components `market` spawns what is left of a ware with.
const TRADE_MEAL: u32 = TradeWrites::stack;
const TRADE_ATTACHED: u32 = TradeWrites::attached;
const TRADE_TILE: u32 = TradeWrites::tile;
const TRADE_POSITION: u32 = TradeWrites::position;

static SCHEMAS: [SchemaEntry; 89] = [
    Footfall::SCHEMA,
    Doing::SCHEMA,
    Soaks::SCHEMA,
    Puddle::SCHEMA,
    Film::SCHEMA,
    Sole::SCHEMA,
    Pour::SCHEMA,
    Wary::SCHEMA,
    Lame::SCHEMA,
    Earth::SCHEMA,
    Toil::SCHEMA,
    Wall::SCHEMA,
    Crime::SCHEMA,
    Lease::SCHEMA,
    Room::SCHEMA,
    Door::SCHEMA,
    Holds::SCHEMA,
    Garb::SCHEMA,
    Lock::SCHEMA,
    Opens::SCHEMA,
    Owner::SCHEMA,
    Account::SCHEMA,
    Coffer::SCHEMA,
    Polity::SCHEMA,
    Vital::SCHEMA,
    Chatter::SCHEMA,
    Ear::SCHEMA,
    Heard::SCHEMA,
    Utterance::SCHEMA,
    Health::SCHEMA,
    Stomach::SCHEMA,
    Mind::SCHEMA,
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
    Kind::SCHEMA,
    Air::SCHEMA,
    Stair::SCHEMA,
    Recipe::SCHEMA,
    Workshop::SCHEMA,
    Crafting::SCHEMA,
    Container::SCHEMA,
    Edible::SCHEMA,
    Digs::SCHEMA,
    Number::SCHEMA,
    Position::SCHEMA,
    Lode::SCHEMA,
    Hollow::SCHEMA,
    Known::SCHEMA,
    Calling::SCHEMA,
    Tree::SCHEMA,
    Renown::SCHEMA,
    Draught::SCHEMA,
    Timber::SCHEMA,
    Bears::SCHEMA,
    Physique::SCHEMA,
    Offer::SCHEMA,
    Nature::SCHEMA,
    Natures::SCHEMA,
    Anatomy::SCHEMA,
    Species::SCHEMA,
    Market::SCHEMA,
    Attached::SCHEMA,
    Deed::SCHEMA,
    Hand::SCHEMA,
    Grip::SCHEMA,
    Stack::SCHEMA,
    Trader::SCHEMA,
    Mouth::SCHEMA,
    Recall::SCHEMA,
    Vivid::SCHEMA,
    Energy::SCHEMA,
    Exertion::SCHEMA,
    Grow::SCHEMA,
];
static SYSTEMS: [SystemEntry; 23] = [
    SystemEntry {
        name: FfiStr::new("maps"),
        reads: FfiSlice::new(&MapsReads::NAMES),
        writes: FfiSlice::new(&MapsWrites::NAMES),
        spawns: FfiSlice::new(&MapsWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Maps>,
    },
    SystemEntry {
        name: FfiStr::new("tasks"),
        reads: FfiSlice::new(&ActReads::NAMES),
        writes: FfiSlice::new(&TasksWrites::NAMES),
        spawns: FfiSlice::new(&TasksWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Tasks>,
    },
    SystemEntry {
        name: FfiStr::new("market"),
        reads: FfiSlice::new(&TradeReads::NAMES),
        writes: FfiSlice::new(&TradeWrites::NAMES),
        spawns: FfiSlice::new(&TradeWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Trade>,
    },
    SystemEntry {
        name: FfiStr::new("sprout"),
        reads: FfiSlice::new(&SproutReads::NAMES),
        writes: FfiSlice::new(&SproutWrites::NAMES),
        spawns: FfiSlice::new(&SproutWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Sprout>,
    },
    SystemEntry {
        name: FfiStr::new("talk"),
        reads: FfiSlice::new(&talk::TalkReads::NAMES),
        writes: FfiSlice::new(&talk::TalkWrites::NAMES),
        spawns: FfiSlice::new(&talk::TalkWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<talk::Talk>,
    },
    SystemEntry {
        name: FfiStr::new("faces"),
        reads: FfiSlice::new(&FacesReads::NAMES),
        writes: FfiSlice::new(&FacesWrites::NAMES),
        spawns: FfiSlice::new(&FacesWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Faces>,
    },
    SystemEntry {
        name: FfiStr::new("dig"),
        reads: FfiSlice::new(&DigReads::NAMES),
        writes: FfiSlice::new(&DigWrites::NAMES),
        spawns: FfiSlice::new(&DigWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Dig>,
    },
    SystemEntry {
        name: FfiStr::new("feel"),
        reads: FfiSlice::new(&FeelReads::NAMES),
        writes: FfiSlice::new(&FeelWrites::NAMES),
        spawns: FfiSlice::new(&FeelWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Feel>,
    },
    SystemEntry {
        name: FfiStr::new("heed"),
        reads: FfiSlice::new(&HeedReads::NAMES),
        writes: FfiSlice::new(&HeedWrites::NAMES),
        spawns: FfiSlice::new(&HeedWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Heed>,
    },
    SystemEntry {
        name: FfiStr::new("craft"),
        reads: FfiSlice::new(&CraftReads::NAMES),
        writes: FfiSlice::new(&CraftWrites::NAMES),
        spawns: FfiSlice::new(&CraftWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Craft>,
    },
    SystemEntry {
        name: FfiStr::new("roles"),
        reads: FfiSlice::new(&RolesReads::NAMES),
        writes: FfiSlice::new(&RolesWrites::NAMES),
        spawns: FfiSlice::new(&RolesWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Roles>,
    },
    SystemEntry {
        name: FfiStr::new("plan"),
        reads: FfiSlice::new(&PlanReads::NAMES),
        writes: FfiSlice::new(&PlanWrites::NAMES),
        spawns: FfiSlice::new(&PlanWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Planner>,
    },
    SystemEntry {
        name: FfiStr::new("think"),
        reads: FfiSlice::new(&ThinkReads::NAMES),
        writes: FfiSlice::new(&ThinkWrites::NAMES),
        spawns: FfiSlice::new(&ThinkWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: true,
        cpu: run_kernel::<Think>,
    },
    SystemEntry {
        name: FfiStr::new("burn"),
        reads: FfiSlice::new(&BurnReads::NAMES),
        writes: FfiSlice::new(&BurnWrites::NAMES),
        spawns: FfiSlice::new(&BurnWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Burn>,
    },
    SystemEntry {
        name: FfiStr::new("practice"),
        reads: FfiSlice::new(&PracticeReads::NAMES),
        writes: FfiSlice::new(&PracticeWrites::NAMES),
        spawns: FfiSlice::new(&PracticeWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Practise>,
    },
    SystemEntry {
        name: FfiStr::new("injury"),
        reads: FfiSlice::new(&InjuryReads::NAMES),
        writes: FfiSlice::new(&InjuryWrites::NAMES),
        spawns: FfiSlice::new(&InjuryWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Injure>,
    },
    SystemEntry {
        name: FfiStr::new("slip"),
        reads: FfiSlice::new(&slip::SlipReads::NAMES),
        writes: FfiSlice::new(&slip::SlipWrites::NAMES),
        spawns: FfiSlice::new(&slip::SlipWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<slip::Slip>,
    },
    SystemEntry {
        name: FfiStr::new("wear"),
        reads: FfiSlice::new(&WearReads::NAMES),
        writes: FfiSlice::new(&WearWrites::NAMES),
        spawns: FfiSlice::new(&WearWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Wearing>,
    },
    SystemEntry {
        name: FfiStr::new("unwind"),
        reads: FfiSlice::new(&UnwindReads::NAMES),
        writes: FfiSlice::new(&UnwindWrites::NAMES),
        spawns: FfiSlice::new(&UnwindWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Unwind>,
    },
    SystemEntry {
        name: FfiStr::new("arrive"),
        reads: FfiSlice::new(&ArriveReads::NAMES),
        writes: FfiSlice::new(&ArriveWrites::NAMES),
        spawns: FfiSlice::new(&ArriveWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Arrive>,
    },
    SystemEntry {
        name: FfiStr::new("grove"),
        reads: FfiSlice::new(&GroveReads::NAMES),
        writes: FfiSlice::new(&GroveWrites::NAMES),
        spawns: FfiSlice::new(&GroveWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Grove>,
    },
    SystemEntry {
        name: FfiStr::new("discover"),
        reads: FfiSlice::new(&DiscoverReads::NAMES),
        writes: FfiSlice::new(&DiscoverWrites::NAMES),
        spawns: FfiSlice::new(&DiscoverWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Discover>,
    },
    SystemEntry {
        name: FfiStr::new("society"),
        reads: FfiSlice::new(&SocietyReads::NAMES),
        writes: FfiSlice::new(&SocietyWrites::NAMES),
        spawns: FfiSlice::new(&SocietyWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Society>,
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
#[allow(clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{Run, run_system, spawned};
    use std::sync::Arc;

    /// The colony's system named `name` (D-156).
    fn system(name: &str) -> Arc<dyn System> {
        load_alone(descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == name)
            .unwrap()
    }

    /// `rows` of a component, each a slot and its words.
    fn rows<const N: usize>(rows: [(u32, Vec<u32>); N]) -> Vec<(u32, Vec<u32>)> {
        rows.to_vec()
    }

    #[test]
    fn every_system_but_sprout_fails_without_its_written_columns() {
        // Sprout writes nothing, so it has nothing to miss. Each given
        // its settings, that it gets as far as its columns (D-390).
        let all = load_alone(descriptor).unwrap().systems;
        for each in all.iter().filter(|each| each.descriptor().name != "sprout") {
            let config = tuning::given::config(&each.descriptor().name);
            assert!(run_system(each.as_ref(), &[], &mut [], 0, &config).is_err());
        }
    }

    #[test]
    fn without_a_colony_dig_does_nothing() {
        let dig = system("dig");
        let ran = Run::of(dig.as_ref())
            .run(0, &tuning::given::config("dig"))
            .unwrap();
        assert_eq!(ran.commands, vec![]);
    }

    #[test]
    fn an_urge_comes_from_the_setting_of_its_name() {
        // D-390: from the composition; one changed, that one; one
        // missing or out of range, none.
        let given = tuning::given::of("tasks");
        let urges = Urges::of(&given).unwrap();
        assert_eq!((urges.thirst, urges.social), (1000, 500));
        let parched = Urges::of(|key| {
            if key == "thirst" {
                Some(3000)
            } else {
                given(key)
            }
        });
        assert_eq!(parched.map(|urges| urges.thirst), Ok(3000));
        assert_eq!(Urges::of(|_| Some(i64::MIN)), Err(tuning::UNTUNED));
        assert_eq!(Urges::of(|_| None), Err(tuning::UNTUNED));
    }

    #[test]
    fn a_need_grows_with_the_square_of_how_empty_the_body_is_of_it() {
        assert_eq!(
            [2, 1, 0].map(|amount| urgency(amount, 2, 1000)),
            [0, 250, 1000]
        );
    }

    #[test]
    fn a_need_is_weighed() {
        assert_eq!(urgency(0, 2, 700), 700);
    }

    #[test]
    fn a_body_that_holds_none_of_a_thing_needs_none() {
        assert_eq!(urgency(5, 0, 1000), 0);
    }

    /// Something scoring `score`, at `at`.
    fn scoring(task: u32, at: (i32, i32), score: i32) -> Choice {
        Choice {
            task,
            at: Some(at),
            score,
            ..Choice::WORK
        }
    }

    #[test]
    fn a_dwarf_turns_from_what_it_does_only_to_what_outscores_it_by_more_than_its_inertia() {
        let drink = |score| scoring(DRINK, (1, 1), score);
        let work = Choice {
            score: 150,
            ..Choice::WORK
        };
        let doing = |drink| choose(&[work, drink], &work, (10, 150));
        assert_eq!((doing(drink(160)), doing(drink(161))), (work, drink(161)));
    }

    #[test]
    fn with_nothing_to_choose_a_dwarf_works() {
        let work = choose(&[], &scoring(DRINK, (1, 1), 0), (10, 150));
        assert_eq!((work.task, work.score), (MINE, 150));
    }

    #[test]
    fn a_dwarf_is_at_the_same_task_only_at_the_same_place() {
        let drink = scoring(DRINK, (1, 1), 0);
        assert!(drink.same(&scoring(DRINK, (1, 1), 5)));
        assert!(!drink.same(&scoring(DRINK, (2, 1), 0)));
    }

    #[test]
    fn a_dwarf_is_at_the_same_feeding_only_of_the_same_patient() {
        let feed = |aid| Choice {
            task: FEED,
            aid,
            ..Choice::WORK
        };
        assert!(feed(3).same(&feed(3)));
        assert!(!feed(3).same(&feed(4)));
    }

    /// The colony's settings, as the composition gives `tasks` (D-390),
    /// in the order of the vocabulary's settings.
    fn settings() -> Settings {
        let mut settings: Settings = [0; words::settings::NAMES.len()];
        for (value, name) in settings.iter_mut().zip(words::settings::NAMES) {
            let key = name.strip_suffix("_urge").unwrap_or(name);
            *value = tuning::given::setting("tasks", key)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap();
        }
        settings
    }

    /// What the colony's own rules (D-117) offer a dwarf sensing `given`
    /// at one place.
    fn choices(given: &[(u32, i32)], place: Place) -> Vec<Choice> {
        let policy = policy::colony();
        let mut senses = policy.senses();
        for &(sensor, value) in given {
            sense(&mut senses, sensor, value);
        }
        policy.make_sense(&mut senses, &settings());
        let weighing = Weighing {
            senses,
            places: vec![place],
        };
        weighing.choices(&policy, &settings())
    }

    /// What [`choices`] offers, by task and score.
    fn offered(given: &[(u32, i32)], place: Place) -> Vec<(u32, i32)> {
        choices(given, place)
            .iter()
            .map(|choice| (choice.task, choice.score))
            .collect()
    }

    /// A place of the set `set` sensed so.
    fn place(set: u32, sensed: &[(u32, i32)]) -> Place {
        let mut place = Place {
            set,
            at: Some((0, 0)),
            ..Place::NOWHERE
        };
        for &(sensor, value) in sensed {
            sense(&mut place.senses, sensor, value);
        }
        place
    }

    #[test]
    fn a_dwarf_would_work_nowhere_in_particular_as_much_as_it_is_driven_to() {
        assert_eq!(
            offered(
                &[(sensors::WORK_DRIVE, 150), (sensors::CAN_MINE, 1)],
                Place::NOWHERE
            ),
            vec![(MINE, 150)]
        );
        // With no rock to mine, none (D-128).
        assert_eq!(
            offered(&[(sensors::WORK_DRIVE, 150)], Place::NOWHERE),
            vec![]
        );
    }

    #[test]
    fn a_dwarf_would_drink_at_a_pool_wet_enough_by_its_thirst_less_the_way_and_its_distaste() {
        let drink = |water, clean| {
            let pool = place(
                places::POOLS,
                &[
                    (place_sensors::WATER, water),
                    (place_sensors::AWAY, 1),
                    (place_sensors::CLEAN, clean),
                ],
            );
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::WATER_HELD, 945),
                    (sensors::WATER_HELD_MOST, 1000),
                ],
                pool,
            )
        };
        assert_eq!((drink(199, 1), drink(200, 1)), (vec![], vec![(DRINK, 2)]));
        // Water as nature has it, uncleaned: less what it would rather not
        // (D-322).
        assert_eq!(drink(200, 0), vec![(DRINK, 2 - settings()[10])]);
    }

    #[test]
    fn a_need_weighs_the_square_of_how_empty_the_body_is_of_it() {
        // Thirst, with the colony's weight of 1,000: half empty, a quarter
        // of the weight; empty, all of it; the water in a skin counts.
        let thirst = |held, most| {
            // A well's, clean (D-322).
            let pool = place(
                places::POOLS,
                &[(place_sensors::WATER, 200), (place_sensors::CLEAN, 1)],
            );
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::WATER_HELD, held),
                    (sensors::WATER_HELD_MOST, most),
                ],
                pool,
            )
        };
        assert_eq!(thirst(500, 1000), vec![(DRINK, 250)]);
        assert_eq!(thirst(0, 1000), vec![(DRINK, 1000)]);
    }

    #[test]
    fn a_dwarf_would_buy_a_meal_by_its_hunger_less_the_price_by_its_thrift_and_the_way() {
        let stall = place(
            places::STALL,
            &[(place_sensors::PRICE, 3), (place_sensors::AWAY, 1)],
        );
        let eats = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 858),
            (sensors::FED_MOST, 1000),
            (sensors::THRIFT, 2),
        ];
        assert_eq!(offered(&eats, stall), vec![(EAT, 13)]);
    }

    #[test]
    fn a_dwarf_eats_only_with_a_mouth_and_a_hand() {
        let stall = place(places::STALL, &[]);
        let eats = |hand| {
            offered(
                &[(sensors::HAS_MOUTH, 1), (sensors::HAS_WORKER, hand)],
                stall,
            )
        };
        assert_eq!((eats(0), eats(1)), (vec![], vec![(EAT, 0)]));
    }

    #[test]
    fn a_meal_costs_its_price() {
        let eats = [(sensors::HAS_MOUTH, 1), (sensors::HAS_WORKER, 1)];
        let stall = place(places::STALL, &[(place_sensors::PRICE, 3)]);
        let prices: Vec<u32> = choices(&eats, stall)
            .iter()
            .map(|meal| meal.price)
            .collect();
        assert_eq!(prices, vec![3]);
    }

    #[test]
    fn a_dwarf_would_eat_a_ripe_free_mushroom_by_its_hunger_less_the_way_and_its_distaste() {
        let eats = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 936),
            (sensors::FED_MOST, 1000),
        ];
        let mushroom = |ripe| {
            let sensed = [
                (place_sensors::RIPE, ripe),
                (place_sensors::FREE, 1),
                (place_sensors::AWAY, 1),
            ];
            offered(&eats, place(places::MUSHROOMS, &sensed))
        };
        // Less what it would rather not eat of nature's, raw (D-321), less
        // a quarter of its hunger, 4 (D-327).
        assert_eq!(
            (mushroom(0), mushroom(1)),
            (vec![], vec![(EAT, 3 - settings()[10] + 1)])
        );
        // Starving, it minds nothing: its hunger is all its score.
        let starving = [
            (sensors::HAS_MOUTH, 1),
            (sensors::HAS_WORKER, 1),
            (sensors::FED, 0),
            (sensors::FED_MOST, 1000),
        ];
        let sensed = [
            (place_sensors::RIPE, 1),
            (place_sensors::FREE, 1),
            (place_sensors::AWAY, 1),
        ];
        assert_eq!(
            offered(&starving, place(places::MUSHROOMS, &sensed)),
            vec![(EAT, 999)]
        );
    }

    #[test]
    fn a_dwarf_would_sleep_in_a_free_bed_by_its_weariness_less_the_way() {
        let bed = |free| {
            let sensed = [(place_sensors::FREE, free), (place_sensors::AWAY, 1)];
            let weary = [
                (sensors::RESTED, 929),
                (sensors::RESTED_MOST, 1000),
                (sensors::SLOTH, 1000),
            ];
            offered(&weary, place(places::BEDS, &sensed))
        };
        assert_eq!((bed(0), bed(1)), (vec![], vec![(SLEEP, 4)]));
    }

    #[test]
    fn a_dwarf_would_feed_one_fallen_it_noticed_by_its_care_and_half_its_warmth_less_the_way() {
        let feeds = [
            (sensors::HAS_WORKER, 1),
            (sensors::MUSHROOMS_KNOWN, 1),
            (sensors::CARE_DRIVE, 5),
        ];
        let fallen = |noticed| {
            let sensed = [
                (place_sensors::SAME_LEVEL, 1),
                (place_sensors::NOT_ME, 1),
                (place_sensors::UNAIDED, 1),
                (place_sensors::NOTICED, noticed),
                (place_sensors::WARMTH, 4),
                (place_sensors::AWAY, 1),
            ];
            offered(&feeds, place(places::FALLEN, &sensed))
        };
        assert_eq!((fallen(0), fallen(1)), (vec![], vec![(FEED, 6)]));
    }

    #[test]
    fn a_dwarf_wholly_unwound_would_play_no_game() {
        // D-387: a game beside it, a friend's, on its level: worn down a
        // little, it would play; wholly unwound, not. Before, a game's joy
        // and warmth outweighed all at no boredom, and four friends far
        // below played on until three starved.
        let game = |leisure| {
            let sensed = [
                (place_sensors::SAME_LEVEL, 1),
                (place_sensors::JOY, 10),
                (place_sensors::WARMTH, 500),
            ];
            offered(
                &[
                    (sensors::LEISURE, leisure),
                    (sensors::LEISURE_MOST, 1000),
                    (sensors::SLOTH, 700),
                ],
                place(places::GAMES, &sensed),
            )
        };
        assert!(!game(900).is_empty(), "worn down a little, it plays");
        assert!(game(1000).is_empty(), "wholly unwound, it does not");
    }

    #[test]
    fn a_dwarf_would_seek_a_friend_by_its_loneliness_less_the_way_and_the_climb() {
        // On another level, a friend is a climb away, and sought still
        // (D-196); before, only one on its own level was.
        let friend = |climb| {
            let sensed = [
                (place_sensors::SAME_LEVEL, i32::from(climb == 0)),
                (place_sensors::AWAY, 1),
                (place_sensors::CLIMB, climb),
            ];
            offered(
                &[
                    (sensors::HAS_MOUTH, 1),
                    (sensors::COMPANY, 900),
                    (sensors::COMPANY_MOST, 1000),
                ],
                place(places::FRIEND, &sensed),
            )
        };
        assert_eq!((friend(0), friend(10)), (vec![(CHAT, 4)], vec![(CHAT, -6)]));
    }

    #[test]
    fn a_dwarf_would_rather_craft_than_mine() {
        let recipe = place(places::RECIPES, &[(place_sensors::AWAY, 1)]);
        assert_eq!(
            offered(&[(sensors::WORK_DRIVE, 150)], recipe),
            vec![(CRAFT, 150 + settings()[2] - 1)]
        );
    }

    /// A choice the rule `rule` offers, scoring `score`.
    fn offering(rule: u32, score: i32) -> Choice {
        Choice {
            rule,
            score,
            ..Choice::WORK
        }
    }

    #[test]
    fn a_dwarf_thinks_of_the_rule_it_chose_then_the_two_others_that_offer_most() {
        let chosen = offering(0, 1);
        let choices = [chosen, offering(1, 2), offering(2, 4), offering(3, 3)];
        assert_eq!(
            thinking(&choices, &chosen),
            Thought {
                habit: u32::MAX,
                first: 0,
                first_score: 1,
                second: 2,
                second_score: 4,
                third: 3,
                third_score: 3,
            }
        );
    }

    #[test]
    fn a_dwarf_thinks_of_a_rule_by_the_best_it_offers() {
        let chosen = offering(0, 1);
        let choices = [chosen, offering(1, 2), offering(1, 5)];
        let thought = thinking(&choices, &chosen);
        assert_eq!((thought.second, thought.second_score), (1, 5));
        assert_eq!((thought.third, thought.third_score), (u32::MAX, 0), "none");
    }

    fn thing(slot: u32) -> Entity {
        Entity::new(slot, 0)
    }

    /// The stall with buyer 9 and seller 8, owed 5, if each, a meal 4 in
    /// the larder if `stocked`, and a stack of coins 6 in the till 7 if
    /// `coins`.
    fn counter(buyer: bool, seller: bool, stocked: bool, coins: bool) -> Counter {
        Counter {
            buyer: buyer.then_some((9, None)),
            seller: seller.then_some((8, 5)),
            stocked: stocked.then_some(4),
            till: thing(7),
            coins: coins.then_some(6),
        }
    }

    fn grip(act: u32, item: u32, into: Entity, count: u32) -> Grip {
        Grip {
            act,
            item: thing(item),
            into,
            count,
        }
    }

    #[test]
    fn the_trader_hands_a_meal_it_holds_to_its_buyer() {
        let stall = counter(true, false, false, false);
        let put = grip(PUT, 4, thing(9), 0);
        assert_eq!(serving(Some((4, MEAL)), stall, thing), put);
        // A stone nobody waits for goes back into the till.
        assert_eq!(
            serving(Some((4, STONE)), stall, thing),
            grip(PUT, 4, thing(7), 0)
        );
    }

    #[test]
    fn the_trader_takes_a_ware_its_buyer_paid_for_from_the_till_and_hands_it_over() {
        // Buyer 9 paid for ware 3, a stone, in the till.
        let stall = Counter {
            buyer: Some((9, Some(3))),
            ..counter(false, false, true, false)
        };
        assert_eq!(serving(None, stall, thing), grip(TAKE, 3, Entity::NONE, 0));
        assert_eq!(
            serving(Some((3, STONE)), stall, thing),
            grip(PUT, 3, thing(9), 0)
        );
        // Another ware in hand goes back first.
        assert_eq!(
            serving(Some((2, STONE)), stall, thing),
            grip(PUT, 2, thing(7), 0)
        );
    }

    #[test]
    fn the_trader_with_nothing_in_hand_takes_a_meal_from_its_larder_for_its_buyer() {
        let take = grip(TAKE, 4, Entity::NONE, 0);
        let stall = |stocked| counter(true, false, stocked, false);
        assert_eq!(serving(None, stall(true), thing), take);
        assert_eq!(
            serving(None, stall(false), thing),
            IDLE,
            "none in the larder"
        );
    }

    #[test]
    fn the_trader_with_nobody_to_serve_waits() {
        assert_eq!(
            serving(None, counter(false, false, true, true), thing),
            IDLE
        );
    }

    #[test]
    fn the_trader_takes_what_a_seller_is_owed_from_its_till_before_serving_a_buyer() {
        // A seller and a buyer, with coins in the till and without.
        let take = grip(TAKE, 6, Entity::NONE, 5);
        let meal = grip(TAKE, 4, Entity::NONE, 0);
        assert_eq!(serving(None, counter(true, true, true, true), thing), take);
        assert_eq!(serving(None, counter(true, true, true, false), thing), meal);
    }

    #[test]
    fn the_trader_hands_coins_it_holds_to_the_seller_or_puts_them_back_in_the_till() {
        let paid = grip(PUT, 6, thing(8), 0);
        let back = grip(PUT, 6, thing(7), 0);
        assert_eq!(
            serving(Some((6, COIN)), counter(false, true, false, false), thing),
            paid
        );
        assert_eq!(
            serving(Some((6, COIN)), counter(false, false, false, false), thing),
            back
        );
    }

    /// A memory of a thing of its own seen at (3, 4), found gone since if
    /// `gone`.
    fn own(gone: bool) -> Option<Recall> {
        Some(Recall {
            gone,
            mine: true,
            x: 3,
            y: 4,
            ..Recall::default()
        })
    }

    #[test]
    fn a_thing_of_its_own_lies_where_it_saw_it_unless_gone() {
        assert_eq!((lying(own(false)), lying(own(true))), (Some((3, 4)), None));
    }

    #[test]
    fn a_thing_of_its_own_gone_is_lost_where_it_last_saw_it() {
        assert_eq!(
            (lost_at(own(false)), lost_at(own(true))),
            (None, Some((3, 4)))
        );
    }

    #[test]
    fn dwarves_without_a_walker_or_destination_are_left_alone() {
        let dwarf = Mind::default().to_words();
        let tasks = system("tasks");
        let ran = Run::of(tasks.as_ref())
            .with(Mind::NAME, Mind::WORDS, &rows([(0, dwarf.clone())]))
            .run(2, &tuning::given::config("tasks"))
            .unwrap();
        assert_eq!(ran.value(Mind::NAME, 0).unwrap(), &dwarf[..]);
    }

    /// Runs `feel` for dwarf 0, which heard `heard` last tick and feels
    /// as `regards` say: its Mood and the Regards after, and what it
    /// spawned.
    fn feel(heard: &[Heard], regards: &[(u32, Regard)]) -> (Mood, Option<Regard>, Vec<Regard>) {
        let feel = system("feel");
        let heard: Vec<(u32, Vec<u32>)> = (50..).zip(heard.iter().map(Heard::to_words)).collect();
        let regards: Vec<(u32, Vec<u32>)> = regards
            .iter()
            .map(|(slot, regard)| (*slot, regard.to_words()))
            .collect();
        let ran = Run::of(feel.as_ref())
            .with(
                Mind::NAME,
                Mind::WORDS,
                &rows([(0, Mind::default().to_words())]),
            )
            .with(
                Walker::NAME,
                Walker::WORDS,
                &rows([(0, Walker::default().to_words())]),
            )
            .with(Heard::NAME, Heard::WORDS, &heard)
            .with(
                Mood::NAME,
                Mood::WORDS,
                &rows([(0, Mood::default().to_words())]),
            )
            .with(Regard::NAME, Regard::WORDS, &regards)
            .run(60, &{
                // Its own settings, regard not fading nor capped, that
                // what is heard shows alone.
                let mut config = tuning::given::config("feel");
                config.insert("fade".to_string(), 0);
                config.insert("regards".to_string(), 0);
                config
            })
            .unwrap();
        let spawned = spawned(&ran.commands)
            .iter()
            .map(|(_, words)| Regard::read(words))
            .collect();
        let regard = ran.value(Regard::NAME, 40).map(Regard::read);
        (
            Mood::read(ran.value(Mood::NAME, 0).unwrap()),
            regard,
            spawned,
        )
    }

    /// What dwarf 0 heard dwarf 1 say last tick, of `topic`, about dwarf 2
    /// with `feeling`.
    fn said(topic: u32, feeling: i32) -> Heard {
        Heard {
            who: Entity::new(0, 0),
            speaker: Entity::new(1, 0),
            topic,
            about: Entity::new(2, 0),
            feeling,
            said: u32::MAX - 1,
            ..Heard::default()
        }
    }

    /// What dwarf 0 feels for dwarf 1.
    fn feels(warmth: i32) -> (u32, Regard) {
        (
            40,
            Regard {
                who: Entity::new(0, 0),
                whom: Entity::new(1, 0),
                warmth,
            },
        )
    }

    #[test]
    fn talk_heard_warms_a_dwarf_to_the_speaker() {
        let (_, regard, _) = feel(&[said(CHAT_TALK, 0)], &[feels(0)]);
        let warm_chat = tuning::given::setting("feel", "warm_chat").unwrap();
        assert_eq!(i64::from(regard.unwrap().warmth), warm_chat);
    }

    #[test]
    fn talk_heard_cheers_a_dwarf() {
        let (mood, _, _) = feel(&[said(CHAT_TALK, 0)], &[]);
        let chatted = tuning::given::setting("feel", "chatted").unwrap();
        assert_eq!(i64::from(mood.level), chatted);
    }

    #[test]
    fn gossip_moves_a_dwarf_part_of_the_way_the_speaker_feels_unless_it_thinks_ill_of_it() {
        // One `hearsay`th of the way (D-408: a third, friends talking
        // every third turn).
        let hearsay =
            i32::try_from(crate::tuning::given::setting("feel", "hearsay").unwrap()).unwrap();
        let (_, _, believed) = feel(&[said(GOSSIP, 500)], &[feels(0)]);
        let (_, _, doubted) = feel(&[said(GOSSIP, 500)], &[feels(-1)]);
        let about = |regards: Vec<Regard>| {
            regards
                .iter()
                .map(|regard| (regard.whom.slot, regard.warmth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (about(believed), about(doubted)),
            (vec![(2, 500 / hearsay)], vec![])
        );
    }

    /// Dwarf 0 at (1, 1) holds mushroom 6 in hand 5; dwarf 1 lies spent
    /// at (30, 1), far out of sight, and cried for help if `cried`. What
    /// dwarf 0 sets out to do, and for whom.
    fn hearing(cried: bool) -> (u32, u32) {
        let walker = |x| {
            Walker {
                x,
                y: 1,
                ..Walker::default()
            }
            .to_words()
        };
        // The catalogue: mushrooms, at 60, are food; 6 is one, in hand 5.
        let mushroom = Kind {
            number: MUSHROOM,
            ..Kind::default()
        };
        let one = Stack {
            kind: MUSHROOM,
            count: 1,
        };
        let link = |to, how| {
            Attached {
                to: Entity::new(to, 0),
                how,
            }
            .to_words()
        };
        let cry = Heard {
            who: Entity::new(0, 0),
            speaker: Entity::new(1, 0),
            topic: HELP,
            about: Entity::new(1, 0),
            said: u32::MAX - 10,
            ..Heard::default()
        }
        .to_words();
        let dwarf = Mind::default().to_words();
        let to = Destination::default().to_words();
        let mut columns: Vec<Column> = vec![
            (
                Walker::NAME,
                Walker::WORDS,
                rows([(0, walker(1)), (1, walker(30))]),
            ),
            (Kind::NAME, Kind::WORDS, rows([(60, mushroom.to_words())])),
            (Stack::NAME, Stack::WORDS, rows([(6, one.to_words())])),
            (
                Edible::NAME,
                Edible::WORDS,
                rows([(60, Edible::default().to_words())]),
            ),
            (
                Attached::NAME,
                Attached::WORDS,
                rows([(5, link(0, 1)), (6, link(5, 2))]),
            ),
            ("Hand", 0, rows([(5, Vec::new())])),
            (
                Energy::NAME,
                Energy::WORDS,
                rows([(1, Energy { amount: 0, most: 9 }.to_words())]),
            ),
            (
                Heard::NAME,
                Heard::WORDS,
                if cried {
                    rows([(50, cry)]).to_vec()
                } else {
                    Vec::new()
                },
            ),
            (
                Mind::NAME,
                Mind::WORDS,
                rows([(0, dwarf.clone()), (1, dwarf)]),
            ),
            (
                Destination::NAME,
                Destination::WORDS,
                rows([(0, to.clone()), (1, to)]),
            ),
            (Grip::NAME, Grip::WORDS, rows([(5, IDLE.to_words())])),
            (
                Thought::NAME,
                Thought::WORDS,
                rows([(0, Thought::default().to_words())]),
            ),
        ];
        // The ground known, that it weighs places there (D-293).
        let known = |cx: u32| {
            [cx, 0, 0]
                .into_iter()
                .chain(std::iter::repeat_n(0xFFFF, 16))
                .collect::<Vec<u32>>()
        };
        columns.push((
            Known::NAME,
            Known::WORDS,
            rows([(70, known(0)), (71, known(1))]),
        ));
        columns.extend(minds());
        let dwarves = think_then_act(&columns, &[0, 1], 60);
        let dwarf = Mind::read(&dwarves[0].1);
        (dwarf.task, dwarf.aid.slot)
    }

    /// A component's column for a [`Run`]: its name, words a value, rows.
    type Column = (&'static str, usize, Vec<(u32, Vec<u32>)>);

    /// The colony's own minds (D-117): rules, steps, habits, branches
    /// and senses, from slot 1000 on.
    fn minds() -> Vec<Column> {
        let (senses, rules, habits, branches, steps) = policy::colony_parts();
        let from = |words: Vec<Vec<u32>>| -> Vec<(u32, Vec<u32>)> { (1000..).zip(words).collect() };
        vec![
            (
                Rule::NAME,
                Rule::WORDS,
                from(rules.iter().map(Rule::to_words).collect()),
            ),
            (
                Op::NAME,
                Op::WORDS,
                from(steps.iter().map(Op::to_words).collect()),
            ),
            (
                Habit::NAME,
                Habit::WORDS,
                from(habits.iter().map(Habit::to_words).collect()),
            ),
            (
                Branch::NAME,
                Branch::WORDS,
                from(branches.iter().map(Branch::to_words).collect()),
            ),
            (
                Sense::NAME,
                Sense::WORDS,
                from(senses.iter().map(Sense::to_words).collect()),
            ),
        ]
    }

    /// `think` over `columns`, then `tasks`, with the intents of
    /// `dwarves` that it chose (D-131): the Mind column `tasks` leaves.
    fn think_then_act(columns: &[Column], dwarves: &[u32], slots: u32) -> Vec<(u32, Vec<u32>)> {
        fn given<'a>(run: Run<'a>, columns: &[Column]) -> Run<'a> {
            columns
                .iter()
                .fold(run, |run, (name, words, rows)| run.with(name, *words, rows))
        }
        let none = Intent::default().to_words();
        let chose: Vec<(u32, Vec<u32>)> =
            dwarves.iter().map(|&dwarf| (dwarf, none.clone())).collect();
        let think = system("think");
        let thought = given(Run::of(think.as_ref()), columns)
            .with(Intent::NAME, Intent::WORDS, &chose)
            .run(slots, &tuning::given::config("think"))
            .unwrap();
        let intents: Vec<(u32, Vec<u32>)> = dwarves
            .iter()
            .filter_map(|&dwarf| Some((dwarf, thought.value(Intent::NAME, dwarf)?.to_vec())))
            .collect();
        let tasks = system("tasks");
        let acted = given(Run::of(tasks.as_ref()), columns)
            .with(Intent::NAME, Intent::WORDS, &intents)
            .run(slots, &tuning::given::config("tasks"))
            .unwrap();
        dwarves
            .iter()
            .filter_map(|&dwarf| Some((dwarf, acted.value(Mind::NAME, dwarf)?.to_vec())))
            .collect()
    }

    #[test]
    fn jobs_worked_out_side_by_side_come_back_in_order() {
        // Enough jobs for threads of their own, and too few.
        let many: Vec<u32> = (0..1000).collect();
        let squared = side_by_side(&many, |&job| job * job);
        assert_eq!(
            squared,
            many.iter().map(|&job| job * job).collect::<Vec<_>>()
        );
        assert_eq!(side_by_side(&[3_u32], |&job| job + 1), vec![4]);
    }

    #[test]
    fn a_dwarf_thinks_again_only_on_its_turn() {
        // Thinking every other tick, at tick 0, dwarf 1, which has chosen
        // already, keeps what it chose; dwarf 2 thinks.
        let dwarf = Mind::default().to_words();
        let chose = Intent {
            ready: true,
            task: SLEEP,
            ..Intent::default()
        }
        .to_words();
        let mut every = tuning::given::config("think");
        every.insert("think_every".to_string(), 2);
        let think = system("think");
        let ran = Run::of(think.as_ref())
            .with(
                Mind::NAME,
                Mind::WORDS,
                &rows([(1, dwarf.clone()), (2, dwarf)]),
            )
            .with(
                Intent::NAME,
                Intent::WORDS,
                &rows([(1, chose.clone()), (2, chose.clone())]),
            )
            .run(4, &every)
            .unwrap();
        assert_eq!(ran.value(Intent::NAME, 1).unwrap(), chose.as_slice());
    }

    #[test]
    fn a_dwarf_with_food_goes_to_feed_one_it_heard_cry_out_but_cannot_see() {
        assert_ne!(hearing(false).0, FEED);
        assert_eq!(hearing(true), (FEED, 1));
    }

    /// The market's larder, as the composition gives it (D-390).
    fn larder() -> Larder {
        Larder::of(tuning::given::of("market")).unwrap()
    }

    #[test]
    fn a_meal_costs_more_the_fewer_the_larder_holds() {
        assert_eq!(
            (
                larder().price(larder().most),
                larder().price(larder().most - 1)
            ),
            (larder().price, larder().price + larder().scarcity)
        );
    }

    /// Runs `market` for market 0, its larder `larder` holding `meals`
    /// meals, so many ticks before it restocks: its Market after, and
    /// how many meals it brought.
    fn trade(restock: u32, larder: u32, meals: u32) -> (Market, usize) {
        let market = Market {
            price: 0,
            restock,
            larder: Entity::new(larder, 0),
            till: Entity::NONE,
        }
        .to_words();
        let inside = Attached {
            to: Entity::new(larder, 0),
            how: INSIDE,
        }
        .to_words();
        let held: Vec<(u32, &[u32])> = (1..=meals).map(|slot| (slot, inside.as_slice())).collect();
        // The catalogue: meals, at 60, are food.
        let meal = Kind {
            number: MEAL,
            ..Kind::default()
        };
        let held: Vec<(u32, Vec<u32>)> = held
            .iter()
            .map(|(slot, words)| (*slot, words.to_vec()))
            .collect();
        let market_system = system("market");
        let ran = Run::of(market_system.as_ref())
            .with(Attached::NAME, Attached::WORDS, &held)
            .with(Kind::NAME, Kind::WORDS, &rows([(60, meal.to_words())]))
            .with(
                Edible::NAME,
                Edible::WORDS,
                &rows([(60, Edible::default().to_words())]),
            )
            .with(Market::NAME, Market::WORDS, &rows([(0, market.to_vec())]))
            .run(10, &tuning::given::config("market"))
            .unwrap();
        // Nothing in the till to carry off: any command is a meal brought.
        let brought = ran.commands.len();
        (Market::read(ran.value(Market::NAME, 0).unwrap()), brought)
    }

    #[test]
    fn the_trader_brings_no_meal_from_nowhere_when_it_is_time_to() {
        // The caravan's time comes round, but it brings no meal: what
        // the stall sells is what the dwarves made (D-339).
        let (waiting, none) = trade(2, 9, 0);
        let (restocked, brought) = trade(1, 9, 0);
        assert_eq!((waiting.restock, none), (1, 0));
        assert_eq!((restocked.restock, brought), (larder().restock, 0));
    }

    #[test]
    fn the_trader_prices_a_meal_by_how_many_its_larder_holds() {
        let (market, _) = trade(2, 9, 2);
        assert_eq!(market.price, larder().price(2));
    }

    #[test]
    fn the_price_is_the_larders_at_the_caravans_time() {
        let (market, _) = trade(1, 9, 2);
        assert_eq!(market.price, larder().price(2));
    }

    #[test]
    fn a_larder_that_is_gone_gets_no_meals() {
        let (market, brought) = trade(1, 99, 0);
        assert_eq!((market.price, brought), (larder().price(0), 0));
    }
}
