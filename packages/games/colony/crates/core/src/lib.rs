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
//! `inertia`, what keeping on with a task counts; `commit`, whether one
//! taken up is kept to till it is done, but for a need past `pressing`
//! (D-482); `distance`, what a
//! tile to walk costs; `wet`, the least water a pool tile is worth
//! going to; and `thirst`, `hunger` and `social`, how much each need
//! weighs, as for `feel`. Each defaults to the constant of its name.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// How dwarves grow old (D-523).
pub mod aging;
/// Taking things apart (D-163).
pub mod apart;
/// How desirable each place is to be at (D-499).
pub mod appeal;
/// Newcomers: migrants and children (D-145).
pub mod arrive;
/// What lies between two dwarves (D-552).
pub mod bond;
/// Fights between bodies (D-539).
pub mod burn;
/// How calm a place is to sleep in (D-502).
pub mod calm;
/// The colony's catalogue of things (D-109).
pub mod catalogue;
/// Crafting at workshops (D-115).
pub mod craft;
/// The grand caverns, found and lived in (D-538).
pub mod delve;
pub mod dig;
pub mod discover;
/// What each part of a level is laid out for (D-501).
pub mod district;
pub mod faces;
pub mod feel;
/// Furniture put where it serves (D-498).
pub mod fittings;
pub mod fray;
/// Trees on the surface, growing and sowing (D-153).
pub mod grime;
pub mod grove;
pub mod heed;
pub mod injury;
pub mod keyhash;
/// The architect's layouts, solved by wave function collapse (D-332).
pub mod layout;
/// The colony's maps: distance fields, traffic and needs (D-245).
pub mod maps;
pub mod market;
/// A dwarf's inner life: its temper and mood (D-82).
pub mod melee;
pub mod mind;
/// Death among the living (D-532).
pub mod mourn;
/// What the dwarves think (D-527).
pub mod muse;
pub mod nature;
/// The colony's plan, drafted by its architect (D-125).
pub mod plan;
pub mod plot;
pub mod policy;
pub mod practice;
pub mod prices;
/// The seasons of the land above (D-662).
pub mod season;
/// What dwarves own, the treasury, and how the colony governs itself
/// (D-164 to D-171).
pub mod slip;
pub mod smell;
pub mod society;
pub mod space;
pub mod sprout;
pub mod stock;
/// What the dug tiles bear (D-518).
pub mod strain;
pub mod talk;
pub mod tasks;
/// The roles dwarves take up and drop as the colony needs (D-124, D-152).
pub mod trades;
pub mod tuning;
/// Leisure, and the pastimes that build it up (D-143).
pub mod unwind;
/// Picks and tools that wear with work (D-142).
pub mod wear;

pub use arrive::{ArriveReads, ArriveWrites};
pub use burn::{BurnReads, BurnWrites};
pub use craft::{CraftReads, CraftWrites, makings, supply};
pub use dig::{DigReads, DigWrites};
pub use discover::{DiscoverReads, DiscoverWrites};
pub use faces::{FacesReads, FacesWrites};
pub use feel::{FeelReads, FeelWrites};
pub use grove::{GroveReads, GroveWrites};
pub use heed::{HeedReads, HeedWrites};
pub use injury::{InjuryReads, InjuryWrites};
pub use maps::{MapsReads, MapsWrites};
pub use market::{TradeReads, TradeWrites};
pub use practice::{PracticeReads, PracticeWrites};
pub use society::{SocietyReads, SocietyWrites};
pub use sprout::{SproutReads, SproutWrites};
pub use tasks::*;
pub use trades::{RolesReads, RolesWrites};
pub use unwind::{UnwindReads, UnwindWrites};
pub use wear::{WearReads, WearWrites, Worn};

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

/// How many jobs a core takes at a time, working side by side (D-135).
/// Not tuning: how work is shared among cores, not what the colony does (D-390).
pub const SIDE_BY_SIDE: usize = 16;

/// Whether the word numbered `number` of the list `all` is among `some`,
/// a list of the vocabulary's naming words of another by name (D-156).
pub fn listed(some: &[&str], all: &[&str], number: u32) -> bool {
    usize::try_from(number)
        .ok()
        .and_then(|at| all.get(at))
        .is_some_and(|name| some.contains(name))
}

/// What may be done at a thing, as its Offer's words: be one of the
/// minds' set of places `set` (D-161).
pub fn offer(set: u32) -> Vec<u32> {
    Offer { set }.to_words()
}

/// Whether what holds `energy`, food on the ground, is ripe: grown to
/// `ripe_at` hundredths of what it holds full (D-120, D-153).
pub fn ripe(energy: Energy, ripe_at: u32) -> bool {
    energy.amount.saturating_mul(100) >= energy.most.saturating_mul(ripe_at)
}

/// The catalogue's kinds and the workshops, by name, generated from
/// `data/content` (D-156).
pub mod content {
    include!(concat!(env!("OUT_DIR"), "/content.rs"));
}

/// The words the colony's minds are written in, generated from
/// `data/minds/vocabulary.ron` (D-117).
pub mod words {
    include!(concat!(env!("OUT_DIR"), "/words.rs"));
}

pub use antwika_abi::command_words::PluginCommand;
pub use antwika_abi::descriptor::{FfiSlice, FfiStr, SchemaEntry, SystemEntry};
pub use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn, run_kernel};
pub use antwika_domain::entity::Entity;
pub use antwika_domain::rng::random_u32;
pub use antwika_domain::storage::ColumnRef;
pub use catalogue::*;
pub use common_components::chronicle::{self, known, note};
pub use common_components::grid::{Grid, Regions, beside, in_sight, reached};
pub use common_components::hold::{
    BEAR, HELD, INSIDE, LOOSE, Links, Living, PUT, Strength, TAKE, THROW, alive, carry, near, works,
};
pub use common_components::places::Places;
pub use common_components::rules::{entity, split, value_mut};
pub use common_components::speech::{CHAT as CHAT_TALK, GOSSIP, HELP, OFFER, WANT};
pub use common_components::terrain::{SIDE, Spot, Terrain, chunk_of, set_rock};
pub use common_components::{
    Air, Attached, Basin, Brawn, Chunk, Container, Deed, Destination, Drain, Drink, Ear, Earth,
    Energy, Exertion, Eye, Fat, Fill, Film, Foot, Grip, Grow, Hand, Harm, Health, Heard, Heart,
    Hide, Kind, Knock, Lame, Leaves, Lie, Lift, Limb, Lock, Mouth, Note, Number, Pipe, Position,
    Pour, Puddle, Pump, Recall, Rest, Rots, Seep, Shove, Size, Sole, Solid, Sown, Stack, Stair,
    Stiff, Stomach, Stride, Sweat, Tile, Upkeep, Utterance, Valve, Vital, Vivid, Walker, Wall,
    Wary, Water,
};
pub use components::{
    Account, Age, Anatomy, Appeal, Arrival, Barter, Bears, Beast, Bed, Begun, Blood, Blueprint,
    Branch, Breed, Buried, Calling, Cavern, Chatter, Cheer, Coffer, Colony, Crafting, Crime, Dead,
    Decor, Dent, Digs, District, Doing, Door, Draft, Draught, Edible, Errand, Face, Fighter, Fits,
    Fitted, Flora, Fond, Footfall, Founder, Garb, Grave, Grime, Habit, Holds, Hollow, Hospital,
    Ice, Intent, Kept, Kin, Known, Lease, Leisure, Light, Load, Lode, Looks, Loss, Maimed, Mark,
    Market, Mind, Mood, Musing, Name, Nature, Natures, Offer, Oil, Oils, Op, Opens, Owner, Pastime,
    Physique, Piece, Plan, Plants, Plot, Polity, Pool, Recipe, Reckoning, Regard, Renown, Role,
    Room, Rule, Season, Sense, Sex, Shaken, Skill, Smell, Soaks, Soil, Sort, Species, Sprouts,
    Stored, Stows, Strain, Stratum, Temper, Thought, Timber, Toil, Tool, Torch, Trader, Tree, Vein,
    Venture, Wear, Wears, Witness, Workshop, Worth, Wound, Youth,
};
pub use policy::{PlaceSenses, Policy, Senses, Settings, many, so};
pub use std::collections::{BTreeMap, BTreeSet};
pub use words::{acts, holdings, objects, parts, place_sensors, places, roles, sensors, sources};

/// Tasks.
pub const MINE: u32 = words::tasks::MINE;
pub const DRINK: u32 = words::tasks::DRINK;
pub const EAT: u32 = words::tasks::EAT;
pub const SLEEP: u32 = words::tasks::SLEEP;
pub const ROUGH: u32 = words::tasks::ROUGH;
pub const STOCK: u32 = words::tasks::STOCK;
pub const CARRY_HELP: u32 = words::tasks::HELP;
pub const FEED: u32 = words::tasks::FEED;
pub const CHAT: u32 = words::tasks::CHAT;
pub const CRAFT: u32 = words::tasks::CRAFT;
pub const SELL: u32 = words::tasks::SELL;
pub const BUILD: u32 = words::tasks::BUILD;
pub const DRAFT: u32 = words::tasks::DRAFT;
pub const HAUL: u32 = words::tasks::HAUL;
pub const TEND: u32 = words::tasks::TEND;
pub const BUY: u32 = words::tasks::BUY;
pub const DEAL: u32 = words::tasks::DEAL;
pub const UNWIND: u32 = words::tasks::UNWIND;
pub const DIRECT: u32 = words::tasks::DIRECT;
pub const CHOP: u32 = words::tasks::CHOP;
pub const SETTLE: u32 = words::tasks::SETTLE;
pub const PAY: u32 = words::tasks::PAY;
/// Working a pump (D-503).
pub const PUMP: u32 = words::tasks::PUMP;
/// A well kept: its tag put right and its coins carried to the coffer
/// (D-328).
pub const KEEP_WELL: u32 = words::tasks::KEEP;
/// A wound tended (D-427).
pub const HEAL: u32 = words::tasks::HEAL;
/// Blood scrubbed up (D-433).
pub const SCRUB: u32 = words::tasks::SCRUB;
/// A seed sown (D-454).
pub const SOW: u32 = words::tasks::SOW;
/// A wound looked at (D-428).
pub const DIAGNOSE: u32 = words::tasks::DIAGNOSE;
/// A lamp refilled at a barrel of lamp oil (D-428, D-457).
pub const REFILL: u32 = words::tasks::REFILL;
pub const STORE: u32 = words::tasks::STORE;
pub const STEAL: u32 = words::tasks::STEAL;
/// Fitting itself out with what it lacks (D-516).
pub const OUTFIT: u32 = words::tasks::OUTFIT;
/// Laying one of the dead to rest (D-524).
pub const BURY: u32 = words::tasks::BURY;
/// Standing by the grave at a funeral (D-533).
pub const MOURN: u32 = words::tasks::MOURN;
/// Bearing the news of a death to one that has not heard (D-532).
pub const NEWS: u32 = words::tasks::NEWS;
/// Looking for one that never came back (D-532).
pub const SEARCH: u32 = words::tasks::SEARCH;
/// A fierce creature after a dwarf (D-539).
pub const HUNT: u32 = words::tasks::HUNT;
/// Fighting one off (D-539).
pub const FIGHT: u32 = words::tasks::FIGHT;
/// Running from one (D-539).
pub const FLEE: u32 = words::tasks::FLEE;
/// Going about its cavern (D-538).
pub const PROWL: u32 = words::tasks::PROWL;
/// What the dead are at: nothing (D-531).
pub const DEAD: u32 = words::tasks::DEAD;
/// Washing off what sticks to it (D-644).
pub const WASH: u32 = words::tasks::WASH;
/// Away from where it fought (D-660).
pub const LEAVE: u32 = words::tasks::LEAVE;
/// Creeping up on one it means to kill (D-693). Not tuning: a number that names it.
pub const CREEP: u32 = words::tasks::CREEP;
pub const TRY: u32 = words::tasks::TRY;
/// What an axe is the tool for: felling, as if a workshop (D-153).
pub const FELLING: u32 = content::workshops::FELLING;
/// The steps of an errand (D-128).
/// Not tuning: a number that names it (D-390).
pub const FETCH: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub const DELIVER: u32 = 2;
/// A cask carried down to a supply, on its way to a pool to be filled,
/// or at it (D-235).
/// Not tuning: a number that names it (D-390).
pub const FILL: u32 = 3;
/// The workshops by number (D-115, D-125): the mason's bench, whose store
/// holds stone blocks, and the drafting table, where the architect draws
/// the plan.
pub const MASON: u32 = content::workshops::MASON_BENCH;
pub const DRAFTING_TABLE: u32 = content::workshops::DRAFTING_TABLE;
/// Where coins are minted (D-172).
pub const MINT: u32 = content::workshops::MINT;

/// What the colony builds where its plan says (D-127, D-157), by the
/// kind of mark it is built at and the workshop's number, 0 for the
/// rest.
pub type Prints = BTreeMap<(u32, u32), Blueprint>;

/// The colony's blueprints, of the Blueprint column.
pub fn blueprints(column: ColumnRef<'_>) -> Prints {
    tasks::entries(column)
        .map(|(_, words)| Blueprint::read(words))
        .map(|print| ((print.mark, print.number), print))
        .collect()
}

/// The stone blocks building what `mark` marks takes, as its blueprint
/// says; with none, more than there are. A site's `what` is the workshop
/// its blueprint is of; any other mark's blueprint is its kind's alone,
/// as a door's `what` is the way into its room (D-191).
pub fn blocks_for(mark: &Mark, prints: &Prints) -> u32 {
    // Taking apart takes none, and gives its blocks back (D-296).
    // And furnishing takes the thing alone (D-498).
    if [APART_MARK, RAZE_MARK, FIT_MARK].contains(&mark.kind) {
        return 0;
    }
    let number = if mark.kind == SITE_MARK { mark.what } else { 0 };
    prints
        .get(&(mark.kind, number))
        .map_or(u32::MAX, |print| print.blocks)
}

/// The parts building what `mark` marks takes, each its kind and how
/// many, as its blueprint says (D-414): a workshop's, laid beside its site
/// by haulers; a place to furnish, the thing itself (D-498); any other
/// thing built, what its blueprint names, if anything (D-508).
pub fn parts_for(mark: &Mark, prints: &Prints) -> Vec<(u32, u32)> {
    if mark.kind == FIT_MARK {
        return vec![(mark.what, 1)];
    }
    // Only a workshop's `what` tells its blueprint; a plot's is its crop.
    let number = if mark.kind == SITE_MARK { mark.what } else { 0 };
    prints
        .get(&(mark.kind, number))
        .map(|print| {
            [
                (print.part, print.part_count),
                (print.part2, print.part2_count),
                (print.part3, print.part3_count),
                (print.part4, print.part4_count),
                (print.part5, print.part5_count),
                (print.part6, print.part6_count),
            ]
            .into_iter()
            .filter(|&(_, count)| count > 0)
            .collect()
        })
        .unwrap_or_default()
}

/// Whether a mark of `kind` is a place to build at: a bed's, a
/// workshop's site, a well's (D-153), or a door's (D-168).
pub fn to_build_at(kind: u32) -> bool {
    kind == SITE_MARK
        || kind == CISTERN_MARK
        || kind == DRAIN_MARK
        || PARTS_ON.contains(&kind)
        || kind == PLOT_MARK
        || kind == GRAVE_MARK
        || kind == BED_MARK
        || kind == WELL_MARK
        || kind == DOOR_MARK
        || kind == WALL_MARK
        || kind == FLOOR_MARK
        || kind == APART_MARK
        || kind == RAZE_MARK
        || kind == TORCH_MARK
        || kind == HOSPITAL_MARK
        || kind == COFFER_MARK
        || kind == SMOOTH_MARK
}
/// The kinds of the plan's marks: rock to dig, a bed's place, a
/// workshop's site; the ticks of drafting a step of the plan takes; and
/// how few marks of rock to dig left it drafts more.
/// Not tuning: a number that names it (D-390).
pub const DIG_MARK: u32 = 0;
/// Not tuning: a number that names it (D-390).
pub const BED_MARK: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub const SITE_MARK: u32 = 2;
/// Not tuning: a number that names it (D-390).
pub const PILE_MARK: u32 = 3;
/// A well's place (D-153): a pool dug and walled with stone blocks.
/// Not tuning: a number that names it (D-390).
pub const WELL_MARK: u32 = 4;
/// A door's place, in a room's doorway (D-168).
/// Not tuning: a number that names it (D-390).
pub const DOOR_MARK: u32 = 5;
/// A wall's place, of a room built on open ground (D-172).
/// Not tuning: a number that names it (D-390).
pub const WALL_MARK: u32 = 6;
/// A supply's place (D-235): food, drink and casks of water stocked by
/// the miners at work below, so that they need not climb for them.
/// Not tuning: a number that names it (D-390).
pub const SUPPLY_MARK: u32 = 7;
/// A stair's place (D-276): another stair between a level and the one
/// below, where the traffic would be spared more walk than its blocks'
/// fetch takes; built by the opener.
/// Not tuning: a number that names it (D-390).
pub const STAIR_MARK: u32 = 8;
/// A workshop to take apart (D-296), `what` its number: its stone blocks
/// laid down where it stood, and what its store held, as the plan has
/// built it anew where the dwarves now are.
/// Not tuning: a number that names it (D-390).
pub const APART_MARK: u32 = 9;
/// A floor's place (D-333): a floor of stone laid on the ground.
/// Not tuning: a number that names it (D-390).
pub const FLOOR_MARK: u32 = 10;
/// A thing built to take apart (D-335), `what` the mark it was built at:
/// a wall, a door, a bed or a floor; its blocks laid down where it stood.
/// Not tuning: a number that names it (D-390).
pub const RAZE_MARK: u32 = 11;
/// A torch's place (D-427): where the colony walks below, far from any
/// light, a torch built of a stone block.
/// Not tuning: a number that names it (D-390).
pub const TORCH_MARK: u32 = 12;
/// A hospital bed's place (D-428): a bed where the badly wounded lie,
/// stocked with bandages and splints.
/// Not tuning: a number that names it (D-390).
pub const HOSPITAL_MARK: u32 = 13;
/// A coffer's place (D-459): another coffer of the colony's, on a level
/// where dwarves wait for their pay with none.
/// Not tuning: a number that names it (D-390).
pub const COFFER_MARK: u32 = 14;
/// A rock wall to smooth (D-465): rock standing as a room's wall,
/// dressed by a mason where it stands, for the work alone.
/// Not tuning: a number that names it (D-390).
pub const SMOOTH_MARK: u32 = 15;
/// A place to furnish (D-498), `what` the kind of thing to stand, lie or
/// hang there: made and carried there as a workshop's part is.
/// Not tuning: a number that names it (D-390).
pub const FIT_MARK: u32 = 16;
/// A cistern's place (D-497): a basin cut in the floor, that water runs
/// into and is drunk from.
/// Not tuning: a number that names it (D-390).
pub const CISTERN_MARK: u32 = 17;
/// A drain's place (D-497): a hole bored through the bed of a pool, for
/// its water to run down into the cistern below.
/// Not tuning: a number that names it (D-390).
pub const DRAIN_MARK: u32 = 18;
/// A length of pipe's place, in the floor (D-503).
/// Not tuning: a number that names it (D-390).
pub const PIPE_MARK: u32 = 19;
/// A valve's place, where a pipe draws from the pool beside it (D-503).
/// Not tuning: a number that names it (D-390).
pub const VALVE_MARK: u32 = 20;
/// A pump's place, over a basin on the level below (D-503).
/// Not tuning: a number that names it (D-390).
pub const PUMP_MARK: u32 = 21;
/// A tile of a plot a dwarf lays out for a crop it likes, `what` the crop's
/// kind (D-504).
/// Not tuning: a number that names it (D-390).
pub const PLOT_MARK: u32 = 22;
/// Where one of the dead is laid to rest, a cairn over it (D-524).
/// Not tuning: a number that names it (D-390).
pub const GRAVE_MARK: u32 = 23;
/// The marks whose thing is made up of parts brought to the place itself, not
/// laid down beside it: what furnishes, and the pipes and what drives them.
/// Not tuning: numbers that name them (D-390).
pub const PARTS_ON: [u32; 4] = [FIT_MARK, PIPE_MARK, VALVE_MARK, PUMP_MARK];
/// What a mining dwarf does (D-116): digs rock, channels a floor or a
/// roof, or builds a stair.
/// Not tuning: a number that names it (D-390).
pub const ROCK: u32 = 0;
/// Not tuning: a number that names it (D-390).
pub const FLOOR: u32 = 1;
/// Not tuning: a number that names it (D-390).
pub const ROOF: u32 = 2;
/// Not tuning: a number that names it (D-390).
pub const STAIRS: u32 = 3;

/// What a plain pick digs a tick, in hundredths of a tick's worth
/// (D-114); a pick's `digs` is on the same scale.
/// Not tuning: a unit numbers are counted in (D-390).
pub const PLAIN_PICK: u32 = 100;
/// The trader's larder, as the market's settings have it (D-390): the
/// most meals it holds, the ticks between two the trader brings in, a
/// meal's price with it full, and how much more each meal short of full
/// makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Larder {
    pub most: u32,
    pub restock: u32,
    pub price: u32,
    pub scarcity: u32,
}

impl Larder {
    /// The larder `setting` gives; `UNTUNED` if a setting is missing.
    pub fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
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
    pub fn price(self, stock: u32) -> u32 {
        self.most
            .saturating_sub(stock)
            .saturating_mul(self.scarcity)
            .saturating_add(self.price)
    }
}

/// How many things `inside` are, each as many as its stack, `count` of
/// it, or one if it is no stack (D-413): what a workshop's store holds.
pub fn items_in(inside: &[u32], count: impl Fn(u32) -> Option<u32>) -> u32 {
    inside
        .iter()
        .map(|&item| count(item).unwrap_or(1))
        .fold(0, u32::saturating_add)
}

/// How many things are in a list, as a count.
pub fn count<T>(list: &[T]) -> u32 {
    u32::try_from(list.len()).unwrap_or(u32::MAX)
}

/// The components `market` spawns what is left of a ware with.
pub const TRADE_MEAL: u32 = TradeWrites::stack;
pub const TRADE_ATTACHED: u32 = TradeWrites::attached;
pub const TRADE_TILE: u32 = TradeWrites::tile;
pub const TRADE_POSITION: u32 = TradeWrites::position;

/// The colony's own component types, for its plugin.
pub static SCHEMAS: [SchemaEntry; 126] = [
    Season::SCHEMA,
    Ice::SCHEMA,
    District::SCHEMA,
    Venture::SCHEMA,
    Age::SCHEMA,
    Grave::SCHEMA,
    Buried::SCHEMA,
    Begun::SCHEMA,
    Musing::SCHEMA,
    Cavern::SCHEMA,
    Beast::SCHEMA,
    Fighter::SCHEMA,
    Breed::SCHEMA,
    Flora::SCHEMA,
    Dead::SCHEMA,
    Loss::SCHEMA,
    Dent::SCHEMA,
    Smell::SCHEMA,
    Strain::SCHEMA,
    Soil::SCHEMA,
    Leaves::SCHEMA,
    Appeal::SCHEMA,
    Fits::SCHEMA,
    Fitted::SCHEMA,
    Basin::SCHEMA,
    Drain::SCHEMA,
    Lift::SCHEMA,
    Pipe::SCHEMA,
    Valve::SCHEMA,
    Pump::SCHEMA,
    Footfall::SCHEMA,
    Doing::SCHEMA,
    Soaks::SCHEMA,
    Puddle::SCHEMA,
    Film::SCHEMA,
    Sole::SCHEMA,
    Pour::SCHEMA,
    Wary::SCHEMA,
    Lame::SCHEMA,
    Stiff::SCHEMA,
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
    Sex::SCHEMA,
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
    Oil::SCHEMA,
    Oils::SCHEMA,
    Sort::SCHEMA,
    Stows::SCHEMA,
    Plants::SCHEMA,
];
