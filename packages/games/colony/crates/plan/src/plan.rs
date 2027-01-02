//! The colony's plan (D-125): what its architect draws at the drafting
//! table, as marks in the world: rock to dig, a corridor to the nearest
//! ore; a bed's place in the bedroom; a site for a workshop the colony
//! lacks, against a wall by the drafting table; and a room dug where
//! there is no place for either. Each spell of drafting adds one step;
//! when there is no ore left on the levels the colony reaches, the plan
//! says to open a way to the nearest that has some, and with none, it
//! digs rooms out from the hall, so that mining goes on. The architect
//! drafts only while a step would change the plan. Marks done with, rock
//! dug, a bed built, a workshop built, it rubs out. Of the workshops the
//! colony lacks, it sites the one whose work its dwarves ask for most
//! (D-144); while it has fewer rooms than grown dwarves, only one they
//! ask for aloud, a bedroom for each coming before the rest (D-192), dug
//! where the miners work below, by those at work now (D-229), before one
//! is walled on open ground (D-222), or on a level below once the first
//! has no place for one (D-199). The blocks a room's marks take are kept
//! from the workshops (D-223). Supplies and workshops' sites go where they
//! spare the dwarves the most walk, by the colony's maps (D-246).

pub use colony_core::plan::{INTO, room_middle, square};
use colony_core::*;
use common_components::tileset::TileSet;
use std::collections::VecDeque;

/// The architect weighing its options (D-332).
mod architect;
pub use architect::{Economy, farm, furnish, graves, props, tidy, waterworks, whim};

/// The plan kernel. Settings, all from the composition (D-390): the
/// cave's `width` and `height`; `comfort` and `distance`, how far a bed is
/// worth the climb (D-233); `trips`, what it weighs a workshop's place by
/// (D-246); and the architect's economy (D-332).
pub struct Planner;

antwika_abi::reads! {
    /// The components `plan` reads.
    pub struct PlanReads {
        dwarf: colony_core::Mind,
        role: colony_core::Role,
        attached: colony_core::Attached,
        health: colony_core::Health,
        vital: colony_core::Vital,
        workshop: colony_core::Workshop,
        tile: colony_core::Tile,
        chunk: colony_core::Chunk,
        lode: colony_core::Lode,
        air: colony_core::Air,
        stair: colony_core::Stair,
        solid: colony_core::Solid,
        known: colony_core::Known,
        bed: colony_core::Bed,
        kind: colony_core::Kind,
        stack: colony_core::Stack,
        edible: colony_core::Edible,
        digs: colony_core::Digs,
        mark: colony_core::Mark,
        blueprint: colony_core::Blueprint,
        tree: colony_core::Tree,
        market: colony_core::Market,
        recipe: colony_core::Recipe,
        stratum: colony_core::Stratum,
        sort: colony_core::Sort,
        stows: colony_core::Stows,
        barter: colony_core::Barter,
        pool: colony_core::Pool,
        water: colony_core::Water,
        species: colony_core::Species,
        door: colony_core::Door,
        room: colony_core::Room,
        youth: colony_core::Youth,
        wall: colony_core::Wall,
        coffer: colony_core::Coffer,
        walker: colony_core::Walker,
        destination: colony_core::Destination,
        footfall: colony_core::Footfall,
        owner: colony_core::Owner,
        account: colony_core::Account,
        polity: colony_core::Polity,
        lease: colony_core::Lease,
        nature: colony_core::Nature,
        temper: colony_core::Temper,
        worth: colony_core::Worth,
        colony: colony_core::Colony,
        grow: colony_core::Grow,
        sprouts: colony_core::Sprouts,
        torch: colony_core::Torch,
        fitted: colony_core::Fitted,
        fits: colony_core::Fits,
        basin: colony_core::Basin,
        drain: colony_core::Drain,
        pipe: colony_core::Pipe,
        valve: colony_core::Valve,
        pump: colony_core::Pump,
        lift: colony_core::Lift,
        soil: colony_core::Soil,
        strain: colony_core::Strain,
        buried: colony_core::Buried,
        district: colony_core::District,
        decor: colony_core::Decor,
        hospital: colony_core::Hospital,
        wound: colony_core::Wound,
        loss: colony_core::Loss,
        grave: colony_core::Grave,
    }
}

antwika_abi::writes! {
    /// The components `plan` writes, and those it spawns with.
    pub struct PlanWrites {
        plan: colony_core::Plan,
        draft: colony_core::Draft,
        venture: colony_core::Venture,
    }
    spawns {
        mark: colony_core::Mark,
        owner: colony_core::Owner,
        tile: colony_core::Tile,
        position: colony_core::Position,
    }
}

/// What the plan's next step is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// New marks: each its kind, what, and tile; none, nothing to do.
    Marks(Vec<(u32, u32, Spot)>),
    /// No ore left on the levels reached: open a way to this one.
    Open(i32),
}

impl Step {
    /// The marks it makes, if it makes any.
    fn marks(self) -> Option<Vec<(u32, u32, Spot)>> {
        match self {
            Self::Marks(marks) => Some(marks),
            Self::Open(_) => None,
        }
    }
}

/// How many steps from what there is to a workshop's part the plan looks: a log,
/// a plank, pegs, a table, and some to spare (D-583).
const DEEP: usize = 8;

/// A step that changes nothing.
const REST: Step = Step::Marks(Vec::new());

/// The workshop to build next (D-144), of those with a blueprint the
/// colony has neither built nor sited, `missing`, each with the blocks it
/// takes: the one whose work the colony wants most, by what its dwarves
/// ask for aloud, `wants`, each a kind and what it bids: in full for
/// what it makes, half for what goes into what is asked for; once the
/// mason's store has its `blocks`. Wanting none, the first the store has
/// the blocks for.
pub fn wanted_most(
    missing: &[(u32, u32)],
    blocks: u32,
    recipes: &[Recipe],
    wants: &[(u32, u32)],
) -> Option<u32> {
    match most_wanted(missing, recipes, wants) {
        Some((wanted, number, takes)) if wanted > 0 => (blocks >= takes).then_some(number),
        _ => missing
            .iter()
            .find(|&&(_, takes)| blocks >= takes)
            .map(|&(number, _)| number),
    }
}

/// Of the workshops `missing`, the one whose work `wants` asks for most,
/// with how much and the blocks it takes.
fn most_wanted(
    missing: &[(u32, u32)],
    recipes: &[Recipe],
    wants: &[(u32, u32)],
) -> Option<(u64, u32, u32)> {
    let asked = asked(recipes, wants);
    missing
        .iter()
        .map(|&(number, takes)| (demand(number, recipes, &asked), number, takes))
        .max_by_key(|&(wanted, number, _)| (wanted, std::cmp::Reverse(number)))
}

/// What the dwarves ask for, each a kind, what it bids, and what goes
/// into it, by any recipe: worked out once for all the workshops weighed
/// (D-479).
type Asked = Vec<(u32, u64, BTreeSet<u32>)>;

fn asked(recipes: &[Recipe], wants: &[(u32, u32)]) -> Asked {
    let into = |kind: u32| {
        let making = recipes.iter().filter(|recipe| recipe.makes == kind);
        making.flat_map(makings).map(|(making, _)| making).collect()
    };
    wants
        .iter()
        .map(|&(kind, bid)| (kind, u64::from(bid.max(1)), into(kind)))
        .collect()
}

/// How much the colony wants the work of the workshop `number` (D-144),
/// by what its dwarves ask for, `asked`:
/// twice the bid for what it makes, the bid for what goes into what is
/// asked for.
fn demand(number: u32, recipes: &[Recipe], asked: &Asked) -> u64 {
    // What is made there, once, not looked for again for each want and
    // each of its makings (D-479).
    let made: Vec<u32> = recipes
        .iter()
        .filter(|recipe| recipe.at == number)
        .map(|recipe| recipe.makes)
        .collect();
    asked
        .iter()
        .map(|(kind, bid, into)| {
            if made.contains(kind) {
                bid.saturating_mul(2)
            } else {
                let feeds = made.iter().any(|making| into.contains(making));
                u64::from(feeds).saturating_mul(*bid)
            }
        })
        .fold(0_u64, u64::saturating_add)
}

/// The workshop to build next while the colony is short of rooms
/// (D-192): only one whose work its dwarves ask for aloud, `aloud`, once
/// the store has its blocks; none that nobody asks for.
pub fn wanted_aloud(
    missing: &[(u32, u32)],
    blocks: u32,
    recipes: &[Recipe],
    aloud: &[(u32, u32)],
) -> Option<u32> {
    most_wanted(missing, recipes, aloud)
        .filter(|&(wanted, _, takes)| wanted > 0 && blocks >= takes)
        .map(|(_, number, _)| number)
}

/// The blocks a room's marks not yet built take, its doors, beds and
/// walls, each `count` of a kind of mark and what its blueprint takes,
/// `blocks` (D-223): kept for them from a workshop, which would
/// otherwise take the blocks a room marked waits for.
pub fn promised(marks: &[(usize, u32)]) -> u32 {
    marks
        .iter()
        .map(|&(count, blocks)| {
            u32::try_from(count)
                .unwrap_or(u32::MAX)
                .saturating_mul(blocks)
        })
        .fold(0, u32::saturating_add)
}

/// The marks of a bedroom below the first level the miners have left
/// behind, to withdraw (D-233), of the marks not yet done with, `marks`,
/// each its slot, what it is and where; where the miners at work below
/// are, `miners`; the marks a dwarf is on its errand for, `held`; and how
/// many levels' climb a bed is worth to a dwarf at most, `reach` (D-230):
/// a bedroom dug below (D-222, D-229), nothing of it built yet, its door,
/// its bed's place and the rock of it still to dig, once every miner at
/// work is farther from it than a bed is worth the climb: none would
/// sleep there rather than on the floor. A room walled on open ground,
/// or one with its bed built, stays.
///
/// None while no miner is at work below, nor any a dwarf is on its errand
/// for. A supply is withdrawn by [`supplies_left`] (D-245).
pub fn left_behind(
    marks: &[(u32, Mark, Spot)],
    miners: &[Spot],
    held: &BTreeSet<u32>,
    reach: u32,
) -> BTreeSet<u32> {
    let below: Vec<i32> = miners
        .iter()
        .map(|&(_, _, z)| z)
        .filter(|&z| z != 0)
        .collect();
    let mut left = BTreeSet::new();
    if below.is_empty() {
        return left;
    }
    for &(_, mark, at) in marks.iter().filter(|(slot, ..)| !held.contains(slot)) {
        let z = at.2;
        let near = || below.iter().any(|&miner| miner.abs_diff(z) <= reach);
        if z == 0 || mark.kind != DOOR_MARK || near() {
            continue;
        }
        let into = INTO
            .get(usize::try_from(mark.what).unwrap_or(0))
            .copied()
            .unwrap_or_default();
        let middle = room_middle(at, into);
        let inside: BTreeSet<Spot> = square(middle, 1).chain(std::iter::once(at)).collect();
        let room: Vec<&(u32, Mark, Spot)> = marks
            .iter()
            .filter(|&&(_, other, (x, y, oz))| {
                oz == z
                    && x.abs_diff(middle.0) <= 2
                    && y.abs_diff(middle.1) <= 2
                    && (other.kind != DIG_MARK || inside.contains(&(x, y, oz)))
            })
            .collect();
        let dug = !room.iter().any(|(_, other, _)| other.kind == WALL_MARK);
        let unbuilt = room
            .iter()
            .any(|&&(_, other, spot)| other.kind == BED_MARK && spot == middle);
        let free = !room.iter().any(|(other, ..)| held.contains(other));
        if dug && unbuilt && free {
            left.extend(room.iter().map(|&&(other, ..)| other));
        }
    }
    left
}

/// Thirst or hunger remembered on a tile (D-245): how many, in
/// thousandths, and the walk each cost, on average.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    pub at: Spot,
    pub count: u32,
    pub walk: u32,
}

/// The thirst and the hunger remembered below the first level.
pub fn needs_below(footfall: &[(Spot, Footfall)]) -> Vec<Need> {
    footfall
        .iter()
        .filter(|((_, _, z), _)| *z != 0)
        .flat_map(|&(at, tile)| {
            [
                (tile.thirst, tile.thirst_walk),
                (tile.hunger, tile.hunger_walk),
            ]
            .map(|(count, walk)| {
                let each = u64::from(walk)
                    .saturating_mul(u64::from(maps::NEED))
                    .checked_div(u64::from(count));
                let walk = u32::try_from(each.unwrap_or(0)).unwrap_or(u32::MAX);
                Need { at, count, walk }
            })
        })
        .filter(|need| need.count > 0)
        .collect()
}

/// Whether at least one whole need is remembered on level `z`.
fn remembered(needs: &[Need], z: i32) -> bool {
    needs
        .iter()
        .filter(|need| need.at.2 == z)
        .fold(0_u32, |sum, need| sum.saturating_add(need.count))
        >= maps::NEED
}

/// The supplies below the first level to withdraw (D-235, D-245), of the
/// marks not yet done with, `marks`: each on a level where less than one
/// whole need is remembered, of `needs`, and none of the `miners` is at
/// work. None a dwarf is on its errand for, `held`, nor any while nothing
/// is remembered below.
pub fn supplies_left(
    marks: &[(u32, Mark, Spot)],
    needs: &[Need],
    miners: &[Spot],
    held: &BTreeSet<u32>,
) -> BTreeSet<u32> {
    // The tiles round one a dwarf is on its way to stay with it (D-505).
    let kept: BTreeSet<i32> = marks
        .iter()
        .filter(|&(slot, mark, _)| mark.kind == SUPPLY_MARK && held.contains(slot))
        .map(|&(_, _, (_, _, z))| z)
        .collect();
    marks
        .iter()
        .filter(|&&(_, mark, (_, _, z))| {
            mark.kind == SUPPLY_MARK
                && z != 0
                && !needs.is_empty()
                && !kept.contains(&z)
                && !miners.iter().any(|miner| miner.2 == z)
                && !remembered(needs, z)
        })
        .map(|&(slot, ..)| slot)
        .collect()
}

/// What dwarves with no work at hand ask for (D-178): each dwarf, by the
/// roles it holds, `held`, whose every recipe is worked at a workshop
/// still `missing`, asks for the first thing its trade makes there, at a
/// coin, the least it could bid; so that a workshop for a trade the
/// colony has hands for, and nothing to work at, is built.
pub fn idle_wants(held: &[u32], missing: &[(u32, u32)], recipes: &[Recipe]) -> Vec<(u32, u32)> {
    let lacking = |number: u32| missing.iter().any(|&(at, _)| at == number);
    held.iter()
        .filter_map(|&held| {
            let mut theirs = recipes
                .iter()
                .filter(|recipe| colony_core::trades::holds(held, recipe.role))
                .peekable();
            let first = theirs.peek().map(|recipe| recipe.makes)?;
            theirs
                .all(|recipe| lacking(recipe.at))
                .then_some((first, 1))
        })
        .collect()
}

/// The colony as its architect surveys it.
pub struct Survey {
    pub width: i32,
    pub height: i32,
    pub rock: TileSet,
    pub ore: BTreeSet<Spot>,
    pub air: BTreeSet<Spot>,
    /// What the colony knows of its levels (D-293): the plan builds only
    /// on floor it knows, digs for ore it knows, and goes to see what it
    /// does not. All, where it is not told.
    pub known: Option<BTreeSet<Spot>>,
    pub solid: BTreeSet<Spot>,
    pub stairs: BTreeSet<Spot>,
    /// Where the trader's stall stands, a counter the trader and its
    /// customers stand at, kept free (D-138).
    pub stalls: BTreeSet<Spot>,
    /// The levels with water to drink on them (D-151).
    pub watered: BTreeSet<i32>,
    /// Where the wells the colony built are (D-466): another is not built
    /// near one.
    pub wells: Vec<Spot>,
    /// Every tile marked, of any kind.
    pub marked: BTreeSet<Spot>,
    /// The tiles of every workshop, built or a site: three by three about
    /// its middle, left free of all else (D-292); every one, of each
    /// number (D-405).
    pub bays: BTreeSet<Spot>,
    /// What stands where, one thing a tile (D-405): no mark is drawn
    /// where something stands or is marked to.
    pub space: colony_core::space::Space,
    /// The workshops busy (D-407), by their middles: of a number all of
    /// whose workshops are, another is wanted, and none of it is taken
    /// apart for standing idle while another is used.
    pub busy: BTreeSet<Spot>,
    /// The rock marked to dig.
    pub to_dig: usize,
    /// Where it lies (D-222).
    pub digging: BTreeSet<Spot>,
    /// Where each miner at work below the first level stands now, at
    /// its rock (D-229).
    pub miners: Vec<Spot>,
    /// Where each living dwarf stands (D-385).
    pub stood: Vec<Spot>,
    /// The beds, those the colony was built with first.
    pub beds: Vec<Spot>,
    /// Whether the colony has fewer beds, and beds marked, than dwarves.
    pub short_of_beds: bool,
    /// Whether the colony lives below a surface under the open sky
    /// (D-463): its drafting table down, the beds above no longer counted.
    pub living_below: bool,
    /// Where the plan is drawn from: the drafting table, or, while that
    /// still stands above where the colony is to live, the foot of the
    /// stair down to there (D-467, see [`seat`]).
    pub table: Spot,
    /// The drafting table itself.
    pub drafted: Spot,
    /// Whether the colony, under the open sky, has yet to dig its way
    /// down to where it is to live (D-467): till then the way down is
    /// all the architect draws.
    pub settling: bool,
    /// How deep the colony should have dug by now (D-492).
    pub due_depth: i32,
    /// By the level each stratum starts at, how many of the ores its rock
    /// holds the colony has next to none of (D-492).
    pub lacked: BTreeMap<i32, usize>,
    /// The workshop to build next, if the mason's store has the blocks.
    pub to_build: Option<u32>,
    /// Every workshop built, by number and place, and the numbers sited
    /// not yet built; the blocks each number's blueprint takes (D-296).
    pub shops: Vec<(u32, Spot)>,
    pub sited: BTreeSet<u32>,
    pub site_blocks: BTreeMap<u32, u32>,
    /// The stone blocks the mason's store has to spare for a workshop.
    pub spare: u32,
    /// The stone blocks in the mason's store.
    pub blocks: u32,
    /// The level the plan already says to open a way to, if any.
    pub opening: Option<i32>,
    /// Whether it has a stockpile (D-128).
    pub piled: bool,
    /// The sort of thing that wants a stockpile, one more than its number,
    /// as things of it lie about with nowhere to go (D-493).
    pub pile_wanted: Option<u32>,
    /// The levels its stockpiles are on (D-421).
    pub pile_levels: BTreeSet<i32>,
    /// The floor laid, slabs of stone (D-333, D-421).
    pub paved: BTreeSet<Spot>,
    /// Where rock standing as a room's wall is smoothed (D-465).
    pub smoothed: BTreeSet<Spot>,
    /// The torches set, and those marked (D-427).
    pub torches: BTreeSet<Spot>,
    /// The hospital beds built and marked, and the badly wounded (D-428).
    pub wards: Vec<Spot>,
    pub hurt: u32,
    /// The colony's coffers, built and marked, and where the dwarves
    /// whose pay is in arrears stand (D-459).
    pub coffers: BTreeSet<Spot>,
    pub unpaid: Vec<Spot>,
    pub coffer_blocks: u32,
    /// Where anything lies loose (D-426): no tile of a stockpile is
    /// marked there, lest moss grown on it fill the stockpile at once.
    pub strewn: BTreeSet<Spot>,
    /// Whether its wells hold less than half what they could or are too
    /// few, with none marked yet, nor what leads water to one (D-153,
    /// D-503).
    pub parched: bool,
    /// What it has to grow crops on, below the surface (D-511).
    pub farm: farm::Farm,
    /// What is kept clear of goods, work and crops (D-653).
    pub tidy: tidy::Tidy,
    /// The roofs that want holding up (D-518).
    pub props: props::Props,
    /// Where the dead lie that have no grave marked for them (D-524).
    pub dead: Vec<Spot>,
    /// The graves of its graveyard, raised and marked, and the ground about them
    /// kept for more (D-695).
    pub yard: BTreeSet<Spot>,
    pub hallowed: BTreeSet<Spot>,
    /// What it has to lead water with (D-503).
    pub water: waterworks::Waterworks,
    /// The stone blocks a well takes, as its blueprint says; with none,
    /// more than there are (D-157).
    pub well_blocks: u32,
    /// The stone blocks a wall and a door take, as their blueprints say;
    /// with none, more than there are (D-191).
    pub wall_blocks: u32,
    pub door_blocks: u32,
    /// The doors built (D-168).
    pub doors: BTreeSet<Spot>,
    /// The walls built and marked (D-172): a room laid out beside one
    /// may stand its own wall there, sharing it (D-353).
    pub walls: BTreeSet<Spot>,
    /// The rooms there are, each the box of its floor and its level:
    /// `x0`, `y0`, `x1`, `y1`, `z` (D-355).
    pub rooms: Vec<(i32, i32, i32, i32, i32)>,
    /// The doors built and marked: the tiles beside them are kept free,
    /// that each opens onto floor (D-197).
    pub doorways: BTreeSet<Spot>,
    /// The rock round the rooms there are and those marked, never dug,
    /// lest a room be opened.
    pub kept: BTreeSet<Spot>,
    /// Whether the colony has fewer rooms, and rooms marked, than grown
    /// dwarves; a door built counts as its room, whole or not (D-191).
    pub short_of_rooms: bool,
    /// The supplies marked (D-235).
    pub supplies: Vec<Spot>,
    /// The colony's maps (D-245): each tile with a footfall, its steps and
    /// the walk its needs cost.
    pub footfall: Vec<(Spot, Footfall)>,
    /// Whether a stair's place is marked, not yet built (D-276).
    pub stair_marked: bool,
    /// The places the distance fields are worked out to.
    pub places: maps::Places,
    /// The mason's bench, where builders fetch the blocks a site takes.
    pub mason: Option<Spot>,
    /// What the plan weighs places by (D-245).
    pub weights: Weights,
    /// Whether the architect has drafted a step, which the plan now
    /// marks, weighing every place for it; looking only whether it would
    /// draft one, any place will do (D-245).
    pub scoring: bool,
    /// The world's lineage, by which the fields are kept between ticks.
    pub lineage: u64,
    /// The ground and its fields, worked out when first asked for.
    pub ways: std::cell::OnceCell<std::sync::Arc<maps::Ways>>,
    pub fields: std::cell::OnceCell<std::sync::Arc<maps::Fields>>,
    /// Its levels as layouts see them, worked out when first asked for
    /// (D-358).
    pub levels: std::cell::RefCell<BTreeMap<i32, std::rc::Rc<architect::Level>>>,
    /// Whether the floor round what a layout builds on stays joined, for
    /// each looked at (D-486).
    pub joins: std::cell::RefCell<BTreeMap<Vec<Spot>, bool>>,
    /// The floor it reaches on each level, worked out when first asked
    /// for (D-411).
    pub reach: std::cell::RefCell<Reached>,
    /// Whether the architect weighs its options (D-332), as the settings
    /// say (`weigh`), or walks the ladder of [`Survey::next`].
    pub weigh: bool,
    /// What it prices its options by (D-332).
    pub economy: Economy,
    /// The colony's furniture, and what more there is to furnish with
    /// (D-498).
    pub furniture: furnish::Furniture,
    /// What each part of its levels is laid out for (D-501).
    pub districts: std::sync::Arc<colony_core::district::Districts>,
    /// How loud it is about each place, and the beds that were built, not
    /// set down (D-502).
    pub din: std::sync::Arc<colony_core::calm::Din>,
    pub built_beds: BTreeSet<Spot>,
    /// Of the workshops neither built nor sited, each number, how much the
    /// colony wants its work, in coins, and the blocks it takes (D-144).
    pub wanted: Vec<(u32, u64, u32)>,
    /// The mint, or what makes what it mints of, wanted first while the
    /// coffer is empty, if the store has its blocks (D-172).
    pub mint: Option<u32>,
    /// The world's seed and the tick, which seed the layouts' draws: not
    /// the lineage, which differs from one copy of a world to the next.
    pub seed: u64,
    pub tick: u64,
    /// The living dwarves.
    pub dwarves: u32,
    /// The stone blocks a bed and a floor take, as their blueprints say.
    pub bed_blocks: u32,
    pub floor_blocks: u32,
    /// The stone blocks a torch takes (D-427).
    pub torch_blocks: u32,
    /// The rooms nobody owns, rents or walks in, each what taking it
    /// apart marks (D-335).
    pub idle_rooms: Vec<Vec<(u32, u32, Spot)>>,
}

/// What the plan weighs places by (D-245), as its settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weights {
    /// The trips to a new workshop, from where the dwarves walk, its place
    /// is weighed by, against the one fetch of its blocks from the mason's
    /// bench.
    pub trips: u32,
}

/// What a workshop `number` would add to the colony, in coins, of what it
/// has lying unused (D-361): of its recipes, the one that adds the most,
/// each making worth what it yields less what it takes, by the kinds'
/// worth, as many times as the colony's own `stock` of what it takes
/// allows. An educated guess where no dwarf asks for its work: copper ore
/// lying with no smelter is worth the bars it would be.
pub fn stock_worth(
    number: u32,
    recipes: &[Recipe],
    stock: &BTreeMap<u32, u32>,
    worth: &dyn Fn(u32) -> u32,
) -> u64 {
    recipes
        .iter()
        .filter(|recipe| recipe.at == number)
        .map(|recipe| {
            let takes = makings(recipe);
            let times = takes
                .iter()
                .map(|&(kind, count)| {
                    stock
                        .get(&kind)
                        .copied()
                        .unwrap_or(0)
                        .checked_div(count)
                        .unwrap_or(0)
                })
                .min()
                .unwrap_or(0);
            let made =
                u64::from(worth(recipe.makes)).saturating_mul(u64::from(recipe.yields.max(1)));
            let used = takes
                .iter()
                .map(|&(kind, count)| u64::from(worth(kind)).saturating_mul(u64::from(count)))
                .fold(0, u64::saturating_add);
            u64::from(times).saturating_mul(made.saturating_sub(used))
        })
        .max()
        .unwrap_or(0)
}

/// The work the architect may mark beyond what is marked (D-334, D-354):
/// the share its dwarves voted for building, `share` in thousandths, of
/// what the treasury handles over the horizon, the `gold` it holds and the
/// wages it pays out, `earned` at the last payday each payday of the
/// horizon, as the coins come back to it in what the dwarves pay it; at
/// the work a coin pays for, `coin`. None while no wage was paid.
pub fn allowance(
    gold: u64,
    earned: u64,
    (horizon, payday): (u32, u32),
    share: u32,
    coin: u32,
) -> Option<u64> {
    let paid_out = earned
        .saturating_mul(u64::from(horizon))
        .checked_div(u64::from(payday))
        .unwrap_or(0);
    (earned > 0).then(|| {
        gold.saturating_add(paid_out)
            .saturating_mul(u64::from(share))
            .checked_div(1000)
            .unwrap_or(0)
            .saturating_mul(u64::from(coin))
    })
}

/// The floor of the room a door at `door` opens into, `into` it (D-347):
/// the tiles reached from the one beside it that way through those `open`
/// says, the door aside; none if that one is not open, or more than
/// `most` are reached, as no room of the plan's is so large: the door
/// opens onto more than a room.
pub fn room_floor(
    door: Spot,
    (dx, dy): (i32, i32),
    open: &dyn Fn(Spot) -> bool,
    most: usize,
) -> Option<BTreeSet<Spot>> {
    let first = (door.0.saturating_add(dx), door.1.saturating_add(dy), door.2);
    if !open(first) {
        return None;
    }
    let mut seen = BTreeSet::from([first]);
    let mut queue = VecDeque::from([first]);
    while let Some(at) = queue.pop_front() {
        for next in around(at) {
            if next != door && open(next) && seen.insert(next) {
                if seen.len() > most {
                    return None;
                }
                queue.push_back(next);
            }
        }
    }
    Some(seen)
}

/// The four tiles beside `(x, y, z)`, on its level.
/// Where the plan is drawn from while the drafting table at `table`
/// still stands above the level `depth` the colony is to live on
/// (D-467): the foot there of the stair nearest the table, once stairs
/// whose feet the colony has seen (`seen`) lead down from the table's
/// level to it; a passage the world was made with, in a cave it has not
/// found, leads it nowhere. So that the colony's first beds, stockpile
/// and workshops are laid out below, not round a table on the surface
/// that it then leaves: before, it lived under the sky for half an hour
/// of play before it dug down.
pub fn seat(
    table: Spot,
    stairs: &BTreeSet<Spot>,
    depth: i32,
    seen: impl Fn(Spot) -> bool,
) -> Option<Spot> {
    let feet = |z: i32| {
        stairs
            .iter()
            .filter(move |&&(_, _, on)| on == z)
            .map(|&(x, y, on)| (x, y, on.saturating_add(1)))
            .filter(|&foot| seen(foot))
    };
    let led = (table.2..depth).all(|z| feet(z).next().is_some());
    feet(depth.saturating_sub(1))
        .filter(|_| led && table.2 < depth)
        .min_by_key(|&(x, y, _)| (x.abs_diff(table.0).max(y.abs_diff(table.1)), y, x))
}

fn around((x, y, z): Spot) -> [Spot; 4] {
    [
        (x, y.saturating_sub(1), z),
        (x.saturating_sub(1), y, z),
        (x.saturating_add(1), y, z),
        (x, y.saturating_add(1), z),
    ]
}

impl Survey {
    /// Whether `at` is inside the border.
    fn inner(&self, (x, y, _): Spot) -> bool {
        x > 0 && y > 0 && x < self.width.saturating_sub(1) && y < self.height.saturating_sub(1)
    }

    /// The way out of the first dwarf shut in (D-385), in the order they
    /// stand: each level flooded once, from its water and stairs over the
    /// floor, and only a dwarf the flood does not reach looked at alone
    /// (D-452). Before, each dwarf walked its own way to the nearest, a
    /// thousand walks a tick in a crowd.
    pub fn shut_in(&self) -> Option<Vec<(u32, u32, Spot)>> {
        let mut levels: BTreeMap<i32, (TileSet, TileSet)> = BTreeMap::new();
        self.stood.iter().find_map(|&from| {
            let (outs, reached) = levels
                .entry(from.2)
                .or_insert_with(|| self.reaching_out(from.2));
            (!Self::reached_from(from, outs, reached))
                .then(|| self.way_out(from))
                .flatten()
        })
    }

    /// Whether a dwarf at `from` stands on or beside one of `outs`, or
    /// beside floor that leads to one, `reached`.
    fn reached_from(from: Spot, outs: &TileSet, reached: &TileSet) -> bool {
        let near = std::iter::once(from).chain(around(from));
        near.clone().skip(1).any(|side| reached.contains(&side))
            || near.into_iter().any(|at| outs.contains(&at))
    }

    /// The water and stairs of level `z`, and the tiles of it from which
    /// a dwarf walks to one or stands beside one: the floor beside them,
    /// and the floor that leads there (D-452), as far as it takes to
    /// reach every dwarf standing on the level (D-455), and all of it if
    /// one is not reached. It looks who is left each time it has flooded
    /// as far again as it had; before, it flooded the whole level each
    /// tick, which on a wide surface was most of the architect's time.
    fn reaching_out(&self, z: i32) -> (TileSet, TileSet) {
        // As bits, as the floor is (D-455): every dwarf standing is asked
        // of both, and a crowd asked of a tree took longer than the flood.
        let outs: TileSet = self
            .places
            .water
            .iter()
            .chain(&self.places.stair)
            .chain(&self.stairs)
            .copied()
            .filter(|at| at.2 == z)
            .collect();
        let mut reached: TileSet = outs
            .iter()
            .flat_map(|at| std::iter::once(at).chain(around(at)))
            .filter(|&at| self.walks(at))
            .collect();
        let mut queue: VecDeque<Spot> = reached.iter().collect();
        let mut waiting: Vec<Spot> = self.stood.iter().copied().filter(|at| at.2 == z).collect();
        // How many tiles it has flooded from: as many again each time.
        let mut flooded = 0_usize;
        loop {
            waiting.retain(|&from| !Self::reached_from(from, &outs, &reached));
            if waiting.is_empty() || queue.is_empty() {
                return (outs, reached);
            }
            // As many tiles again as it has flooded from, and no fewer
            // than wait: each look at them costs as much as flooding from
            // a tile, and a crowd is not looked through for a tile or two
            // flooded (D-455).
            let from = flooded;
            for _ in 0..from.max(waiting.len()) {
                let Some(at) = queue.pop_front() else { break };
                flooded = flooded.saturating_add(1);
                for side in around(at) {
                    if self.walks(side) && reached.insert(side) {
                        queue.push_back(side);
                    }
                }
            }
        }
    }

    /// Whether a dwarf walks on `at`: inside the border, not air, rock or
    /// a solid thing but a door.
    fn walks(&self, at: Spot) -> bool {
        self.inner(at)
            && !self.air.contains(&at)
            && !self.rock.contains(&at)
            && (!self.solid.contains(&at) || self.doors.contains(&at))
    }

    /// For a dwarf at `from` shut in on its level from water and from the
    /// stairs, the way out to the nearest of them, the cheapest to open:
    /// the rock on it marked to dig, the walls built on it to take apart,
    /// what is not marked so yet (D-385). None while it can walk to one,
    /// when its level has none, or all its way is marked.
    pub fn way_out(&self, from: Spot) -> Option<Vec<(u32, u32, Spot)>> {
        let z = from.2;
        let water = &self.places.water;
        let outs: BTreeSet<Spot> = water
            .iter()
            .chain(&self.places.stair)
            .chain(&self.stairs)
            .copied()
            .filter(|at| at.2 == z)
            .collect();
        if outs.is_empty() {
            return None;
        }
        let out =
            |at: Spot| outs.contains(&at) || around(at).iter().any(|side| outs.contains(side));
        let walk = |at: Spot| self.walks(at);
        let built_wall = |at: Spot| self.walls.contains(&at) && self.solid.contains(&at);
        // Walked to, none is shut in.
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            if out(at) {
                return None;
            }
            for side in around(at) {
                if walk(side) && seen.insert(side) {
                    queue.push_back(side);
                }
            }
        }
        // The cheapest way: a step on floor one, rock the ticks to dig
        // it, a wall the work to take it apart.
        let cost = |at: Spot| {
            if walk(at) {
                Some(1)
            } else if self.rock.contains(&at) && self.inner(at) {
                Some(self.economy.dig.max(1))
            } else if built_wall(at) {
                Some(self.economy.build.max(1))
            } else {
                None
            }
        };
        let mut best: BTreeMap<Spot, (u32, Spot)> = BTreeMap::from([(from, (0, from))]);
        let mut heap = std::collections::BinaryHeap::from([std::cmp::Reverse((0_u32, from))]);
        let mut end = None;
        // A tile met again at a dearer cost relaxes nothing: none of its
        // sides is cheaper by it than already found.
        while let Some(std::cmp::Reverse((spent, at))) = heap.pop() {
            if out(at) && walk(at) {
                end = Some(at);
                break;
            }
            for side in around(at) {
                let Some(step) = cost(side) else { continue };
                let total = spent.saturating_add(step);
                if best.get(&side).is_none_or(|&(known, _)| total < known) {
                    best.insert(side, (total, at));
                    heap.push(std::cmp::Reverse((total, side)));
                }
            }
        }
        let mut marks = Vec::new();
        let mut at = end?;
        while at != from {
            if self.rock.contains(&at) && !self.digging.contains(&at) {
                marks.push((DIG_MARK, 0, at));
            } else if built_wall(at) && !self.marked.contains(&at) {
                marks.push((RAZE_MARK, WALL_MARK, at));
            }
            at = best.get(&at)?.1;
        }
        marks.reverse();
        (!marks.is_empty()).then_some(marks)
    }

    /// Whether `at` is ground to stand on: inside, neither rock, air nor
    /// solid.
    fn floor(&self, at: Spot) -> bool {
        self.inner(at)
            && !self.rock.contains(&at)
            && !self.air.contains(&at)
            && !self.solid.contains(&at)
            && self.knows(at)
    }

    /// The steps the dwarves take on each level, from the traffic map
    /// (D-245), and of the level below the surface they take the most
    /// on, the tile they take the most on.
    fn traffic(&self) -> (BTreeMap<i32, u64>, Option<Spot>) {
        let mut steps: BTreeMap<i32, u64> = BTreeMap::new();
        for &((_, _, z), tile) in &self.footfall {
            let on = steps.entry(z).or_insert(0);
            *on = on.saturating_add(u64::from(tile.steps));
        }
        let level = |z: i32| steps.get(&z).copied().unwrap_or(0);
        // Below the surface: a dwarf lives underground (D-296).
        let busiest = self
            .footfall
            .iter()
            .filter(|&&((_, _, z), tile)| tile.steps > 0 && z > 0)
            .max_by_key(|&&((x, y, z), tile)| (level(z), tile.steps, std::cmp::Reverse((z, y, x))))
            .map(|&(at, _)| at);
        (steps, busiest)
    }

    /// A room dug by `anchor` for a workshop's bay where there is none
    /// (D-292, D-297): below the surface, while little rock is marked to
    /// dig. Marked
    /// again at each look while no miner dug the first, rooms were heaped
    /// on rooms; marked only with nothing at all to dig, and by the table
    /// on the surface, they were seldom dug where the dwarves now are.
    fn room_for_bay(&self, anchor: Spot) -> Option<Vec<(u32, u32, Spot)>> {
        // On the surface, only with nothing else to dig, lest it keep the
        // miners from a bedroom (D-297).
        let room = if anchor.2 > 0 {
            self.to_dig < self.dig_low()
        } else {
            self.to_dig == 0
        };
        room.then(|| self.room(anchor)).flatten()
    }

    /// The steps taken on the nine tiles of the workshop at `at`, as the
    /// traffic map has them (D-245): how much it is used.
    fn worked(&self, at: Spot) -> u64 {
        self.footfall
            .iter()
            .filter(|&&(tile, _)| tile.2 == at.2 && square(at, 1).any(|bay| bay == tile))
            .map(|&(_, tile)| u64::from(tile.steps))
            .fold(0, u64::saturating_add)
    }

    /// A workshop of a number there are two or more of, taken apart
    /// (D-296): one on the surface, once another stands below, where a
    /// dwarf lives; or else one nobody walks to while another of its
    /// number is used, but not busy (D-407). Never the last of a number; one at a time. The
    /// drafting table too, the plan drawn from the one below (D-297).
    fn take_apart(&self) -> Option<Vec<(u32, u32, Spot)>> {
        if self.shops.iter().any(|(_, at)| self.marked.contains(at)) {
            return None;
        }
        let mut by_number: BTreeMap<u32, Vec<Spot>> = BTreeMap::new();
        for &(number, at) in &self.shops {
            by_number.entry(number).or_default().push(at);
        }
        by_number
            .into_iter()
            .filter(|(_, places)| places.len() > 1)
            .find_map(|(number, places)| {
                let below = places.iter().any(|&(_, _, z)| z > 0);
                // Not one idle while another of its number is busy: it
                // was built for the work the other has more of (D-407).
                let used = places.iter().any(|&at| self.worked(at) > 0)
                    && !places.iter().any(|at| self.busy.contains(at));
                // A drafting table above the deepest, the plan drawn from
                // that one (D-426).
                let deepest = places.iter().map(|&(_, _, z)| z).max().unwrap_or(0);
                let gone = places.into_iter().find(|&at| {
                    (at.2 == 0 && below)
                        || (used && self.worked(at) == 0)
                        || (number == DRAFTING_TABLE && at.2 < deepest)
                })?;
                Some(vec![(APART_MARK, number, gone)])
            })
    }

    /// Another workshop of a number in use, on the level below the
    /// surface where the dwarves now walk most, where none of its number
    /// stands (D-296): the most used first, sited in the bay there that
    /// spares the most walk, once the mason's store has its blocks to
    /// spare. One at a time: none while any site waits to be built.
    fn expand(&self) -> Option<Vec<(u32, u32, Spot)>> {
        if !self.sited.is_empty() {
            return None;
        }
        // Down by the drafting table once the colony has moved below to
        // live (D-426), its workshops following it; on the surface, where
        // the dwarves walk most.
        let anchor = if self.table.2 > 0 {
            self.table
        } else {
            self.traffic().1?
        };
        let busy = anchor.2;
        let mut used: BTreeMap<u32, u64> = BTreeMap::new();
        for &(number, at) in &self.shops {
            let on = used.entry(number).or_insert(0);
            *on = on.saturating_add(self.worked(at));
        }
        let there: BTreeSet<u32> = self
            .shops
            .iter()
            .filter(|&&(_, (_, _, z))| z == busy)
            .map(|&(number, _)| number)
            .collect();
        let (&number, _) = used
            .iter()
            .filter(|&(&number, &steps)| {
                steps > 0
                    && !there.contains(&number)
                    && self
                        .site_blocks
                        .get(&number)
                        .is_some_and(|&blocks| blocks <= self.spare)
            })
            .max_by_key(|&(&number, &steps)| (steps, std::cmp::Reverse(number)))?;
        // Among the bays, nearest the tile they walk most on there.
        let bay = self.busiest(
            self.nearest(anchor)
                .filter(|&at| square(at, 1).all(|tile| self.free(tile) && !self.kept_clear(tile))),
        );
        match bay {
            Some(bay) => Some(vec![(SITE_MARK, number, bay)]),
            None => self.room_for_bay(anchor),
        }
    }

    /// The rock left marked below which more is marked (D-127): the
    /// setting's, or one a dwarf, so that a crowd is not left idle with
    /// one tile to dig among them (D-426).
    fn dig_low(&self) -> usize {
        self.economy
            .dig_low
            .max(usize::try_from(self.dwarves).unwrap_or(usize::MAX))
    }

    /// Whether the colony knows `at` (D-293).
    fn knows(&self, at: Spot) -> bool {
        self.known.as_ref().is_none_or(|known| known.contains(&at))
    }

    /// With no ore it knows to dig toward, a corridor into the rock it
    /// does not know, the nearest, to see what is there (D-293): from the
    /// floor it reaches and knows, through unmarked rock it knows, to the
    /// first tile it has not seen.
    fn prospect(&self) -> Option<Vec<(u32, u32, Spot)>> {
        self.sought().into_iter().find_map(|z| {
            // From floor dug and known only: from rock marked and not yet
            // dug, corridors were chained ever deeper under fog, which no
            // miner went to dig.
            let starts: Vec<Spot> = self
                .reached(z)
                .into_iter()
                .filter(|&at| self.floor(at))
                .collect();
            let mut came: BTreeMap<Spot, Spot> = starts.iter().map(|&at| (at, at)).collect();
            let mut queue: VecDeque<Spot> = starts.into_iter().collect();
            let found = loop {
                let at = queue.pop_front()?;
                if !self.knows(at) && self.unmarked_rock(at) {
                    break at;
                }
                for next in around(at) {
                    if self.unmarked_rock(next) && !came.contains_key(&next) {
                        came.insert(next, at);
                        queue.push_back(next);
                    }
                }
            };
            let mut marks = BTreeSet::new();
            let mut at = found;
            while self.unmarked_rock(at) && marks.insert(at) {
                at = came.get(&at).copied().unwrap_or(at);
            }
            Some(marks.into_iter().map(|at| (DIG_MARK, 0, at)).collect())
        })
    }

    /// Rock inside the border not yet marked. A workshop is walked
    /// through, and shuts no one away (D-292), so rock beside its site is
    /// dug as any other (D-138 no more).
    fn unmarked_rock(&self, at: Spot) -> bool {
        self.inner(at)
            && self.rock.contains(&at)
            && !self.marked.contains(&at)
            && !self.kept.contains(&at)
    }

    /// Whether `at` is far enough from every well the colony built for
    /// another (D-466): `well_apart` tiles or more from each on its
    /// level, across or down. Before, each new well went on the free tile
    /// nearest the drafting table, beside the last.
    pub fn well_apart(&self, at: Spot) -> bool {
        let apart = u32::try_from(self.economy.well_apart).unwrap_or(0);
        self.wells
            .iter()
            .filter(|well| well.2 == at.2)
            .all(|well| well.0.abs_diff(at.0).max(well.1.abs_diff(at.1)) >= apart)
    }

    /// Whether `at` is far enough from every bed for another set down
    /// loose (D-467): `bed_apart` tiles or more from each on its level,
    /// across or down, so that none stands beside another. A bed in a
    /// room of its own is laid out with its room, and is not asked.
    pub fn bed_apart(&self, at: Spot) -> bool {
        let apart = u32::try_from(self.economy.bed_apart).unwrap_or(0);
        self.beds
            .iter()
            .filter(|bed| bed.2 == at.2)
            .all(|bed| bed.0.abs_diff(at.0).max(bed.1.abs_diff(at.1)) >= apart)
    }

    /// Whether `at` is floor free for a bed or a site: no bed, stair,
    /// stall, door or mark on it, nor in or round a room, nor beside a
    /// door, built or marked (D-197).
    fn free(&self, at: Spot) -> bool {
        // Nor in the graveyard (D-695).
        self.bare(at) && !self.hallowed.contains(&at)
    }

    /// The same, whether in the graveyard or not.
    fn bare(&self, at: Spot) -> bool {
        self.floor(at)
            && !around(at).iter().any(|side| self.doorways.contains(side))
            && !self.beds.contains(&at)
            && !self.stairs.contains(&at)
            && !self.stalls.contains(&at)
            && !self.marked.contains(&at)
            && !self.doors.contains(&at)
            && !self.kept.contains(&at)
            && !self.bays.contains(&at)
            && self.space.free(at)
    }

    /// The tiles of `anchor`'s level, nearest it first, then by row and
    /// column.
    /// Ring by ring about it, as they are asked for (D-455): most who
    /// ask want the first that will do, and a wide level sorted whole
    /// for each took most of the architect's time.
    fn nearest(&self, anchor: Spot) -> impl Iterator<Item = Spot> + '_ {
        let (ax, ay, z) = anchor;
        let (across, down) = (
            1..self.width.saturating_sub(1),
            1..self.height.saturating_sub(1),
        );
        // The farthest any tile of the level is from it.
        let far = [
            ax.abs_diff(across.start),
            ax.abs_diff(across.end.saturating_sub(1)),
            ay.abs_diff(down.start),
            ay.abs_diff(down.end.saturating_sub(1)),
        ]
        .into_iter()
        .max()
        .unwrap_or(0);
        let far = i32::try_from(far).unwrap_or(i32::MAX);
        // And the nearest: from an anchor off the map, the rings that do
        // not touch it are not walked through one by one.
        let off = |at: i32, tiles: &std::ops::Range<i32>| {
            tiles
                .start
                .saturating_sub(at)
                .max(at.saturating_sub(tiles.end.saturating_sub(1)))
                .max(0)
        };
        let near = off(ax, &across).max(off(ay, &down));
        (near..=far).flat_map(move |ring| {
            let (across, down) = (across.clone(), down.clone());
            let (left, right) = (ax.saturating_sub(ring), ax.saturating_add(ring));
            let (top, bottom) = (ay.saturating_sub(ring), ay.saturating_add(ring));
            // The ring's rows, top to bottom: its top and bottom whole,
            // those between at its two ends.
            (top.max(down.start)..=bottom.min(down.end.saturating_sub(1))).flat_map(move |y| {
                let whole = y == top || y == bottom;
                let ends = [left, right]
                    .into_iter()
                    .take(if ring == 0 { 1 } else { 2 });
                // Only what of it is on the map: a ring about an anchor
                // far off it is millions of tiles wide.
                let row: Vec<i32> = if whole {
                    (left.max(across.start)..=right.min(across.end.saturating_sub(1))).collect()
                } else {
                    ends.filter(|x| across.contains(x)).collect()
                };
                row.into_iter().map(move |x| (x, y, z))
            })
        })
    }

    /// Whether the floor round `footprint` stays joined with it walled
    /// in (D-192): each tile of floor beside it reaches the others round
    /// it, so that a room built there shuts nothing away. A tile marked,
    /// a wall or a door to be, is no way through, and each solid thing
    /// beside it, a workshop or the pool, keeps a side of that floor to
    /// be reached from (D-197).
    fn joined_round(&self, footprint: &BTreeSet<Spot>) -> bool {
        // With none, no side either, and nothing is cut off.
        let z = footprint.first().map_or(0, |&(_, _, z)| z);
        // The level's open floor, worked out once a survey, and what is
        // seen of it, as grids (D-411): the flood looks at each tile only
        // in a grid, not in the sets of rock, air, things and marks.
        let level = self.level_kept(z);
        let open = |at: Spot| {
            at.2 == z
                && !footprint.contains(&at)
                && level
                    .index(at)
                    .and_then(|index| level.open.get(index))
                    .copied()
                    .unwrap_or(false)
        };
        let solid_beside: BTreeSet<Spot> = footprint
            .iter()
            .flat_map(|&at| around(at))
            .filter(|at| self.solid.contains(at))
            .collect();
        let sides: BTreeSet<Spot> = footprint
            .iter()
            .flat_map(|&at| around(at))
            .filter(|&at| open(at))
            .collect();
        // Flooded from one side, till every side and a side of every
        // solid thing is reached, or the floor joined to it is all seen
        // (D-359).
        let mut sides_left = sides.clone();
        let mut solids_left = solid_beside;
        // The tiles that count, those sides and what is beside each of
        // those things: asked of the sets only at one of them (D-486).
        let mut counts = vec![false; level.open.len()];
        let beside = solids_left.iter().flat_map(|&solid| around(solid));
        for at in beside.chain(sides.iter().copied()) {
            let tile = level.index(at).and_then(|index| counts.get_mut(index));
            tile.into_iter().for_each(|counts| *counts = true);
        }
        let mut reach = |at: Spot, sides_left: &mut BTreeSet<Spot>| {
            let counts = level.index(at).and_then(|index| counts.get(index));
            if counts == Some(&true) {
                sides_left.remove(&at);
                solids_left.retain(|&solid| !around(solid).contains(&at));
            }
            sides_left.is_empty() && solids_left.is_empty()
        };
        // The footprint's own tiles as if seen, not looked for in its set at
        // each step (D-479).
        let mut seen = vec![false; level.open.len()];
        for &at in footprint {
            let tile = level.index(at).and_then(|index| seen.get_mut(index));
            tile.into_iter().for_each(|seen| *seen = true);
        }
        let floor = |at: Spot| {
            at.2 == z
                && level
                    .index(at)
                    .and_then(|index| level.open.get(index))
                    .copied()
                    .unwrap_or(false)
        };
        let mut see = |at: Spot| {
            level
                .index(at)
                .and_then(|index| seen.get_mut(index))
                .is_some_and(|seen| !std::mem::replace(seen, true))
        };
        let first: Vec<Spot> = sides.first().copied().into_iter().collect();
        let mut queue: VecDeque<Spot> = first.iter().copied().collect();
        for &at in &first {
            see(at);
            if reach(at, &mut sides_left) {
                return true;
            }
        }
        while let Some(at) = queue.pop_front() {
            for next in around(at) {
                if floor(next) && see(next) {
                    if reach(next, &mut sides_left) {
                        return true;
                    }
                    queue.push_back(next);
                }
            }
        }
        sides_left.is_empty() && solids_left.is_empty()
    }

    /// Whether the floor beside `site` stays joined with `site` solid:
    /// each tile of floor beside it reaches the others round it, and each
    /// solid thing beside it, a workshop, the pool, keeps a side of floor
    /// to be reached from.
    fn keeps_joined(&self, site: Spot) -> bool {
        let reachable = |solid: Spot| {
            around(solid)
                .into_iter()
                .any(|side| side != site && self.floor(side))
        };
        if !around(site)
            .into_iter()
            .filter(|at| self.solid.contains(at))
            .all(reachable)
        {
            return false;
        }
        let sides: Vec<Spot> = around(site)
            .into_iter()
            .filter(|&at| self.floor(at))
            .collect();
        let mut seen: BTreeSet<Spot> = sides.first().copied().into_iter().collect();
        let mut queue: VecDeque<Spot> = seen.iter().copied().collect();
        while let Some(at) = queue.pop_front() {
            for next in around(at) {
                if next != site && self.floor(next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        sides.iter().all(|side| seen.contains(side))
    }

    /// A room to dig, by `anchor`: the unmarked rock beside floor the
    /// colony reaches nearest it, and the rock round that, five by five.
    fn room(&self, anchor: Spot) -> Option<Vec<(u32, u32, Spot)>> {
        let reached = self.reached(anchor.2);
        let open_beside = |at: Spot| around(at).into_iter().any(|side| reached.contains(&side));
        let centre = self
            .nearest(anchor)
            .find(|&at| self.unmarked_rock(at) && open_beside(at))?;
        let (cx, cy, z) = centre;
        let reach = self.economy.room;
        Some(
            (reach.saturating_neg()..=reach)
                .flat_map(|dy| {
                    (reach.saturating_neg()..=reach)
                        .map(move |dx| (cx.saturating_add(dx), cy.saturating_add(dy), z))
                })
                .filter(|&at| self.unmarked_rock(at))
                .map(|at| (DIG_MARK, 0, at))
                .collect(),
        )
    }

    /// A bedroom by `anchor` (D-168): a doorway in unmarked rock beside
    /// floor the colony reaches, nearest it, with rock enough beyond for
    /// a room three by three and its walls round it; dug, with a door in
    /// its doorway and a bed's place in its middle.
    fn bedroom(&self, anchor: Spot) -> Option<Vec<(u32, u32, Spot)>> {
        let reached = self.reached(anchor.2);
        self.nearest(anchor)
            .filter(|&at| self.unmarked_rock(at))
            .find_map(|door| {
                let (way, &into) = INTO.iter().enumerate().find(|&(_, &(dx, dy))| {
                    let (x, y, z) = door;
                    let out = (x.saturating_sub(dx), y.saturating_sub(dy), z);
                    let middle = room_middle(door, (dx, dy));
                    reached.contains(&out)
                        && square(middle, 2).all(|at| at == door || self.unmarked_rock(at))
                })?;
                let middle = room_middle(door, into);
                let way = u32::try_from(way).unwrap_or(0);
                Some(
                    square(middle, 1)
                        .chain(std::iter::once(door))
                        .map(|at| (DIG_MARK, 0, at))
                        .chain([(DOOR_MARK, way, door), (BED_MARK, 0, middle)])
                        .collect(),
                )
            })
    }

    /// The middle of a bedroom built on open ground by `anchor`: free
    /// floor nearest it, five by five, where the floor round it stays
    /// joined (D-192), blocks or none.
    fn built_bedroom_place(&self, anchor: Spot) -> Option<Spot> {
        self.nearest(anchor).find(|&at| {
            square(at, 2).all(|tile| self.free(tile)) && self.joined_round(&square(at, 2).collect())
        })
    }

    /// A bedroom dug on a level below the first, where the first has no
    /// place left for one (D-199): by the foot of a stair down, the
    /// level nearest the surface first. Builders go down to its door and
    /// its bed, as miners do to dig.
    fn bedroom_below(&self) -> Option<Vec<(u32, u32, Spot)>> {
        let mut feet: Vec<Spot> = self
            .stairs
            .iter()
            .map(|&(x, y, z)| (x, y, z.saturating_add(1)))
            .filter(|&(_, _, z)| z > 0)
            .collect();
        feet.sort_by_key(|&(x, y, z)| (z, y, x));
        feet.into_iter().find_map(|foot| self.bedroom(foot))
    }

    /// A bedroom dug where the miners work below (D-222): by the miners
    /// at work now, on the level below the first where most of them are,
    /// the nearer the first of two alike, by the first of them there
    /// (D-229); with none at work, on the level below the first with the
    /// most rock marked to dig, by the foot of a stair down to it, or
    /// else by the rock marked there. A dug bedroom takes only the blocks
    /// of its door and its bed, and a miner's sleep there is no climb.
    fn bedroom_at_face(&self) -> Option<Vec<(u32, u32, Spot)>> {
        if let Some(miner) = self.face() {
            return self.bedroom(miner);
        }
        let mut levels: BTreeMap<i32, usize> = BTreeMap::new();
        for &(_, _, z) in self.digging.iter().filter(|&&(_, _, z)| z != 0) {
            let marked = levels.entry(z).or_default();
            *marked = marked.saturating_add(1);
        }
        let (&z, _) = levels
            .iter()
            .max_by_key(|&(&z, &marked)| (marked, std::cmp::Reverse(z.saturating_abs())))?;
        let foot = self
            .stairs
            .iter()
            .map(|&(x, y, top)| (x, y, top.saturating_add(1)))
            .find(|&(_, _, foot)| foot == z);
        let anchor = foot.or_else(|| self.digging.iter().copied().find(|&(_, _, at)| at == z))?;
        self.bedroom(anchor)
    }

    /// Where the miners work below now (D-229): of the miners at work
    /// below the first level, the first on the level where most of them
    /// are, the nearer the surface of two alike.
    fn face(&self) -> Option<Spot> {
        let mut at_work: BTreeMap<i32, usize> = BTreeMap::new();
        for &(_, _, z) in self.miners.iter().filter(|&&(_, _, z)| z != 0) {
            let miners = at_work.entry(z).or_default();
            *miners = miners.saturating_add(1);
        }
        at_work
            .iter()
            .max_by_key(|&(&z, &miners)| (miners, std::cmp::Reverse(z.saturating_abs())))
            .and_then(|(&z, _)| self.miners.iter().copied().find(|&(_, _, at)| at == z))
    }

    /// The ground as the distance fields are worked out over (D-245): the
    /// floor of every level surveyed, and the stairs.
    pub fn ways(&self) -> &maps::Ways {
        self.ways.get_or_init(|| {
            // Kept from tick to tick while the ground is the very same
            // (D-456): every tile of every level surveyed was set anew
            // each tick. A survey of no world keeps nothing.
            if self.lineage == 0 {
                return std::sync::Arc::new(self.ways_anew());
            }
            let size = (self.width, self.height);
            let of = (size, &self.rock, &self.air, &self.solid, &self.stairs);
            let kept = WAYS.with(self.lineage, |kept| {
                let same = |(size, rock, air, solid, stairs): &WaysOf| {
                    (*size, rock, air, solid, stairs) == of
                };
                kept.as_ref()
                    .filter(|(made_of, _)| same(made_of))
                    .map(|(_, ways)| std::sync::Arc::clone(ways))
            });
            kept.unwrap_or_else(|| {
                let ways = std::sync::Arc::new(self.ways_anew());
                let made_of = (
                    size,
                    self.rock.clone(),
                    self.air.clone(),
                    self.solid.clone(),
                    self.stairs.clone(),
                );
                WAYS.with(self.lineage, |kept| {
                    *kept = Some((made_of, std::sync::Arc::clone(&ways)));
                });
                ways
            })
        })
    }

    /// [`Survey::ways`], worked out.
    fn ways_anew(&self) -> maps::Ways {
        let levels: BTreeSet<i32> = self.levels().into_iter().collect();
        let mut ways = maps::Ways::new(self.width, self.height, &levels);
        for &z in &levels {
            for y in 1..self.height.saturating_sub(1) {
                for x in 1..self.width.saturating_sub(1) {
                    ways.set((x, y, z), true);
                }
            }
        }
        let air_or_solid = self.air.iter().chain(&self.solid).copied();
        for at in self.rock.iter().chain(air_or_solid) {
            ways.set(at, false);
        }
        // A stair is stood on, though its floor was dug away.
        for &at in &self.stairs {
            ways.set(at, true);
            ways.stair(at);
        }
        ways
    }

    /// The distance fields to the colony's places (D-245).
    pub fn fields(&self) -> &maps::Fields {
        // With the mason's bench among the places (D-456): the walk
        // blocks are fetched over is asked for every option priced.
        self.fields.get_or_init(|| {
            let places = maps::Places {
                mason: self.mason.into_iter().collect(),
                ..self.places.clone()
            };
            places.fields(self.ways(), self.climb(), self.lineage)
        })
    }

    /// The walk a level's climb is, in tiles.
    fn climb(&self) -> u32 {
        self.economy.climb
    }

    /// A supply where it would spare the dwarves' needs below more walk
    /// than one trip to stock it takes (D-235, D-245): of the free floor
    /// the colony reaches nearest each need remembered, the place that
    /// spares the most, less that trip, from the workshops, whose stores
    /// it is stocked from; any worth it, when only looking whether one is
    /// wanted. A need is spared the walk it cost less the walk to the
    /// supply. One supply a level, as each is stocked for all at work on
    /// its level (D-235).
    /// Only needs on the supply's own level count, as a dwarf drinks and
    /// eats on its own level or the first (D-151), and only where at least
    /// one need is remembered, as a supply is kept ([`supplies_left`]).
    fn supply(&self) -> Option<Vec<(u32, u32, Spot)>> {
        self.supply_worth()
            .map(|(_, place)| self.supply_marks(place))
    }

    /// The marks of a supply at `at` (D-235): its own, and one on each free
    /// tile round it, where what it holds is set down too (D-426), so that
    /// it is seen as the group of tiles it is, and nothing else is put
    /// there (D-505).
    fn supply_marks(&self, at: Spot) -> Vec<(u32, u32, Spot)> {
        let beside = square(at, 1).filter(|&tile| tile != at && self.free(tile));
        std::iter::once((SUPPLY_MARK, 0, at))
            .chain(beside.map(|tile| (SUPPLY_MARK, 1, tile)))
            .collect()
    }

    /// [`Survey::supply`]'s place, and the walk it spares, less its trip.
    pub fn supply_worth(&self) -> Option<(u64, Spot)> {
        let mut on: BTreeMap<i32, Vec<Need>> = BTreeMap::new();
        for need in needs_below(&self.footfall) {
            on.entry(need.at.2).or_default().push(need);
        }
        let mut best: Option<(u64, Spot)> = None;
        for (z, needs) in on {
            if self.supplies.iter().any(|at| at.2 == z) {
                continue;
            }
            // At most all the walk they cost is spared, and the trip is
            // the climb at least.
            let trip = self.climb().saturating_mul(z.unsigned_abs());
            let spared = |needs: &[Need], from: Option<&maps::Field>| -> u64 {
                needs
                    .iter()
                    .filter_map(|need| {
                        let then = from.map_or(Some(0), |from| from.at(need.at))?;
                        let nearer = u64::from(need.walk.saturating_sub(then));
                        Some(nearer.saturating_mul(u64::from(need.count)))
                    })
                    .fold(0, u64::saturating_add)
                    .checked_div(u64::from(maps::NEED))
                    .unwrap_or(0)
            };
            if !remembered(&needs, z) || spared(&needs, None) <= u64::from(trip) {
                continue;
            }
            // On their own level alone: no climb is within the search.
            let farthest = needs.iter().map(|need| need.walk).max().unwrap_or(0);
            let around_places =
                |places: &[Spot]| self.ways().field_within(places, u32::MAX, farthest);
            let reached = self.reached(z);
            let places: BTreeSet<Spot> = needs
                .iter()
                .filter_map(|need| {
                    self.nearest(need.at)
                        .find(|at| reached.contains(at) && self.free(*at))
                })
                .collect();
            for place in places {
                let Some(trip) = self.fields().workshop.at(place) else {
                    continue;
                };
                let worth =
                    spared(&needs, Some(&around_places(&[place]))).saturating_sub(u64::from(trip));
                if worth > best.map_or(0, |(had, _)| had) {
                    best = Some((worth, place));
                    if !self.scoring {
                        break;
                    }
                }
            }
        }
        best
    }

    /// Another stair between a level and the one below, where it would
    /// spare the dwarves more walk than the fetch of its blocks takes
    /// (D-276), as a workshop's site is weighed (D-246): the crossings,
    /// the steps on the ends of the stairs between the two levels now, each
    /// spared the walk the new stair would save the traffic on the two
    /// levels on the average, less the walk from the mason's bench to it.
    /// Of the places one could go, free floor on both levels, one over the
    /// other, each level's floor the colony reaches. Weighed whether only
    /// looking or not: else every place there is would want drafting.
    fn second_stair(&self) -> Option<Vec<(u32, u32, Spot)>> {
        self.second_stair_worth()
            .map(|(_, at)| vec![(STAIR_MARK, 0, at)])
    }

    /// [`Survey::second_stair`]'s place, and the walk it spares, less the
    /// fetch of its blocks.
    pub fn second_stair_worth(&self) -> Option<(u64, Spot)> {
        if self.stair_marked || self.blocks < self.economy.stair_blocks {
            return None;
        }
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .filter(|(_, tile)| tile.steps > 0)
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let tops: BTreeSet<i32> = self.stairs.iter().map(|&(_, _, z)| z).collect();
        let fields = self.fields();
        let fetch = Some(&fields.mason);
        let mut best: Option<(u64, Spot)> = None;
        for top in tops {
            let below = top.saturating_add(1);
            let crossings: u64 = self
                .stairs
                .iter()
                .filter(|&&(_, _, z)| z == top)
                .flat_map(|&(x, y, _)| [(x, y, top), (x, y, below)])
                .filter_map(|at| steps.get(&at))
                .map(|&count| u64::from(count))
                .sum();
            let traffic: Vec<(Spot, u32)> = steps
                .iter()
                .filter(|(at, _)| at.2 == top || at.2 == below)
                .map(|(&at, &count)| (at, count))
                .collect();
            let total: u64 = traffic.iter().map(|&(_, count)| u64::from(count)).sum();
            if crossings == 0 || total == 0 {
                continue;
            }
            let (upper, lower) = (self.reached(top), self.reached(below));
            // Not where its opening, before the stair is built, would part
            // the floor (D-255).
            let places = upper.iter().filter(|&&(x, y, _)| {
                self.free((x, y, top))
                    && lower.contains(&(x, y, below))
                    && self.free((x, y, below))
                    && !colony_core::tasks::parts((x, y), |(sx, sy)| self.floor((sx, sy, top)))
            });
            let farthest = traffic
                .iter()
                .filter_map(|&(at, _)| fields.stair.at(at))
                .max()
                .unwrap_or(0);
            // What a stair at each would spare at the most (D-486), the walk
            // to it as if nothing stood in the way: the most promising
            // first, and none searched from that could spare no more than
            // the best so far. A search from each, over both levels, took a
            // grown colony a tenth of a second, in one tick.
            let now: Vec<((i32, i32), u32, u32)> = traffic
                .iter()
                .filter_map(|&((x, y, z), count)| {
                    Some(((x, y), count, fields.stair.at((x, y, z))?))
                })
                .collect();
            let worth_of = |saving: u64, (x, y): (i32, i32)| {
                let spared = saving.saturating_mul(crossings).checked_div(total);
                let fetched = fetch
                    .and_then(|field| field.at((x, y, top)))
                    .map_or(u64::MAX, u64::from);
                spared.unwrap_or(0).saturating_sub(fetched)
            };
            let spares = |walk: &dyn Fn((i32, i32)) -> u32| {
                now.iter()
                    .map(|&(at, count, now)| {
                        u64::from(count).saturating_mul(u64::from(now.saturating_sub(walk(at))))
                    })
                    .fold(0, u64::saturating_add)
            };
            let mut hopes: Vec<(u64, usize, (i32, i32))> = places
                .enumerate()
                .map(|(order, &(x, y, _))| {
                    let straight =
                        |(tx, ty): (i32, i32)| tx.abs_diff(x).saturating_add(ty.abs_diff(y));
                    (worth_of(spares(&straight), (x, y)), order, (x, y))
                })
                .filter(|&(most, ..)| most > best.map_or(0, |(had, _)| had))
                .collect();
            hopes.sort_unstable_by_key(|&(most, order, _)| (std::cmp::Reverse(most), order));
            // The best of this level, of two alike the first as they come.
            let mut found: Option<(u64, std::cmp::Reverse<usize>, (i32, i32))> = None;
            for (most, order, (x, y)) in hopes {
                if found.is_some_and(|(had, ..)| most < had) {
                    break;
                }
                let from =
                    self.ways()
                        .field_within(&[(x, y, top), (x, y, below)], self.climb(), farthest);
                let saving: u64 = traffic
                    .iter()
                    .filter_map(|&(at, count)| {
                        let now = fields.stair.at(at)?;
                        let then = from.at(at)?;
                        Some(u64::from(count).saturating_mul(u64::from(now.saturating_sub(then))))
                    })
                    .fold(0, u64::saturating_add);
                let worth = worth_of(saving, (x, y));
                found = found.max(Some((worth, std::cmp::Reverse(order), (x, y))));
            }
            if let Some((worth, _, (x, y))) = found
                && worth > best.map_or(0, |(had, _)| had)
            {
                best = Some((worth, (x, y, top)));
            }
        }
        best
    }

    /// Of the places `candidates` a workshop could be sited, nearest the
    /// drafting table first, the one that would spare the dwarves the most
    /// walk (D-245): the steps on each tile of the traffic map, by how
    /// much nearer the site is than the nearest workshop now, for the
    /// trips to it the plan weighs (`trips`), less the walk of the one
    /// fetch of its blocks from the mason's bench. Of two alike, the
    /// nearer the table. Only looking whether one is wanted, the first.
    fn busiest(&self, mut candidates: impl Iterator<Item = Spot>) -> Option<Spot> {
        if !self.scoring {
            return candidates.next();
        }
        let candidates: Vec<Spot> = candidates.collect();
        if candidates.len() < 2 {
            return candidates.first().copied();
        }
        let worth = self.site_worth(&candidates);
        candidates
            .iter()
            .zip(worth)
            .enumerate()
            .max_by_key(|&(order, (_, worth))| (worth, std::cmp::Reverse(order)))
            .map(|(_, (&place, _))| place)
    }

    /// What a workshop sited at each of `places` would spare the dwarves
    /// (D-245): the steps on each tile of the traffic map, by how much
    /// nearer the site is than the nearest workshop now, for the trips to
    /// it the plan weighs (`trips`), less the walk of the one fetch of its
    /// blocks from the mason's bench.
    pub fn site_worth(&self, places: &[Spot]) -> Vec<i64> {
        let traffic: Vec<(Spot, u32)> = self
            .footfall
            .iter()
            .filter(|(_, tile)| tile.steps > 0)
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let total: u64 = traffic.iter().map(|&(_, steps)| u64::from(steps)).sum();
        let fields = self.fields();
        let fetch = Some(&fields.mason);
        // No site farther from a tile than its workshop now spares it any.
        let farthest = traffic
            .iter()
            .filter_map(|&(at, _)| fields.workshop.at(at))
            .max()
            .unwrap_or(0);
        let score = |place: Spot| -> i64 {
            let from = self.ways().field_within(&[place], self.climb(), farthest);
            let saving: u64 = traffic
                .iter()
                .map(|&(at, steps)| {
                    let now = fields.workshop.at(at);
                    let then = from.at(at);
                    match (now, then) {
                        (Some(now), Some(then)) => {
                            u64::from(steps).saturating_mul(u64::from(now.saturating_sub(then)))
                        }
                        _ => 0,
                    }
                })
                .fold(0, u64::saturating_add);
            let trips = saving
                .saturating_mul(u64::from(self.weights.trips))
                .checked_div(total)
                .unwrap_or(0);
            let fetched = fetch.and_then(|field| field.at(place)).map_or(0, u64::from);
            i64::try_from(trips)
                .unwrap_or(i64::MAX)
                .saturating_sub(i64::try_from(fetched).unwrap_or(i64::MAX))
        };
        places.iter().map(|&place| score(place)).collect()
    }

    /// A bedroom built on open ground by `anchor` (D-172), where no rock
    /// is left to dig one: free floor nearest it, five by five, for a
    /// room three by three and its walls round it, where the floor round
    /// it stays joined (D-192); its door on a side with floor outside it,
    /// the nearest `anchor`, and a bed's place in its middle. Only once the mason's store has the blocks its
    /// walls and door take (D-191): before, it marked room after room it
    /// had no stone for, and dug none.
    fn built_bedroom(&self, anchor: Spot) -> Option<Vec<(u32, u32, Spot)>> {
        let middle = self.built_bedroom_place(anchor)?;
        let (way, into) = INTO
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, (dx, dy))| {
                let (x, y, z) = middle;
                let step = (
                    x.saturating_sub(dx.saturating_mul(3)),
                    y.saturating_sub(dy.saturating_mul(3)),
                    z,
                );
                // Its step floor that stays so: not marked, nor in or
                // round another room, to be walled (D-197).
                self.floor(step) && !self.marked.contains(&step) && !self.kept.contains(&step)
            })
            .min_by_key(|&(way, (dx, dy))| {
                let (x, y, _) = middle;
                let door = (
                    x.saturating_sub(dx.saturating_mul(2)),
                    y.saturating_sub(dy.saturating_mul(2)),
                );
                (
                    door.0.abs_diff(anchor.0).max(door.1.abs_diff(anchor.1)),
                    way,
                )
            })?;
        let (x, y, z) = middle;
        let door = (
            x.saturating_sub(into.0.saturating_mul(2)),
            y.saturating_sub(into.1.saturating_mul(2)),
            z,
        );
        let inside: BTreeSet<Spot> = square(middle, 1).collect();
        let way = u32::try_from(way).unwrap_or(0);
        let walls: Vec<Spot> = square(middle, 2)
            .filter(|at| !inside.contains(at) && *at != door)
            .collect();
        let takes = u32::try_from(walls.len())
            .unwrap_or(u32::MAX)
            .saturating_mul(self.wall_blocks)
            .saturating_add(self.door_blocks);
        (self.blocks >= takes).then(|| {
            walls
                .into_iter()
                .map(|at| (WALL_MARK, 0, at))
                .chain([(DOOR_MARK, way, door), (BED_MARK, 0, middle)])
                .collect()
        })
    }

    /// A corridor to the ore nearest the floor of a level the colony
    /// reaches, through unmarked rock, and the vein of ore it reaches: the
    /// deepest first of those with water to drink, so that its miners
    /// dig down and along without going dry, then the deepest of the rest
    /// (D-151).
    fn corridor(&self) -> Option<Vec<(u32, u32, Spot)>> {
        let mut levels = self.levels();
        levels.sort_by_key(|&z| (!self.watered.contains(&z), std::cmp::Reverse(z)));
        levels.into_iter().find_map(|z| self.corridor_on(z))
    }

    /// The level nearest the first with ore and no floor beside a level
    /// with floor, to open a way to.
    fn unreached(&self) -> Option<i32> {
        let floored: BTreeSet<i32> = self
            .levels()
            .into_iter()
            .filter(|&z| self.floor_on(z))
            .collect();
        let next_to = |z: i32| {
            !floored.contains(&z)
                && (floored.contains(&z.saturating_sub(1))
                    || floored.contains(&z.saturating_add(1)))
        };
        let ore_on = |z: i32| {
            self.ore
                .iter()
                .any(|&at| at.2 == z && self.unmarked_rock(at))
        };
        // Once it is due deeper, the level below the deepest it reaches
        // (D-492); else a level with ore it knows first; else any below, to
        // go and see (D-293): before, only one it had never seen, and one
        // seen down a stair, with no ore about its foot, was the last.
        let deepest = floored.iter().copied().max().unwrap_or(0);
        self.levels()
            .into_iter()
            .find(|&z| self.due(z) && z > deepest && next_to(z))
            .or_else(|| self.levels().into_iter().find(|&z| next_to(z) && ore_on(z)))
            .or_else(|| self.levels().into_iter().find(|&z| z > 0 && next_to(z)))
    }

    /// Whether the colony is to have dug down to level `z` by now (D-492).
    fn due(&self, z: i32) -> bool {
        z > 0 && z <= self.due_depth
    }

    /// The levels, those whose rock holds the most ores the colony has
    /// next to none of first (D-492), then as [`Self::levels`].
    fn sought(&self) -> Vec<i32> {
        let mut levels = self.levels();
        levels.sort_by_key(|&z| std::cmp::Reverse(self.lacked_on(z)));
        levels
    }

    /// How many of the ores the rock of level `z` holds the colony has next
    /// to none of (D-492): of its stratum's, which runs from its level down
    /// to the next one's.
    fn lacked_on(&self, z: i32) -> usize {
        let stratum = self.lacked.range(..=z).next_back();
        stratum.map_or(0, |(_, &lacked)| lacked)
    }

    /// The levels there are, the first first, then by how far from it,
    /// below before above.
    fn levels(&self) -> Vec<i32> {
        let mut levels: Vec<i32> = self
            .rock
            .levels()
            .chain(std::iter::once(0))
            .collect::<BTreeSet<i32>>()
            .into_iter()
            .collect();
        levels.sort_by_key(|&z| (z.saturating_abs(), std::cmp::Reverse(z)));
        levels
    }

    /// Whether level `z` has any floor the colony reaches.
    fn floor_on(&self, z: i32) -> bool {
        !self.reached_kept(z).is_empty()
    }

    /// The floor of level `z` the colony reaches, and the rock marked to
    /// dig beside it: from the drafting table on the first level, and on
    /// another from the ends of the stairs whose other end the colony
    /// reaches on the level next nearer the first (D-207). A stair of a
    /// cave the colony has not dug its way into, a passage the world was
    /// made with, reaches nothing.
    fn reached(&self, z: i32) -> BTreeSet<Spot> {
        (*self.reached_kept(z)).clone()
    }

    /// [`Survey::reached`], worked out once a survey for each level
    /// (D-411): from the drafting table, on whatever level it stands
    /// (D-297), and level by level from there toward `z`; a level that
    /// reaches nothing reaches nothing past it, so the way stops there.
    /// Forgets what it worked out once, for a survey changed since, as
    /// tests change one (D-411).
    #[cfg(test)]
    pub fn forget(&mut self) {
        self.levels.get_mut().clear();
        self.joins.get_mut().clear();
        *self.reach.get_mut() = Reached::default();
    }

    pub fn reached_kept(&self, z: i32) -> std::sync::Arc<BTreeSet<Spot>> {
        if let Some(kept) = self.reach.borrow().levels.get(&z) {
            return std::sync::Arc::clone(kept);
        }
        // What an earlier tick worked out of the very same ground is this
        // tick's (D-456): on a wide map the flood over all the floor known
        // was a tenth of the architect's time, each tick.
        let kept = self
            .reach_same()
            .then(|| REACHED.with(self.lineage, |kept| kept.levels.get(&z).cloned()))
            .flatten();
        if let Some(kept) = kept {
            self.keep_reach(z, &kept);
            return kept;
        }
        let home = self.table.2;
        let passable =
            |at: Spot| self.floor(at) || (self.marked.contains(&at) && self.rock.contains(&at));
        let flood = |roots: Vec<Spot>| {
            let mut seen: BTreeSet<Spot> = roots.into_iter().filter(|&at| passable(at)).collect();
            let mut queue: VecDeque<Spot> = seen.iter().copied().collect();
            while let Some(at) = queue.pop_front() {
                for next in around(at) {
                    if passable(next) && seen.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
            seen
        };
        let reached = if z == home {
            flood(around(self.table).to_vec())
        } else {
            // The level the way comes from, and the stairs' tops on the
            // upper of the two.
            let from_z = if z > home {
                z.saturating_sub(1)
            } else {
                z.saturating_add(1)
            };
            let top = z.min(from_z);
            // Worked out from the home level out, so that none is asked
            // for deeper than the way goes.
            let mut level = home;
            let mut from = self.reached_kept(home);
            while level != from_z && !from.is_empty() {
                level = if from_z > level {
                    level.saturating_add(1)
                } else {
                    level.saturating_sub(1)
                };
                from = self.reached_kept(level);
            }
            if from.is_empty() {
                BTreeSet::new()
            } else {
                let joined = |at: Spot| {
                    from.contains(&at) || around(at).iter().any(|side| from.contains(side))
                };
                flood(
                    self.stairs
                        .iter()
                        .filter(|&&(x, y, at)| at == top && joined((x, y, from_z)))
                        .map(|&(x, y, _)| (x, y, z))
                        .collect(),
                )
            }
        };
        let reached = std::sync::Arc::new(reached);
        self.keep_reach(z, &reached);
        reached
    }

    /// Keeps level `z`'s reach for this survey, and for the ticks after
    /// while the ground is the same.
    fn keep_reach(&self, z: i32, reached: &std::sync::Arc<BTreeSet<Spot>>) {
        let kept = || std::sync::Arc::clone(reached);
        self.reach.borrow_mut().levels.insert(z, kept());
        if self.lineage != 0 {
            REACHED.with(self.lineage, |of_world| of_world.levels.insert(z, kept()));
        }
    }

    /// Whether the reach kept for this world was worked out of the ground
    /// as this survey has it: asked once a survey, and what was kept of
    /// another ground let go.
    fn reach_same(&self) -> bool {
        if let Some(same) = self.reach.borrow().same {
            return same;
        }
        let same = self.lineage != 0
            && REACHED.with(self.lineage, |kept| {
                let same = kept.of.as_ref().is_some_and(|of| of.is(self));
                if !same {
                    (kept.of, kept.levels) = (Some(ReachOf::of(self)), BTreeMap::new());
                }
                same
            });
        self.reach.borrow_mut().same = Some(same);
        same
    }

    /// [`Survey::corridor`] on level `z`.
    fn corridor_on(&self, z: i32) -> Option<Vec<(u32, u32, Spot)>> {
        let starts: Vec<Spot> = self.reached(z).into_iter().collect();
        let mut came: BTreeMap<Spot, Spot> = starts.iter().map(|&at| (at, at)).collect();
        let mut queue: VecDeque<Spot> = starts.into_iter().collect();
        let found = loop {
            let at = queue.pop_front()?;
            if self.ore.contains(&at) && self.unmarked_rock(at) {
                break at;
            }
            for next in around(at) {
                if self.unmarked_rock(next) && !came.contains_key(&next) {
                    came.insert(next, at);
                    queue.push_back(next);
                }
            }
        };
        let mut marks = BTreeSet::new();
        let mut at = found;
        while self.unmarked_rock(at) && marks.insert(at) {
            at = came.get(&at).copied().unwrap_or(at);
        }
        // The vein it reaches, all of it.
        let mut vein = vec![found];
        while let Some(at) = vein.pop() {
            for next in around(at) {
                if self.ore.contains(&next) && self.unmarked_rock(next) && marks.insert(next) {
                    vein.push(next);
                }
            }
        }
        Some(marks.into_iter().map(|at| (DIG_MARK, 0, at)).collect())
    }

    /// The plan's next step: a bed's place while the colony is short of
    /// beds; then ore first (D-151): while little rock is marked to dig,
    /// a corridor to ore; a way to the nearest level with ore not yet
    /// reached, once the mason's store has the blocks it takes, two for a
    /// stair down and four up, with a stool; a workshop's site while it
    /// lacks one it has blocks for, a room where there is no place for
    /// either, a stockpile while it has none; or else, with nothing marked
    /// to dig, a room by the deepest stair's foot, whose stone makes more
    /// blocks and keeps the miners busy.
    pub fn next(&self) -> Step {
        // A dwarf shut in from water and the stairs first, whatever else
        // (D-385).
        if let Some(marks) = self.shut_in() {
            return Step::Marks(marks);
        }
        if self.weigh {
            return self.weighed();
        }
        // The beds on the level the plan is drawn on, or the table (D-297).
        let anchor = self
            .beds
            .iter()
            .copied()
            .find(|&(_, _, z)| z == self.table.2)
            .unwrap_or(self.table);
        // A well, while the pools run low, once the mason's store has the
        // blocks for it (D-153), and what leads water to it (D-503).
        let led = self.well(anchor).pop().map(|offer| offer.step);
        if let Some(Step::Marks(marks)) = led
            && self.blocks >= self.price(&marks).blocks
        {
            return Step::Marks(marks);
        }
        let bed = || {
            let spot = self
                .nearest(anchor)
                .find(|&at| self.free(at) && self.bed_apart(at));
            spot.map(|at| vec![(BED_MARK, 0, at)])
                .or_else(|| self.room(anchor))
        };
        // Of the middles of bays of free floor three by three, the one
        // that spares the most walk (D-245, D-292); a room dug for one
        // where there is none.
        // Below the surface where the dwarves walk most, once they walk
        // there; till then by the drafting table (D-296).
        let site_anchor = self.traffic().1.unwrap_or(self.table);
        let site = |number: u32| {
            let spot = self.busiest(
                self.nearest(site_anchor)
                    .filter(|&at| square(at, 1).all(|tile| self.free(tile))),
            );
            spot.map(|at| vec![(SITE_MARK, number, at)])
                .or_else(|| self.room_for_bay(site_anchor))
        };
        // A stockpile, the nine free tiles nearest the drafting table
        // (D-128).
        let pile = || {
            let tiles: Vec<(u32, u32, Spot)> = self
                .nearest(self.table)
                .filter(|&at| self.free(at))
                .take(9)
                .map(|at| (PILE_MARK, 0, at))
                .collect();
            (!tiles.is_empty()).then_some(tiles)
        };
        if let Some(marks) = self.short_of_beds.then(bed).flatten() {
            return Step::Marks(marks);
        }
        // A supply where it spares the needs remembered below more walk
        // than it takes to stock: it takes no blocks (D-235, D-246).
        if let Some(marks) = self.supply() {
            return Step::Marks(marks);
        }
        // A workshop waiting for a bay, new or following the dwarves down,
        // has the room for it dug before another corridor to ore: the
        // corridors, marked whenever little was, kept as much marked as
        // ever, and the room waited for ever (D-306).
        let only_room = |marks: Vec<(u32, u32, Spot)>| {
            marks
                .iter()
                .all(|&(kind, _, _)| kind == DIG_MARK)
                .then_some(marks)
        };
        if let Some(marks) = (self.to_dig < self.dig_low())
            .then(|| {
                self.to_build
                    .and_then(site)
                    .and_then(only_room)
                    .or_else(|| self.expand().and_then(only_room))
            })
            .flatten()
        {
            return Step::Marks(marks);
        }
        // Ore first (D-151): a corridor to the nearest, along a level the
        // colony reaches, while little is marked to dig.
        if let Some(marks) = (self.to_dig < self.dig_low())
            .then(|| self.corridor().or_else(|| self.prospect()))
            .flatten()
        {
            return Step::Marks(marks);
        }
        // And down: the way to the nearest level with ore it does not yet
        // reach, opened as soon as the mason's store has the blocks, so
        // that the colony goes on down while it digs along; before
        // another workshop, whose blocks its stair would take (D-150,
        // D-151).
        let takes = |z: i32| {
            if z > 0 {
                self.economy.stair_blocks
            } else {
                self.economy.stair_blocks.saturating_mul(2)
            }
        };
        let way = self
            .unreached()
            .filter(|&z| self.blocks >= takes(z) && self.opening != Some(z));
        if let Some(z) = way {
            return Step::Open(z);
        }
        // Another stair, where the traffic between two levels would be
        // spared more walk than it costs (D-276).
        if let Some(marks) = self.second_stair() {
            return Step::Marks(marks);
        }
        let placed = self
            .to_build
            .and_then(site)
            .or_else(|| (!self.piled).then(pile).flatten());
        if let Some(marks) = placed {
            return Step::Marks(marks);
        }
        // A bedroom, while there are fewer rooms than grown dwarves, on
        // the first level (D-168), or else dug on a level below (D-199):
        // dug into rock on the first, or where the miners work below
        // before one walled on open ground, whose walls take four times
        // the blocks (D-222).
        // The first level: the drafting table's (D-297).
        let first = (anchor.0, anchor.1, self.table.2);
        if let Some(marks) = self
            .short_of_rooms
            .then(|| {
                self.bedroom(first)
                    .or_else(|| self.bedroom_at_face())
                    .or_else(|| self.built_bedroom(first))
                    .or_else(|| {
                        // Only with no place left for one on the first:
                        // with a place and too few blocks, it waits for
                        // them, as before (D-191).
                        self.built_bedroom_place(first)
                            .is_none()
                            .then(|| self.bedroom_below())
                            .flatten()
                    })
            })
            .flatten()
        {
            return Step::Marks(marks);
        }
        // Where the dwarves now walk most, the colony's workshops follow
        // (D-296): one of two of a number taken apart, then another built
        // below.
        if let Some(marks) = self.take_apart().or_else(|| self.expand()) {
            return Step::Marks(marks);
        }
        if self.to_dig == 0 {
            // Dug for its stone, on the deepest level reached, by the foot
            // of its stair, where there is rock to spare (D-150).
            let foot = self
                .stairs
                .iter()
                .max_by_key(|&&(_, _, z)| z)
                .map(|&(x, y, z)| (x, y, z.saturating_add(1)));
            let room = foot
                .and_then(|foot| self.room(foot))
                .or_else(|| self.room(self.table));
            if let Some(marks) = room {
                return Step::Marks(marks);
            }
        }
        REST
    }
}

/// A draft's marks as the plan spawns them: each a Draft of `set`.
fn drafts_of(set: u32, marks: &[(u32, u32, Spot)]) -> Vec<PluginCommand> {
    marks
        .iter()
        .enumerate()
        .map(|(index, &(kind, what, (x, y, z)))| {
            PluginCommand::Spawn(vec![(
                PlanWrites::draft,
                Draft {
                    set,
                    index: u32::try_from(index).unwrap_or(u32::MAX),
                    kind,
                    what,
                    x,
                    y,
                    z,
                }
                .to_words(),
            )])
        })
        .collect()
}

/// Marks as the plan sets them down.
fn marks_of(marks: Vec<(u32, u32, Spot)>) -> impl Iterator<Item = PluginCommand> {
    marks_for(marks, None)
}

/// Marks as the plan sets them down, `owner`'s own if one drew them for
/// itself (D-504).
fn marks_for(
    marks: Vec<(u32, u32, Spot)>,
    owner: Option<Entity>,
) -> impl Iterator<Item = PluginCommand> {
    marks.into_iter().map(move |(kind, what, (x, y, z))| {
        let position = Position {
            z,
            ..Position::at(x, y)
        };
        let parts = [
            (PlanWrites::mark, Mark { kind, what }.to_words()),
            (PlanWrites::tile, Tile { x, y, z }.to_words()),
            (PlanWrites::position, position.to_words()),
        ];
        let owned = owner.map(|by| (PlanWrites::owner, Owner { by }.to_words()));
        PluginCommand::Spawn(parts.into_iter().chain(owned).collect())
    })
}

/// A tick of the architect's sweep of its options (D-412): a spell of
/// drafting done, the step its last whole sweep chose set down, if it
/// still may be, its marks where none stands since nor anything solid,
/// rock still where it digs, the torches the colony lacks (D-483) and a
/// room's walls to smooth (D-485) drawn in with it; then a piece of its options weighed against
/// the best so far, as [`Survey::weighed`] weighs them all: a must-have
/// first, the cheapest, else the most worth for its work; and its sweep
/// ended, the best of it chosen; a spell done, it waits for that, and
/// drafted nothing if nothing is worth its price. A dwarf shut in is let
/// out at once, as before all else (D-385). It wants drafting while it
/// has a step chosen.
fn sweep(
    plan: &mut Plan,
    survey: &Survey,
    drafted: &[(u32, Draft)],
    done: bool,
    generations: &[u32],
) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    let of_set = |set: u32| {
        let mut marks: Vec<&(u32, Draft)> = drafted
            .iter()
            .filter(|(_, draft)| draft.set == set)
            .collect();
        marks.sort_by_key(|(_, draft)| draft.index);
        marks
    };
    let rub_out = |set: u32| -> Vec<PluginCommand> {
        of_set(set)
            .into_iter()
            .map(|&(slot, _)| PluginCommand::Despawn(entity(generations, slot)))
            .collect()
    };
    let shut = survey.shut_in();
    let mut restart = false;
    if done {
        if let Some(marks) = shut.clone() {
            commands.extend(marks_of(marks));
            plan.progress = 0;
            restart = true;
        } else if plan.chosen == 2 {
            (plan.open, plan.toward) = (true, plan.chosen_z);
            plan.progress = 0;
            restart = true;
        } else if plan.chosen == 1 {
            let marks: Vec<(u32, u32, Spot)> = of_set(1)
                .into_iter()
                .map(|(_, draft)| (draft.kind, draft.what, (draft.x, draft.y, draft.z)))
                .collect();
            let still = marks.iter().all(|&(kind, _, at)| {
                !survey.marked.contains(&at)
                    // A drain is bored in a pool's bed (D-497).
                    && (!survey.solid.contains(&at) || kind == DRAIN_MARK)
                    && (kind != DIG_MARK || survey.rock.contains(&at))
            });
            commands.extend(rub_out(1));
            if still {
                // And the torches the colony lacks drawn in with it (D-483).
                // And a room's walls to smooth (D-485).
                let mut with = survey.torches_with(&marks);
                with.extend(survey.walls_with(&marks));
                // And another way through where the dwarves throng (D-494).
                with.extend(survey.ways_with(&marks));
                // And what furnishes where they live and pass (D-498).
                with.extend(survey.furnished_with(&[&marks[..], &with[..]].concat()));
                // And a bed in the noise moved to where it is calm (D-502).
                with.extend(survey.beds_with(&[&marks[..], &with[..]].concat()));
                commands.extend(marks_of(with));
                commands.extend(marks_of(marks));
                plan.progress = 0;
                restart = true;
            }
        }
        // Nothing chosen yet, it waits for the sweep it is at to end.
        plan.chosen = 0;
    }
    if restart {
        // What it weighed is of the colony before these marks.
        commands.extend(rub_out(0));
        (plan.kind, plan.part) = (0, 0);
        plan.order = 0;
        plan.short = 0;
        plan.best = 0;
        plan.wants = false;
        return commands;
    }
    // A piece of the sweep.
    let mut short = u64::from(plan.short);
    let options = survey.piece(plan.kind, plan.part, &mut short);
    plan.short = u32::try_from(short).unwrap_or(u32::MAX);
    let mut found: Option<Step> = None;
    for (offer, price) in options {
        let order = plan.order;
        plan.order = plan.order.saturating_add(1);
        let work = u32::try_from(price.work).unwrap_or(u32::MAX);
        let gain = u32::try_from(
            offer
                .worth
                .saturating_sub(price.work)
                .saturating_mul(1000)
                .checked_div(price.work.max(1))
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX);
        let better = if offer.must {
            plan.best != 1 || (work, order) < (plan.best_work, plan.best_order)
        } else {
            offer.worth > price.work
                && (plan.best == 0 || (plan.best == 2 && gain > plan.best_gain))
        };
        if better {
            plan.best = if offer.must { 1 } else { 2 };
            (plan.best_work, plan.best_gain, plan.best_order) = (work, gain, order);
            (plan.best_open, plan.best_z) = match offer.step {
                Step::Open(z) => (true, z),
                Step::Marks(_) => (false, 0),
            };
            found = Some(offer.step);
        }
    }
    plan.part = plan.part.saturating_add(1);
    if plan.part >= survey.parts(plan.kind) {
        plan.kind = plan.kind.saturating_add(1);
        plan.part = 0;
    }
    let ended = plan.kind >= Survey::kinds();
    // The best of the sweep so far drawn, of the whole sweep once it
    // ends, set 1, in place of the step chosen before.
    if found.is_some() {
        commands.extend(rub_out(0));
    }
    if let Some(Step::Marks(marks)) = &found {
        commands.extend(drafts_of(u32::from(ended), marks));
    }
    if ended {
        commands.extend(rub_out(1));
        // The best found in an earlier piece, its drafts the step chosen.
        commands.extend(
            of_set(0)
                .into_iter()
                .filter(|_| found.is_none())
                .map(|&(slot, draft)| PluginCommand::Insert {
                    entity: entity(generations, slot),
                    write: PlanWrites::draft,
                    value: Draft { set: 1, ..draft }.to_words(),
                }),
        );
        plan.chosen = match plan.best {
            0 => 0,
            _ if plan.best_open => 2,
            _ => 1,
        };
        plan.chosen_z = plan.best_z;
        // A spell done and nothing worth its price: it drafted nothing.
        if done && plan.chosen == 0 {
            plan.progress = 0;
        }
        (plan.kind, plan.part) = (0, 0);
        plan.order = 0;
        plan.short = 0;
        plan.best = 0;
    }
    plan.wants = plan.chosen != 0 || shut.is_some();
    commands
}

/// The rock near the colony, kept from tick to tick for each world while
/// the chunks it is read from are the same (D-452).
#[derive(Default)]
struct KeptRock {
    key: u64,
    rock: Option<std::sync::Arc<TileSet>>,
}

/// The floor the colony reaches on each level, as a survey has worked
/// it out so far, and whether what was kept for its world is of the
/// same ground, once asked.
#[derive(Default)]
pub struct Reached {
    same: Option<bool>,
    levels: BTreeMap<i32, std::sync::Arc<BTreeSet<Spot>>>,
}

/// All that the floor the colony reaches is worked out of: the map's
/// size, the drafting table, the rock, the air, the solid things, what
/// is known, the rock marked to dig and the stairs.
#[derive(PartialEq, Eq)]
struct ReachOf {
    size: (i32, i32),
    table: Spot,
    rock: TileSet,
    air: BTreeSet<Spot>,
    solid: BTreeSet<Spot>,
    known: Option<BTreeSet<Spot>>,
    marked: BTreeSet<Spot>,
    stairs: BTreeSet<Spot>,
}

impl ReachOf {
    /// What `survey`'s reach is worked out of.
    fn of(survey: &Survey) -> Self {
        Self {
            size: (survey.width, survey.height),
            table: survey.table,
            rock: survey.rock.clone(),
            air: survey.air.clone(),
            solid: survey.solid.clone(),
            known: survey.known.clone(),
            marked: survey.marked.clone(),
            stairs: survey.stairs.clone(),
        }
    }

    /// Whether `survey`'s reach is worked out of the very same.
    fn is(&self, survey: &Survey) -> bool {
        self.size == (survey.width, survey.height)
            && self.table == survey.table
            && self.rock == survey.rock
            && self.air == survey.air
            && self.solid == survey.solid
            && self.known == survey.known
            && self.marked == survey.marked
            && self.stairs == survey.stairs
    }
}

/// The reach kept from tick to tick for a world (D-456), with what it
/// was worked out of.
#[derive(Default)]
struct KeptReached {
    of: Option<ReachOf>,
    levels: BTreeMap<i32, std::sync::Arc<BTreeSet<Spot>>>,
}

/// The reach the architect keeps between ticks, for each world.
static REACHED: antwika_abi::kernel::Memo<KeptReached> = antwika_abi::kernel::Memo::new();

/// What the ways are worked out of: the map's size, the rock, the air,
/// the solid things and the stairs.
type WaysOf = (
    (i32, i32),
    TileSet,
    BTreeSet<Spot>,
    BTreeSet<Spot>,
    BTreeSet<Spot>,
);

/// The ways the architect keeps between ticks, for each world (D-456),
/// with what they were worked out of.
static WAYS: antwika_abi::kernel::Memo<Option<(WaysOf, std::sync::Arc<maps::Ways>)>> =
    antwika_abi::kernel::Memo::new();

/// The rock the architect keeps between ticks, for each world.
static ROCKS: antwika_abi::kernel::Memo<KeptRock> = antwika_abi::kernel::Memo::new();

impl CpuKernel for Planner {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PlanReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        // How many levels' climb a bed is worth to a dwarf at most, its
        // `comfort` in the walk of `distance` a tile and the climb a level
        // (D-230, D-233).
        let climb: i32 = tuned(kernel, "climb")?;
        let reach = u32::try_from(
            tuned::<i32>(kernel, "comfort")?
                .checked_div(climb.saturating_mul(tuned(kernel, "distance")?))
                .unwrap_or(0),
        )
        .unwrap_or(0);
        // What the plan weighs places by (D-245).
        let weights = Weights {
            trips: tuned(kernel, "trips")?,
        };
        // Whether the architect weighs its options, and the settings it
        // prices them by (D-332).
        let weigh = tuned::<u32>(kernel, "weigh")? != 0;
        let look_every =
            tuned::<u64>(kernel, if weigh { "look_slowly" } else { "look_every" })?.max(1);
        let (payday, build_share): (u32, u32) =
            (tuned(kernel, "payday")?, tuned(kernel, "build_share")?);
        // How busy a workshop is, worked by the maps' memory of it (D-407):
        // busy, at work there `busy_share` thousandths of `fade_every`
        // ticks' worth or more.
        let (fade_every, busy_share): (u64, u64) =
            (tuned(kernel, "fade_every")?, tuned(kernel, "busy_share")?);
        let economy = Economy {
            horizon: tuned(kernel, "horizon")?,
            dig: tuned(kernel, "dig")?,
            build: tuned(kernel, "build_work")?,
            climb: tuned(kernel, "climb")?,
            stair_work: tuned(kernel, "stair_work")?,
            stair_blocks: tuned(kernel, "stair_blocks")?,
            dig_low: tuned(kernel, "dig_low")?,
            draft_work: tuned(kernel, "draft_work")?,
            room: tuned(kernel, "room")?,
            // The rock the colony has mined, and the ore of it (D-395).
            rock_dug: entries(reading.colony)
                .next()
                .map_or(0, |(_, words)| u64::from(Colony::read(words).mined)),
            ore_dug: entries(reading.colony)
                .next()
                .map_or(0, |(_, words)| u64::from(Colony::read(words).gold)),
            coin: tuned(kernel, "coin")?,
            home_mood: tuned(kernel, "home_mood")?,
            finish_mood: tuned(kernel, "finish_mood")?,
            seen: tuned(kernel, "seen")?,
            clean_mood: tuned(kernel, "clean_mood")?,
            ore: tuned(kernel, "ore")?,
            ore_lacked: tuned(kernel, "ore_lacked")?,
            stone: tuned(kernel, "stone")?,
            anchors: tuned(kernel, "anchors")?,
            stone_odds: tuned(kernel, "stone_odds")?,
            seeds: tuned(kernel, "seeds")?,
            floor: tuned(kernel, "floor")?,
            kin: tuned(kernel, "kin_bay")?,
            crowd: tuned(kernel, "crowd_bay")?,
            zone_apart: tuned(kernel, "zone_apart")?,
            home_depth: tuned(kernel, "home_depth")?,
            throng: tuned(kernel, "throng_bay")?,
            torch_apart: tuned(kernel, "torch_apart")?,
            well_apart: tuned(kernel, "well_apart")?,
            ward_each: tuned(kernel, "ward_each")?,
            district: tuned(kernel, "district")?,
            din_most: tuned(kernel, "din_most")?,
            calm_mood: tuned(kernel, "calm_mood")?,
            bed_apart: tuned(kernel, "bed_apart")?,
            light_mood: tuned(kernel, "light_mood")?,
            torch_light: tuned(kernel, "torch_light")?,
            torch_due: tuned(kernel, "torch_due")?,
            fade_every: tuned(kernel, "fade_every")?,
            litter: tuned(kernel, "litter_bay")?,
            zone: tuned(kernel, "zone_bay")?,
            loud_apart: tuned(kernel, "loud_apart")?,
            loud: tuned(kernel, "loud_bed")?,
            order: tuned(kernel, "order")?,
            frame: tuned(kernel, "frame")?,
            home_far: tuned(kernel, "home_far")?,
            balance: tuned(kernel, "balance")?,
            widen: tuned(kernel, "widen")?,
            short_most: tuned(kernel, "short_most")?,
            short_walk: tuned(kernel, "short_walk")?,
            short_least: tuned(kernel, "short_least")?,
            ..Economy::default()
        };
        let lineage = kernel.lineage();
        let seed = kernel.seed();
        let generations = kernel.generations();
        let tick = kernel.tick();
        // How often the colony is due a level deeper, the coins it wants for
        // each dwarf before it can do without a mint, and the lumps of an
        // ore it is to have by it (D-492).
        let deeper_every = tuned::<u64>(kernel, "deeper_every")?;
        let (coins_each, ore_kept): (u32, u32) =
            (tuned(kernel, "coins_each")?, tuned(kernel, "ore_kept")?);
        // How many things of a sort with nowhere to go want a stockpile of
        // their own (D-493).
        let pile_from: usize = tuned(kernel, "pile_from")?;
        let store_each: usize = tuned(kernel, "store_each")?;
        // How the architect furnishes (D-498).
        let furniture = furnish::Furniture {
            seat_each: tuned(kernel, "seat_each")?,
            fit_each: tuned(kernel, "fit_each")?,
            apart: tuned(kernel, "decor_apart")?,
            seat_mood: tuned(kernel, "seat_mood")?,
            chest_mood: tuned(kernel, "chest_mood")?,
            fit_work: tuned(kernel, "fit_work")?,
            ..furnish::Furniture::default()
        };
        let water = waterworks::Waterworks {
            pipe_most: tuned(kernel, "pipe_most")?,
            ..waterworks::Waterworks::default()
        };
        let well_each = tuned::<usize>(kernel, "well_each")?;
        let ward_reach: u32 = tuned(kernel, "ward_reach")?;
        // How grown and old a colony is that minds its living quarters, and what
        // moving one thing is worth it for each dwarf and year (D-665); and how
        // crowded a tile is that crops keep off (D-664).
        let (tidy_from, tidy_after): (usize, u64) =
            (tuned(kernel, "tidy_from")?, tuned(kernel, "tidy_after")?);
        let (tidy_worth, year): (u64, u64) = (
            tuned(kernel, "tidy_worth")?,
            tuned::<u64>(kernel, "year")?.max(1),
        );
        let crop_busy: u64 = tuned(kernel, "crop_busy")?;
        let farm = farm::Farm {
            each: tuned(kernel, "farm_each")?,
            worth: tuned(kernel, "farm_worth")?,
            apart: tuned(kernel, "waste_apart")?,
            off: tuned(kernel, "crop_off")?,
            off_busy: tuned(kernel, "crop_off_busy")?,
            ..farm::Farm::default()
        };
        let props = props::Props {
            from: tuned(kernel, "prop_from")?,
            worth: tuned(kernel, "prop_worth")?,
            ..props::Props::default()
        };
        let whims = whim::Whims {
            content: tuned(kernel, "whim_content")?,
            reach: tuned(kernel, "whim_reach")?,
            shop: tuned(kernel, "whim_shop")?,
            crop: tuned(kernel, "whim_crop")?,
        };
        let whim_every = tuned::<u64>(kernel, "whim_every")?.max(1);
        let whim_lasts: u32 = tuned(kernel, "whim_lasts")?;
        let refit_every = tuned::<u64>(kernel, "refit_every")?.max(1);
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let place_of = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let crops: BTreeSet<u32> = entries(reading.sprouts)
            .filter_map(|(kind, _)| reading.kind.get(kind).map(Kind::read))
            .map(|kind| kind.number)
            .filter(|&kind| catalogue.food(kind).is_some())
            .collect();
        // The sort waste is of, one more than its number, as a stockpile is
        // kept for it (D-512).
        let waste_sort = entries(reading.kind)
            .find(|(_, words)| Kind::read(words).number == content::kinds::FOOD_SCRAPS)
            .and_then(|(slot, _)| reading.sort.get(slot))
            .map_or(u32::MAX, |words| Sort::read(words).number.saturating_add(1));
        // The living dwarves, and whether its architect drafts.
        let alive = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let living: Vec<u32> = entries(reading.dwarf)
            .map(|(slot, _)| slot)
            .filter(|&slot| reading.species.get(slot).is_none() && alive.lives(slot))
            .collect();
        let architects: Vec<u32> = living
            .iter()
            .copied()
            .filter(|&slot| {
                reading.role.get(slot).is_some_and(|words| {
                    colony_core::trades::holds(Role::read(words).held, roles::ARCHITECT)
                })
            })
            .collect();
        // The drafting a tick, the more the more dwarves (D-427).
        let pace = u32::try_from(living.len())
            .unwrap_or(u32::MAX)
            .checked_div(tuned::<u32>(kernel, "draft_crowd")?.max(1))
            .unwrap_or(0)
            .saturating_add(1);
        let drafting = architects.iter().any(|&slot| {
            reading
                .dwarf
                .get(slot)
                .map(Mind::read)
                .is_some_and(|dwarf| dwarf.task == DRAFT && dwarf.working)
        });
        let workshops: BTreeMap<u32, (u32, Spot)> = entries(reading.workshop)
            .filter_map(|(slot, words)| {
                Some((Workshop::read(words).number, (slot, place_of(slot)?)))
            })
            .collect();
        // Every workshop, two of one number among them while one is moved
        // (D-296).
        let shops: Vec<(u32, Spot)> = entries(reading.workshop)
            .filter_map(|(slot, words)| Some((Workshop::read(words).number, place_of(slot)?)))
            .collect();
        // The deepest drafting table, while another above it is taken
        // apart (D-426).
        let table = shops
            .iter()
            .filter(|&&(number, _)| number == DRAFTING_TABLE)
            .map(|&(_, at)| at)
            .max_by_key(|&(x, y, z)| (z, std::cmp::Reverse((y, x))));
        let stairs: BTreeSet<Spot> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&slot| place_of(slot))
            .collect();
        let sky = tuned::<i32>(kernel, "sky")? != 0;
        let stands = table;
        let active = !architects.is_empty() && stands.is_some();
        // The colony as the architect surveys it, and the marks done with,
        // looked at only when it looks.
        let survey_now = || {
            // The ground of every level.
            let spots = |bits: Vec<(u32, (i32, i32, i32))>| -> BTreeSet<Spot> {
                bits.into_iter().map(|(_, at)| at).collect()
            };
            // Only the levels the colony stands on, and those next to
            // them, to dig to (D-150): the first, those a stair or a hole
            // joins to one above, and one either side of each.
            let near: Vec<i32> = reached_levels(&stairs, reading.air)
                .into_iter()
                .flat_map(|z| [z.saturating_sub(1), z, z.saturating_add(1)])
                .collect::<BTreeSet<i32>>()
                .into_iter()
                .collect();
            // Kept from tick to tick while the chunks it is read from are
            // as they were (D-452), as `tasks` keeps its reach (D-371):
            // read anew, a crowd's cave cost a third of the survey.
            let chunks_near: Vec<(u32, &[u32])> = on_levels(reading.chunk, &near).collect();
            let key = {
                use std::hash::{Hash, Hasher};
                let mut hash = colony_core::keyhash::KeyHasher::default();
                chunks_near.hash(&mut hash);
                hash.finish()
            };
            let kept = ROCKS.with(lineage, |kept| {
                (kept.key == key).then(|| kept.rock.clone()).flatten()
            });
            let rock = kept.unwrap_or_else(|| {
                let rock: TileSet = bits_in(chunks_near.iter().copied(), 4)
                    .into_iter()
                    .map(|(_, at)| at)
                    .collect();
                let rock = std::sync::Arc::new(rock);
                ROCKS.with(lineage, |kept| {
                    (kept.key, kept.rock) = (key, Some(std::sync::Arc::clone(&rock)));
                });
                rock
            });
            let rock = TileSet::clone(&rock);
            // Only the ore the colony has seen is sought (D-293).
            let known = spots(bits_in(on_levels(reading.known, &near), 3));
            // Under the open sky the plan is drawn from the foot of the
            // stair down to where the colony is to live, as soon as it
            // has seen one, though the table still stands above (D-467).
            let table = stands
                .filter(|_| sky)
                .and_then(|table| {
                    seat(table, &stairs, economy.home_depth, |at| known.contains(&at))
                })
                .or(stands);
            // The level the plan is drawn on, the drafting table's: the
            // first level till it moves down (D-297).
            let home = table.map_or(0, |(_, _, z)| z);
            // Living below a surface under the open sky (D-463): the beds
            // left up there are no beds to count on.
            let living_below = home > 0 && sky;
            let settling = sky && home < economy.home_depth;
            let ore: BTreeSet<Spot> = spots(bits_in(on_levels(reading.lode, &near), 3))
                .intersection(&known)
                .copied()
                .collect();
            let air = spots(bits_in(on_levels(reading.air, &near), 3));
            let solid: BTreeSet<Spot> = reading
                .solid
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // The beds: those built, then those set down; and how many there
            // are, carried too.
            let bed_kind = |item: u32| {
                catalogue
                    .kind(item)
                    .and_then(|kind| catalogue.entity(kind))
                    .is_some_and(|slot| reading.bed.get(slot).is_some())
            };
            let made_beds: Vec<u32> = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&item| bed_kind(item))
                .collect();
            // The colony's coffers (D-459).
            let vaults: BTreeSet<Spot> = reading
                .coffer
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // A hospital bed none sleeps in (D-428).
            let wards: Vec<Spot> = reading
                .hospital
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            let beds: Vec<Spot> = reading
                .bed
                .slots
                .iter()
                .filter(|&&slot| reading.hospital.get(slot).is_none())
                .filter_map(|&slot| place_of(slot))
                .chain(
                    made_beds
                        .iter()
                        .filter(|&&item| links.of(item).is_some_and(|link| link.how == LOOSE))
                        .filter_map(|&item| place_of(item)),
                )
                .collect();
            let roofed = |at: &&Spot| !living_below || at.2 > 0;
            let all_beds = beds.iter().filter(roofed).count().saturating_add(
                made_beds
                    .iter()
                    .filter(|&&item| links.of(item).is_some_and(|link| link.how != LOOSE))
                    .count(),
            );
            // The marks, and those done with.
            // The pools, and whether those on the surface hold less than
            // half what they could (D-153).
            // The doors built (D-168), and the walls (D-172).
            let doors: BTreeSet<Spot> = reading
                .door
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            let walls: BTreeSet<Spot> = reading
                .wall
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // The floors laid (D-333): slabs of stone lying loose.
            let paved: BTreeSet<Spot> = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&thing| catalogue.kind(thing) == Some(content::kinds::STONE_FLOOR))
                .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                .filter_map(&place_of)
                .collect();
            let pools: BTreeSet<Spot> = reading
                .pool
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // The torches set (D-427).
            let torches: BTreeSet<Spot> = reading
                .torch
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // Clean water: the wells' (D-322). Nature's pools are poor
            // drink, so that with no well, or the wells low, one is built.
            let (held, could) = reading
                .pool
                .slots
                .iter()
                .copied()
                .filter(|&slot| {
                    reading
                        .pool
                        .get(slot)
                        .is_some_and(|words| Pool::read(words).clean)
                })
                .filter(|&slot| place_of(slot).is_some_and(|(_, _, z)| z == home))
                .filter_map(|slot| reading.water.get(slot).map(Water::read))
                .fold((0_u64, 0_u64), |(held, could), water| {
                    (
                        held.saturating_add(u64::from(water.amount)),
                        could.saturating_add(u64::from(water.most)),
                    )
                });
            let wells_here = entries(reading.pool)
                .filter(|(_, words)| Pool::read(words).clean)
                .filter_map(|(slot, _)| place_of(slot))
                .filter(|at| at.2 == home)
                .count();
            let low = could == 0 || held.saturating_mul(2) < could;
            let marks: Vec<(u32, Mark, Spot)> = entries(reading.mark)
                .filter_map(|(slot, words)| Some((slot, Mark::read(words), place_of(slot)?)))
                .collect();
            // A stockpile on the level the plan is drawn on: those on others
            // rubbed out, what lies on them a load to haul there (D-297).
            let piled_home = marks
                .iter()
                .any(|&(_, mark, (_, _, z))| mark.kind == PILE_MARK && z == home);
            // The rock smoothed (D-465): what it is seen as, lying on it.
            let smoothed: BTreeSet<Spot> = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&thing| catalogue.kind(thing) == Some(content::kinds::SMOOTHED_WALL))
                .filter_map(&place_of)
                .collect();
            // The furniture put where it is, and the drains bored.
            let fitted = colony_core::fittings::fitted(reading.fitted, reading.tile, &links);
            let fitting_of = |kind: u32| {
                let kind = catalogue.entity(kind)?;
                Some(Fits::read(reading.fits.get(kind)?).fitting)
            };
            let drained: BTreeSet<Spot> = reading
                .drain
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            // And what leads water (D-503).
            let placed = |column: ColumnRef<'_>| -> BTreeSet<Spot> {
                column
                    .slots
                    .iter()
                    .filter_map(|&slot| place_of(slot))
                    .collect()
            };
            let (pipes, valves, pumps) = (
                placed(reading.pipe),
                placed(reading.valve),
                placed(reading.pump),
            );
            let soils = placed(reading.soil);
            let refit = tick > 0 && tick.is_multiple_of(refit_every);
            let held_marks: BTreeSet<u32> = living
                .iter()
                .filter_map(|&slot| reading.dwarf.get(slot).map(Mind::read))
                .filter(|dwarf| dwarf.task == BUILD)
                .map(|dwarf| dwarf.aid.slot)
                .collect();
            // The colony's dead, not laid to rest yet (D-524), that anybody
            // alive knows of (D-532).
            let deaths: BTreeSet<u32> = entries(reading.loss)
                .map(|(_, words)| Loss::read(words))
                .filter(|loss| !loss.missing)
                .map(|loss| loss.of.slot)
                .collect();
            let unburied: Vec<Spot> = entries(reading.dwarf)
                .map(|(slot, _)| slot)
                .filter(|&slot| reading.species.get(slot).is_none())
                .filter(|&slot| reading.buried.get(slot).is_none() && !living.contains(&slot))
                .filter(|slot| deaths.contains(slot))
                .filter_map(|slot| reading.walker.get(slot).map(Walker::read))
                .map(|walker| (walker.x, walker.y, walker.z))
                .collect();
            // The ground about the hospital beds, built and marked, and the
            // bedrooms' floors, which no goods are kept on (D-653).
            let to_be = marks.iter().filter(|it| it.1.kind == HOSPITAL_MARK);
            let all_wards: Vec<Spot> = wards.iter().copied().chain(to_be.map(|it| it.2)).collect();
            let hospital = colony_core::district::round_beds(&all_wards, ward_reach);
            let floors: Vec<(i32, i32, i32, i32, i32)> = entries(reading.room)
                .map(|(_, words)| Room::read(words))
                .map(|room| (room.x0, room.y0, room.x1, room.y1, room.z))
                .collect();
            // And, once the colony is grown and old, its living quarters, but for
            // a stockpile with none of its sort anywhere else yet (D-665).
            let districts =
                std::sync::Arc::new(colony_core::district::Districts::of(reading.district));
            let late = living.len() >= tidy_from && tick >= tidy_after;
            let quarters =
                |at: Spot| late && districts.at(at) == Some(colony_core::district::LIVING);
            let piles = || marks.iter().filter(|(_, mark, _)| mark.kind == PILE_MARK);
            let kept_sorts: BTreeSet<u32> = piles()
                .filter(|&&(_, _, at)| at.2 == home && !quarters(at))
                .map(|(_, mark, _)| mark.what)
                .collect();
            let astray = piles()
                .filter(|&&(_, _, at)| at.2 == home && quarters(at))
                .map(|(_, mark, _)| mark.what)
                .find(|sort| !kept_sorts.contains(sort));
            let kept_clear = |at: Spot| hospital.contains(&at) || tidy::in_room(&floors, at);
            let done = |&(slot, mark, at): &(u32, Mark, Spot)| match mark.kind {
                // Only those left above (D-500): one below, by the workshops
                // (D-421), was rubbed out as it was marked, and marked again,
                // and the architect had no turn for a room.
                PILE_MARK => {
                    (piled_home && at.2 < home)
                        || kept_clear(at)
                        || (quarters(at) && kept_sorts.contains(&mark.what))
                }
                DIG_MARK => !rock.contains(&at),
                BED_MARK => beds.contains(&at),
                SITE_MARK => shops.iter().any(|&(_, built)| built == at),
                // Done once no workshop of its number stands there (D-296).
                APART_MARK => !shops
                    .iter()
                    .any(|&(number, built)| number == mark.what && built == at),
                WELL_MARK => pools.contains(&at),
                DOOR_MARK => doors.contains(&at),
                WALL_MARK => walls.contains(&at),
                FLOOR_MARK => paved.contains(&at),
                SMOOTH_MARK => smoothed.contains(&at),
                TORCH_MARK => torches.contains(&at),
                HOSPITAL_MARK => wards.contains(&at),
                COFFER_MARK => vaults.contains(&at),
                // Cut, or no more to be, as it would part the floor dug
                // round it since (D-497).
                CISTERN_MARK => {
                    let open = |(x, y): (i32, i32)| {
                        let tile = (x, y, at.2);
                        !rock.contains(&tile) && !solid.contains(&tile)
                    };
                    let floor = !rock.contains(&at);
                    pools.contains(&at)
                        || (floor && !colony_core::plan::leaves_joined(open, (at.0, at.1)))
                }
                // Bored, or with no pool to bore (D-497).
                DRAIN_MARK => drained.contains(&at) || !pools.contains(&at),
                // Laid, or no more to be, something solid come there
                // (D-503).
                PIPE_MARK => pipes.contains(&at) || solid.contains(&at),
                VALVE_MARK => valves.contains(&at) || solid.contains(&at),
                PUMP_MARK => pumps.contains(&at),
                // Sown, or something lying there (D-504).
                PLOT_MARK => soils.contains(&at) || solid.contains(&at),
                // Its cairn raised, or nobody left to lie there (D-524).
                GRAVE_MARK => solid.contains(&at) || unburied.is_empty(),
                // Furnished, or its thing not to be had any more, or after
                // `refit_every` ticks with nobody bringing it: another may
                // do (D-498).
                FIT_MARK => {
                    fitted.values().any(|&(fitting, there)| {
                        there == at && Some(fitting) == fitting_of(mark.what)
                    }) || (refit && !held_marks.contains(&slot))
                }
                // Done once what it was built at is gone (D-335).
                RAZE_MARK => match mark.what {
                    WALL_MARK => !walls.contains(&at),
                    DOOR_MARK => !doors.contains(&at),
                    BED_MARK => !beds.contains(&at),
                    PLOT_MARK => !soils.contains(&at),
                    _ => !paved.contains(&at),
                },
                STAIR_MARK => stairs.contains(&at),
                _ => false,
            };
            // What was to stand where a workshop's bay is now, and never can
            // (D-496): withdrawn. Before, a torch marked in a bay to come was
            // built at for ever.
            let done = |mark: &(u32, Mark, Spot)| {
                let stands = [
                    BED_MARK,
                    WELL_MARK,
                    DOOR_MARK,
                    WALL_MARK,
                    TORCH_MARK,
                    HOSPITAL_MARK,
                    COFFER_MARK,
                    PUMP_MARK,
                ];
                let bay = |&(_, (x, y, z)): &(u32, Spot)| {
                    let (_, _, (mx, my, mz)) = *mark;
                    mz == z && mx.abs_diff(x).max(my.abs_diff(y)) <= 1
                };
                done(mark) || (stands.contains(&mark.1.kind) && shops.iter().any(bay))
            };
            // Where the miners at work below are, and those on their way to
            // their rock, where they head (D-229, D-233).
            let miners: Vec<Spot> = living
                .iter()
                .filter_map(|&slot| {
                    let dwarf = Mind::read(reading.dwarf.get(slot)?);
                    if dwarf.task != MINE {
                        return None;
                    }
                    if dwarf.working {
                        let walker = Walker::read(reading.walker.get(slot)?);
                        return Some((walker.x, walker.y, walker.z));
                    }
                    let to = Destination::read(reading.destination.get(slot)?);
                    to.set.then_some((to.x, to.y, to.z))
                })
                .collect();
            // The marks a dwarf is on its errand for: a builder's site, a
            // stocker's supply (D-228, D-235).
            let held: BTreeSet<u32> = living
                .iter()
                .filter_map(|&slot| reading.dwarf.get(slot).map(Mind::read))
                .filter(|dwarf| dwarf.task == BUILD || dwarf.task == STOCK)
                .map(|dwarf| dwarf.aid.slot)
                .collect();
            // And those the miners have left behind, withdrawn (D-233,
            // D-235).
            let unfinished: Vec<(u32, Mark, Spot)> =
                marks.iter().copied().filter(|mark| !done(mark)).collect();
            // The colony's maps (D-245): each tile's footfall, and where
            // needs struck below the first level.
            let footfall: Vec<(Spot, Footfall)> = entries(reading.footfall)
                .map(|(_, words)| {
                    let tile = Footfall::read(words);
                    ((tile.x, tile.y, tile.z), tile)
                })
                .collect();
            let needs = needs_below(&footfall);
            let mut left = left_behind(&unfinished, &miners, &held, reach);
            left.extend(supplies_left(&unfinished, &needs, &miners, &held));
            let commands: Vec<PluginCommand> = marks
                .iter()
                .filter(|mark| done(mark) || left.contains(&mark.0))
                .map(|&(slot, ..)| PluginCommand::Despawn(entity(generations, slot)))
                .collect();
            let kept: Vec<&(u32, Mark, Spot)> = marks
                .iter()
                .filter(|mark| !done(mark) && !left.contains(&mark.0))
                .collect();
            let count = |kind: u32| kept.iter().filter(|(_, mark, _)| mark.kind == kind).count();
            // The graveyard's graves, raised and marked (D-695).
            let yard: BTreeSet<Spot> = entries(reading.grave)
                .filter(|(_, words)| colony_core::Grave::read(words).yard)
                .filter_map(|(slot, _)| place_of(slot))
                .chain(
                    kept.iter()
                        .filter(|(_, mark, _)| {
                            mark.kind == GRAVE_MARK && mark.what != graves::CORNER
                        })
                        .map(|&&(_, _, at)| at),
                )
                .collect();
            // The blocks in the mason's store and lying about, and the
            // workshop to build next.
            let blocks = workshops.get(&MASON).map_or(0, |&(store, _)| {
                links
                    .inside(store)
                    .into_iter()
                    .filter_map(|thing| catalogue.count(thing, STONE_BLOCK))
                    .fold(0, u32::saturating_add)
            });
            // And those lying loose on the first level, that builders
            // fetch too (D-172).
            let blocks = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                .filter(|&thing| place_of(thing).is_some_and(|(_, _, z)| z == home))
                .filter_map(|thing| catalogue.count(thing, STONE_BLOCK))
                .fold(blocks, u32::saturating_add);
            // The workshops neither built nor sited, and what the living
            // ask for aloud (D-144).
            let prints = blueprints(reading.blueprint);
            // Each workshop busy (D-407): a crafter at work at its middle
            // much of the time, as the maps remember; and the numbers all
            // of whose workshops are.
            let busy: BTreeSet<Spot> = footfall
                .iter()
                .filter(|(_, tile)| {
                    u64::from(tile.worked).saturating_mul(1000)
                        >= busy_share.saturating_mul(fade_every)
                })
                .map(|&(at, _)| at)
                .filter(|at| shops.iter().any(|&(_, shop)| shop == *at))
                .collect();
            let all_busy = |number: u32| {
                let mut places = shops.iter().filter(|&&(of, _)| of == number).peekable();
                places.peek().is_some() && places.all(|(_, at)| busy.contains(at))
            };
            // Those with no workshop built nor sited, and those all of
            // whose workshops are busy: more work there than one takes.
            let missing: Vec<(u32, u32)> = prints
                .iter()
                .filter(|&(&(mark, _), _)| mark == SITE_MARK)
                .map(|(&(_, number), print)| (number, print.blocks))
                .filter(|(number, _)| {
                    (!workshops.contains_key(number) || all_busy(*number))
                        && !kept
                            .iter()
                            .any(|(_, mark, _)| mark.kind == SITE_MARK && mark.what == *number)
                })
                .collect();
            let recipes: Vec<Recipe> = entries(reading.recipe)
                .map(|(_, words)| Recipe::read(words))
                .filter(|recipe| !recipe.mends)
                .collect();
            // Only a workshop whose parts the colony can come by (D-414):
            // each what there is of now, or what a workshop built makes of
            // what it can come by, a few steps deep. So the first are the
            // rough benches, of what the cave gives, and each later one
            // waits on those that make its parts. Before, a kiln was sited
            // for clay none had dug, and waited for ever, its work held in
            // the plan's budget, and no room was drawn.
            let mut obtainable: BTreeSet<u32> = entries(reading.stack)
                .map(|(_, words)| Stack::read(words).kind)
                .collect();
            // And logs, while there is a tree to fell (D-583): with none lying
            // about, no bench of wood was planned in the middle of a wood.
            obtainable.extend(reading.tree.slots.first().map(|_| content::kinds::LOG));
            for _ in 0..DEEP {
                let more: Vec<u32> = recipes
                    .iter()
                    .filter(|recipe| {
                        workshops.contains_key(&recipe.at)
                            && !obtainable.contains(&recipe.makes)
                            && colony_core::craft::makings(recipe)
                                .iter()
                                .all(|(kind, _)| obtainable.contains(kind))
                    })
                    .map(|recipe| recipe.makes)
                    .collect();
                if more.is_empty() {
                    break;
                }
                obtainable.extend(more);
            }
            let can_come_by = |kind: u32| obtainable.contains(&kind);
            let missing: Vec<(u32, u32)> = missing
                .into_iter()
                .filter(|&(number, _)| {
                    let site = Mark {
                        kind: SITE_MARK,
                        what: number,
                    };
                    colony_core::parts_for(&site, &prints)
                        .iter()
                        .all(|&(kind, _)| can_come_by(kind))
                })
                .collect();
            // The roles each living dwarf holds.
            let held: Vec<u32> = living
                .iter()
                .filter_map(|&slot| reading.role.get(slot).map(|words| Role::read(words).held))
                .collect();
            let aloud: Vec<(u32, u32)> = living
                .iter()
                .filter_map(|&slot| reading.barter.get(slot).map(Barter::read))
                .filter(|barter| barter.want != 0)
                .map(|barter| (barter.want, barter.bid))
                .collect();
            let wants: Vec<(u32, u32)> = aloud
                .iter()
                .copied()
                .chain(idle_wants(&held, &missing, &recipes))
                .collect();
            // With rock below the deepest level reached, a stair's blocks
            // are kept for the way down, not built into a workshop
            // (D-150).
            let deepest = reached_levels(&stairs, reading.air)
                .last()
                .copied()
                .unwrap_or(0);
            let below = rock.levels().any(|z| z > deepest);
            let spare = if below {
                blocks.saturating_sub(economy.stair_blocks)
            } else {
                blocks
            };
            // And those a room's marks take are kept for it (D-223).
            let takes = |mark: u32| prints.get(&(mark, 0)).map_or(0, |print| print.blocks);
            let spare = spare.saturating_sub(promised(&[
                (count(DOOR_MARK), takes(DOOR_MARK)),
                (count(BED_MARK), takes(BED_MARK)),
                (count(WALL_MARK), takes(WALL_MARK)),
                (count(FLOOR_MARK), takes(FLOOR_MARK)),
            ]));
            // And those a workshop's site waiting to be built takes (D-407):
            // before, another site was drawn on the same blocks, and the
            // first waited while the second took them.
            let sites: Vec<(usize, u32)> = kept
                .iter()
                .filter(|(_, mark, _)| mark.kind == SITE_MARK)
                .map(|(_, mark, _)| {
                    (
                        1,
                        prints
                            .get(&(SITE_MARK, mark.what))
                            .map_or(0, |print| print.blocks),
                    )
                })
                .collect();
            let spare = spare.saturating_sub(promised(&sites));
            // With an empty coffer, the mint first, that wages may be
            // paid (D-172), and what makes what it mints of.
            // In none of its coffers (D-459); or, with no mint, while there
            // are fewer than `coins_each` coins for each of its dwarves
            // (D-492): fifty coins were all there ever were, the coffer
            // seldom quite empty.
            let coins = reading
                .stack
                .slots
                .iter()
                .filter_map(|&thing| catalogue.count(thing, COIN))
                .fold(0, u32::saturating_add);
            let enough = u32::try_from(living.len())
                .unwrap_or(u32::MAX)
                .saturating_mul(coins_each);
            let broke = !reading.coffer.slots.is_empty()
                && (coins < enough
                    || !reading.coffer.slots.iter().any(|&coffer| {
                        links
                            .inside(coffer)
                            .into_iter()
                            .any(|thing| catalogue.is(thing, COIN))
                    }));
            // Of each ore, how many lumps there are; and of each stratum, how
            // many of those its rock holds there are fewer of than
            // `ore_kept` (D-492).
            let mut lumps: BTreeMap<u32, u32> = BTreeMap::new();
            for (_, words) in entries(reading.stack) {
                let stack = Stack::read(words);
                let had = lumps.entry(stack.kind).or_default();
                *had = had.saturating_add(stack.count);
            }
            let mut strata: BTreeMap<i32, BTreeSet<u32>> = BTreeMap::new();
            for (_, words) in entries(reading.stratum) {
                let stratum = Stratum::read(words);
                let few = [stratum.ore, stratum.ore2, stratum.ore3]
                    .into_iter()
                    .filter(|&ore| ore != u32::MAX)
                    .filter(|ore| lumps.get(ore).copied().unwrap_or(0) < ore_kept);
                strata.entry(stratum.level).or_default().extend(few);
            }
            let lacked: BTreeMap<i32, usize> = strata
                .into_iter()
                .map(|(level, ores)| (level, ores.len()))
                .collect();
            // And then what makes the bars it mints of: the smelter.
            let bars: BTreeSet<u32> = recipes
                .iter()
                .filter(|recipe| recipe.at == MINT)
                .flat_map(|recipe| makings(recipe).into_iter().map(|(kind, _)| kind))
                .collect();
            let to_mint: Vec<u32> = std::iter::once(MINT)
                .chain(
                    recipes
                        .iter()
                        .filter(|recipe| bars.contains(&recipe.makes))
                        .map(|recipe| recipe.at),
                )
                .collect();
            let mint = to_mint.iter().find_map(|&at| {
                missing
                    .iter()
                    // Whatever is promised, as it is a must-have (D-492):
                    // there are seldom blocks to spare, and the ore lay in
                    // the smelter with nothing wanted of it.
                    .find(|&&(number, takes)| number == at && blocks >= takes)
                    .map(|&(number, _)| number)
            });
            // Short of rooms, a home for each grown dwarf comes before a
            // workshop nobody asks for aloud: one only an idle trade
            // wants (D-178), or none, waits, and its blocks go to the
            // rooms (D-192).
            let grown = living
                .iter()
                .filter(|&&slot| reading.youth.get(slot).is_none())
                .count();
            let rooms: Vec<Room> = entries(reading.room)
                .map(|(_, words)| Room::read(words))
                .collect();
            // A door built is a room, or one being dug or walled (D-191):
            // on a side of it, a room three by three of floor or rock
            // marked to dig, closed round by rock, walls or walls marked,
            // but for the door. A door whose room was dug through since,
            // its walls gone, is none: counted, it kept the plan from
            // digging the rooms the homeless lacked (D-309).
            let room_doors: BTreeSet<u32> = rooms.iter().map(|room| room.door.slot).collect();
            // The rooms nobody owns, rents or has walked in while the maps
            // remember, none of them marked already: each what taking it
            // apart marks, its door, walls, beds and floors (D-335).
            let walked: BTreeSet<Spot> = entries(reading.footfall)
                .map(|(_, words)| Footfall::read(words))
                .filter(|tile| tile.steps > 0)
                .map(|tile| (tile.x, tile.y, tile.z))
                .collect();
            let idle_rooms: Vec<Vec<(u32, u32, Spot)>> = rooms
                .iter()
                .filter(|room| {
                    reading.owner.get(room.door.slot).is_none()
                        && reading.lease.get(room.door.slot).is_none()
                })
                .filter_map(|room| {
                    let door = place_of(room.door.slot)?;
                    let z = room.z;
                    let ring = |(x, y, at): Spot| {
                        at == z
                            && (room.x0.saturating_sub(1)..=room.x1.saturating_add(1)).contains(&x)
                            && (room.y0.saturating_sub(1)..=room.y1.saturating_add(1)).contains(&y)
                    };
                    let inside = |(x, y, at): Spot| {
                        at == z
                            && (room.x0..=room.x1).contains(&x)
                            && (room.y0..=room.y1).contains(&y)
                    };
                    let idle = !walked.iter().any(|&at| ring(at))
                        && !marks.iter().any(|&(_, _, at)| ring(at));
                    idle.then(|| {
                        std::iter::once((RAZE_MARK, DOOR_MARK, door))
                            .chain(
                                walls
                                    .iter()
                                    .filter(|&&at| ring(at))
                                    .map(|&at| (RAZE_MARK, WALL_MARK, at)),
                            )
                            .chain(
                                beds.iter()
                                    .filter(|&&at| inside(at))
                                    .map(|&at| (RAZE_MARK, BED_MARK, at)),
                            )
                            .chain(
                                paved
                                    .iter()
                                    .filter(|&&at| inside(at))
                                    .map(|&at| (RAZE_MARK, FLOOR_MARK, at)),
                            )
                            .collect()
                    })
                })
                .collect();
            let marked_as = |kind: u32, at: Spot| {
                kept.iter()
                    .any(|&&(_, mark, there)| mark.kind == kind && there == at)
            };
            // A room's floor: not rock, or rock marked to dig, and no wall
            // built or marked; a door begun counts as its room while the
            // floor it opens onto is closed round, of any of the plan's
            // rooms' shapes (D-347).
            let room_open = |at: Spot| {
                (!rock.contains(&at) || marked_as(DIG_MARK, at))
                    && !walls.contains(&at)
                    && !marked_as(WALL_MARK, at)
            };
            let most_inside = colony_core::layout::most_inside();
            let building = |door: Spot| {
                INTO.iter()
                    .any(|&into| room_floor(door, into, &room_open, most_inside).is_some())
            };
            // Each door begun once, by its tile, and none where a room's
            // door stands: a door built twice there is no room more
            // (D-369).
            let room_door_tiles: BTreeSet<Spot> = room_doors
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            let doors_begun = reading
                .door
                .slots
                .iter()
                .filter(|slot| !room_doors.contains(slot))
                .filter_map(|&slot| place_of(slot))
                .filter(|at| !room_door_tiles.contains(at))
                .filter(|&at| building(at))
                .collect::<BTreeSet<Spot>>()
                .len();
            // And a cell (D-331): while a debtor owes past the limit and the
            // colony has none, a room more than its grown dwarves (D-336).
            let no_cell = entries(reading.polity)
                .next()
                .is_none_or(|(_, words)| Polity::read(words).cell == Entity::NONE);
            let debtor = entries(reading.account).any(|(_, words)| {
                let account = Account::read(words);
                account.over > 0 && account.sentence == 0
            });
            let short_of_rooms = rooms
                .len()
                .saturating_add(doors_begun)
                .saturating_add(count(DOOR_MARK))
                < grown.saturating_add(usize::from(no_cell && debtor));
            // Another of a number all of whose workshops are busy, before
            // one nobody asks for (D-407): its work is there already.
            let busy_first = missing
                .iter()
                .find(|&&(number, takes)| all_busy(number) && spare >= takes)
                .map(|&(number, _)| number);
            let to_build = mint.filter(|_| broke).or(busy_first).or_else(|| {
                if short_of_rooms {
                    wanted_aloud(&missing, spare, &recipes, &aloud)
                } else {
                    wanted_most(&missing, spare, &recipes, &wants)
                }
            });
            // The rock round the rooms there are and round those marked,
            // kept (D-168).
            // And that round the shafts under the wells, whose water would
            // run out (D-503).
            let shafts = reading.basin.slots.iter().copied();
            let shafts = shafts.filter(|&slot| reading.pool.get(slot).is_none());
            let sunk = kept.iter().filter(|(_, mark, _)| mark.kind == WELL_MARK);
            let mut kept_rock: BTreeSet<Spot> = shafts
                .filter_map(&place_of)
                .chain(sunk.map(|&&(_, _, (x, y, z))| (x, y, z.saturating_add(1))))
                .flat_map(|at| square(at, 1))
                .collect();
            for room in &rooms {
                for y in room.y0.saturating_sub(1)..=room.y1.saturating_add(1) {
                    for x in room.x0.saturating_sub(1)..=room.x1.saturating_add(1) {
                        kept_rock.insert((x, y, room.z));
                    }
                }
            }
            for &&(_, mark, at) in kept.iter().filter(|(_, mark, _)| mark.kind == DOOR_MARK) {
                let into = INTO
                    .get(usize::try_from(mark.what).unwrap_or(0))
                    .copied()
                    .unwrap_or_default();
                // Round the floor it opens onto, of whatever shape (D-347).
                for tile in room_floor(at, into, &room_open, most_inside)
                    .into_iter()
                    .flatten()
                {
                    kept_rock.extend(square(tile, 1).filter(|&tile| tile != at));
                }
            }
            // The places the distance fields are worked out to (D-245):
            // the pools and the supplies for water; for food, the stall,
            // the supplies, the workshops with food in their stores and
            // the food lying loose; the beds, the workshops, the stockpile
            // and both ends of each stair.
            let supply_at: Vec<Spot> = kept
                .iter()
                .filter(|(_, mark, _)| mark.kind == SUPPLY_MARK && mark.what == 0)
                .map(|&&(_, _, at)| at)
                .collect();
            let stalls: Vec<Spot> = reading
                .market
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            let stocked = workshops.values().filter(|&&(store, _)| {
                links
                    .inside(store)
                    .into_iter()
                    .any(|thing| catalogue.edible(thing))
            });
            let lying_food = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                .filter(|&thing| catalogue.edible(thing))
                .filter_map(&place_of);
            let places = maps::Places {
                water: pools.iter().chain(&supply_at).copied().collect(),
                food: stalls
                    .iter()
                    .chain(&supply_at)
                    .copied()
                    .chain(stocked.map(|&(_, at)| at))
                    .chain(lying_food)
                    .collect(),
                bed: beds.clone(),
                workshop: workshops.values().map(|&(_, at)| at).collect(),
                pile: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == PILE_MARK)
                    .map(|&&(_, _, at)| at)
                    .collect(),
                stair: stairs
                    .iter()
                    .flat_map(|&(x, y, z)| [(x, y, z), (x, y, z.saturating_add(1))])
                    .collect(),
                mason: Vec::new(),
            };
            // What lies loose that is hauled to the stockpiles: of a kind a
            // recipe takes, no food, owned by nobody (D-128, D-167); and
            // what is eaten and drunk in the workshops' stores (D-493).
            let taken: BTreeSet<u32> = recipes
                .iter()
                .flat_map(|recipe| makings(recipe).into_iter().map(|(kind, _)| kind))
                .collect();
            let meals: Vec<(Spot, u32)> = workshops
                .values()
                .flat_map(|&(store, at)| links.inside(store).into_iter().map(move |it| (at, it)))
                .filter(|&(_, thing)| catalogue.edible(thing))
                .filter_map(|(at, thing)| Some((at, catalogue.kind(thing)?)))
                .collect();
            let about: Vec<(Spot, u32)> = reading
                .stack
                .slots
                .iter()
                .copied()
                .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                .filter(|&thing| reading.owner.get(thing).is_none())
                // Not what grows where it sprouted, nor a crop lying wild
                // on the surface, nature's, not hauled (D-426).
                // But by the hurt, neither food nor what grows is left (D-653).
                .filter_map(|thing| Some((thing, place_of(thing)?)))
                .filter(|(thing, at)| {
                    hospital.contains(at)
                        || (!catalogue.edible(*thing) && reading.grow.get(*thing).is_none())
                })
                .filter_map(|(thing, at)| Some((at, catalogue.kind(thing)?)))
                .filter(|&(at, kind)| {
                    at.2 != 0
                        || hospital.contains(&at)
                        || !catalogue
                            .entity(kind)
                            .is_some_and(|entity| reading.sprouts.get(entity).is_some())
                })
                .collect();
            let pile_at: Vec<(Spot, u32)> = kept
                .iter()
                .filter(|(_, mark, _)| mark.kind == PILE_MARK)
                .map(|&&(_, mark, at)| (at, mark.what))
                .collect();
            let piles_now = colony_core::stock::Stock::new(
                &pile_at,
                about.iter().copied(),
                (reading.kind, reading.sort, reading.stows),
            );
            let to_stock: Vec<(Spot, u32)> = about
                .into_iter()
                .filter(|&(at, kind)| {
                    let waste = [content::kinds::FOOD_SCRAPS, content::kinds::FERTILE_SOIL];
                    let eaten = catalogue.food(kind).is_some() && hospital.contains(&at);
                    kind != COIN && (taken.contains(&kind) || waste.contains(&kind) || eaten)
                })
                .chain(meals)
                .collect();
            // The work a block takes at the mason's bench, as its recipe
            // says; the work a coin of wages paid for at the last payday;
            // and the work the voted share of the coffer's gold pays for
            // (D-332), and of the wages it pays out (D-354).
            let block = recipes
                .iter()
                .find(|recipe| recipe.at == MASON && recipe.makes == STONE_BLOCK)
                .map_or(0, |recipe| recipe.work);
            // And the most blocks the mason's store keeps, as its recipes
            // say: nothing is saved up for that takes more (D-460); none,
            // with no mason's bench to make them, when no more will come.
            let store = recipes
                .iter()
                .filter(|recipe| recipe.at == MASON && recipe.makes == STONE_BLOCK)
                .filter(|_| workshops.contains_key(&MASON))
                .map(|recipe| recipe.most)
                .max()
                .unwrap_or(0);
            let (earned, paid) = entries(reading.account)
                .map(|(_, words)| Account::read(words).earned)
                .filter(|&earned| earned > 0)
                .fold((0_u64, 0_u64), |(sum, paid), earned| {
                    (
                        sum.saturating_add(u64::from(earned)),
                        paid.saturating_add(1),
                    )
                });
            let coin = u64::from(payday)
                .saturating_mul(paid)
                .checked_div(earned)
                .map_or(economy.coin, |work| u32::try_from(work).unwrap_or(u32::MAX));
            // What all its coffers hold (D-459).
            let gold = reading
                .coffer
                .slots
                .iter()
                .flat_map(|&coffer| links.inside(coffer))
                .filter_map(|thing| catalogue.count(thing, COIN))
                .fold(0_u64, |sum, count| sum.saturating_add(u64::from(count)));
            // The share its dwarves voted for (D-334), or the settings'.
            let build_share = entries(reading.polity)
                .next()
                .map_or(build_share, |(_, words)| Polity::read(words).build);
            let allowance = allowance(gold, earned, (economy.horizon, payday), build_share, coin);
            // What the richest grown dwarf has (D-347): the coins in all it
            // owns and what the colony owes it, less what it owes, as the
            // housing market reckons a dwarf's means (D-169).
            let mut held: BTreeMap<u32, i64> = BTreeMap::new();
            for (thing, words) in entries(reading.owner) {
                let coins = links
                    .inside(thing)
                    .into_iter()
                    .filter_map(|coin| catalogue.count(coin, COIN))
                    .fold(0_i64, |sum, count| sum.saturating_add(i64::from(count)));
                let by = held.entry(Owner::read(words).by.slot).or_insert(0);
                *by = by.saturating_add(coins);
            }
            for (slot, words) in entries(reading.account) {
                let by = held.entry(slot).or_insert(0);
                *by = by.saturating_add(i64::from(Account::read(words).balance));
            }
            let means = held
                .iter()
                .filter(|&(&slot, _)| living.contains(&slot) && reading.youth.get(slot).is_none())
                .map(|(_, &wealth)| wealth)
                .max()
                .map_or(0, |wealth| u32::try_from(wealth.max(0)).unwrap_or(u32::MAX));
            // The colony's own stock, nobody's, by kind, and what each kind
            // is worth: where nobody asks for a workshop's work, a guess at
            // what it would make of what lies unused (D-361).
            let mut stock: BTreeMap<u32, u32> = BTreeMap::new();
            let unowned = reading
                .stack
                .slots
                .iter()
                .filter(|&&thing| reading.owner.get(thing).is_none())
                .filter_map(|&thing| {
                    let kind = catalogue.kind(thing)?;
                    Some((kind, catalogue.count(thing, kind).unwrap_or(1)))
                });
            for (kind, count) in unowned {
                let held = stock.entry(kind).or_insert(0);
                *held = held.saturating_add(count);
            }
            let worth_of = |kind: u32| {
                catalogue
                    .entity(kind)
                    .and_then(|entity| reading.worth.get(entity))
                    .map_or(0, |words| Worth::read(words).coins)
            };
            // The ticks worked at a number's workshops, all busy (D-407):
            // the work another would take, wanted as much.
            let worked_at = |number: u32| -> u64 {
                let its: Vec<Spot> = shops
                    .iter()
                    .filter(|&&(of, _)| of == number)
                    .map(|&(_, shop)| shop)
                    .collect();
                footfall
                    .iter()
                    .filter(|(at, _)| its.contains(at))
                    .map(|(_, tile)| u64::from(tile.worked))
                    .fold(0, u64::saturating_add)
            };
            let asked_for = asked(&recipes, &wants);
            let wanted: Vec<(u32, u64, u32)> = missing
                .iter()
                .map(|&(number, takes)| {
                    let asked = demand(number, &recipes, &asked_for);
                    let wanted = if asked > 0 {
                        asked
                    } else {
                        stock_worth(number, &recipes, &stock, &worth_of)
                    };
                    let busy = if all_busy(number) {
                        worked_at(number)
                    } else {
                        0
                    };
                    (number, wanted.max(busy), takes)
                })
                .collect();
            // What a dwarf drew for itself is its own work, not the
            // colony's (D-504).
            let unfinished_marks: Vec<(u32, u32, Spot)> = kept
                .iter()
                .filter(|(slot, ..)| reading.owner.get(*slot).is_none())
                .map(|&&(_, mark, at)| (mark.kind, mark.what, at))
                .collect();
            // What there is to furnish with (D-498): by kind, how many lie
            // about or in a store unused, nobody's; and what a workshop
            // built makes of what can be come by.
            let mut unused: BTreeMap<u32, usize> = BTreeMap::new();
            for &thing in reading.stack.slots {
                let lies = !fitted.contains_key(&thing)
                    && reading.owner.get(thing).is_none()
                    && reading.coffer.get(thing).is_none()
                    && links.of(thing).is_some_and(|link| {
                        link.how == LOOSE
                            || (link.how == INSIDE && reading.workshop.get(link.to.slot).is_some())
                    });
                if let Some(kind) = catalogue.kind(thing).filter(|_| lies) {
                    let had = unused.entry(kind).or_default();
                    *had = had.saturating_add(1);
                }
            }
            // The fertile soil there is to lay out (D-511).
            let soil_had = reading
                .stack
                .slots
                .iter()
                .filter(|&&thing| reading.owner.get(thing).is_none())
                .filter_map(|&thing| catalogue.count(thing, content::kinds::FERTILE_SOIL))
                .fold(0_usize, |all, count| {
                    all.saturating_add(usize::try_from(count).unwrap_or(usize::MAX))
                });
            for (_, mark, _) in kept.iter().filter(|(_, mark, _)| mark.kind == FIT_MARK) {
                unused
                    .entry(mark.what)
                    .and_modify(|had| *had = had.saturating_sub(1));
            }
            // Of what there is, or of what is made at once of that: a place
            // marked for a coffer of limestone none had dug waited for good.
            let mut making: BTreeMap<u32, u32> = BTreeMap::new();
            let there =
                |&(kind, count): &(u32, u32)| stock.get(&kind).is_some_and(|&had| had >= count);
            let built = |recipe: &&Recipe| !recipe.apart && workshops.contains_key(&recipe.at);
            let soon: BTreeSet<u32> = recipes
                .iter()
                .filter(built)
                .filter(|recipe| makings(recipe).iter().all(there))
                .map(|recipe| recipe.makes)
                .collect();
            for recipe in recipes.iter().filter(built) {
                let at_hand = |making: &(u32, u32)| there(making) || soon.contains(&making.0);
                if makings(recipe).iter().all(at_hand) {
                    let work = making.entry(recipe.makes).or_insert(recipe.work);
                    *work = (*work).min(recipe.work);
                }
            }
            let wares = entries(reading.fits).filter_map(|(slot, words)| {
                let kind = Kind::read(reading.kind.get(slot)?).number;
                let ware = furnish::Ware {
                    kind,
                    beauty: reading
                        .decor
                        .get(slot)
                        .map_or(0, |words| Decor::read(words).beauty),
                    work: making.get(&kind).copied().unwrap_or(0),
                    had: unused.get(&kind).copied().unwrap_or(0),
                };
                (ware.had > 0 || ware.work > 0).then(|| (Fits::read(words).fitting, ware))
            });
            let to_fit = || kept.iter().filter(|(_, mark, _)| mark.kind == FIT_MARK);
            let furniture = furnish::Furniture {
                fitted: fitted
                    .values()
                    .copied()
                    .chain(
                        to_fit().filter_map(|&&(_, mark, at)| Some((fitting_of(mark.what)?, at))),
                    )
                    .collect(),
                waiting: to_fit()
                    .filter_map(|&&(_, mark, _)| Some((fitting_of(mark.what)?, mark.what)))
                    .collect(),
                wares: furnish::Furniture::sorted(wares),
                homes: rooms
                    .iter()
                    .filter(|room| {
                        reading.owner.get(room.door.slot).is_some()
                            || reading.lease.get(room.door.slot).is_some()
                    })
                    .map(|room| (room.x0, room.y0, room.x1, room.y1, room.z))
                    .collect(),
                springs: reading
                    .basin
                    .slots
                    .iter()
                    .filter(|&&slot| reading.pool.get(slot).is_some())
                    .filter_map(|&slot| place_of(slot))
                    .filter(|at| !drained.contains(at))
                    .collect(),
                cistern_blocks: prints
                    .get(&(CISTERN_MARK, 0))
                    .map_or(u32::MAX, |print| print.blocks),
                ..furniture.clone()
            };
            let thronged = farm::thronged(&footfall, home, crop_busy);
            let mut survey = Survey {
                furniture,
                districts: std::sync::Arc::clone(&districts),
                din: std::sync::Arc::new(colony_core::calm::Din::new(
                    footfall.iter().map(|&(_, tile)| tile),
                    shops.iter().copied(),
                    economy.loud_apart,
                )),
                built_beds: reading
                    .bed
                    .slots
                    .iter()
                    .filter(|&&slot| reading.hospital.get(slot).is_none())
                    .filter(|&&slot| reading.stack.get(slot).is_none())
                    .filter_map(|&slot| place_of(slot))
                    .collect(),
                idle_rooms,
                weigh,
                economy: Economy {
                    block,
                    store,
                    coin,
                    allowance,
                    means,
                    ..economy
                },
                wanted,
                mint: mint.filter(|_| broke),
                tick,
                seed,
                dwarves: u32::try_from(living.len()).unwrap_or(u32::MAX),
                bed_blocks: takes(BED_MARK),
                torch_blocks: takes(TORCH_MARK),
                floor_blocks: takes(FLOOR_MARK),
                supplies: supply_at,
                busy,
                footfall,
                stair_marked: kept.iter().any(|(_, mark, _)| mark.kind == STAIR_MARK),
                places,
                mason: workshops.get(&MASON).map(|&(_, at)| at),
                weights,
                scoring: false,
                lineage,
                ways: std::cell::OnceCell::new(),
                fields: std::cell::OnceCell::new(),
                levels: std::cell::RefCell::default(),
                joins: std::cell::RefCell::default(),
                reach: std::cell::RefCell::default(),
                width,
                height,
                doorways: doors
                    .iter()
                    .copied()
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == DOOR_MARK)
                            .map(|&&(_, _, at)| at),
                    )
                    .collect(),
                doors: doors.clone(),
                rooms: rooms
                    .iter()
                    .map(|room| (room.x0, room.y0, room.x1, room.y1, room.z))
                    .collect(),
                walls: walls
                    .iter()
                    .copied()
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == WALL_MARK)
                            .map(|&&(_, _, at)| at),
                    )
                    .collect(),
                kept: kept_rock,
                short_of_rooms,
                marked: kept.iter().map(|&&(_, _, at)| at).collect(),
                bays: shops
                    .iter()
                    .map(|&(_, at)| at)
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == SITE_MARK)
                            .map(|&&(_, _, at)| at),
                    )
                    .flat_map(|middle| square(middle, 1))
                    .collect(),
                space: colony_core::space::Space::of(&colony_core::space::Fixtures {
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
                }),
                to_dig: kept
                    .iter()
                    .filter(|(slot, mark, _)| {
                        mark.kind == DIG_MARK && reading.owner.get(*slot).is_none()
                    })
                    .count(),
                digging: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == DIG_MARK)
                    .map(|&&(_, _, at)| at)
                    .collect(),
                miners,
                stood: living
                    .iter()
                    .filter_map(|&slot| {
                        let walker = Walker::read(reading.walker.get(slot)?);
                        Some((walker.x, walker.y, walker.z))
                    })
                    .collect(),
                short_of_beds: all_beds.saturating_add(count(BED_MARK)) < living.len(),
                living_below,
                table: table.unwrap_or((0, 0, 0)),
                drafted: stands.unwrap_or((0, 0, 0)),
                settling,
                due_depth: i32::try_from(tick.checked_div(deeper_every).unwrap_or(0))
                    .unwrap_or(i32::MAX),
                lacked: lacked.clone(),
                to_build,
                shops: shops.clone(),
                sited: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == SITE_MARK)
                    .map(|(_, mark, _)| mark.what)
                    .collect(),
                site_blocks: prints
                    .iter()
                    .filter(|&(&(mark, _), _)| mark == SITE_MARK)
                    .map(|(&(_, number), print)| (number, print.blocks))
                    .collect(),
                spare,
                blocks,
                opening: None,
                // A stockpile while there is none on the level the plan is
                // drawn on (D-297), and another nine tiles while it is full
                // (D-275).
                piled: piled_home,
                // Above, where its founders stay but a while, only once the
                // stockpile for any thing is full (D-275).
                // Below, a storeroom for every `store_each` dwarves at most:
                // each left more stone to store, and the dwarves had no rooms.
                pile_wanted: if home > 0 {
                    let rooms = pile_at.len().div_ceil(square((0, 0, 0), 1).count());
                    piles_now
                        .lacking(&to_stock, |kind| catalogue.stacks(kind), pile_from)
                        .filter(|_| rooms.saturating_mul(store_each) < living.len())
                } else {
                    let full = piles_now.full(&to_stock, |kind| catalogue.stacks(kind));
                    full.then_some(0)
                },
                pile_levels: pile_at.iter().map(|&((_, _, z), _)| z).collect(),
                paved: paved.clone(),
                smoothed,
                coffers: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == COFFER_MARK)
                    .map(|&&(_, _, at)| at)
                    .chain(vaults.iter().copied())
                    .collect(),
                unpaid: living
                    .iter()
                    .filter(|&&slot| {
                        reading
                            .account
                            .get(slot)
                            .is_some_and(|words| Account::read(words).arrears > 0)
                    })
                    .filter_map(|&slot| {
                        let walker = Walker::read(reading.walker.get(slot)?);
                        Some((walker.x, walker.y, walker.z))
                    })
                    .collect(),
                coffer_blocks: prints
                    .get(&(COFFER_MARK, 0))
                    .map_or(u32::MAX, |print| print.blocks),
                wards: wards
                    .iter()
                    .copied()
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == HOSPITAL_MARK)
                            .map(|&&(_, _, at)| at),
                    )
                    .collect(),
                hurt: u32::try_from(
                    reading
                        .wound
                        .slots
                        .iter()
                        .zip(reading.wound.values.chunks(Wound::WORDS))
                        .filter(|&(_, words)| colony_core::injury::wants_bed(&Wound::read(words)))
                        .filter_map(|(&part, _)| links.body(part))
                        .collect::<BTreeSet<u32>>()
                        .len(),
                )
                .unwrap_or(u32::MAX),
                torches: torches
                    .iter()
                    .copied()
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == TORCH_MARK)
                            .map(|(_, _, at)| *at),
                    )
                    .collect(),
                strewn: reading
                    .stack
                    .slots
                    .iter()
                    .copied()
                    .filter(|&thing| links.of(thing).is_some_and(|link| link.how == LOOSE))
                    .filter_map(place_of)
                    .collect(),
                parched: (low || wells_here.saturating_mul(well_each) < living.len())
                    && ![WELL_MARK, PIPE_MARK, VALVE_MARK, PUMP_MARK]
                        .iter()
                        .any(|&kind| count(kind) > 0),
                tidy: tidy::Tidy {
                    reach: ward_reach,
                    hospital: hospital.clone(),
                    piles: pile_at.iter().map(|&(at, _)| at).collect(),
                    late,
                    worth: tidy_worth
                        .saturating_mul(u64::try_from(living.len()).unwrap_or(0))
                        .saturating_mul(tick.checked_div(year).unwrap_or(0)),
                    astray,
                },
                farm: farm::Farm {
                    soils: soils
                        .iter()
                        .copied()
                        .chain(
                            kept.iter()
                                .filter(|(_, mark, _)| mark.kind == PLOT_MARK)
                                .map(|&&(_, _, at)| at),
                        )
                        .collect(),
                    had: soil_had.saturating_sub(count(PLOT_MARK)),
                    crops: crops.iter().copied().collect(),
                    waste: waste_sort,
                    busy: thronged,
                    ..farm.clone()
                },
                // Each grave marked is for one of them, on whatever level it lies.
                dead: unburied.iter().copied().skip(count(GRAVE_MARK)).collect(),
                hallowed: graves::hallowed(&yard),
                yard: yard.clone(),
                props: props::Props {
                    strained: strained(reading.strain, props.from),
                    ..props.clone()
                },
                water: waterworks::Waterworks {
                    springs: entries(reading.pool)
                        .filter(|&(slot, _)| reading.basin.get(slot).is_some())
                        .filter_map(|(slot, _)| {
                            let water = Water::read(reading.water.get(slot)?);
                            Some((place_of(slot)?, water.amount, water.most))
                        })
                        .collect(),
                    pipes: pipes.union(&valves).copied().collect(),
                    valves,
                    pumps,
                    low,
                    valve_blocks: takes(VALVE_MARK),
                    pump_blocks: takes(PUMP_MARK),
                    ..water.clone()
                },
                well_blocks: prints
                    .get(&(WELL_MARK, 0))
                    .map_or(u32::MAX, |print| print.blocks),
                wall_blocks: prints
                    .get(&(WALL_MARK, 0))
                    .map_or(u32::MAX, |print| print.blocks),
                door_blocks: prints
                    .get(&(DOOR_MARK, 0))
                    .map_or(u32::MAX, |print| print.blocks),
                rock,
                ore,
                known: Some(known),
                air,
                solid,
                // Those marked too, that no two marked before either is built
                // stand side by side (D-502).
                beds: beds
                    .iter()
                    .copied()
                    .chain(
                        kept.iter()
                            .filter(|(_, mark, _)| mark.kind == BED_MARK)
                            .map(|&&(_, _, at)| at),
                    )
                    .collect(),
                stairs: stairs.clone(),
                stalls: reading
                    .market
                    .slots
                    .iter()
                    .filter_map(|&slot| place_of(slot))
                    .collect(),
                // Or about to be, by a cistern marked (D-497).
                watered: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == CISTERN_MARK)
                    .map(|&&(_, _, at)| at)
                    .chain(pools.iter().copied())
                    .map(|(_, _, z)| z)
                    .collect(),
                wells: entries(reading.pool)
                    .filter(|(_, words)| Pool::read(words).clean)
                    .filter_map(|(slot, _)| place_of(slot))
                    .collect(),
            };
            // What the marks not yet done will take (D-332), but for what
            // furnishes, which waits on others' making (D-498): it held up
            // the rooms.
            if weigh {
                let mut building = unfinished_marks;
                building.retain(|&(kind, ..)| kind != FIT_MARK);
                survey.economy.committed = survey.price(&building).work;
            }
            (survey, commands)
        };
        // The dwarf in `slot` as it would have an idea: none while a child,
        // or where the colony does not live yet.
        let dreamer = |slot: u32, survey: &Survey| -> Option<whim::Dreamer> {
            if reading.youth.get(slot).is_some() || survey.settling {
                return None;
            }
            let walker = Walker::read(reading.walker.get(slot)?);
            let me = entity(generations, slot);
            let its = |door: u32| {
                let owns = reading.owner.get(door).map(Owner::read);
                let rents = reading.lease.get(door).map(Lease::read);
                rents.map_or(owns.is_some_and(|owner| owner.by == me), |lease| {
                    lease.tenant == me
                })
            };
            let home = entries(reading.room)
                .map(|(_, words)| Room::read(words))
                .find(|room| its(room.door.slot))
                .map(|room| (room.x0, room.y0, room.x1, room.y1, room.z));
            let at = home.map_or((walker.x, walker.y, walker.z), |(x0, y0, x1, y1, z)| {
                let half = |a: i32, b: i32| a.saturating_add(b).checked_div(2).unwrap_or(a);
                (half(x0, x1), half(y0, y1), z)
            });
            // Where the colony lives, not on the surface once it is below.
            if at.2 < survey.table.2 {
                return None;
            }
            let held = reading
                .role
                .get(slot)
                .map_or(0, |words| Role::read(words).held);
            let trades = entries(reading.recipe)
                .map(|(_, words)| Recipe::read(words))
                .filter(|recipe| colony_core::trades::holds(held, recipe.role))
                .map(|recipe| recipe.at)
                .collect();
            let nature = reading.nature.get(slot).map(Nature::read);
            // The crop it relishes, if that grows in a cave, or any but the
            // one it loathes.
            let relished = nature.map(|nature| nature.fare);
            let roll = |of: u32| random_u32(seed, tick, slot, of);
            let some = usize::try_from(roll(41)).unwrap_or(0);
            let borne: Vec<u32> = crops
                .iter()
                .copied()
                .filter(|&crop| colony_core::nature::liking(nature, crop) >= 0)
                .collect();
            let crop = relished.filter(|kind| crops.contains(kind)).or_else(|| {
                let at = some.checked_rem(borne.len())?;
                borne.get(at).copied()
            });
            let temper = reading.temper.get(slot).map(Temper::read);
            let temper = temper.unwrap_or_default();
            Some(whim::Dreamer {
                at,
                home,
                trades,
                digs: colony_core::trades::holds(held, colony_core::roles::MINER),
                crop,
                work: temper.work,
                care: temper.care,
                thrift: temper.thrift,
                roll: roll(42),
            })
        };
        // The ideas of the dwarves' own (D-504): one of them, in turn, has
        // one, or sees to the one it has.
        let ventures_now =
            |survey: &Survey, ventured: &BTreeMap<u32, Venture>| -> Vec<PluginCommand> {
                let every = usize::try_from(whim_every).unwrap_or(usize::MAX);
                let turn = usize::try_from(tick.checked_rem(whim_every).unwrap_or(0));
                let turn = turn.unwrap_or(usize::MAX);
                // Spread over the turns alike: none has two dwarves with fewer
                // of them than ticks between.
                let mine = living.iter().enumerate().filter(|&(at, _)| {
                    at.saturating_mul(every)
                        .checked_div(living.len())
                        .is_some_and(|its| its == turn)
                });
                let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                mine.filter_map(|(_, &slot)| {
                    let was = ventured.get(&slot).copied().unwrap_or_default();
                    let me = entity(generations, slot);
                    let drawn: Vec<u32> = entries(reading.owner)
                        .filter(|(mark, words)| {
                            Owner::read(words).by == me && reading.mark.get(*mark).is_some()
                        })
                        .map(|(mark, _)| mark)
                        .collect();
                    let keep = |venture: Venture| PluginCommand::Insert {
                        entity: me,
                        write: PlanWrites::venture,
                        value: venture.to_words(),
                    };
                    if was.idea > 0 {
                        // Done, given up as too long about, or still at it.
                        let old = now.wrapping_sub(was.since) > whim_lasts;
                        if !drawn.is_empty() && !old {
                            return None;
                        }
                        let done = was.done.saturating_add(u32::from(drawn.is_empty()));
                        let rubbed = drawn.into_iter();
                        let over = Venture {
                            idea: 0,
                            since: now,
                            done,
                            ..was
                        };
                        return Some(
                            rubbed
                                .map(|mark| PluginCommand::Despawn(entity(generations, mark)))
                                .chain([keep(over)])
                                .collect::<Vec<_>>(),
                        );
                    }
                    // Nobody has one before it has looked about for a turn.
                    if tick < whim_every {
                        return None;
                    }
                    let who = dreamer(slot, survey)?;
                    let (idea, marks) = survey.idea(&who, &whims)?;
                    let &(_, _, (x, y, z)) = marks.last()?;
                    let venture = Venture {
                        idea,
                        x,
                        y,
                        z,
                        since: now,
                        done: was.done,
                    };
                    Some(marks_for(marks, Some(me)).chain([keep(venture)]).collect())
                })
                .flatten()
                .collect()
            };
        let mut commands: Vec<PluginCommand> = Vec::new();
        let Some(PlanWrites {
            plan: plans,
            draft: drafts,
            venture: ventures,
            ..
        }) = PlanWrites::of(kernel)
        else {
            return Err(1);
        };
        let ventured: BTreeMap<u32, Venture> = ventures
            .entries()
            .map(|(slot, words)| (slot, Venture::read(words)))
            .collect();
        let drafted: Vec<(u32, Draft)> = drafts
            .entries()
            .map(|(slot, words)| (slot, Draft::read(words)))
            .collect();
        for (_, words) in plans.entries() {
            let mut plan = Plan::read(words);
            // A new stair opens a level to dig.
            let stair_count = u32::try_from(stairs.len()).unwrap_or(u32::MAX);
            if stair_count != plan.stairs {
                (plan.open, plan.stairs) = (false, stair_count);
            }
            plan.active = active;
            if active && drafting {
                plan.progress = plan.progress.saturating_add(pace);
            }
            let done = plan.progress >= economy.draft_work;
            // The weighing architect weighs a piece of its options a tick,
            // never all at once (D-412).
            if weigh {
                let (mut survey, rubbed_out) = survey_now();
                commands.extend(rubbed_out);
                survey.opening = plan.open.then_some(plan.toward);
                survey.scoring = true;
                commands.extend(sweep(&mut plan, &survey, &drafted, done, generations));
                commands.extend(ventures_now(&survey, &ventured));
                plan.wants = active && plan.wants;
                plan.write(words);
                continue;
            }
            // It looks again now and then, and when a spell of drafting is
            // done: it wants drafting while a step would change the plan.
            if !(done || tick.is_multiple_of(look_every)) {
                plan.write(words);
                continue;
            }
            let (mut survey, rubbed_out) = survey_now();
            commands.extend(rubbed_out);
            survey.opening = plan.open.then_some(plan.toward);
            survey.scoring = done;
            let step = survey.next();
            plan.wants = active && step != REST;
            if done {
                plan.progress = 0;
                let (marks, open) = match step {
                    Step::Marks(marks) => (marks, None),
                    Step::Open(z) => (Vec::new(), Some(z)),
                };
                commands.extend(marks.into_iter().map(|(kind, what, (x, y, z))| {
                    PluginCommand::Spawn(vec![
                        (PlanWrites::mark, Mark { kind, what }.to_words()),
                        (PlanWrites::tile, Tile { x, y, z }.to_words()),
                        (
                            PlanWrites::position,
                            Position {
                                z,
                                ..Position::at(x, y)
                            }
                            .to_words(),
                        ),
                    ])
                }));
                if let Some(z) = open {
                    (plan.open, plan.toward) = (true, z);
                }
            }
            plan.write(words);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// The tiles a roof presses on by more than `from` thousandths of what it
/// bears, each with by how much, as the Strain of each chunk has it
/// (D-518).
fn strained(strains: ColumnRef<'_>, from: u32) -> BTreeMap<Spot, u32> {
    entries(strains)
        .flat_map(|(_, words)| {
            let [cx, cy, z] = [0, 1, 2].map(|at| words[at].cast_signed());
            (0..SIDE)
                .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
                .map(move |(x, y)| {
                    let from = |chunk: i32, at: i32| chunk.saturating_mul(SIDE).saturating_add(at);
                    (from(cx, x), from(cy, y), z)
                })
                .filter_map(|at| Some((at, colony_core::strain::on(words, at)?)))
        })
        .filter(|&(_, strain)| strain > from)
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    /// The plan's setting `key`, as the composition gives it (D-390).
    fn plan_tuned(key: &str) -> u32 {
        colony_core::tuning::given::setting("plan", key)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap()
    }

    use super::*;

    /// Recipe `at` a workshop, making `makes` of `takes`.
    fn making(at: u32, takes: u32, makes: u32) -> Recipe {
        Recipe {
            at,
            takes,
            count: 1,
            makes,
            ..Recipe::default()
        }
    }

    #[test]
    fn the_plan_is_drawn_from_the_foot_of_the_stairs_the_colony_has_seen_down() {
        // D-467. A table on the surface, the colony to live two levels
        // down: with a stair down from each level between, the feet of
        // both seen, the plan is drawn from the foot of the one nearest
        // the table on the level it is to live on.
        let table = (5, 5, 0);
        let stairs: BTreeSet<Spot> = [(6, 5, 0), (6, 6, 1), (20, 6, 1)].into_iter().collect();
        let all = |_: Spot| true;
        assert_eq!(seat(table, &stairs, 2, all), Some((6, 6, 2)));
        // Not by a stair whose foot it has not seen, a cave's it has not
        // found; nor with a level between it has no stair down from; nor
        // once the table is down there.
        let near = |at: Spot| at != (6, 6, 2);
        assert_eq!(seat(table, &stairs, 2, near), Some((20, 6, 2)));
        assert_eq!(seat(table, &stairs, 2, |at| at.2 != 2), None);
        assert_eq!(seat(table, &stairs, 3, all), None);
        assert_eq!(seat((5, 5, 2), &stairs, 2, all), None);
    }

    #[test]
    fn the_plan_builds_the_workshop_whose_work_is_wanted_most_once_it_has_the_blocks() {
        // Workshop 7 makes cards, 70, of paper, 71, which 8 makes; 9 makes
        // nothing wanted.
        let recipes = [making(7, 71, 70), making(8, 0, 71), making(9, 0, 72)];
        let missing = [(7, 4), (8, 3), (9, 3)];
        let cards = [(70, 5)];
        assert_eq!(wanted_most(&missing, 4, &recipes, &cards), Some(7));
        assert_eq!(
            wanted_most(&missing, 3, &recipes, &cards),
            None,
            "it waits for the blocks"
        );
        // Wanted the more, what goes into cards comes first.
        let paper = [(70, 1), (72, 1), (70, 6)];
        assert_eq!(wanted_most(&missing, 4, &recipes, &paper), Some(7));
        let feeding = [(70, 5)];
        assert_eq!(
            wanted_most(&[(8, 3), (9, 3)], 3, &recipes, &feeding),
            Some(8),
            "what goes into cards"
        );
        // Wanting nothing, the first it has the blocks for.
        assert_eq!(wanted_most(&missing, 3, &recipes, &[]), Some(8));
    }

    #[test]
    fn short_of_rooms_only_a_workshop_asked_for_aloud_is_built() {
        let recipes = [making(4, 6, 20), making(5, 6, 21)];
        let missing = [(4, 3), (5, 3)];
        // Nobody asks: none, where `wanted_most` would build the first.
        assert_eq!(wanted_aloud(&missing, 3, &recipes, &[]), None);
        assert_eq!(wanted_most(&missing, 3, &recipes, &[]), Some(4));
        // Asked for what the second makes: that one (D-192).
        assert_eq!(wanted_aloud(&missing, 3, &recipes, &[(21, 2)]), Some(5));
        // Asked for what neither makes: none.
        assert_eq!(wanted_aloud(&missing, 3, &recipes, &[(99, 2)]), None);
    }

    #[test]
    fn a_dwarf_whose_trade_has_no_workshop_asks_for_one() {
        // A cook's recipes are all at the hearth, 7, not yet built: it
        // asks for what it would make there. The mason's work is at 8,
        // built (not missing): it asks for nothing.
        let cook = |at: u32, makes: u32| Recipe {
            role: roles::COOK,
            ..making(at, 0, makes)
        };
        let mason = |at: u32, makes: u32| Recipe {
            role: roles::MASON,
            ..making(at, 0, makes)
        };
        let recipes = [cook(7, 70), cook(7, 71), mason(8, 80)];
        let held = [
            colony_core::trades::bit(roles::COOK),
            colony_core::trades::bit(roles::MASON),
        ];
        assert_eq!(idle_wants(&held, &[(7, 4)], &recipes), vec![(70, 1)]);
        // With its workshop sited or built, it asks for nothing.
        assert_eq!(idle_wants(&held, &[], &recipes), vec![]);
        // Nor does one with no trade worked at a workshop.
        assert_eq!(idle_wants(&[0], &[(7, 4)], &recipes), vec![]);
        // Its want weighs for its workshop over one nobody asks for.
        assert_eq!(
            wanted_most(
                &[(6, 3), (7, 3)],
                3,
                &recipes,
                &idle_wants(&held, &[(6, 3), (7, 3)], &recipes)
            ),
            Some(7)
        );
    }

    /// The hearth's number.
    const HEARTH: u32 = 3;

    /// A cave of 9 by 7, rock but for the floor `open`, ore at `ore`, the
    /// drafting table at (1, 1).
    pub(super) fn survey(open: &[(i32, i32)], ore: &[(i32, i32)]) -> Survey {
        let rock = (0..7)
            .flat_map(|y| (0..9).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| !open.contains(&(x, y)))
            .collect();
        Survey {
            width: 9,
            height: 7,
            rock,
            ore: ore.iter().map(|&(x, y)| (x, y, 0)).collect(),
            known: None,
            air: BTreeSet::new(),
            solid: BTreeSet::new(),
            doorways: BTreeSet::new(),
            stairs: BTreeSet::new(),
            stalls: BTreeSet::new(),
            watered: BTreeSet::from([0]),
            wells: Vec::new(),
            marked: BTreeSet::new(),
            bays: BTreeSet::new(),
            space: colony_core::space::Space::default(),
            busy: BTreeSet::new(),
            to_dig: 0,
            digging: BTreeSet::new(),
            miners: Vec::new(),
            stood: Vec::new(),
            beds: Vec::new(),
            short_of_beds: false,
            living_below: false,
            table: (1, 1, 0),
            drafted: (1, 1, 0),
            settling: false,
            due_depth: 0,
            lacked: BTreeMap::new(),
            to_build: None,
            shops: Vec::new(),
            sited: BTreeSet::new(),
            site_blocks: BTreeMap::new(),
            spare: 0,
            blocks: 10,
            opening: None,
            piled: true,
            pile_wanted: None,
            pile_levels: BTreeSet::new(),
            paved: BTreeSet::new(),
            smoothed: BTreeSet::new(),
            strewn: BTreeSet::new(),
            torches: BTreeSet::new(),
            wards: Vec::new(),
            hurt: 0,
            coffers: BTreeSet::new(),
            unpaid: Vec::new(),
            coffer_blocks: 2,
            parched: false,
            water: waterworks::Waterworks::default(),
            farm: farm::Farm::default(),
            tidy: tidy::Tidy::default(),
            props: props::Props::default(),
            dead: Vec::new(),
            yard: BTreeSet::new(),
            hallowed: BTreeSet::new(),
            well_blocks: 4,
            wall_blocks: 1,
            door_blocks: 2,
            doors: BTreeSet::new(),
            walls: BTreeSet::new(),
            rooms: Vec::new(),
            kept: BTreeSet::new(),
            short_of_rooms: false,
            supplies: Vec::new(),
            footfall: Vec::new(),
            stair_marked: false,
            places: maps::Places::default(),
            mason: None,
            weights: Weights {
                trips: plan_tuned("trips"),
            },
            scoring: true,
            lineage: 0,
            ways: std::cell::OnceCell::new(),
            fields: std::cell::OnceCell::new(),
            levels: std::cell::RefCell::default(),
            joins: std::cell::RefCell::default(),
            reach: std::cell::RefCell::default(),
            weigh: false,
            economy: Economy::given(),
            furniture: furnish::Furniture::default(),
            districts: std::sync::Arc::default(),
            din: std::sync::Arc::default(),
            built_beds: BTreeSet::new(),
            wanted: Vec::new(),
            mint: None,
            tick: 0,
            seed: 0,
            dwarves: 1,
            bed_blocks: 2,
            floor_blocks: 1,
            torch_blocks: 1,
            idle_rooms: Vec::new(),
        }
    }

    #[test]
    fn a_level_flooded_once_finds_the_dwarf_shut_in_as_each_walking_its_way_did() {
        // D-452: the hall with a stair at its end, and a pocket of floor
        // apart in the rock. Of the dwarves standing, the first shut in is
        // the one in the pocket, its way out as `way_out` finds it; one in
        // the hall, or on a stair in the rock, is not.
        let open = [(1, 1), (2, 1), (3, 1), (6, 4), (7, 4)];
        let mut plan = survey(&open, &[]);
        plan.stairs = BTreeSet::from([(1, 1, 0), (5, 5, 0)]);
        let first = |plan: &Survey| plan.stood.iter().find_map(|&at| plan.way_out(at));
        plan.stood = vec![(2, 1, 0), (5, 5, 0), (7, 4, 0), (6, 4, 0)];
        assert!(plan.shut_in().is_some());
        assert_eq!(plan.shut_in(), first(&plan));
        assert_eq!(plan.shut_in(), plan.way_out((7, 4, 0)));
        plan.stood = vec![(2, 1, 0), (5, 5, 0)];
        assert_eq!(plan.shut_in(), None);
        assert_eq!(first(&plan), None);
    }

    #[test]
    fn the_flood_reaches_a_dwarf_at_the_far_end_of_a_long_corridor() {
        // D-455: a corridor a tile wide and 78 long, a stair at one end
        // and a dwarf at the other: the flood from the stair, which goes
        // only as far as it takes to reach who stands on the level,
        // reaches it, and it is not shut in. Asking for twice as many
        // tiles each time, it once looked for them in an empty queue all
        // but for ever, a tile or two of corridor each time.
        let open: Vec<(i32, i32)> = (1..9).map(|x| (x, 1)).collect();
        let mut plan = survey(&open, &[]);
        (plan.width, plan.height) = (80, 3);
        plan.stairs = BTreeSet::from([(1, 1, 0)]);
        plan.stood = vec![(78, 1, 0)];
        assert_eq!(plan.shut_in(), None);
        // The tiles of a level nearest a place off the map are those of
        // its near edge, with no ring walked on the way to it.
        let nearest: Vec<Spot> = plan.nearest((1_000_000, 1, 0)).take(2).collect();
        assert_eq!(nearest, vec![(78, 1, 0), (77, 1, 0)]);
        assert_eq!(plan.nearest((5, 1, 0)).next(), Some((5, 1, 0)));
    }

    #[test]
    fn heavy_traffic_far_from_the_only_stair_down_gets_another() {
        // Two open levels, 9 by 7, one stair between them at (2, 2), and the
        // traffic on the lower level at its far end: another stair, there,
        // spares the crossings more walk than the fetch of its blocks
        // (D-276). With nobody crossing, none.
        let planned = |crossings: u32| {
            let mut plan = survey(&HALL, &[]);
            plan.rock = TileSet::from([(0, 0, 1)]);
            plan.to_dig = plan.economy.dig_low;
            plan.stairs = BTreeSet::from([(2, 2, 0)]);
            plan.places.stair = vec![(2, 2, 0), (2, 2, 1)];
            plan.mason = Some((1, 2, 0));
            let tread = |steps: u32| Footfall {
                steps,
                ..Footfall::default()
            };
            plan.footfall = vec![
                ((2, 2, 0), tread(crossings)),
                ((2, 2, 1), tread(crossings)),
                ((7, 5, 1), tread(200)),
                ((6, 5, 1), tread(200)),
            ];
            plan
        };
        let stair_marked = |crossings: u32| {
            planned(crossings)
                .second_stair()
                .and_then(|marks| marks.first().copied())
                .map(|(_, _, at)| at)
        };
        let far = stair_marked(40).expect("another stair");
        // And it is the plan's next step, nothing pressing more.
        let next = planned(40).next();
        assert!(
            matches!(&next, Step::Marks(marks) if marks.iter().any(|&(kind, ..)| kind == STAIR_MARK)),
            "{next:?}"
        );
        assert!(far.0 >= 5 && far.2 == 0, "{far:?}");
        assert_eq!(stair_marked(0), None);
    }

    #[test]
    fn with_no_rock_to_dig_one_the_plan_builds_a_bedroom_walled_round() {
        // Open ground, 11 by 9, the anchor at (1, 1).
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = TileSet::new();
        // The drafting table, solid, at the anchor.
        plan.solid = BTreeSet::from([(1, 1, 0)]);
        plan.short_of_rooms = true;
        plan.to_dig = plan.economy.dig_low;
        // Its middle at (4, 3), the nearest whose five by five is all free
        // with the floor round it joined (D-192); the door on its left
        // side, nearest the anchor, facing right into it.
        let door = (2, 3, 0);
        let inside: BTreeSet<Spot> = square((4, 3, 0), 1).collect();
        let walls: Vec<(u32, u32, Spot)> = square((4, 3, 0), 2)
            .filter(|at| !inside.contains(at) && *at != door)
            .map(|at| (WALL_MARK, 0, at))
            .chain([(DOOR_MARK, 2, door), (BED_MARK, 0, (4, 3, 0))])
            .collect();
        // Fifteen walls of a block and a door of two take seventeen: with
        // one fewer in the mason's store, it marks none yet (D-191).
        plan.blocks = 16;
        assert_eq!(plan.next(), REST);
        plan.blocks = 17;
        assert_eq!(plan.next(), Step::Marks(walls));
    }

    #[test]
    fn a_room_built_on_open_ground_shuts_no_floor_away() {
        // Rock, but for a corridor along the middle row, 11 by 9.
        let mut plan = survey(&[], &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = (0..9)
            .flat_map(|y| (0..11).map(move |x| (x, y, 0)))
            .filter(|&(_, y, _)| y != 4)
            .collect();
        // Walled across the corridor, its two ends are cut apart.
        assert!(!plan.joined_round(&square((5, 4, 0), 2).collect()));
        // Open ground all round: the floor round it stays joined (D-192).
        plan.rock = TileSet::new();
        plan.forget();
        assert!(plan.joined_round(&square((5, 4, 0), 2).collect()));
    }

    #[test]
    fn a_room_built_on_open_ground_shuts_no_pool_or_pocket_away() {
        // Open ground, 11 by 9, a room five by five round (5, 4).
        let mut plan = survey(&[], &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = TileSet::new();
        let room: BTreeSet<Spot> = square((5, 4, 0), 2).collect();
        assert!(plan.joined_round(&room));
        // A pool beside it, whose only other sides are a workshop and
        // the walls of another room marked: walled in, it could be drunk
        // from nowhere (D-197). Before, the marked walls counted as floor
        // to walk through, and in the colony a pool was shut away so, and
        // every dwarf died of thirst.
        plan.solid = [(2, 4, 0), (1, 4, 0)].into_iter().collect();
        plan.marked = [(2, 3, 0), (2, 5, 0), (1, 3, 0), (1, 5, 0), (0, 4, 0)]
            .into_iter()
            .collect();
        plan.forget();
        assert!(!plan.joined_round(&room));
        // With a side of the pool left open, it is reached still.
        plan.marked.remove(&(2, 3, 0));
        plan.forget();
        assert!(plan.joined_round(&room));
    }

    #[test]
    fn a_bedrooms_door_opens_onto_floor_that_stays_floor() {
        // Open ground, 11 by 9, the drafting table at (1, 1): the bedroom
        // round (4, 3) has its door on its left, at (2, 3).
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = TileSet::new();
        plan.solid = BTreeSet::from([(1, 1, 0)]);
        plan.blocks = 17;
        let door = |plan: &Survey| {
            plan.built_bedroom((1, 1, 0))
                .unwrap()
                .into_iter()
                .find(|&(kind, ..)| kind == DOOR_MARK)
                .map(|(.., at)| at)
        };
        assert_eq!(door(&plan), Some((2, 3, 0)));
        // Its step, (1, 3), kept for the wall of another room: the door
        // goes on another side (D-197). Before, a door was marked facing
        // another room's wall, and the room was sealed once it was built.
        plan.kept.insert((1, 3, 0));
        assert!(door(&plan).is_some_and(|at| at != (2, 3, 0)));
    }

    #[test]
    fn nothing_is_built_on_the_step_of_a_door() {
        // Open ground; a door, built or marked, at (5, 4). The tiles
        // beside it are no place for a room, a bed or a site, that the
        // door open onto floor (D-197). Before, a bedroom's wall was
        // built across another's doorstep, and the dwarves inside died.
        let mut plan = survey(&[], &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = TileSet::new();
        assert!(plan.free((5, 3, 0)));
        plan.doorways.insert((5, 4, 0));
        assert!(!plan.free((5, 3, 0)));
        assert!(plan.free((5, 2, 0)));
    }

    #[test]
    fn short_of_rooms_the_plan_digs_a_bedroom_with_a_door_and_a_bed() {
        // A cave of 11 by 9, the hall along its top row.
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = (0..9)
            .flat_map(|y| (0..11).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| !HALL.contains(&(x, y)))
            .collect();
        plan.short_of_rooms = true;
        plan.to_dig = plan.economy.dig_low;
        // Its doorway below the hall's end, the room three by three
        // beyond, walled all round, the door facing down into it.
        let room: Vec<(u32, u32, Spot)> = square((3, 4, 0), 1)
            .chain([(3, 2, 0)])
            .map(|at| (DIG_MARK, 0, at))
            .chain([(DOOR_MARK, 3, (3, 2, 0)), (BED_MARK, 0, (3, 4, 0))])
            .collect();
        assert_eq!(plan.next(), Step::Marks(room));
        // Its walls kept, there is no room for one.
        plan.kept = square((3, 4, 0), 2).collect();
        plan.kept.extend(square((7, 4, 0), 2));
        assert_eq!(plan.next(), REST);
    }

    #[test]
    fn short_of_rooms_with_no_place_on_the_surface_the_plan_digs_a_bedroom_below() {
        // A cave of 11 by 9 of open floor, no rock to dig a bedroom into,
        // and too few blocks to wall one in; a stair down at (4, 3) to a
        // level all rock, its foot dug out.
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = (0..9)
            .flat_map(|y| (0..11).map(move |x| (x, y, 1)))
            .filter(|&at| at != (4, 3, 1))
            .collect();
        plan.stairs.insert((4, 3, 0));
        plan.short_of_rooms = true;
        plan.to_dig = plan.economy.dig_low;
        let door_below = |plan: &Survey| {
            matches!(plan.next(), Step::Marks(marks)
                if marks.iter().any(|&(of, _, (_, _, z))| of == DOOR_MARK && z == 1))
        };
        // A: open ground with room for one: it waits for the blocks to
        // wall it in on the surface, as before (D-191).
        assert!(!door_below(&plan));
        // B: trees every third tile, so that no five by five is free on
        // the surface: the bedroom is dug below, by the stair's foot, its
        // door there (D-199). Before, the plan dug a room for stone there,
        // with no door, and the colony stayed short of rooms.
        plan.solid = (1..9)
            .flat_map(|y| (1..11).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| x % 3 == 0 && y % 3 == 0)
            .collect();
        assert!(door_below(&plan));
    }

    #[test]
    fn short_of_rooms_the_plan_digs_a_bedroom_where_the_miners_work_below() {
        // As above: open ground with room to wall a bedroom in, too few
        // blocks to, and a stair down at (4, 3) to a level of rock, its
        // foot dug out.
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = (0..9)
            .flat_map(|y| (0..11).map(move |x| (x, y, 1)))
            .filter(|&at| at != (4, 3, 1))
            .collect();
        plan.stairs.insert((4, 3, 0));
        plan.short_of_rooms = true;
        plan.to_dig = plan.economy.dig_low;
        let door_below = |plan: &Survey| {
            matches!(plan.next(), Step::Marks(marks)
                if marks.iter().any(|&(of, _, (_, _, z))| of == DOOR_MARK && z == 1))
        };
        // A: nothing marked to dig below: it waits for the blocks to
        // wall one in on the surface (D-191).
        assert!(!door_below(&plan));
        // B: rock marked to dig below, where the miners work: the bedroom
        // is dug there, its door and bed four blocks where a walled one
        // takes seventeen (D-222). Before, the plan waited on the surface
        // for blocks the stairs and workshops took, and in iteration 10's
        // and the spills' runs the colony had two rooms for eight dwarves,
        // the miners climbing thirteen levels to their beds.
        plan.digging = BTreeSet::from([(4, 4, 1), (4, 5, 1)]);
        plan.marked.clone_from(&plan.digging);
        assert!(door_below(&plan));
    }

    #[test]
    fn short_of_rooms_the_plan_digs_a_bedroom_by_the_miners_at_work_now() {
        // Open ground with no rock to dig a bedroom into; a stair down at
        // (4, 3) to level 1, dug from its foot to a stair down at (6, 3),
        // and on level 2 the foot of that and a tile beside it, where a
        // miner is at work. Rock is still marked to dig on level 1, by the
        // first stair's foot, where digging was marked first.
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (13, 11);
        let dug = [(4, 3, 1), (5, 3, 1), (6, 3, 1), (6, 3, 2), (7, 3, 2)];
        plan.rock = [1, 2]
            .into_iter()
            .flat_map(|z| (0..11).flat_map(move |y| (0..13).map(move |x| (x, y, z))))
            .filter(|at| !dug.contains(at))
            .collect();
        plan.stairs.extend([(4, 3, 0), (6, 3, 1)]);
        plan.short_of_rooms = true;
        plan.to_dig = plan.economy.dig_low;
        plan.digging = BTreeSet::from([(4, 4, 1), (4, 5, 1), (4, 6, 1)]);
        plan.marked.clone_from(&plan.digging);
        plan.miners = vec![(7, 3, 2)];
        // The bedroom is dug where the miner is at work, on level 2
        // (D-229). Before, it went by the rock marked, on level 1: in
        // iteration 11's run the bedrooms were dug on levels 4 and 5 while
        // the miners worked on 24 to 29.
        let door_on = |plan: &Survey, level: i32| {
            matches!(plan.next(), Step::Marks(marks)
                if marks.iter().any(|&(of, _, (_, _, z))| of == DOOR_MARK && z == level))
        };
        assert!(door_on(&plan, 2) && !door_on(&plan, 1));
        // With no miner at work, by the rock marked, as before (D-222).
        plan.miners.clear();
        assert!(door_on(&plan, 1) && !door_on(&plan, 2));
    }

    /// A bedroom dug on level `z`, its door at (4, 3) opening down into
    /// it, its bed's place at (4, 5), and its rock to dig, each mark
    /// numbered from `first`: the door, the bed, then the rock.
    fn bedroom_marks(first: u32, z: i32) -> Vec<(u32, Mark, Spot)> {
        let mark = |kind, what| Mark { kind, what };
        [
            (mark(DOOR_MARK, 3), (4, 3, z)),
            (mark(BED_MARK, 0), (4, 5, z)),
        ]
        .into_iter()
        .chain(
            square((4, 5, z), 1)
                .chain(std::iter::once((4, 3, z)))
                .map(|at| (mark(DIG_MARK, 0), at)),
        )
        .zip(first..)
        .map(|((mark, at), slot)| (slot, mark, at))
        .collect()
    }

    #[test]
    fn a_bedroom_marked_below_is_withdrawn_once_every_miner_is_farther_than_a_bed_is_worth() {
        // A bedroom marked on level 5, nothing of it built: its door, its
        // bed's place and ten tiles of rock. A bed is worth seven levels'
        // climb at most (D-230).
        let marks = bedroom_marks(10, 5);
        let all: BTreeSet<u32> = marks.iter().map(|&(slot, ..)| slot).collect();
        let none = BTreeSet::new();
        // The miners at work twenty levels down: withdrawn, every mark of
        // it (D-233). Before, five doors marked on level 5 held the
        // colony's blocks and its count of rooms for an hour while the
        // miners dug on levels 24 to 41.
        assert_eq!(left_behind(&marks, &[(7, 3, 25)], &none, 7), all);
        // A miner at work four levels below it: kept.
        assert!(left_behind(&marks, &[(7, 3, 25), (7, 3, 9)], &none, 7).is_empty());
        // No miner at work below: kept, nothing is known of where they go.
        assert!(left_behind(&marks, &[(7, 3, 0)], &none, 7).is_empty());
        // A builder on its errand for its bed: kept.
        assert!(left_behind(&marks, &[(7, 3, 25)], &BTreeSet::from([11]), 7).is_empty());
        // Its bed built: kept.
        let bedless: Vec<_> = marks
            .iter()
            .copied()
            .filter(|&(slot, ..)| slot != 11)
            .collect();
        assert!(left_behind(&bedless, &[(7, 3, 25)], &none, 7).is_empty());
        // Walled round, a room on open ground: kept.
        let mut walled = marks.clone();
        walled.push((
            40,
            Mark {
                kind: WALL_MARK,
                what: 0,
            },
            (2, 7, 5),
        ));
        assert!(left_behind(&walled, &[(7, 3, 25)], &none, 7).is_empty());
    }

    /// A footfall at `at` of `count` thousandths of a thirst, each of a
    /// walk of a hundred tiles.
    pub(super) fn thirst(at: Spot, count: u32) -> (Spot, Footfall) {
        let tile = Footfall {
            x: at.0,
            y: at.1,
            z: at.2,
            thirst: count,
            thirst_walk: count / 10,
            ..Footfall::default()
        };
        (at, tile)
    }

    #[test]
    fn a_supply_stays_while_a_need_is_remembered_or_a_miner_works_on_its_level() {
        let supply = |slot, z| {
            let kind = SUPPLY_MARK;
            (slot, Mark { kind, what: 0 }, (3, 3, z))
        };
        let marks = [supply(1, 3), supply(2, 8), supply(3, 0)];
        let none = BTreeSet::new();
        let on_8 = needs_below(&[thirst((5, 5, 8), 1000), thirst((5, 5, 3), 999)]);
        // A need remembered on level 8, and not a whole one on 3: the
        // supply on 3 goes; the one on the surface never (D-246).
        assert_eq!(
            supplies_left(&marks, &on_8, &[], &none),
            BTreeSet::from([1])
        );
        // A need remembered on both, the miners all on 8: both stay.
        // Before, the one on 3 went at once, as no miner's nearest, and
        // was marked anew when they came back.
        let both = needs_below(&[thirst((5, 5, 8), 1000), thirst((5, 5, 3), 1000)]);
        assert!(supplies_left(&marks, &both, &[(5, 5, 8)], &none).is_empty());
        // A miner at work on 3, or one carrying a thing down to it, or
        // nothing remembered at all: it stays.
        assert!(supplies_left(&marks, &on_8, &[(5, 5, 3)], &none).is_empty());
        assert!(supplies_left(&marks, &on_8, &[], &BTreeSet::from([1])).is_empty());
        assert!(supplies_left(&marks, &[], &[], &none).is_empty());
    }

    /// A stair down at (4, 3) to level 1 of a cave 17 by 11, dug from its
    /// foot along row 3 to (12, 3); the surface open, a workshop at (1, 3),
    /// 13 tiles' walk and climb from the foot.
    pub(super) fn passage_below(footfall: &[(Spot, Footfall)]) -> Survey {
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (17, 11);
        plan.rock = (0..11)
            .flat_map(|y| (0..17).map(move |x| (x, y, 1)))
            .filter(|&(x, y, _)| !(y == 3 && (4..=12).contains(&x)))
            .collect();
        plan.stairs.insert((4, 3, 0));
        // Its floor channelled to build the stair.
        plan.air.insert((4, 3, 0));
        plan.to_dig = plan.economy.dig_low;
        plan.places.workshop = vec![(1, 3, 0)];
        plan.footfall = footfall.to_vec();
        plan
    }

    /// Where `plan` marks a thing of `kind` next, if it does.
    fn next_at(plan: &Survey, kind: u32) -> Option<Spot> {
        let marked = |at: &Spot| matches!(plan.next(), Step::Marks(marks) if marks.iter().any(|&(of, what, on)| (of, on) == (kind, *at) && (kind != SUPPLY_MARK || what == 0)));
        (0..2).flat_map(|z| plan.nearest((1, 1, z))).find(marked)
    }

    /// Where `plan` marks a supply next, if it does.
    fn supply_next(plan: &Survey) -> Option<Spot> {
        next_at(plan, SUPPLY_MARK)
    }

    #[test]
    fn a_supply_is_marked_where_it_spares_needs_more_walk_than_stocking_it_takes() {
        // A miner at work below, and no need struck there: none. Before,
        // one was marked by the miner at once, wherever it went (D-246).
        let mut plan = passage_below(&[]);
        plan.miners = vec![(8, 3, 1)];
        assert_eq!(supply_next(&plan), None);
        // A thirst at (8, 3) that cost a hundred tiles, a trip to stock it
        // of 17: there.
        let struck = [thirst((8, 3, 1), 1000)];
        assert_eq!(supply_next(&passage_below(&struck)), Some((8, 3, 1)));
        // Less than a whole need remembered: none.
        assert_eq!(supply_next(&passage_below(&[thirst((8, 3, 1), 999)])), None);
        // One that cost 15 tiles, less than the trip: none.
        let mut short = struck;
        short[0].1.thirst_walk = 15;
        assert_eq!(supply_next(&passage_below(&short)), None);
        // A supply on its level already, stocked for all at work there:
        // none; on another level, one.
        let mut supplied = passage_below(&struck);
        supplied.supplies = vec![(12, 3, 1)];
        assert_eq!(supply_next(&supplied), None);
        supplied.supplies = vec![(8, 3, 0)];
        assert_eq!(supply_next(&supplied), Some((8, 3, 1)));
        // No workshop to stock it from: none.
        let mut storeless = passage_below(&struck);
        storeless.places.workshop.clear();
        assert_eq!(supply_next(&storeless), None);
    }

    #[test]
    fn a_supply_goes_where_it_spares_the_needs_remembered_the_most_walk() {
        // A little thirst at (6, 3), much at (11, 3) and (12, 3).
        let mut plan = passage_below(&[
            thirst((6, 3, 1), 1000),
            thirst((11, 3, 1), 9000),
            thirst((12, 3, 1), 9000),
        ]);
        assert_eq!(supply_next(&plan), Some((11, 3, 1)));
        // Only looking whether one is wanted, the first worth it will do.
        plan.scoring = false;
        assert_eq!(supply_next(&plan), Some((6, 3, 1)));
    }

    #[test]
    fn a_site_goes_where_it_spares_the_traffic_the_most_walk() {
        // A hall seven by three, the drafting table at its west end.
        let hall: Vec<(i32, i32)> = (1..=3).flat_map(|y| (1..=7).map(move |x| (x, y))).collect();
        let tabled = || {
            let mut plan = survey(&hall, &[]);
            plan.to_build = Some(HEARTH);
            plan.table = (1, 2, 0);
            plan.solid.insert((1, 2, 0));
            plan.places.workshop = vec![(1, 2, 0)];
            plan
        };
        let site_x = |plan: &Survey| next_at(plan, SITE_MARK).map(|(x, ..)| x);
        // No traffic: by the table, as before.
        assert!(site_x(&tabled()).is_some_and(|x| x <= 3));
        // The dwarves' traffic at the east end, (7, 2): by it, sparing
        // their walk to a workshop (D-245). Before, by the table whatever
        // the dwarves walked.
        let mut busy = tabled();
        busy.footfall = vec![(
            (7, 2, 0),
            Footfall {
                x: 7,
                y: 2,
                steps: 50,
                ..Footfall::default()
            },
        )];
        assert!(site_x(&busy).is_some_and(|x| x >= 6), "{:?}", busy.next());
        // The mason's bench at the table: the one fetch of the blocks
        // weighs against the ten trips, which still spare more.
        busy.mason = Some((1, 2, 0));
        assert!(site_x(&busy).is_some_and(|x| x >= 6));
        // With no trip weighed, the fetch alone: by the bench.
        busy.weights.trips = 0;
        assert!(site_x(&busy).is_some_and(|x| x <= 3));
    }

    #[test]
    fn the_blocks_a_rooms_marks_take_are_kept_from_a_workshop() {
        // Two doors marked, two blocks each, a bed, two, and three walls,
        // one each: nine kept (D-223).
        assert_eq!(promised(&[(2, 2), (1, 2), (3, 1)]), 9);
        assert_eq!(promised(&[]), 0);
    }

    fn digs(tiles: &[(i32, i32)]) -> Step {
        Step::Marks(
            tiles
                .iter()
                .map(|&(x, y)| (DIG_MARK, 0, (x, y, 0)))
                .collect(),
        )
    }

    /// Floor along the top row, (1, 1) to (3, 1).
    const HALL: [(i32, i32); 3] = [(1, 1), (2, 1), (3, 1)];

    #[test]
    fn a_workshop_follows_the_dwarves_down_and_the_old_one_is_taken_apart() {
        // D-296: a hall on the first level with the hearth, used, and the
        // table, the level below open and the dwarves walking there:
        // another hearth is sited below, once the mason's store has its
        // blocks.
        let hall: Vec<(i32, i32)> = (1..=5).flat_map(|y| (1..=7).map(move |x| (x, y))).collect();
        let mut plan = survey(&hall, &[]);
        plan.shops = vec![(HEARTH, (2, 2, 0)), (DRAFTING_TABLE, (1, 1, 0))];
        plan.site_blocks = BTreeMap::from([(HEARTH, 4), (DRAFTING_TABLE, 4)]);
        plan.spare = 4;
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        let walked = vec![
            ((4, 3, 1), tread(100)),
            ((2, 3, 0), tread(10)),
            ((1, 2, 0), tread(10)),
        ];
        plan.footfall = walked.clone();
        let built = plan.expand().unwrap();
        assert!(
            matches!(built[..], [(SITE_MARK, HEARTH, (_, _, 1))]),
            "{built:?}"
        );
        // Short of blocks, with no bay free below, nobody walking below,
        // nobody using the hearth, or one sited already: none.
        plan.spare = 3;
        assert_eq!(plan.expand(), None);
        plan.spare = 4;
        let bays = std::mem::take(&mut plan.bays);
        plan.bays = (0..7)
            .flat_map(|y| (0..9).map(move |x| (x, y, 1)))
            .collect();
        assert_eq!(plan.expand(), None);
        plan.bays = bays;
        plan.footfall = vec![((2, 3, 0), tread(10))];
        assert_eq!(plan.expand(), None);
        plan.footfall = vec![((4, 3, 1), tread(100))];
        assert_eq!(plan.expand(), None);
        plan.footfall = walked.clone();
        plan.sited.insert(HEARTH);
        assert_eq!(plan.expand(), None);
        plan.sited.clear();
        // The colony moved below to live, its table there: the hearth is
        // sited by it, though the dwarves walk most on the surface
        // (D-426).
        let table = plan.table;
        plan.table = (4, 3, 1);
        plan.footfall = vec![((2, 3, 0), tread(100)), ((1, 2, 0), tread(10))];
        plan.forget();
        let built = plan.expand().unwrap();
        assert!(
            matches!(built[..], [(SITE_MARK, HEARTH, (_, _, 1))]),
            "{built:?}"
        );
        plan.table = table;
        plan.footfall = walked.clone();
        plan.forget();
        // Built below: the table, used too, next to be built below (D-297);
        // but first the hearth on the surface taken apart, one at a time.
        plan.shops.push((HEARTH, (4, 3, 1)));
        assert!(
            matches!(
                plan.expand().as_deref(),
                Some([(SITE_MARK, DRAFTING_TABLE, (_, _, 1))])
            ),
            "{:?}",
            plan.expand()
        );
        assert_eq!(
            plan.next(),
            Step::Marks(vec![(APART_MARK, HEARTH, (2, 2, 0))])
        );
        plan.marked.insert((2, 2, 0));
        assert_eq!(plan.take_apart(), None);
        plan.marked.clear();
        // Two below, one walked to and one not: the one not.
        plan.shops = vec![(HEARTH, (2, 2, 1)), (HEARTH, (5, 3, 1))];
        plan.footfall = vec![((5, 3, 1), tread(50))];
        assert_eq!(
            plan.take_apart(),
            Some(vec![(APART_MARK, HEARTH, (2, 2, 1))])
        );
        // D-407: but not while the one walked to is busy: the other was
        // built for the work it has more of.
        plan.busy.insert((5, 3, 1));
        assert_eq!(plan.take_apart(), None);
        plan.busy.clear();
        // The table below, the plan is drawn from there (D-297): what it
        // reaches below, and the level above by the stairs only.
        let table = plan.table;
        plan.table = (4, 3, 1);
        plan.forget();
        assert!(plan.reached(1).contains(&(4, 4, 1)));
        assert!(plan.reached(0).is_empty());
        plan.stairs.insert((2, 3, 0));
        plan.forget();
        assert!(plan.reached(0).contains(&(2, 3, 0)));
        // Two levels up from the table, the way worked out level by level
        // (D-411): the level between reaches nothing, and so neither does
        // the one above it.
        plan.table = (4, 3, 2);
        plan.forget();
        assert!(plan.reached(0).is_empty());
        plan.stairs.clear();
        plan.forget();
        plan.table = table;
        plan.forget();
        // Neither walked to, or but one: none.
        plan.footfall.clear();
        assert_eq!(plan.take_apart(), None);
        plan.shops.truncate(1);
        assert_eq!(plan.take_apart(), None);
    }

    #[test]
    fn the_plan_seeks_only_ore_it_knows_and_goes_to_see_what_it_does_not() {
        // D-293: the level known but for (3, 3): no ore known, a corridor
        // to that tile, the nearest unknown, to see what is there.
        let level = |z: i32| (0..7).flat_map(move |y| (0..9).map(move |x| (x, y, z)));
        let mut plan = survey(&HALL, &[]);
        plan.known = Some(level(0).filter(|&at| at != (3, 3, 0)).collect());
        assert_eq!(plan.next(), digs(&[(3, 2), (3, 3)]));
        // (3, 2) marked and not yet dug: the corridor goes from the floor
        // round it, not on from the mark, under fog, where no miner would
        // go to dig it.
        let mut marked = survey(&HALL, &[]);
        marked.known = Some(level(0).filter(|&at| at != (3, 3, 0)).collect());
        marked.marked.insert((3, 2, 0));
        marked.to_dig = 1;
        assert_eq!(
            marked.prospect(),
            Some(vec![
                (DIG_MARK, 0, (2, 2, 0)),
                (DIG_MARK, 0, (2, 3, 0)),
                (DIG_MARK, 0, (3, 3, 0)),
            ])
        );
        // All of it known: nothing to go and see.
        plan.known = Some(level(0).collect());
        assert_eq!(plan.prospect(), None);
        // A level below no dwarf has seen: a way down to it; and seen, with
        // no ore known there, all the same (D-492).
        plan.rock.extend(level(1));
        assert_eq!(plan.next(), Step::Open(1));
        plan.known = Some(level(0).chain(level(1)).collect());
        assert_eq!(plan.next(), Step::Open(1));
        // Due two levels down by now, the level below comes before ore
        // above; of the levels, those with the ores it lacks first.
        plan.rock.extend(level(-1));
        plan.ore.insert((3, 3, -1));
        plan.forget();
        assert_eq!(plan.unreached(), Some(-1), "ore it knows");
        plan.due_depth = 2;
        assert_eq!(plan.unreached(), Some(1), "due");
        assert_eq!(plan.sought(), vec![0, 1, -1]);
        plan.lacked = BTreeMap::from([(0, 1), (1, 3)]);
        assert_eq!(plan.sought(), vec![1, 0, -1]);
        // Floor it does not know is no floor to build on.
        plan.known = Some(BTreeSet::new());
        assert!(!plan.floor((1, 1, 0)));
    }

    #[test]
    fn the_plan_digs_a_corridor_to_the_nearest_ore_and_its_vein() {
        // Ore two tiles below the hall's end, a vein of two.
        let plan = survey(&HALL, &[(3, 3), (4, 3)]);
        assert_eq!(plan.next(), digs(&[(3, 2), (3, 3), (4, 3)]));
        // No ore on its level, some on the level below: a way down.
        let mut below = survey(&HALL, &[]);
        below
            .rock
            .extend((0..7).flat_map(|y| (0..9).map(move |x| (x, y, 1))));
        below.ore.insert((4, 4, 1));
        assert_eq!(below.next(), Step::Open(1));
        // Short of the two blocks a stair down takes, or the way down
        // already said: a room meanwhile.
        below.opening = Some(1);
        assert!(matches!(below.next(), Step::Marks(_)));
        below.opening = None;
        below.blocks = 1;
        assert!(matches!(below.next(), Step::Marks(_)));
        // No ore anywhere: a room by the drafting table, at (1, 1).
        let room = [
            (1, 2),
            (2, 2),
            (3, 2),
            (1, 3),
            (2, 3),
            (3, 3),
            (1, 4),
            (2, 4),
            (3, 4),
        ];
        assert_eq!(survey(&HALL, &[]).next(), digs(&room));
    }

    #[test]
    fn a_room_for_a_workshops_bay_below_is_dug_before_another_corridor_to_ore() {
        // D-306: ore two tiles below the hall, so a corridor is wanted;
        // the hearth used, the dwarves walking below in a narrow way with
        // no bay free: the room for one is dug below first. Before, the
        // corridor came first, and kept enough marked that the room never
        // was.
        let mut plan = survey(&HALL, &[(3, 3), (4, 3)]);
        plan.rock.extend(
            (0..7)
                .flat_map(|y| (0..9).map(move |x| (x, y, 1)))
                .filter(|&(x, y, _)| !((y == 3 && (2..=6).contains(&x)) || (x == 2 && y < 3))),
        );
        // A stair down from the hall to a way joining the narrow one.
        plan.stairs.insert((2, 1, 0));
        plan.shops = vec![(HEARTH, (2, 2, 0)), (DRAFTING_TABLE, (1, 1, 0))];
        plan.site_blocks = BTreeMap::from([(HEARTH, 4), (DRAFTING_TABLE, 4)]);
        plan.spare = 4;
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![((4, 3, 1), tread(100)), ((2, 2, 0), tread(10))];
        let below = |step: &Step| match step {
            Step::Marks(marks) => marks
                .iter()
                .all(|&(kind, _, (_, _, z))| kind == DIG_MARK && z == 1),
            _ => false,
        };
        assert!(below(&plan.next()), "{:?}", plan.next());
        assert!(!below(&Step::Open(1)));
        // With enough marked, neither.
        plan.to_dig = plan.economy.dig_low;
        assert_eq!(plan.next(), REST);
    }

    #[test]
    fn with_rock_still_marked_the_plan_waits_before_opening_a_way() {
        let mut plan = survey(&HALL, &[]);
        plan.to_dig = 2;
        plan.marked.insert((2, 2, 0));
        assert_eq!(plan.next(), REST);
        assert_eq!(survey(&HALL, &[(3, 3)]).next(), digs(&[(3, 2), (3, 3)]));
        let mut busy = survey(&HALL, &[(3, 3)]);
        busy.to_dig = busy.economy.dig_low;
        assert_eq!(busy.next(), REST, "enough marked");
    }

    #[test]
    fn short_of_beds_the_plan_marks_a_place_by_the_first_bed_or_digs_a_room_there() {
        let mut plan = survey(&HALL, &[]);
        plan.short_of_beds = true;
        plan.beds = vec![(3, 1, 0)];
        assert_eq!(plan.next(), Step::Marks(vec![(BED_MARK, 0, (2, 1, 0))]));
        // The hall full: a room dug beside the bed.
        plan.beds = vec![(1, 1, 0), (2, 1, 0), (3, 1, 0)];
        let room = [
            (1, 2),
            (2, 2),
            (3, 2),
            (1, 3),
            (2, 3),
            (3, 3),
            (1, 4),
            (2, 4),
            (3, 4),
        ];
        assert_eq!(plan.next(), digs(&room));
    }

    /// Level `z` of the cave all rock, with ore at `ore` on it.
    fn solid_level(plan: &mut Survey, z: i32, ore: (i32, i32)) {
        plan.rock
            .extend((0..7).flat_map(|y| (0..9).map(move |x| (x, y, z))));
        plan.ore.insert((ore.0, ore.1, z));
    }

    #[test]
    fn on_another_level_the_plan_digs_from_the_foot_of_its_stair() {
        // No ore on the cave's level; a stair down at (2, 1), its foot dug
        // out, and ore two tiles below the foot.
        let mut plan = survey(&HALL, &[]);
        solid_level(&mut plan, 1, (2, 3));
        plan.rock.remove(&(2, 1, 1));
        plan.stairs.insert((2, 1, 0));
        let dig = |at: (i32, i32)| (DIG_MARK, 0, (at.0, at.1, 1));
        assert_eq!(plan.next(), Step::Marks(vec![dig((2, 2)), dig((2, 3))]));
    }

    #[test]
    fn a_cave_below_that_no_stair_of_the_colonys_joins_is_not_dug_from() {
        // As above, and on the level below that a cave of two tiles with
        // a passage down in it, ore beside it, which no stair from the
        // colony's levels reaches. The plan digs from the foot of its own
        // stair, not from the cave (D-207). Before, a stair on a level was
        // enough for its floor to count as reached: in iteration 8's run
        // the plan marked rock on level 12 from such a cave, which no
        // miner could reach, and mining stopped for the last half hour.
        let mut plan = survey(&HALL, &[]);
        solid_level(&mut plan, 1, (2, 3));
        plan.rock.remove(&(2, 1, 1));
        plan.stairs.insert((2, 1, 0));
        solid_level(&mut plan, 2, (6, 3));
        plan.rock.remove(&(6, 4, 2));
        plan.rock.remove(&(6, 5, 2));
        plan.stairs.insert((6, 4, 2));
        let dig = |at: (i32, i32)| (DIG_MARK, 0, (at.0, at.1, 1));
        assert_eq!(plan.next(), Step::Marks(vec![dig((2, 2)), dig((2, 3))]));
    }

    #[test]
    fn with_its_pools_low_the_plan_marks_a_well_and_its_pipes_once_it_has_the_blocks() {
        // A hall of three rows, a spring at its east end (D-503): the well
        // on the free tile nearest the table that, with the pipes to it in
        // the way (D-510), cuts no way off: any nearer they would part the
        // hall's north side from its south.
        let hall: Vec<(i32, i32)> = (1..=3).flat_map(|y| (1..=7).map(move |x| (x, y))).collect();
        let mut plan = survey(&hall, &[]);
        waterworks::tests::dry(&mut plan, (7, 2, 0));
        let well = |step: Step| -> Vec<Spot> {
            let Step::Marks(marks) = step else {
                return Vec::new();
            };
            let wells = marks.iter().filter(|mark| mark.0 == WELL_MARK);
            wells.map(|mark| mark.2).collect()
        };
        assert_eq!(well(plan.next()), [(4, 2, 0)]);
        // D-466: a well fed at (1, 1), and wells kept four tiles apart: the
        // next goes at the hall's other end, not beside it; a well on
        // another level is no matter.
        plan.wells = vec![(1, 1, 0), (5, 1, 1)];
        plan.solid.insert((1, 1, 0));
        plan.water.low = false;
        plan.water.pipes = (1..=6).map(|x| (x, 2, 0)).collect();
        plan.water.valves = BTreeSet::from([(6, 2, 0)]);
        plan.economy.well_apart = 4;
        assert_eq!(well(plan.next()), [(5, 1, 0)]);
        assert!(plan.well_apart((5, 1, 0)) && !plan.well_apart((2, 1, 0)));
        // Short of the blocks, none.
        plan.blocks = plan.well_blocks - 1;
        assert_eq!(well(plan.next()), []);
    }

    #[test]
    fn with_no_ore_anywhere_the_plan_digs_a_room_for_stone_by_its_deepest_stair() {
        // A stair down at (2, 1) to a level all rock, its foot dug out,
        // and no ore on either: a room by the foot, on the level below.
        let mut plan = survey(&HALL, &[]);
        solid_level(&mut plan, 1, (2, 3));
        plan.ore.clear();
        plan.rock.remove(&(2, 1, 1));
        plan.stairs.insert((2, 1, 0));
        let step = plan.next();
        assert!(
            matches!(&step, Step::Marks(marks) if !marks.is_empty() && marks.iter().all(|&(_, _, (_, _, z))| z == 1)),
            "{step:?}"
        );
    }

    #[test]
    fn a_workshop_nobody_asks_for_is_worth_what_it_would_make_of_the_stock() {
        // D-361: workshop 7 smelts two of ore 70, worth 2 each, into a bar
        // 71 worth 10; nine of the ore lie unused: four makings, each
        // adding 6, 24. With none lying, or none at all, nothing.
        let mut smelt = making(7, 70, 71);
        smelt.count = 2;
        let worth = |kind: u32| if kind == 71 { 10 } else { 2 };
        let stock = BTreeMap::from([(70, 9)]);
        assert_eq!(stock_worth(7, &[smelt], &stock, &worth), 24);
        assert_eq!(stock_worth(7, &[smelt], &BTreeMap::new(), &worth), 0);
        assert_eq!(stock_worth(8, &[smelt], &stock, &worth), 0);
        // A making worth less than what it takes adds nothing.
        let cheap = |kind: u32| if kind == 70 { 20 } else { 1 };
        assert_eq!(stock_worth(7, &[smelt], &stock, &cheap), 0);
    }

    #[test]
    fn the_budget_is_a_share_of_the_gold_held_and_the_wages_paid_out() {
        // Six coins held, twelve paid out each payday, ten paydays a
        // horizon, half for building, a thousand ticks a coin: half of 126
        // coins' work. Before, half of the six held.
        assert_eq!(allowance(6, 12, (18_000, 1800), 500, 1000), Some(63_000));
        assert_eq!(allowance(6, 0, (18_000, 1800), 500, 1000), None);
        assert_eq!(allowance(6, 12, (18_000, 0), 500, 1000), Some(3000));
    }

    #[test]
    fn a_footprint_with_one_side_of_floor_and_nothing_solid_beside_keeps_it_joined() {
        // D-359: the west end of a corridor one wide: one side of floor,
        // found at once.
        let corridor: Vec<(i32, i32)> = (1..=5).map(|x| (x, 1)).collect();
        let plan = survey(&corridor, &[]);
        assert!(plan.joined_round(&BTreeSet::from([(1, 1, 0)])));
    }

    #[test]
    fn with_no_ore_and_no_rock_to_dig_a_room_in_the_plan_rests() {
        // The hall with no rock round it at all: no room for stone to dig,
        // and nothing else to do.
        let mut plan = survey(&HALL, &[]);
        plan.ore.clear();
        plan.rock.clear();
        plan.to_dig = 0;
        assert_eq!(plan.next(), REST);
    }

    #[test]
    fn a_site_that_would_shut_a_solid_thing_off_from_the_floor_keeps_nothing_joined() {
        // A corridor one wide, a solid thing at its west end: a site beside
        // it leaves it no side of floor to be reached from.
        let corridor: Vec<(i32, i32)> = (1..=5).map(|x| (x, 1)).collect();
        let mut plan = survey(&corridor, &[]);
        plan.solid.insert((1, 1, 0));
        assert!(!plan.keeps_joined((2, 1, 0)));
        assert!(plan.keeps_joined((5, 1, 0)));
    }

    #[test]
    fn the_plan_opens_a_way_up_only_with_four_blocks_for_the_stair_and_a_stool() {
        // Ore only on the level above.
        let mut plan = survey(&HALL, &[]);
        solid_level(&mut plan, -1, (4, 4));
        plan.blocks = 4;
        assert_eq!(plan.next(), Step::Open(-1));
        plan.blocks = 3;
        assert!(matches!(plan.next(), Step::Marks(_)), "a room first");
    }

    #[test]
    fn a_crowd_has_rock_marked_for_each_of_it() {
        // D-426: the setting's, or one a dwarf.
        let mut plan = survey(&HALL, &[]);
        plan.dwarves = 4;
        assert_eq!(plan.dig_low(), plan.economy.dig_low);
        plan.dwarves = 60;
        assert_eq!(plan.dig_low(), 60);
    }

    #[test]
    fn with_no_stockpile_the_plan_marks_one_by_the_drafting_table() {
        let mut plan = survey(&HALL, &[]);
        plan.piled = false;
        let pile = |x| (PILE_MARK, 0, (x, 1, 0));
        assert_eq!(plan.next(), Step::Marks(vec![pile(1), pile(2), pile(3)]));
    }

    #[test]
    fn a_site_goes_against_a_wall_where_it_cuts_no_way_off_and_never_at_a_dead_end() {
        // A corridor (1, 3) to (5, 3), and a passage up from its middle
        // to (3, 1); the table in the middle. Each tile nearer it joins
        // two ways, and the ends are dead ends, where digging on past a
        // site would shut a dwarf away once it is built (D-138): a room
        // is dug first.
        let open = [(1, 3), (2, 3), (3, 3), (4, 3), (5, 3), (3, 2), (3, 1)];
        let mut plan = survey(&open, &[]);
        plan.to_build = Some(HEARTH);
        plan.table = (3, 3, 0);
        let step = plan.next();
        assert!(
            matches!(&step, Step::Marks(marks) if marks.iter().all(|&(kind, ..)| kind == DIG_MARK)),
            "{step:?}"
        );
        // A hall seven by three, the table's bay at its west end: the
        // site is the middle of the free bay three by three beside it, a
        // workshop walked through (D-292).
        let hall: Vec<(i32, i32)> = (1..=3).flat_map(|y| (1..=7).map(move |x| (x, y))).collect();
        let mut plan = survey(&hall, &[]);
        plan.to_build = Some(HEARTH);
        plan.table = (2, 2, 0);
        plan.bays = square((2, 2, 0), 1).collect();
        assert_eq!(
            plan.next(),
            Step::Marks(vec![(SITE_MARK, HEARTH, (5, 2, 0))])
        );
        // With that bay taken too, no bay is left: a room is dug, rock
        // beside a site as any other.
        plan.bays.extend(square((5, 2, 0), 1));
        let step = plan.next();
        assert!(
            matches!(&step, Step::Marks(marks) if marks.iter().all(|&(kind, ..)| kind == DIG_MARK)),
            "{step:?}"
        );
        assert!(plan.unmarked_rock((5, 4, 0)));
        // Nothing else goes in a bay.
        assert!(!plan.free((5, 1, 0)));
    }
}
