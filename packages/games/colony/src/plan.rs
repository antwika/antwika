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
//! on a level below once the first has no place for one (D-199).

use super::*;
use std::collections::VecDeque;

/// How far a room the plan digs reaches each way from its middle, and
/// how often, in ticks, the plan looks whether it wants drafting.
const ROOM: i32 = 2;
const LOOK_EVERY: u64 = 20;

/// The plan kernel. Settings: the cave's `width` and `height`.
pub struct Planner;

antwika_abi::reads! {
    /// The components `plan` reads.
    pub struct PlanReads {
        dwarf: crate::Mind,
        role: crate::Role,
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        workshop: crate::Workshop,
        tile: crate::Tile,
        chunk: crate::Chunk,
        lode: crate::Lode,
        air: crate::Air,
        stair: crate::Stair,
        solid: crate::Solid,
        bed: crate::Bed,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        mark: crate::Mark,
        blueprint: crate::Blueprint,
        market: crate::Market,
        recipe: crate::Recipe,
        barter: crate::Barter,
        pool: crate::Pool,
        water: crate::Water,
        species: crate::Species,
        door: crate::Door,
        room: crate::Room,
        youth: crate::Youth,
        wall: crate::Wall,
        coffer: crate::Coffer,
    }
}

antwika_abi::writes! {
    /// The components `plan` writes, and those it spawns with.
    pub struct PlanWrites {
        plan: crate::Plan,
    }
    spawns {
        mark: crate::Mark,
        tile: crate::Tile,
        position: crate::Position,
    }
}

/// What the plan's next step is.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// New marks: each its kind, what, and tile; none, nothing to do.
    Marks(Vec<(u32, u32, Spot)>),
    /// No ore left on the levels reached: open a way to this one.
    Open(i32),
}

/// A step that changes nothing.
const REST: Step = Step::Marks(Vec::new());

/// The workshop to build next (D-144), of those with a blueprint the
/// colony has neither built nor sited, `missing`, each with the blocks it
/// takes: the one whose work the colony wants most, by what its dwarves
/// ask for aloud, `wants`, each a kind and what it bids: in full for
/// what it makes, half for what goes into what is asked for; once the
/// mason's store has its `blocks`. Wanting none, the first the store has
/// the blocks for.
pub(crate) fn wanted_most(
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
    let demand = |number: u32| {
        wants
            .iter()
            .map(|&(kind, bid)| {
                let bid = u64::from(bid.max(1));
                let makes = recipes
                    .iter()
                    .any(|recipe| recipe.at == number && recipe.makes == kind);
                let feeds = recipes
                    .iter()
                    .filter(|recipe| recipe.makes == kind)
                    .any(|wanted| {
                        makings(wanted).iter().any(|&(making, _)| {
                            recipes
                                .iter()
                                .any(|recipe| recipe.at == number && recipe.makes == making)
                        })
                    });
                if makes {
                    bid.saturating_mul(2)
                } else {
                    u64::from(feeds).saturating_mul(bid)
                }
            })
            .fold(0_u64, u64::saturating_add)
    };
    missing
        .iter()
        .map(|&(number, takes)| (demand(number), number, takes))
        .max_by_key(|&(wanted, number, _)| (wanted, std::cmp::Reverse(number)))
}

/// The workshop to build next while the colony is short of rooms
/// (D-192): only one whose work its dwarves ask for aloud, `aloud`, once
/// the store has its blocks; none that nobody asks for.
pub(crate) fn wanted_aloud(
    missing: &[(u32, u32)],
    blocks: u32,
    recipes: &[Recipe],
    aloud: &[(u32, u32)],
) -> Option<u32> {
    most_wanted(missing, recipes, aloud)
        .filter(|&(wanted, _, takes)| wanted > 0 && blocks >= takes)
        .map(|(_, number, _)| number)
}

/// What dwarves with no work at hand ask for (D-178): each dwarf, by the
/// roles it holds, `held`, whose every recipe is worked at a workshop
/// still `missing`, asks for the first thing its trade makes there, at a
/// coin, the least it could bid; so that a workshop for a trade the
/// colony has hands for, and nothing to work at, is built.
pub(crate) fn idle_wants(
    held: &[u32],
    missing: &[(u32, u32)],
    recipes: &[Recipe],
) -> Vec<(u32, u32)> {
    let lacking = |number: u32| missing.iter().any(|&(at, _)| at == number);
    held.iter()
        .filter_map(|&held| {
            let mut theirs = recipes
                .iter()
                .filter(|recipe| crate::trades::holds(held, recipe.role))
                .peekable();
            let first = theirs.peek().map(|recipe| recipe.makes)?;
            theirs
                .all(|recipe| lacking(recipe.at))
                .then_some((first, 1))
        })
        .collect()
}

/// The colony as its architect surveys it.
pub(crate) struct Survey {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) rock: BTreeSet<Spot>,
    pub(crate) ore: BTreeSet<Spot>,
    pub(crate) air: BTreeSet<Spot>,
    pub(crate) solid: BTreeSet<Spot>,
    pub(crate) stairs: BTreeSet<Spot>,
    /// Where the trader's stall stands, a counter the trader and its
    /// customers stand at, kept free (D-138).
    pub(crate) stalls: BTreeSet<Spot>,
    /// The levels with water to drink on them (D-151).
    pub(crate) watered: BTreeSet<i32>,
    /// Every tile marked, of any kind.
    pub(crate) marked: BTreeSet<Spot>,
    /// The workshops' sites not yet built (D-138).
    pub(crate) sites: BTreeSet<Spot>,
    /// The rock marked to dig.
    pub(crate) to_dig: usize,
    /// The beds, those the colony was built with first.
    pub(crate) beds: Vec<Spot>,
    /// Whether the colony has fewer beds, and beds marked, than dwarves.
    pub(crate) short_of_beds: bool,
    /// The drafting table.
    pub(crate) table: Spot,
    /// The workshop to build next, if the mason's store has the blocks.
    pub(crate) to_build: Option<u32>,
    /// The stone blocks in the mason's store.
    pub(crate) blocks: u32,
    /// The level the plan already says to open a way to, if any.
    pub(crate) opening: Option<i32>,
    /// Whether it has a stockpile (D-128).
    pub(crate) piled: bool,
    /// Whether its pools on the surface hold less than half what they
    /// could, with no well marked yet (D-153).
    pub(crate) parched: bool,
    /// The stone blocks a well takes, as its blueprint says; with none,
    /// more than there are (D-157).
    pub(crate) well_blocks: u32,
    /// The stone blocks a wall and a door take, as their blueprints say;
    /// with none, more than there are (D-191).
    pub(crate) wall_blocks: u32,
    pub(crate) door_blocks: u32,
    /// The doors built (D-168).
    pub(crate) doors: BTreeSet<Spot>,
    /// The doors built and marked: the tiles beside them are kept free,
    /// that each opens onto floor (D-197).
    pub(crate) doorways: BTreeSet<Spot>,
    /// The rock round the rooms there are and those marked, never dug,
    /// lest a room be opened.
    pub(crate) kept: BTreeSet<Spot>,
    /// Whether the colony has fewer rooms, and rooms marked, than grown
    /// dwarves; a door built counts as its room, whole or not (D-191).
    pub(crate) short_of_rooms: bool,
}

/// The way from a doorway into its room, by its door's mark's `what`
/// (D-168): up, left, right or down.
pub(crate) const INTO: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

/// The middle of the room a door at `door` opens into, `into` it: two
/// tiles in.
pub(crate) fn room_middle((x, y, z): Spot, (dx, dy): (i32, i32)) -> Spot {
    (
        x.saturating_add(dx.saturating_mul(2)),
        y.saturating_add(dy.saturating_mul(2)),
        z,
    )
}

/// The tiles within `reach` of `(x, y, z)` each way, on its level.
pub(crate) fn square((x, y, z): Spot, reach: i32) -> impl Iterator<Item = Spot> {
    let near = reach.saturating_neg();
    (near..=reach).flat_map(move |dy| {
        (near..=reach).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy), z))
    })
}

/// The four tiles beside `(x, y, z)`, on its level.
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

    /// Whether `at` is ground to stand on: inside, neither rock, air nor
    /// solid.
    fn floor(&self, at: Spot) -> bool {
        self.inner(at)
            && !self.rock.contains(&at)
            && !self.air.contains(&at)
            && !self.solid.contains(&at)
    }

    /// Rock inside the border not yet marked, nor beside a workshop's
    /// site not yet built: dug past, a site could shut away whoever stood
    /// beyond it once built (D-138).
    fn unmarked_rock(&self, at: Spot) -> bool {
        self.inner(at)
            && self.rock.contains(&at)
            && !self.marked.contains(&at)
            && !self.kept.contains(&at)
            && !around(at).iter().any(|side| self.sites.contains(side))
    }

    /// Whether `at` is floor free for a bed or a site: no bed, stair,
    /// stall, door or mark on it, nor in or round a room, nor beside a
    /// door, built or marked (D-197).
    fn free(&self, at: Spot) -> bool {
        self.floor(at)
            && !around(at).iter().any(|side| self.doorways.contains(side))
            && !self.beds.contains(&at)
            && !self.stairs.contains(&at)
            && !self.stalls.contains(&at)
            && !self.marked.contains(&at)
            && !self.doors.contains(&at)
            && !self.kept.contains(&at)
    }

    /// The tiles of `anchor`'s level, nearest it first, then by row and
    /// column.
    fn nearest(&self, anchor: Spot) -> Vec<Spot> {
        let z = anchor.2;
        let mut tiles: Vec<Spot> = (1..self.height.saturating_sub(1))
            .flat_map(|y| (1..self.width.saturating_sub(1)).map(move |x| (x, y, z)))
            .collect();
        tiles.sort_by_key(|&(x, y, _)| (x.abs_diff(anchor.0).max(y.abs_diff(anchor.1)), y, x));
        tiles
    }

    /// Whether the floor round `footprint` stays joined with it walled
    /// in (D-192): each tile of floor beside it reaches the others round
    /// it, so that a room built there shuts nothing away. A tile marked,
    /// a wall or a door to be, is no way through, and each solid thing
    /// beside it, a workshop or the pool, keeps a side of that floor to
    /// be reached from (D-197).
    fn joined_round(&self, footprint: &BTreeSet<Spot>) -> bool {
        let open =
            |at: Spot| !footprint.contains(&at) && self.floor(at) && !self.marked.contains(&at);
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
        let mut seen: BTreeSet<Spot> = sides.first().copied().into_iter().collect();
        let mut queue: VecDeque<Spot> = seen.iter().copied().collect();
        while let Some(at) = queue.pop_front() {
            for next in around(at) {
                if open(next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        sides.is_subset(&seen)
            && solid_beside
                .iter()
                .all(|&solid| around(solid).into_iter().any(|side| seen.contains(&side)))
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
            .into_iter()
            .find(|&at| self.unmarked_rock(at) && open_beside(at))?;
        let (cx, cy, z) = centre;
        Some(
            (-ROOM..=ROOM)
                .flat_map(|dy| {
                    (-ROOM..=ROOM).map(move |dx| (cx.saturating_add(dx), cy.saturating_add(dy), z))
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
            .into_iter()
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
        self.nearest(anchor).into_iter().find(|&at| {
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
        self.levels().into_iter().find(|&z| {
            !floored.contains(&z)
                && (floored.contains(&z.saturating_sub(1))
                    || floored.contains(&z.saturating_add(1)))
                && self
                    .ore
                    .iter()
                    .any(|&at| at.2 == z && self.unmarked_rock(at))
        })
    }

    /// The levels there are, the first first, then by how far from it,
    /// below before above.
    fn levels(&self) -> Vec<i32> {
        let mut levels: Vec<i32> = self
            .rock
            .iter()
            .map(|&(_, _, z)| z)
            .chain(std::iter::once(0))
            .collect::<BTreeSet<i32>>()
            .into_iter()
            .collect();
        levels.sort_by_key(|&z| (z.saturating_abs(), std::cmp::Reverse(z)));
        levels
    }

    /// Whether level `z` has any floor the colony reaches.
    fn floor_on(&self, z: i32) -> bool {
        !self.reached(z).is_empty()
    }

    /// The floor of level `z` the colony reaches, and the rock marked to
    /// dig beside it: from the drafting table on the first level, and on
    /// another from the ends of the stairs whose other end the colony
    /// reaches on the level next nearer the first (D-207). A stair of a
    /// cave the colony has not dug its way into, a passage the world was
    /// made with, reaches nothing.
    fn reached(&self, z: i32) -> BTreeSet<Spot> {
        let roots: Vec<Spot> = if z == 0 {
            around(self.table).to_vec()
        } else {
            // The level the way comes from, and the stairs' tops on the
            // upper of the two.
            let from_z = if z > 0 {
                z.saturating_sub(1)
            } else {
                z.saturating_add(1)
            };
            let top = z.min(from_z);
            let from = self.reached(from_z);
            let joined =
                |at: Spot| from.contains(&at) || around(at).iter().any(|side| from.contains(side));
            self.stairs
                .iter()
                .filter(|&&(x, y, at)| at == top && joined((x, y, from_z)))
                .map(|&(x, y, _)| (x, y, z))
                .collect()
        };
        let passable =
            |at: Spot| self.floor(at) || (self.marked.contains(&at) && self.rock.contains(&at));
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
    pub(crate) fn next(&self) -> Step {
        let anchor = self.beds.first().copied().unwrap_or(self.table);
        // A well, while the pools run low, once the mason's store has the
        // blocks for it: the free tile nearest the drafting table that
        // cuts no way off (D-153).
        let well = self
            .nearest(self.table)
            .into_iter()
            .find(|&at| self.free(at) && self.keeps_joined(at))
            .filter(|_| self.parched && self.blocks >= self.well_blocks);
        if let Some(at) = well {
            return Step::Marks(vec![(WELL_MARK, 0, at)]);
        }
        let bed = || {
            let spot = self.nearest(anchor).into_iter().find(|&at| self.free(at));
            spot.map(|at| vec![(BED_MARK, 0, at)])
                .or_else(|| self.room(anchor))
        };
        // Against a wall, but open on two sides at least: never the end of
        // a corridor, which digging on would shut away (D-138).
        let walled = |at: Spot| {
            around(at).into_iter().any(|side| self.rock.contains(&side))
                && around(at)
                    .into_iter()
                    .filter(|&side| self.floor(side))
                    .count()
                    >= 2
        };
        let site = |number: u32| {
            let spot = self
                .nearest(self.table)
                .into_iter()
                .find(|&at| self.free(at) && walled(at) && self.keeps_joined(at));
            spot.map(|at| vec![(SITE_MARK, number, at)])
                .or_else(|| self.room(self.table))
        };
        // A stockpile, the nine free tiles nearest the drafting table
        // (D-128).
        let pile = || {
            let tiles: Vec<(u32, u32, Spot)> = self
                .nearest(self.table)
                .into_iter()
                .filter(|&at| self.free(at))
                .take(9)
                .map(|at| (PILE_MARK, 0, at))
                .collect();
            (!tiles.is_empty()).then_some(tiles)
        };
        if let Some(marks) = self.short_of_beds.then(bed).flatten() {
            return Step::Marks(marks);
        }
        // Ore first (D-151): a corridor to the nearest, along a level the
        // colony reaches, while little is marked to dig.
        if let Some(marks) = (self.to_dig < DIG_LOW).then(|| self.corridor()).flatten() {
            return Step::Marks(marks);
        }
        // And down: the way to the nearest level with ore it does not yet
        // reach, opened as soon as the mason's store has the blocks, so
        // that the colony goes on down while it digs along; before
        // another workshop, whose blocks its stair would take (D-150,
        // D-151).
        let takes = |z: i32| {
            if z > 0 {
                STAIR_BLOCKS
            } else {
                STAIR_BLOCKS.saturating_mul(2)
            }
        };
        let way = self
            .unreached()
            .filter(|&z| self.blocks >= takes(z) && self.opening != Some(z));
        if let Some(z) = way {
            return Step::Open(z);
        }
        let placed = self
            .to_build
            .and_then(site)
            .or_else(|| (!self.piled).then(pile).flatten());
        if let Some(marks) = placed {
            return Step::Marks(marks);
        }
        // A bedroom, while there are fewer rooms than grown dwarves, on
        // the first level (D-168), or else dug on a level below (D-199).
        let first = (anchor.0, anchor.1, 0);
        if let Some(marks) = self
            .short_of_rooms
            .then(|| {
                self.bedroom(first)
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

impl CpuKernel for Planner {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PlanReads::of(kernel);
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (width, height) = (setting("width", WIDTH), setting("height", HEIGHT));
        let generations = kernel.generations();
        let tick = kernel.tick();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let place_of = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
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
                    crate::trades::holds(Role::read(words).held, roles::ARCHITECT)
                })
            })
            .collect();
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
        let table = workshops.get(&DRAFTING_TABLE).map(|&(_, at)| at);
        let active = !architects.is_empty() && table.is_some();
        let stairs: BTreeSet<Spot> = reading
            .stair
            .slots
            .iter()
            .filter_map(|&slot| place_of(slot))
            .collect();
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
            let rock = spots(bits_in(on_levels(reading.chunk, &near), 4));
            let ore = spots(bits_in(on_levels(reading.lode, &near), 3));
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
            let beds: Vec<Spot> = reading
                .bed
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .chain(
                    made_beds
                        .iter()
                        .filter(|&&item| links.of(item).is_some_and(|link| link.how == LOOSE))
                        .filter_map(|&item| place_of(item)),
                )
                .collect();
            let all_beds = beds.len().saturating_add(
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
            let pools: BTreeSet<Spot> = reading
                .pool
                .slots
                .iter()
                .filter_map(|&slot| place_of(slot))
                .collect();
            let (held, could) = reading
                .pool
                .slots
                .iter()
                .filter(|&&slot| place_of(slot).is_some_and(|(_, _, z)| z == 0))
                .filter_map(|&slot| reading.water.get(slot).map(Water::read))
                .fold((0_u64, 0_u64), |(held, could), water| {
                    (
                        held.saturating_add(u64::from(water.amount)),
                        could.saturating_add(u64::from(water.most)),
                    )
                });
            let low = held.saturating_mul(2) < could;
            let marks: Vec<(u32, Mark, Spot)> = entries(reading.mark)
                .filter_map(|(slot, words)| Some((slot, Mark::read(words), place_of(slot)?)))
                .collect();
            let done = |&(_, mark, at): &(u32, Mark, Spot)| match mark.kind {
                DIG_MARK => !rock.contains(&at),
                BED_MARK => beds.contains(&at),
                SITE_MARK => workshops.values().any(|&(_, built)| built == at),
                WELL_MARK => pools.contains(&at),
                DOOR_MARK => doors.contains(&at),
                WALL_MARK => walls.contains(&at),
                _ => false,
            };
            let commands: Vec<PluginCommand> = marks
                .iter()
                .filter(|mark| done(mark))
                .map(|&(slot, ..)| PluginCommand::Despawn(entity(generations, slot)))
                .collect();
            let kept: Vec<&(u32, Mark, Spot)> = marks.iter().filter(|mark| !done(mark)).collect();
            let count = |kind: u32| kept.iter().filter(|(_, mark, _)| mark.kind == kind).count();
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
                .filter(|&thing| place_of(thing).is_some_and(|(_, _, z)| z == 0))
                .filter_map(|thing| catalogue.count(thing, STONE_BLOCK))
                .fold(blocks, u32::saturating_add);
            // The workshops neither built nor sited, and what the living
            // ask for aloud (D-144).
            let prints = blueprints(reading.blueprint);
            let missing: Vec<(u32, u32)> = prints
                .iter()
                .filter(|&(&(mark, _), _)| mark == SITE_MARK)
                .map(|(&(_, number), print)| (number, print.blocks))
                .filter(|(number, _)| {
                    !workshops.contains_key(number)
                        && !kept
                            .iter()
                            .any(|(_, mark, _)| mark.kind == SITE_MARK && mark.what == *number)
                })
                .collect();
            let recipes: Vec<Recipe> = entries(reading.recipe)
                .map(|(_, words)| Recipe::read(words))
                .filter(|recipe| !recipe.mends)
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
            let below = rock.iter().any(|&(_, _, z)| z > deepest);
            let spare = if below {
                blocks.saturating_sub(STAIR_BLOCKS)
            } else {
                blocks
            };
            // With an empty coffer, the mint first, that wages may be
            // paid (D-172), and what makes what it mints of.
            let broke = reading.coffer.slots.first().is_some_and(|&coffer| {
                !links
                    .inside(coffer)
                    .into_iter()
                    .any(|thing| catalogue.is(thing, COIN))
            });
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
                    .find(|&&(number, takes)| number == at && spare >= takes)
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
            // A door built is a room, or one being dug or walled (D-191).
            let short_of_rooms = rooms
                .len()
                .max(doors.len())
                .saturating_add(count(DOOR_MARK))
                < grown;
            let to_build = mint.filter(|_| broke).or_else(|| {
                if short_of_rooms {
                    wanted_aloud(&missing, spare, &recipes, &aloud)
                } else {
                    wanted_most(&missing, spare, &recipes, &wants)
                }
            });
            // The rock round the rooms there are and round those marked,
            // kept (D-168).
            let mut kept_rock: BTreeSet<Spot> = BTreeSet::new();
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
                kept_rock.extend(square(room_middle(at, into), 2).filter(|&tile| tile != at));
            }
            let survey = Survey {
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
                kept: kept_rock,
                short_of_rooms,
                marked: kept.iter().map(|&&(_, _, at)| at).collect(),
                sites: kept
                    .iter()
                    .filter(|(_, mark, _)| mark.kind == SITE_MARK)
                    .map(|&&(_, _, at)| at)
                    .collect(),
                to_dig: count(DIG_MARK),
                short_of_beds: all_beds.saturating_add(count(BED_MARK)) < living.len(),
                table: table.unwrap_or((0, 0, 0)),
                to_build,
                blocks,
                opening: None,
                piled: count(PILE_MARK) > 0,
                parched: low && count(WELL_MARK) == 0,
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
                air,
                solid,
                beds,
                stairs: stairs.clone(),
                stalls: reading
                    .market
                    .slots
                    .iter()
                    .filter_map(|&slot| place_of(slot))
                    .collect(),
                watered: pools.iter().map(|&(_, _, z)| z).collect(),
            };
            (survey, commands)
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        let Some(PlanWrites { plan: plans, .. }) = PlanWrites::of(kernel) else {
            return Err(1);
        };
        for (_, words) in plans.entries() {
            let mut plan = Plan::read(words);
            // A new stair opens a level to dig.
            let stair_count = u32::try_from(stairs.len()).unwrap_or(u32::MAX);
            if stair_count != plan.stairs {
                (plan.open, plan.stairs) = (false, stair_count);
            }
            plan.active = active;
            if active && drafting {
                plan.progress = plan.progress.saturating_add(1);
            }
            // It looks again now and then, and when a spell of drafting is
            // done: it wants drafting while a step would change the plan.
            let done = plan.progress >= DRAFT_WORK;
            if !(done || tick.is_multiple_of(LOOK_EVERY)) {
                plan.write(words);
                continue;
            }
            let (mut survey, rubbed_out) = survey_now();
            commands.extend(rubbed_out);
            survey.opening = plan.open.then_some(plan.toward);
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

#[cfg(test)]
mod tests {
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
            crate::trades::bit(roles::COOK),
            crate::trades::bit(roles::MASON),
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
    fn survey(open: &[(i32, i32)], ore: &[(i32, i32)]) -> Survey {
        let rock = (0..7)
            .flat_map(|y| (0..9).map(move |x| (x, y, 0)))
            .filter(|&(x, y, _)| !open.contains(&(x, y)))
            .collect();
        Survey {
            width: 9,
            height: 7,
            rock,
            ore: ore.iter().map(|&(x, y)| (x, y, 0)).collect(),
            air: BTreeSet::new(),
            solid: BTreeSet::new(),
            doorways: BTreeSet::new(),
            stairs: BTreeSet::new(),
            stalls: BTreeSet::new(),
            watered: BTreeSet::from([0]),
            marked: BTreeSet::new(),
            sites: BTreeSet::new(),
            to_dig: 0,
            beds: Vec::new(),
            short_of_beds: false,
            table: (1, 1, 0),
            to_build: None,
            blocks: 10,
            opening: None,
            piled: true,
            parched: false,
            well_blocks: 4,
            wall_blocks: 1,
            door_blocks: 2,
            doors: BTreeSet::new(),
            kept: BTreeSet::new(),
            short_of_rooms: false,
        }
    }

    #[test]
    fn with_no_rock_to_dig_one_the_plan_builds_a_bedroom_walled_round() {
        // Open ground, 11 by 9, the anchor at (1, 1).
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = BTreeSet::new();
        // The drafting table, solid, at the anchor.
        plan.solid = BTreeSet::from([(1, 1, 0)]);
        plan.short_of_rooms = true;
        plan.to_dig = DIG_LOW;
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
        plan.rock = BTreeSet::new();
        assert!(plan.joined_round(&square((5, 4, 0), 2).collect()));
    }

    #[test]
    fn a_room_built_on_open_ground_shuts_no_pool_or_pocket_away() {
        // Open ground, 11 by 9, a room five by five round (5, 4).
        let mut plan = survey(&[], &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = BTreeSet::new();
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
        assert!(!plan.joined_round(&room));
        // With a side of the pool left open, it is reached still.
        plan.marked.remove(&(2, 3, 0));
        assert!(plan.joined_round(&room));
    }

    #[test]
    fn a_bedrooms_door_opens_onto_floor_that_stays_floor() {
        // Open ground, 11 by 9, the drafting table at (1, 1): the bedroom
        // round (4, 3) has its door on its left, at (2, 3).
        let mut plan = survey(&HALL, &[]);
        (plan.width, plan.height) = (11, 9);
        plan.rock = BTreeSet::new();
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
        plan.rock = BTreeSet::new();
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
        plan.to_dig = DIG_LOW;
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
        plan.to_dig = DIG_LOW;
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
    fn with_rock_still_marked_the_plan_waits_before_opening_a_way() {
        let mut plan = survey(&HALL, &[]);
        plan.to_dig = 2;
        plan.marked.insert((2, 2, 0));
        assert_eq!(plan.next(), REST);
        assert_eq!(survey(&HALL, &[(3, 3)]).next(), digs(&[(3, 2), (3, 3)]));
        let mut busy = survey(&HALL, &[(3, 3)]);
        busy.to_dig = DIG_LOW;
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
    fn with_its_pools_low_the_plan_marks_a_well_by_the_table_once_it_has_the_blocks() {
        let mut plan = survey(&HALL, &[(3, 3)]);
        plan.parched = true;
        // The free tile nearest the table that cuts no way off: here, with
        // nothing solid at it, the table's own.
        assert_eq!(plan.next(), Step::Marks(vec![(WELL_MARK, 0, (1, 1, 0))]));
        // Short of the blocks: ore first, as ever.
        plan.blocks = plan.well_blocks - 1;
        assert_eq!(plan.next(), digs(&[(3, 2), (3, 3)]));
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
        // A hall five by three, the table against its south wall: the
        // site goes against the wall beside it, where the floor round it
        // stays joined.
        let hall: Vec<(i32, i32)> = (1..=3).flat_map(|y| (1..=5).map(move |x| (x, y))).collect();
        let mut plan = survey(&hall, &[]);
        plan.to_build = Some(HEARTH);
        plan.table = (3, 3, 0);
        plan.solid.insert((3, 3, 0));
        assert_eq!(
            plan.next(),
            Step::Marks(vec![(SITE_MARK, HEARTH, (2, 3, 0))])
        );
        // Rock beside a site not yet built is never marked to dig.
        plan.sites.insert((2, 3, 0));
        assert!(!plan.unmarked_rock((2, 4, 0)));
        assert!(plan.unmarked_rock((4, 4, 0)));
    }
}
