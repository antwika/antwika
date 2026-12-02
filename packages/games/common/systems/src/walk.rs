//! Walkers stepping toward their destinations (D-85). A walker with
//! Energy walks at half pace when it has less than a quarter of what it
//! can hold, not at all with none, and each step it takes is Exertion
//! (D-79). A sleeping walker does not walk (D-80).
//!
//! A walker heads for its Route's tile, and plans a new one when it gets
//! there or its goal changes. It walks straight to its goal when nothing
//! is in the way; otherwise it plans over the chart of the ground, with
//! one search back from a goal serving all the walkers planning for it
//! this tick, and only so many plans a tick, taken in turn. A step goes
//! along the straight line when that is clear and otherwise searches only
//! the ground near the walker and its Route's tile. A world with no
//! chunks has no chart: its walkers search all of it.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel, Memo};
use common_components::atlas::Atlas;
use common_components::nav::{estimate, step};
use common_components::rules::{entity, value_mut};
use common_components::terrain::{DIAGONAL, SIDE, STRAIGHT, Spot, Terrain};
use common_components::{Destination, Energy, Exertion, Rest, Route, Walker};
use std::collections::{BTreeMap, BTreeSet};

/// What walk keeps of a world from one tick to the next (D-86): the
/// ground as it last read it, and the atlas charted from it.
#[derive(Default)]
struct Ways {
    terrain: Terrain,
    atlas: Atlas,
}

/// What walk keeps, by world.
static WAYS: Memo<Ways> = Memo::new();

/// Where a walker may stop for `target`: on it, or, when it cannot be
/// walked on, beside it, four ways.
fn goals(terrain: &Terrain, target: Spot) -> Vec<Spot> {
    if terrain.open(target) {
        return vec![target];
    }
    let (x, y, z) = target;
    [
        (x, y.saturating_sub(1), z),
        (x.saturating_add(1), y, z),
        (x, y.saturating_add(1), z),
        (x.saturating_sub(1), y, z),
    ]
    .into_iter()
    .filter(|&at| terrain.open(at))
    .collect()
}

/// A walker as this tick finds it.
struct Going {
    walker: Walker,
    weak: bool,
    /// Its goal, when it should step this tick.
    target: Option<Spot>,
    /// The tile it heads for next, once decided.
    toward: Option<Spot>,
}

impl Going {
    fn at(&self) -> Spot {
        (self.walker.x, self.walker.y, self.walker.z)
    }
}

/// The walk kernel. Settings: the `width` and `height` of a world with
/// no chunks, `step`, the exertion of a step, and `plans`, how many
/// walkers may plan in a tick.
pub struct Walk;

impl CpuKernel for Walk {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        WAYS.with(kernel.lineage(), |ways| walk(kernel, ways))
    }
}

/// A tick of walking, with what was kept from the last.
#[allow(clippy::too_many_lines)]
fn walk(kernel: &mut Kernel<'_>, ways: &mut Ways) -> Result<(), u32> {
    {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let bounds = (setting("width", 64), setting("height", 64));
        let plans = usize::try_from(setting("plans", 256)).unwrap_or(0);
        let step_work = u32::try_from(setting("step", 0)).unwrap_or(0);
        let (generations, tick) = (kernel.generations(), kernel.tick());
        let (destinations, energies, rests) = (kernel.read(0), kernel.read(4), kernel.read(5));
        let changed = ways.terrain.refresh(
            kernel.read(6),
            kernel.read(1).slots,
            kernel.read(2),
            kernel.read(3),
            kernel.read(7).slots,
            Some(bounds),
        );
        ways.atlas.forget(&changed);
        let (terrain, atlas) = (&ways.terrain, &mut ways.atlas);
        let charted = terrain.chunked();
        let [walkers, exertions, routes] = kernel.writes() else {
            return Err(1);
        };
        let mut planned: BTreeMap<u32, Route> = routes
            .entries()
            .map(|(slot, words)| (slot, Route::read(words)))
            .collect();
        let mut going: Vec<(u32, Going)> = walkers
            .entries()
            .map(|(slot, value)| {
                let mut walker = Walker::read(value);
                let energy = energies.get(slot).map(Energy::read);
                let asleep = rests
                    .get(slot)
                    .is_some_and(|words| Rest::read(words).asleep);
                let spent = asleep || energy.is_some_and(|energy| energy.amount == 0);
                let weak =
                    energy.is_some_and(|energy| energy.amount.saturating_mul(4) < energy.most);
                walker.wait = walker.wait.saturating_sub(1);
                let at = (walker.x, walker.y, walker.z);
                let target = destinations
                    .get(slot)
                    .map(Destination::read)
                    .filter(|destination| destination.set && walker.wait == 0 && !spent)
                    .map(|destination| (destination.x, destination.y, destination.z))
                    .filter(|&target| !goals(terrain, target).contains(&at));
                let going = Going {
                    walker,
                    weak,
                    target,
                    toward: None,
                };
                (slot, going)
            })
            .collect();
        // Those on their way keep their Route; those with nothing in the
        // way walk straight; the rest plan, in turn from a place that
        // moves on each tick, as many as may.
        let mut planning: Vec<usize> = Vec::new();
        for (index, (slot, going)) in going.iter_mut().enumerate() {
            let (Some(target), at) = (going.target, going.at()) else {
                continue;
            };
            let route = planned.get(slot).filter(|route| {
                route.set
                    && (route.gx, route.gy, route.gz) == target
                    && (route.x, route.y, route.z) != at
            });
            let nearest = goals(terrain, target)
                .into_iter()
                .min_by_key(|&end| (estimate(at, end), end));
            going.toward = match route {
                Some(route) => Some((route.x, route.y, route.z)),
                None if charted => nearest.filter(|&end| terrain.clear(at, end)),
                None => nearest,
            };
            if going.toward.is_none() && charted {
                planning.push(index);
            }
        }
        let turn = usize::try_from(tick)
            .unwrap_or(0)
            .checked_rem(planning.len())
            .unwrap_or(0);
        planning.rotate_left(turn);
        planning.truncate(plans);
        let planning: BTreeSet<usize> = planning.into_iter().collect();
        let planners = going
            .iter_mut()
            .enumerate()
            .filter(|(index, _)| planning.contains(index));
        for (_, (_, going)) in planners {
            let at = going.at();
            going.toward = going
                .target
                .and_then(|target| atlas.plan(terrain, at, &goals(terrain, target)));
        }
        let slack = if charted { SIDE } else { i32::MAX };
        let mut commands = Vec::new();
        for ((slot, value), (_, going)) in walkers.entries().zip(going) {
            let at = going.at();
            let mut walker = going.walker;
            if let (Some(target), Some(toward)) = (going.target, going.toward) {
                let next = step(terrain, at, toward, slack);
                if let Some((x, y, z)) = next {
                    (walker.step_x, walker.step_y) =
                        (x.saturating_sub(walker.x), y.saturating_sub(walker.y));
                    let cost = if x != walker.x && y != walker.y {
                        DIAGONAL
                    } else {
                        STRAIGHT
                    };
                    let pace = walker
                        .period
                        .saturating_mul(if going.weak { 2 } else { 1 })
                        .saturating_mul(cost)
                        .checked_div(STRAIGHT)
                        .unwrap_or(0);
                    (walker.x, walker.y, walker.z, walker.wait) = (x, y, z, pace);
                    value_mut(exertions, slot)
                        .into_iter()
                        .for_each(|words| Exertion { amount: step_work }.write(words));
                }
                let (gx, gy, gz) = target;
                let route = Route {
                    x: toward.0,
                    y: toward.1,
                    z: toward.2,
                    gx,
                    gy,
                    gz,
                    set: next.is_some_and(|next| next != toward),
                };
                if planned.insert(slot, route).is_none() && route.set {
                    commands.push(PluginCommand::Insert {
                        entity: entity(generations, slot),
                        write: 2,
                        value: route.to_words(),
                    });
                }
            }
            walker.write(value);
        }
        for (slot, words) in routes.entries() {
            planned
                .get(&slot)
                .into_iter()
                .for_each(|route| route.write(words));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_domain::storage::SparseSet;
    use antwika_test_kit::{column, run_system, run_system_in};
    use common_components::terrain::chunk_of;
    use common_components::{Chunk, Size, Solid, Tile};

    fn writes(walkers: &[(u32, &[u32])]) -> [SparseSet; 3] {
        [
            column(Walker::WORDS as u32, walkers),
            column(1, &[]),
            column(Route::WORDS as u32, &[]),
        ]
    }

    #[test]
    fn steps_round_solid_tiles_every_period_and_stops_beside_a_solid_target() {
        let system = system("walk");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let walker = |x, y, wait| {
            Walker {
                x,
                y,
                period: 3,
                wait,
                ..Walker::default()
            }
            .to_words()
        };
        let to = |x, y, set| Destination { x, y, set, z: 0 }.to_words();
        // A rock at (1, 0); walker 0 heads for it, 1 for (2, 0) past it,
        // 2 waits, 3 has nowhere to go, 4 is where it wants to be.
        let reads = [
            column(
                Destination::WORDS as u32,
                &[
                    (0, &to(1, 0, true)),
                    (1, &to(2, 0, true)),
                    (2, &to(2, 0, true)),
                    (3, &to(2, 0, false)),
                    (4, &to(0, 2, true)),
                ],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
            column(2, &[]),
        ];
        let mut writes = writes(&[
            (0, &walker(0, 1, 0)),
            (1, &walker(0, 0, 1)),
            (2, &walker(0, 0, 2)),
            (3, &walker(0, 0, 0)),
            (4, &walker(0, 2, 0)),
        ]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 3)]);
        let commands = run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        // Only walker 1, still on its way, needs a Route.
        assert!(
            matches!(&commands[..], [Command::Insert { entity, .. }] if entity.slot == 1),
            "{commands:?}"
        );
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            ((walker.x, walker.y), walker.wait)
        };
        assert_eq!(at(0), ((0, 0), 3), "beside the rock");
        assert_eq!(at(1), ((0, 1), 3), "round the rock");
        let stepped = Walker::read(writes[0].get(1).unwrap());
        assert_eq!((stepped.step_x, stepped.step_y), (0, 1), "down");
        assert_eq!(at(2), ((0, 0), 1), "still waiting");
        assert_eq!(at(3), ((0, 0), 0));
        assert_eq!(at(4), ((0, 2), 0));
        // Already beside the rock, walker 0 stays.
        run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 0);
    }

    #[test]
    fn a_weak_walker_walks_at_half_pace_and_a_spent_one_not_at_all() {
        let system = system("walk");
        let walker = Walker {
            x: 0,
            y: 0,
            period: 3,
            wait: 0,
            ..Walker::default()
        }
        .to_words();
        let to = Destination {
            x: 2,
            y: 0,
            set: true,
            z: 0,
        }
        .to_words();
        let energy = |amount| Energy { amount, most: 100 }.to_words();
        // Walker 0 is strong, 1 weak, 2 spent.
        let reads = [
            column(Destination::WORDS as u32, &[(0, &to), (1, &to), (2, &to)]),
            column(0, &[]),
            column(2, &[]),
            column(2, &[]),
            column(
                Energy::WORDS as u32,
                &[(0, &energy(100)), (1, &energy(10)), (2, &energy(0))],
            ),
        ];
        let mut writes = writes(&[(0, &walker), (1, &walker), (2, &walker)]);
        writes[1] = column(1, &[(0, &[0]), (1, &[0]), (2, &[0])]);
        let config = BTreeMap::from([
            ("width".to_string(), 3),
            ("height".to_string(), 1),
            ("step".to_string(), 2),
        ]);
        run_system(system.as_ref(), &reads, &mut writes, 3, &config).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            (walker.x, walker.wait)
        };
        assert_eq!([0, 1, 2].map(at), [(1, 3), (1, 6), (0, 0)]);
        let worked = |slot| writes[1].get(slot).unwrap()[0];
        assert_eq!([0, 1, 2].map(worked), [2, 2, 0]);
    }

    #[test]
    fn a_walker_with_no_way_to_its_goal_stays() {
        let system = system("walk");
        let reads = [
            column(
                Destination::WORDS as u32,
                &[(0, &Destination::to(2, 0).to_words())],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
        ];
        let walker = Walker {
            period: 1,
            ..Walker::default()
        };
        let mut writes = writes(&[(0, &walker.to_words())]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 1)]);
        let commands = run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!(commands, vec![]);
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 0);
    }

    /// One level of three chunks in a row: a corridor along row 1, walled
    /// at x 16 and 32 down to row 7, with a way round each wall by row 8.
    const LEVEL: [&str; 9] = [
        "################################################",
        "#...............#...............#.............>#",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############...#############...##############",
    ];

    /// The ground of `levels`, rows of `#` for rock, with `stairs` down
    /// from them: the walk system's reads but its Destinations.
    fn charted(levels: &[Vec<String>], stairs: &[Spot]) -> Vec<SparseSet> {
        let mut chunks: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        for (z, rows) in levels.iter().enumerate() {
            for (y, line) in rows.iter().enumerate() {
                for (x, c) in line.chars().enumerate() {
                    let at = (x as i32, y as i32, z as i32);
                    let rows = chunks.entry(chunk_of(at)).or_insert([0xffff; 16]);
                    if c != '#' {
                        rows[y % 16] &= !(1 << (x % 16));
                    }
                }
            }
        }
        let chunks: Vec<Vec<u32>> = chunks
            .into_iter()
            .map(|((cx, cy, z), rows)| {
                let mut words = Chunk {
                    cx,
                    cy,
                    z,
                    ..Chunk::default()
                }
                .to_words();
                words[4..20].copy_from_slice(&rows);
                words
            })
            .collect();
        let chunks: Vec<(u32, &[u32])> = chunks
            .iter()
            .enumerate()
            .map(|(i, words)| (100_000 + i as u32, words.as_slice()))
            .collect();
        let chunks = column(Chunk::WORDS as u32, &chunks);
        let tiles: Vec<(u32, Vec<u32>)> = stairs
            .iter()
            .enumerate()
            .map(|(i, &(x, y, z))| (200_000 + i as u32, Tile { x, y, z }.to_words()))
            .collect();
        let tiles: Vec<(u32, &[u32])> = tiles
            .iter()
            .map(|(slot, words)| (*slot, words.as_slice()))
            .collect();
        let tiles = column(Tile::WORDS as u32, &tiles);
        let stairs: Vec<(u32, &[u32])> = (0..stairs.len())
            .map(|i| (200_000 + i as u32, &[][..]))
            .collect();
        let stairs = column(0, &stairs);
        let empty = column(Size::WORDS as u32, &[]);
        vec![
            column(0, &[]),
            column(Solid::WORDS as u32, &[]),
            tiles,
            empty,
            column(Energy::WORDS as u32, &[]),
            column(Rest::WORDS as u32, &[]),
            chunks,
            stairs,
        ]
    }

    /// Two levels of [`LEVEL`], joined by the stairs at (46, 1).
    fn world() -> Vec<SparseSet> {
        let level: Vec<String> = LEVEL.iter().map(|line| line.to_string()).collect();
        charted(&[level.clone(), level], &[(46, 1, 0)])
    }

    /// Walkers going from and to `trips` on the ground `reads` for at
    /// most `ticks` ticks, `plans` a tick: where they end up, and after
    /// how many ticks all had stopped.
    fn walk(
        mut reads: Vec<SparseSet>,
        trips: &[(Spot, Spot)],
        plans: i64,
        ticks: u64,
    ) -> (Vec<Spot>, u64) {
        let system = system("walk");
        let destinations: Vec<Vec<u32>> = trips
            .iter()
            .map(|&(_, (x, y, z))| Destination { x, y, z, set: true }.to_words())
            .collect();
        let destinations: Vec<(u32, &[u32])> = destinations
            .iter()
            .enumerate()
            .map(|(slot, words)| (slot as u32, words.as_slice()))
            .collect();
        reads[0] = column(Destination::WORDS as u32, &destinations);
        let walkers: Vec<Vec<u32>> = trips
            .iter()
            .map(|&((x, y, z), _)| {
                Walker {
                    x,
                    y,
                    z,
                    period: 1,
                    ..Walker::default()
                }
                .to_words()
            })
            .collect();
        let walkers: Vec<(u32, &[u32])> = walkers
            .iter()
            .enumerate()
            .map(|(slot, words)| (slot as u32, words.as_slice()))
            .collect();
        let mut writes = writes(&walkers);
        let none = Route::default().to_words();
        let routes: Vec<(u32, &[u32])> = (0..trips.len())
            .map(|slot| (slot as u32, none.as_slice()))
            .collect();
        writes[2] = column(Route::WORDS as u32, &routes);
        let config = BTreeMap::from([("plans".to_string(), plans)]);
        let slots = trips.len() as u32;
        let at = |writes: &[SparseSet; 3]| -> Vec<Spot> {
            (0..slots)
                .map(|slot| {
                    let walker = Walker::read(writes[0].get(slot).unwrap());
                    (walker.x, walker.y, walker.z)
                })
                .collect()
        };
        let mut last = at(&writes);
        let mut still = 0;
        let mut tick = 0;
        // One world throughout, so walk keeps its atlas from tick to tick.
        let lineage = antwika_domain::world::Lineage::new().get();
        while still < 4 && tick < ticks {
            let commands = run_system_in(
                lineage,
                system.as_ref(),
                &reads,
                &mut writes,
                slots,
                &config,
            )
            .unwrap();
            assert_eq!(commands, vec![], "every walker has a Route");
            let now = at(&writes);
            // Stopped when no one has moved for a few ticks.
            still = if now == last { still + 1 } else { 0 };
            last = now;
            tick += 1;
        }
        (last, tick)
    }

    fn walk_to(starts: &[Spot], goal: Spot, plans: i64, ticks: u64) -> Vec<Spot> {
        let trips: Vec<(Spot, Spot)> = starts.iter().map(|&start| (start, goal)).collect();
        walk(world(), &trips, plans, ticks).0
    }

    #[test]
    fn walkers_cross_chunks_and_levels_by_the_chart() {
        // One alone plans with A*: round both walls, down the stairs and
        // back along the corridor below.
        assert_eq!(walk_to(&[(2, 1, 0)], (2, 1, 1), 1, 300), vec![(2, 1, 1)]);
        // Three going the same way share one search back from the goal.
        let starts = [(2, 1, 0), (3, 1, 0), (20, 1, 0)];
        assert_eq!(walk_to(&starts, (44, 1, 0), 3, 300), vec![(44, 1, 0); 3]);
    }

    #[test]
    fn walkers_wait_their_turn_to_plan_but_not_to_walk_straight() {
        let starts = [(2, 1, 0), (3, 1, 0)];
        assert_eq!(walk_to(&starts, (44, 1, 0), 0, 40), starts.to_vec());
        assert_eq!(walk_to(&[(2, 1, 0)], (14, 1, 0), 0, 40), vec![(14, 1, 0)]);
    }

    /// A number from `seed`, moving it on.
    fn next(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *seed >> 33
    }

    /// A level `side` tiles square: open ground with pillars west of
    /// `wall`, a wall with a door every 16 rows, and east of it a maze
    /// with a third of its inner walls knocked through.
    fn level(side: usize, wall: usize, seed: &mut u64) -> Vec<String> {
        let mut rock = vec![vec![true; side]; side];
        for (y, row) in rock.iter_mut().enumerate().take(side - 1).skip(1) {
            for (x, rock) in row.iter_mut().enumerate().take(wall).skip(1) {
                *rock = x % 6 == 3 && y % 6 == 3;
            }
        }
        // The maze's cells are at odd tiles east of the wall.
        let cells_x: Vec<usize> = (wall + 1..side - 1).step_by(2).collect();
        let cells_y: Vec<usize> = (1..side - 1).step_by(2).collect();
        let mut seen = vec![vec![false; cells_x.len()]; cells_y.len()];
        let mut stack = vec![(0usize, 0usize)];
        seen[0][0] = true;
        rock[cells_y[0]][cells_x[0]] = false;
        while let Some(&(cx, cy)) = stack.last() {
            let near: Vec<(usize, usize)> = [(0i64, -1i64), (1, 0), (0, 1), (-1, 0)]
                .into_iter()
                .filter_map(|(dx, dy)| {
                    let (nx, ny) = (cx as i64 + dx, cy as i64 + dy);
                    let fits = (0..cells_x.len() as i64).contains(&nx)
                        && (0..cells_y.len() as i64).contains(&ny);
                    fits.then_some((nx as usize, ny as usize))
                })
                .filter(|&(nx, ny)| !seen[ny][nx])
                .collect();
            if near.is_empty() {
                stack.pop();
                continue;
            }
            let (nx, ny) = near[next(seed) as usize % near.len()];
            seen[ny][nx] = true;
            let (x, y) = (cells_x[nx], cells_y[ny]);
            rock[y][x] = false;
            rock[(y + cells_y[cy]) / 2][(x + cells_x[cx]) / 2] = false;
            stack.push((nx, ny));
        }
        for y in (1..side - 1).step_by(2) {
            for x in (wall + 2..side - 2).step_by(2) {
                if next(seed).is_multiple_of(3) {
                    rock[y][x] = false;
                }
            }
        }
        for y in (1..side - 1).step_by(16) {
            rock[y][wall] = false;
        }
        rock.iter()
            .map(|row| {
                row.iter()
                    .map(|&rock| if rock { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_thousand_walkers_find_their_way_over_vast_mazes_and_open_ground() {
        let mut seed = 7;
        let levels = [level(96, 48, &mut seed), level(96, 48, &mut seed)];
        // Stairs in the open, and in the maze.
        let stairs = [(10, 10, 0), (85, 85, 0)];
        let reads = charted(&levels, &stairs);
        let open: Vec<Spot> = levels
            .iter()
            .enumerate()
            .flat_map(|(z, rows)| {
                rows.iter().enumerate().flat_map(move |(y, line)| {
                    line.chars()
                        .enumerate()
                        .filter(|&(_, c)| c == '.')
                        .map(move |(x, _)| (x as i32, y as i32, z as i32))
                })
            })
            .collect();
        let mut pick = || open[next(&mut seed) as usize % open.len()];
        // Most go to one of four places; some have places of their own.
        let popular = [(1, 1, 0), (93, 93, 0), (45, 50, 1), (71, 1, 1)];
        let mut trips: Vec<(Spot, Spot)> = (0..950)
            .map(|i| (pick(), popular[i % popular.len()]))
            .collect();
        trips.extend((0..50).map(|_| (pick(), pick())));
        let (ends, ticks) = walk(reads, &trips, 256, 3000);
        let lost: Vec<_> = trips
            .iter()
            .zip(&ends)
            .filter(|((_, goal), end)| goal != *end)
            .collect();
        assert!(
            lost.is_empty(),
            "{} lost, e.g. {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
        assert!(ticks < 3000);
    }

    #[test]
    fn walkers_find_their_way_down_sixty_four_levels() {
        let mut seed = 11;
        let levels: Vec<Vec<String>> = (0..64).map(|_| level(32, 16, &mut seed)).collect();
        // Three stairs from each level to the next, where both are open.
        let mut stairs = Vec::new();
        for z in 0..63 {
            let mut found = 0;
            while found < 3 {
                let (x, y) = (next(&mut seed) as usize % 32, next(&mut seed) as usize % 32);
                let open = |z: usize| levels[z].as_bytes_at(x, y) == b'.';
                if open(z) && open(z + 1) && !stairs.contains(&(x as i32, y as i32, z as i32)) {
                    stairs.push((x as i32, y as i32, z as i32));
                    found += 1;
                }
            }
        }
        let reads = charted(&levels, &stairs);
        let open: Vec<Spot> = (0..64)
            .flat_map(|z| (0..32).flat_map(move |y| (0..32).map(move |x| (x, y, z))))
            .filter(|&(x, y, z)| levels[z].as_bytes_at(x, y) == b'.')
            .map(|(x, y, z)| (x as i32, y as i32, z as i32))
            .collect();
        let mut pick = |low: i32, high: i32| loop {
            let at = open[next(&mut seed) as usize % open.len()];
            if (low..=high).contains(&at.2) {
                break at;
            }
        };
        // A few go from the top to the bottom; most a few levels.
        let mut trips: Vec<(Spot, Spot)> = (0..12).map(|_| (pick(0, 1), pick(62, 63))).collect();
        trips.extend((0..120).map(|_| {
            let from = pick(0, 63);
            (from, pick((from.2 - 3).max(0), (from.2 + 3).min(63)))
        }));
        let (ends, ticks) = walk(reads, &trips, 64, 20_000);
        let lost: Vec<_> = trips
            .iter()
            .zip(&ends)
            .filter(|((_, goal), end)| goal != *end)
            .collect();
        assert!(
            lost.is_empty(),
            "{} lost, e.g. {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
        assert!(ticks < 20_000);
    }

    /// The byte at column `x` of row `y` of a level.
    trait At {
        fn as_bytes_at(&self, x: usize, y: usize) -> u8;
    }

    impl At for Vec<String> {
        fn as_bytes_at(&self, x: usize, y: usize) -> u8 {
            self[y].as_bytes()[x]
        }
    }
}
