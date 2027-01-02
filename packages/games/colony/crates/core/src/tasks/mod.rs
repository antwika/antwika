//! The minds of the dwarves and the trader: what each does next (D-75,
//! D-81). It decides; `dig` digs and `feel` feels, a tick later (D-100).

use super::*;

pub mod aside;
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
use std::sync::{Arc, Mutex, PoisonError};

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
                basin: crate::Basin,
                pump: crate::Pump,
                pipe: crate::Pipe,
                valve: crate::Valve,
                soil: crate::Soil,
                torch: crate::Torch,
                fitted: crate::Fitted,
                fits: crate::Fits,
                footfall: crate::Footfall,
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
                sex: crate::Sex,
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
                begun: crate::Begun,
                buried: crate::Buried,
                loss: crate::Loss,
                beast: crate::Beast,
                cavern: crate::Cavern,
                dead: crate::Dead,
                toil: crate::Toil,
                tree: crate::Tree,
                timber: crate::Timber,
                offer: crate::Offer,
                species: crate::Species,
                fighter: crate::Fighter,
                witness: crate::Witness,
                stride: crate::Stride,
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
                sort: crate::Sort,
                stows: crate::Stows,
                sown: crate::Sown,
                plants: crate::Plants,
                grime: crate::Grime,
                shaken: crate::Shaken,
                reckoning: crate::Reckoning,
                plot: crate::Plot,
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
        shove: crate::Shove,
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
    /// The rows of the memories, by who remembers (D-455).
    pub minds: common_components::grouped::Grouped,
    pub bonds: crate::feel::Bonds,
    /// The offers and wants each dwarf heard lately, and every kind any
    /// dwarf was heard to want (D-139), with the most bid for it (D-376).
    pub deals: BTreeMap<u32, Vec<Heard>>,
    pub wanted_aloud: BTreeMap<u32, u32>,
}

/// A piece of a [`View`], each worked out side by side (D-136).
pub enum Piece {
    Beds(Vec<(u32, (i32, i32))>, usize),
    Called(BTreeSet<(u32, u32)>),
    Minds(common_components::grouped::Grouped),
    Bonds(crate::feel::Bonds),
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
    pub view: antwika_domain::cores::Once<View>,
    pub policies: antwika_domain::cores::Once<Vec<Policy>>,
    /// Chests lying loose, and the rooms with who lives in each.
    pub rooms: antwika_domain::cores::Once<Rooms>,
    pub offered: antwika_domain::cores::Once<BTreeMap<u32, Vec<(u32, Spot)>>>,
    /// The ground of every level, and the levels with rock left.
    pub ground: antwika_domain::cores::Once<(Levels, BTreeSet<i32>)>,
    /// What any recipe takes, and the first workshop built taking each.
    pub taken: antwika_domain::cores::Once<(BTreeSet<u32>, BTreeMap<u32, u32>)>,
    pub loads: antwika_domain::cores::Once<Vec<(u32, Spot, u32)>>,
    pub work: antwika_domain::cores::Once<Arc<Work>>,
    /// The decor lying loose on each level, each with its beauty, and
    /// where (D-137).
    pub decor: antwika_domain::cores::Once<DecorOn>,
    /// The levels reached, and on each the regions beside rock a miner
    /// may dig.
    pub reach: antwika_domain::cores::Once<Arc<Reach>>,
}

/// The reach kept from tick to tick, for each world, while what it is
/// worked out of is the same (D-371).
#[derive(Default)]
pub struct KeptReach {
    pub key: u64,
    /// The ground of every level the reach was worked out of (D-455).
    pub made_of: Levels,
    pub reach: Option<Arc<Reach>>,
    /// Each level reached as last worked out, to keep while its ground
    /// and its marks are the same (D-455).
    pub fronts: BTreeMap<i32, Front>,
}

/// A level's part of the reach, with what it was worked out of: its
/// ground and regions, and whether the colony plans, with the rock it
/// has marked there, hashed (D-455).
#[derive(Clone)]
pub struct Front {
    pub ground: Arc<Ground>,
    pub regions: Arc<Regions>,
    pub marks: (bool, u64),
    /// The regions beside rock a miner may dig.
    pub beside: Arc<BTreeSet<u32>>,
    /// That rock, by tile.
    pub rocks: Arc<Frontier>,
}

impl Front {
    /// Whether it was worked out of this `ground`, these `regions` and
    /// these `marks`: the very ones, not ones alike.
    #[must_use]
    pub fn of(&self, ground: &Arc<Ground>, regions: &Arc<Regions>, marks: (bool, u64)) -> bool {
        Arc::ptr_eq(&self.ground, ground)
            && Arc::ptr_eq(&self.regions, regions)
            && self.marks == marks
    }
}

/// Whether `levels` are the very levels of `kept`, each the same ground
/// and regions (D-455): a level worked out again is another.
#[must_use]
pub fn same_levels(kept: &Levels, levels: &Levels) -> bool {
    let same = |kept: &Arc<Ground>, level: &Arc<Ground>| Arc::ptr_eq(kept, level);
    let same_regions = |kept: &Arc<Regions>, level: &Arc<Regions>| Arc::ptr_eq(kept, level);
    kept.0.len() == levels.0.len()
        && kept.1.len() == levels.1.len()
        && kept
            .0
            .iter()
            .zip(&levels.0)
            .all(|((a, kept), (b, level))| a == b && same(kept, level))
        && kept
            .1
            .iter()
            .zip(&levels.1)
            .all(|((a, kept), (b, level))| a == b && same_regions(kept, level))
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
    BTreeMap<i32, Arc<BTreeSet<u32>>>,
    BTreeSet<(i32, u32)>,
    Frontiers,
);

/// The rock a miner may dig that floor lies beside, on each level
/// reached, by tile (D-455): whether it is ore, and the regions of the
/// floor beside it, none where a side is no floor.
pub type Frontiers = BTreeMap<i32, Arc<Frontier>>;

/// A level's rock beside floor, by tile: whether it is ore, and the
/// regions of the floor on each side.
pub type Frontier = BTreeMap<(i32, i32), (bool, [Option<u32>; 4])>;

/// The regions with rock free to dig beside them, on each level reached:
/// with any, and with ore (D-455).
pub type FreeRock = BTreeMap<i32, (BTreeSet<u32>, BTreeSet<u32>)>;

/// The regions of each level beside rock of its `frontiers` that nobody
/// is `claimed` to be headed for (D-455): worked out once a tick, so that
/// a miner with every rock near it taken does not search its whole level
/// to find none.
pub fn free_rock(frontiers: &Frontiers, claimed: impl Fn(Spot) -> bool) -> FreeRock {
    frontiers
        .iter()
        .map(|(&z, rocks)| {
            let mut free = (BTreeSet::new(), BTreeSet::new());
            let unclaimed = rocks.iter().filter(|&(&(x, y), _)| !claimed((x, y, z)));
            for (_, &(ore, regions)) in unclaimed {
                free.0.extend(regions.iter().flatten());
                free.1.extend(regions.iter().flatten().filter(|_| ore));
            }
            (z, free)
        })
        .collect()
}

/// The free rock each of `miners` with none to dig may head for (D-490):
/// each its slot, where it stands and the region of its floor, if any. Of
/// more miners than rock, each rock goes to the miner nearest it, and
/// the rest are given none; of more rock than miners, each miner has the
/// nearest to it, ore first, on its own level first. On another level
/// only rock beside floor the stairs join, `joined`, and only one whose
/// own floor they do. Before, all chose the nearest at once, one had it,
/// and all the others turned to the next, by turns.
pub fn share_rock(
    frontiers: &Frontiers,
    claimed: impl Fn(Spot) -> bool,
    miners: &[(u32, Spot, Option<u32>)],
    joined: &BTreeSet<(i32, u32)>,
) -> BTreeMap<Spot, u32> {
    let mut shares: BTreeMap<Spot, u32> = BTreeMap::new();
    if miners.is_empty() {
        return shares;
    }
    let free: Vec<(Spot, bool, [Option<u32>; 4])> = frontiers
        .iter()
        .flat_map(|(&z, rocks)| rocks.iter().map(move |(&(x, y), rock)| ((x, y, z), rock)))
        .filter(|&(spot, _)| !claimed(spot))
        .map(|(spot, &(ore, regions))| (spot, ore, regions))
        .collect();
    // How far one is from another, none if it cannot walk there.
    let apart = |&(slot, (x, y, z), region): &(u32, Spot, Option<u32>),
                 &(rock, ore, regions): &(Spot, bool, [Option<u32>; 4])| {
        let region = region?;
        let walks = if rock.2 == z {
            regions.contains(&Some(region))
        } else {
            joined.contains(&(z, region))
                && regions
                    .iter()
                    .flatten()
                    .any(|&beside| joined.contains(&(rock.2, beside)))
        };
        let tiles = rock.0.abs_diff(x).max(rock.1.abs_diff(y));
        walks.then_some((z.abs_diff(rock.2), !ore, tiles, slot, rock))
    };
    if free.len() < miners.len() {
        let mut given: BTreeSet<u32> = BTreeSet::new();
        for rock in &free {
            let near = miners
                .iter()
                .filter(|miner| !given.contains(&miner.0))
                .filter_map(|miner| apart(miner, rock))
                .min();
            given.extend(near.map(|(.., slot, _)| slot));
            shares.extend(near.map(|(.., slot, spot)| (spot, slot)));
        }
    } else {
        for miner in miners {
            let near = free
                .iter()
                .filter(|rock| !shares.contains_key(&rock.0))
                .filter_map(|rock| apart(miner, rock))
                .min();
            shares.extend(near.map(|(.., slot, spot)| (spot, slot)));
        }
    }
    shares
}

/// Whether a search of `region` on level `z` could find rock free to dig,
/// ore if `ore` (D-455): rock nobody is headed for, or the rock `own`, the
/// searcher's own to head for. A level with no frontier kept, or no
/// region, is not known: it is searched.
pub fn rock_to_find(
    (frontiers, free): (&Frontiers, &FreeRock),
    (z, region): (i32, Option<u32>),
    ore: bool,
    own: Option<Spot>,
) -> bool {
    let (Some(rocks), Some(region)) = (frontiers.get(&z), region) else {
        return true;
    };
    let shared = free
        .get(&z)
        .is_some_and(|(any, with_ore)| if ore { with_ore } else { any }.contains(&region));
    shared
        || own
            .filter(|&(_, _, level)| level == z)
            .and_then(|(x, y, _)| rocks.get(&(x, y)))
            .is_some_and(|&(is_ore, regions)| (is_ore || !ore) && regions.contains(&Some(region)))
}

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
    /// Of the recipes waiting that are made for whoever asks: the role, the
    /// kind made, and how many more times it could be (D-488).
    pub asked_makes: Vec<(u32, u32, u32)>,
    pub logs_had: u32,
    /// How many trees at once are worth felling, for the logs short.
    pub fell_at_once: usize,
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
    fn free_rock_goes_each_to_one_miner_the_nearest_it() {
        // D-490: rock on the first level beside region 1, one of it ore, one
        // beside region 2, shut off; and one below, beside region 7, which
        // the stairs join to region 1.
        let beside = |region| [Some(region), None, None, None];
        let rocks = |all: &[((i32, i32), bool, u32)]| -> Arc<Frontier> {
            let rows = all.iter().map(|&(at, ore, of)| (at, (ore, beside(of))));
            Arc::new(rows.collect())
        };
        let first = rocks(&[((9, 0), false, 1), ((20, 0), true, 1), ((5, 5), false, 2)]);
        let frontiers = Frontiers::from([(0, first), (1, rocks(&[((9, 1), false, 7)]))]);
        let joined = BTreeSet::from([(0, 1), (1, 7)]);
        let share = |taken: &[Spot], miners: &[(u32, Spot, Option<u32>)]| {
            share_rock(&frontiers, |spot| taken.contains(&spot), miners, &joined)
        };
        assert_eq!(share(&[], &[]), BTreeMap::new());
        // More rock than miners: the ore first, then the nearest, then below.
        let near = [(3, (8, 0, 0), Some(1)), (4, (0, 0, 0), Some(1))];
        assert_eq!(
            share(&[], &near),
            BTreeMap::from([((20, 0, 0), 3), ((9, 0, 0), 4)])
        );
        assert_eq!(
            share(&[(20, 0, 0), (9, 0, 0), (5, 5, 0)], &near[..1]),
            BTreeMap::from([((9, 1, 1), 3)])
        );
        // One rock and three miners: the nearest has it, and the rest none;
        // nor one who stands on no floor, or shut off from it.
        let taken = [(20, 0, 0), (5, 5, 0), (9, 1, 1)];
        let many = [
            (3, (0, 0, 0), Some(1)),
            (4, (7, 0, 0), Some(1)),
            (5, (9, 1, 0), None),
            (6, (9, 1, 0), Some(2)),
        ];
        assert_eq!(share(&taken, &many), BTreeMap::from([((9, 0, 0), 4)]));
    }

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
