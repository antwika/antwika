//! Finding the way across large ground of many levels (D-85).
//!
//! The ground is charted chunk by chunk: each chunk's gates, the middle
//! tile of every open stretch of its edge and every stair in it, and its
//! hops, what it costs to walk from each of its gates to the others
//! inside it and across into the next chunk or down a stair. A long way
//! is planned over gates and hops only, with A* and a heuristic that
//! never overestimates; a walker then needs only its next gate, which it
//! walks to in a straight line when nothing is in the way, searching the
//! tiles near it only when something is. One search back from a goal
//! serves every walker going there.
//!
//! Gates and hops are named by their tiles, so a chunk charted again
//! replaces its own without touching anyone's names for the others.

use crate::terrain::{DIAGONAL, SIDE, STRAIGHT, Spot, Terrain, chunk_of};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// The four sides of a chunk: the step across each, and the tiles along
/// it from its first corner.
const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// The least a way from `from` to `to` can cost: the octile distance,
/// and a straight step for each level between.
#[must_use]
pub fn estimate(from: Spot, to: Spot) -> u32 {
    let dx = from.0.abs_diff(to.0);
    let dy = from.1.abs_diff(to.1);
    let dz = from.2.abs_diff(to.2);
    let (long, short) = (dx.max(dy), dx.min(dy));
    long.saturating_sub(short)
        .saturating_mul(STRAIGHT)
        .saturating_add(short.saturating_mul(DIAGONAL))
        .saturating_add(dz.saturating_mul(STRAIGHT))
}

/// Whether `at` is in the chunk `chunk`.
fn within(chunk: Spot) -> impl Fn(Spot) -> bool {
    move |at| chunk_of(at) == chunk
}

/// What it costs to walk from `from` to every tile `area` holds that can
/// be reached without leaving it: Dijkstra over open tiles.
#[must_use]
pub fn reach(terrain: &Terrain, from: Spot, area: impl Fn(Spot) -> bool) -> BTreeMap<Spot, u32> {
    let mut costs = BTreeMap::from([(from, 0u32)]);
    let mut open = BinaryHeap::from([Reverse((0u32, from))]);
    while let Some(Reverse((cost, at))) = open.pop() {
        // Passed over when a cheaper way there was found since.
        let fresh = costs.get(&at) == Some(&cost);
        for (next, step) in fresh.then(|| terrain.steps(at)).into_iter().flatten() {
            let total = cost.saturating_add(step);
            if area(next) && costs.get(&next).is_none_or(|&best| total < best) {
                costs.insert(next, total);
                open.push(Reverse((total, next)));
            }
        }
    }
    costs
}

/// A chunk's gates: the middle of each open stretch of its edge that
/// faces open ground in the next chunk, and every stair and stair foot.
#[must_use]
pub fn gates(terrain: &Terrain, chunk: Spot) -> Vec<Spot> {
    let (cx, cy, z) = chunk;
    let (left, top) = (cx.saturating_mul(SIDE), cy.saturating_mul(SIDE));
    let last = SIDE.saturating_sub(1);
    let mut gates = Vec::new();
    for (dx, dy) in SIDES {
        // The tiles along this side, and the one across from each.
        let along: Vec<(Spot, Spot)> = (0..SIDE)
            .map(|i| {
                let (x, y) = match (dx, dy) {
                    (0, -1) => (i, 0),
                    (1, 0) => (last, i),
                    (0, 1) => (i, last),
                    _ => (0, i),
                };
                let at = (left.saturating_add(x), top.saturating_add(y), z);
                (at, (at.0.saturating_add(dx), at.1.saturating_add(dy), z))
            })
            .collect();
        let mut run: Vec<Spot> = Vec::new();
        for (at, across) in along {
            if terrain.open(at) && terrain.open(across) {
                run.push(at);
            } else {
                gates.extend(run.get(run.len() / 2).copied());
                run.clear();
            }
        }
        gates.extend(run.get(run.len() / 2).copied());
    }
    gates.extend(
        terrain
            .things_in(chunk)
            .into_iter()
            .filter(|&at| terrain.open(at)),
    );
    // A stair's foot is a gate below it.
    gates.extend(
        terrain
            .things_in((cx, cy, z.saturating_sub(1)))
            .into_iter()
            .map(|(x, y, _)| (x, y, z))
            .filter(|&at| terrain.steps(at).iter().any(|&(to, _)| to.2 != z)),
    );
    gates.sort_unstable();
    gates.dedup();
    gates
}

/// A chunk's hops: from each of its gates to the others it can reach
/// inside the chunk, what that costs, and a step across into the next
/// chunk or up or down a stair where the gate is on the edge or a stair.
#[must_use]
pub fn hops(terrain: &Terrain, chunk: Spot, gates: &[Spot]) -> Vec<(Spot, Spot, u32)> {
    let mut hops = Vec::new();
    for &gate in gates {
        let costs = reach(terrain, gate, within(chunk));
        hops.extend(
            gates
                .iter()
                .filter(|&&other| other != gate)
                .filter_map(|&other| Some((gate, other, *costs.get(&other)?))),
        );
        hops.extend(
            terrain
                .steps(gate)
                .into_iter()
                .filter(|&(to, cost)| chunk_of(to) != chunk && (cost == STRAIGHT))
                .map(|(to, cost)| (gate, to, cost)),
        );
    }
    hops
}

/// The charted ground: every gate and where its hops go.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    hops: BTreeMap<Spot, Vec<(Spot, u32)>>,
}

impl Chart {
    /// The chart of `hops`, as `(from, to, cost)`.
    #[must_use]
    pub fn new(hops: impl IntoIterator<Item = (Spot, Spot, u32)>) -> Self {
        let mut chart = Self::default();
        for (from, to, cost) in hops {
            chart.hops.entry(from).or_default().push((to, cost));
        }
        chart
            .hops
            .values_mut()
            .for_each(|hops| hops.sort_unstable());
        chart
    }

    fn from(&self, gate: Spot) -> &[(Spot, u32)] {
        self.hops.get(&gate).map_or(&[], Vec::as_slice)
    }

    /// What it costs to get from every gate to the nearest of `goals`:
    /// one search back from them, for every walker going there. Hops cost
    /// the same both ways, so the search follows them backwards.
    #[must_use]
    pub fn flow(&self, terrain: &Terrain, goals: &[Spot]) -> BTreeMap<Spot, u32> {
        let mut back: BTreeMap<Spot, Vec<(Spot, u32)>> = BTreeMap::new();
        for (&from, hops) in &self.hops {
            for &(to, cost) in hops {
                back.entry(to).or_default().push((from, cost));
            }
        }
        let mut costs: BTreeMap<Spot, u32> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        // The goals' own chunks: their gates, at what it costs to walk
        // from them to the goal.
        for &goal in goals {
            for (gate, cost) in reach(terrain, goal, within(chunk_of(goal))) {
                if self.hops.contains_key(&gate) && costs.get(&gate).is_none_or(|&best| cost < best)
                {
                    costs.insert(gate, cost);
                    open.push(Reverse((cost, gate)));
                }
            }
        }
        while let Some(Reverse((cost, at))) = open.pop() {
            let fresh = costs.get(&at) == Some(&cost);
            let back = back.get(&at).filter(|_| fresh);
            for &(previous, step) in back.map_or(&[][..], Vec::as_slice) {
                let total = cost.saturating_add(step);
                if costs.get(&previous).is_none_or(|&best| total < best) {
                    costs.insert(previous, total);
                    open.push(Reverse((total, previous)));
                }
            }
        }
        costs
    }

    /// Where a walker on `from` should head first to reach the nearest
    /// of `goals`: a goal it can walk to inside its own chunk, or the
    /// gate of its chunk from which the way, by `flow`, costs least.
    #[must_use]
    pub fn next(
        &self,
        terrain: &Terrain,
        from: Spot,
        goals: &[Spot],
        flow: &BTreeMap<Spot, u32>,
    ) -> Option<Spot> {
        let here = reach(terrain, from, within(chunk_of(from)));
        let direct = goals
            .iter()
            .filter_map(|goal| Some((*here.get(goal)?, *goal)))
            .min();
        // Another gate of this chunk, or, from a gate, one of its hops:
        // each is strictly nearer the goal by the flow, so a walker that
        // keeps taking the cheapest never goes round in circles.
        let through = here
            .iter()
            .filter(|&(&gate, _)| gate != from)
            .filter_map(|(&gate, &cost)| Some((cost.saturating_add(*flow.get(&gate)?), gate)))
            .min();
        let onward = self
            .from(from)
            .iter()
            .filter_map(|&(to, cost)| Some((cost.saturating_add(*flow.get(&to)?), to)))
            .min();
        [direct, through, onward]
            .into_iter()
            .flatten()
            .min()
            .map(|(_, at)| at)
    }

    /// The way from `from` to the nearest of `goals`, as the gates it
    /// passes and the goal: A* over gates and hops, from the gates `from`
    /// reaches in its chunk to the gates that reach a goal in theirs.
    #[must_use]
    pub fn plan(&self, terrain: &Terrain, from: Spot, goals: &[Spot]) -> Option<Vec<Spot>> {
        // What each gate near a goal still costs to the goal.
        let mut last_leg: BTreeMap<Spot, (u32, Spot)> = BTreeMap::new();
        for &goal in goals {
            for (gate, cost) in reach(terrain, goal, within(chunk_of(goal))) {
                if gate == from || self.hops.contains_key(&gate) {
                    let leg = last_leg.entry(gate).or_insert((cost, goal));
                    *leg = (*leg).min((cost, goal));
                }
            }
        }
        let guess = |at: Spot| {
            goals
                .iter()
                .map(|&goal| estimate(at, goal))
                .min()
                .unwrap_or(0)
        };
        let mut came: BTreeMap<Spot, Spot> = BTreeMap::new();
        let mut costs: BTreeMap<Spot, u32> = BTreeMap::new();
        let mut open = BinaryHeap::new();
        // From `from` to the gates of its chunk, and to a goal in it.
        for (gate, cost) in reach(terrain, from, within(chunk_of(from))) {
            if gate == from || self.hops.contains_key(&gate) || last_leg.contains_key(&gate) {
                costs.insert(gate, cost);
                came.insert(gate, from);
                open.push(Reverse((cost.saturating_add(guess(gate)), cost, gate)));
            }
        }
        let mut best: Option<(u32, Spot)> = None;
        while let Some(Reverse((_, cost, at))) = open.pop() {
            if best.is_some_and(|(total, _)| total <= cost) {
                break;
            }
            let fresh = costs.get(&at) == Some(&cost);
            if let Some(&(leg, _)) = last_leg.get(&at).filter(|_| fresh) {
                let found = (cost.saturating_add(leg), at);
                best = Some(best.map_or(found, |known| known.min(found)));
            }
            for &(next, step) in self.from(at).iter().filter(|_| fresh) {
                let total = cost.saturating_add(step);
                if costs.get(&next).is_none_or(|&known| total < known) {
                    costs.insert(next, total);
                    came.insert(next, at);
                    open.push(Reverse((total.saturating_add(guess(next)), total, next)));
                }
            }
        }
        let (_, end) = best?;
        let mut way = vec![last_leg.get(&end).map_or(end, |&(_, goal)| goal)];
        let mut at = end;
        while at != from {
            way.push(at);
            at = *came.get(&at)?;
        }
        way.reverse();
        // The goal itself may be the last gate.
        way.dedup();
        Some(way)
    }
}

/// The first step from `from` toward `to`: along the straight line when
/// it is clear, otherwise the first step of the cheapest way to it that
/// keeps within `slack` tiles of the box round the two; none when there
/// is no such way.
#[must_use]
pub fn step(terrain: &Terrain, from: Spot, to: Spot, slack: i32) -> Option<Spot> {
    if from == to {
        return None;
    }
    if terrain.clear(from, to) {
        return terrain
            .steps(from)
            .into_iter()
            .map(|(spot, _)| spot)
            .filter(|&spot| spot.2 == to.2)
            .min_by_key(|&spot| (estimate(spot, to), spot));
    }
    let (low_x, high_x) = (
        from.0.min(to.0).saturating_sub(slack),
        from.0.max(to.0).saturating_add(slack),
    );
    let (low_y, high_y) = (
        from.1.min(to.1).saturating_sub(slack),
        from.1.max(to.1).saturating_add(slack),
    );
    let (low_z, high_z) = (from.2.min(to.2), from.2.max(to.2));
    let near = |at: Spot| {
        (low_x..=high_x).contains(&at.0)
            && (low_y..=high_y).contains(&at.1)
            && (low_z..=high_z).contains(&at.2)
    };
    // A* back from `to`, so that the step from `from` comes out first.
    let mut costs = BTreeMap::from([(to, 0u32)]);
    let mut open = BinaryHeap::from([Reverse((estimate(to, from), 0u32, to))]);
    while let Some(Reverse((_, cost, at))) = open.pop() {
        if costs.get(&at).is_some_and(|&known| known < cost) {
            continue;
        }
        if terrain.steps(at).iter().any(|&(spot, _)| spot == from) {
            return Some(at);
        }
        for (next, step) in terrain.steps(at) {
            let total = cost.saturating_add(step);
            if near(next) && costs.get(&next).is_none_or(|&known| total < known) {
                costs.insert(next, total);
                open.push(Reverse((
                    total.saturating_add(estimate(next, from)),
                    total,
                    next,
                )));
            }
        }
    }
    None
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::{Chunk, Size, Tile};
    use antwika_domain::storage::SparseSet;

    /// Ground from rows of `#` rock and `.` open, cut into chunks of
    /// sixteen; `>` marks a stair down to the same tile on the next map.
    pub(crate) fn ground(levels: &[&[&str]]) -> Terrain {
        let mut chunks: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        let mut stairs = Vec::new();
        for (z, rows) in levels.iter().enumerate() {
            let z = z as i32;
            let (w, h) = (rows[0].len() as i32, rows.len() as i32);
            for cy in 0..(h + 15) / 16 {
                for cx in 0..(w + 15) / 16 {
                    chunks.insert((cx, cy, z), [0xffff; 16]);
                }
            }
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    let at = (x as i32, y as i32, z);
                    if c != '#' {
                        let rows = chunks.get_mut(&chunk_of(at)).unwrap();
                        rows[y % 16] &= !(1 << (x % 16));
                    }
                    if c == '>' {
                        stairs.push(at);
                    }
                }
            }
        }
        let words: Vec<(u32, Vec<u32>)> = chunks
            .iter()
            .enumerate()
            .map(|(i, (&(cx, cy, z), rows))| {
                let mut words = Chunk {
                    cx,
                    cy,
                    z,
                    ..Chunk::default()
                }
                .to_words();
                words[4..20].copy_from_slice(rows);
                (i as u32, words)
            })
            .collect();
        let column = |size, values: &[(u32, Vec<u32>)]| {
            SparseSet::from_parts(
                size,
                values.iter().map(|(slot, _)| *slot).collect(),
                values.iter().flat_map(|(_, value)| value.clone()).collect(),
            )
            .unwrap()
        };
        let tiles: Vec<(u32, Vec<u32>)> = stairs
            .iter()
            .enumerate()
            .map(|(i, &(x, y, z))| (1000 + i as u32, Tile { x, y, z }.to_words()))
            .collect();
        let stair_slots: Vec<u32> = tiles.iter().map(|(slot, _)| *slot).collect();
        Terrain::new(
            column(Chunk::WORDS as u32, &words).view(),
            &[],
            column(Tile::WORDS as u32, &tiles).view(),
            column(Size::WORDS as u32, &[]).view(),
            &stair_slots,
            (0, 0),
        )
    }

    /// Every chunk of `terrain` charted.
    pub(crate) fn chart(terrain: &Terrain) -> Chart {
        Chart::new(terrain.chunks().into_iter().flat_map(|chunk| {
            let gates = gates(terrain, chunk);
            hops(terrain, chunk, &gates)
        }))
    }

    /// What the cheapest way costs, by Dijkstra over every tile.
    fn cheapest(terrain: &Terrain, from: Spot, to: Spot) -> Option<u32> {
        reach(terrain, from, |_| true).get(&to).copied()
    }

    /// What walking a plan costs, leg by leg through each tile.
    fn walked(terrain: &Terrain, from: Spot, way: &[Spot]) -> u32 {
        let mut at = from;
        let mut total = 0;
        for &next in way {
            total += cheapest(terrain, at, next).unwrap();
            at = next;
        }
        total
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
    fn plans_reach_the_goal_through_mazes_close_to_the_cheapest_way() {
        let terrain = ground(&[&MAZE]);
        let chart = chart(&terrain);
        for (from, to) in [
            ((1, 1, 0), (30, 17, 0)),
            ((5, 17, 0), (14, 3, 0)),
            ((7, 7, 0), (24, 8, 0)),
        ] {
            let way = chart.plan(&terrain, from, &[to]).unwrap();
            assert_eq!(way.last(), Some(&to));
            let best = cheapest(&terrain, from, to).unwrap();
            let got = walked(&terrain, from, &way);
            // Gates in the middle of each opening cost a little extra.
            assert!(
                got <= best + best / 4 + 40,
                "{from:?} to {to:?}: {got} against {best}"
            );
        }
        // Walled off: no plan.
        assert_eq!(chart.plan(&terrain, (1, 1, 0), &[(0, 0, 0)]), None);
        // Already in the goal's chunk.
        assert_eq!(
            chart.plan(&terrain, (1, 1, 0), &[(3, 1, 0)]),
            Some(vec![(3, 1, 0)])
        );
    }

    #[test]
    fn plans_take_the_stairs_between_levels() {
        let top = [
            "##################",
            "#...............>#",
            "##################",
        ];
        let bottom = [
            "##################",
            "#...............>#",
            "##################",
        ];
        let terrain = ground(&[&top, &bottom]);
        let chart = chart(&terrain);
        let way = chart.plan(&terrain, (1, 1, 0), &[(1, 1, 1)]).unwrap();
        assert!(
            way.contains(&(16, 1, 0)) && way.contains(&(16, 1, 1)),
            "{way:?}"
        );
    }

    #[test]
    fn one_flow_serves_every_walker_going_the_same_way() {
        let terrain = ground(&[&MAZE]);
        let chart = chart(&terrain);
        let goal = (30, 17, 0);
        let flow = chart.flow(&terrain, &[goal]);
        for from in [(1, 1, 0), (5, 17, 0), (7, 7, 0)] {
            // Walking from gate to gate by the flow gets there.
            let mut at = from;
            for _ in 0..40 {
                let next = chart.next(&terrain, at, &[goal], &flow).unwrap();
                at = next;
                if at == goal {
                    break;
                }
            }
            assert_eq!(at, goal, "from {from:?}");
        }
        // Nothing reaches a walled-off goal.
        assert_eq!(
            chart.next(
                &terrain,
                (1, 1, 0),
                &[(0, 0, 0)],
                &chart.flow(&terrain, &[(0, 0, 0)])
            ),
            None
        );
    }

    #[test]
    fn steps_go_straight_across_open_ground_and_search_round_walls() {
        let room = [
            "##########",
            "#........#",
            "#...#....#",
            "#...#....#",
            "#........#",
            "##########",
        ];
        let terrain = ground(&[&room]);
        assert_eq!(step(&terrain, (1, 4, 0), (8, 4, 0), 8), Some((2, 4, 0)));
        assert_eq!(step(&terrain, (5, 1, 0), (8, 4, 0), 8), Some((6, 2, 0)));
        // The wall at x 4 is in the way of a straight walk along row 2.
        let first = step(&terrain, (3, 2, 0), (5, 2, 0), 8).unwrap();
        assert!(first == (3, 1, 0) || first == (3, 3, 0), "{first:?}");
        assert_eq!(step(&terrain, (1, 1, 0), (1, 1, 0), 8), None);
        assert_eq!(step(&terrain, (1, 1, 0), (0, 0, 0), 8), None, "into rock");
        assert_eq!(estimate((0, 0, 0), (3, 1, 2)), 2 * 10 + 14 + 20);
    }
}
