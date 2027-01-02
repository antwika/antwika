//! The ground a step at a time, and chunk by chunk (D-85).
//!
//! A chunk's gates are the middle tile of every open stretch of its edge
//! and every stair in it, and its hops what it costs to walk from each
//! gate to the others inside it and across into the next chunk or down
//! a stair; the [`crate::atlas`] charts the ground from them. A walker
//! steps toward where it heads in a straight line when nothing is in the
//! way, and searches the tiles near it only when something is.

use crate::terrain::{DIAGONAL, FLY, Gait, SIDE, STRAIGHT, Spot, Terrain, chunk_of};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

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

/// What it costs to go by `gait` from `from` to every tile `area` holds
/// that can be reached without leaving it: Dijkstra over the tiles.
#[must_use]
pub fn reach(
    terrain: &Terrain,
    from: Spot,
    gait: Gait,
    area: impl Fn(Spot) -> bool,
) -> BTreeMap<Spot, u32> {
    let mut costs = BTreeMap::from([(from, 0u32)]);
    let mut open = BinaryHeap::from([Reverse((0u32, from))]);
    while let Some(Reverse((cost, at))) = open.pop() {
        // Passed over when a cheaper way there was found since.
        let fresh = costs.get(&at) == Some(&cost);
        for (next, step) in fresh.then(|| terrain.steps(at, gait)).into_iter().flatten() {
            let total = cost.saturating_add(step);
            if area(next) && costs.get(&next).is_none_or(|&best| total < best) {
                costs.insert(next, total);
                open.push(Reverse((total, next)));
            }
        }
    }
    costs
}

/// A chunk's gates for `gait`: the middle of each stretch of its edge
/// that faces ground in the next chunk, every stair and stair foot, and,
/// on wings, the middle of each patch of the chunk from which it can fly
/// down, and of each from which it can fly up (D-88).
#[must_use]
pub fn gates(terrain: &Terrain, chunk: Spot, gait: Gait) -> Vec<Spot> {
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
            if terrain.passable(at, gait) && terrain.passable(across, gait) {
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
            .filter(|&at| terrain.passable(at, gait)),
    );
    // A stair's foot is a gate below it.
    gates.extend(
        terrain
            .things_in((cx, cy, z.saturating_sub(1)))
            .into_iter()
            .map(|(x, y, _)| (x, y, z))
            .filter(|&at| terrain.steps(at, gait).iter().any(|&(to, _)| to.2 != z)),
    );
    if gait == FLY {
        for dz in [1, -1] {
            let flies = |at: Spot| {
                let to = (at.0, at.1, at.2.saturating_add(dz));
                terrain.steps(at, gait).iter().any(|&(spot, _)| spot == to)
            };
            let tiles: BTreeSet<Spot> = (0..SIDE)
                .flat_map(|y| {
                    (0..SIDE).map(move |x| (left.saturating_add(x), top.saturating_add(y), z))
                })
                .filter(|&at| flies(at))
                .collect();
            gates.extend(
                patches(&tiles)
                    .iter()
                    .filter_map(|patch| patch.get(patch.len() / 2)),
            );
        }
    }
    gates.sort_unstable();
    gates.dedup();
    gates
}

/// The patches `tiles` make, side by side four ways, each in order.
fn patches(tiles: &BTreeSet<Spot>) -> Vec<Vec<Spot>> {
    let mut seen: BTreeSet<Spot> = BTreeSet::new();
    let mut patches = Vec::new();
    for &first in tiles {
        if !seen.insert(first) {
            continue;
        }
        let mut patch = vec![first];
        let mut next = 0;
        while let Some(&(x, y, z)) = patch.get(next) {
            next = next.saturating_add(1);
            for (dx, dy) in SIDES {
                let near = (x.saturating_add(dx), y.saturating_add(dy), z);
                if tiles.contains(&near) && seen.insert(near) {
                    patch.push(near);
                }
            }
        }
        patch.sort_unstable();
        patches.push(patch);
    }
    patches
}

/// A chunk's hops for `gait`: from each of its gates to the others it
/// can reach inside the chunk, what that costs, and a step across into
/// the next chunk, or up or down, where the gate is on the edge, a stair
/// or over air.
#[must_use]
pub fn hops(terrain: &Terrain, chunk: Spot, gates: &[Spot], gait: Gait) -> Vec<(Spot, Spot, u32)> {
    let mut hops = Vec::new();
    for &gate in gates {
        let costs = reach(terrain, gate, gait, within(chunk));
        hops.extend(
            gates
                .iter()
                .filter(|&&other| other != gate)
                .filter_map(|&other| Some((gate, other, *costs.get(&other)?))),
        );
        hops.extend(
            terrain
                .steps(gate, gait)
                .into_iter()
                .filter(|&(to, cost)| chunk_of(to) != chunk && (cost == STRAIGHT))
                .map(|(to, cost)| (gate, to, cost)),
        );
    }
    hops
}

/// The step from `from` that keeps to the straight line to `to` (D-670): of a way
/// that slants, its straight steps and those across a corner as evenly among each
/// other as their numbers let them be, by where it is, as no step knows of the last.
/// All cost the same; but the nearest to `to` first, all those across a corner
/// came before any other, and a way over open ground had a bend in it.
#[must_use]
fn along(from: Spot, to: Spot) -> Spot {
    let (dx, dy) = (from.0.abs_diff(to.0), from.1.abs_diff(to.1));
    let (sx, sy) = (
        to.0.saturating_sub(from.0).signum(),
        to.1.saturating_sub(from.1).signum(),
    );
    let (long, short, on) = if dx >= dy {
        (dx, dy, from.0)
    } else {
        (dy, dx, from.1)
    };
    // The places along it, spread evenly over a whole by the golden cut.
    let spread = u64::from(on.cast_unsigned().wrapping_mul(0x9e37_79b9) >> 16);
    let corner = u64::from(short) << 16 > spread.saturating_mul(u64::from(long));
    let x = if dx >= dy || corner { sx } else { 0 };
    let y = if dx < dy || corner { sy } else { 0 };
    (from.0.saturating_add(x), from.1.saturating_add(y), from.2)
}

/// The first step from `from` toward `to`: along the straight line when
/// it is clear, otherwise the first step of the cheapest way to it that
/// keeps within `slack` tiles of the box round the two; none when there
/// is no such way.
#[must_use]
pub fn step(terrain: &Terrain, from: Spot, to: Spot, slack: i32, gait: Gait) -> Option<Spot> {
    if from == to {
        return None;
    }
    if terrain.clear(from, to, gait) {
        let ahead = along(from, to);
        let steps = terrain.steps(from, gait);
        if steps.iter().any(|step| step.0 == ahead) && terrain.clear(ahead, to, gait) {
            return Some(ahead);
        }
        return terrain
            .steps(from, gait)
            .into_iter()
            .map(|(spot, _)| spot)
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
    // A* back from `to`, so that the step from `from` comes out first:
    // the first tile it comes to that `from` steps to. Not one that
    // steps to `from`: a walker whose own tile has grown solid under it,
    // a tree come up where it stood at its work, is stepped to from
    // nowhere, and stood there for good, till it died of thirst.
    let outs = terrain.steps(from, gait);
    let mut costs = BTreeMap::from([(to, 0u32)]);
    let mut open = BinaryHeap::from([Reverse((estimate(to, from), 0u32, to))]);
    while let Some(Reverse((_, cost, at))) = open.pop() {
        if costs.get(&at).is_some_and(|&known| known < cost) {
            continue;
        }
        if outs.iter().any(|&(spot, _)| spot == at) {
            return Some(at);
        }
        for (next, step) in terrain.steps(at, gait) {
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

/// The first step from `from` toward `to` where bodies stand still on the
/// tiles `parked`, each `past` more to walk past than an open one
/// (D-490): round them, if that is no longer. With none in the box round
/// the two, [`step`]. As each step is weighed so, the next does not lead
/// back: a step round by which tile lay nearest led into a corner, and out
/// of it again, for ever.
#[must_use]
pub fn step_round(
    terrain: &Terrain,
    (from, to): (Spot, Spot),
    slack: i32,
    gait: Gait,
    parked: &BTreeSet<Spot>,
    past: u32,
) -> Option<Spot> {
    let within = |a: i32, b: i32, at: i32, by: i32| {
        (a.min(b).saturating_sub(by)..=a.max(b).saturating_add(by)).contains(&at)
    };
    let boxed = |at: Spot, by: i32| {
        within(from.0, to.0, at.0, by)
            && within(from.1, to.1, at.1, by)
            && within(from.2, to.2, at.2, 0)
    };
    let stands = |at: Spot| at != to && at != from && parked.contains(&at);
    if from == to || !parked.iter().any(|&at| stands(at) && boxed(at, 1)) {
        return step(terrain, from, to, slack, gait);
    }
    // Back from `to`, as `step`, each tile's cost with what it is to stand
    // past the one on it; the step whose whole way is cheapest.
    let outs: BTreeMap<Spot, u32> = terrain.steps(from, gait).into_iter().collect();
    let mut best: Option<(u32, Spot)> = None;
    let mut costs = BTreeMap::from([(to, 0u32)]);
    let mut open = BinaryHeap::from([Reverse((estimate(to, from), 0u32, to))]);
    while let Some(Reverse((least, cost, at))) = open.pop() {
        if best.is_some_and(|(whole, _)| whole <= least) {
            break;
        }
        if costs.get(&at).is_some_and(|&known| known < cost) {
            continue;
        }
        let cost = cost.saturating_add(if stands(at) { past } else { 0 });
        if let Some(&out) = outs.get(&at) {
            let whole = (cost.saturating_add(out), at);
            best = Some(best.map_or(whole, |known| known.min(whole)));
        }
        for (next, step) in terrain.steps(at, gait) {
            let total = cost.saturating_add(step);
            if boxed(next, slack) && costs.get(&next).is_none_or(|&known| total < known) {
                costs.insert(next, total);
                open.push(Reverse((
                    total.saturating_add(estimate(next, from)),
                    total,
                    next,
                )));
            }
        }
    }
    best.map(|(_, at)| at)
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
pub(crate) mod tests {
    use super::*;
    use crate::terrain::WALK;
    use crate::{Air, Chunk, Size, Tile};
    use antwika_domain::storage::SparseSet;

    /// Ground from rows of `#` rock and `.` open, cut into chunks of
    /// sixteen; `>` marks a stair down to the same tile on the next map,
    /// and `~` a tile with no floor.
    pub(crate) fn ground(levels: &[&[&str]]) -> Terrain {
        let mut chunks: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        let mut stairs = Vec::new();
        let mut air: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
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
                    if c == '~' {
                        let rows = air.entry(chunk_of(at)).or_insert([0; 16]);
                        rows[y % 16] |= 1 << (x % 16);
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
        let air: Vec<(u32, Vec<u32>)> = air
            .iter()
            .enumerate()
            .map(|(i, (&(cx, cy, z), rows))| {
                let mut words = Air {
                    cx,
                    cy,
                    z,
                    ..Air::default()
                }
                .to_words();
                words[3..19].copy_from_slice(rows);
                (2000 + i as u32, words)
            })
            .collect();
        let mut terrain = Terrain::new(
            column(Chunk::WORDS as u32, &words).view(),
            &[],
            column(Tile::WORDS as u32, &tiles).view(),
            column(Size::WORDS as u32, &[]).view(),
            &stair_slots,
            None,
        );
        terrain.refresh_air(column(Air::WORDS as u32, &air).view());
        terrain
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
        assert_eq!(
            step(&terrain, (1, 4, 0), (8, 4, 0), 8, WALK),
            Some((2, 4, 0))
        );
        assert_eq!(
            step(&terrain, (5, 1, 0), (8, 4, 0), 8, WALK),
            Some((6, 2, 0))
        );
        // The wall at x 4 is in the way of a straight walk along row 2.
        let first = step(&terrain, (3, 2, 0), (5, 2, 0), 8, WALK).unwrap();
        assert!(first == (3, 1, 0) || first == (3, 3, 0), "{first:?}");
        assert_eq!(step(&terrain, (1, 1, 0), (1, 1, 0), 8, WALK), None);
        assert_eq!(
            step(&terrain, (1, 1, 0), (0, 0, 0), 8, WALK),
            None,
            "into rock"
        );
        assert_eq!(estimate((0, 0, 0), (3, 1, 2)), 2 * 10 + 14 + 20);
    }

    #[test]
    fn steps_go_round_those_standing_still_unless_that_is_the_longer_way() {
        // D-490: a wall with a gap at (2, 1) and one at (2, 5), someone
        // standing in the nearer.
        let terrain = ground(&[&[
            "..#..", ".....", "..#..", "..#..", "..#..", ".....", "..#..",
        ]]);
        let parked = BTreeSet::from([(2, 1, 0)]);
        let first = |past| step_round(&terrain, ((1, 2, 0), (4, 2, 0)), SIDE, WALK, &parked, past);
        assert_eq!(first(0), Some((1, 1, 0)), "by the nearer");
        assert_eq!(first(40), Some((1, 1, 0)), "past it, no longer than round");
        assert_eq!(first(90), Some((1, 3, 0)), "round by the other");
        // None where it already is, nor to where there is no way.
        let here = (1, 2, 0);
        assert_eq!(
            step_round(&terrain, (here, here), SIDE, WALK, &parked, 40),
            None
        );
        let shut = ground(&[&["..#..", "..#..", "..#.."]]);
        let stood = BTreeSet::from([(1, 1, 0)]);
        let way = ((0, 1, 0), (4, 1, 0));
        assert_eq!(step_round(&shut, way, SIDE, WALK, &stood, 40), None);
    }

    #[test]
    fn a_walker_whose_own_tile_has_grown_solid_steps_off_it() {
        // Standing where the wall at x 4 is, as on a tile a tree came up
        // on: no tile steps to it, but it steps off, toward its goal.
        let room = [
            "##########",
            "#........#",
            "#...#....#",
            "#...#....#",
            "#........#",
            "##########",
        ];
        let terrain = ground(&[&room]);
        assert!(!terrain.passable((4, 2, 0), WALK));
        let first = step(&terrain, (4, 2, 0), (8, 4, 0), 8, WALK);
        assert_eq!(first, Some((5, 2, 0)));
    }

    #[test]
    fn a_way_that_slants_keeps_to_the_straight_line_at_no_more_cost() {
        // D-670: over open ground, whichever way; and round a rock by the line, where
        // the step that spreads best does not lead on.
        let rows = vec![".".repeat(32); 32];
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let open = ground(&[&rows]);
        let (mut farthest, mut whole) = (0, 0);
        for to in [(30, 20), (30, 9), (8, 30), (0, 9), (3, 0), (16, 2)] {
            let (from, to) = ((16, 16, 0), (to.0, to.1, 0));
            let (mut at, mut cost) = (from, 0);
            while let Some(next) = step(&open, at, to, 16, WALK) {
                cost += estimate(at, next);
                at = next;
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let (x, y) = (at.0 - from.0, at.1 - from.1);
                // How far off the line, squared, in hundredths of a tile's square.
                let off = (x * dy - y * dx).pow(2) * 100 / (dx * dx + dy * dy);
                farthest = farthest.max(off);
            }
            assert_eq!((at, cost), (to, estimate(from, to)));
            whole += 1;
        }
        assert!(farthest < 144 && whole == 6, "{farthest}");
        // Past rock on every other tile beside the way.
        for x in 0..12 {
            let mut rows = vec![vec!['.'; 16]; 16];
            rows[7][x] = '#';
            rows[9][x + 2] = '#';
            let rows: Vec<String> = rows.into_iter().map(String::from_iter).collect();
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let rocky = ground(&[&rows]);
            let (mut at, to) = ((0, 5, 0), (15, 12, 0));
            for _ in 0..40 {
                at = step(&rocky, at, to, 16, WALK).unwrap_or(at);
                assert!(rocky.passable(at, WALK));
            }
            assert_eq!(at, to);
        }
    }
}
