//! The architect weighs its options (D-332). Each spell of drafting it
//! lists what the colony lacks, draws the layouts that would answer each,
//! prices every one, and marks the one worth the most for its price that
//! the colony can afford; it rests when none is worth its price.
//!
//! - **Layouts.** Rooms and workshops' bays are laid out by wave function
//!   collapse ([`crate::layout`]): a pattern round each of the nearest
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
use crate::layout::{self, FLOOR, NO_MARK, Pattern, ROCK, RULES, Region, TAKEN, tiles};
use antwika_domain::rng::random_u32;

/// What the plan prices its options by (D-332), each in ticks of a
/// dwarf's work, as its settings and the colony's books say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Economy {
    /// The ticks over which what a layout brings counts.
    pub(crate) horizon: u32,
    /// The work to dig a tile of rock, to build a thing, and to make a
    /// block at the mason's bench (its recipe's work).
    pub(crate) dig: u32,
    pub(crate) build: u32,
    pub(crate) block: u32,
    /// The work a coin pays for: the ticks the dwarves worked for each
    /// coin of wages at the last payday, or as the settings say.
    pub(crate) coin: u32,
    /// The work the budget allows: the voted share of the coffer's free
    /// gold, at the wage; none while no wage was paid, so nothing is.
    pub(crate) allowance: Option<u64>,
    /// The work the marks not yet done will take.
    pub(crate) committed: u64,
    /// How much a dwarf's mood is lifted, on the average over the
    /// horizon, by a home of its own, and by clean water to drink.
    pub(crate) home_mood: u32,
    pub(crate) clean_mood: u32,
    /// How much a thing built finer than rock as dug, a wall or a floor
    /// of stone, lifts the mood of a dwarf who sees it, and how many of
    /// the finest it sees it takes in (D-333).
    pub(crate) finish_mood: u32,
    pub(crate) seen: u32,
    /// What a tile of ore is worth, and a tile of rock dug for its stone.
    pub(crate) ore: u32,
    pub(crate) stone: u32,
    /// One tile of rock dug in so many leaves a stone (D-193), as `dig`'s
    /// settings say.
    pub(crate) stone_odds: u32,
    /// How many places a layout is drawn at, and how many draws each.
    pub(crate) anchors: u32,
    pub(crate) seeds: u32,
}

/// The mood that halves or doubles half again a dwarf's drive to work, as
/// `mood_scale` has it: from the worst mood to the best is two thousand.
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

/// A level as layouts see it (D-332): each tile's ground and whether a
/// layout's own cell may stand there, and the floor the colony reaches,
/// worked out once a look.
struct Level {
    width: i32,
    height: i32,
    grounds: Vec<(u8, bool)>,
    reached: BTreeSet<Spot>,
    reaching: Vec<bool>,
}

impl Level {
    fn index(&self, (x, y, _): Spot) -> Option<usize> {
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
pub(crate) struct Offer {
    pub(crate) step: Step,
    pub(crate) worth: u64,
    pub(crate) must: bool,
}

/// What an option costs: the work, and the blocks; and the stones the
/// rock it digs leaves, each a block once dressed (D-193).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Price {
    pub(crate) work: u64,
    pub(crate) blocks: u32,
    pub(crate) stones: u32,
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
            .filter(|&&(kind, _, _)| kind == WALL_MARK || kind == FLOOR_MARK)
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
            WELL_MARK => self.well_blocks,
            STAIR_MARK => STAIR_BLOCKS,
            SITE_MARK => self.site_blocks.get(&what).copied().unwrap_or(0),
            _ => 0,
        }
    }

    /// The work and blocks the marks `marks` take (D-332): the rock to
    /// dig; for each thing built, its blocks made and fetched from the
    /// mason's bench, and the building; taking apart, the building's work.
    pub(crate) fn price(&self, marks: &[(u32, u32, Spot)]) -> Price {
        let fetch = self
            .mason
            .map(|mason| self.ways().field(&[mason], Self::climb()));
        marks
            .iter()
            .fold(Price::default(), |price, &(kind, what, at)| {
                let blocks = self.blocks_of(kind, what);
                let work = match kind {
                    DIG_MARK => u64::from(self.economy.dig),
                    APART_MARK | RAZE_MARK => u64::from(self.economy.build),
                    _ if blocks > 0 => {
                        let walk = fetch.as_ref().and_then(|field| field.at(at)).unwrap_or(0);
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
                    STAIR_BLOCKS
                } else {
                    STAIR_BLOCKS.saturating_mul(2)
                };
                Price {
                    work: u64::from(blocks)
                        .saturating_mul(u64::from(self.economy.block))
                        .saturating_add(u64::from(STAIR_WORK)),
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
    /// own cells may stand there: rock to dig or free floor, both known;
    /// else, round them, floor still walked on, or a thing.
    fn ground(&self, at: Spot) -> (u8, bool) {
        if !self.inner(at) || !self.knows(at) {
            return (TAKEN, false);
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
            reached,
        }
    }

    /// The cells of `pattern` with its middle at `middle`, each its tiles,
    /// its ground, and whether it is the layout's own, not its margin;
    /// none if a cell of its own may not stand there. Round it, floor the
    /// colony does not reach, `reached`, is as good as a thing, and rock
    /// is dug only beside floor it reaches, not the layout's own: so that
    /// a door opens onto a way in (D-197).
    fn cells(&self, pattern: &Pattern, middle: Spot, level: &Level) -> Option<Vec<Cell>> {
        let (width, height) = pattern.size();
        let (x0, y0) = (
            middle.0.saturating_sub(width.checked_div(2).unwrap_or(0)),
            middle.1.saturating_sub(height.checked_div(2).unwrap_or(0)),
        );
        let letters = pattern.letters();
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
    /// tile's own mark.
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
            if rule.mark != NO_MARK {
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
    /// colony reaches, `reached`, or through rock dug round it that
    /// joins that floor; no rock dug round it that does not; and the
    /// floor round what it builds on floor stays joined.
    fn fits(&self, cells: &[Cell], layout: &[u32], reached: &BTreeSet<Spot>) -> bool {
        let rule = |tile: u32| usize::try_from(tile).ok().and_then(|tile| RULES.get(tile));
        let own: BTreeSet<Spot> = cells
            .iter()
            .filter(|&&(_, _, _, own)| own)
            .map(|&(at, ..)| at)
            .collect();
        let dug: BTreeSet<Spot> = cells
            .iter()
            .zip(layout)
            .filter(|&(&(_, _, ground, own), &tile)| {
                !own && ground == ROCK && rule(tile).is_some_and(|rule| rule.open())
            })
            .map(|(&(at, ..), _)| at)
            .collect();
        let outside = |at: &Spot| reached.contains(at) && !own.contains(at);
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
        let footprint: BTreeSet<Spot> = cells
            .iter()
            .zip(layout)
            .filter(|&(&(_, _, ground, _), tile)| ground == FLOOR && !open_tiles.contains(tile))
            .map(|(&(at, ..), _)| at)
            .collect();
        dug.is_subset(&joined)
            && stepped
            && walked
            && (footprint.is_empty() || self.joined_round(&footprint))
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
    ) -> Vec<Vec<(u32, u32, Spot)>> {
        let steps: BTreeMap<Spot, u32> = self
            .footfall
            .iter()
            .map(|&(at, tile)| (at, tile.steps))
            .collect();
        let mut drawn: Vec<Vec<(u32, u32, Spot)>> = Vec::new();
        let mut tried: BTreeSet<Spot> = BTreeSet::new();
        let mut levels: BTreeMap<i32, Level> = BTreeMap::new();
        // As many places as the settings say that some layout fits, or,
        // only looking whether one is wanted, the first.
        let wanted = if self.scoring {
            self.economy.anchors.max(1)
        } else {
            1
        };
        let (width, height) = pattern.size();
        for (number, &anchor) in anchors.iter().enumerate() {
            let mut found = 0_u32;
            // The places it may go, the cheapest its tiles could be first,
            // then the nearest.
            let mut places: Vec<(u64, Spot, Vec<Cell>)> = Vec::new();
            for middle in self.nearest(anchor) {
                if !tried.insert(middle) {
                    continue;
                }
                let level = levels
                    .entry(middle.2)
                    .or_insert_with(|| self.level(middle.2));
                let Some(cells) = self.cells(pattern, middle, level) else {
                    continue;
                };
                let on_rock = cells
                    .iter()
                    .any(|&(_, _, ground, own)| ground == ROCK && own);
                if floor_only && on_rock {
                    continue;
                }
                places.push((self.least(&cells), middle, cells));
            }
            places.sort_by_key(|&(least, ..)| least);
            let levels = &levels;
            let places = places
                .into_iter()
                .filter_map(|(_, middle, cells)| Some((cells, levels.get(&middle.2)?)));
            for (cells, level) in places {
                if found >= wanted {
                    break;
                }
                let reached = &level.reached;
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
                    if !self.fits(&cells, &layout, reached) {
                        continue;
                    }
                    fitted = true;
                    let marks = Self::marks_of(&cells, &layout);
                    if !marks.is_empty() && !drawn.contains(&marks) {
                        drawn.push(marks);
                    }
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
        let home = self.mood_worth(self.economy.home_mood, 1);
        self.layouts(&layout::BEDROOM, &anchors, 1, false)
            .into_iter()
            .map(|marks| {
                let worth = home.saturating_add(self.finish_worth(&marks));
                Self::offer(marks, worth, false)
            })
            .collect()
    }

    /// The options for a workshop (D-144, D-296, D-332): of those the
    /// colony lacks, the one whose work is worth the most at the wage, if
    /// the store has its blocks to spare; the mint first, a must-have,
    /// while the coffer is empty. Laid out in a bay where the dwarves walk
    /// most, or by the drafting table; each worth that work and the walk
    /// its place spares. A bay with rock in it is only dug, while little
    /// rock is marked, and sited once dug.
    fn workshops(&self) -> Vec<Offer> {
        let must = self.mint.is_some();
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
            return Vec::new();
        }
        let anchor = self.traffic().1.unwrap_or(self.table);
        let mut layouts = self.layouts(&layout::BAY, &[anchor], 2, true);
        if layouts.is_empty() && self.to_dig < DIG_LOW {
            layouts = self.layouts(&layout::BAY, &[anchor], 3, false);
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
        for (marks, spared) in layouts.into_iter().zip(spared) {
            let spared = u64::try_from(spared.max(0)).unwrap_or(0);
            let worth = |demand: u64| {
                demand
                    .saturating_mul(u64::from(self.economy.coin))
                    .saturating_add(spared)
            };
            if marks.iter().any(|&(kind, _, _)| kind == DIG_MARK) {
                // Dug first, for whichever is wanted most; sited once dug.
                let demand = chosen.iter().map(|&(_, demand)| demand).max().unwrap_or(0);
                let dug = marks
                    .into_iter()
                    .filter(|&(kind, _, _)| kind == DIG_MARK)
                    .collect();
                offers.push(Self::offer(dug, worth(demand), must));
                continue;
            }
            for &(number, demand) in &chosen {
                let sited = marks
                    .iter()
                    .map(|&(kind, _, at)| (kind, number, at))
                    .collect();
                offers.push(Self::offer(sited, worth(demand), must));
            }
        }
        offers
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
        if !self.short_of_beds {
            return Vec::new();
        }
        let spot = self.nearest(anchor).into_iter().find(|&at| self.free(at));
        spot.map(|at| vec![(BED_MARK, 0, at)])
            .or_else(|| self.room(anchor))
            .map(|bed| Self::offer(bed, 0, true))
            .into_iter()
            .collect()
    }

    /// A stockpile while there is none, or it is full (D-128, D-275), a
    /// must-have: the nine free tiles nearest the drafting table.
    fn pile(&self, _: Spot) -> Vec<Offer> {
        if self.piled {
            return Vec::new();
        }
        let tiles: Vec<(u32, u32, Spot)> = self
            .nearest(self.table)
            .into_iter()
            .filter(|&at| self.free(at))
            .take(9)
            .map(|at| (PILE_MARK, 0, at))
            .collect();
        (!tiles.is_empty())
            .then(|| Self::offer(tiles, 0, true))
            .into_iter()
            .collect()
    }

    /// A well while the pools run low (D-153), worth clean water's mood
    /// to every dwarf (D-322).
    fn well(&self, _: Spot) -> Vec<Offer> {
        if !self.parched {
            return Vec::new();
        }
        let worth = self.mood_worth(self.economy.clean_mood, self.dwarves);
        self.nearest(self.table)
            .into_iter()
            .find(|&at| self.free(at) && self.keeps_joined(at))
            .map(|at| Self::offer(vec![(WELL_MARK, 0, at)], worth, false))
            .into_iter()
            .collect()
    }

    /// A supply below (D-235), worth the walk it spares the needs, the
    /// trips the plan weighs.
    fn supplied(&self, _: Spot) -> Vec<Offer> {
        let trips = u64::from(self.weights.trips);
        self.supply_worth()
            .map(|(spared, at)| {
                Self::offer(
                    vec![(SUPPLY_MARK, 0, at)],
                    spared.saturating_mul(trips),
                    false,
                )
            })
            .into_iter()
            .collect()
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
        if self.to_dig >= DIG_LOW {
            return Vec::new();
        }
        self.corridor()
            .or_else(|| self.prospect())
            .map(|dug| {
                let ore = dug
                    .iter()
                    .filter(|&&(_, _, at)| self.ore.contains(&at))
                    .count();
                Self::offer(dug, self.ore_worth(ore), false)
            })
            .into_iter()
            .collect()
    }

    /// A way to the nearest level with ore not yet reached (D-150), worth
    /// the ore known there.
    fn way_down(&self, _: Spot) -> Vec<Offer> {
        self.unreached()
            .filter(|&z| self.opening != Some(z))
            .map(|z| Offer {
                step: Step::Open(z),
                worth: self.ore_worth(self.ore.iter().filter(|&&(_, _, on)| on == z).count()),
                must: false,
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

    /// A workshop taken apart where nobody walks to it (D-296), worth
    /// the blocks it gives back; and another of a number in use built
    /// where the dwarves now walk, worth the walk it spares.
    fn moved(&self, _: Spot) -> Vec<Offer> {
        let mut offers = Vec::new();
        if let Some(apart) = self.take_apart() {
            let blocks: u32 = apart
                .iter()
                .map(|&(_, number, _)| self.blocks_of(SITE_MARK, number))
                .sum();
            let worth = u64::from(blocks).saturating_mul(u64::from(self.economy.block));
            offers.push(Self::offer(apart, worth, false));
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

    /// With nothing marked to dig, a room dug for its stone by the
    /// deepest stair's foot (D-150), worth its stone.
    fn stone(&self, _: Spot) -> Vec<Offer> {
        if self.to_dig != 0 {
            return Vec::new();
        }
        let foot = self
            .stairs
            .iter()
            .max_by_key(|&&(_, _, z)| z)
            .map(|&(x, y, z)| (x, y, z.saturating_add(1)));
        foot.and_then(|foot| self.room(foot))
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
    const KINDS: [fn(&Self, Spot) -> Vec<Offer>; 12] = [
        Self::bed,
        Self::pile,
        Self::well,
        Self::supplied,
        Self::ore_dug,
        Self::way_down,
        Self::stair,
        Self::moved,
        Self::stone,
        |plan, _| plan.workshops(),
        Self::bedrooms,
        Self::razed,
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
    pub(crate) fn options(&self) -> Vec<Offer> {
        let anchor = self.anchor();
        Self::KINDS
            .iter()
            .flat_map(|kind| kind(self, anchor))
            .collect()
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
    pub(crate) fn weighed(&self) -> Step {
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
        // While an option worth its price lacks only blocks, a block is
        // worth to it what it would gain for each it takes: what taking
        // a room apart gives back is worth that much (D-335).
        let short: u64 = options
            .iter()
            .filter_map(|offer| {
                let price = self.price_of(&offer.step);
                let enough = Price {
                    blocks: price.blocks.min(self.spare),
                    ..price
                };
                (price.blocks > self.spare && self.affords(enough, offer.must)).then(|| {
                    offer
                        .worth
                        .saturating_sub(price.work)
                        .checked_div(u64::from(price.blocks))
                        .unwrap_or(0)
                })
            })
            .max()
            .unwrap_or(0);
        let options: Vec<Offer> = options
            .into_iter()
            .map(|mut offer| {
                let back = match &offer.step {
                    Step::Marks(marks) => self.given_back(marks),
                    Step::Open(_) => 0,
                };
                offer.worth = offer.worth.max(u64::from(back).saturating_mul(short));
                offer
            })
            .collect();
        let priced = self.priced(options);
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
    use super::super::tests::{passage_below, survey, thirst};
    use super::*;

    /// A cave 15 by 15, rock but for a hall three rows high along its
    /// middle, the drafting table at its west end; priced as the settings
    /// would, with work to spare.
    fn hall() -> Survey {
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
            finish_mood: FINISH_MOOD,
            seen: SEEN,
            horizon: HORIZON,
            dig: DIG_TICKS,
            build: BUILD_WORK,
            block: 60,
            coin: COIN_WORK,
            home_mood: HOME_MOOD,
            clean_mood: CLEAN_MOOD,
            ore: ORE_WORTH,
            stone: STONE_WORTH,
            anchors: ANCHORS,
            seeds: SEEDS,
            stone_odds: STONE_ODDS,
            ..Economy::default()
        };
        plan.to_dig = DIG_LOW;
        plan
    }

    fn marks(step: &Step) -> Vec<(u32, u32, Spot)> {
        match step {
            Step::Marks(marks) => marks.clone(),
            Step::Open(_) => Vec::new(),
        }
    }

    fn count(marks: &[(u32, u32, Spot)], kind: u32) -> usize {
        marks.iter().filter(|&&(of, _, _)| of == kind).count()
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
        // its floor; with walls or floors of stone where their finer look
        // is worth the blocks, worth as many as a dwarf takes in (D-333).
        let finish = count(&marks, WALL_MARK) + count(&marks, FLOOR_MARK);
        assert!(finish >= 1, "{marks:?}");
        assert_eq!(
            plan.finish_worth(&marks),
            plan.mood_worth(FINISH_MOOD * 3, 1)
        );
        assert!(count(&marks, DIG_MARK) >= 10, "nine inside and its door");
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
        assert_eq!(count(&bare, DIG_MARK), 10);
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
        // All open, no rock to dig: walled round, fifteen walls.
        let open: Vec<(i32, i32)> = (1..=13)
            .flat_map(|y| (1..=13).map(move |x| (x, y)))
            .collect();
        let mut plan = hall();
        plan.rock = BTreeSet::new();
        (plan.width, plan.height) = (15, 15);
        assert_eq!(open.len(), 169);
        plan.short_of_rooms = true;
        // A home worth little to the dwarves is not worth fifteen walls:
        // none.
        plan.economy.home_mood = 200;
        plan.economy.finish_mood = 0;
        assert_eq!(plan.weighed(), REST);
        // Worth what the settings say, it is walled.
        plan.economy.home_mood = HOME_MOOD;
        plan.economy.finish_mood = FINISH_MOOD;
        let marks = marks(&plan.weighed());
        assert_eq!(count(&marks, WALL_MARK), 15, "{marks:?}");
        assert_eq!(count(&marks, DIG_MARK), 0);
    }

    #[test]
    fn a_layout_that_opens_onto_floor_the_colony_does_not_reach_is_let_go() {
        // The cave four rows deeper, all rock below the hall: a bedroom
        // in it, its door opening up onto rock dug next to the hall, fits;
        // one opening down onto rock dug that joins nothing, not.
        let plan = hall();
        let level = plan.level(0);
        let reached = level.reached.clone();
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
        assert!(plan.fits(&cells, &up, &reached));
        assert!(!plan.fits(&cells, &down, &reached));
        // A tile no rule names is let be.
        up[0] = 99;
        assert!(plan.fits(&cells, &up, &reached));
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
        plan.parched = true;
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
        assert_eq!(marks(&plan.weighed()).first().map(|m| m.0), Some(WELL_MARK));
    }

    #[test]
    fn work_beyond_what_the_budget_allows_waits() {
        let mut plan = hall();
        plan.parched = true;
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
        assert_eq!(corridor.worth, u64::from(ORE_WORTH));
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
        assert_eq!(down.worth, u64::from(ORE_WORTH));
        assert_eq!(
            plan.price_of(&Step::Open(1)),
            Price {
                work: u64::from(STAIR_BLOCKS * 60 + STAIR_WORK),
                blocks: STAIR_BLOCKS,
                stones: 0,
            }
        );
        assert_eq!(plan.price_of(&Step::Open(-1)).blocks, STAIR_BLOCKS * 2);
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
        // The bench four tiles off: the block's fetch too.
        plan.mason = Some((1, 4, 0));
        assert_eq!(plan.price(&marks).work, 495);
        assert_eq!(plan.blocks_of(SITE_MARK, 9), 0);
        assert_eq!(plan.blocks_of(STAIR_MARK, 0), STAIR_BLOCKS);
        assert_eq!(plan.blocks_of(WELL_MARK, 0), plan.well_blocks);
        // A home's mood to one dwarf over the horizon: 1000 × 18000 / 2000.
        assert_eq!(plan.mood_worth(HOME_MOOD, 1), 9000);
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
    fn places_two_anchors_share_are_laid_out_once() {
        // Two anchors side by side on the hall: the places nearest the
        // second were the first's too, and each layout is drawn once.
        let plan = hall();
        let one = plan.layouts(&layout::BEDROOM, &[(6, 5, 0)], 1, false);
        let two = plan.layouts(&layout::BEDROOM, &[(6, 5, 0), (7, 5, 0)], 1, false);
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
        stairs.rock = BTreeSet::from([(0, 0, 1)]);
        stairs.to_dig = DIG_LOW;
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
        // Rock dug for its stone by the deepest stair's foot.
        let mut stone = hall_with_stair();
        stone.to_dig = 0;
        assert!(stone.options().iter().any(|offer| {
            let dug = marks(&offer.step);
            dug.len() > 3
                && dug
                    .iter()
                    .all(|&(kind, _, (_, _, z))| kind == DIG_MARK && z == 1)
        }));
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
        let drawn = plan.layouts(&layout::BEDROOM, &[(7, 11, 0)], 1, false);
        assert!(!drawn.is_empty());
        assert!(
            !drawn
                .iter()
                .flatten()
                .any(|&mark| mark == (BED_MARK, 0, (7, 11, 0)))
        );
        plan.scoring = false;
        let first = plan.layouts(&layout::BEDROOM, &[(7, 11, 0)], 1, false);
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
    }
}
