//! The minds of the dwarves and the trader: what each does next (D-75,
//! D-81). It decides; `dig` digs and `feel` feels, a tick later (D-100).

use super::*;

pub mod book;
pub mod choice;
pub mod ground;
pub mod memory;
pub mod supply;
pub use book::*;
pub use choice::*;
pub use ground::*;
#[allow(ambiguous_glob_reexports)]
pub use memory::*;
pub use supply::*;
// A mind's `known`, not the chronicle's.
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The trader's stall as `tasks` sees it this tick.
#[derive(Clone, Copy)]
pub struct Stall {
    pub tile: (i32, i32),
    pub market: Market,
    pub stock: u32,
}

/// Declares the components a dwarf's mind reads, `tasks` and `think`
/// alike, then those the one declared reads besides (D-131): a system's
/// columns come in the order declared, so each reads the shared ones with
/// [`TasksReads`].
macro_rules! mind_reads {
    ($(#[$meta:meta])* $name:ident { $($extra:ident: $component:ty),* $(,)? }) => {
        antwika_abi::reads! {
            $(#[$meta])*
            pub struct $name {
                water: crate::Water,
                walker: crate::Walker,
                solid: crate::Solid,
                tile: crate::Tile,
                pool: crate::Pool,
                torch: crate::Torch,
                light: crate::Light,
                hospital: crate::Hospital,
                bed: crate::Bed,
                kind: crate::Kind,
                market: crate::Market,
                attached: crate::Attached,
                deed: crate::Deed,
                hand: crate::Hand,
                stack: crate::Stack,
                edible: crate::Edible,
                trader: crate::Trader,
                mouth: crate::Mouth,
                recall: crate::Recall,
                digs: crate::Digs,
                brawn: crate::Brawn,
                energy: crate::Energy,
                rest: crate::Rest,
                temper: crate::Temper,
                health: crate::Health,
                stomach: crate::Stomach,
                chatter: crate::Chatter,
                heard: crate::Heard,
                vital: crate::Vital,
                mood: crate::Mood,
                regard: crate::Regard,
                chunk: crate::Chunk,
                lode: crate::Lode,
                recipe: crate::Recipe,
                workshop: crate::Workshop,
                container: crate::Container,
                stair: crate::Stair,
                air: crate::Air,
                rule: crate::Rule,
                op: crate::Op,
                habit: crate::Habit,
                branch: crate::Branch,
                sense: crate::Sense,
                worth: crate::Worth,
                cheer: crate::Cheer,
                role: crate::Role,
                plan: crate::Plan,
                mark: crate::Mark,
                blueprint: crate::Blueprint,
                decor: crate::Decor,
                tool: crate::Tool,
                sprouts: crate::Sprouts,
                stratum: crate::Stratum,
                wear: crate::Wear,
                wears: crate::Wears,
                leisure: crate::Leisure,
                pastime: crate::Pastime,
                youth: crate::Youth,
                kin: crate::Kin,
                crafting: crate::Crafting,
                toil: crate::Toil,
                tree: crate::Tree,
                offer: crate::Offer,
                species: crate::Species,
                nature: crate::Nature,
                account: crate::Account,
                coffer: crate::Coffer,
                owner: crate::Owner,
                polity: crate::Polity,
                garb: crate::Garb,
                holds: crate::Holds,
                opens: crate::Opens,
                room: crate::Room,
                lease: crate::Lease,
                lock: crate::Lock,
                crime: crate::Crime,
                door: crate::Door,
                wall: crate::Wall,
                puddle: crate::Puddle,
                film: crate::Film,
                sole: crate::Sole,
                soaks: crate::Soaks,
                earth: crate::Earth,
                known: crate::Known,
                kept: crate::Kept,
                grow: crate::Grow,
                wound: crate::Wound,
                blood: crate::Blood,
                oil: crate::Oil,
                oils: crate::Oils,
                sown: crate::Sown,
                plants: crate::Plants,
                $($extra: $component,)*
            }
        }
    };
}

mind_reads! {
    /// The components a dwarf's mind reads.
    TasksReads {}
}

mind_reads! {
    /// The components `tasks` reads: what the mind reads, and what each
    /// dwarf has chosen to do (D-131).
    ActReads { intent: crate::Intent }
}

mind_reads! {
    /// The components `think` reads: what the mind reads, and what each
    /// dwarf is doing, which `tasks` writes (D-131).
    ThinkReads {
        dwarf: crate::Mind,
        destination: crate::Destination,
        errand: crate::Errand,
        grip: crate::Grip,
        drink: crate::Drink,
        lie: crate::Lie,
        thought: crate::Thought,
        barter: crate::Barter,
    }
}

antwika_abi::writes! {
    /// The components `think` writes.
    pub struct ThinkWrites {
        intent: crate::Intent,
    }
}

antwika_abi::writes! {
    /// The components `tasks` writes.
    pub struct TasksWrites {
        dwarf: crate::Mind,
        destination: crate::Destination,
        grip: crate::Grip,
        drink: crate::Drink,
        lie: crate::Lie,
        thought: crate::Thought,
        errand: crate::Errand,
        barter: crate::Barter,
        calling: crate::Calling,
        pour: crate::Pour,
        wary: crate::Wary,
        sown: crate::Sown,
    }
}

/// What every dwarf's mind works out alike from a frame's frozen world
/// (D-133): the beds, the cries for help heard lately, what each dwarf
/// remembers and what each feels for each other, and what lies loose.
#[derive(Default)]
pub struct View {
    pub loose: Vec<(u32, Spot, u32)>,
    pub bed_at: Vec<(u32, (i32, i32))>,
    pub all_beds: usize,
    pub called: BTreeSet<(u32, u32)>,
    pub minds: BTreeMap<u32, Vec<Recall>>,
    pub bonds: BTreeMap<(u32, u32), i32>,
    /// The offers and wants each dwarf heard lately, and every kind any
    /// dwarf was heard to want (D-139), with the most bid for it (D-376).
    pub deals: BTreeMap<u32, Vec<Heard>>,
    pub wanted_aloud: BTreeMap<u32, u32>,
}

/// A piece of a [`View`], each worked out side by side (D-136).
pub enum Piece {
    Beds(Vec<(u32, (i32, i32))>, usize),
    Called(BTreeSet<(u32, u32)>),
    Minds(BTreeMap<u32, Vec<Recall>>),
    Bonds(BTreeMap<(u32, u32), i32>),
    Loose(Vec<(u32, Spot, u32)>),
    Deals(BTreeMap<u32, Vec<Heard>>, BTreeMap<u32, u32>),
}

/// Where a builder fetches blocks from: a stack, and its tile.
pub type Source = (u32, Spot);

/// What `think` and `tasks` work out alike from a frame's frozen world
/// with the same settings (D-133, D-240): each piece worked out once, by
/// the first of them to ask for it, while the other works out another
/// or waits for it. Neither changes a column before it has all it asks.
#[derive(Default)]
pub struct Common {
    pub view: OnceLock<View>,
    pub policies: OnceLock<Vec<Policy>>,
    /// Chests lying loose, and the rooms with who lives in each.
    pub rooms: OnceLock<Rooms>,
    pub offered: OnceLock<BTreeMap<u32, Vec<(u32, Spot)>>>,
    /// The ground of every level, and the levels with rock left.
    pub ground: OnceLock<(Levels, BTreeSet<i32>)>,
    /// What any recipe takes, and the first workshop built taking each.
    pub taken: OnceLock<(BTreeSet<u32>, BTreeMap<u32, u32>)>,
    pub loads: OnceLock<Vec<(u32, Spot, u32)>>,
    pub work: OnceLock<Arc<Work>>,
    /// The decor lying loose on each level, each with its beauty, and
    /// where (D-137).
    pub decor: OnceLock<DecorOn>,
    /// The levels reached, and on each the regions beside rock a miner
    /// may dig.
    pub reach: OnceLock<Arc<Reach>>,
}

/// The reach kept from tick to tick, for each world, while what it is
/// worked out of is the same (D-371).
#[derive(Default)]
pub struct KeptReach {
    pub key: u64,
    pub reach: Option<Arc<Reach>>,
}

/// The reach `think` and `tasks` keep between ticks, for each world.
pub static REACHES: antwika_abi::kernel::Memo<KeptReach> = antwika_abi::kernel::Memo::new();

/// The work kept from tick to tick, for each world, while what it is worked
/// out of is the same (D-371).
#[derive(Default)]
pub struct KeptWork {
    pub key: u64,
    pub work: Option<Arc<Work>>,
}

/// The work `think` and `tasks` keep between ticks, for each world.
pub static WORKS: antwika_abi::kernel::Memo<KeptWork> = antwika_abi::kernel::Memo::new();

/// The decor lying loose on each level: its beauty, the thing, and where.
pub type DecorOn = BTreeMap<i32, Vec<(u32, u32, (i32, i32))>>;

/// The levels reached, on each the regions beside rock a miner may dig
/// (D-126, D-150), and the regions the stairs join to the surface (D-249).
pub type Reach = (
    BTreeSet<i32>,
    BTreeMap<i32, BTreeSet<u32>>,
    BTreeSet<(i32, u32)>,
);

/// Chests and cabinets lying loose: each, where, whose, whether it has
/// room; and each room with who lives in it (D-167, D-168).
pub type Rooms = (
    Vec<(u32, Spot, Option<u32>, bool)>,
    Vec<(Room, Option<u32>)>,
);

/// The recipes as every dwarf weighs them alike (D-137), worked out once
/// a frame (D-240).
#[derive(Default)]
pub struct Work {
    pub in_store: BTreeMap<(u32, u32), u32>,
    /// What the stores hold of each kind, all told.
    pub stored: BTreeMap<u32, u32>,
    /// As many of each kind as a recipe worth working takes, and what
    /// those recipes make (D-137).
    pub need: BTreeMap<u32, u32>,
    pub made_now: BTreeSet<u32>,
    /// Of the recipes taking apart a thing of a kind no dwarf's work wants
    /// nor makes, the colony keeps past its most of (D-163), those giving a
    /// kind the colony's work wants; and, by each kind given, those giving
    /// it: so that each dwarf need look only at those giving what it or
    /// the colony wants (D-372).
    pub apart_wanted: BTreeSet<usize>,
    pub apart_giving: BTreeMap<u32, Vec<usize>>,
    /// What the colony can come by that there is or could be made from
    /// what there is (D-172, D-180), in order.
    pub handy: Vec<u32>,
    pub lying_about: BTreeMap<u32, u32>,
    pub have_there: BTreeMap<u32, u32>,
    pub made_in: BTreeMap<u32, u32>,
    /// Whether each recipe is kept for what wants it (D-137).
    pub kept: Vec<bool>,
    pub pick_recipes: Vec<(usize, u32)>,
    pub tool_recipes: Vec<(usize, Tool)>,
    pub worth_all: (BTreeSet<usize>, BTreeSet<u32>),
    pub alone: BTreeSet<usize>,
    /// What the things asked for aloud take, at workshops built: made
    /// into nothing else meanwhile (D-189, D-378).
    /// What the things asked for aloud take, at workshops built: of each
    /// kind, the most one of them takes at each workshop, by the
    /// workshop's number (D-189, D-378).
    pub aloud_at: BTreeMap<(u32, u32), u32>,
    pub held_for_work: BTreeMap<u32, u32>,
    pub calls: BTreeMap<u32, (u32, u32)>,
    pub logs_had: u32,
}

/// What `think` and `tasks` share, a frame at a time, by the settings
/// the shared pieces read.
pub static COMMON: antwika_abi::kernel::Shared<Mutex<Vec<KeptCommon>>> =
    antwika_abi::kernel::Shared::new();

/// The pieces shared, by the settings they were worked out with.
pub type KeptCommon = (Vec<i64>, Arc<Common>);

/// The pieces shared in `frame` by the systems whose settings come to
/// `key` (D-240): a system with other settings works out its own.
pub fn shared_by(frame: u64, key: Vec<i64>) -> Arc<Common> {
    let kept = COMMON.get(frame, || Mutex::new(Vec::new()));
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, found)) = kept.iter().find(|(of, _)| *of == key) {
        return Arc::clone(found);
    }
    let made = Arc::new(Common::default());
    kept.push((key, Arc::clone(&made)));
    made
}

/// The ground `think` and `tasks` keep between ticks, for each world.
pub static GROUNDS: antwika_abi::kernel::Memo<Grounds> = antwika_abi::kernel::Memo::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_are_shared_in_a_frame_by_systems_with_the_same_settings() {
        // Frames far from any a world runs.
        let (frame, other_frame) = (u64::MAX - 11, u64::MAX - 12);
        let think = shared_by(frame, vec![40, 30, 4, 60]);
        let tasks = shared_by(frame, vec![40, 30, 4, 60]);
        assert!(
            Arc::ptr_eq(&think, &tasks),
            "the same frame and settings share"
        );
        let wider = shared_by(frame, vec![50, 30, 4, 60]);
        assert!(
            !Arc::ptr_eq(&think, &wider),
            "other settings work out their own"
        );
        let later = shared_by(other_frame, vec![40, 30, 4, 60]);
        assert!(
            !Arc::ptr_eq(&think, &later),
            "another frame works out its own"
        );
        think.offered.get_or_init(BTreeMap::new);
        assert!(tasks.offered.get().is_some(), "worked out once, by either");
        assert!(wider.offered.get().is_none());
    }
}
