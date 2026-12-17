//! Finding the way across ground of any size and depth (D-87).
//!
//! The ground is charted in tiers. A chunk's gates (see [`crate::nav`])
//! that its hops join make its regions, tier 1; at each tier above, an
//! area four times as wide, as long and as deep as the tier below's is
//! charted from those areas' regions, which the ways between them join
//! into its own. Each region has a tile that stands for it and the ways
//! out of its area from it.
//!
//! A plan climbs the tiers until the walker and its goal share a
//! region, or searches the regions of the highest tier for the way to
//! the goal's, and then comes down again: at each tier it searches only
//! the regions within the first two of the way above it, for the way
//! into the second. Below the first tier, it searches the gates of the
//! walker's region for one in the next region, and that gate is where
//! the walker heads. So what a plan searches does not grow with the
//! size or depth of the world, only with the size of its areas.
//!
//! The atlas charts what a plan needs as it needs it and keeps it; what
//! changed ground touches is charted again when next needed.

use crate::nav::{estimate, gates, hops, reach};
use crate::terrain::{Gait, SIDE, Spot, Terrain, chunk_of};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The highest tier of regions.
pub const TIERS: u8 = 4;

/// How many of one tier's areas make the next's along each axis.
const FAN: i32 = 4;

/// How many of its next gates a walker looks along for one it can walk
/// straight to.
const AHEAD: usize = 4;

/// A region: its tier, the area it is in, and its number there.
pub type Region = (u8, Spot, u16);

/// A way out of an area: from a gate, across to one outside, and what
/// the step costs.
type Exit = (Spot, Spot, u32);

/// An area charted: which region each of what it is made of belongs
/// to, and for each region the tile that stands for it and its ways
/// out of the area.
#[derive(Clone, Debug)]
struct Area<K> {
    part: BTreeMap<K, u16>,
    reps: Vec<Spot>,
    exits: Vec<Vec<Exit>>,
}

/// A chunk charted: its gates' hops, and its regions.
#[derive(Clone, Debug)]
struct Charted {
    hops: BTreeMap<Spot, Vec<(Spot, u32)>>,
    area: Area<Spot>,
}

/// What a search looks for.
enum Goal {
    /// One of these regions.
    Among(Vec<Region>),
    /// A region within this one of the tier above.
    Into(Region),
}

/// How many of one tier's areas, along each axis, make one of `tier`.
fn scale(tier: u8) -> i32 {
    FAN.saturating_pow(u32::from(tier.saturating_sub(1)))
}

/// The area of `tier` the chunk `chunk` is in.
fn area_of(tier: u8, (cx, cy, z): Spot) -> Spot {
    let scale = scale(tier);
    (
        cx.div_euclid(scale),
        cy.div_euclid(scale),
        z.div_euclid(scale),
    )
}

/// The tile in the middle of an area of `tier`.
fn middle(tier: u8, (ax, ay, az): Spot) -> Spot {
    let scale = scale(tier);
    let tiles = scale.saturating_mul(SIDE);
    let across = |at: i32| at.saturating_mul(tiles).saturating_add(tiles / 2);
    (
        across(ax),
        across(ay),
        az.saturating_mul(scale).saturating_add(scale / 2),
    )
}

/// The groups `count` things fall into when each pair in `links` is
/// joined, numbered in order of their first thing.
fn groups(count: usize, links: impl IntoIterator<Item = (usize, usize)>) -> Vec<u16> {
    let mut parent: Vec<usize> = (0..count).collect();
    let root = |parent: &mut Vec<usize>, mut at: usize| {
        while let Some(&up) = parent.get(at).filter(|&&up| up != at) {
            at = up;
        }
        at
    };
    for (a, b) in links {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        parent[a.max(b)] = a.min(b);
    }
    let mut numbers: BTreeMap<usize, u16> = BTreeMap::new();
    (0..count)
        .map(|at| {
            let root = root(&mut parent, at);
            let next = u16::try_from(numbers.len()).unwrap_or(u16::MAX);
            *numbers.entry(root).or_insert(next)
        })
        .collect()
}

/// An area made of `members`, grouped into regions by `group`, each
/// member with the tile that stands for it and its ways out; ways that
/// stay `inside` are left out. A region is stood for by the tile of its
/// members nearest `middle`.
fn area<K: Ord + Copy>(
    members: &[(K, Spot, Vec<Exit>)],
    group: &[u16],
    middle: Spot,
    inside: impl Fn(Spot) -> bool,
) -> Area<K> {
    let count = group
        .iter()
        .map(|&g| usize::from(g).saturating_add(1))
        .max();
    let mut reps: Vec<Option<Spot>> = vec![None; count.unwrap_or(0)];
    let mut exits: Vec<Vec<Exit>> = vec![Vec::new(); reps.len()];
    let mut part = BTreeMap::new();
    for ((key, rep, out), &g) in members.iter().zip(group) {
        part.insert(*key, g);
        let index = usize::from(g);
        let nearer =
            |known: Spot| (estimate(*rep, middle), *rep) < (estimate(known, middle), known);
        if reps[index].is_none_or(nearer) {
            reps[index] = Some(*rep);
        }
        exits[index].extend(out.iter().copied().filter(|&(_, to, _)| !inside(to)));
    }
    Area {
        part,
        reps: reps.into_iter().map(Option::unwrap_or_default).collect(),
        exits,
    }
}

/// What a plan needs of the ground round a walker and its ends: what
/// the walker reaches within its chunk, and the cost; and, unless it
/// reaches an end, what each end reaches within its own.
#[derive(Clone, Debug, Default)]
pub struct Near {
    here: BTreeMap<Spot, u32>,
    theirs: Vec<Vec<Spot>>,
}

/// The ground charted in tiers for one gait, as plans have needed it.
#[derive(Clone, Debug, Default)]
pub struct Atlas {
    /// How the bodies it is for move (D-88).
    gait: Gait,
    chunks: BTreeMap<Spot, Charted>,
    areas: BTreeMap<(u8, Spot), Area<Region>>,
    /// How many chunks have been charted, to see what the work costs.
    pub charted: u64,
    /// How many regions and gates searches have looked at.
    pub searched: u64,
}

impl Atlas {
    /// Nothing charted yet, for bodies that move by `gait`.
    #[must_use]
    pub fn new(gait: Gait) -> Self {
        Self {
            gait,
            ..Self::default()
        }
    }

    /// Forgets what the ground of the chunks `changed` touches: those
    /// chunks, those beside, above and below them, whose gates face
    /// them, and the areas of every tier they are in.
    pub fn forget(&mut self, changed: &BTreeSet<Spot>) {
        for &(x, y, z) in changed {
            let near = [
                (x, y, z),
                (x.saturating_add(1), y, z),
                (x.saturating_sub(1), y, z),
                (x, y.saturating_add(1), z),
                (x, y.saturating_sub(1), z),
                (x, y, z.saturating_add(1)),
                (x, y, z.saturating_sub(1)),
            ];
            for chunk in near {
                self.chunks.remove(&chunk);
                for tier in 2..=TIERS {
                    self.areas.remove(&(tier, area_of(tier, chunk)));
                }
            }
        }
    }

    fn chunk(&mut self, terrain: &Terrain, chunk: Spot) -> Option<&Charted> {
        terrain.version(chunk)?;
        if !self.chunks.contains_key(&chunk) {
            self.charted = self.charted.saturating_add(1);
            let gates = gates(terrain, chunk, self.gait);
            let all = hops(terrain, chunk, &gates, self.gait);
            let index: BTreeMap<Spot, usize> = gates
                .iter()
                .enumerate()
                .map(|(i, &gate)| (gate, i))
                .collect();
            let links = all
                .iter()
                .filter_map(|(from, to, _)| Some((*index.get(from)?, *index.get(to)?)));
            let group = groups(gates.len(), links);
            let mut by_gate: BTreeMap<Spot, Vec<(Spot, u32)>> = BTreeMap::new();
            for &(from, to, cost) in &all {
                by_gate.entry(from).or_default().push((to, cost));
            }
            let members: Vec<(Spot, Spot, Vec<Exit>)> = gates
                .iter()
                .map(|&gate| {
                    let out = by_gate.get(&gate).into_iter().flatten();
                    let out = out.map(|&(to, cost)| (gate, to, cost)).collect();
                    (gate, gate, out)
                })
                .collect();
            let area = area(&members, &group, middle(1, chunk), |to| {
                chunk_of(to) == chunk
            });
            self.chunks.insert(
                chunk,
                Charted {
                    hops: by_gate,
                    area,
                },
            );
        }
        self.chunks.get(&chunk)
    }

    /// Charts the area `at` of `tier`, two or higher, from its parts.
    fn chart(&mut self, terrain: &Terrain, tier: u8, at: Spot) -> Option<()> {
        if self.areas.contains_key(&(tier, at)) {
            return Some(());
        }
        let below = tier.saturating_sub(1);
        let mut members: Vec<(Region, Spot, Vec<Exit>)> = Vec::new();
        let corner = (
            at.0.saturating_mul(FAN),
            at.1.saturating_mul(FAN),
            at.2.saturating_mul(FAN),
        );
        for (i, j, l) in
            (0..FAN).flat_map(|i| (0..FAN).flat_map(move |j| (0..FAN).map(move |l| (i, j, l))))
        {
            let part = (
                corner.0.saturating_add(i),
                corner.1.saturating_add(j),
                corner.2.saturating_add(l),
            );
            let scale = scale(below);
            let low = (
                part.0.saturating_mul(scale),
                part.1.saturating_mul(scale),
                part.2.saturating_mul(scale),
            );
            let high = (
                low.0.saturating_add(scale.saturating_sub(1)),
                low.1.saturating_add(scale.saturating_sub(1)),
                low.2.saturating_add(scale.saturating_sub(1)),
            );
            if !terrain.holds(low, high) {
                continue;
            }
            // A part with no ground has no regions.
            let regions = if below == 1 {
                let area = self.chunk(terrain, part).map(|charted| &charted.area);
                area.map(|area| (area.reps.clone(), area.exits.clone()))
            } else {
                self.chart(terrain, below, part)?;
                let area = self.areas.get(&(below, part));
                area.map(|area| (area.reps.clone(), area.exits.clone()))
            };
            let (reps, exits) = regions.unwrap_or_default();
            for (index, (rep, out)) in reps.into_iter().zip(exits).enumerate() {
                let number = u16::try_from(index).unwrap_or(u16::MAX);
                members.push(((below, part, number), rep, out));
            }
        }
        let index: BTreeMap<Region, usize> = members
            .iter()
            .enumerate()
            .map(|(i, (region, _, _))| (*region, i))
            .collect();
        let inside = |to: Spot| area_of(tier, chunk_of(to)) == at;
        let mut links = Vec::new();
        for (i, (_, _, out)) in members.iter().enumerate() {
            for &(_, to, _) in out.iter().filter(|&&(_, to, _)| inside(to)) {
                let other = self.region_of(terrain, below, to);
                links.extend(other.and_then(|other| index.get(&other)).map(|&j| (i, j)));
            }
        }
        let group = groups(members.len(), links);
        let area = area(&members, &group, middle(tier, at), inside);
        self.areas.insert((tier, at), area);
        Some(())
    }

    /// The region of `tier` the gate `gate` is in; none if it is no gate.
    pub fn region_of(&mut self, terrain: &Terrain, tier: u8, gate: Spot) -> Option<Region> {
        let chunk = chunk_of(gate);
        if tier <= 1 {
            let number = *self.chunk(terrain, chunk)?.area.part.get(&gate)?;
            return Some((1, chunk, number));
        }
        let part = self.region_of(terrain, tier.saturating_sub(1), gate)?;
        let at = area_of(tier, chunk);
        self.chart(terrain, tier, at)?;
        let number = *self.areas.get(&(tier, at))?.part.get(&part)?;
        Some((tier, at, number))
    }

    /// A region's tile and its ways out, charted already.
    fn of(&self, (tier, at, number): Region) -> Option<(Spot, &[Exit])> {
        let index = usize::from(number);
        let (reps, exits) = if tier == 1 {
            let area = &self.chunks.get(&at)?.area;
            (&area.reps, &area.exits)
        } else {
            let area = self.areas.get(&(tier, at))?;
            (&area.reps, &area.exits)
        };
        Some((*reps.get(index)?, exits.get(index)?.as_slice()))
    }

    /// The way over the regions of `tier` from `start`, which the
    /// walker on `from` is in, to `goal`, through regions within those of
    /// `within`, a tier up, if any are named: A*, each way out costing
    /// what it takes to walk from the region's tile to it, across, and on
    /// to the next region's tile; out of the walker's own region, from
    /// where it stands (D-434). From its region's tile, one at the far
    /// side of it, the way out the other side looked long, and it went
    /// round.
    #[allow(clippy::too_many_arguments)]
    fn search(
        &mut self,
        terrain: &Terrain,
        tier: u8,
        start: Region,
        from: Spot,
        goal: &Goal,
        within: &[Region],
        aims: &[Spot],
    ) -> Option<Vec<Region>> {
        let guess = |at: Spot| aims.iter().map(|&aim| estimate(at, aim)).min().unwrap_or(0);
        let mut costs = BTreeMap::from([(start, 0u32)]);
        let mut came: BTreeMap<Region, Region> = BTreeMap::new();
        let mut open = BinaryHeap::from([Reverse((0u32, 0u32, start))]);
        while let Some(Reverse((_, cost, region))) = open.pop() {
            if costs.get(&region) != Some(&cost) {
                continue;
            }
            self.searched = self.searched.saturating_add(1);
            let (rep, exits) = self.of(region)?;
            let exits = exits.to_vec();
            // Out of the walker's own region from where it stands; out of
            // any other from the region's tile (D-434).
            let entry = if region == start { from } else { rep };
            let found = match goal {
                Goal::Among(goals) => goals.contains(&region),
                Goal::Into(above) => {
                    self.region_of(terrain, tier.saturating_add(1), rep) == Some(*above)
                }
            };
            if found {
                let mut way = vec![region];
                while let Some(&back) = came.get(way.last()?) {
                    way.push(back);
                }
                way.reverse();
                return Some(way);
            }
            for (gate, to, step) in exits {
                let Some(next) = self.region_of(terrain, tier, to) else {
                    continue;
                };
                let up = self.region_of(terrain, tier.saturating_add(1), to);
                if !within.is_empty() && !up.is_some_and(|up| within.contains(&up)) {
                    continue;
                }
                let (there, _) = self.of(next)?;
                let total = cost
                    .saturating_add(estimate(entry, gate))
                    .saturating_add(step)
                    .saturating_add(estimate(to, there));
                if costs.get(&next).is_none_or(|&known| total < known) {
                    costs.insert(next, total);
                    came.insert(next, region);
                    open.push(Reverse((total.saturating_add(guess(there)), total, next)));
                }
            }
        }
        None
    }

    /// The gates from `from` into the region `into` of the first tier,
    /// through `start`, the region `from` is in: A* over the gates of the
    /// two, from those `here` says `from` reaches.
    fn gates_toward(
        &mut self,
        terrain: &Terrain,
        from: Spot,
        here: &BTreeMap<Spot, u32>,
        start: Region,
        into: Region,
    ) -> Option<Vec<Spot>> {
        let (aim, _) = self.of(into)?;
        let mut costs: BTreeMap<Spot, u32> = BTreeMap::new();
        let mut came: BTreeMap<Spot, Spot> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        for (&gate, &cost) in here {
            if self.region_of(terrain, 1, gate) == Some(start) {
                costs.insert(gate, cost);
                came.insert(gate, from);
                open.push(Reverse((
                    cost.saturating_add(estimate(gate, aim)),
                    cost,
                    gate,
                )));
            }
        }
        while let Some(Reverse((_, cost, at))) = open.pop() {
            // Passed over when a cheaper way there was found since.
            let fresh = costs.get(&at) == Some(&cost);
            self.searched = self.searched.saturating_add(u64::from(fresh));
            if fresh && self.region_of(terrain, 1, at) == Some(into) {
                let mut way = vec![at];
                while let Some(&back) = came.get(way.last()?).filter(|&&back| back != from) {
                    way.push(back);
                }
                way.reverse();
                return Some(way);
            }
            let hops = self
                .chunk(terrain, chunk_of(at))?
                .hops
                .get(&at)
                .filter(|_| fresh)
                .cloned()
                .unwrap_or_default();
            for (next, step) in hops {
                let region = self.region_of(terrain, 1, next);
                if !region.is_some_and(|region| region == start || region == into) {
                    continue;
                }
                let total = cost.saturating_add(step);
                if costs.get(&next).is_none_or(|&known| total < known) {
                    costs.insert(next, total);
                    came.insert(next, at);
                    open.push(Reverse((
                        total.saturating_add(estimate(next, aim)),
                        total,
                        next,
                    )));
                }
            }
        }
        None
    }

    /// Where a walker on `from` should head next to reach the nearest of
    /// `ends`: an end it can walk to within its chunk, or the farthest
    /// of the next few gates of its way that it can walk straight to;
    /// none when no end can be reached.
    pub fn plan(&mut self, terrain: &Terrain, from: Spot, ends: &[Spot]) -> Option<Spot> {
        let near = self.near(terrain, from, ends);
        self.plan_near(terrain, from, ends, &near)
    }

    /// What a plan from `from` to `ends` needs of the ground round each:
    /// the ground alone, so it is worked out for many walkers at once,
    /// side by side, before they plan in turn (D-136).
    #[must_use]
    pub fn near(&self, terrain: &Terrain, from: Spot, ends: &[Spot]) -> Near {
        let inside = |chunk: Spot| move |at: Spot| chunk_of(at) == chunk;
        let here = reach(terrain, from, self.gait, inside(chunk_of(from)));
        // Theirs only when no end is near.
        let theirs = if ends.iter().any(|end| here.contains_key(end)) {
            Vec::new()
        } else {
            ends.iter()
                .map(|&end| reach(terrain, end, self.gait, inside(chunk_of(end))))
                .map(|reached| reached.into_keys().collect())
                .collect()
        };
        Near { here, theirs }
    }

    /// [`Self::plan`], with what [`Self::near`] worked out for it.
    pub fn plan_near(
        &mut self,
        terrain: &Terrain,
        from: Spot,
        ends: &[Spot],
        near: &Near,
    ) -> Option<Spot> {
        let here = &near.here;
        let nearest = ends
            .iter()
            .filter_map(|end| Some((*here.get(end)?, *end)))
            .min();
        if let Some((_, end)) = nearest {
            return Some(end);
        }
        // A gate the walker reaches, and those its goals reach.
        let mut start = None;
        for &gate in here.keys() {
            if start.is_none() && self.region_of(terrain, 1, gate).is_some() {
                start = Some(gate);
            }
        }
        let start = start?;
        let mut goals: Vec<Spot> = Vec::new();
        for &gate in near.theirs.iter().flatten() {
            if self.region_of(terrain, 1, gate).is_some() {
                goals.push(gate);
            }
        }
        let regions = |atlas: &mut Self, tier: u8| -> Vec<Region> {
            goals
                .iter()
                .filter_map(|&gate| atlas.region_of(terrain, tier, gate))
                .collect()
        };
        // Up the tiers until the walker and a goal share a region; or
        // across the highest.
        let mut top = None;
        for tier in 2..=TIERS {
            let mine = self.region_of(terrain, tier, start)?;
            if regions(self, tier).contains(&mine) {
                top = Some((tier, vec![mine]));
                break;
            }
        }
        let (mut tier, mut way) = match top {
            Some(found) => found,
            None => {
                let mine = self.region_of(terrain, TIERS, start)?;
                let goal = Goal::Among(regions(self, TIERS));
                (
                    TIERS,
                    self.search(terrain, TIERS, mine, from, &goal, &[], ends)?,
                )
            }
        };
        // Down again, each tier searching within the first two regions of
        // the way above it.
        while tier > 1 {
            tier = tier.saturating_sub(1);
            let within: Vec<Region> = way.iter().take(2).copied().collect();
            let (goal, aims) = match way.get(1) {
                Some(&next) => (Goal::Into(next), vec![self.of(next)?.0]),
                None => (Goal::Among(regions(self, tier)), ends.to_vec()),
            };
            let mine = self.region_of(terrain, tier, start)?;
            way = self.search(terrain, tier, mine, from, &goal, &within, &aims)?;
        }
        let gates = self.gates_toward(terrain, from, here, *way.first()?, *way.get(1)?)?;
        gates
            .iter()
            .take(AHEAD)
            .rev()
            .find(|&&gate| terrain.clear(from, gate, self.gait))
            .or(gates.first())
            .copied()
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::nav::tests::ground;
    use crate::terrain::{FLY, WALK};

    /// Where walking from `from` toward `ends` by plan after plan ends
    /// up, a tile at a time between waypoints, at most `legs` plans.
    fn follow(
        atlas: &mut Atlas,
        terrain: &Terrain,
        from: Spot,
        ends: &[Spot],
        legs: usize,
    ) -> Spot {
        let mut at = from;
        for _ in 0..legs {
            if ends.contains(&at) {
                break;
            }
            at = atlas.plan(terrain, at, ends).unwrap();
        }
        at
    }

    const MAZE: [&str; 20] = [
        "################################",
        "#..............#...............#",
        "#.############.#.#############.#",
        "#.#..........#.#.#...........#.#",
        "#.#.########.#.#.#.#########.#.#",
        "#.#.#......#.#...#.#.......#.#.#",
        "#.#.#.####.#.#####.#.#####.#.#.#",
        "#.#.#.#..#.#.......#.#...#.#.#.#",
        "#.#.#.#..#.#########.#...#.#.#.#",
        "#.#...#..#...........#...#...#.#",
        "#.#####..#############...#####.#",
        "#.......................#......#",
        "#######################.#.######",
        "#.....................#.#......#",
        "#.###################.#.######.#",
        "#.#.................#.#......#.#",
        "#.#.###############.#.######.#.#",
        "#...#...............#........#.#",
        "#####.########################.#",
        "################################",
    ];

    #[test]
    fn plans_lead_through_mazes_and_nowhere_when_walled_off() {
        let terrain = ground(&[&MAZE]);
        let mut atlas = Atlas::new(WALK);
        for (from, to) in [
            ((1, 1, 0), (30, 17, 0)),
            ((5, 17, 0), (14, 3, 0)),
            ((7, 7, 0), (24, 8, 0)),
        ] {
            assert_eq!(
                follow(&mut atlas, &terrain, from, &[to], 40),
                to,
                "{from:?}"
            );
        }
        assert_eq!(
            atlas.plan(&terrain, (1, 1, 0), &[(0, 0, 0)]),
            None,
            "into rock"
        );
        // No gate leads from a chunk straight into the one across its
        // corner.
        let gate_in = |atlas: &mut Atlas, chunk: Spot| {
            (0..16)
                .flat_map(|y| (0..16).map(move |x| (chunk.0 * 16 + x, chunk.1 * 16 + y, 0)))
                .find_map(|at| atlas.region_of(&terrain, 1, at))
                .unwrap()
        };
        let start = gate_in(&mut atlas, (0, 0, 0));
        let corner = gate_in(&mut atlas, (1, 1, 0));
        let here = reach(&terrain, (1, 1, 0), WALK, |at| chunk_of(at) == (0, 0, 0));
        assert_eq!(
            atlas.gates_toward(&terrain, (1, 1, 0), &here, start, corner),
            None
        );
        // Within its chunk, straight to the goal.
        assert_eq!(
            atlas.plan(&terrain, (1, 1, 0), &[(3, 1, 0)]),
            Some((3, 1, 0))
        );
    }

    #[test]
    fn plans_go_down_many_levels_by_stairs_far_apart() {
        // Sixteen levels of two chunks side by side, a corridor along row
        // 1; the stairs down are at the east end on even levels and the
        // west end on odd ones, so every level must be crossed.
        let east = [
            "################################",
            "#.............................>#",
            "################################",
        ];
        let west = [
            "################################",
            "#>.............................#",
            "################################",
        ];
        let levels: Vec<&[&str]> = (0..16)
            .map(|z| if z % 2 == 0 { &east[..] } else { &west[..] })
            .collect();
        let terrain = ground(&levels);
        let mut atlas = Atlas::new(WALK);
        let goal = (15, 1, 15);
        assert_eq!(follow(&mut atlas, &terrain, (2, 1, 0), &[goal], 200), goal);
        // Each plan searched little: the charting is done once.
        let charted = atlas.charted;
        assert_eq!(charted, 32);
        let before = atlas.searched;
        atlas.plan(&terrain, (2, 1, 0), &[goal]);
        assert!(atlas.searched - before < 200, "{}", atlas.searched - before);
        assert_eq!(atlas.charted, charted, "nothing charted again");
    }

    #[test]
    fn changed_ground_is_charted_again_and_only_near_the_change() {
        let room = [
            "################################",
            "#..............................#",
            "################################",
        ];
        let terrain = ground(&[&room]);
        let mut atlas = Atlas::new(WALK);
        assert_eq!(
            follow(&mut atlas, &terrain, (1, 1, 0), &[(30, 1, 0)], 10),
            (30, 1, 0)
        );
        assert_eq!(atlas.charted, 2);
        atlas.forget(&BTreeSet::from([(1, 0, 0)]));
        assert_eq!(
            follow(&mut atlas, &terrain, (1, 1, 0), &[(30, 1, 0)], 10),
            (30, 1, 0)
        );
        assert_eq!(atlas.charted, 4, "both, for they are side by side");
        atlas.forget(&BTreeSet::from([(9, 9, 9)]));
        atlas.plan(&terrain, (1, 1, 0), &[(30, 1, 0)]);
        assert_eq!(atlas.charted, 4, "far off: nothing forgotten");
        assert_eq!(groups(3, [(2, 0)]), vec![0, 1, 0]);
    }

    #[test]
    fn what_a_plan_searches_does_not_grow_with_the_depth_of_the_world() {
        // Sixty-four levels of 64 by 64 tiles, walls across each with a
        // gap at alternate ends, and one stair down at alternate corners.
        let level = |z: usize| -> Vec<String> {
            (0..64)
                .map(|y| {
                    (0..64)
                        .map(|x| {
                            let edge = x == 0 || y == 0 || x == 63 || y == 63;
                            let wall = y % 8 == 4
                                && if (y / 8 + z).is_multiple_of(2) {
                                    x < 56
                                } else {
                                    x > 7
                                };
                            let stair = (x, y)
                                == if z.is_multiple_of(2) {
                                    (61, 61)
                                } else {
                                    (2, 61)
                                };
                            match (edge || wall, stair) {
                                (true, _) => '#',
                                (_, true) => '>',
                                _ => '.',
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let levels: Vec<Vec<String>> = (0..64).map(level).collect();
        let rows: Vec<Vec<&str>> = levels
            .iter()
            .map(|rows| rows.iter().map(String::as_str).collect())
            .collect();
        let refs: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let terrain = ground(&refs);
        let mut atlas = Atlas::new(WALK);
        let goal = (32, 32, 63);
        let mut at = (2, 2, 0);
        let mut most = 0;
        let mut plans = 0;
        while at != goal && plans < 2000 {
            let before = atlas.searched;
            at = atlas.plan(&terrain, at, &[goal]).unwrap();
            most = most.max(atlas.searched - before);
            plans += 1;
        }
        assert_eq!(at, goal);
        // No chunk charted twice, and no plan searching more than a few
        // hundred regions and gates, though the way crosses every level.
        assert!(atlas.charted <= 64 * 16, "{}", atlas.charted);
        assert!(most < 300, "{most} at most in a plan");
    }

    #[test]
    fn wings_cross_a_chasm_feet_cannot_and_fly_down_into_it() {
        let top = [
            "################################",
            "#.............~~...............#",
            "################################",
        ];
        let floor = [
            "################################",
            "#..............................#",
            "################################",
        ];
        let terrain = ground(&[&top, &floor]);
        let mut walking = Atlas::new(WALK);
        assert_eq!(
            walking.plan(&terrain, (1, 1, 0), &[(30, 1, 0)]),
            None,
            "no way round"
        );
        let mut flying = Atlas::new(FLY);
        assert_eq!(
            follow(&mut flying, &terrain, (1, 1, 0), &[(30, 1, 0)], 20),
            (30, 1, 0)
        );
        assert_eq!(
            follow(&mut flying, &terrain, (1, 1, 0), &[(5, 1, 1)], 20),
            (5, 1, 1)
        );
        // And back up the way it came down.
        assert_eq!(
            follow(&mut flying, &terrain, (5, 1, 1), &[(28, 1, 0)], 20),
            (28, 1, 0)
        );
    }

    #[test]
    fn fliers_cross_a_deep_sky_searching_little() {
        // Sixteen levels of 64 by 64 tiles of sky, walled round, with
        // islands of rock floating in it, over a floor at the bottom.
        let level = |z: usize| -> Vec<String> {
            (0..64)
                .map(|y| {
                    (0..64)
                        .map(|x| {
                            let edge = x == 0 || y == 0 || x == 63 || y == 63;
                            let island =
                                (x / 8 + y / 8 + z).is_multiple_of(5) && x % 8 > 2 && y % 8 > 2;
                            match (edge || island, z == 15) {
                                (true, _) => '#',
                                (_, true) => '.',
                                _ => '~',
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let levels: Vec<Vec<String>> = (0..16).map(level).collect();
        let rows: Vec<Vec<&str>> = levels
            .iter()
            .map(|rows| rows.iter().map(String::as_str).collect())
            .collect();
        let refs: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        let terrain = ground(&refs);
        let mut atlas = Atlas::new(FLY);
        let mut most = 0;
        for (from, goal) in [
            ((2, 2, 0), (60, 60, 15)),
            ((60, 2, 15), (2, 60, 0)),
            ((30, 30, 7), (2, 2, 0)),
        ] {
            let mut at = from;
            let mut plans = 0;
            while at != goal && plans < 500 {
                let before = atlas.searched;
                at = atlas.plan(&terrain, at, &[goal]).unwrap();
                most = most.max(atlas.searched - before);
                plans += 1;
            }
            assert_eq!(at, goal, "from {from:?}");
        }
        assert!(atlas.charted <= 16 * 16, "{}", atlas.charted);
        assert!(most < 300, "{most} at most in a plan");
    }

    #[test]
    fn a_walker_goes_the_short_way_though_its_regions_tile_lies_the_other_way() {
        // D-434: a room with a door north and one east, its region's tile
        // the east one, nearer its middle. Out of the room from that tile,
        // the north door looked the longer way, and a walker by it went
        // out east and round; from where it stands, it goes north.
        let map: &[&str] = &[
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "................................................",
            "#################.##############................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################...............................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "#################..............#................",
            "################################................",
        ];
        let terrain = ground(&[map]);
        let mut atlas = Atlas::new(WALK);
        let (from, end) = ((18, 18, 0), (2, 2, 0));
        let (mut at, mut walked, mut east) = (from, 0, 0);
        for _ in 0..40 {
            if at == end {
                break;
            }
            let next = atlas.plan(&terrain, at, &[end]).unwrap();
            walked += estimate(at, next);
            east = east.max(next.0);
            at = next;
        }
        assert_eq!(at, end);
        assert!(east < 31, "went out east to {east}");
        assert!(
            walked < estimate(from, end) * 3 / 2,
            "{walked} for {}",
            estimate(from, end)
        );
    }
}
