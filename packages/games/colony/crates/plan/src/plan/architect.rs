//! The architect weighs its options (D-332). Each spell of drafting it
//! lists what the colony lacks, draws the layouts that would answer each,
//! prices every one, and marks the one worth the most for its price that
//! the colony can afford; it rests when none is worth its price.
//!
//! - **Layouts.** Rooms and workshops' bays are laid out by wave function
//!   collapse ([`colony_core::layout`]): a pattern round each of the nearest
//!   places that would take it, its cells' tiles cut down by the ground,
//!   then solved, the maps weighing each tile (a door where the dwarves
//!   walk); a layout that would shut floor away, or open onto floor the
//!   colony does not reach, is let go. Corridors, supplies, wells,
//!   stairs and stockpiles are the plan's own places as before.
//! - **Worth and price** are in ticks of a dwarf's work. What the dwarves
//!   ask for is worth its bids at the wage a coin pays for; walk spared,
//!   the walk; mood, the work a better mood brings, as a dwarf's drive to
//!   work is half again as strong at its best and half as strong at its
//!   worst (`mood_scale` in `data/minds/dwarf.ron`). A layout costs the
//!   work to dig it, make its blocks, fetch them and build.
//! - **The budget**: the blocks the mason's store has to spare, and of
//!   the work the coffer pays for, the share the dwarves voted for
//!   building, less what the marks not yet done will take. Needs whose
//!   lack harms more than mood, a bed for each dwarf, the mint while the
//!   coffer is empty, a stockpile, are must-haves: first, whatever they
//!   are worth, while the blocks last.

use super::*;

/// Furniture put where it serves (D-498).
pub mod farm;
pub mod furnish;
pub mod graves;
pub mod props;
pub mod tidy;
pub mod waterworks;
pub mod whim;

use antwika_domain::rng::random_u32;
use colony_core::district::{LIVING, STORES};
use colony_core::layout::{self, FLOOR, NO_MARK, Pattern, ROCK, RULES, Region, TAKEN, tiles};

/// What the plan prices its options by (D-332), each in ticks of a
/// dwarf's work, as its settings and the colony's books say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Economy {
    /// The ticks over which what a layout brings counts.
    pub horizon: u32,
    /// The work to dig a tile of rock, to build a thing, and to make a
    /// block at the mason's bench (its recipe's work).
    pub dig: u32,
    pub build: u32,
    pub block: u32,
    /// The work a coin pays for: the ticks the dwarves worked for each
    /// coin of wages at the last payday, or as the settings say.
    pub coin: u32,
    /// The work the budget allows: the voted share of the coffer's free
    /// gold, at the wage; none while no wage was paid, so nothing is.
    pub allowance: Option<u64>,
    /// The work the marks not yet done will take.
    pub committed: u64,
    /// How much a dwarf's mood is lifted, on the average over the
    /// horizon, by a home of its own, and by clean water to drink.
    pub home_mood: u32,
    pub clean_mood: u32,
    /// How much a thing built finer than rock as dug, a wall or a floor
    /// of stone, lifts the mood of a dwarf who sees it, and how many of
    /// the finest it sees it takes in (D-333).
    pub finish_mood: u32,
    pub seen: u32,
    /// What a tile of ore is worth, and a tile of rock dug for its stone.
    pub ore: u32,
    pub stone: u32,
    /// How much more ore is worth for each kind of it on its level the
    /// colony lacks, in times (D-492).
    pub ore_lacked: u32,
    /// One tile of rock dug in so many leaves a stone (D-193), as `dig`'s
    /// settings say.
    pub stone_odds: u32,
    /// How many places a layout is drawn at, and how many draws each.
    pub anchors: u32,
    pub seeds: u32,
    /// What a tile of a room's floor is worth, in coins, and what the
    /// richest grown dwarf has to pay for a room with (D-347).
    pub floor: u32,
    pub means: u32,
    /// What a bay is worth for each workshop of its own kind near it, a
    /// tile apart at most, as their hands and loads are shared; and what
    /// it costs for each of another kind whose bay it touches, whose
    /// traffic walks through its work (D-352). In ticks of work.
    pub kin: u32,
    pub crowd: u32,
    /// How far apart, in tiles between their middles, a workshop keeps
    /// from one of another zone, and a loud one from a bed, and what each
    /// nearer costs a bay, in ticks of work (D-421).
    pub zone_apart: u32,
    pub loud_apart: u32,
    pub zone: u32,
    pub loud: u32,
    /// How much more a room is worth for each of its edges in line with
    /// a room's beside it, in thousandths of its worth (D-355, D-362).
    pub order: u32,
    /// What a step on a passage one wide is worth widening it by, in ticks
    /// of work (D-370); none, never.
    pub widen: u32,
    /// How long a passage dug for another way through may be, in tiles
    /// (D-494); none, none is dug.
    pub short_most: i32,
    /// How many times as far to walk as through it the way it spares is
    /// (D-494).
    pub short_walk: u32,
    /// And how far to walk at the least, in tiles.
    pub short_least: u32,
    /// The most stone blocks the mason's store keeps, as its recipes say:
    /// what takes more is not saved up for (D-460).
    pub store: u32,
    /// The side of the squares of the architect's frame, in tiles, their
    /// lines counted in (D-460); none or one, it draws on no frame.
    pub frame: i32,
    /// What a room costs for each tile it lies from where the dwarves
    /// come onto its level, in ticks of work: their walks home (D-460).
    pub home_far: u32,
    /// What a bay is worth for each workshop that stands as its mirror
    /// across an avenue of the frame, in ticks of work (D-460).
    pub balance: u32,
    /// The walk a level's climb weighs as, in tiles (D-146); a stair's
    /// work and blocks (D-116); the rock left marked below which more is
    /// marked (D-127); and a plan's drafting work (D-157).
    pub climb: u32,
    pub stair_work: u32,
    pub stair_blocks: u32,
    pub dig_low: usize,
    pub draft_work: u32,
    /// How far a room the plan digs reaches each way from its middle.
    pub room: i32,
    /// The rock the colony has mined, and the ore of it (D-395).
    pub rock_dug: u64,
    pub ore_dug: u64,
    /// How deep the colony goes to live (D-426): none, it stays where its
    /// drafting table is.
    pub home_depth: i32,
    /// What a bay costs, in ticks of work, for each time busier its tiles
    /// are than the level's floor on the whole, and for each thing lying
    /// about near it (D-427).
    pub throng: u32,
    pub litter: u32,
    /// How far apart torches are set below, and what one lifts the mood of
    /// a dwarf who walks in its light, as a home does (D-427).
    pub torch_apart: u32,
    pub light_mood: u32,
    /// How far a torch lights, and the ticks between two halvings of the
    /// maps' counts, which a dwarf's time in the dark is told by (D-483).
    pub torch_light: u32,
    pub fade_every: u32,
    /// The ticks spent in the dark at a place, as the maps remember them,
    /// that are due a torch with the architect's next step (D-484).
    pub torch_due: u32,
    /// What it costs to place a thing outside the area its level is laid
    /// out for, in ticks of work (D-501).
    pub district: u32,
    /// The noise past which a bed is out of place, and what sleeping in
    /// calm lifts a dwarf's mood by, on the average (D-502).
    pub din_most: u32,
    pub calm_mood: u32,
    /// How far apart the colony's wells are built, in tiles (D-466).
    pub well_apart: i32,
    /// How many dwarves there are to a hospital bed, at least (D-506).
    pub ward_each: u32,
    /// How far apart beds set down loose stand, in tiles (D-467).
    pub bed_apart: i32,
}

#[cfg(test)]
impl Economy {
    /// An economy with the work the shared tuning gives (D-390), and
    /// nothing else.
    pub fn given() -> Self {
        let tuned = |key: &str| {
            colony_core::tuning::given::setting("plan", key)
                .and_then(|value| u32::try_from(value).ok())
                .unwrap()
        };
        Self {
            build: tuned("build_work"),
            climb: tuned("climb"),
            stair_work: tuned("stair_work"),
            stair_blocks: tuned("stair_blocks"),
            dig_low: usize::try_from(tuned("dig_low")).unwrap(),
            draft_work: tuned("draft_work"),
            room: i32::try_from(tuned("room")).unwrap(),
            store: u32::MAX,
            ..Self::default()
        }
    }
}

/// `cost` for something `apart` tiles from a bay's middle, as near as
/// touching it, three; less the farther, to none at `reach` (D-421).
fn graded(cost: u32, apart: u32, reach: u32) -> i64 {
    /// Not tuning: how far apart two bays' middles are when they touch,
    /// three by three each (D-292).
    const TOUCHING: u32 = 3;
    if apart >= reach {
        return 0;
    }
    let left = u64::from(reach.saturating_sub(apart.max(TOUCHING)));
    let span = u64::from(reach.saturating_sub(TOUCHING)).max(1);
    i64::try_from(
        u64::from(cost)
            .saturating_mul(left)
            .checked_div(span)
            .unwrap_or(0),
    )
    .unwrap_or(i64::MAX)
}

/// Halfway from `a` to `b`, rounded down.
fn halfway(a: i32, b: i32) -> i32 {
    a.saturating_add(b).div_euclid(2)
}

/// How a main hall is chosen among others (D-365): whether it runs off
/// the squares of the architect's frame (D-460), its tiles, its start's
/// distance from a stair, its start and its way.
type HallKey = (bool, usize, u32, Spot, (i32, i32));

/// A room's floor, from its least to its greatest tile, and its level.
pub type Walls = (i32, i32, i32, i32, i32);

/// A layout's marks: each its kind, what, and tile.
type Marks = Vec<(u32, u32, Spot)>;

/// The mood that halves or doubles half again a dwarf's drive to work, as
/// `mood_scale` has it: from the worst mood to the best is two thousand.
/// Not tuning: a unit numbers are counted in (D-390).
const MOOD_RANGE: u64 = 2000;

/// The tiles of a pattern's margin, `.`: whatever the ground is.
fn margin_tiles() -> u64 {
    layout::LETTERS
        .iter()
        .find(|&&(letter, _)| letter == b'.')
        .map_or(0, |&(_, tiles)| tiles)
}

/// A cell of a layout: where, the tiles it may be, its ground, and
/// whether it is the layout's own.
type Cell = (Spot, u64, u8, bool);

/// The tiles of a path paved at once (D-426). Not tuning: a stockpile's
/// and a mark's batch, nine.
const PATH_TILES: usize = 9;

/// How many squares a stockpile is weighed at (D-517). Not tuning: how
/// much of the ground is looked at.
const PILES_WEIGHED: usize = 6;

/// The kind of option that is a bedroom, among the architect's kinds
/// (D-412). Not tuning: its place in the list of kinds.
const BEDROOMS_KIND: u32 = 8;

/// The kind of option that is a workshop (D-412). Not tuning: its place
/// in the list of kinds.
const WORKSHOPS_KIND: u32 = 7;

/// How many of the tiles walked most the architect looks for another way
/// from (D-494). Not tuning: how much of the ground it looks at at once.
const SHORT_FROM: usize = 24;

/// How many places a bedroom is laid out from in one piece of the
/// architect's sweep (D-412). Not tuning: how finely the sweep's work
/// is cut across ticks, not what the architect chooses.
const ANCHORS_A_PIECE: usize = 12;

/// A level as layouts see it (D-332): each tile's ground and whether a
/// layout's own cell may stand there, and the floor the colony reaches,
/// worked out once a look.
pub struct Level {
    pub width: i32,
    pub height: i32,
    pub grounds: Vec<(u8, bool)>,
    pub reached: BTreeSet<Spot>,
    pub reaching: Vec<bool>,
    /// Each tile's whether it is floor no mark stands on, a way through
    /// round what is built (D-411).
    pub open: Vec<bool>,
}

impl Level {
    pub fn index(&self, (x, y, _): Spot) -> Option<usize> {
        ((0..self.width).contains(&x) && (0..self.height).contains(&y))
            .then(|| usize::try_from(y.saturating_mul(self.width).saturating_add(x)).ok())
            .flatten()
    }

    /// The ground of `at`, and whether a layout's own cell may stand there.
    fn ground(&self, at: Spot) -> (u8, bool) {
        self.index(at)
            .and_then(|index| self.grounds.get(index))
            .copied()
            .unwrap_or((TAKEN, false))
    }

    /// Whether the colony reaches `at`.
    fn reaches(&self, at: Spot) -> bool {
        self.index(at)
            .and_then(|index| self.reaching.get(index))
            .copied()
            .unwrap_or(false)
    }
}

/// One option: the step it is, what it is worth, and whether it is a
/// must-have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub step: Step,
    pub worth: u64,
    pub must: bool,
}

/// What an option costs: the work, and the blocks; and the stones the
/// rock it digs leaves, each a block once dressed (D-193).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Price {
    pub work: u64,
    pub blocks: u32,
    pub stones: u32,
}

impl Survey {
    /// What `mood` points of mood are worth to `dwarves` over the horizon
    /// (D-332): the work it brings.
    fn mood_worth(&self, mood: u32, dwarves: u32) -> u64 {
        u64::from(mood)
            .saturating_mul(u64::from(dwarves))
            .saturating_mul(u64::from(self.economy.horizon))
            .checked_div(MOOD_RANGE)
            .unwrap_or(0)
    }

    /// What the walls and floors of stone among `marks` are worth to the
    /// dwarf who lives with them (D-333): each finer to look at than rock
    /// as dug, as many as it takes in.
    fn finish_worth(&self, marks: &[(u32, u32, Spot)]) -> u64 {
        let built = marks
            .iter()
            .filter(|&&(kind, _, _)| [WALL_MARK, FLOOR_MARK, SMOOTH_MARK].contains(&kind))
            .count();
        let seen = u32::try_from(built)
            .unwrap_or(u32::MAX)
            .min(self.economy.seen);
        self.mood_worth(self.economy.finish_mood.saturating_mul(seen), 1)
    }

    /// The blocks a mark of `kind` and `what` takes.
    fn blocks_of(&self, kind: u32, what: u32) -> u32 {
        match kind {
            WALL_MARK => self.wall_blocks,
            DOOR_MARK => self.door_blocks,
            BED_MARK => self.bed_blocks,
            FLOOR_MARK => self.floor_blocks,
            TORCH_MARK => self.torch_blocks,
            HOSPITAL_MARK => self.bed_blocks,
            COFFER_MARK => self.coffer_blocks,
            WELL_MARK => self.well_blocks,
            CISTERN_MARK => self.furniture.cistern_blocks,
            VALVE_MARK => self.water.valve_blocks,
            PUMP_MARK => self.water.pump_blocks,
            STAIR_MARK => self.economy.stair_blocks,
            SITE_MARK => self.site_blocks.get(&what).copied().unwrap_or(0),
            _ => 0,
        }
    }

    /// The work and blocks the marks `marks` take (D-332): the rock to
    /// dig; for each thing built, its blocks made and fetched from the
    /// mason's bench, and the building; taking apart, the building's work.
    pub fn price(&self, marks: &[(u32, u32, Spot)]) -> Price {
        // The walk from the mason's bench, of the fields kept while the
        // ground is the same (D-456): worked out for each option priced,
        // over all the known ground, it was a quarter of the architect's
        // time on a wide map.
        let fetch = |at: Spot| self.fields().mason.at(at);
        marks
            .iter()
            .fold(Price::default(), |price, &(kind, what, at)| {
                let blocks = self.blocks_of(kind, what);
                let work = match kind {
                    DIG_MARK => u64::from(self.economy.dig),
                    // Taking apart, and smoothing rock where it stands
                    // (D-465): the work, and no block.
                    APART_MARK | RAZE_MARK | SMOOTH_MARK | DRAIN_MARK => {
                        u64::from(self.economy.build)
                    }
                    FIT_MARK => self.furniture.work(what),
                    PIPE_MARK => u64::from(self.furniture.fit_work),
                    _ if blocks > 0 => {
                        let walk = fetch(at).unwrap_or(0);
                        u64::from(blocks)
                            .saturating_mul(u64::from(self.economy.block.saturating_add(walk)))
                            .saturating_add(u64::from(self.economy.build))
                    }
                    _ => 0,
                };
                let stones = u32::from(kind == DIG_MARK && self.rock.contains(&at))
                    .checked_div(self.economy.stone_odds)
                    .unwrap_or(0);
                Price {
                    work: price.work.saturating_add(work),
                    blocks: price.blocks.saturating_add(blocks),
                    stones: price.stones.saturating_add(stones),
                }
            })
    }

    /// What `step` costs.
    fn price_of(&self, step: &Step) -> Price {
        match step {
            Step::Marks(marks) => self.price(marks),
            Step::Open(z) => {
                let blocks = if *z > 0 {
                    self.economy.stair_blocks
                } else {
                    self.economy.stair_blocks.saturating_mul(2)
                };
                Price {
                    work: u64::from(blocks)
                        .saturating_mul(u64::from(self.economy.block))
                        .saturating_add(u64::from(self.economy.stair_work)),
                    blocks,
                    stones: 0,
                }
            }
        }
    }

    /// Whether the colony can afford `price` (D-332): the blocks to spare,
    /// less the stones its own digging leaves, and, but for a must-have, the
    /// work within what the budget allows
    /// beyond what is already marked; a must-have, the blocks there are,
    /// whatever is promised (D-223).
    fn affords(&self, price: Price, must: bool) -> bool {
        let work = self.economy.committed.saturating_add(price.work);
        // The stones its own rock leaves are blocks it does not lack.
        let blocks = price.blocks.saturating_sub(price.stones);
        if must {
            return blocks <= self.blocks;
        }
        blocks <= self.spare && self.economy.allowance.is_none_or(|allowed| work <= allowed)
    }

    /// The ground of `at` as a layout sees it, and whether a layout's
    /// own cells may stand there: a wall, rock to dig or free floor, all
    /// known; else, round them, floor still walked on, or a thing.
    fn ground(&self, at: Spot) -> (u8, bool) {
        if !self.inner(at) {
            return (TAKEN, false);
        }
        // Living below, ground down there it has not seen it takes for
        // the rock it is (D-467): a room is laid out into the rock beside
        // what is dug, not only where a corridor has shown it. Before, a
        // colony gone below had seen no rock but its own walls, no bay
        // was drawn for a workshop, and it had three of them an hour on.
        // Not while it lives above: its founders were sent down every
        // passage the world was made with, to rooms four levels apart.
        if !self.knows(at) {
            let rock = at.2 > 0 && self.table.2 > 0 && self.unmarked_rock(at);
            return if rock { (ROCK, true) } else { (TAKEN, false) };
        }
        // Where a stair comes up or down: kept open, walked, never a
        // layout's (D-384). Before, a room's wall stood at a stair's foot,
        // and two dwarves below were walled in and starved.
        let (x, y, z) = at;
        if self.stairs.contains(&(x, y, z.saturating_sub(1)))
            || self.stairs.contains(&(x, y, z.saturating_add(1)))
        {
            return (FLOOR, false);
        }
        // A wall, built or marked, that a room's wall may be (D-353).
        if self.walls.contains(&at) {
            return (layout::WALL, true);
        }
        if self.unmarked_rock(at) {
            return (ROCK, true);
        }
        if self.free(at) {
            return (FLOOR, true);
        }
        let walked = (self.floor(at) || self.digging.contains(&at))
            && !self.beds.contains(&at)
            && !self.stairs.contains(&at)
            && !self.stalls.contains(&at)
            && !self.doors.contains(&at)
            && (!self.marked.contains(&at) || self.digging.contains(&at));
        (if walked { FLOOR } else { TAKEN }, false)
    }

    /// Level `z` as layouts see it, worked out once a survey, for every
    /// pattern laid out on it (D-358).
    pub fn level_kept(&self, z: i32) -> std::rc::Rc<Level> {
        std::rc::Rc::clone(
            self.levels
                .borrow_mut()
                .entry(z)
                .or_insert_with(|| std::rc::Rc::new(self.level(z))),
        )
    }

    /// Level `z` as layouts see it.
    fn level(&self, z: i32) -> Level {
        let reached = self.reached(z);
        let tiles: Vec<Spot> = (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (x, y, z)))
            .collect();
        Level {
            width: self.width,
            height: self.height,
            grounds: tiles.iter().map(|&at| self.ground(at)).collect(),
            reaching: tiles.iter().map(|at| reached.contains(at)).collect(),
            open: tiles
                .iter()
                .map(|&at| self.floor(at) && !self.marked.contains(&at))
                .collect(),
            reached,
        }
    }

    /// The middle of the architect's frame (D-460): the map's, where the
    /// camp is founded, the same on every level, so that what is built
    /// below stands under what is built above.
    fn heart(&self) -> (i32, i32) {
        (halfway(0, self.width), halfway(0, self.height))
    }

    /// How far `at` lies past a line of the frame, across and down: on a
    /// line, nothing. None with no frame.
    fn past_line(&self, (x, y, _): Spot) -> Option<(i32, i32)> {
        let side = self.economy.frame;
        let (hx, hy) = self.heart();
        (side > 1).then(|| {
            (
                x.saturating_sub(hx).rem_euclid(side),
                y.saturating_sub(hy).rem_euclid(side),
            )
        })
    }

    /// Whether `at` is the middle of a square of the frame: where a bay
    /// stands, the frame's lines the lanes round it. Anywhere, with no
    /// frame.
    fn square_middle(&self, at: Spot) -> bool {
        let half = halfway(0, self.economy.frame);
        self.past_line(at).is_none_or(|past| past == (half, half))
    }

    /// Whether `at` is on an avenue: one of the frame's two lines through
    /// its heart, which nothing is laid out on.
    fn avenue(&self, (x, y, _): Spot) -> bool {
        let (hx, hy) = self.heart();
        self.economy.frame > 1 && (x == hx || y == hy)
    }

    /// Whether a bed may stand at `at` by the frame: at every other tile
    /// of every other row, off the frame's lines, so that no bed stands
    /// beside another and there is floor to walk on round each (D-467).
    /// Before, they stood three in a row, side by side.
    fn bed_row(&self, at: Spot) -> bool {
        self.past_line(at)
            .is_none_or(|(across, down)| across.rem_euclid(2) == 1 && down.rem_euclid(2) == 1)
    }

    /// Whether a layout of `pattern` about `middle` keeps to the frame
    /// (D-460): none of its own cells on an avenue; a room with a wall
    /// of its two across on a line of the frame, and one of its two down,
    /// so that rooms stand wall to wall in rows; a bay in a square. Any
    /// does, with no frame.
    fn framed(&self, pattern: &Pattern, letters: &[u64], middle: Spot) -> bool {
        let (width, height) = pattern.size();
        let z = middle.2;
        let (left, top) = (
            middle.0.saturating_sub(halfway(0, width)),
            middle.1.saturating_sub(halfway(0, height)),
        );
        let margin = margin_tiles();
        let clear = (0..height)
            .flat_map(|dy| (0..width).map(move |dx| (dx, dy)))
            .zip(letters)
            .all(|((dx, dy), &letter)| {
                letter == margin
                    || !self.avenue((left.saturating_add(dx), top.saturating_add(dy), z))
            });
        let lined =
            |x: i32, y: i32| self.past_line((left.saturating_add(x), top.saturating_add(y), z));
        let squared = pattern.inside_box().map_or_else(
            || self.square_middle(middle),
            |(x0, y0, x1, y1)| {
                let across = [x0.saturating_sub(1), x1.saturating_add(1)];
                let down = [y0.saturating_sub(1), y1.saturating_add(1)];
                across
                    .iter()
                    .any(|&x| lined(x, 0).is_none_or(|past| past.0 == 0))
                    && down
                        .iter()
                        .any(|&y| lined(0, y).is_none_or(|past| past.1 == 0))
            },
        );
        clear && squared
    }

    /// How far `at` is from where the dwarves come onto its level, in
    /// tiles (D-460): the nearest end of a stair there, or, with none,
    /// the frame's heart.
    fn far(&self, at: Spot) -> u32 {
        let apart = |(x, y): (i32, i32)| x.abs_diff(at.0).max(y.abs_diff(at.1));
        self.stairs
            .iter()
            .flat_map(|&(x, y, z)| [(x, y, z), (x, y, z.saturating_add(1))])
            .filter(|&(_, _, z)| z == at.2)
            .map(|(x, y, _)| apart((x, y)))
            .min()
            .unwrap_or_else(|| apart(self.heart()))
    }

    /// The cells of `pattern` with its middle at `middle`, each its tiles,
    /// its ground, and whether it is the layout's own, not its margin;
    /// none if a cell of its own may not stand there. Round it, floor the
    /// colony does not reach, `reached`, is as good as a thing, and rock
    /// is dug only beside floor it reaches, not the layout's own: so that
    /// a door opens onto a way in (D-197).
    #[cfg(test)]
    fn cells(&self, pattern: &Pattern, middle: Spot, level: &Level) -> Option<Vec<Cell>> {
        self.cells_of(pattern, &pattern.letters(), middle, level)
    }

    /// As [`Self::cells`], with the pattern's `letters` worked out once
    /// for all its places (D-358).
    fn cells_of(
        &self,
        pattern: &Pattern,
        letters: &[u64],
        middle: Spot,
        level: &Level,
    ) -> Option<Vec<Cell>> {
        let (width, height) = pattern.size();
        let (x0, y0) = (
            middle.0.saturating_sub(width.checked_div(2).unwrap_or(0)),
            middle.1.saturating_sub(height.checked_div(2).unwrap_or(0)),
        );
        let margin = margin_tiles();
        let inside = |(x, y, _): Spot| {
            (x0..x0.saturating_add(width)).contains(&x)
                && (y0..y0.saturating_add(height)).contains(&y)
        };
        let own_at = |at: Spot| {
            inside(at)
                && letters
                    .get(
                        usize::try_from(
                            at.1.saturating_sub(y0)
                                .saturating_mul(width)
                                .saturating_add(at.0.saturating_sub(x0)),
                        )
                        .unwrap_or(usize::MAX),
                    )
                    .is_some_and(|&letter| letter != margin)
        };
        let outside = |at: &Spot| level.reaches(*at) && !own_at(*at);
        (0..height)
            .flat_map(|dy| (0..width).map(move |dx| (dx, dy)))
            .zip(letters.iter().copied())
            .map(|((dx, dy), letter)| {
                let at = (x0.saturating_add(dx), y0.saturating_add(dy), middle.2);
                let (mut ground, own) = level.ground(at);
                let mut tiles = !0_u64;
                if letter == margin {
                    if ground == FLOOR && !level.reaches(at) {
                        ground = TAKEN;
                    }
                    if ground == ROCK && !around(at).iter().any(outside) {
                        tiles = !(1_u64 << tiles::DUG);
                    }
                }
                let tiles = tiles & letter & layout::on_ground(ground);
                (letter == margin || own)
                    .then_some((at, tiles, ground, letter != margin))
                    .filter(|&(_, tiles, _, _)| tiles != 0)
            })
            .collect()
    }

    /// The marks of a layout, its cells `cells` each holding a tile of
    /// `layout`: rock dug where a tile walked on stands on it, and each
    /// tile's own mark, but a wall's on rock, which the rock is.
    fn marks_of(cells: &[Cell], layout: &[u32]) -> Vec<(u32, u32, Spot)> {
        let mut digs = Vec::new();
        let mut built = Vec::new();
        for (&(at, _, ground, _), &tile) in cells.iter().zip(layout) {
            let Some(rule) = usize::try_from(tile).ok().and_then(|tile| RULES.get(tile)) else {
                continue;
            };
            if ground == ROCK && rule.open() {
                digs.push((DIG_MARK, 0, at));
            }
            // A wall on rock is the rock, left standing: marked, it was
            // never built, as no mason builds on rock; dug first, it opened
            // a room's ring for dwarves to be walled in (D-367).
            let wall_on_rock = ground == ROCK && rule.mark == WALL_MARK;
            if rule.mark != NO_MARK && !wall_on_rock {
                built.push((rule.mark, rule.what, at));
            }
        }
        digs.extend(built);
        digs
    }

    /// The least the cells `cells` could cost (D-332): for each of its
    /// own, the cheapest of the tiles it may be, dug or built.
    fn least(&self, cells: &[Cell]) -> u64 {
        cells
            .iter()
            .filter(|&&(.., own)| own)
            .map(|&(_, tiles, ground, _)| {
                RULES
                    .iter()
                    .enumerate()
                    .filter(|&(tile, _)| tiles & (1_u64 << tile) != 0)
                    .map(|(_, rule)| {
                        let dug = if ground == ROCK && rule.open() {
                            u64::from(self.economy.dig)
                        } else {
                            0
                        };
                        let blocks = if rule.mark == NO_MARK {
                            0
                        } else {
                            self.blocks_of(rule.mark, 0)
                        };
                        let built = if blocks > 0 {
                            u64::from(blocks)
                                .saturating_mul(u64::from(self.economy.block))
                                .saturating_add(u64::from(self.economy.build))
                        } else {
                            0
                        };
                        dug.saturating_add(built)
                    })
                    .min()
                    .unwrap_or(0)
            })
            .fold(0, u64::saturating_add)
    }

    /// Whether a layout fits the colony (D-332): every door's step, and
    /// a side of every bay, reached from outside it, from the floor the
    /// colony reaches on its `level`, or through rock dug round it that
    /// joins that floor; no rock dug round it that does not; and the
    /// floor round what it builds on floor stays joined.
    fn fits(&self, cells: &[Cell], layout: &[u32], level: &Level) -> bool {
        let rule = |tile: u32| usize::try_from(tile).ok().and_then(|tile| RULES.get(tile));
        // The layout's own cells, asked of as they lie, row by row, not of
        // a set (D-486).
        let corner = |cell: Option<&Cell>| cell.map_or((0, 0, 0), |&(at, ..)| at);
        let ((x0, y0, z0), (x1, y1, _)) = (corner(cells.first()), corner(cells.last()));
        let across = x1.saturating_sub(x0).saturating_add(1);
        let own = |&(x, y, z): &Spot| {
            let within = z == z0 && (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
            let row = y.saturating_sub(y0).saturating_mul(across);
            let place = usize::try_from(row.saturating_add(x.saturating_sub(x0)));
            let cell = place.ok().filter(|_| within).and_then(|at| cells.get(at));
            cell.is_some_and(|&(_, _, _, own)| own)
        };
        let dug: BTreeSet<Spot> = cells
            .iter()
            .zip(layout)
            .filter(|&(&(_, _, ground, own), &tile)| {
                !own && ground == ROCK && rule(tile).is_some_and(|rule| rule.open())
            })
            .map(|(&(at, ..), _)| at)
            .collect();
        let outside = |at: &Spot| level.reaches(*at) && !own(at);
        // What the rock dug round it joins to what the colony reaches.
        let mut joined: BTreeSet<Spot> = BTreeSet::new();
        let mut queue: Vec<Spot> = dug
            .iter()
            .copied()
            .filter(|&at| around(at).iter().any(outside))
            .collect();
        while let Some(at) = queue.pop() {
            joined.insert(at);
            queue.extend(
                around(at)
                    .into_iter()
                    .filter(|side| dug.contains(side) && !joined.contains(side)),
            );
        }
        let reach = |at: &Spot| outside(at) || joined.contains(at);
        let bays: Vec<Spot> = cells
            .iter()
            .zip(layout)
            .filter(|&(_, &tile)| tile == tiles::BAY || tile == tiles::BAY_MIDDLE)
            .map(|(&(at, ..), _)| at)
            .collect();
        let stepped = cells.iter().zip(layout).all(|(&(at, ..), &tile)| {
            let step = rule(tile)
                .and_then(|rule| rule.sides.iter().position(|&side| side == b's'))
                .and_then(|side| layout::STEPS.get(side))
                .map(|&(dx, dy)| (at.0.saturating_add(dx), at.1.saturating_add(dy), at.2));
            step.is_none_or(|step| reach(&step))
        });
        let walked = bays.is_empty() || bays.iter().any(|&bay| around(bay).iter().any(&reach));
        let open_tiles = [tiles::FLOOR, tiles::DUG, tiles::BAY, tiles::BAY_MIDDLE];
        // Row by row, as the cells lie: in order.
        let footprint = || -> Vec<Spot> {
            cells
                .iter()
                .zip(layout)
                .filter(|&(&(_, _, ground, _), tile)| ground == FLOOR && !open_tiles.contains(tile))
                .map(|(&(at, ..), _)| at)
                .collect()
        };
        dug.is_subset(&joined) && stepped && walked && self.stays_joined(footprint())
    }

    /// [`Survey::joined_round`] a layout's `footprint`, asked once a
    /// survey for each (D-486): the same place is drawn on for one anchor
    /// after another, and the floods took half the time of it.
    fn stays_joined(&self, footprint: Vec<Spot>) -> bool {
        if footprint.is_empty() {
            return true;
        }
        if let Some(&kept) = self.joins.borrow().get(&footprint) {
            return kept;
        }
        let joined = self.joined_round(&footprint.iter().copied().collect());
        self.joins.borrow_mut().insert(footprint, joined);
        joined
    }

    /// What it costs to place a thing of the area `area` at `at` (D-501):
    /// nothing in a blotch of that area, or on a level not laid out; half
    /// in a hall, and in another's all of it.
    pub fn misplaced(&self, area: u32, at: Spot) -> u64 {
        let cost = u64::from(self.economy.district);
        match self.districts.at(at) {
            Some(laid) if laid == area => 0,
            Some(_) => cost,
            None if self.districts.has(at.2) => cost.checked_div(2).unwrap_or(0),
            None => 0,
        }
    }

    /// The layouts of `pattern` (D-332) at the nearest places to each of
    /// `anchors` it fits, the settings' `anchors` of them each, drawn the
    /// settings' `seeds` times each: every tile weighing as its rule says,
    /// a door or rock dug the more the more the dwarves walk there, a wall
    /// or floor of stone not at all while its look is worth nothing. Only
    /// on floor, if `floor_only`: its own cells none of them rock.
    fn layouts(
        &self,
        pattern: &Pattern,
        anchors: &[Spot],
        stream: u32,
        floor_only: bool,
        area: u32,
    ) -> Vec<Vec<(u32, u32, Spot)>> {
        self.placed(pattern, anchors, stream, floor_only, (0, area))
            .into_iter()
            .map(|(_, marks)| marks)
            .collect()
    }

    /// As [`Self::layouts`], each with the middle its pattern was laid
    /// about (D-355). Only at places that keep to the architect's frame
    /// (D-460); and each place weighed `toll` dearer for each tile it lies
    /// from where the dwarves come onto its level, so that the cheapest
    /// are not the rock outcrops farthest off; and what it costs outside
    /// the area `area` dearer (D-501).
    fn placed(
        &self,
        pattern: &Pattern,
        anchors: &[Spot],
        stream: u32,
        floor_only: bool,
        (toll, area): (u32, u32),
    ) -> Vec<(Spot, Marks)> {
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let mut drawn: Vec<(Spot, Marks)> = Vec::new();
        // The places a layout was drawn at, for one anchor, not looked at
        // again for the next: each anchor has its own nearest (D-352).
        let mut used: BTreeSet<Spot> = BTreeSet::new();
        let mut levels: BTreeMap<i32, std::rc::Rc<Level>> = BTreeMap::new();
        // As many places as the settings say that some layout fits, or,
        // only looking whether one is wanted, the first.
        let wanted = if self.scoring {
            self.economy.anchors.max(1)
        } else {
            1
        };
        let (width, height) = pattern.size();
        // Every place on a level it fits, its cells and the least its
        // tiles could cost, worked out once for all the anchors there
        // (D-357).
        let mut fitting: BTreeMap<i32, Vec<(u64, Spot, Vec<Cell>)>> = BTreeMap::new();
        let letters = pattern.letters();
        for (number, &anchor) in anchors.iter().enumerate() {
            let mut found = 0_u32;
            let z = anchor.2;
            if let std::collections::btree_map::Entry::Vacant(vacant) = fitting.entry(z) {
                // On a level the colony reaches nothing of, nothing fits:
                // no door's step nor bay is reached (D-411). Not drawn up,
                // as there may be many, a stair of a cave on each.
                let reached = self.reached_kept(z);
                if reached.is_empty() {
                    vacant.insert(Vec::new());
                    continue;
                }
                // Only by the floor the colony reaches can one fit, its
                // doors' steps and its bays reached from it: the places
                // within its own size of the box round that floor are
                // looked at (D-455), not every tile of a wide level.
                let by = width.max(height).saturating_add(2);
                let across = reached.iter().map(|at| at.0);
                let down = reached.iter().map(|at| at.1);
                let near = |low: Option<i32>, high: Option<i32>| {
                    low.unwrap_or(0).saturating_sub(by)..=high.unwrap_or(0).saturating_add(by)
                };
                let (across, down) = (
                    near(across.clone().min(), across.max()),
                    near(down.clone().min(), down.max()),
                );
                let level = levels.entry(z).or_insert_with(|| self.level_kept(z));
                vacant.insert(
                    self.nearest(anchor)
                        .filter(|(x, y, _)| across.contains(x) && down.contains(y))
                        .filter(|&middle| self.belongs(area, middle))
                        .filter(|&middle| self.framed(pattern, &letters, middle))
                        .filter_map(|middle| {
                            let cells = self.cells_of(pattern, &letters, middle, level)?;
                            let on_rock = cells
                                .iter()
                                .any(|&(_, _, ground, own)| ground == ROCK && own);
                            let far = u64::from(self.far(middle)).saturating_mul(u64::from(toll));
                            let least = self
                                .least(&cells)
                                .saturating_add(far)
                                .saturating_add(self.misplaced(area, middle));
                            (!(floor_only && on_rock)).then_some((least, middle, cells))
                        })
                        .collect(),
                );
            }
            // The places it may go, the cheapest its tiles could be first,
            // then the nearest.
            let mut places: Vec<&(u64, Spot, Vec<Cell>)> = fitting
                .get(&z)
                .into_iter()
                .flatten()
                .filter(|(_, middle, _)| !used.contains(middle))
                .collect();
            places.sort_by_key(|&&(least, (x, y, _), _)| {
                (least, x.abs_diff(anchor.0).max(y.abs_diff(anchor.1)), y, x)
            });
            let levels = &levels;
            let places: Vec<(Spot, &Vec<Cell>, &Level)> = places
                .into_iter()
                .filter_map(|(_, middle, cells)| {
                    Some((*middle, cells, levels.get(&middle.2)?.as_ref()))
                })
                .collect();
            for (middle, cells, level) in places {
                if found >= wanted {
                    break;
                }
                let weights = cells
                    .iter()
                    .map(|&(at, ..)| {
                        let walked = steps.get(&at).copied().unwrap_or(0);
                        RULES
                            .iter()
                            .enumerate()
                            .map(|(tile, rule)| {
                                let door = rule.mark == DOOR_MARK;
                                let dug = u32::try_from(tile).ok() == Some(tiles::DUG);
                                let finish = rule.mark == WALL_MARK || rule.mark == FLOOR_MARK;
                                if door || dug {
                                    rule.weight.saturating_mul(walked.saturating_add(1))
                                } else if finish && self.economy.finish_mood == 0 {
                                    // Worth nothing to look at: only where
                                    // nothing else fits (D-333).
                                    0
                                } else {
                                    rule.weight
                                }
                            })
                            .collect()
                    })
                    .collect();
                let region = Region {
                    width,
                    height,
                    cells: cells.iter().map(|&(_, tiles, ..)| tiles).collect(),
                    weights,
                    one: pattern.one,
                };
                let entity = u32::try_from(number)
                    .unwrap_or(u32::MAX)
                    .saturating_mul(1 << 12)
                    .saturating_add(found);
                let mut fitted = false;
                for seed in 0..self.economy.seeds.max(1) {
                    let stream = stream.saturating_add(seed.saturating_mul(1 << 16));
                    let draw = |n: u32| {
                        random_u32(
                            self.seed,
                            self.tick,
                            entity,
                            stream.wrapping_add(n.wrapping_shl(8)),
                        )
                    };
                    let Some(layout) = layout::solve(&region, draw) else {
                        continue;
                    };
                    if !self.fits(cells, &layout, level) {
                        continue;
                    }
                    fitted = true;
                    let marks = Self::marks_of(cells, &layout);
                    if !marks.is_empty() && !drawn.iter().any(|(_, other)| *other == marks) {
                        drawn.push((middle, marks));
                    }
                }
                if fitted {
                    used.insert(middle);
                }
                found = found.saturating_add(u32::from(fitted));
            }
        }
        drawn
    }

    /// The options for a bedroom (D-168, D-332), while there are fewer
    /// rooms than grown dwarves: laid out where the ladder looked for one,
    /// by the first bed on the first level, where the miners work below,
    /// and by the foot of each stair down; each worth a home's mood to
    /// one dwarf.
    fn bedrooms(&self, anchor: Spot) -> Vec<Offer> {
        if !self.short_of_rooms {
            return Vec::new();
        }
        let anchors = self.bedroom_anchors(anchor);
        layout::BEDROOMS
            .iter()
            .enumerate()
            .flat_map(|(number, pattern)| self.bedrooms_of(number, pattern, &anchors))
            .collect()
    }

    /// Where bedrooms are laid out from (D-168, D-353, D-356).
    fn bedroom_anchors(&self, anchor: Spot) -> Vec<Spot> {
        let mut anchors = vec![(anchor.0, anchor.1, self.table.2)];
        anchors.extend(self.face());
        let mut feet: Vec<Spot> = self
            .stairs
            .iter()
            .map(|&(x, y, z)| (x, y, z.saturating_add(1)))
            .filter(|&(_, _, z)| z > 0)
            .collect();
        feet.sort_by_key(|&(x, y, z)| (z, y, x));
        anchors.extend(feet);
        // And by the rooms there are, their doors, that a room may lean on
        // another's wall, in a row (D-353); and beside each, past a wall,
        // each way, that one in line is among the options (D-356).
        anchors.extend(self.doors.iter().copied());
        for &(x0, y0, x1, y1, z) in &self.rooms {
            let (mid_x, mid_y) = (halfway(x0, x1), halfway(y0, y1));
            anchors.extend([
                (x1.saturating_add(3), mid_y, z),
                (x0.saturating_sub(3), mid_y, z),
                (mid_x, y1.saturating_add(3), z),
                (mid_x, y0.saturating_sub(3), z),
            ]);
        }
        anchors
    }

    /// The options for a bedroom of `pattern`, numbered `number`, laid
    /// out from `anchors`.
    fn bedrooms_of(&self, number: usize, pattern: &Pattern, anchors: &[Spot]) -> Vec<Offer> {
        let home = self.mood_worth(self.economy.home_mood, 1);
        let mut offers = Vec::new();
        {
            let floor = self.floor_worth(pattern);
            let stream = u32::try_from(number)
                .map_or(1, |number| number.saturating_mul(16).saturating_add(1));
            let toll = self.economy.home_far;
            for (middle, marks) in self.placed(pattern, anchors, stream, false, (toll, LIVING)) {
                let worth = home
                    .saturating_add(floor)
                    .saturating_add(self.finish_worth(&marks));
                // Its order, a share of its worth for each edge in line
                // (D-355, D-362), and two for each room it mirrors across
                // an avenue (D-460).
                let ordered = self
                    .in_line(pattern, middle)
                    .saturating_add(self.mirrored(pattern, middle).saturating_mul(2));
                let worth = worth
                    .saturating_mul(
                        ordered
                            .saturating_mul(u64::from(self.economy.order))
                            .saturating_add(1000),
                    )
                    .checked_div(1000)
                    .unwrap_or(worth);
                // Less its dwarf's walks home (D-460).
                // And what it costs out of where the homes are to be (D-501).
                let walks = u64::from(self.far(middle))
                    .saturating_mul(u64::from(toll))
                    .saturating_add(self.misplaced(LIVING, middle));
                offers.push(Self::offer(marks, worth.saturating_sub(walks), false));
            }
        }
        offers
    }

    /// How many edges of a room of `pattern` laid about `middle` are in
    /// line (D-355): for each room there is on its level a wall from it,
    /// side by side or one above the other, each of the two edges across
    /// that run in line with that room's. A room is worth `order`
    /// thousandths of its worth more for each (D-362): so rooms stand in
    /// rows, even, rather than scattered, the owner's taste.
    fn in_line(&self, pattern: &Pattern, middle: Spot) -> u64 {
        let Some((x0, y0, x1, y1)) = Self::inside_at(pattern, middle) else {
            return 0;
        };
        self.rooms
            .iter()
            .filter(|&&(_, _, _, _, z)| z == middle.2)
            .map(|&(ox0, oy0, ox1, oy1, _)| {
                let beside = x0 == ox1.saturating_add(2) || x1 == ox0.saturating_sub(2);
                let below = y0 == oy1.saturating_add(2) || y1 == oy0.saturating_sub(2);
                let overlaps_y = y0 <= oy1 && oy0 <= y1;
                let overlaps_x = x0 <= ox1 && ox0 <= x1;
                if beside && overlaps_y {
                    u64::from(y0 == oy0).saturating_add(u64::from(y1 == oy1))
                } else if below && overlaps_x {
                    u64::from(x0 == ox0).saturating_add(u64::from(x1 == ox1))
                } else {
                    0
                }
            })
            .fold(0, u64::saturating_add)
    }

    /// The box round the inside of a room of `pattern` laid about
    /// `middle`, its first and last column and row on the map.
    fn inside_at(pattern: &Pattern, middle: Spot) -> Option<(i32, i32, i32, i32)> {
        let (x0, y0, x1, y1) = pattern.inside_box()?;
        let (width, height) = pattern.size();
        let (left, top) = (
            middle.0.saturating_sub(width.checked_div(2).unwrap_or(0)),
            middle.1.saturating_sub(height.checked_div(2).unwrap_or(0)),
        );
        Some((
            left.saturating_add(x0),
            top.saturating_add(y0),
            left.saturating_add(x1),
            top.saturating_add(y1),
        ))
    }

    /// How many rooms on its level a room of `pattern` laid about
    /// `middle` would mirror across an avenue of the frame (D-460): one
    /// the same size as far the other side of the heart, across or down.
    /// A colony even about its middle is the finer to look at, the
    /// owner's taste. None, with no frame.
    fn mirrored(&self, pattern: &Pattern, middle: Spot) -> u64 {
        let (hx, hy) = self.heart();
        let over = |at: i32, heart: i32| heart.saturating_mul(2).saturating_sub(at);
        let mirrors: Vec<(i32, i32, i32, i32, i32)> = Self::inside_at(pattern, middle)
            .filter(|_| self.economy.frame > 1)
            .into_iter()
            .flat_map(|(x0, y0, x1, y1)| {
                [
                    (over(x1, hx), y0, over(x0, hx), y1, middle.2),
                    (x0, over(y1, hy), x1, over(y0, hy), middle.2),
                ]
            })
            .collect();
        let count = self
            .rooms
            .iter()
            .filter(|room| mirrors.contains(room))
            .count();
        u64::try_from(count).unwrap_or(u64::MAX)
    }

    /// What a room of `pattern` is worth over its home (D-347): its floor,
    /// at what a tile is worth, as far as the richest grown dwarf could pay
    /// for it, at the work a coin pays for; so that the small rooms the
    /// many can pay for are most often drawn, and finer ones as the
    /// colony grows richer.
    fn floor_worth(&self, pattern: &Pattern) -> u64 {
        let tiles = u32::try_from(pattern.inside()).unwrap_or(u32::MAX);
        let paid = tiles
            .saturating_mul(self.economy.floor)
            .min(self.economy.means);
        u64::from(paid).saturating_mul(u64::from(self.economy.coin))
    }

    /// The options for a workshop (D-144, D-296, D-332): of those the
    /// colony lacks, the one whose work is worth the most at the wage, if
    /// the store has its blocks to spare; the mint first, a must-have,
    /// while the coffer is empty. Laid out in a bay where the dwarves walk
    /// most, or by the drafting table; each worth that work and the walk
    /// its place spares. A bay with rock in it is only dug, while little
    /// rock is marked, and sited once dug.
    fn workshops(&self) -> Vec<Offer> {
        self.workshop_anchors()
            .map_or_else(Vec::new, |(chosen, anchor, anchors)| {
                self.workshops_of(&chosen, anchor, &anchors)
            })
    }

    /// The workshops wanted, each with its demand; where they are laid
    /// out from first, and every place, by the traffic and in line with
    /// the workshops there; none if none is wanted.
    #[allow(clippy::type_complexity)]
    fn workshop_anchors(&self) -> Option<(Vec<(u32, u64)>, Spot, Vec<Spot>)> {
        let best = |affordable: bool| {
            self.wanted
                .iter()
                .filter(|&&(_, demand, blocks)| demand > 0 && (!affordable || blocks <= self.spare))
                .max_by_key(|&&(number, demand, _)| (demand, std::cmp::Reverse(number)))
                .map(|&(number, demand, _)| (number, demand))
        };
        // The work wanted most, and, if its blocks are lacking, the most
        // wanted the store has the blocks for.
        let mut chosen: Vec<(u32, u64)> = match self.mint {
            Some(number) => vec![(number, 0)],
            None => best(false).into_iter().chain(best(true)).collect(),
        };
        chosen.dedup();
        if chosen.is_empty() {
            return None;
        }
        // By the drafting table once the colony lives below (D-426); on
        // the surface, by the traffic.
        let anchor = if self.table.2 > 0 {
            self.table
        } else {
            self.traffic().1.unwrap_or(self.table)
        };
        // By the traffic, and in line with the workshops on its level:
        // beside one of a kind wanted, or a tile from one of another, along
        // its row or its column (D-352).
        let mut anchors = vec![anchor];
        // Living below, at the foot of every stair the colony reaches
        // too, and in line with the workshops of every level down there
        // (D-467): the cave is its to spread through, and a workshop
        // that would crowd those of the table's level has a level of its
        // own to stand on. Before, every workshop stood on the one level.
        let below = |z: i32| anchor.2 > 0 && z > 0;
        anchors.extend(
            self.stairs
                .iter()
                .map(|&(x, y, z)| (x, y, z.saturating_add(1)))
                .filter(|&foot| below(foot.2) && foot.2 != anchor.2)
                .filter(|foot| self.reached_kept(foot.2).contains(foot)),
        );
        let near = |z: i32| z == anchor.2 || below(z);
        for &(number, (x, y, z)) in self.shops.iter().filter(|&&(_, at)| near(at.2)) {
            let like = chosen.iter().any(|&(wanted, _)| wanted == number);
            let step: i32 = if like { 3 } else { 4 };
            anchors.extend(
                [
                    (step, 0),
                    (step.saturating_neg(), 0),
                    (0, step),
                    (0, step.saturating_neg()),
                ]
                .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z)),
            );
        }
        Some((chosen, anchor, anchors))
    }

    /// The options for the workshops `chosen`, laid out from `anchors`.
    fn workshops_of(&self, chosen: &[(u32, u64)], anchor: Spot, anchors: &[Spot]) -> Vec<Offer> {
        let must = self.mint.is_some();
        // In the area its zone goes in, of the work wanted most (D-501).
        let area = |number: u32| colony_core::district::of_workshop(number).unwrap_or(u32::MAX);
        let first = chosen.first().map_or(u32::MAX, |&(number, _)| area(number));
        let mut layouts = self.layouts(&layout::BAY, anchors, 2, true, first);
        if layouts.is_empty() && self.to_dig < self.dig_low() {
            layouts = self.layouts(&layout::BAY, anchors, 3, false, first);
        }
        let middles: Vec<Spot> = layouts
            .iter()
            .map(|marks| {
                marks
                    .iter()
                    .find(|&&(kind, _, _)| kind == SITE_MARK)
                    .map_or(anchor, |&(_, _, at)| at)
            })
            .collect();
        let spared = self.site_worth(&middles);
        let mut offers = Vec::new();
        for ((marks, spared), &middle) in layouts.into_iter().zip(spared).zip(&middles) {
            let worth = |demand: u64, number: u32| {
                let worth = i64::try_from(demand.saturating_mul(u64::from(self.economy.coin)))
                    .unwrap_or(i64::MAX)
                    .saturating_add(spared)
                    .saturating_add(self.neighbours(middle, number))
                    .saturating_sub(
                        i64::try_from(self.misplaced(area(number), middle)).unwrap_or(i64::MAX),
                    );
                u64::try_from(worth.max(0)).unwrap_or(0)
            };
            if marks.iter().any(|&(kind, _, _)| kind == DIG_MARK) {
                // Dug first, for whichever is wanted most; sited once dug.
                let (number, demand) = chosen
                    .iter()
                    .copied()
                    .max_by_key(|&(number, demand)| (demand, std::cmp::Reverse(number)))
                    .unwrap_or((0, 0));
                let dug = marks
                    .into_iter()
                    .filter(|&(kind, _, _)| kind == DIG_MARK)
                    .collect();
                offers.push(Self::offer(dug, worth(demand, number), must));
                continue;
            }
            for &(number, demand) in chosen {
                let sited = marks
                    .iter()
                    .map(|&(kind, _, at)| (kind, number, at))
                    .collect();
                offers.push(Self::offer(sited, worth(demand, number), must));
            }
        }
        offers
    }

    /// What its neighbours make a bay with its middle at `middle` worth to
    /// a workshop of `number` (D-352, D-421): for each built of its zone
    /// on its level, its bay a tile from this one at most, `kin`; less,
    /// for each of another zone whose bay touches it, `crowd`, and for one
    /// nearer than `zone_apart`, up to `zone`, the less the farther; and
    /// for a loud one, for each bed nearer than `loud_apart`, up to
    /// `loud`, likewise. So the
    /// workshops of a zone gather, keep away from those of other zones,
    /// and the loud ones from where the dwarves sleep: before, only a
    /// workshop of the same number gathered, and another kept only a tile
    /// away, a mason's bench beside the hearth.
    fn neighbours(&self, middle: Spot, number: u32) -> i64 {
        let zone_of = |number: u32| {
            usize::try_from(number)
                .ok()
                .and_then(|at| content::zones::ZONE.get(at).copied())
        };
        let loud = usize::try_from(number)
            .ok()
            .and_then(|at| content::zones::LOUD.get(at).copied())
            .unwrap_or(false);
        let zone = zone_of(number);
        let apart_from = |at: Spot| at.0.abs_diff(middle.0).max(at.1.abs_diff(middle.1));
        let shops: i64 = self
            .shops
            .iter()
            .filter(|&&(_, at)| at.2 == middle.2)
            .map(|&(other, at)| {
                let apart = apart_from(at);
                if zone_of(other) == zone && apart <= 4 {
                    i64::from(self.economy.kin)
                } else if zone_of(other) != zone && apart <= 3 {
                    i64::from(self.economy.crowd).saturating_neg()
                } else if zone_of(other) != zone {
                    graded(self.economy.zone, apart, self.economy.zone_apart).saturating_neg()
                } else {
                    0
                }
            })
            .sum();
        let beds: i64 = if loud {
            self.beds
                .iter()
                .filter(|&&at| at.2 == middle.2)
                .map(|&at| graded(self.economy.loud, apart_from(at), self.economy.loud_apart))
                .sum::<i64>()
                .saturating_neg()
        } else {
            0
        };
        // And for each workshop that stands as its mirror across an
        // avenue of the frame, `balance` (D-460).
        let (hx, hy) = self.heart();
        let over = |at: i32, heart: i32| heart.saturating_mul(2).saturating_sub(at);
        let mirrors = [
            (over(middle.0, hx), middle.1, middle.2),
            (middle.0, over(middle.1, hy), middle.2),
        ];
        let even = self
            .shops
            .iter()
            .filter(|&&(_, at)| mirrors.contains(&at))
            .count();
        let even = i64::try_from(even)
            .unwrap_or(i64::MAX)
            .saturating_mul(i64::from(self.economy.balance));
        shops
            .saturating_add(beds)
            .saturating_add(even)
            .saturating_sub(self.crowding(middle))
    }

    /// What a bay at `middle` costs for the crowd about it (D-427): its
    /// tiles' steps for each time the level's walked floor is outdone by
    /// them, and the things lying within two tiles.
    pub fn crowding(&self, middle: Spot) -> i64 {
        let level: Vec<u64> = self
            .footfall
            .iter()
            .filter(|&&((_, _, z), tile)| z == middle.2 && tile.steps > 0)
            .map(|&(_, tile)| u64::from(tile.steps))
            .collect();
        let mean = level
            .iter()
            .sum::<u64>()
            .checked_div(u64::try_from(level.len()).unwrap_or(u64::MAX))
            .unwrap_or(0);
        let bay: Vec<Spot> = square(middle, 1).collect();
        let here = self
            .footfall
            .iter()
            .filter(|&&(at, _)| bay.contains(&at))
            .map(|&(_, tile)| u64::from(tile.steps))
            .sum::<u64>();
        let busier = here
            .checked_div(mean.saturating_mul(u64::try_from(bay.len()).unwrap_or(1)))
            .unwrap_or(0);
        let lying = square(middle, 2)
            .filter(|at| self.strewn.contains(at))
            .count();
        let cost = busier
            .saturating_mul(u64::from(self.economy.throng))
            .saturating_add(
                u64::try_from(lying)
                    .unwrap_or(u64::MAX)
                    .saturating_mul(u64::from(self.economy.litter)),
            );
        i64::try_from(cost).unwrap_or(i64::MAX)
    }

    /// An option of marks.
    fn offer(marks: Vec<(u32, u32, Spot)>, worth: u64, must: bool) -> Offer {
        Offer {
            step: Step::Marks(marks),
            worth,
            must,
        }
    }

    /// A bed's place for a dwarf short of one (D-122), a must-have: free
    /// floor nearest `anchor`, or a room dug there.
    fn bed(&self, anchor: Spot) -> Vec<Offer> {
        let mut offers: Vec<Offer> = self.ward(anchor).into_iter().collect();
        offers.extend(self.sleeping_bed(anchor));
        offers
    }

    /// A hospital bed while the badly wounded are more than the hospital
    /// beds, a must-have (D-428), and no more than one for every
    /// `ward_each` dwarves and one (D-506): beside those there are, a tile
    /// between, so that they make one ward; the first in a room dug for it,
    /// or, with no rock for one, on free floor nearest `anchor`. Before,
    /// each stood wherever a bed would have, one here and one there.
    fn ward(&self, anchor: Spot) -> Option<Offer> {
        let many = u32::try_from(self.wards.len()).unwrap_or(u32::MAX);
        let most = self
            .dwarves
            .checked_div(self.economy.ward_each)
            .unwrap_or(0)
            .saturating_add(1);
        if self.hurt <= many || many >= most {
            return None;
        }
        let beside = self.wards.iter().find_map(|&(x, y, z)| {
            [
                (2, 0),
                (0, 2),
                (-2, 0),
                (0, -2),
                (2, 2),
                (-2, 2),
                (2, -2),
                (-2, -2),
            ]
            .into_iter()
            .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy), z))
            .find(|&at| {
                // In the same room: the tile between them is floor.
                let between = (halfway(x, at.0), halfway(y, at.1), z);
                self.free(at) && self.floor(between) && self.clear_about(at)
            })
        });
        let dug = || {
            let ((x, y, z), gates) = self.square_room(self.table, LIVING, 0)?;
            let bed = (x.saturating_sub(1), y.saturating_sub(1), z);
            let digs = square((x, y, z), 1).chain(gates);
            let digs = digs.map(|at| (DIG_MARK, 0, at));
            Some(digs.chain([(HOSPITAL_MARK, 0, bed)]).collect::<Marks>())
        };
        let below = self.wards.is_empty() && self.table.2 > 0;
        let marks = beside
            .map(|at| vec![(HOSPITAL_MARK, 0, at)])
            .or_else(|| below.then(dug).flatten())
            .or_else(|| {
                let free = |at: &Spot| self.free(*at) && self.bed_row(*at) && self.bed_apart(*at);
                // Off by itself, if it can be (D-653).
                self.nearest(anchor)
                    .filter(free)
                    .find(|&at| self.clear_about(at))
                    .or_else(|| self.nearest(anchor).find(free))
                    .map(|at| vec![(HOSPITAL_MARK, 0, at)])
            })?;
        Some(Self::offer(marks, 0, true))
    }

    /// A bed for a dwarf short of one (D-122).
    fn sleeping_bed(&self, anchor: Spot) -> Vec<Offer> {
        if !self.short_of_beds {
            return Vec::new();
        }
        // Somewhere calm (D-502), or else, as many as sleep on the floor
        // now, wherever there is floor.
        let calm = self.calm_bed(anchor, true);
        let bed = calm.or_else(|| self.calm_bed(anchor, false)).or_else(|| {
            // In rows by the frame, a row to walk between them (D-460).
            self.nearest(anchor)
                .find(|&at| self.free(at) && self.bed_row(at) && self.bed_apart(at))
                .map(|at| vec![(BED_MARK, 0, at)])
        });
        // The colony living below, a bed left under the open sky that
        // nobody lies in is taken apart with it, its blocks for the one
        // below (D-463): the beds move down as they are built again.
        let left_above = self
            .beds
            .iter()
            .filter(|_| self.living_below)
            .find(|&&at| at.2 == 0 && !self.stood.contains(&at) && !self.marked.contains(&at))
            .map(|&at| (RAZE_MARK, BED_MARK, at));
        bed.or_else(|| self.room(anchor))
            .map(|bed| Self::offer(bed.into_iter().chain(left_above).collect(), 0, true))
            .into_iter()
            .collect()
    }

    /// A place for a bed where its sleeper is left in peace (D-502): a nook,
    /// one tile dug into the rock off the floor where few pass, rock on its
    /// other sides; or free floor there with rock or walls on two sides at
    /// the least; each apart from every other bed, and where the homes are
    /// to be (D-501) if `at_home`, the nearest `anchor`, a tile of the way as
    /// far as a step passing by.
    pub fn calm_bed(&self, anchor: Spot, at_home: bool) -> Option<Marks> {
        if self.economy.calm_mood == 0 {
            return None;
        }
        let reached = self.reached_kept(anchor.2);
        let near = |at: Spot| u64::from(at.0.abs_diff(anchor.0).max(at.1.abs_diff(anchor.1)));
        let shut = |at: &Spot| self.rock.contains(at) || self.walls.contains(at);
        let places = self.nearest(anchor).filter_map(|at| {
            let elsewhere = at_home && self.misplaced(LIVING, at) > 0;
            if elsewhere || !self.bed_apart(at) || self.avenue(at) {
                return None;
            }
            let sides = around(at);
            let shut_in = sides.iter().filter(|side| shut(side)).count();
            let nook = self.unmarked_rock(at)
                && shut_in == 3
                && sides.iter().any(|side| {
                    reached.contains(side) && self.floor(*side) && !self.doorways.contains(side)
                });
            let nestled = shut_in >= 2 && self.free(at) && reached.contains(&at);
            let din = self.din.at(at);
            ((nook || nestled) && din <= self.economy.din_most).then(|| {
                let marks = if nook {
                    vec![(DIG_MARK, 0, at), (BED_MARK, 0, at)]
                } else {
                    vec![(BED_MARK, 0, at)]
                };
                (near(at).saturating_add(u64::from(din)), at, marks)
            })
        });
        // The first few will do: the nearest come first.
        places
            .take(PATH_TILES)
            .min_by_key(|&(cost, at, _)| (cost, at))
            .map(|(_, _, marks)| marks)
    }

    /// A bed out of place moved to a calm one (D-502), drawn in with
    /// whatever step the architect sets down, on none of its marks, `beside`:
    /// one built, in no room, where more pass or work than a sleeper can
    /// bear, or where the homes are not to be, and nobody in it now, the
    /// loudest first. Taken apart as the other is built, of its blocks; or
    /// only taken apart, with more beds than dwarves. One at a time.
    pub fn beds_with(&self, beside: &[(u32, u32, Spot)]) -> Marks {
        let level = self.table.2;
        let marked = |at: &Spot| self.marked.contains(at);
        if self.economy.calm_mood == 0
            || self.short_of_beds
            || self.settling
            || self.built_beds.iter().any(marked)
        {
            return Vec::new();
        }
        let loudest = self
            .built_beds
            .iter()
            .copied()
            .filter(|&at| at.2 == level && !self.kept.contains(&at) && !self.stood.contains(&at))
            .map(|at| (self.din.at(at), at))
            .filter(|&(din, at)| din > self.economy.din_most || self.misplaced(LIVING, at) > 0)
            .max();
        let Some((din, from)) = loudest else {
            return Vec::new();
        };
        let raze = (RAZE_MARK, BED_MARK, from);
        let dwarves = usize::try_from(self.dwarves).unwrap_or(usize::MAX);
        let noisy = din > self.economy.din_most;
        if noisy && self.beds.len() > dwarves {
            return vec![raze];
        }
        // From the noise to anywhere calm, else only to where homes are.
        let to = self
            .calm_bed(self.anchor(), true)
            .or_else(|| noisy.then(|| self.calm_bed(self.anchor(), false)).flatten());
        to.filter(|marks| {
            marks
                .iter()
                .all(|&(_, _, at)| beside.iter().all(|mark| mark.2 != at))
        })
        .map(|marks| marks.into_iter().chain([raze]).collect())
        .unwrap_or_default()
    }

    /// The drafting table built again down where the colony is to live
    /// (D-426), a must-have: on the level `home_depth` down, once the
    /// colony reaches it, below the table, in a bay nearest the foot of the
    /// stair down to it, or a room dug there for one. Built, the one above
    /// is taken apart (D-296), and the plan is drawn from below.
    fn descend(&self, _: Spot) -> Vec<Offer> {
        let depth = self.economy.home_depth;
        if depth <= self.drafted.2
            || self.sited.contains(&DRAFTING_TABLE)
            || self
                .shops
                .iter()
                .any(|&(number, (_, _, z))| number == DRAFTING_TABLE && z > self.drafted.2)
            || self
                .site_blocks
                .get(&DRAFTING_TABLE)
                .is_none_or(|&blocks| blocks > self.spare)
        {
            return Vec::new();
        }
        // Straight to its depth, once it reaches it: moved a level at a
        // time, it left a table on each on its way down.
        let home = depth;
        if !self.floor_on(home) {
            return Vec::new();
        }
        let sited = |foot: Spot| {
            self.nearest(foot)
                .find(|&at| square(at, 1).all(|tile| self.free(tile) && !self.kept_clear(tile)))
                .map(|bay| vec![(SITE_MARK, DRAFTING_TABLE, bay)])
                .or_else(|| self.room(foot))
        };
        self.stairs
            .iter()
            .filter(|&&(_, _, z)| z.saturating_add(1) == home)
            .map(|&(x, y, z)| (x, y, z.saturating_add(1)))
            .min()
            .and_then(sited)
            .map(|marks| Self::offer(marks, 0, true))
            .into_iter()
            .collect()
    }

    /// A stockpile while there is none, for any sort of thing, or while
    /// things of a sort have nowhere to go, for that sort alone (D-128,
    /// D-275, D-493), a must-have: below the surface a storeroom dug for
    /// it, and else the nine free tiles nearest the drafting table. With
    /// neither wanted, another down where most of the workshops are, once that is below
    /// every stockpile (D-421): the nine free tiles nearest the middle of
    /// those workshops, worth the climb it spares each trip.
    fn pile(&self, _: Spot) -> Vec<Offer> {
        if self.piled && self.pile_wanted.is_none() {
            return self.pile_below().into_iter().collect();
        }
        // On the surface, where there is little rock to dig, for any.
        let below = self.table.2 > 0;
        let sort = self.pile_wanted.filter(|_| self.piled && below);
        let sort = sort.unwrap_or(0);
        let dug = below.then(|| self.storeroom(sort)).flatten();
        let tiles: Vec<(u32, u32, Spot)> = dug.unwrap_or_else(|| {
            self.pile_tiles(self.table, |at| self.free(at) && !self.strewn.contains(&at))
                .into_iter()
                .map(|at| (PILE_MARK, sort, at))
                .collect()
        });
        (!tiles.is_empty())
            .then(|| Self::offer(tiles, 0, true))
            .into_iter()
            .collect()
    }

    /// A storeroom for things of `sort` (D-493): the square of the frame
    /// nearest the drafting table that is all rock, dug out, with a way in
    /// through its wall from the floor beyond it, one, so that nobody walks
    /// through it to somewhere else (D-517). One walled all round first,
    /// then one that lies open to a passage beside it. So what is stocked
    /// is out of the halls, each sort in a room of its own.
    fn storeroom(&self, sort: u32) -> Option<Marks> {
        // The waste heap off by itself, where its smell reaches nobody
        // (D-512), if there is rock for one there.
        let far = if sort == self.farm.waste {
            self.farm.apart
        } else {
            0
        };
        let room = self.square_room(self.table, STORES, far);
        let (middle, gates) = room.or_else(|| self.square_room(self.table, STORES, 0))?;
        // One way in, and none where it lies open to a passage already: a
        // way through would be walked, over all that lies there (D-517).
        let (x, y, z) = middle;
        let open = [(0_i32, -2_i32), (2, 0), (0, 2), (-2, 0)]
            .iter()
            .any(|&(dx, dy)| self.floor((x.saturating_add(dx), y.saturating_add(dy), z)));
        let gates = gates.into_iter().take(usize::from(!open));
        let digs = square(middle, 1).chain(gates).map(|at| (DIG_MARK, 0, at));
        let piles = square(middle, 1).map(|at| (PILE_MARK, sort, at));
        Some(digs.chain(piles).collect())
    }

    /// Where a room is dug out of a square of the frame that is all rock,
    /// the nearest `by` of those laid out for `area`, or else of any
    /// (D-501): its middle, and its ways in, as
    /// [`Self::storeroom`]'s; `far` tiles off or more.
    fn square_room(&self, by: Spot, area: u32, far: u32) -> Option<(Spot, Vec<Spot>)> {
        self.square_room_where(by, area, far, &|_| true)
    }

    /// As [`Self::square_room`], and where it `may` be.
    fn square_room_where(
        &self,
        by: Spot,
        area: u32,
        far: u32,
        may: &dyn Fn(Spot) -> bool,
    ) -> Option<(Spot, Vec<Spot>)> {
        let reached = self.reached_kept(self.table.2);
        let floor = |at: Spot| reached.contains(&at) && self.floor(at);
        let rock = |at: Spot| self.unmarked_rock(at);
        let ways = |(x, y, z): Spot| {
            [(0_i32, -1_i32), (1, 0), (0, 1), (-1, 0)].map(|(dx, dy)| {
                let off = |far: i32| {
                    (
                        x.saturating_add(dx.saturating_mul(far)),
                        y.saturating_add(dy.saturating_mul(far)),
                        z,
                    )
                };
                (off(2), off(3))
            })
        };
        let laid = |walled: bool, own: bool| {
            self.nearest(by)
                .filter(|&at| at.0.abs_diff(by.0).max(at.1.abs_diff(by.1)) >= far)
                .filter(|&at| self.square_middle(at) && square(at, 1).all(rock))
                // A room for the hurt with nothing by it that is not to be;
                // and nothing of that by them (D-653).
                .filter(|&(x, y, z)| {
                    let bed = (x.saturating_sub(1), y.saturating_sub(1), z);
                    self.belongs(area, (x, y, z)) && (area != LIVING || self.clear_about(bed))
                })
                .filter(|&at| (!own || self.misplaced(area, at) == 0) && may(at))
                .find_map(|middle| {
                    let open = square(middle, 2).filter(|&at| floor(at)).count();
                    if walled && open > 0 {
                        return None;
                    }
                    let gates: Vec<Spot> = ways(middle)
                        .into_iter()
                        .filter(|&(gate, beyond)| rock(gate) && floor(beyond))
                        .map(|(gate, _)| gate)
                        .take(2)
                        .collect();
                    let beside = ways(middle).into_iter().any(|(gate, _)| floor(gate));
                    (!gates.is_empty() || beside).then_some((middle, gates))
                })
        };
        laid(true, true)
            .or_else(|| laid(false, true))
            .or_else(|| laid(true, false))
            .or_else(|| laid(false, false))
    }

    /// The tiles of a stockpile by `anchor`, each of them `free`: a
    /// square of the frame nearest it, whole (D-460); with no frame, or no
    /// square free whole, the nine free tiles nearest it, as before.
    /// None by the hurt nor in a bedroom (D-653).
    fn pile_tiles(&self, anchor: Spot, free: impl Fn(Spot) -> bool) -> Vec<Spot> {
        let free = |at: Spot| free(at) && !self.kept_clear(at);
        let reach = halfway(0, self.economy.frame).saturating_sub(1);
        let whole = (self.economy.frame > 1)
            .then(|| {
                // Of the few nearest, the one walked over least (D-517).
                self.nearest(anchor)
                    .filter(|&at| self.square_middle(at) && square(at, reach).all(&free))
                    .take(PILES_WEIGHED)
                    .min_by_key(|&at| {
                        let astray = self.misplaced(STORES, at);
                        let astray = i64::try_from(astray).unwrap_or(i64::MAX);
                        self.crowding(at).saturating_add(astray)
                    })
            })
            .flatten();
        whole.map_or_else(
            || {
                self.nearest(anchor)
                    .filter(|&at| free(at))
                    .take(PATH_TILES)
                    .collect()
            },
            |middle| square(middle, reach).collect(),
        )
    }

    /// A floor of stone for each room built whose floor is bare (D-421):
    /// its free tiles not yet paved, each a slab, worth the finer look to
    /// the dwarves who see it, as a room laid out with them is (D-333).
    fn refloored(&self, _: Spot) -> Vec<Offer> {
        if self.economy.finish_mood == 0 {
            return Vec::new();
        }
        self.rooms
            .iter()
            .filter_map(|&(x0, y0, x1, y1, z)| {
                let bare: Marks = (y0..=y1)
                    .flat_map(|y| (x0..=x1).map(move |x| (x, y, z)))
                    .filter(|at| !self.paved.contains(at) && self.free(*at))
                    .map(|at| (FLOOR_MARK, 0, at))
                    .collect();
                (!bare.is_empty()).then(|| {
                    let worth = self.finish_worth(&bare);
                    Self::offer(bare, worth, false)
                })
            })
            .collect()
    }

    /// The rock round a room dressed smooth by a mason (D-465): each
    /// tile of rock standing as a wall of a room there is, not smoothed
    /// yet nor marked, a room's at a time; worth the finer look to the
    /// dwarf who sees it, as a wall built is (D-333), for the work alone.
    /// So the masons have rock to dress when no block is to be laid, and
    /// a room dug is finished as one built is.
    fn smoothed_walls(&self, _: Spot) -> Vec<Offer> {
        self.rough_rooms()
            .map(|(_, rough)| {
                let worth = self.finish_worth(&rough);
                Self::offer(rough, worth, false)
            })
            .collect()
    }

    /// Each room there is with rough walls about it: the room, and the
    /// rock to smooth, none marked yet.
    fn rough_rooms(&self) -> impl Iterator<Item = (Walls, Marks)> + '_ {
        let worth_it = self.economy.finish_mood > 0;
        let rooms = self.rooms.iter().filter(move |_| worth_it);
        rooms.filter_map(|&room| {
            let (x0, y0, x1, y1, z) = room;
            let (left, right) = (x0.saturating_sub(1), x1.saturating_add(1));
            let (top, bottom) = (y0.saturating_sub(1), y1.saturating_add(1));
            let rough: Marks = (top..=bottom)
                .flat_map(|y| (left..=right).map(move |x| (x, y, z)))
                .filter(|&(x, y, _)| x == left || x == right || y == top || y == bottom)
                .filter(|at| {
                    self.rock.contains(at)
                        && !self.smoothed.contains(at)
                        && !self.marked.contains(at)
                })
                .map(|at| (SMOOTH_MARK, 0, at))
                .collect();
            (!rough.is_empty()).then_some((room, rough))
        })
    }

    /// The rough walls of a room, drawn in with whatever step the
    /// architect sets down (D-485), without `beside`, the step's own
    /// marks: of the room the dwarves walk most in, as beauty lifts those
    /// who see it. As drawings of their own, what beauty a colony had hung
    /// on whether anything else was ever worth less.
    pub fn walls_with(&self, beside: &[(u32, u32, Spot)]) -> Vec<(u32, u32, Spot)> {
        let walked = |&(x0, y0, x1, y1, level): &Walls| {
            self.footfall
                .iter()
                .filter(|&&((x, y, z), _)| {
                    z == level && (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
                })
                .map(|&(_, tile)| u64::from(tile.steps))
                .fold(0, u64::saturating_add)
        };
        self.rough_rooms()
            .max_by_key(|(room, _)| (walked(room), std::cmp::Reverse(*room)))
            .into_iter()
            .flat_map(|(_, rough)| rough)
            .filter(|&(_, _, at)| beside.iter().all(|&(_, _, mark)| mark != at))
            .collect()
    }

    /// A path of stone where the dwarves walk most (D-426): the busiest
    /// tiles of bare floor, those walked on more than the floor is on
    /// the whole, worth the finer look to those who pass over them, as a
    /// room's floor is (D-421).
    fn paved_paths(&self, _: Spot) -> Vec<Offer> {
        if self.economy.finish_mood == 0 {
            return Vec::new();
        }
        let walked: Vec<(Spot, u32)> = self
            .footfall
            .iter()
            .map(|&(at, tile)| (at, tile.steps))
            .filter(|&(at, steps)| steps > 0 && !self.paved.contains(&at) && self.free(at))
            .collect();
        let count = u64::try_from(walked.len()).unwrap_or(u64::MAX).max(1);
        let mean = walked
            .iter()
            .map(|&(_, steps)| u64::from(steps))
            .fold(0_u64, u64::saturating_add)
            .checked_div(count)
            .unwrap_or(0);
        let mut busy: Vec<(Spot, u32)> = walked
            .into_iter()
            .filter(|&(_, steps)| u64::from(steps) > mean)
            .collect();
        busy.sort_by_key(|&(at, steps)| (std::cmp::Reverse(steps), at));
        let path: Marks = self
            .street(&busy)
            .unwrap_or_else(|| busy.iter().take(PATH_TILES).map(|&(at, _)| at).collect())
            .into_iter()
            .map(|at| (FLOOR_MARK, 0, at))
            .collect();
        (!path.is_empty())
            .then(|| {
                let worth = self.finish_worth(&path);
                Self::offer(path, worth, false)
            })
            .into_iter()
            .collect()
    }

    /// The street to pave, of the tiles walked most, `busy`, each with its
    /// steps (D-460): of the stretches of the frame's lines, each from one
    /// crossing to the next, the one walked most, all of it that is free
    /// and bare; a crossing counts with the line across the map. So that
    /// paths of stone run straight between the squares, from crossing to
    /// crossing, and grow where the dwarves walk, not in patches. None
    /// with no frame, or with no line walked.
    fn street(&self, busy: &[(Spot, u32)]) -> Option<Vec<Spot>> {
        let stretch_of = |at: Spot| {
            let (across, down) = self.past_line(at)?;
            // Its level, whether it runs down the map, the line it is on,
            // and where along it it starts.
            let on_row = (down == 0).then(|| (at.2, false, at.1, at.0.saturating_sub(across)));
            let on_column = (across == 0).then(|| (at.2, true, at.0, at.1.saturating_sub(down)));
            on_row.or(on_column)
        };
        let mut walked: BTreeMap<(i32, bool, i32, i32), u64> = BTreeMap::new();
        for (stretch, steps) in busy
            .iter()
            .filter_map(|&(at, steps)| Some((stretch_of(at)?, steps)))
        {
            let sum = walked.entry(stretch).or_default();
            *sum = sum.saturating_add(u64::from(steps));
        }
        let (&(z, runs_down, line, start), _) = walked
            .iter()
            .max_by_key(|&(&stretch, &steps)| (steps, std::cmp::Reverse(stretch)))?;
        Some(
            (0..self.economy.frame)
                .map(|along| start.saturating_add(along))
                .map(|along| {
                    if runs_down {
                        (line, along, z)
                    } else {
                        (along, line, z)
                    }
                })
                .filter(|at| !self.paved.contains(at) && self.free(*at))
                .collect(),
        )
    }

    /// [`Self::paved_paths`], and [`Self::torches`] (D-427): both what
    /// finishes where the dwarves walk.
    fn paved_paths_and_torches(&self, anchor: Spot) -> Vec<Offer> {
        let mut offers = self.paved_paths(anchor);
        offers.extend(self.torches());
        offers
    }

    /// Torches where they are worth their work, what light lifts the
    /// dwarves who would be in it (D-427, D-483), of the blocks to spare;
    /// with none to spare, none: what lacks blocks makes them dear, and
    /// rock was dug for them before a wall was ever smoothed.
    fn torches(&self) -> Option<Offer> {
        let worth = |ticks| self.light_worth(ticks);
        let spots = self.dark_spots(self.spare, |at, ticks| {
            worth(ticks) > self.price(&[(TORCH_MARK, 0, at)]).work
        });
        let sum = spots.iter().map(|&(_, ticks)| worth(ticks));
        let sum = sum.fold(0, u64::saturating_add);
        let marks: Marks = spots.iter().map(|&(at, _)| (TORCH_MARK, 0, at)).collect();
        (!marks.is_empty()).then(|| Self::offer(marks, sum, false))
    }

    /// The torches the architect draws in with whatever step it sets down
    /// (D-483), without `beside`, the step's own marks: where `torch_due`
    /// ticks or more were spent in the dark, of the blocks there are. No drawing of their own: a colony waits on each, and torches
    /// took the turns its walls were to be smoothed in.
    pub fn torches_with(&self, beside: &[(u32, u32, Spot)]) -> Vec<(u32, u32, Spot)> {
        let due = u64::from(self.economy.torch_due).max(1);
        self.dark_spots(self.blocks, |at, ticks| {
            ticks >= due && beside.iter().all(|&(_, _, mark)| mark != at)
        })
        .into_iter()
        .map(|(at, _)| (TORCH_MARK, 0, at))
        .collect()
    }

    /// Where torches light the most of the time the dwarves spend below
    /// the surface out of any torch's light, living, walking and working
    /// (D-483): each on a tile they come by, `torch_apart` from the
    /// nearest, with the ticks it lights, the most first; as many as `due`
    /// says and `blocks` pay for.
    fn dark_spots(&self, blocks: u32, due: impl Fn(Spot, u64) -> bool) -> Vec<(Spot, u64)> {
        if self.economy.light_mood == 0 {
            return Vec::new();
        }
        let apart = self.economy.torch_apart;
        let reach = i32::try_from(self.economy.torch_light).unwrap_or(i32::MAX);
        let near = |(ax, ay, az): Spot, (bx, by, bz): Spot, within: u32| {
            az == bz && ax.abs_diff(bx).max(ay.abs_diff(by)) < within
        };
        let served = |at: Spot| self.torches.iter().any(|&torch| near(torch, at, apart));
        // The time in the dark a torch on each tile would light: each
        // tile's, counted for all it would be lit from.
        let around = |(x, y, z): Spot| {
            let across = x.saturating_sub(reach)..=x.saturating_add(reach);
            across.flat_map(move |x| {
                (y.saturating_sub(reach)..=y.saturating_add(reach)).map(move |y| (x, y, z))
            })
        };
        let mut dark: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .filter(|&&(at, tile)| at.2 > 0 && tile.dark > 0 && !served(at))
            .map(|&(at, tile)| (at, tile.dark))
            .collect();
        let levels: BTreeSet<i32> = dark.keys().map(|at| at.2).collect();
        let levels: Vec<i32> = levels.into_iter().collect();
        let place = |at: Spot| colony_core::maps::index_of(self.width, self.height, &levels, at);
        let side = |tiles: i32| usize::try_from(tiles).unwrap_or(0);
        let all = side(self.width)
            .saturating_mul(side(self.height))
            .saturating_mul(levels.len());
        let mut lights: Vec<u64> = vec![0; all];
        for (&at, &ticks) in &dark {
            for from in around(at).filter_map(place) {
                lights[from] = lights[from].saturating_add(u64::from(ticks));
            }
        }
        let lit = |lights: &[u64], at: Spot| place(at).map_or(0, |at| lights[at]);
        let mut stands: Vec<Spot> = self
            .footfall
            .iter()
            .map(|&(at, _)| at)
            .filter(|&at| lit(&lights, at) > 0 && !served(at) && self.free(at))
            .collect();
        let mut spots: Vec<(Spot, u64)> = Vec::new();
        let paid = blocks.checked_div(self.torch_blocks).unwrap_or(u32::MAX);
        let paid = usize::try_from(paid).unwrap_or(usize::MAX);
        while spots.len() < paid
            && let Some((at, ticks)) = stands
                .iter()
                .map(|&at| (at, lit(&lights, at)))
                .max_by_key(|&(at, ticks)| (ticks, std::cmp::Reverse(at)))
                .filter(|&(at, ticks)| due(at, ticks))
        {
            spots.push((at, ticks));
            // What it lights is dark no more to the next.
            for tile in around(at) {
                let Some(ticks) = dark.remove(&tile) else {
                    continue;
                };
                for from in around(tile).filter_map(place) {
                    lights[from] = lights[from].saturating_sub(u64::from(ticks));
                }
            }
            stands.retain(|&stand| !near(stand, at, apart));
        }
        spots
    }

    /// What lighting `ticks` of the time the dwarves spent in the dark is
    /// worth (D-483): what light lifts one of them, for each who was there
    /// all of the time the maps remember.
    fn light_worth(&self, ticks: u64) -> u64 {
        u64::from(self.economy.light_mood)
            .saturating_mul(u64::from(self.economy.horizon))
            .checked_div(MOOD_RANGE)
            .unwrap_or(0)
            .saturating_mul(ticks)
            .checked_div(u64::from(self.economy.fade_every))
            .unwrap_or(0)
    }

    /// A stockpile down where most of the colony's workshops are, if that
    /// is below every stockpile it has (D-421).
    fn pile_below(&self) -> Option<Offer> {
        let mut by_level: BTreeMap<i32, Vec<Spot>> = BTreeMap::new();
        for &(_, at) in &self.shops {
            by_level.entry(at.2).or_default().push(at);
        }
        // The level with the most workshops; of equals, the deepest.
        let (level, shops) = by_level
            .into_iter()
            .max_by_key(|(level, shops)| (shops.len(), *level))?;
        // Levels count down: the deepest stockpile's is the most.
        let deepest = self.pile_levels.iter().copied().max()?;
        if level <= deepest {
            return None;
        }
        let count = i32::try_from(shops.len()).unwrap_or(i32::MAX).max(1);
        let mean = |of: fn(&Spot) -> i32| {
            shops
                .iter()
                .map(of)
                .fold(0_i32, i32::saturating_add)
                .checked_div(count)
                .unwrap_or(0)
        };
        let middle = (mean(|at| at.0), mean(|at| at.1), level);
        let tiles: Vec<(u32, u32, Spot)> = self
            .pile_tiles(middle, |at| {
                self.free(at) && !self.strewn.contains(&at) && self.keeps_joined(at)
            })
            .into_iter()
            .map(|at| (PILE_MARK, 0, at))
            .collect();
        let climbs =
            u64::from(level.abs_diff(deepest)).saturating_mul(u64::from(self.economy.climb));
        let worth = climbs.saturating_mul(u64::from(self.weights.trips));
        (!tiles.is_empty()).then(|| Self::offer(tiles, worth, false))
    }

    /// Another coffer (D-459) on a level with none, built or marked, where
    /// dwarves stand whose pay is in arrears, or, with none in arrears,
    /// where they have their beds: on free floor nearest the first of
    /// them. To those in arrears it is worth a home's mood each; to those
    /// who sleep there, the climb to the nearest coffer and back it
    /// spares each, the trips the plan weighs. The colony then appoints it
    /// a paymaster, and its treasurer carries it the pay owed on its
    /// level.
    fn coffer(&self, _: Spot) -> Vec<Offer> {
        // The colony's first (D-521), once it lives below and has a bed for
        // each: a must-have, as with none nobody is paid nor pays. By the
        // drafting table, where its business is.
        if self.coffers.is_empty() {
            let settled = self.table.2 > 0
                && u32::try_from(self.beds.len()).unwrap_or(u32::MAX) >= self.dwarves;
            let by = self
                .nearest(self.table)
                .filter(|_| settled)
                .find(|&at| self.free(at) && !self.avenue(at) && self.keeps_joined(at));
            return by
                .map(|at| Self::offer(vec![(COFFER_MARK, 0, at)], 0, true))
                .into_iter()
                .collect();
        }
        let kept: BTreeSet<i32> = self.coffers.iter().map(|at| at.2).collect();
        let without = |spots: &[Spot]| -> Vec<Spot> {
            let first = spots.iter().find(|at| !kept.contains(&at.2));
            spots
                .iter()
                .copied()
                .filter(|at| first.is_some_and(|first| first.2 == at.2))
                .collect()
        };
        let many = |spots: &[Spot]| u32::try_from(spots.len()).unwrap_or(u32::MAX);
        let unpaid = without(&self.unpaid);
        let abed = without(&self.beds);
        let (spots, worth) = if unpaid.is_empty() {
            // The climb from their level to the nearest coffer's.
            let away = |z: i32| {
                kept.iter()
                    .map(|level| level.abs_diff(z))
                    .min()
                    .unwrap_or(0)
            };
            let climb = abed.first().map_or(0, |at| away(at.2));
            let spared = u64::from(many(&abed))
                .saturating_mul(u64::from(climb))
                .saturating_mul(u64::from(self.climb()))
                .saturating_mul(2);
            (abed, spared.saturating_mul(u64::from(self.weights.trips)))
        } else {
            let worth = self.mood_worth(self.economy.home_mood, many(&unpaid));
            (unpaid, worth)
        };
        spots
            .first()
            .and_then(|&from| {
                self.nearest(from)
                    .find(|&at| self.free(at) && self.keeps_joined(at))
            })
            .map(|at| Self::offer(vec![(COFFER_MARK, 0, at)], worth, false))
            .into_iter()
            .collect()
    }

    /// A supply below (D-235), worth the walk it spares the needs, the
    /// trips the plan weighs.
    fn supplied(&self, _: Spot) -> Vec<Offer> {
        let trips = u64::from(self.weights.trips);
        self.supply_worth()
            .map(|(spared, at)| {
                Self::offer(self.supply_marks(at), spared.saturating_mul(trips), false)
            })
            .into_iter()
            .collect()
    }

    /// A vein of ore dug out as a chamber (D-363): of the levels as the
    /// corridors go (D-151), the vein nearest the floor reached, all of
    /// it, its notches and the slivers of rock within it dug too, so that
    /// its outline is even; and a passage to it, two wide, straight or
    /// with one turn, from the nearest floor; one wide by the shortest
    /// way where no straight way runs through rock alone.
    fn chamber(&self) -> Option<Marks> {
        let mut levels = self.sought();
        levels.sort_by_key(|&z| {
            (
                std::cmp::Reverse(self.lacked_on(z)),
                !self.watered.contains(&z),
                std::cmp::Reverse(z),
            )
        });
        levels.into_iter().find_map(|z| self.chamber_on(z))
    }

    /// [`Self::chamber`] on level `z`.
    fn chamber_on(&self, z: i32) -> Option<Marks> {
        let reached = self.reached(z);
        // The ore nearest the floor, through rock not marked.
        let mut came: BTreeMap<Spot, Spot> = reached.iter().map(|&at| (at, at)).collect();
        let mut queue: std::collections::VecDeque<Spot> = reached.iter().copied().collect();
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
        // The vein, all of it.
        let mut chamber: BTreeSet<Spot> = BTreeSet::from([found]);
        let mut vein = vec![found];
        while let Some(at) = vein.pop() {
            for next in around(at) {
                if self.ore.contains(&next) && self.unmarked_rock(next) && chamber.insert(next) {
                    vein.push(next);
                }
            }
        }
        // Its outline evened: rock with three sides in it, or two
        // opposite, a notch or a sliver, dug with it, till none is left;
        // and a sliver between it and floor dug before, so that veins side
        // by side open into one hall, not stripes (D-364).
        loop {
            let open = |at: &Spot| chamber.contains(at) || reached.contains(at);
            let even: Vec<Spot> = chamber
                .iter()
                .flat_map(|&at| around(at))
                .filter(|&at| self.unmarked_rock(at) && !chamber.contains(&at))
                .filter(|&at| {
                    let [north, west, east, south] = around(at).map(|side| chamber.contains(&side));
                    let sides = [north, west, east, south]
                        .into_iter()
                        .filter(|&side| side)
                        .count();
                    let [n, w, e, s] = around(at).map(|side| open(&side));
                    sides >= 3 || (n && s) || (e && w)
                })
                .collect();
            if even.is_empty() {
                break;
            }
            chamber.extend(even);
        }
        let passage = self.straight_way(&reached, &chamber).unwrap_or_else(|| {
            // The shortest way, one wide.
            let mut way = BTreeSet::new();
            let mut at = came.get(&found).copied().unwrap_or(found);
            while self.unmarked_rock(at) && way.insert(at) {
                at = came.get(&at).copied().unwrap_or(at);
            }
            way
        });
        Some(
            chamber
                .into_iter()
                .chain(passage)
                .collect::<BTreeSet<Spot>>()
                .into_iter()
                .map(|at| (DIG_MARK, 0, at))
                .collect(),
        )
    }

    /// A main hall into rock not yet seen (D-365), in place of a tunnel
    /// one wide to it: straight, three wide, from the floor the colony
    /// reaches and knows, till its middle row comes to a tile not seen,
    /// through rock not marked alone, keeping two rows of rock from any
    /// floor along its sides past its first two tiles, so that halls do
    /// not run side by side. Of all, the shortest, then the nearest a
    /// stair; on the levels in the order a prospect takes them.
    fn hall(&self) -> Option<Marks> {
        self.sought().into_iter().find_map(|z| self.hall_on(z))
    }

    /// [`Self::hall`] on level `z`.
    fn hall_on(&self, z: i32) -> Option<Marks> {
        let reached = self.reached(z);
        let floor = |at: Spot| reached.contains(&at) || self.floor(at);
        let stairs: Vec<Spot> = self
            .stairs
            .iter()
            .flat_map(|&(x, y, on)| [(x, y, on), (x, y, on.saturating_add(1))])
            .filter(|&(_, _, on)| on == z)
            .collect();
        let near_stair = |(x, y, _): Spot| {
            stairs
                .iter()
                .map(|&(sx, sy, _)| sx.abs_diff(x).saturating_add(sy.abs_diff(y)))
                .min()
                .unwrap_or(u32::MAX)
        };
        let starts: Vec<Spot> = reached
            .iter()
            .copied()
            .filter(|&at| self.floor(at) && self.knows(at))
            .collect();
        // The best so far: how many tiles, how far from a stair, where
        // from and which way; and its tiles.
        let mut best: Option<(HallKey, Vec<Spot>)> = None;
        for &start in &starts {
            for (dx, dy) in [(0_i32, -1_i32), (1, 0), (0, 1), (-1, 0)] {
                let (px, py) = (dy, dx);
                let mut tiles = Vec::new();
                let mut seen_new = false;
                for k in 1_i32.. {
                    let middle = (
                        start.0.saturating_add(dx.saturating_mul(k)),
                        start.1.saturating_add(dy.saturating_mul(k)),
                        z,
                    );
                    let row = [-1_i32, 0, 1].map(|side| {
                        (
                            middle.0.saturating_add(px.saturating_mul(side)),
                            middle.1.saturating_add(py.saturating_mul(side)),
                            z,
                        )
                    });
                    if !row.iter().all(|&at| self.unmarked_rock(at)) {
                        break;
                    }
                    let apart = k <= 2
                        || [-3_i32, -2, 2, 3].iter().all(|&side| {
                            !floor((
                                middle.0.saturating_add(px.saturating_mul(side)),
                                middle.1.saturating_add(py.saturating_mul(side)),
                                z,
                            ))
                        });
                    if !apart {
                        break;
                    }
                    tiles.extend(row);
                    if !self.knows(middle) {
                        seen_new = true;
                        break;
                    }
                }
                if !seen_new {
                    continue;
                }
                // Along a row of the frame's squares, their whole width,
                // before any that cuts across its lines (D-460).
                let half = halfway(0, self.economy.frame);
                let off = self.past_line(start).is_some_and(|(across, down)| {
                    if dx == 0 {
                        across != half
                    } else {
                        down != half
                    }
                });
                let key = (off, tiles.len(), near_stair(start), start, (dx, dy));
                if best.as_ref().is_none_or(|(other, _)| key < *other) {
                    best = Some((key, tiles));
                }
            }
        }
        best.map(|(_, tiles)| tiles.into_iter().map(|at| (DIG_MARK, 0, at)).collect())
    }

    /// A passage two wide from the floor `reached` to `chamber` (D-363),
    /// straight or with one turn, through rock not marked alone: from the
    /// floor and the chamber's tile nearest each other, across then down,
    /// or down then across, the first that runs through rock; with a
    /// second row beside it, south of a run across and east of one down,
    /// where there is rock to dig. None if neither does.
    fn straight_way(
        &self,
        reached: &BTreeSet<Spot>,
        chamber: &BTreeSet<Spot>,
    ) -> Option<BTreeSet<Spot>> {
        let distance = |a: Spot, b: Spot| a.0.abs_diff(b.0).saturating_add(a.1.abs_diff(b.1));
        let (from, to) = reached
            .iter()
            .flat_map(|&floor| chamber.iter().map(move |&inside| (floor, inside)))
            .min_by_key(|&(floor, inside)| (distance(floor, inside), floor, inside))?;
        let step = |a: i32, b: i32| (b.saturating_sub(a)).signum();
        let leg = |start: Spot, across_first: bool| -> Vec<Spot> {
            let (mut x, mut y, z) = start;
            let mut tiles = Vec::new();
            let mut walk = |horizontal: bool, tiles: &mut Vec<Spot>| loop {
                let (target, now) = if horizontal { (to.0, x) } else { (to.1, y) };
                if now == target {
                    break;
                }
                if horizontal {
                    x = x.saturating_add(step(x, to.0));
                } else {
                    y = y.saturating_add(step(y, to.1));
                }
                tiles.push((x, y, z));
            };
            walk(across_first, &mut tiles);
            walk(!across_first, &mut tiles);
            tiles
        };
        [true, false].into_iter().find_map(|across_first| {
            let tiles: Vec<Spot> = leg(from, across_first)
                .into_iter()
                .take_while(|at| !chamber.contains(at))
                .collect();
            tiles.iter().all(|&at| self.unmarked_rock(at)).then(|| {
                // A second row beside it, south of a run across and
                // east of one down, where there is rock.
                let mut way: BTreeSet<Spot> = tiles.iter().copied().collect();
                let starts = std::iter::once(from).chain(tiles.iter().copied());
                for ((_, ay, _), (bx, by, z)) in starts.zip(tiles.iter().copied()) {
                    let beside = if ay == by {
                        (bx, by.saturating_add(1), z)
                    } else {
                        (bx.saturating_add(1), by, z)
                    };
                    if self.unmarked_rock(beside) && !chamber.contains(&beside) {
                        way.insert(beside);
                    }
                }
                way
            })
        })
    }

    /// The ore the colony has found in the rock it knows of, and that
    /// rock (D-395): the ore and rock it sees now, on every level, and what
    /// it has mined of each, so that ore dug out still counts.
    fn ore_found(&self) -> (u64, u64) {
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let ore = count(self.ore.iter().filter(|&&at| self.knows(at)).count());
        let rock = count(self.rock.iter().filter(|&at| self.knows(at)).count());
        (
            ore.saturating_add(self.economy.ore_dug),
            rock.saturating_add(self.economy.rock_dug),
        )
    }

    /// The ore `tiles` of rock not yet seen likely hold, at what a tile of
    /// ore is worth: as many of them as the rock the colony has found holds
    /// ore (D-395).
    fn unseen_worth(&self, tiles: u64) -> u64 {
        let (ore, rock) = self.ore_found();
        tiles
            .saturating_mul(ore)
            .saturating_mul(u64::from(self.economy.ore))
            .checked_div(rock)
            .unwrap_or(0)
    }

    /// What digging `dug` into rock not yet seen is worth (D-368): the ore
    /// the tiles not seen beside it likely hold, as much as the rock the
    /// colony has found held (D-395); and, while the colony wants blocks,
    /// short of rooms or with none to spare, the stone it digs. Before, as
    /// much as the rock seen on its level held: once its ore was dug out,
    /// none, and the colony dug no more.
    fn explore_worth(&self, dug: &[(u32, u32, Spot)]) -> u64 {
        let unseen: BTreeSet<Spot> = dug
            .iter()
            .flat_map(|&(_, _, at)| around(at))
            .filter(|&at| self.inner(at) && !self.knows(at))
            .collect();
        let ore = self
            .unseen_worth(u64::try_from(unseen.len()).unwrap_or(u64::MAX))
            .saturating_mul(self.wanting(dug));
        let stone = if self.short_of_rooms || self.spare == 0 {
            u64::try_from(dug.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(u64::from(self.economy.stone))
        } else {
            0
        };
        ore.saturating_add(stone)
    }

    /// A passage one wide the dwarves walk, widened by a row of the rock
    /// along it (D-370): of the floor walked with rock on both sides
    /// across the way, the run with the most steps, the rock along one
    /// side of it, the side with rock beyond, so that no sliver is left;
    /// worth `widen` ticks of work for each step on the run. So the ways
    /// walked most grow into halls, a row at a time, and those seldom
    /// walked stay narrow: the architect's taste, weighed by the traffic.
    fn widened(&self, _: Spot) -> Vec<Offer> {
        if self.economy.widen == 0 {
            return Vec::new();
        }
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .filter(|(_, tile)| tile.steps > 0)
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let rock = |at: Spot| self.unmarked_rock(at) && self.knows(at);
        // A narrow tile and the way it runs: rock to its north and south
        // runs across; to its east and west, down.
        let runs_across = |(x, y, z): Spot| {
            self.floor((x, y, z))
                && rock((x, y.saturating_sub(1), z))
                && rock((x, y.saturating_add(1), z))
        };
        let runs_down = |(x, y, z): Spot| {
            self.floor((x, y, z))
                && rock((x.saturating_sub(1), y, z))
                && rock((x.saturating_add(1), y, z))
        };
        let mut best: Option<(u64, Marks)> = None;
        for &start in steps.keys() {
            for across in [true, false] {
                let narrow = |at: Spot| {
                    if across {
                        runs_across(at)
                    } else {
                        runs_down(at)
                    }
                };
                if !narrow(start) {
                    continue;
                }
                let along = |at: Spot, way: i32| {
                    if across {
                        (at.0.saturating_add(way), at.1, at.2)
                    } else {
                        (at.0, at.1.saturating_add(way), at.2)
                    }
                };
                // Only from its first tile, west or north, each run once.
                if narrow(along(start, -1)) {
                    continue;
                }
                let mut run = vec![start];
                while let Some(&last) = run.last() {
                    let next = along(last, 1);
                    if !narrow(next) {
                        break;
                    }
                    run.push(next);
                }
                let walked: u64 = run
                    .iter()
                    .map(|at| u64::from(steps.get(at).copied().unwrap_or(0)))
                    .fold(0, u64::saturating_add);
                // The side with rock beyond the row, no sliver left.
                let side = |at: Spot, way: i32| {
                    if across {
                        (at.0, at.1.saturating_add(way), at.2)
                    } else {
                        (at.0.saturating_add(way), at.1, at.2)
                    }
                };
                let row = [1_i32, -1].into_iter().find_map(|way| {
                    run.iter()
                        .all(|&at| rock(side(at, way.saturating_mul(2))))
                        .then(|| run.iter().map(|&at| side(at, way)).collect::<Vec<Spot>>())
                });
                let Some(row) = row else {
                    continue;
                };
                let worth = walked.saturating_mul(u64::from(self.economy.widen));
                if best.as_ref().is_none_or(|(other, _)| worth > *other) {
                    best = Some((worth, row.into_iter().map(|at| (DIG_MARK, 0, at)).collect()));
                }
            }
        }
        best.map(|(worth, marks)| Self::offer(marks, worth, false))
            .into_iter()
            .collect()
    }

    /// Another way through (D-494): of the `SHORT_FROM` floor tiles walked
    /// most with rock beside them, that from which a passage straight
    /// through the rock, `short_most` tiles long at the most, comes out on
    /// floor `short_walk` times as far to walk to and more: two wide where
    /// the rock beside it lets it be, worth the walk it spares each who
    /// passes there. So a hall comes to have more than one way in and out,
    /// and those who come need not pass all those who go.
    fn shortcut(&self, _: Spot) -> Vec<Offer> {
        let most = self.economy.short_most;
        if most == 0 {
            return Vec::new();
        }
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .filter(|&&((_, _, z), tile)| z > 0 && tile.steps > 0)
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let rock = |at: Spot| self.unmarked_rock(at) && self.knows(at);
        let mut busiest: Vec<(u32, Spot)> = steps
            .iter()
            .filter(|&(&at, _)| self.floor(at) && around(at).into_iter().any(rock))
            .map(|(&at, &steps)| (steps, at))
            .collect();
        busiest.sort_unstable_by(|a, b| b.cmp(a));
        let mut best: Option<(u64, Marks)> = None;
        for &(walked, from) in busiest.iter().take(SHORT_FROM) {
            let mut walks: Option<BTreeMap<Spot, u32>> = None;
            for (dx, dy) in [(0_i32, -1_i32), (1, 0), (0, 1), (-1, 0)] {
                let off = |along: i32, aside: i32| {
                    (
                        from.0
                            .saturating_add(dx.saturating_mul(along))
                            .saturating_add(dy.saturating_mul(aside)),
                        from.1
                            .saturating_add(dy.saturating_mul(along))
                            .saturating_add(dx.saturating_mul(aside)),
                        from.2,
                    )
                };
                let long = (1..).take_while(|&along| rock(off(along, 0))).last();
                let Some(long) = long.filter(|&long| long <= most) else {
                    continue;
                };
                let out = off(long.saturating_add(1), 0);
                if !self.floor(out) || !steps.contains_key(&out) {
                    continue;
                }
                let through = u32::try_from(long).unwrap_or(u32::MAX).saturating_add(1);
                // How far each floor is to walk, as far as counts, none
                // farther: worked out once for each tile it starts from.
                let far = through
                    .saturating_mul(self.economy.short_walk)
                    .max(self.economy.short_least);
                let reach = u32::try_from(most)
                    .unwrap_or(0)
                    .saturating_mul(self.economy.short_walk.saturating_mul(2));
                let walks = walks.get_or_insert_with(|| self.walks_from(from, reach));
                let walk = walks.get(&out).copied().unwrap_or(reach);
                if walk < far {
                    continue;
                }
                let passes = walked.min(steps.get(&out).copied().unwrap_or(0));
                let worth = u64::from(walk.saturating_sub(through))
                    .saturating_mul(u64::from(passes))
                    .saturating_mul(u64::from(self.economy.widen));
                if best.as_ref().is_some_and(|(other, _)| worth <= *other) {
                    continue;
                }
                let row = |aside: i32| (1..=long).map(move |along| (along, aside));
                let second = [1_i32, -1]
                    .into_iter()
                    .find(|&aside| row(aside).all(|(along, aside)| rock(off(along, aside))));
                let dug = row(0).chain(second.into_iter().flat_map(row));
                let marks = dug.map(|(along, aside)| (DIG_MARK, 0, off(along, aside)));
                best = Some((worth, marks.collect()));
            }
        }
        best.map(|(worth, marks)| Self::offer(marks, worth, false))
            .into_iter()
            .collect()
    }

    /// Another way through, or else the passage walked most widened, drawn
    /// in with what the architect draws, `beside` (D-494), while there is
    /// little rock to dig and it is worth its digging; none of it marked by
    /// that. Weighed with the rest alone, a room was always worth more.
    pub fn ways_with(&self, beside: &[(u32, u32, Spot)]) -> Marks {
        let taken = |marks: &Marks| {
            marks
                .iter()
                .any(|&(_, _, at)| beside.iter().any(|&(_, _, other)| other == at))
        };
        let ways = self.shortcut(self.table).into_iter();
        ways.chain(self.widened(self.table))
            .filter(|_| self.to_dig < self.dig_low())
            .filter(|offer| offer.worth > self.price_of(&offer.step).work)
            .filter_map(|offer| offer.step.marks())
            .find(|marks| !taken(marks))
            .unwrap_or_default()
    }

    /// How far each floor tile is to walk from `from` on its level, up to
    /// `reach`.
    fn walks_from(&self, from: Spot, reach: u32) -> BTreeMap<Spot, u32> {
        let mut walks = BTreeMap::from([(from, 0_u32)]);
        let mut queue = std::collections::VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            let walk = walks.get(&at).copied().unwrap_or(0).saturating_add(1);
            if walk > reach {
                break;
            }
            for next in around(at) {
                if self.floor(next) && !walks.contains_key(&next) {
                    walks.insert(next, walk);
                    queue.push_back(next);
                }
            }
        }
        walks
    }

    /// How many times as much the ore `dug` reaches is worth as ore the
    /// colony has enough of (D-492): once more, `ore_lacked` times over, for
    /// each ore of its level's rock it lacks.
    fn wanting(&self, dug: &[(u32, u32, Spot)]) -> u64 {
        let lacked = dug
            .first()
            .map_or(0, |&(_, _, (_, _, z))| self.lacked_on(z));
        u64::try_from(lacked)
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::from(self.economy.ore_lacked))
            .saturating_add(1)
    }

    /// What `tiles` of ore are worth, one at least.
    fn ore_worth(&self, tiles: usize) -> u64 {
        u64::try_from(tiles.max(1))
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::from(self.economy.ore))
    }

    /// A corridor to ore, or into rock not yet seen, while little is
    /// marked to dig (D-151, D-293), worth the ore it reaches.
    fn ore_dug(&self, _: Spot) -> Vec<Offer> {
        // One vein at a time (D-492): with another marked before the last was
        // dug, rock was dug for nothing else, and the dwarves had no rooms.
        if self.marked.iter().any(|at| self.ore.contains(at)) {
            return Vec::new();
        }
        if self.to_dig >= self.dig_low() {
            return Vec::new();
        }
        self.chamber()
            .or_else(|| self.hall())
            .or_else(|| self.prospect())
            .map(|dug| {
                let ore = dug
                    .iter()
                    .filter(|&&(_, _, at)| self.ore.contains(&at))
                    .count();
                let worth = if ore > 0 {
                    self.ore_worth(ore).saturating_mul(self.wanting(&dug))
                } else {
                    self.explore_worth(&dug)
                };
                // Weighed with the rest (D-427): a must-have while the crowd
                // was short of rock, it was marked every sweep, and nothing
                // else was built; the architect drafts faster for a crowd
                // instead.
                Self::offer(dug, worth, false)
            })
            .into_iter()
            .collect()
    }

    /// A way to the nearest level with ore not yet reached (D-150), worth
    /// the ore known there; to a level never seen, the ore its rock likely
    /// holds, as the rock the colony has found did (D-395).
    fn way_down(&self, _: Spot) -> Vec<Offer> {
        self.unreached()
            .filter(|&z| self.opening != Some(z))
            .map(|z| (z, self.ore.iter().filter(|&&(_, _, on)| on == z).count()))
            // No deeper than is due, but to ore it knows of (D-492): a
            // level's rock promised more than all else, each time, and a
            // colony dug down to the twenty-fourth and drew no rooms.
            .filter(|&(z, known)| known > 0 || self.settling || z <= self.due_depth)
            .map(|(z, known)| {
                let worth = if known > 0 {
                    self.ore_worth(known)
                } else {
                    let across = u64::from(self.width.saturating_sub(2).unsigned_abs());
                    let down = u64::from(self.height.saturating_sub(2).unsigned_abs());
                    self.unseen_worth(across.saturating_mul(down))
                };
                // First of all, a must-have as soon as there are the
                // blocks for it, while the colony has yet to dig down to
                // where it is to live (D-467); a stair's blocks are kept
                // aside for it as it is (D-150). Not before it has them:
                // a must-have that lacked its blocks made a block worth
                // so much to it that the mason's bench waited, and no
                // block was made.
                let step = Step::Open(z);
                // So too once the colony is due that deep (D-492): weighed
                // with the rest, the way down waited for blocks to spare
                // for ever, and colonies lived on five levels.
                let must =
                    (self.settling || self.due(z)) && self.price_of(&step).blocks <= self.blocks;
                Offer { step, worth, must }
            })
            .into_iter()
            .collect()
    }

    /// Another stair (D-276), worth the walk it spares the crossings.
    fn stair(&self, _: Spot) -> Vec<Offer> {
        let trips = u64::from(self.weights.trips);
        self.second_stair_worth()
            .map(|(spared, at)| {
                Self::offer(
                    vec![(STAIR_MARK, 0, at)],
                    spared.saturating_mul(trips),
                    false,
                )
            })
            .into_iter()
            .collect()
    }

    /// The drafting table built down where the colony is to live
    /// (D-426); a workshop taken apart where nobody walks to it (D-296),
    /// worth the blocks it gives back; and another of a number in use
    /// built where the dwarves now walk, worth the walk it spares.
    fn moved(&self, anchor: Spot) -> Vec<Offer> {
        // The colony gone down to live, first (D-426).
        let mut offers = self.descend(anchor);
        if let Some(apart) = self.take_apart() {
            let blocks: u32 = apart
                .iter()
                .map(|&(_, number, _)| self.blocks_of(SITE_MARK, number))
                .sum();
            let worth = u64::from(blocks).saturating_mul(u64::from(self.economy.block));
            // The drafting table left above once the colony lives below, a
            // must-have: weighed by its blocks alone, it stood on for ever
            // (D-426).
            let table = apart.iter().any(|&(_, number, _)| number == DRAFTING_TABLE);
            offers.push(Self::offer(apart, worth, table));
        }
        if let Some(moved) = self.expand() {
            let at: Vec<Spot> = moved.iter().map(|&(_, _, at)| at).take(1).collect();
            let spared = self.site_worth(&at).first().copied().unwrap_or(0);
            offers.push(Self::offer(
                moved,
                u64::try_from(spared.max(0)).unwrap_or(0),
                false,
            ));
        }
        offers
    }

    /// With nothing marked to dig, a corridor dug for its stone into rock
    /// the colony has not seen (D-150, D-426), worth its stone; or a room
    /// by the drafting table.
    fn stone(&self, _: Spot) -> Vec<Offer> {
        if self.to_dig != 0 {
            return Vec::new();
        }
        // A corridor into rock it has not seen, its stone and what lies
        // there both (D-426): a room dug round the stair's foot opened
        // the ground about every stair, which was never asked for.
        self.prospect()
            .or_else(|| self.room(self.table))
            .map(|room| {
                let worth = u64::try_from(room.len())
                    .unwrap_or(u64::MAX)
                    .saturating_mul(u64::from(self.economy.stone));
                Self::offer(room, worth, false)
            })
            .into_iter()
            .collect()
    }

    /// The blocks taking apart what `marks` mark gives back (D-335).
    fn given_back(&self, marks: &[(u32, u32, Spot)]) -> u32 {
        marks
            .iter()
            .filter(|&&(kind, _, _)| kind == RAZE_MARK)
            .map(|&(_, what, _)| self.blocks_of(what, 0))
            .fold(0, u32::saturating_add)
    }

    /// The blocks `step` at `price` brings the colony, for what lacks
    /// only blocks to be worth it by: those taking its marks apart gives
    /// back (D-335), and the stones the rock it digs leaves, each a block
    /// once dressed (D-464). So that while a room waits for blocks, rock
    /// is marked for the miners who stand idle, and its stone builds the
    /// room: before, a tile of rock was worth its stone at what a block
    /// takes to make, a third over the digging, and with forty dwarves
    /// nine tiles were marked, twenty-five of them stood where the last
    /// rock had been, and the rooms waited for blocks.
    fn blocks_back(&self, step: &Step, price: Price) -> u32 {
        // No more stones than the mason's store has room for the blocks
        // of: with it full, more rock dug brings the room that waits for
        // blocks no nearer, and took the work its walls were to be built
        // with.
        let room = self.economy.store.saturating_sub(self.blocks);
        match step {
            Step::Marks(marks) => self
                .given_back(marks)
                .saturating_add(price.stones.min(room)),
            Step::Open(_) => 0,
        }
    }

    /// A room nobody owns, rents or walks in taken apart (D-335): its
    /// door, walls, beds and floors, worth the blocks they give back, each
    /// the work of making one, or more while the colony is short of them
    /// (see [`Survey::weighed`]).
    fn razed(&self, _: Spot) -> Vec<Offer> {
        self.idle_rooms
            .iter()
            .map(|marks| {
                let worth =
                    u64::from(self.given_back(marks)).saturating_mul(u64::from(self.economy.block));
                Self::offer(marks.clone(), worth, false)
            })
            .collect()
    }

    /// Each kind of option the architect has (D-332), in the order it
    /// looks whether it has one.
    const KINDS: [fn(&Self, Spot) -> Vec<Offer>; 24] = [
        Self::bed,
        Self::pile,
        Self::well,
        Self::supplied,
        Self::way_down,
        Self::stair,
        Self::moved,
        |plan, _| plan.workshops(),
        Self::bedrooms,
        Self::razed,
        // Rock dug after what may lack blocks, which its stones are worth
        // the more to (D-464).
        Self::ore_dug,
        Self::stone,
        Self::widened,
        Self::shortcut,
        Self::refloored,
        Self::paved_paths_and_torches,
        Self::coffer,
        Self::smoothed_walls,
        // Last, that those before keep their numbers (D-412).
        Self::dining,
        Self::cistern,
        Self::farm,
        Self::propped,
        Self::grave,
        Self::cleared,
    ];

    /// Where the plan is drawn from: the first bed on the drafting
    /// table's level, or the table (D-297).
    fn anchor(&self) -> Spot {
        self.beds
            .iter()
            .copied()
            .find(|&(_, _, z)| z == self.table.2)
            .unwrap_or(self.table)
    }

    /// Every option the architect has now (D-332).
    pub fn options(&self) -> Vec<Offer> {
        let anchor = self.anchor();
        Self::KINDS
            .iter()
            .flat_map(|kind| kind(self, anchor))
            .collect()
    }

    /// How many kinds of option the architect weighs (D-412).
    pub fn kinds() -> u32 {
        u32::try_from(Self::KINDS.len()).unwrap_or(u32::MAX)
    }

    /// How many pieces the architect's sweep weighs the options of the
    /// kind numbered `kind` in (D-412): a bedroom's, a piece for each of
    /// its patterns and each `ANCHORS_A_PIECE` places it is laid out
    /// from; every other kind's, one.
    pub fn parts(&self, kind: u32) -> u32 {
        let chunks = |anchors: usize| anchors.div_ceil(ANCHORS_A_PIECE).max(1);
        let parts = match kind {
            BEDROOMS_KIND if self.short_of_rooms => layout::BEDROOMS
                .len()
                .saturating_mul(chunks(self.bedroom_anchors(self.anchor()).len())),
            WORKSHOPS_KIND => self
                .workshop_anchors()
                .map_or(1, |(_, _, anchors)| chunks(anchors.len())),
            _ => 1,
        };
        u32::try_from(parts).unwrap_or(u32::MAX)
    }

    /// The options of the piece `part` of the kind numbered `kind`, each
    /// with its price, those the colony can afford (D-412); and the most
    /// a block is worth to one that lacks only blocks (D-335), at least
    /// `short`, each option worth what it gives back at that.
    pub fn piece(&self, kind: u32, part: u32, short: &mut u64) -> Vec<(Offer, Price)> {
        let anchor = self.anchor();
        let part_of = |anchors: &[Spot], part: usize| {
            let from = part.saturating_mul(ANCHORS_A_PIECE).min(anchors.len());
            let to = from.saturating_add(ANCHORS_A_PIECE).min(anchors.len());
            anchors[from..to].to_vec()
        };
        let offers = if kind == WORKSHOPS_KIND {
            self.workshop_anchors()
                .map_or_else(Vec::new, |(chosen, first, anchors)| {
                    let part = usize::try_from(part).unwrap_or(usize::MAX);
                    self.workshops_of(&chosen, first, &part_of(&anchors, part))
                })
        } else if kind == BEDROOMS_KIND {
            if self.short_of_rooms {
                let anchors = self.bedroom_anchors(anchor);
                let chunks = anchors.len().div_ceil(ANCHORS_A_PIECE).max(1);
                let part = usize::try_from(part).unwrap_or(usize::MAX);
                let (number, chunk) = (
                    part.checked_div(chunks).unwrap_or(0),
                    part.checked_rem(chunks).unwrap_or(0),
                );
                let from = chunk.saturating_mul(ANCHORS_A_PIECE).min(anchors.len());
                let to = from.saturating_add(ANCHORS_A_PIECE).min(anchors.len());
                layout::BEDROOMS
                    .get(number)
                    .map_or_else(Vec::new, |pattern| {
                        self.bedrooms_of(number, pattern, &anchors[from..to])
                    })
            } else {
                Vec::new()
            }
        } else {
            // One piece of each other kind, all of it.
            usize::try_from(kind)
                .ok()
                .and_then(|kind| Self::KINDS.get(kind))
                .map_or_else(Vec::new, |options| options(self, anchor))
        };
        let priced: Vec<(Offer, Price)> = offers
            .into_iter()
            .map(|offer| {
                let price = self.price_of(&offer.step);
                (offer, price)
            })
            .collect();
        for (offer, price) in &priced {
            *short = (*short).max(self.lacking(offer, *price));
        }
        priced
            .into_iter()
            .map(|(mut offer, price)| {
                let back = self.blocks_back(&offer.step, price);
                offer.worth = offer.worth.max(u64::from(back).saturating_mul(*short));
                (offer, price)
            })
            .filter(|(offer, price)| self.affords(*price, offer.must))
            .filter(|(offer, price)| !self.waits(offer, *price, *short))
            .collect()
    }

    /// What `offer` at `price` gains for each block it takes: what it is
    /// worth over its work, shared among them.
    fn each_block(offer: &Offer, price: Price) -> u64 {
        offer
            .worth
            .saturating_sub(price.work)
            .checked_div(u64::from(price.blocks))
            .unwrap_or(0)
    }

    /// What a block is worth to `offer` at `price` while it lacks only
    /// blocks (D-335), no more of them than the mason's store keeps
    /// (D-460): nothing, if it lacks none, or more than blocks.
    fn lacking(&self, offer: &Offer, price: Price) -> u64 {
        let enough = Price {
            blocks: price.blocks.min(self.spare),
            ..price
        };
        let lacks = price.blocks > self.spare
            && price.blocks <= self.economy.store
            && self.affords(enough, offer.must);
        if lacks {
            Self::each_block(offer, price)
        } else {
            0
        }
    }

    /// Whether `offer` at `price` waits for its blocks (D-460): no
    /// must-have, it takes blocks, each worth less to it than `short`, what
    /// a block is worth to an option that lacks only blocks. The blocks
    /// are saved up for that one. Before, a stretch of paving, four blocks,
    /// was laid whenever four were to spare, and a room that took eight
    /// never came to have them.
    fn waits(&self, offer: &Offer, price: Price, short: u64) -> bool {
        !offer.must && price.blocks > price.stones && Self::each_block(offer, price) < short
    }

    /// Of `offers`, those the colony can afford, each with its price.
    fn priced(&self, offers: Vec<Offer>) -> Vec<(Offer, Price)> {
        offers
            .into_iter()
            .map(|offer| {
                let price = self.price_of(&offer.step);
                (offer, price)
            })
            .filter(|(offer, price)| self.affords(*price, offer.must))
            .collect()
    }

    /// The architect's next step (D-332): of its options it can afford,
    /// a must-have first, the cheapest; else the one worth the most for
    /// its price, worth more than it costs; else none.
    /// Only looking whether it would draft one, the first it would mark
    /// will do, its kinds looked at in order.
    pub fn weighed(&self) -> Step {
        if !self.scoring {
            let anchor = self.anchor();
            return Self::KINDS
                .iter()
                .find_map(|kind| {
                    self.priced(kind(self, anchor))
                        .into_iter()
                        .find(|(offer, price)| offer.must || offer.worth > price.work)
                        .map(|(offer, _)| offer.step)
                })
                .unwrap_or(REST);
        }
        let options = self.options();
        // Each priced once (D-411): what an option is worth does not
        // change its price.
        let prices: Vec<Price> = options
            .iter()
            .map(|offer| self.price_of(&offer.step))
            .collect();
        // While an option worth its price lacks only blocks, a block is
        // worth to it what it would gain for each it takes: what taking
        // a room apart gives back is worth that much (D-335).
        let short: u64 = options
            .iter()
            .zip(&prices)
            .map(|(offer, &price)| self.lacking(offer, price))
            .max()
            .unwrap_or(0);
        let priced: Vec<(Offer, Price)> = options
            .into_iter()
            .zip(prices)
            .map(|(mut offer, price)| {
                let back = self.blocks_back(&offer.step, price);
                offer.worth = offer.worth.max(u64::from(back).saturating_mul(short));
                (offer, price)
            })
            .filter(|(offer, price)| self.affords(*price, offer.must))
            .filter(|(offer, price)| !self.waits(offer, *price, short))
            .collect();
        let must = priced
            .iter()
            .enumerate()
            .filter(|(_, (option, _))| option.must)
            .min_by_key(|&(order, (_, price))| (price.work, order));
        if let Some((_, (option, _))) = must {
            return option.step.clone();
        }
        priced
            .iter()
            .enumerate()
            .filter(|(_, (option, price))| option.worth > price.work)
            .max_by_key(|&(order, (option, price))| {
                let gain = option.worth.saturating_sub(price.work);
                (
                    gain.saturating_mul(1000)
                        .checked_div(price.work.max(1))
                        .unwrap_or(0),
                    std::cmp::Reverse(order),
                )
            })
            .map_or(REST, |(_, (option, _))| option.step.clone())
    }
}

#[cfg(test)]
mod tests {
    /// The plan's setting `key`, as the composition gives it (D-390).
    fn plan_tuned(key: &str) -> u32 {
        colony_core::tuning::given::setting("plan", key)
            .and_then(|value| u32::try_from(value).ok())
            .unwrap()
    }

    use super::super::tests::{passage_below, survey, thirst};
    use super::*;

    /// A cave 15 by 15, rock but for a hall three rows high along its
    /// middle, the drafting table at its west end; priced as the settings
    /// would, with work to spare.
    pub(super) fn hall() -> Survey {
        let open: Vec<(i32, i32)> = (4..=6)
            .flat_map(|y| (1..=13).map(move |x| (x, y)))
            .collect();
        let mut plan = survey(&open, &[]);
        plan.rock = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| !open.contains(&(x, y)))
            .collect();
        (plan.width, plan.height) = (15, 15);
        plan.table = (1, 5, 0);
        plan.solid.insert((1, 5, 0));
        plan.places.workshop = vec![(1, 5, 0)];
        plan.weigh = true;
        plan.blocks = 40;
        plan.spare = 40;
        plan.dwarves = 4;
        plan.economy = Economy {
            finish_mood: plan_tuned("finish_mood"),
            seen: plan_tuned("seen"),
            horizon: plan_tuned("horizon"),
            dig: plan_tuned("dig"),
            block: 60,
            coin: plan_tuned("coin"),
            home_mood: plan_tuned("home_mood"),
            clean_mood: plan_tuned("clean_mood"),
            ore: plan_tuned("ore"),
            stone: plan_tuned("stone"),
            anchors: plan_tuned("anchors"),
            seeds: plan_tuned("seeds"),
            stone_odds: plan_tuned("stone_odds"),
            floor: plan_tuned("floor"),
            ..Economy::given()
        };
        plan.to_dig = plan.economy.dig_low;
        plan
    }

    pub(super) fn marks(step: &Step) -> Vec<(u32, u32, Spot)> {
        match step {
            Step::Marks(marks) => marks.clone(),
            Step::Open(_) => Vec::new(),
        }
    }

    fn count(marks: &[(u32, u32, Spot)], kind: u32) -> usize {
        marks.iter().filter(|&&(of, _, _)| of == kind).count()
    }

    /// [`hall`], with a stair down from (3, 5) to a level of rock below.
    fn hall_with_stair() -> Survey {
        let mut plan = hall();
        plan.stairs.insert((3, 5, 0));
        plan.rock.extend(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 1)))
                .filter(|&(x, y, _)| (x, y) != (3, 5)),
        );
        plan
    }

    #[test]
    fn short_of_rooms_the_architect_lays_out_a_bedroom_with_one_door_and_a_bed() {
        let mut plan = hall();
        assert_eq!(plan.weighed(), REST, "nothing lacking, nothing marked");
        plan.short_of_rooms = true;
        let step = plan.weighed();
        let marks = marks(&step);
        assert_eq!(count(&marks, DOOR_MARK), 1, "{marks:?}");
        assert_eq!(count(&marks, BED_MARK), 1);
        // Dug into the rock beside the hall, cheaper than walling one on
        // its floor; floors of stone where their finer look is worth the
        // blocks, worth as many as a dwarf takes in (D-333); its walls the
        // rock (D-367).
        assert_eq!(count(&marks, WALL_MARK), 0, "{marks:?}");
        let finish = count(&marks, FLOOR_MARK);
        let seen = u32::try_from(finish.min(3)).unwrap();
        assert_eq!(
            plan.finish_worth(&marks),
            plan.mood_worth(plan_tuned("finish_mood") * seen, 1)
        );
        // The smallest, two by two, nobody having the coins to pay for
        // more floor (D-347).
        assert!(count(&marks, DIG_MARK) >= 5, "four inside and its door");
        // Worth nothing to look at, none.
        let mut plain = hall();
        plain.short_of_rooms = true;
        plain.economy.finish_mood = 0;
        let bare = self::marks(&plain.weighed());
        assert_eq!(
            count(&bare, WALL_MARK) + count(&bare, FLOOR_MARK),
            0,
            "{bare:?}"
        );
        assert_eq!(count(&bare, DIG_MARK), 5);
        // The same survey, the same plan.
        assert_eq!(plan.weighed(), step);
        // Without the blocks for its door and bed, the stones its own
        // rock leaves will do; with no stone from the rock, none.
        plan.spare = 0;
        assert_ne!(plan.weighed(), REST);
        plan.economy.stone_odds = 1000;
        assert_eq!(plan.weighed(), REST);
    }

    #[test]
    fn a_bedroom_on_open_ground_is_walled_and_shuts_no_floor_away() {
        // All open, no rock to dig: walled round, eleven walls, the
        // smallest room's twelve less its door (D-347).
        let open: Vec<(i32, i32)> = (1..=13)
            .flat_map(|y| (1..=13).map(move |x| (x, y)))
            .collect();
        let mut plan = hall();
        plan.rock = TileSet::new();
        (plan.width, plan.height) = (15, 15);
        assert_eq!(open.len(), 169);
        plan.short_of_rooms = true;
        // A home worth little to the dwarves is not worth fifteen walls:
        // none.
        plan.economy.home_mood = 200;
        plan.economy.finish_mood = 0;
        assert_eq!(plan.weighed(), REST);
        // Worth what the settings say, it is walled.
        plan.economy.home_mood = plan_tuned("home_mood");
        plan.economy.finish_mood = plan_tuned("finish_mood");
        let marks = marks(&plan.weighed());
        assert_eq!(count(&marks, WALL_MARK), 11, "{marks:?}");
        assert_eq!(count(&marks, DIG_MARK), 0);
    }

    #[test]
    fn a_bedroom_beside_a_wall_shares_it() {
        // D-353: all open, as above, and a wall standing along x 7: the
        // room leans on it, its own wall there, and marks fewer walls than
        // the eleven of one standing alone.
        let mut plan = hall();
        plan.rock = TileSet::new();
        (plan.width, plan.height) = (15, 15);
        plan.short_of_rooms = true;
        plan.walls = (2..=12).map(|y| (7, y, 0)).collect();
        plan.solid.extend(plan.walls.iter().copied());
        let marks = marks(&plan.weighed());
        let walls = count(&marks, WALL_MARK);
        assert!((1..11).contains(&walls), "{marks:?}");
        assert!(
            marks
                .iter()
                .filter(|&&(kind, _, _)| kind == WALL_MARK)
                .all(|&(_, _, at)| !plan.walls.contains(&at)),
            "none on the wall there"
        );
    }

    #[test]
    fn a_rooms_edges_in_line_with_the_room_beside_it_are_counted() {
        // D-355: a room whose floor is x 3 to 4, y 1 to 2. A two by two
        // laid about (7, 2), its floor x 6 to 7, y 1 to 2: a wall from it,
        // both edges in line. About (7, 3), a row down: neither. About
        // (4, 5), below it, a wall between, in line. About (12, 12), far.
        let mut plan = hall();
        plan.economy.order = plan_tuned("order");
        plan.rooms = vec![(3, 1, 4, 2, 0)];
        let small = &layout::BEDROOM_SMALL;
        assert_eq!(small.inside_box(), Some((2, 2, 3, 3)));
        let edges = |at: (i32, i32)| plan.in_line(small, (at.0, at.1, 0));
        assert_eq!(edges((7, 2)), 2);
        assert_eq!(edges((7, 3)), 0);
        assert_eq!(edges((4, 5)), 2);
        assert_eq!(edges((12, 12)), 0);
        assert_eq!(plan.in_line(&layout::BAY, (7, 2, 0)), 0, "no room inside");
    }

    #[test]
    fn the_next_room_is_dug_in_line_with_the_room_beside_it() {
        // D-356: a room dug south of the hall, its floor x 3 to 4, y 8 to
        // 9, its door at (3, 7). The next is dug beside it, a column of
        // rock between, its floor the same two rows.
        let mut plan = hall();
        plan.economy.order = plan_tuned("order");
        plan.short_of_rooms = true;
        for at in [(3, 8, 0), (4, 8, 0), (3, 9, 0), (4, 9, 0), (3, 7, 0)] {
            plan.rock.remove(&at);
        }
        plan.rooms = vec![(3, 8, 4, 9, 0)];
        plan.doors = BTreeSet::from([(3, 7, 0)]);
        plan.beds = vec![(4, 8, 0)];
        let marks = marks(&plan.weighed());
        let door = marks
            .iter()
            .find(|&&(kind, _, _)| kind == DOOR_MARK)
            .map(|&(_, _, at)| at);
        // Its floor: the rock dug but where a door or a wall goes (D-367).
        let built: BTreeSet<Spot> = marks
            .iter()
            .filter(|&&(kind, _, _)| kind == WALL_MARK || kind == DOOR_MARK)
            .map(|&(_, _, at)| at)
            .collect();
        let inside: Vec<Spot> = marks
            .iter()
            .filter(|&&(kind, _, at)| kind == DIG_MARK && Some(at) != door && !built.contains(&at))
            .map(|&(_, _, at)| at)
            .collect();
        let rows: BTreeSet<i32> = inside.iter().map(|&(_, y, _)| y).collect();
        assert_eq!(rows, BTreeSet::from([8, 9]), "{marks:?}");
        assert!(inside.iter().all(|&(x, _, _)| x >= 6), "{marks:?}");
    }

    #[test]
    fn a_vein_is_dug_out_as_a_chamber_reached_by_a_straight_passage() {
        // D-363: ore at x 6 to 8, y 10 and 12, and (6, 11), four rows below
        // the hall: rock at (7, 11) and (8, 11) between, a notch and a
        // sliver, dug with it; a passage two wide straight down from the
        // hall's floor, not a tunnel one wide.
        let mut plan = hall();
        plan.ore = [
            (6, 10),
            (7, 10),
            (8, 10),
            (6, 11),
            (6, 12),
            (7, 12),
            (8, 12),
        ]
        .into_iter()
        .map(|(x, y)| (x, y, 0))
        .collect();
        let dug: BTreeSet<Spot> = plan
            .chamber()
            .unwrap()
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        for at in [(7, 11, 0), (8, 11, 0)] {
            assert!(dug.contains(&at), "the outline evened: {at:?} in {dug:?}");
        }
        // The passage from the hall's last row, 6, to the chamber's first,
        // 10: rows 7 to 9, two wide.
        let passage: Vec<Spot> = dug
            .iter()
            .copied()
            .filter(|&(_, y, _)| (7..=9).contains(&y))
            .collect();
        assert_eq!(passage.len(), 6, "{passage:?}");
        let columns: BTreeSet<i32> = passage.iter().map(|&(x, _, _)| x).collect();
        assert_eq!(columns.len(), 2, "straight: {passage:?}");
        // None marked twice, and nothing else.
        assert_eq!(dug.len(), 9 + 6);
    }

    #[test]
    fn a_vein_a_sliver_from_the_floor_opens_onto_it() {
        // D-364: ore along row 8, x 4 to 8, one row of rock, 7, below the
        // hall's last row, 6: the row between dug too, one open hall, not
        // a stripe of rock between.
        let mut plan = hall();
        plan.ore = (4..=8).map(|x| (x, 8, 0)).collect();
        let dug: BTreeSet<Spot> = plan
            .chamber()
            .unwrap()
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        for x in 4..=8 {
            assert!(dug.contains(&(x, 7, 0)), "({x}, 7) in {dug:?}");
        }
    }

    #[test]
    fn rock_not_seen_is_reached_by_a_main_hall_three_wide() {
        // D-365: the hall's cave, all seen to row 8, nothing below: a main
        // hall from the hall's floor, straight down, three wide, till its
        // middle row comes to row 9, unseen. A floor two columns from where
        // a hall would run keeps it off that way.
        let mut plan = hall();
        plan.known = Some(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
                .filter(|&(_, y, _)| y <= 8)
                .collect(),
        );
        let dug: Vec<Spot> = plan
            .hall()
            .unwrap()
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        assert_eq!(dug.len(), 9, "{dug:?}");
        let columns: BTreeSet<i32> = dug.iter().map(|&(x, _, _)| x).collect();
        let rows: BTreeSet<i32> = dug.iter().map(|&(_, y, _)| y).collect();
        assert_eq!(columns.len(), 3);
        assert_eq!(rows, BTreeSet::from([7, 8, 9]));
        // Floor dug alongside every way down, two columns off: the halls
        // that would pass it end before they see anything new.
        let mut beside = hall();
        beside.known = plan.known.clone();
        beside
            .rock
            .retain(|&(x, y, _)| !((y == 8 || y == 9) && x % 2 == 1));
        assert!(beside.hall().is_none_or(|marks| marks.len() < 9));
    }

    #[test]
    fn a_hall_into_rock_not_seen_is_worth_the_ore_it_would_likely_find() {
        // D-368: the hall's cave seen to row 8; no ore in the rock seen:
        // worth nothing; short of rooms, its stone. Ore in some of it:
        // the tiles not seen beside the hall, as many in a hundred as ore
        // in the rock seen.
        let mut plan = hall();
        plan.known = Some(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
                .filter(|&(_, y, _)| y <= 8)
                .collect(),
        );
        let dug = plan.hall().unwrap();
        assert_eq!(plan.explore_worth(&dug), 0);
        assert_eq!(plan.explore_worth(&[]), 0);
        plan.short_of_rooms = true;
        assert_eq!(
            plan.explore_worth(&dug),
            u64::try_from(dug.len()).unwrap() * u64::from(plan.economy.stone)
        );
        plan.short_of_rooms = false;
        plan.ore = (1..=13).map(|x| (x, 2, 0)).collect();
        let unseen: BTreeSet<Spot> = dug
            .iter()
            .flat_map(|&(_, _, at)| around(at))
            .filter(|&at| plan.inner(at) && !plan.knows(at))
            .collect();
        let rock = plan.rock.iter().filter(|&(_, y, _)| y <= 8).count();
        let expected = u64::try_from(unseen.len() * 13).unwrap() * u64::from(plan_tuned("ore"))
            / u64::try_from(rock).unwrap();
        assert!(expected > 0);
        assert_eq!(plan.explore_worth(&dug), expected);
    }

    #[test]
    fn a_dwarf_shut_in_from_water_has_its_way_out_marked() {
        // D-385: the hall, water at its east end. A dwarf in a pocket two
        // tiles of rock below it has the rock between marked to dig; one
        // in the hall, cut off by a wall built across it, the wall marked
        // to take apart; one that can walk to the water, nothing.
        let mut plan = hall();
        plan.places.water = vec![(12, 5, 0)];
        assert_eq!(plan.way_out((3, 5, 0)), None, "it walks to the water");
        for at in [(3, 9, 0), (4, 9, 0)] {
            plan.rock.remove(&at);
        }
        let dug = plan.way_out((3, 9, 0)).expect("a way out");
        assert!(dug.iter().all(|&(kind, ..)| kind == DIG_MARK), "{dug:?}");
        assert_eq!(dug.len(), 2, "{dug:?}");
        // Its next step, whatever else, the ladder's or the weighing
        // architect's.
        plan.stood = vec![(3, 9, 0)];
        assert_eq!(plan.next(), Step::Marks(dug.clone()));
        plan.stood.clear();
        for y in 4..=6 {
            plan.walls.insert((8, y, 0));
            plan.solid.insert((8, y, 0));
        }
        // Round it through the rock, three tiles, is cheaper than the
        // wall's taking apart; with that cheaper, the wall.
        let round = plan.way_out((3, 5, 0)).expect("a way out");
        assert!(
            round.iter().all(|&(kind, ..)| kind == DIG_MARK),
            "{round:?}"
        );
        plan.economy.build = 1;
        let razed = plan.way_out((3, 5, 0)).expect("a way out");
        assert_eq!(razed.len(), 1, "{razed:?}");
        assert_eq!((razed[0].0, razed[0].1), (RAZE_MARK, WALL_MARK));
        // Marked, it is not marked again; with no water, nothing either.
        plan.marked.insert(razed[0].2);
        assert_eq!(plan.way_out((3, 5, 0)), None);
        plan.places.water.clear();
        assert_eq!(plan.way_out((3, 9, 0)), None);
    }

    #[test]
    fn where_a_stair_comes_up_or_down_no_layout_builds() {
        // D-384: the hall's floor at (5, 5) is a layout's to build on; with
        // a stair below it, or above, it is kept open, walked, no layout's.
        let mut plan = hall();
        assert_eq!(plan.ground((5, 5, 0)), (FLOOR, true));
        plan.stairs.insert((5, 5, 1));
        assert_eq!(plan.ground((5, 5, 0)), (FLOOR, false));
        // And with one above it.
        plan.stairs = BTreeSet::from([(5, 5, -1)]);
        assert_eq!(plan.ground((5, 5, 0)), (FLOOR, false));
    }

    #[test]
    fn of_two_passages_the_one_walked_more_is_widened() {
        // D-370: passages one wide along rows 8 and 12, x 3 to 9, rock
        // either side, the first walked 50 steps a tile and the second 20:
        // the first is widened, though both could be.
        let mut plan = hall();
        plan.economy.widen = plan_tuned("widen");
        let mut footfall = Vec::new();
        for (y, steps) in [(12, 20), (8, 50)] {
            for x in 3..=9 {
                plan.rock.remove(&(x, y, 0));
                footfall.push((
                    (x, y, 0),
                    Footfall {
                        x,
                        y,
                        steps,
                        ..Footfall::default()
                    },
                ));
            }
        }
        plan.footfall = footfall.into_iter().collect();
        let offers = plan.widened(plan.table);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].worth, 7 * 50 * u64::from(plan_tuned("widen")));
    }

    #[test]
    fn a_passage_walked_most_is_widened_by_a_row_of_rock() {
        // D-370: a passage one wide along row 10, x 3 to 9, rock either
        // side, walked 50 steps a tile: widened by the row south of it, as
        // rock lies beyond; worth its steps at `widen`. Not walked: none.
        let mut plan = hall();
        plan.economy.widen = plan_tuned("widen");
        for x in 3..=9 {
            plan.rock.remove(&(x, 10, 0));
        }
        assert!(plan.widened(plan.table).is_empty(), "nobody walks it");
        plan.footfall = (3..=9)
            .map(|x| {
                (
                    (x, 10, 0),
                    Footfall {
                        x,
                        y: 10,
                        steps: 50,
                        ..Footfall::default()
                    },
                )
            })
            .collect();
        let offers = plan.widened(plan.table);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].worth, 7 * 50 * u64::from(plan_tuned("widen")));
        let dug: BTreeSet<Spot> = marks(&offers[0].step)
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        assert_eq!(dug, (3..=9).map(|x| (x, 11, 0)).collect());
        // With floor two rows south, a sliver would be left: the north row.
        for x in 3..=9 {
            plan.rock.remove(&(x, 12, 0));
        }
        let dug: BTreeSet<Spot> = marks(&plan.widened(plan.table)[0].step)
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        assert_eq!(dug, (3..=9).map(|x| (x, 9, 0)).collect());
        // Floor two rows north too: a sliver either side, so neither.
        for x in 3..=9 {
            plan.rock.remove(&(x, 8, 0));
        }
        assert!(plan.widened(plan.table).is_empty(), "slivers both sides");
        // Not at all, as the settings may say.
        plan.economy.widen = 0;
        assert!(plan.widened(plan.table).is_empty());
    }

    #[test]
    fn with_no_straight_way_a_vein_is_reached_the_shortest_way() {
        // As above, a single ore at (6, 10), but (6, 8) and the rock beside
        // it marked already: no straight way runs through rock alone; the
        // shortest way round, one wide.
        let mut plan = hall();
        plan.ore = BTreeSet::from([(6, 10, 0)]);
        plan.marked.extend([(5, 8, 0), (6, 8, 0), (7, 8, 0)]);
        let dug: BTreeSet<Spot> = plan
            .chamber()
            .unwrap()
            .into_iter()
            .map(|(_, _, at)| at)
            .collect();
        assert!(dug.contains(&(6, 10, 0)));
        assert!(!dug.contains(&(6, 8, 0)));
        assert!(dug.len() > 4, "round the marks: {dug:?}");
    }

    #[test]
    fn a_wall_laid_on_rock_is_the_rock_left_standing() {
        // D-367: a wall of stone on rock, rock kept, and a wall on floor:
        // the wall on rock is the rock, unmarked; the one on floor marked.
        let cells = [
            ((1, 1, 0), 0, ROCK, true),
            ((2, 1, 0), 0, ROCK, true),
            ((3, 1, 0), 0, FLOOR, true),
        ];
        let marks = Survey::marks_of(&cells, &[tiles::WALL, tiles::ROCK, tiles::WALL]);
        assert_eq!(marks, vec![(WALL_MARK, 0, (3, 1, 0))]);
    }

    #[test]
    fn a_richer_colony_draws_finer_rooms() {
        // Nobody with coins: the smallest room, four tiles inside. The
        // richest able to pay for twelve tiles of floor: a larger one, its
        // floor worth what it would pay (D-347).
        let inside = |plan: &Survey| {
            let marks = marks(&plan.weighed());
            let door = marks
                .iter()
                .find(|&&(kind, _, _)| kind == DOOR_MARK)
                .map(|&(_, _, at)| at);
            let walls: BTreeSet<Spot> = marks
                .iter()
                .filter(|&&(kind, _, _)| kind == WALL_MARK || kind == DIG_MARK)
                .map(|&(_, _, at)| at)
                .collect();
            (door, walls.len())
        };
        let mut plan = hall();
        plan.short_of_rooms = true;
        let (door, poor) = inside(&plan);
        assert!(door.is_some());
        plan.economy.means = 12;
        let (door, rich) = inside(&plan);
        assert!(door.is_some());
        assert!(rich > poor, "{rich} > {poor}");
        assert_eq!(
            plan.floor_worth(&layout::BEDROOM_LARGE),
            12 * u64::from(plan.economy.coin)
        );
        plan.economy.means = 9;
        assert_eq!(
            plan.floor_worth(&layout::BEDROOM_LARGE),
            9 * u64::from(plan.economy.coin)
        );
    }

    #[test]
    fn a_layout_that_opens_onto_floor_the_colony_does_not_reach_is_let_go() {
        // The cave four rows deeper, all rock below the hall: a bedroom
        // in it, its door opening up onto rock dug next to the hall, fits;
        // one opening down onto rock dug that joins nothing, not.
        let plan = hall();
        let level = plan.level(0);
        let cells = plan
            .cells(&layout::BEDROOM, (7, 10, 0), &level)
            .expect("rock there");
        let tiles: Vec<u32> = layout::BEDROOM
            .rows
            .iter()
            .flat_map(|row| row.bytes())
            .map(|letter| match letter {
                b'r' => tiles::ROOM,
                b'B' => tiles::BED,
                _ => tiles::ROCK,
            })
            .collect();
        let (mut up, mut down) = (tiles.clone(), tiles.clone());
        (up[10], up[3]) = (tiles::DOOR_DOWN, tiles::DUG);
        (down[38], down[45]) = (tiles::DOOR_UP, tiles::DUG);
        assert!(plan.fits(&cells, &up, &level));
        assert!(!plan.fits(&cells, &down, &level));
        // A tile no rule names is let be.
        up[0] = 99;
        assert!(plan.fits(&cells, &up, &level));
        assert_eq!(
            Survey::marks_of(&cells, &up).len(),
            9 + 2 + 2,
            "nine dug, the door and its step, the door and its bed"
        );
        // A cell on a thing built may not be a room's own.
        let mut plan = plan;
        plan.beds.push((4, 5, 0));
        assert!(
            plan.cells(&layout::BEDROOM, (4, 3, 0), &plan.level(0))
                .is_none()
        );
        // Out of the cave, none either.
        assert!(
            plan.cells(&layout::BEDROOM, (0, 0, 0), &plan.level(0))
                .is_none()
        );
    }

    #[test]
    fn a_workshop_wanted_goes_in_a_bay_and_the_mint_first_while_broke() {
        let mut plan = hall();
        plan.wanted = vec![(3, 2, 3), (4, 5, 3)];
        plan.site_blocks = BTreeMap::from([(3, 3), (4, 3), (MINT, 4)]);
        let marks = marks(&plan.weighed());
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert_eq!(marks[0].0, SITE_MARK);
        assert_eq!(marks[0].1, 4, "the work wanted most");
        // Broke, the mint, whatever is wanted.
        plan.mint = Some(MINT);
        let marks = self::marks(&plan.weighed());
        assert_eq!(marks[0].1, MINT);
        // Wanted, but no blocks to spare: none.
        plan.mint = None;
        plan.spare = 2;
        assert_eq!(plan.weighed(), REST);
        // The colony living below, laid out from its drafting table there
        // (D-426).
        plan.table = (3, 5, 1);
        let (_, anchor, _) = plan.workshop_anchors().unwrap();
        assert_eq!(anchor, (3, 5, 1));
    }

    #[test]
    fn a_workshop_goes_beside_its_zone_away_from_others_and_loud_ones_from_beds() {
        // D-352, D-421: a hearth (3, of food) built in the hall, its bay x 4
        // to 6; another wanted. Of its zone, the still (4), its bay beside
        // it; of another, the forge (0, of fire), farther than its zone
        // keeps.
        let site = |number: u32, beds: Vec<Spot>| {
            let mut plan = hall();
            plan.economy.kin = plan_tuned("kin_bay");
            plan.economy.crowd = plan_tuned("crowd_bay");
            plan.economy.zone_apart = plan_tuned("zone_apart");
            plan.economy.zone = plan_tuned("zone_bay");
            plan.economy.loud_apart = plan_tuned("loud_apart");
            plan.economy.loud = plan_tuned("loud_bed");
            plan.shops = vec![(3, (5, 5, 0))];
            plan.solid.insert((5, 5, 0));
            plan.beds = beds;
            plan.wanted = vec![(number, 5, 3)];
            plan.site_blocks = BTreeMap::from([(number, 3)]);
            let marks = marks(&plan.weighed());
            let (_, what, at) = marks[0];
            assert_eq!(what, number, "{marks:?}");
            (plan.neighbours(at, number), at.0.abs_diff(5), at)
        };
        let (worth, apart, _) = site(4, Vec::new());
        assert_eq!(worth, i64::from(plan_tuned("kin_bay")));
        assert!(apart <= 4, "beside: {apart}");
        let (worth, apart, _) = site(0, Vec::new());
        assert_eq!(worth, 0);
        assert!(apart > 3, "apart: {apart}");
        // A bed near where it would go: the loud forge keeps from it too,
        // or pays for it.
        let (_, _, alone) = site(0, Vec::new());
        let bed = (alone.0, alone.1.saturating_add(1), 0);
        let mut plan = hall();
        plan.economy.loud_apart = plan_tuned("loud_apart");
        plan.economy.loud = plan_tuned("loud_bed");
        plan.beds = vec![bed];
        assert_eq!(
            plan.neighbours(alone, 0),
            -i64::from(plan_tuned("loud_bed")),
            "a bed near a loud one"
        );
        // A quiet one, the hearth, minds no bed.
        assert_eq!(plan.neighbours(alone, 3), 0);
    }

    #[test]
    fn a_room_with_a_bare_floor_is_offered_a_floor_of_stone() {
        // D-421: a room built in the hall, x 3 to 4, y 3 to 4: its free
        // tiles marked for slabs, worth what they lift the dwarves who see
        // them; paved, none.
        let mut plan = hall();
        plan.economy.finish_mood = plan_tuned("finish_mood");
        plan.economy.seen = plan_tuned("seen");
        plan.rooms = vec![(3, 3, 4, 4, 0)];
        let offers = plan.refloored((0, 0, 0));
        assert_eq!(offers.len(), 1);
        let marks = &marks(&offers[0].step);
        // Each of its tiles that is free floor.
        let free = (3..=4)
            .flat_map(|y| (3..=4).map(move |x| (x, y, 0)))
            .filter(|&at| plan.free(at))
            .count();
        assert!(free > 0);
        assert_eq!(count(marks, FLOOR_MARK), free, "{marks:?}");
        assert_eq!(offers[0].worth, plan.finish_worth(marks));
        plan.paved = (3..=4)
            .flat_map(|y| (3..=4).map(move |x| (x, y, 0)))
            .collect();
        assert!(plan.refloored((0, 0, 0)).is_empty());
        // Worth nothing to look at, no floor.
        plan.paved.clear();
        plan.economy.finish_mood = 0;
        assert!(plan.refloored((0, 0, 0)).is_empty());
    }

    #[test]
    fn the_rock_round_a_room_is_offered_to_a_mason_to_smooth() {
        // D-465: a room dug north of the hall, its floor x 5 to 6, y 1 to
        // 2, its door at (5, 3): the rock round it, fifteen tiles of the
        // sixteen but for its doorway, marked to smooth, worth the finer
        // look, for a mason's work on each and no block.
        let mut plan = hall();
        plan.economy.finish_mood = plan_tuned("finish_mood");
        plan.economy.seen = plan_tuned("seen");
        for at in [(5, 1, 0), (6, 1, 0), (5, 2, 0), (6, 2, 0), (5, 3, 0)] {
            plan.rock.remove(&at);
        }
        plan.rooms = vec![(5, 1, 6, 2, 0)];
        plan.doors = BTreeSet::from([(5, 3, 0)]);
        let offers = plan.smoothed_walls((0, 0, 0));
        assert_eq!(offers.len(), 1);
        let rough = marks(&offers[0].step);
        assert_eq!(count(&rough, SMOOTH_MARK), 11, "{rough:?}");
        assert!(rough.iter().all(|&(_, _, at)| plan.rock.contains(&at)));
        assert_eq!(offers[0].worth, plan.finish_worth(&rough));
        let price = plan.price(&rough);
        let work = u64::from(plan.economy.build) * 11;
        assert_eq!((price.work, price.blocks), (work, 0));
        // Some smoothed and some marked, the rest; all, none.
        plan.smoothed = rough.iter().take(4).map(|&(_, _, at)| at).collect();
        plan.marked = rough.iter().skip(4).take(4).map(|&(_, _, at)| at).collect();
        let left = marks(&plan.smoothed_walls((0, 0, 0))[0].step);
        assert_eq!(count(&left, SMOOTH_MARK), 3);
        plan.smoothed = rough.iter().map(|&(_, _, at)| at).collect();
        assert!(plan.smoothed_walls((0, 0, 0)).is_empty());
        // Drawn in with another step (D-485): a room's a step, of two the
        // one walked in more; not on a tile the step marks itself.
        plan.smoothed.clear();
        plan.marked.clear();
        let other = (3, 3, 4, 4, 0);
        plan.rooms.push(other);
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![((5, 1, 0), tread(9)), ((3, 3, 0), tread(4))];
        assert_eq!(plan.walls_with(&[]), rough);
        let taken = [(DIG_MARK, 0, rough[0].2)];
        assert_eq!(plan.walls_with(&taken), rough[1..]);
        plan.footfall[1].1.steps = 40;
        assert_ne!(plan.walls_with(&[]), rough, "the other room's");
        // Worth nothing to look at, none.
        plan.economy.finish_mood = 0;
        assert!(plan.smoothed_walls((0, 0, 0)).is_empty());
        assert!(plan.walls_with(&[]).is_empty());
    }

    #[test]
    fn the_floor_walked_on_most_is_offered_a_path_of_stone() {
        // D-426: of three tiles walked on, the two walked on more than the
        // floor is on the whole are paved; paved, none; worth nothing to
        // look at, none.
        let mut plan = hall();
        plan.economy.finish_mood = plan_tuned("finish_mood");
        plan.economy.seen = plan_tuned("seen");
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![
            ((6, 5, 0), tread(100)),
            ((7, 5, 0), tread(90)),
            ((8, 5, 0), tread(1)),
        ];
        let offers = plan.paved_paths((0, 0, 0));
        assert_eq!(offers.len(), 1);
        let marks = &marks(&offers[0].step);
        assert_eq!(
            marks,
            &vec![(FLOOR_MARK, 0, (6, 5, 0)), (FLOOR_MARK, 0, (7, 5, 0))]
        );
        assert_eq!(offers[0].worth, plan.finish_worth(marks));
        plan.paved = BTreeSet::from([(6, 5, 0), (7, 5, 0)]);
        assert!(plan.paved_paths((0, 0, 0)).is_empty());
        plan.paved.clear();
        plan.economy.finish_mood = 0;
        assert!(plan.paved_paths((0, 0, 0)).is_empty());
    }

    #[test]
    fn with_most_workshops_below_its_stockpiles_a_stockpile_goes_down_to_them() {
        // D-421: a stockpile on the first level, and two workshops on the
        // level below to one on the first.
        let mut plan = hall();
        plan.pile_levels = BTreeSet::from([0]);
        plan.economy.climb = plan_tuned("climb");
        plan.weights.trips = 3;
        plan.shops = vec![(3, (5, 5, 0)), (0, (5, 5, 1)), (12, (9, 5, 1))];
        let offer = plan.pile_below().expect("a stockpile below");
        let marks = marks(&offer.step);
        assert!(!marks.is_empty());
        assert!(
            marks
                .iter()
                .all(|&(kind, _, at)| kind == PILE_MARK && at.2 == 1),
            "{marks:?}"
        );
        assert_eq!(offer.worth, u64::from(plan_tuned("climb")) * 3);
        // With one down there already, or most workshops up here, none.
        plan.pile_levels = BTreeSet::from([0, 1]);
        assert!(plan.pile_below().is_none());
        plan.pile_levels = BTreeSet::from([0]);
        plan.shops = vec![(3, (5, 5, 0)), (4, (9, 5, 0)), (0, (5, 5, 1))];
        assert!(plan.pile_below().is_none());
        // With none at all, the first goes by the drafting table instead.
        plan.pile_levels = BTreeSet::new();
        assert!(plan.pile_below().is_none());
    }

    #[test]
    fn a_bay_with_rock_in_it_is_dug_first_while_little_is_marked() {
        // A hall one row high: every bay has rock in it.
        let mut plan = hall();
        plan.rock
            .extend((1..=13).flat_map(|x| [(x, 4, 0), (x, 6, 0)]));
        plan.wanted = vec![(3, 2, 3)];
        plan.site_blocks = BTreeMap::from([(3, 3)]);
        assert_eq!(plan.weighed(), REST, "much marked already");
        plan.to_dig = 0;
        let marks = marks(&plan.weighed());
        assert!(
            !marks.is_empty() && marks.iter().all(|&(kind, _, _)| kind == DIG_MARK),
            "{marks:?}"
        );
    }

    #[test]
    fn a_must_have_comes_first_and_the_cheapest_of_them() {
        let mut plan = hall();
        plan.short_of_beds = true;
        plan.piled = false;
        waterworks::tests::dry(&mut plan, (12, 5, 0));
        // A bed's place, two blocks, against a stockpile, none: the
        // stockpile.
        let first = marks(&plan.weighed());
        assert!(
            first.iter().all(|&(kind, _, _)| kind == PILE_MARK),
            "{first:?}"
        );
        plan.piled = true;
        let bed = marks(&plan.weighed());
        assert_eq!(bed.first().map(|&(kind, _, _)| kind), Some(BED_MARK));
        // With the blocks promised, a must-have still takes those there are.
        plan.spare = 0;
        assert_eq!(marks(&plan.weighed()).first().map(|m| m.0), Some(BED_MARK));
        // Nothing to spare at all: the well is worth more than it costs,
        // but no blocks.
        plan.short_of_beds = false;
        plan.blocks = 0;
        assert_eq!(plan.weighed(), REST);
        plan.blocks = 40;
        plan.spare = 40;
        assert!(
            marks(&plan.weighed())
                .iter()
                .any(|mark| mark.0 == WELL_MARK)
        );
    }

    #[test]
    fn work_beyond_what_the_budget_allows_waits() {
        let mut plan = hall();
        waterworks::tests::dry(&mut plan, (12, 5, 0));
        // Another, for one is there and fed: the first it must have (D-503).
        plan.wells = vec![(13, 4, 0)];
        plan.water.low = false;
        plan.water.pipes = BTreeSet::from([(13, 5, 0)]);
        plan.water.valves = BTreeSet::from([(13, 5, 0)]);
        plan.economy.allowance = Some(100);
        assert_eq!(plan.weighed(), REST, "a well's work is more");
        plan.economy.allowance = Some(100_000);
        plan.economy.committed = 99_999;
        assert_eq!(plan.weighed(), REST, "the marks already take it");
        plan.economy.committed = 0;
        assert_ne!(plan.weighed(), REST);
    }

    #[test]
    fn ore_rock_for_its_stone_and_ways_down_are_priced_options_too() {
        // Ore at the end of a short corridor from the hall.
        let mut plan = hall();
        plan.ore.insert((7, 2, 0));
        plan.to_dig = 0;
        let options = plan.options();
        let corridor = options
            .iter()
            .find(|option| {
                marks(&option.step)
                    .iter()
                    .any(|&(_, _, at)| at == (7, 2, 0))
            })
            .expect("a corridor to the ore");
        assert_eq!(corridor.worth, u64::from(plan_tuned("ore")));
        // With nothing marked, rock for its stone.
        assert!(options.iter().any(|option| option.worth > 0
            && marks(&option.step).len() > 3
            && marks(&option.step).iter().all(|m| m.0 == DIG_MARK)));
        // Ore on a level not reached: a way down, priced as a stair.
        plan.rock
            .extend((0..11).flat_map(|y| (0..15).map(move |x| (x, y, 1))));
        plan.ore.insert((3, 3, 1));
        let down = plan
            .options()
            .into_iter()
            .find(|option| option.step == Step::Open(1))
            .expect("a way down");
        assert_eq!(down.worth, u64::from(plan_tuned("ore")));
        assert_eq!(
            plan.price_of(&Step::Open(1)),
            Price {
                work: u64::from(plan.economy.stair_blocks * 60 + plan.economy.stair_work),
                blocks: plan.economy.stair_blocks,
                stones: 0,
            }
        );
        assert_eq!(
            plan.price_of(&Step::Open(-1)).blocks,
            plan.economy.stair_blocks * 2
        );
    }

    #[test]
    fn a_layout_is_priced_by_its_digging_its_blocks_and_their_fetch() {
        let mut plan = hall();
        let marks = [
            (DIG_MARK, 0, (5, 3, 0)),
            (WALL_MARK, 0, (5, 5, 0)),
            (APART_MARK, 3, (8, 5, 0)),
            (SUPPLY_MARK, 0, (9, 5, 0)),
        ];
        // Dig 30, a wall's block 60 and its building 200, taking apart 200.
        // The rock dug leaves a stone.
        assert_eq!(
            plan.price(&marks),
            Price {
                work: 490,
                blocks: 1,
                stones: 1
            }
        );
        // The bench four tiles off: the block's fetch too, by the fields
        // worked out anew.
        plan.mason = Some((1, 4, 0));
        plan.fields = std::cell::OnceCell::new();
        assert_eq!(plan.price(&marks).work, 495);
        assert_eq!(plan.blocks_of(SITE_MARK, 9), 0);
        assert_eq!(plan.blocks_of(STAIR_MARK, 0), plan.economy.stair_blocks);
        assert_eq!(plan.blocks_of(WELL_MARK, 0), plan.well_blocks);
        // A home's mood to one dwarf over the horizon: 1000 × 18000 / 2000.
        assert_eq!(plan.mood_worth(plan_tuned("home_mood"), 1), 9000);
    }

    #[test]
    fn a_supply_another_stair_and_workshops_moved_are_options_too() {
        let mut plan = hall();
        // A workshop of a number twice, one unused: taken apart.
        plan.shops = vec![(3, (4, 5, 0)), (3, (10, 5, 0))];
        plan.footfall = vec![(
            (4, 5, 0),
            Footfall {
                steps: 9,
                ..Footfall::default()
            },
        )];
        plan.site_blocks = BTreeMap::from([(3, 3)]);
        let options = plan.options();
        assert!(
            options
                .iter()
                .any(
                    |option| marks(&option.step).first().map(|m| m.0) == Some(APART_MARK)
                        && option.worth == 180
                )
        );
    }

    #[test]
    fn an_idle_room_is_taken_apart_while_blocks_are_short_for_something_worth_more() {
        let mut plan = hall();
        // A room nobody uses: a door, two walls and a bed, six blocks.
        let room = vec![
            (RAZE_MARK, DOOR_MARK, (5, 3, 0)),
            (RAZE_MARK, WALL_MARK, (4, 3, 0)),
            (RAZE_MARK, WALL_MARK, (6, 3, 0)),
            (RAZE_MARK, BED_MARK, (5, 2, 0)),
        ];
        plan.idle_rooms = vec![room.clone()];
        assert_eq!(plan.given_back(&room), 6);
        // Blocks back, at a block's work, are not worth the work of
        // taking four things apart.
        assert_eq!(plan.weighed(), REST);
        // A workshop much wanted, its three blocks lacking: the room's are
        // worth what the workshop would gain for each.
        plan.spare = 0;
        plan.wanted = vec![(3, 9, 3)];
        plan.site_blocks = BTreeMap::from([(3, 3)]);
        assert_eq!(plan.weighed(), Step::Marks(room.clone()));
        assert_eq!(
            plan.price(&room),
            Price {
                work: 800,
                blocks: 0,
                stones: 0
            }
        );
        // Only looking whether it would draft, it would not for the room
        // alone.
        plan.scoring = false;
        plan.wanted.clear();
        assert_eq!(plan.weighed(), REST);
    }

    #[test]
    fn blocks_are_saved_up_for_what_gains_more_of_each() {
        // D-460: two tiles walked on, a path of stone for the two blocks
        // there are to spare.
        let mut plan = hall();
        plan.economy.finish_mood = plan_tuned("finish_mood");
        plan.economy.seen = plan_tuned("seen");
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![
            ((6, 5, 0), tread(100)),
            ((7, 5, 0), tread(90)),
            ((8, 5, 0), tread(1)),
        ];
        plan.spare = 2;
        let path = vec![(FLOOR_MARK, 0, (6, 5, 0)), (FLOOR_MARK, 0, (7, 5, 0))];
        assert_eq!(plan.weighed(), Step::Marks(path.clone()));
        // A workshop much wanted, its three blocks one more than there
        // are: each is worth more to it than to the path, which waits.
        plan.wanted = vec![(3, 9, 3)];
        plan.site_blocks = BTreeMap::from([(3, 3)]);
        assert_eq!(plan.weighed(), REST);
        // A bed for a dwarf short of one, a must-have, does not wait.
        plan.short_of_beds = true;
        assert_eq!(count(&marks(&plan.weighed()), BED_MARK), 1);
        plan.short_of_beds = false;
        // The mason's store keeping two blocks at most, the workshop never
        // has its three: nothing is saved up for it.
        plan.economy.store = 2;
        assert_eq!(plan.weighed(), Step::Marks(path));
        // Its three there, it is sited.
        plan.economy.store = u32::MAX;
        plan.spare = 3;
        assert_eq!(count(&marks(&plan.weighed()), SITE_MARK), 1);
    }

    #[test]
    fn rock_is_dug_for_its_stone_while_something_lacks_only_blocks() {
        // D-464: the hall's cave, all seen to row 8, nothing marked to
        // dig, a tile of rock leaving a stone. A hall into rock not seen
        // is worth little for what it may find, less than its digging:
        // the architect rests.
        let mut plan = hall();
        plan.to_dig = 0;
        plan.economy.stone_odds = 1;
        plan.economy.ore = 0;
        plan.economy.stone = 0;
        plan.known = Some(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
                .filter(|&(_, y, _)| y <= 8)
                .collect(),
        );
        assert_eq!(plan.weighed(), REST);
        // A workshop much wanted, its three blocks one more than there
        // are: each of the hall's stones is a block it lacks, and the
        // hall is dug for them.
        plan.spare = 2;
        plan.wanted = vec![(3, 9, 3)];
        plan.site_blocks = BTreeMap::from([(3, 3)]);
        let step = plan.weighed();
        let dug = marks(&step);
        assert_eq!(count(&dug, DIG_MARK), 9, "{dug:?}");
        let price = plan.price_of(&step);
        assert_eq!(plan.blocks_back(&step, price), 9, "a stone a tile");
        assert_eq!(plan.blocks_back(&Step::Open(1), price), 0);
        // The mason's store with room for four blocks more, four of its
        // stones count; full, none, and the architect rests again.
        plan.economy.store = plan.blocks + 4;
        assert_eq!(plan.blocks_back(&step, price), 4);
        plan.economy.store = plan.blocks;
        assert_eq!(plan.blocks_back(&step, price), 0);
    }

    #[test]
    fn places_two_anchors_share_are_laid_out_once() {
        // Two anchors side by side on the hall: the places nearest the
        // second were the first's too, and each layout is drawn once.
        let plan = hall();
        let one = plan.layouts(&layout::BEDROOM, &[(6, 5, 0)], 1, false, u32::MAX);
        let two = plan.layouts(
            &layout::BEDROOM,
            &[(6, 5, 0), (7, 5, 0)],
            1,
            false,
            u32::MAX,
        );
        assert!(!one.is_empty());
        assert!(two.len() >= one.len());
        let mut unique = two.clone();
        unique.dedup();
        assert_eq!(unique.len(), two.len());
    }

    #[test]
    fn the_ladders_places_are_options_each_with_its_worth() {
        // A supply below, worth the walk it spares the thirst, the trips
        // weighed.
        let mut below = passage_below(&[thirst((8, 3, 1), 1000)]);
        below.weigh = true;
        below.economy.anchors = 1;
        below.economy.seeds = 1;
        let supply = below
            .options()
            .into_iter()
            .find(|offer| marks(&offer.step).first().map(|m| m.0) == Some(SUPPLY_MARK))
            .expect("a supply");
        assert!(supply.worth > 0);
        // Another stair where the crossings are spared more walk than its
        // blocks' fetch.
        let mut stairs = survey(&[(1, 1), (2, 1), (3, 1)], &[]);
        stairs.rock = TileSet::from([(0, 0, 1)]);
        stairs.to_dig = stairs.economy.dig_low;
        stairs.stairs = BTreeSet::from([(2, 2, 0)]);
        stairs.places.stair = vec![(2, 2, 0), (2, 2, 1)];
        stairs.mason = Some((1, 2, 0));
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        stairs.footfall = vec![
            ((2, 2, 0), tread(40)),
            ((2, 2, 1), tread(40)),
            ((7, 5, 1), tread(200)),
            ((6, 5, 1), tread(200)),
        ];
        let stair = stairs
            .options()
            .into_iter()
            .find(|offer| marks(&offer.step).first().map(|m| m.0) == Some(STAIR_MARK))
            .expect("another stair");
        assert!(stair.worth > 0);
        // A workshop following the dwarves down, worth the walk it spares.
        let hall: Vec<(i32, i32)> = (1..=5).flat_map(|y| (1..=7).map(move |x| (x, y))).collect();
        let mut moved = survey(&hall, &[]);
        moved.shops = vec![(3, (2, 2, 0)), (DRAFTING_TABLE, (1, 1, 0))];
        moved.site_blocks = BTreeMap::from([(3, 4), (DRAFTING_TABLE, 4)]);
        moved.spare = 4;
        moved.footfall = vec![
            ((4, 3, 1), tread(100)),
            ((2, 3, 0), tread(10)),
            ((1, 2, 0), tread(10)),
        ];
        assert!(moved.options().iter().any(|offer| {
            marks(&offer.step)
                .first()
                .is_some_and(|&(kind, number, (_, _, z))| {
                    kind == SITE_MARK && number == 3 && z == 1
                })
        }));
        // Rock dug for its stone, below too, but not round the stair's
        // foot (D-426).
        let mut stone = hall_with_stair();
        stone.to_dig = 0;
        let dug = stone.stone((0, 0, 0));
        assert_eq!(dug.len(), 1);
        let dug = marks(&dug[0].step);
        assert!(dug.iter().all(|&(kind, _, _)| kind == DIG_MARK), "{dug:?}");
        assert!(
            !dug.iter()
                .any(|&(_, _, (x, y, z))| z == 1 && x.abs_diff(3) <= 1 && y.abs_diff(5) <= 1),
            "{dug:?}"
        );
    }

    #[test]
    fn reaching_a_level_below_the_colony_builds_its_drafting_table_there() {
        // D-426: a stair down to level 1, its foot dug: the table is built
        // again there, or a room dug for it, a must-have; not with no
        // depth to live at, nor with the table there already.
        let mut plan = hall_with_stair();
        plan.site_blocks.insert(DRAFTING_TABLE, 3);
        // Not before it reaches the level it lives at: no table left on
        // each level on its way down.
        plan.economy.home_depth = 3;
        assert!(plan.descend((0, 0, 0)).is_empty());
        plan.economy.home_depth = 1;
        let down = plan.descend((0, 0, 0));
        assert_eq!(down.len(), 1);
        assert!(down[0].must);
        let marks = marks(&down[0].step);
        assert!(!marks.is_empty());
        assert!(marks.iter().all(|&(_, _, (_, _, z))| z == 1), "{marks:?}");
        // Room for a bay below: the table's site there.
        for y in 3..=7 {
            for x in 5..=9 {
                plan.rock.remove(&(x, y, 1));
            }
        }
        plan.forget();
        let down = plan.descend((0, 0, 0));
        assert!(
            matches!(&down[0].step, Step::Marks(site)
                if matches!(site[..], [(SITE_MARK, DRAFTING_TABLE, (_, _, 1))])),
            "{:?}",
            down[0].step
        );
        plan.economy.home_depth = 0;
        assert!(plan.descend((0, 0, 0)).is_empty());
        plan.economy.home_depth = 1;
        plan.shops.push((DRAFTING_TABLE, (3, 6, 1)));
        assert!(plan.descend((0, 0, 0)).is_empty());
        // Built, the one above is taken apart, a must-have; of three, the
        // one on the level between too.
        plan.shops.push((DRAFTING_TABLE, (1, 5, 0)));
        assert!(plan.moved((0, 0, 0)).iter().any(|offer| offer.must
            && matches!(&offer.step, Step::Marks(apart)
                        if apart.first().is_some_and(|mark| mark.0 == APART_MARK))));
        assert_eq!(
            plan.take_apart(),
            Some(vec![(APART_MARK, DRAFTING_TABLE, (1, 5, 0))])
        );
        plan.shops = vec![(DRAFTING_TABLE, (3, 6, 1)), (DRAFTING_TABLE, (3, 6, 2))];
        assert_eq!(
            plan.take_apart(),
            Some(vec![(APART_MARK, DRAFTING_TABLE, (3, 6, 1))])
        );
    }

    #[test]
    fn a_bay_where_the_dwarves_throng_or_things_lie_about_costs_it() {
        // D-427: the hall walked a step a tile, but thrice that about
        // (6, 5): thrice busier, its cost thrice `throng`; two things lying
        // by it, twice `litter` more. Nobody walking, nothing lying: none.
        let mut plan = hall();
        plan.economy.throng = 300;
        plan.economy.litter = 50;
        assert_eq!(plan.crowding((6, 5, 0)), 0);
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = (1..=13)
            .flat_map(|x: i32| (4..=6).map(move |y| (x, y)))
            .map(|(x, y)| {
                let busy = x.abs_diff(6) <= 1;
                ((x, y, 0), tread(if busy { 10 } else { 1 }))
            })
            .collect();
        let busier = plan.crowding((6, 5, 0));
        assert!(busier >= 600, "{busier}");
        plan.strewn = BTreeSet::from([(5, 5, 0), (7, 6, 0), (12, 5, 0)]);
        assert_eq!(plan.crowding((6, 5, 0)), busier + 100);
        assert!(plan.neighbours((6, 5, 0), 3) <= -(busier + 100));
    }

    #[test]
    fn another_coffer_is_wanted_where_dwarves_wait_unpaid_on_a_level_with_none() {
        // D-459: the colony's coffer on the first level, and two dwarves
        // whose pay is in arrears: on its level, no other coffer; a level
        // away, one, on free floor nearest the first of them, worth a
        // home's mood to each. With a coffer marked there, none.
        let mut plan = hall();
        plan.coffers.insert((2, 4, 0));
        plan.unpaid = vec![(6, 5, 0), (7, 5, 0)];
        assert!(plan.coffer(plan.table).is_empty());
        plan.unpaid = vec![(6, 5, 0), (6, 5, 1), (7, 5, 1), (3, 3, 2)];
        let offers = plan.coffer(plan.table);
        let placed = marks(&offers[0].step);
        assert_eq!((placed[0].0, placed[0].2.2), (COFFER_MARK, 1));
        assert_eq!(offers[0].worth, plan.mood_worth(plan.economy.home_mood, 2));
        assert!(!offers[0].must);
        assert_eq!(plan.blocks_of(COFFER_MARK, 0), plan.coffer_blocks);
        plan.coffers.extend([placed[0].2, (1, 1, 2)]);
        assert!(plan.coffer(plan.table).is_empty());
        // With none in arrears, a coffer where dwarves have their beds
        // on a level with none: two beds two levels below the nearest
        // coffer, worth the climb there and back it spares each.
        plan.unpaid = Vec::new();
        plan.coffers = BTreeSet::from([(2, 4, 0)]);
        plan.beds = vec![(3, 5, 0), (5, 5, 2), (6, 5, 2)];
        let offers = plan.coffer(plan.table);
        assert_eq!(marks(&offers[0].step)[0].2.2, 2);
        let climbed = 2 * 2 * 2 * u64::from(plan.climb());
        assert_eq!(offers[0].worth, climbed * u64::from(plan.weights.trips));
        plan.coffers.insert((1, 1, 2));
        assert!(plan.coffer(plan.table).is_empty());
    }

    #[test]
    fn a_hospital_bed_is_wanted_while_the_badly_wounded_outnumber_them() {
        // D-428: one badly wounded and no hospital bed: one, a must-have;
        // as many beds as wounded, none.
        let mut plan = hall();
        plan.hurt = 1;
        let ward = plan.ward(plan.table).unwrap();
        assert!(ward.must);
        assert!(matches!(&ward.step, Step::Marks(marks) if marks[0].0 == HOSPITAL_MARK));
        assert_eq!(plan.blocks_of(HOSPITAL_MARK, 0), plan.bed_blocks);
        plan.wards = vec![(5, 5, 0)];
        assert!(plan.ward(plan.table).is_none());
        assert!(plan.bed(plan.table).is_empty());
        // D-506: two hurt and dwarves enough for two, the next beside it, a
        // tile between; with few dwarves, no more.
        plan.hurt = 2;
        plan.dwarves = 40;
        plan.economy.ward_each = 20;
        assert_eq!(
            marks(&plan.ward(plan.table).unwrap().step),
            [(HOSPITAL_MARK, 0, (7, 5, 0))]
        );
        plan.dwarves = 4;
        assert!(plan.ward(plan.table).is_none());
        // Living below, the first in a room dug for the ward.
        let mut plan = hall();
        plan.hurt = 1;
        plan.solid = plan.solid.iter().map(|&(x, y, _)| (x, y, 1)).collect();
        plan.table.2 = 1;
        plan.rock = (0..15)
            .flat_map(|y| (0..15).map(move |x| (x, y, 1)))
            .filter(|&(x, y, _)| !((1..=13).contains(&x) && (4..=6).contains(&y)))
            .collect();
        plan.economy.frame = 4;
        plan.forget();
        let ward = marks(&plan.ward(plan.table).unwrap().step);
        assert_eq!(ward.last().map(|mark| mark.0), Some(HOSPITAL_MARK));
        assert!(
            ward.iter().filter(|mark| mark.0 == DIG_MARK).count() >= 9,
            "{ward:?}"
        );
    }

    #[test]
    fn torches_are_set_where_they_light_the_most_of_the_time_spent_in_the_dark() {
        // D-483: a passage on level 1, from (3, 5) to (9, 5). A dwarf at
        // work at one end, and one that comes by the other half as much.
        let mut plan = hall_with_stair();
        plan.economy.light_mood = 100;
        plan.economy.horizon = 100_000;
        plan.economy.fade_every = 1000;
        plan.economy.torch_due = 1000;
        plan.economy.torch_apart = 3;
        plan.economy.torch_light = 1;
        plan.dwarves = 4;
        plan.spare = 9;
        plan.blocks = 9;
        for x in 3..=9 {
            plan.rock.remove(&(x, 5, 1));
        }
        plan.forget();
        let there = |dark: u32| Footfall {
            steps: 1,
            dark,
            ..Footfall::default()
        };
        plan.footfall = vec![
            ((3, 5, 1), there(900)),
            ((4, 5, 1), there(100)),
            ((5, 5, 1), there(300)),
            ((8, 5, 1), there(500)),
            ((6, 5, 0), there(5000)),
        ];
        let torches = |plan: &Survey| {
            plan.torches().map(|offer| {
                let at: Vec<Spot> = marks(&offer.step).iter().map(|mark| mark.2).collect();
                (at, offer.worth)
            })
        };
        // Both at once: the first where it lights all that is spent on the
        // first three tiles, the second worth its work too.
        let (first, second) = ((4, 5, 1), (8, 5, 1));
        assert_eq!(torches(&plan), Some((vec![first, second], 6500 + 2500)));
        // With a block to spare for one, one; for none, none.
        plan.spare = 1;
        assert_eq!(torches(&plan), Some((vec![first], 6500)));
        plan.spare = 0;
        assert_eq!(torches(&plan), None);
        // Drawn in with another step, of the blocks there are, only where
        // enough of their time is dark; not on its marks.
        let with = |plan: &Survey, beside: &[(u32, u32, Spot)]| plan.torches_with(beside);
        assert_eq!(with(&plan, &[]), vec![(TORCH_MARK, 0, first)]);
        assert_eq!(with(&plan, &[(DOOR_MARK, 0, first)]), Vec::new());
        // One set there, the other; both, none: nobody is in the dark but
        // on the surface, where there is light.
        plan.spare = 9;
        plan.torches.insert(first);
        assert_eq!(torches(&plan), Some((vec![second], 2500)));
        assert_eq!(with(&plan, &[]), Vec::new());
        plan.torches.insert(second);
        assert_eq!(torches(&plan), None);
        // Nor where a dwarf comes by too seldom to be worth the work.
        plan.torches.clear();
        plan.footfall = vec![((8, 5, 1), there(3))];
        assert_eq!(torches(&plan), None);
        plan.footfall = vec![((8, 5, 1), there(500))];
        plan.economy.light_mood = 0;
        assert_eq!(torches(&plan), None);
        assert_eq!(plan.blocks_of(TORCH_MARK, 0), plan.torch_blocks);
    }

    #[test]
    fn a_bed_goes_in_a_nook_where_few_pass_and_one_in_the_noise_is_moved() {
        // D-502: the hall's west end walked by many, its east end by few: a
        // bed's nook is dug off the east end, rock on its other sides.
        let mut plan = hall();
        plan.economy.calm_mood = 200;
        plan.economy.din_most = 100;
        plan.short_of_beds = true;
        let tread = |x: i32, y: i32, steps: u32| {
            let at = (x, y, 0);
            let tile = Footfall {
                x,
                y,
                steps,
                ..Footfall::default()
            };
            (at, tile)
        };
        let trodden: Vec<(Spot, Footfall)> = (4..=6)
            .flat_map(|y| (1..=13).map(move |x| (x, y)))
            .map(|(x, y)| tread(x, y, if x < 9 { 90 } else { 2 }))
            .collect();
        plan.din = std::sync::Arc::new(colony_core::calm::Din::new(
            trodden.iter().map(|&(_, tile)| tile),
            std::iter::empty(),
            7,
        ));
        let bed = marks(&plan.bed((5, 5, 0)).pop().unwrap().step);
        let at = bed[0].2;
        assert_eq!(bed, [(DIG_MARK, 0, at), (BED_MARK, 0, at)], "a nook");
        assert!(at.0 >= 10 && [3, 7].contains(&at.1), "{at:?}");
        // One built in the thick of it is moved there, once nobody lacks a
        // bed; not while somebody lies in it.
        plan.beds = vec![(5, 5, 0)];
        plan.built_beds = BTreeSet::from([(5, 5, 0)]);
        plan.dwarves = 1;
        plan.table = (2, 5, 0);
        assert_eq!(plan.beds_with(&[]), [], "beds first");
        plan.short_of_beds = false;
        let moved = plan.beds_with(&[]);
        assert_eq!(moved.last(), Some(&(RAZE_MARK, BED_MARK, (5, 5, 0))));
        assert_eq!(moved.len(), 3);
        assert_eq!(plan.beds_with(&moved), [], "not on what is drawn there");
        // With another bed than there are dwarves, it is only taken apart.
        plan.beds.push((13, 13, 0));
        assert_eq!(plan.beds_with(&[]), [(RAZE_MARK, BED_MARK, (5, 5, 0))]);
        // Not while one is being moved, nor while somebody lies in it.
        plan.marked.insert((5, 5, 0));
        assert_eq!(plan.beds_with(&[]), []);
        plan.marked.clear();
        plan.stood = vec![(5, 5, 0)];
        assert_eq!(plan.beds_with(&[]), []);
        // Weighed as nothing, calm is not looked for.
        plan.economy.calm_mood = 0;
        assert_eq!(plan.calm_bed((5, 5, 0), true), None);
    }

    #[test]
    fn short_of_beds_with_no_floor_free_a_room_is_dug_for_one() {
        // The table and a bed in a nook, nothing else free.
        let mut plan = survey(&[(1, 1), (2, 1)], &[]);
        plan.solid.insert((1, 1, 0));
        plan.beds.push((2, 1, 0));
        plan.short_of_beds = true;
        let bed = plan.bed((2, 1, 0));
        assert!(
            marks(&bed[0].step)
                .iter()
                .all(|&(kind, _, _)| kind == DIG_MARK)
        );
        assert!(bed[0].must);
    }

    #[test]
    fn a_place_no_door_can_open_from_is_passed_over() {
        // Deep in the rock below the hall, nearest (7, 11): a room there
        // has no side whose step the colony could reach; the next places,
        // up against the hall, have. Only looking whether one is wanted,
        // the first place that fits will do.
        let mut plan = hall_with_stair();
        let drawn = plan.layouts(&layout::BEDROOM, &[(7, 11, 0)], 1, false, u32::MAX);
        assert!(!drawn.is_empty());
        assert!(
            !drawn
                .iter()
                .flatten()
                .any(|&mark| mark == (BED_MARK, 0, (7, 11, 0)))
        );
        plan.scoring = false;
        let first = plan.layouts(&layout::BEDROOM, &[(7, 11, 0)], 1, false, u32::MAX);
        assert!((1..=2).contains(&first.len()), "one place, a layout a draw");
        // Floor round a room that the colony does not reach is as good
        // as a thing.
        plan.rock.remove(&(7, 13, 0));
        let level = plan.level(0);
        let cells = plan.cells(&layout::BEDROOM, (7, 10, 0), &level).unwrap();
        let pocket = cells.iter().find(|&&(at, ..)| at == (7, 13, 0)).unwrap();
        assert_eq!(pocket.2, TAKEN);
        // Short of rooms, the feet of the stairs down are anchors too.
        plan.short_of_rooms = true;
        plan.scoring = true;
        assert!(!plan.bedrooms(plan.anchor()).is_empty());
    }

    #[test]
    fn a_way_down_is_weighed_with_the_rest() {
        let mut plan = hall();
        plan.rock
            .extend((0..15).flat_map(|y| (0..15).map(move |x| (x, y, 1))));
        plan.ore.insert((3, 3, 1));
        assert!(marks(&Step::Open(1)).is_empty());
        assert_eq!(plan.weighed(), Step::Open(1));
        // Its next step, the weighing architect's (D-332); and only
        // looking whether it would draft, the first of its kinds worth
        // its price will do.
        assert_eq!(plan.next(), Step::Open(1));
        plan.scoring = false;
        assert_ne!(plan.weighed(), REST);
    }

    #[test]
    fn settling_the_way_down_comes_first_once_it_has_its_blocks() {
        // D-467. A colony with a level below it knows ore on: the way
        // down is weighed with the rest, till it is settling, under the
        // sky above where it is to live; then it is a must-have, once
        // there are the blocks for its stair.
        let mut plan = hall();
        plan.rock
            .extend((0..15).flat_map(|y| (0..15).map(move |x| (x, y, 1))));
        plan.ore.insert((3, 3, 1));
        let must = |plan: &Survey| plan.way_down(plan.table).iter().all(|offer| offer.must);
        assert!(!must(&plan));
        plan.settling = true;
        assert!(must(&plan));
        plan.blocks = 1;
        assert!(!must(&plan), "not without its blocks");
    }

    #[test]
    fn below_the_surface_unseen_rock_is_rock_and_workshops_spread_by_the_stairs() {
        // D-467. The colony has seen its hall, and nothing of the rock
        // about it: on the surface that is no ground to lay out on; below,
        // rock it has not seen is rock to dig, and what is no rock is not.
        let mut plan = hall();
        plan.rock.insert((3, 3, 1));
        plan.known = Some(
            (4..=6)
                .flat_map(|y| (1..=13).map(move |x| (x, y, 0)))
                .collect(),
        );
        assert_eq!(plan.ground((3, 5, 0)), (FLOOR, true));
        assert_eq!(plan.ground((3, 2, 0)), (TAKEN, false));
        assert_eq!(plan.ground((3, 3, 1)), (TAKEN, false), "living above");
        plan.table.2 = 1;
        assert_eq!(plan.ground((3, 3, 1)), (ROCK, true));
        assert_eq!(plan.ground((4, 3, 1)), (TAKEN, false));
        assert_eq!(plan.ground((3, 2, 0)), (TAKEN, false));
        (plan.table.2, plan.known) = (0, None);
        // Workshops are laid out by the table on the surface; living
        // below, at the foot of every stair the colony reaches too, and
        // in line with the workshops of every level down there.
        plan.wanted = vec![(9, 10, 2)];
        plan.stairs = [(3, 5, 1), (3, 5, 5)].into_iter().collect();
        plan.shops.push((7, (7, 5, 2)));
        let anchors = |plan: &Survey| plan.workshop_anchors().unwrap().2;
        let above = anchors(&plan);
        assert!(!above.contains(&(3, 5, 2)) && !above.contains(&(11, 5, 2)));
        plan.table = (1, 5, 1);
        plan.forget();
        let below = anchors(&plan);
        assert_eq!(below.first(), Some(&(1, 5, 1)));
        assert!(below.contains(&(3, 5, 2)), "{below:?}");
        assert!(below.contains(&(11, 5, 2)), "{below:?}");
        assert!(!below.contains(&(3, 5, 6)), "a stair it does not reach");
    }

    /// The sweep of `plan` over `survey` once, a piece a tick (D-412), a
    /// spell of drafting `done` or not: the Drafts as the commands leave
    /// them in `drafted`, and the marks set down.
    fn swept(
        plan: &mut Plan,
        survey: &Survey,
        drafted: &mut Vec<(u32, colony_core::Draft)>,
        done: bool,
    ) -> Vec<(u32, u32, Spot)> {
        use antwika_abi::command_words::PluginCommand;
        let generations = vec![0_u32; 4096];
        let commands = super::super::sweep(plan, survey, drafted, done, &generations);
        let mut set_down = Vec::new();
        for command in commands {
            match command {
                PluginCommand::Despawn(entity) | PluginCommand::Remove { entity, .. } => {
                    drafted.retain(|&(slot, _)| slot != entity.slot);
                }
                PluginCommand::Insert { entity, value, .. } => {
                    for (slot, draft) in drafted.iter_mut() {
                        if *slot == entity.slot {
                            *draft = colony_core::Draft::read(&value);
                        }
                    }
                }
                PluginCommand::Spawn(parts) => {
                    let of = |write: u32| {
                        parts
                            .iter()
                            .find(|(of, _)| *of == write)
                            .map(|(_, words)| words.clone())
                    };
                    if let Some(words) = of(super::super::PlanWrites::draft) {
                        let slot = drafted
                            .iter()
                            .map(|&(slot, _)| slot)
                            .max()
                            .map_or(1, |slot| slot.saturating_add(1));
                        drafted.push((slot, colony_core::Draft::read(&words)));
                    }
                    if let (Some(mark), Some(tile)) = (
                        of(super::super::PlanWrites::mark),
                        of(super::super::PlanWrites::tile),
                    ) {
                        let (mark, tile) = (
                            colony_core::Mark::read(&mark),
                            colony_core::Tile::read(&tile),
                        );
                        set_down.push((mark.kind, mark.what, (tile.x, tile.y, tile.z)));
                    }
                }
            }
        }
        set_down
    }

    #[test]
    fn the_architect_sweeps_its_options_a_piece_a_tick_and_sets_down_its_choice() {
        // D-412: the hall, a way down worth the most: swept a piece a
        // tick, its choice drafted; a spell done, set down.
        let mut plan = hall();
        plan.rock
            .extend((0..15).flat_map(|y| (0..15).map(move |x| (x, y, 1))));
        plan.ore.insert((3, 3, 1));
        let mut state = Plan::default();
        let mut drafted = Vec::new();
        let mut ticks = 0;
        while state.chosen == 0 {
            assert!(swept(&mut state, &plan, &mut drafted, false).is_empty());
            ticks += 1;
            assert!(ticks < 200, "a sweep ends");
        }
        assert!(state.wants);
        assert_eq!(
            (state.chosen, state.chosen_z),
            (2, 1),
            "a way opened to level 1"
        );
        state.progress = 1;
        swept(&mut state, &plan, &mut drafted, true);
        assert_eq!((state.open, state.toward, state.progress), (true, 1, 0));
        assert!(drafted.is_empty());
        // A room, its marks drafted, set down once done; but not where a
        // mark stands since: then it waits for its next sweep.
        let mut rooms = hall();
        rooms.short_of_rooms = true;
        rooms.dwarves = 6;
        let mut state = Plan::default();
        let mut drafted = Vec::new();
        let mut ticks = 0;
        while state.chosen != 1 {
            swept(&mut state, &rooms, &mut drafted, false);
            ticks += 1;
            assert!(ticks < 400, "a sweep chooses marks");
        }
        assert!(
            drafted.iter().all(|(_, draft)| draft.set == 1),
            "the whole sweep's"
        );
        let first = drafted
            .first()
            .map(|(_, draft)| (draft.x, draft.y, draft.z))
            .unwrap();
        rooms.marked.insert(first);
        rooms.forget();
        let mut waiting = state;
        let mut kept = drafted.clone();
        assert!(swept(&mut waiting, &rooms, &mut kept, true).is_empty());
        assert_eq!(waiting.chosen, 0);
        rooms.marked.remove(&first);
        rooms.forget();
        state.progress = 7;
        assert!(
            !swept(&mut state, &rooms, &mut drafted, true).is_empty(),
            "set down"
        );
        assert_eq!(state.progress, 0);
        // A bed's place, the one option there is, found in the sweep's
        // first piece: its drafts, the best so far, are the step chosen
        // once the sweep ends.
        let mut beds = survey(&[(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)], &[]);
        beds.weigh = true;
        beds.short_of_beds = true;
        let mut state = Plan::default();
        let mut drafted = Vec::new();
        swept(&mut state, &beds, &mut drafted, false);
        assert!(!drafted.is_empty(), "a bed's place drafted");
        assert!(
            drafted.iter().all(|(_, draft)| draft.set == 0),
            "the best so far"
        );
        while state.kind != 0 || state.chosen == 0 {
            swept(&mut state, &beds, &mut drafted, false);
        }
        assert_eq!(state.chosen, 1);
        assert!(drafted.iter().all(|(_, draft)| draft.set == 1), "chosen");
        // Nothing worth its price: a spell done drafted nothing.
        let mut empty = survey(&[], &[]);
        empty.weigh = true;
        let mut state = Plan {
            progress: 9,
            ..Plan::default()
        };
        let mut drafted = Vec::new();
        for _ in 0..Survey::kinds() + 2 {
            swept(&mut state, &empty, &mut drafted, true);
        }
        assert_eq!((state.chosen, state.progress), (0, 0));
    }

    /// [`hall`], all open ground and no rock, on the architect's frame
    /// (D-460): fifteen by fifteen, its heart (7, 7), its lines the
    /// columns and rows 3, 7 and 11, its squares' middles 5 and 9.
    pub(super) fn framed_ground() -> Survey {
        let mut plan = hall();
        plan.rock = TileSet::new();
        plan.economy.frame = 4;
        plan
    }

    #[test]
    fn the_frame_is_squared_paper_laid_from_the_maps_middle() {
        // D-460. With no frame, anything goes anywhere.
        let none = hall();
        assert_eq!(none.past_line((7, 7, 0)), None);
        assert!(none.square_middle((6, 5, 0)) && none.bed_row((3, 5, 0)));
        assert!(!none.avenue((7, 2, 0)));
        let letters = layout::BAY.letters();
        assert!(none.framed(&layout::BAY, &letters, (6, 5, 0)));
        // With one, four a side: its lines through the map's middle.
        let plan = framed_ground();
        assert_eq!(plan.heart(), (7, 7));
        assert_eq!(plan.past_line((7, 7, 0)), Some((0, 0)));
        assert_eq!(plan.past_line((4, 9, 2)), Some((1, 2)));
        assert!(plan.square_middle((5, 9, 0)) && !plan.square_middle((5, 8, 0)));
        assert!(plan.avenue((7, 2, 0)) && plan.avenue((2, 7, 0)));
        assert!(!plan.avenue((3, 2, 0)), "a line, but not through the heart");
        // Beds in the rows either side of a square's middle row, off the
        // lines.
        assert!(plan.bed_row((4, 8, 0)) && plan.bed_row((6, 10, 0)));
        assert!(!plan.bed_row((3, 8, 0)), "on a line");
        assert!(!plan.bed_row((4, 9, 0)), "the row to walk on");
        assert!(!plan.bed_row((5, 8, 0)), "beside a bed's place");
        // A bay in a square.
        assert!(plan.framed(&layout::BAY, &letters, (5, 5, 0)));
        assert!(!plan.framed(&layout::BAY, &letters, (6, 5, 0)));
        // A small room, its floor two by two: about (5, 5) its walls are
        // columns 3 and 6 and rows 3 and 6, one of each on a line; about
        // (4, 5), columns 2 and 5, neither; about (6, 5), columns 4 and
        // 7, on the avenue.
        let small = &layout::BEDROOM_SMALL;
        let letters = small.letters();
        assert!(plan.framed(small, &letters, (5, 5, 0)));
        assert!(!plan.framed(small, &letters, (4, 5, 0)));
        assert!(!plan.framed(small, &letters, (6, 5, 0)));
        assert!(!plan.framed(small, &letters, (5, 4, 0)), "nor down");
    }

    #[test]
    fn a_place_is_as_far_as_the_nearest_stair_of_its_level_or_the_heart() {
        // D-460.
        let mut plan = framed_ground();
        assert_eq!(plan.far((7, 3, 0)), 4, "from the heart, with no stair");
        plan.stairs.insert((3, 5, 0));
        assert_eq!(plan.far((3, 9, 0)), 4);
        assert_eq!(plan.far((5, 5, 1)), 2, "from its foot, a level down");
        assert_eq!(plan.far((5, 5, 2)), 2, "from the heart, two down");
    }

    #[test]
    fn a_room_far_from_the_stairs_costs_its_dwarf_its_walks_home() {
        // D-460: open ground, a wall standing along column 11 to lean on,
        // and a stair at (2, 2). With walks home weighing nothing, the
        // room leans on the wall, fewer walls to build; weighing much, it
        // stands by the stair, all its own walls round it.
        let mut plan = framed_ground();
        plan.short_of_rooms = true;
        plan.stairs.insert((2, 2, 0));
        plan.walls = (2..=12).map(|y| (11, y, 0)).collect();
        plan.solid.extend(plan.walls.iter().copied());
        let leaning = marks(&plan.weighed());
        assert!(count(&leaning, WALL_MARK) < 11, "{leaning:?}");
        plan.economy.home_far = 1000;
        let near = marks(&plan.weighed());
        assert_eq!(count(&near, WALL_MARK), 11, "{near:?}");
        let bed = near.iter().find(|&&(kind, _, _)| kind == BED_MARK).unwrap();
        assert!(plan.far(bed.2) <= 4, "{bed:?}");
        // And on the frame: a wall of its two across on a line, one of its
        // two down, none of it on an avenue.
        let across: Vec<i32> = near.iter().map(|&(_, _, at)| at.0).collect();
        let down: Vec<i32> = near.iter().map(|&(_, _, at)| at.1).collect();
        let lined = |tiles: &[i32]| {
            [tiles.iter().min(), tiles.iter().max()]
                .into_iter()
                .flatten()
                .any(|&at| [3, 11].contains(&at))
        };
        assert!(lined(&across) && lined(&down), "{near:?}");
        assert!(near.iter().all(|&(_, _, at)| !plan.avenue(at)));
    }

    #[test]
    fn a_room_or_a_bay_that_mirrors_another_across_an_avenue_is_worth_more() {
        // D-460: a room whose floor is x 8 to 9, y 4 to 5. A small room
        // about (6, 5), its floor x 5 to 6, the same rows, is its mirror
        // across the avenue down the map, column 7; about (5, 5), not.
        let mut plan = framed_ground();
        plan.rooms = vec![(8, 4, 9, 5, 0)];
        let small = &layout::BEDROOM_SMALL;
        assert_eq!(plan.mirrored(small, (6, 5, 0)), 1);
        assert_eq!(plan.mirrored(small, (5, 5, 0)), 0);
        assert_eq!(plan.mirrored(small, (6, 5, 1)), 0, "another level");
        assert_eq!(plan.mirrored(&layout::BAY, (6, 5, 0)), 0, "no room inside");
        // Across the avenue across the map, row 7: its floor y 9 to 10.
        plan.rooms = vec![(5, 9, 6, 10, 0)];
        assert_eq!(plan.mirrored(small, (6, 5, 0)), 1);
        plan.economy.frame = 0;
        assert_eq!(plan.mirrored(small, (6, 5, 0)), 0, "no frame, no avenue");
        // A bay about (5, 5) with a workshop at (9, 5), or at (5, 9).
        let mut plan = framed_ground();
        plan.economy.balance = 1000;
        assert_eq!(plan.neighbours((5, 5, 0), 0), 0);
        plan.shops = vec![(0, (9, 9, 0))];
        assert_eq!(plan.neighbours((5, 5, 0), 0), 0);
        plan.shops = vec![(0, (9, 5, 0)), (0, (5, 9, 0))];
        assert_eq!(plan.neighbours((5, 5, 0), 0), 2000);
    }

    #[test]
    fn a_storeroom_is_dug_in_a_square_of_rock_for_each_sort_that_lacks_one() {
        // D-493: a hall two rows of squares wide below, its frame's lines
        // the columns and rows 3, 7 and 11; rock all round. Things of sort 4
        // lie about: the square about (5, 5), beside the hall, is dug out,
        // its way in through the row between.
        let mut plan = framed_ground();
        plan.table = (5, 9, 1);
        plan.piled = true;
        let level = |ys: std::ops::Range<i32>| {
            ys.flat_map(|y| (1..14).map(move |x| (x, y, 1)))
                .collect::<Vec<Spot>>()
        };
        plan.rock.extend(level(1..14));
        for at in level(8..11) {
            plan.rock.remove(&at);
        }
        plan.known = None;
        plan.forget();
        assert!(plan.pile((0, 0, 0)).is_empty(), "none wanted");
        plan.pile_wanted = Some(4);
        let offer = &plan.pile((0, 0, 0))[0];
        assert!(offer.must);
        let drawn = marks(&offer.step);
        let of = |kind: u32| -> BTreeSet<Spot> {
            drawn
                .iter()
                .filter(|mark| mark.0 == kind)
                .map(|mark| mark.2)
                .collect()
        };
        let room: BTreeSet<Spot> = square((5, 5, 1), 1).collect();
        assert_eq!(of(PILE_MARK), room);
        assert!(
            drawn
                .iter()
                .all(|&(kind, what, _)| kind != PILE_MARK || what == 4)
        );
        assert!(of(DIG_MARK).is_superset(&room));
        assert!(of(DIG_MARK).contains(&(5, 7, 1)), "its way in");
        // With floor beyond its other side too, still one way in, so that
        // nobody walks through it to somewhere else (D-517).
        for at in level(1..3).into_iter().chain((3..8).map(|y| (1, y, 1))) {
            plan.rock.remove(&at);
        }
        plan.forget();
        let both = plan.storeroom(4).unwrap();
        let ways = both.iter().filter(|mark| mark.0 == DIG_MARK).count();
        assert_eq!(ways, 10, "{both:?}");
        // The one square left whole, open to floor all round it: dug all the
        // same, with no way in to cut.
        plan.rock = TileSet::new();
        plan.rock.extend(square((5, 5, 1), 1));
        plan.forget();
        let open = plan.storeroom(4).unwrap();
        let ways = open.iter().filter(|mark| mark.0 == DIG_MARK).count();
        assert_eq!(ways, 9, "{open:?}");
        // The waste heap `apart` tiles off or more, if there is rock for it
        // there, else as near as any (D-512).
        plan.rock = TileSet::new();
        plan.rock.extend(level(1..14));
        for at in level(8..11) {
            plan.rock.remove(&at);
        }
        plan.forget();
        let heap = |plan: &Survey| {
            let marks = plan.storeroom(9).unwrap();
            let far = marks.iter().filter(|mark| mark.0 == PILE_MARK);
            far.map(|(_, _, at)| at.0.abs_diff(1).max(at.1.abs_diff(9)))
                .min()
        };
        plan.farm.waste = 9;
        plan.table = (1, 9, 1);
        let near = heap(&plan);
        plan.farm.apart = 7;
        assert!(heap(&plan) > near, "{near:?}");
        plan.farm.apart = 40;
        assert_eq!(heap(&plan), near);
        plan.farm.waste = 0;
        plan.table = (5, 9, 1);
        // No square of rock left whole: free floor, as before.
        plan.rock = TileSet::new();
        plan.forget();
        assert_eq!(plan.storeroom(4), None);
        assert_eq!(count(&marks(&plan.pile((0, 0, 0))[0].step), PILE_MARK), 9);
    }

    #[test]
    fn another_way_is_dug_where_the_walk_round_the_rock_is_long() {
        // D-494: two passages along rows 2 and 6, joined at their east end
        // alone, walked at their west: from one to the other three tiles of
        // rock, and two dozen to walk.
        let mut plan = framed_ground();
        let passage = |y: i32| (1..13).map(move |x| (x, y, 1));
        let end = (2..7).map(|y| (12, y, 1));
        let floor: BTreeSet<Spot> = passage(2).chain(passage(6)).chain(end).collect();
        let all = (1..14).flat_map(|y| (1..14).map(move |x| (x, y, 1)));
        plan.rock.extend(all.filter(|at| !floor.contains(at)));
        plan.table = (1, 2, 1);
        plan.known = None;
        plan.forget();
        let walked = |steps| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![((2, 2, 1), walked(40)), ((2, 6, 1), walked(30))];
        assert!(plan.shortcut(plan.table).is_empty(), "none asked for");
        (plan.economy.short_most, plan.economy.short_walk) = (9, 3);
        plan.economy.widen = 2;
        let offer = &plan.shortcut(plan.table)[0];
        let dug: BTreeSet<Spot> = marks(&offer.step).into_iter().map(|mark| mark.2).collect();
        let two: BTreeSet<Spot> = (3..6).flat_map(|y| [(1, y, 1), (2, y, 1)]).collect();
        let other: BTreeSet<Spot> = (3..6).flat_map(|y| [(2, y, 1), (3, y, 1)]).collect();
        assert!(dug == two || dug == other, "{dug:?}");
        // 24 to walk less the 4 through, for the 30 who pass, at 2 a step.
        assert_eq!(offer.worth, 20 * 30 * 2);
        assert_eq!(plan.walks_from((1, 2, 1), 2).len(), 3, "two steps off");
        assert_eq!(Step::Open(1).marks(), None);
        // Drawn in with a room, but not where that is; nor with much marked.
        plan.economy.dig = 30;
        (plan.economy.dig_low, plan.to_dig) = (1, 0);
        assert_eq!(plan.ways_with(&[]), marks(&offer.step));
        assert!(plan.ways_with(&[(DIG_MARK, 0, (2, 4, 1))]).is_empty());
        plan.to_dig = usize::try_from(plan.dwarves).unwrap().max(1);
        assert!(plan.ways_with(&[]).is_empty());
        plan.to_dig = 0;
        // Too long a way through, or too short a walk round: none.
        plan.economy.short_most = 2;
        assert!(plan.shortcut(plan.table).is_empty());
        (plan.economy.short_most, plan.economy.short_walk) = (9, 9);
        assert!(plan.shortcut(plan.table).is_empty());
    }

    #[test]
    fn beds_stand_in_rows_and_a_stockpile_fills_a_square_of_the_frame() {
        // D-460: the hall, rows 4 to 6, its middle row a square's middle
        // row. A bed by (5, 5) goes in the row above, off the lines; with
        // no frame, where it is asked for.
        let mut plan = hall();
        plan.short_of_beds = true;
        plan.piled = false;
        plan.hurt = 1;
        let bed_at = |plan: &Survey| marks(&plan.sleeping_bed((5, 5, 0))[0].step)[0];
        let ward_at = |plan: &Survey| marks(&plan.ward((5, 5, 0)).unwrap().step)[0];
        assert_eq!(bed_at(&plan), (BED_MARK, 0, (5, 5, 0)));
        assert_eq!(ward_at(&plan), (HOSPITAL_MARK, 0, (5, 5, 0)));
        plan.economy.frame = 4;
        assert_eq!(bed_at(&plan), (BED_MARK, 0, (4, 4, 0)));
        assert_eq!(ward_at(&plan), (HOSPITAL_MARK, 0, (4, 4, 0)));
        // D-467: a bed there, the next stands two tiles along, floor
        // between them; and with no frame, two tiles from a bed too.
        plan.economy.bed_apart = 2;
        plan.beds = vec![(4, 4, 0)];
        assert_eq!(bed_at(&plan), (BED_MARK, 0, (6, 4, 0)));
        assert!(plan.bed_apart((6, 4, 0)) && !plan.bed_apart((5, 5, 0)));
        assert!(plan.bed_apart((5, 5, 1)), "a bed on another level");
        plan.economy.frame = 0;
        plan.beds = vec![(5, 5, 0)];
        assert_eq!(bed_at(&plan), (BED_MARK, 0, (3, 4, 0)));
        (plan.economy.frame, plan.economy.bed_apart) = (4, 0);
        plan.beds.clear();
        // A stockpile: the square about (5, 5), whole, the nearest the
        // table at (1, 5) that is free.
        let pile = |plan: &Survey| -> BTreeSet<Spot> {
            marks(&plan.pile((0, 0, 0))[0].step)
                .into_iter()
                .map(|(_, _, at)| at)
                .collect()
        };
        let square: BTreeSet<Spot> = (4..=6)
            .flat_map(|y| (4..=6).map(move |x| (x, y, 0)))
            .collect();
        assert_eq!(pile(&plan), square);
        // With no square free whole, a bed in each, the nine free tiles
        // nearest the table, as with no frame.
        plan.beds = vec![(5, 5, 0), (9, 5, 0)];
        let loose = pile(&plan);
        assert_eq!(loose.len(), 9);
        assert!(loose.contains(&(2, 5, 0)), "{loose:?}");
        plan.economy.frame = 0;
        assert_eq!(pile(&plan), loose);
    }

    #[test]
    fn living_below_a_bed_left_under_the_sky_is_taken_apart_as_one_is_marked() {
        // D-463: short of a bed, one is marked; the colony living below,
        // a bed above that nobody lies in is taken apart with it, not one
        // a dwarf stands at, nor one marked already.
        let mut plan = hall();
        plan.short_of_beds = true;
        plan.beds = vec![(8, 5, 0), (9, 5, 0)];
        let step = |plan: &Survey| marks(&plan.sleeping_bed((5, 5, 0))[0].step);
        assert_eq!(count(&step(&plan), RAZE_MARK), 0, "not living below");
        plan.living_below = true;
        let moved = step(&plan);
        assert_eq!(count(&moved, BED_MARK), 1);
        assert!(
            moved.contains(&(RAZE_MARK, BED_MARK, (8, 5, 0))),
            "{moved:?}"
        );
        plan.stood = vec![(8, 5, 0)];
        assert!(step(&plan).contains(&(RAZE_MARK, BED_MARK, (9, 5, 0))));
        plan.marked = BTreeSet::from([(9, 5, 0)]);
        assert_eq!(count(&step(&plan), RAZE_MARK), 0, "none left to take");
    }

    #[test]
    fn a_path_of_stone_is_laid_along_the_frames_line_walked_most() {
        // D-460: open ground walked on along row 3, a line of the frame,
        // along column 3, another, and in a square. The stretch of row 3
        // from the crossing at (3, 3) is walked most: paved whole, its
        // four tiles, the one nobody trod too.
        let mut plan = framed_ground();
        plan.economy.finish_mood = plan_tuned("finish_mood");
        plan.economy.seen = plan_tuned("seen");
        let tread = |steps: u32| Footfall {
            steps,
            ..Footfall::default()
        };
        plan.footfall = vec![
            ((3, 3, 0), tread(40)),
            ((5, 3, 0), tread(60)),
            ((6, 3, 0), tread(55)),
            ((3, 5, 0), tread(70)),
            ((5, 5, 0), tread(90)),
            ((9, 9, 0), tread(1)),
        ];
        let paved = |plan: &Survey| -> Vec<Spot> {
            marks(&plan.paved_paths((0, 0, 0))[0].step)
                .into_iter()
                .map(|(_, _, at)| at)
                .collect()
        };
        assert_eq!(paved(&plan), [(3, 3, 0), (4, 3, 0), (5, 3, 0), (6, 3, 0)]);
        // Paved, the stretch of column 3 below the crossing, the rest of
        // it.
        plan.paved = BTreeSet::from([(3, 3, 0), (4, 3, 0), (5, 3, 0), (6, 3, 0)]);
        assert_eq!(paved(&plan), [(3, 4, 0), (3, 5, 0), (3, 6, 0)]);
        // Nothing walked on a line: the tiles walked most, as before.
        plan.footfall
            .retain(|&(at, _)| at == (5, 5, 0) || at == (9, 9, 0));
        assert_eq!(paved(&plan), [(5, 5, 0)]);
        // And with no frame.
        plan.economy.frame = 0;
        assert_eq!(plan.street(&[((3, 3, 0), 40)]), None);
    }

    #[test]
    fn a_main_hall_runs_along_a_row_of_the_frames_squares() {
        // D-460: the hall's cave, all seen to row 8. With no frame the
        // hall down is dug from the first floor it may start at; on the
        // frame, about column 5, the middle of a column of squares.
        let mut plan = hall();
        plan.known = Some(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
                .filter(|&(_, y, _)| y <= 8)
                .collect(),
        );
        let columns = |plan: &Survey| -> BTreeSet<i32> {
            plan.hall()
                .unwrap()
                .into_iter()
                .map(|(_, _, at)| at.0)
                .collect()
        };
        let loose = columns(&plan);
        plan.economy.frame = 4;
        assert_eq!(columns(&plan), BTreeSet::from([4, 5, 6]), "was {loose:?}");
        assert_ne!(loose, BTreeSet::from([4, 5, 6]));
    }

    #[test]
    fn a_bay_goes_in_a_square_of_the_frame() {
        // D-460: a workshop wanted in the hall, on the frame: sited in the
        // middle of a square, (5, 5) or (9, 5).
        let mut plan = hall();
        plan.economy.frame = 4;
        plan.wanted = vec![(4, 5, 3)];
        plan.site_blocks = BTreeMap::from([(4, 3)]);
        let marks = marks(&plan.weighed());
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert_eq!(marks[0].0, SITE_MARK);
        assert!(plan.square_middle(marks[0].2), "{marks:?}");
    }

    #[test]
    fn a_level_never_seen_is_worth_the_ore_the_rock_found_so_far_held() {
        // Rock below, never seen, and no ore known anywhere: worth nothing
        // while the colony has found no ore, so it is not opened; once a
        // twentieth of the rock it mined was ore, the way down is worth
        // what the level's rock likely holds (D-395). Before, it was worth
        // only the ore known there, and the colony stopped digging once it
        // had dug out what it knew of.
        let mut plan = hall();
        plan.rock
            .extend((0..15).flat_map(|y| (0..15).map(move |x| (x, y, 1))));
        plan.ore.clear();
        // The colony knows its own level only.
        plan.known = Some(
            (0..15)
                .flat_map(|y| (0..15).map(move |x| (x, y, 0)))
                .collect(),
        );
        let way_down = |plan: &Survey| {
            plan.options()
                .into_iter()
                .find(|option| option.step == Step::Open(1))
                .map(|option| option.worth)
        };
        // Not before it is due that deep (D-492).
        assert_eq!(way_down(&plan), None);
        plan.due_depth = 1;
        assert_eq!(way_down(&plan), Some(0));
        plan.economy.rock_dug = 400;
        plan.economy.ore_dug = 20;
        assert!(way_down(&plan).is_some_and(|worth| worth > 0));
        assert_eq!(plan.weighed(), Step::Open(1));
    }
}
