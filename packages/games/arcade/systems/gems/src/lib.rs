//! Match three: an 8 by 8 board of gems of six kinds. The player moves a
//! cursor, picks a gem up and swaps it with a neighbor; a swap that lines
//! up three or more of a kind clears them, otherwise it is swapped back.
//! Gems above fall into the gaps and new ones fall in from the top; lines
//! they make clear too, each step of the chain scoring more. Four or more
//! in a line leave a star gem behind, which clears its whole row and
//! column when it is cleared. A board with no move left is shuffled.
//! Input kinds: 0 to 3 the cursor left, right, up and down (or, with a
//! gem picked up, the swap), 4 picks a gem up or puts it down.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::rng::random_u32;
use arcade_components::rules::{show, value_mut};
use arcade_components::{Gem, Gems, Position, Readout};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// The match-three kernel.
pub struct MatchThree;

/// The board's width and height, and kinds of gem.
const SIZE: i32 = 8;
const KINDS: u32 = 6;
/// Phases.
const WAITING: u32 = 0;
const SWAPPING: u32 = 1;
const SWAPPING_BACK: u32 = 2;
const CLEARING: u32 = 3;
const FALLING: u32 = 4;
/// Ticks a swap shows, cleared gems sparkle, and a gem takes to fall a
/// row.
const SWAP_TICKS: u32 = 8;
const CLEAR_TICKS: u32 = 15;
const FALL_TICKS: u32 = 3;
/// Points a cleared gem scores, times the step of the chain.
const POINTS: u32 = 10;
/// The pick key's input kind.
const PICK: u32 = 4;

/// Write positions, in `WRITES` order.
const GEM: u32 = 0;
const POSITION: u32 = 2;

/// Kinds by cell, `None` where no gem rests.
type Grid = [[Option<u32>; 8]; 8];

/// A gem as the kernel moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    slot: u32,
    gem: Gem,
    x: i32,
    y: i32,
}

fn inside(x: i32, y: i32) -> bool {
    (0..SIZE).contains(&x) && (0..SIZE).contains(&y)
}

fn cell(grid: &Grid, x: i32, y: i32) -> Option<u32> {
    let row = grid.get(usize::try_from(y).ok()?)?;
    *row.get(usize::try_from(x).ok()?)?
}

fn put(grid: &mut Grid, x: i32, y: i32, kind: Option<u32>) {
    if let Some(at) = usize::try_from(y)
        .ok()
        .and_then(|y| grid.get_mut(y))
        .and_then(|row| row.get_mut(usize::try_from(x).ok()?))
    {
        *at = kind;
    }
}

fn grid(pieces: &[Piece]) -> Grid {
    let mut grid = [[None; 8]; 8];
    for piece in pieces {
        put(&mut grid, piece.x, piece.y, Some(piece.gem.kind));
    }
    grid
}

/// Every line of three or more of a kind, as its cells.
fn lines(grid: &Grid) -> Vec<Vec<(i32, i32)>> {
    let mut found = Vec::new();
    for across in [true, false] {
        for a in 0..SIZE {
            let mut run: Vec<(i32, i32)> = Vec::new();
            for b in 0..=SIZE {
                let (x, y) = if across { (b, a) } else { (a, b) };
                let kind = cell(grid, x, y);
                let same = run
                    .first()
                    .is_some_and(|&(rx, ry)| kind.is_some() && cell(grid, rx, ry) == kind);
                if !same {
                    if run.len() >= 3 {
                        found.push(run.clone());
                    }
                    run.clear();
                }
                if kind.is_some() {
                    run.push((x, y));
                }
            }
        }
    }
    found
}

/// Whether some swap of neighbors makes a line.
fn has_move(grid: &Grid) -> bool {
    (0..SIZE).any(|y| {
        (0..SIZE).any(|x| {
            [(1, 0), (0, 1)].iter().any(|&(dx, dy)| {
                let (nx, ny) = (x.saturating_add(dx), y.saturating_add(dy));
                let mut swapped = *grid;
                let (a, b) = (cell(grid, x, y), cell(grid, nx, ny));
                put(&mut swapped, x, y, b);
                put(&mut swapped, nx, ny, a);
                inside(nx, ny) && !lines(&swapped).is_empty()
            })
        })
    })
}

/// A kind for a new gem at `(x, y)` that makes no line with the gems
/// already below it and to its left in `grid`.
fn fresh(grid: &Grid, x: i32, y: i32, random: impl Fn(u32) -> u32) -> u32 {
    let makes_line = |kind: u32| {
        let twice = |dx: i32, dy: i32| {
            (1..=2).all(|step| {
                cell(
                    grid,
                    x.saturating_add(dx.saturating_mul(step)),
                    y.saturating_add(dy.saturating_mul(step)),
                ) == Some(kind)
            })
        };
        twice(-1, 0) || twice(0, 1)
    };
    (0..16)
        .map(|attempt| random(attempt) % KINDS)
        .find(|&kind| !makes_line(kind))
        .unwrap_or(0)
}

/// Marks the lines on the board for clearing; the line through `focus`,
/// or else its middle gem, of four or more turns into a star instead.
/// Cleared stars take their row and column with them. Returns how many
/// gems are cleared.
fn clear(pieces: &mut [Piece], focus: &[(i32, i32)]) -> u32 {
    let found = lines(&grid(pieces));
    let mut cleared: BTreeSet<(i32, i32)> = found.iter().flatten().copied().collect();
    let mut stars = BTreeSet::new();
    for line in found.iter().filter(|line| line.len() >= 4) {
        let middle = line.get(line.len() / 2).copied().unwrap_or_default();
        let keep = line
            .iter()
            .copied()
            .find(|at| focus.contains(at))
            .unwrap_or(middle);
        stars.insert(keep);
    }
    // Stars cleared take their row and column, which may hold more.
    let mut blasted = BTreeSet::new();
    while let Some(&(x, y)) = cleared.iter().find(|at| {
        !blasted.contains(*at)
            && !stars.contains(*at)
            && pieces
                .iter()
                .any(|piece| (piece.x, piece.y) == **at && piece.gem.star == 1)
    }) {
        blasted.insert((x, y));
        cleared.extend((0..SIZE).flat_map(|i| [(i, y), (x, i)]));
    }
    let mut count = 0u32;
    for piece in pieces.iter_mut() {
        let at = (piece.x, piece.y);
        if stars.contains(&at) {
            piece.gem.star = 1;
        } else if cleared.contains(&at) {
            piece.gem.state = 1;
            count = count.saturating_add(1);
        }
    }
    count
}

impl CpuKernel for MatchThree {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let presses: Vec<u32> = kernel
            .inputs()
            .filter(|(_, words)| words.first() == Some(&1))
            .map(|(kind, _)| kind)
            .collect();
        let generations = kernel.generations();
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let entity = |slot: u32| {
            Entity::new(
                slot,
                generations
                    .get(usize::try_from(slot).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0),
            )
        };
        let mut commands = Vec::new();
        let [gems, states, positions, readouts] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = states.values.get_mut(..Gems::WORDS) else {
            return Ok(());
        };
        let mut game = Gems::read(state);
        let mut pieces: Vec<Piece> = gems
            .slots
            .iter()
            .zip(gems.values.chunks(Gem::WORDS))
            .filter_map(|(&slot, words)| {
                let at = Position::read(value_mut(positions, slot)?);
                Some(Piece {
                    slot,
                    gem: Gem::read(words),
                    x: at.x,
                    y: at.y,
                })
            })
            .collect();
        let spawn = |x: i32, y: i32, kind: u32, commands: &mut Vec<PluginCommand>| {
            let mut gem = [0; Gem::WORDS];
            Gem {
                kind,
                star: 0,
                state: 0,
                look: kind,
            }
            .write(&mut gem);
            let mut at = [0; Position::WORDS];
            Position { x, y }.write(&mut at);
            commands.push(PluginCommand::Spawn(vec![
                (GEM, gem.to_vec()),
                (POSITION, at.to_vec()),
            ]));
        };

        if game.started == 0 {
            // A board without lines, falling in from above.
            let mut start = [[None; 8]; 8];
            for y in (0..SIZE).rev() {
                for x in 0..SIZE {
                    let stream =
                        u32::try_from(y.saturating_mul(SIZE).saturating_add(x)).unwrap_or(0);
                    let kind = fresh(&start, x, y, |attempt| {
                        random_u32(seed, tick, stream, attempt)
                    });
                    put(&mut start, x, y, Some(kind));
                    spawn(x, y.saturating_sub(SIZE), kind, &mut commands);
                }
            }
            game.started = 1;
            (game.phase, game.timer) = (FALLING, FALL_TICKS);
        }

        game.timer = game.timer.saturating_sub(1);
        match game.phase {
            WAITING => {
                for &press in &presses {
                    let (dx, dy) = match press {
                        0 => (-1, 0),
                        1 => (1, 0),
                        2 => (0, -1),
                        3 => (0, 1),
                        _ => (0, 0),
                    };
                    let (x, y) = (
                        game.cursor_x.saturating_add(dx),
                        game.cursor_y.saturating_add(dy),
                    );
                    if press == PICK {
                        game.picked ^= 1;
                    } else if game.picked == 1 && game.phase == WAITING && inside(x, y) {
                        // Swap the picked gem with its neighbor.
                        let (from, to) = ((game.cursor_x, game.cursor_y), (x, y));
                        for piece in &mut pieces {
                            if (piece.x, piece.y) == from {
                                (piece.x, piece.y) = to;
                            } else if (piece.x, piece.y) == to {
                                (piece.x, piece.y) = from;
                            }
                        }
                        (game.from_x, game.from_y, game.to_x, game.to_y) = (from.0, from.1, x, y);
                        (game.phase, game.timer, game.picked) = (SWAPPING, SWAP_TICKS, 0);
                    } else if game.picked == 0 {
                        game.cursor_x = x.clamp(0, SIZE.saturating_sub(1));
                        game.cursor_y = y.clamp(0, SIZE.saturating_sub(1));
                    }
                }
            }
            SWAPPING if game.timer == 0 => {
                let swapped = [(game.from_x, game.from_y), (game.to_x, game.to_y)];
                let count = clear(&mut pieces, &swapped);
                if count > 0 {
                    game.moves = game.moves.saturating_add(1);
                    game.chain = 1;
                    game.score = game.score.saturating_add(count.saturating_mul(POINTS));
                    (game.phase, game.timer) = (CLEARING, CLEAR_TICKS);
                } else {
                    for piece in &mut pieces {
                        if (piece.x, piece.y) == swapped[0] {
                            (piece.x, piece.y) = swapped[1];
                        } else if (piece.x, piece.y) == swapped[1] {
                            (piece.x, piece.y) = swapped[0];
                        }
                    }
                    (game.phase, game.timer) = (SWAPPING_BACK, SWAP_TICKS);
                }
            }
            SWAPPING_BACK if game.timer == 0 => game.phase = WAITING,
            CLEARING if game.timer == 0 => {
                for piece in pieces.extract_if(.., |piece| piece.gem.state == 1) {
                    commands.push(PluginCommand::Despawn(entity(piece.slot)));
                }
                (game.phase, game.timer) = (FALLING, FALL_TICKS);
            }
            FALLING if game.timer == 0 => {
                game.timer = FALL_TICKS;
                // Bottom up, so a column falls together.
                pieces.sort_unstable_by_key(|piece| (Reverse(piece.y), piece.x));
                let mut taken: BTreeSet<(i32, i32)> =
                    pieces.iter().map(|piece| (piece.x, piece.y)).collect();
                let mut moved = false;
                for piece in &mut pieces {
                    let below = (piece.x, piece.y.saturating_add(1));
                    if below.1 < SIZE && !taken.contains(&below) {
                        taken.remove(&(piece.x, piece.y));
                        taken.insert(below);
                        piece.y = below.1;
                        moved = true;
                    }
                }
                for x in 0..SIZE {
                    if !taken.contains(&(x, 0)) && !taken.contains(&(x, -1)) {
                        let stream = u32::try_from(x).unwrap_or(0).saturating_add(64);
                        let kind = random_u32(seed, tick, stream, 0) % KINDS;
                        spawn(x, -1, kind, &mut commands);
                        moved = true;
                    }
                }
                if !moved {
                    // Settled: more lines carry the chain on; without
                    // them, wait for a move, shuffling if there is none.
                    let count = clear(&mut pieces, &[]);
                    if count > 0 {
                        game.chain = game.chain.saturating_add(1);
                        game.score = game.score.saturating_add(
                            count.saturating_mul(POINTS).saturating_mul(game.chain),
                        );
                        (game.phase, game.timer) = (CLEARING, CLEAR_TICKS);
                    } else {
                        if !has_move(&grid(&pieces)) {
                            let shuffled = (0..64u32)
                                .map(|attempt| {
                                    let mut again = pieces.clone();
                                    for piece in &mut again {
                                        piece.gem.kind =
                                            random_u32(seed, tick, piece.slot, attempt) % KINDS;
                                    }
                                    again
                                })
                                .find(|again| {
                                    let board = grid(again);
                                    lines(&board).is_empty() && has_move(&board)
                                });
                            pieces = shuffled.unwrap_or(pieces);
                        }
                        game.phase = WAITING;
                    }
                }
            }
            _ => {}
        }

        // How each gem is drawn.
        for piece in &mut pieces {
            let under =
                (piece.x, piece.y) == (game.cursor_x, game.cursor_y) && game.phase == WAITING;
            let cursor = if under {
                game.picked.saturating_add(1)
            } else {
                0
            };
            let variant = if piece.gem.state == 1 {
                2
            } else {
                piece.gem.star
            };
            piece.gem.look = piece
                .gem
                .kind
                .saturating_add(variant.saturating_mul(KINDS))
                .saturating_add(cursor.saturating_mul(KINDS).saturating_mul(3));
        }
        for piece in &pieces {
            value_mut(gems, piece.slot)
                .into_iter()
                .for_each(|words| piece.gem.write(words));
            value_mut(positions, piece.slot)
                .into_iter()
                .for_each(|words| {
                    Position {
                        x: piece.x,
                        y: piece.y,
                    }
                    .write(words);
                });
        }
        game.write(state);
        let shown = [u64::from(game.score), u64::from(game.moves)];
        show(
            readouts,
            |slot| value_mut(positions, slot).map(|words| Position::read(words).x),
            |source| {
                shown
                    .get(usize::try_from(source).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0)
            },
        );
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

static WRITES: [FfiStr; 4] = [
    FfiStr::new(Gem::NAME),
    FfiStr::new(Gems::NAME),
    FfiStr::new(Position::NAME),
    FfiStr::new(Readout::NAME),
];
static SCHEMAS: [SchemaEntry; 4] = [Gem::SCHEMA, Gems::SCHEMA, Position::SCHEMA, Readout::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("gems"),
    reads: FfiSlice::new(&[]),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<MatchThree>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_gems"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_abi::host::load_descriptor;
    use antwika_domain::schema::SchemaHash;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        let schemas: BTreeMap<String, SchemaHash> = SCHEMAS
            .iter()
            // SAFETY: static strings.
            .map(|entry| {
                (
                    unsafe { entry.component.as_str() }.unwrap().to_string(),
                    SchemaHash(entry.hash),
                )
            })
            .collect();
        // SAFETY: the descriptor is static.
        let plugin = unsafe { load_descriptor(descriptor(), &schemas, None) }.unwrap();
        Arc::clone(&plugin.systems[0])
    }

    /// A board from rows of kind digits, `.` for no gem.
    fn board(rows: [&str; 8]) -> Grid {
        let mut grid = [[None; 8]; 8];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                grid[y][x] = c.to_digit(10);
            }
        }
        grid
    }

    #[test]
    fn fails_without_its_written_columns_and_waits_for_a_game() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let mut writes: Vec<_> = [Gem::WORDS, Gems::WORDS, Position::WORDS, Readout::WORDS]
            .iter()
            .map(|&words| column(words as u32, &[]))
            .collect();
        run_system(system().as_ref(), &[], &mut writes, 0, &BTreeMap::new()).unwrap();
    }

    #[test]
    fn lines_moves_and_fresh_gems() {
        let grid = board([
            "0001....", "1.......", "1.......", "1.......", "........", "........", "........",
            "45454545",
        ]);
        assert_eq!(
            lines(&grid),
            vec![vec![(0, 0), (1, 0), (2, 0)], vec![(0, 1), (0, 2), (0, 3)]]
        );
        assert!(!has_move(&board([
            "01010101", "23232323", "01010101", "23232323", "01010101", "23232323", "01010101",
            "23232323",
        ])));
        assert!(has_move(&board([
            "00100000", "........", "........", "........", "........", "........", "........",
            "........",
        ])));
        // Two of a kind to the left and two below: a third would line up.
        let grid = board([
            "........", "........", "........", "........", "........", "..2.....", "..2.....",
            "11......",
        ]);
        assert_ne!(fresh(&grid, 2, 7, |attempt| attempt), 1);
        assert_ne!(fresh(&grid, 2, 4, |attempt| attempt + 2), 2);
        assert_eq!(fresh(&grid, 2, 4, |_| 2), 0, "gives up");
    }
}
