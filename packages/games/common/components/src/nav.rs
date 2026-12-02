//! The ground a step at a time, and chunk by chunk (D-85).
//!
//! A chunk's gates are the middle tile of every open stretch of its edge
//! and every stair in it, and its hops what it costs to walk from each
//! gate to the others inside it and across into the next chunk or down
//! a stair; the [`crate::atlas`] charts the ground from them. A walker
//! steps toward where it heads in a straight line when nothing is in the
//! way, and searches the tiles near it only when something is.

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
pub(crate) mod tests {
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
            None,
        )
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
