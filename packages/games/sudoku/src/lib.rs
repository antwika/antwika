//! The sudoku system: makes a puzzle with one solution from the seed,
//! moves the cursor with the arrows, writes and clears digits with the
//! number keys, marks digits that clash with their row, column or box,
//! and colors the board when it is solved. Input kinds: 0 to 3 the
//! cursor left, right, up and down, 10 to 19 the digits 0 to 9 (0
//! clears), 20 a new puzzle. A cell is where its Tile says, and the
//! shared `place` draws it there (D-70).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::rng::random_u32;
use common_components::Tile;
use common_components::rules::presses;
use components::{Sudoku, SudokuCell};
use std::collections::BTreeSet;

/// The sudoku kernel.
pub struct SudokuGame;

/// Glyph styles: a digit's glyph is its style times 10 plus the digit.
const GIVEN: u32 = 0;
const ENTERED: u32 = 1;
const CLASH: u32 = 2;
const UNDER_CURSOR: u32 = 3;
const SOLVED: u32 = 6;

antwika_abi::reads! {
    /// The components `sudoku` reads.
    pub struct SudokuGameReads {
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `sudoku` writes.
    pub struct SudokuGameWrites {
        sudoku: crate::Sudoku,
        sudoku_cell: crate::SudokuCell,
    }
}

impl CpuKernel for SudokuGame {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SudokuGameReads::of(kernel);
        let positions = reading.tile;
        // Cells in reading order: rows by y, columns by x.
        let mut placed: Vec<(i32, i32, u32)> = positions
            .slots
            .iter()
            .zip(positions.values.chunks(Tile::WORDS))
            .map(|(&slot, words)| {
                let at = Tile::read(words);
                (at.y, at.x, slot)
            })
            .collect();
        let events = presses(kernel);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let Some(SudokuGameWrites {
            sudoku: boards,
            sudoku_cell: cells,
            ..
        }) = SudokuGameWrites::of(kernel)
        else {
            return Err(1);
        };
        placed.retain(|(_, _, slot)| cells.slots.binary_search(slot).is_ok());
        let (Some(board), true) = (boards.values.get_mut(..Sudoku::WORDS), placed.len() == 81)
        else {
            return Ok(());
        };
        placed.sort_unstable();
        let order: Vec<usize> = placed
            .iter()
            .filter_map(|(_, _, slot)| cells.slots.binary_search(slot).ok())
            .collect();
        let mut sudoku = Sudoku::read(board);
        let mut chunks: Vec<&mut [u32]> = cells.values.chunks_mut(SudokuCell::WORDS).collect();
        let mut grid: Vec<SudokuCell> = order
            .iter()
            .map(|&index| SudokuCell::read(chunks[index]))
            .collect();
        for kind in events {
            match kind {
                0..=3 => sudoku.cursor = moved(sudoku.cursor, kind),
                10..=19 => {
                    let cell = &mut grid[usize::try_from(sudoku.cursor).unwrap_or(0).min(80)];
                    if !cell.given {
                        cell.digit = kind.saturating_sub(10);
                    }
                }
                20 => sudoku.ready = false,
                _ => {}
            }
        }
        if !sudoku.ready {
            let mut count = 0u32;
            let mut random = |below: usize| {
                count = count.saturating_add(1);
                usize::try_from(random_u32(seed, tick, 0, count))
                    .unwrap_or(0)
                    .checked_rem(below)
                    .unwrap_or(0)
            };
            let (puzzle, solution) =
                make_puzzle(&mut random, usize::try_from(sudoku.clues).unwrap_or(81));
            for (cell, (digit, answer)) in grid.iter_mut().zip(puzzle.iter().zip(solution)) {
                *cell = SudokuCell {
                    digit: u32::from(*digit),
                    given: *digit != 0,
                    solution: u32::from(answer),
                    glyph: 0,
                };
            }
            sudoku.ready = true;
        }
        let digits: Vec<u8> = grid
            .iter()
            .map(|cell| u8::try_from(cell.digit).unwrap_or(0))
            .collect();
        let clashes = clashes(&digits);
        let solved = digits.iter().all(|&digit| digit != 0) && clashes.is_empty();
        for (index, cell) in grid.iter_mut().enumerate() {
            let style = if solved {
                SOLVED
            } else {
                let base = if cell.given {
                    GIVEN
                } else if clashes.contains(&index) {
                    CLASH
                } else {
                    ENTERED
                };
                let cursor = index == usize::try_from(sudoku.cursor).unwrap_or(0);
                base.saturating_add(if cursor { UNDER_CURSOR } else { 0 })
            };
            cell.glyph = style.saturating_mul(10).saturating_add(cell.digit.min(9));
        }
        for (cell, &index) in grid.iter().zip(&order) {
            cell.write(chunks[index]);
        }
        sudoku.write(board);
        Ok(())
    }
}

/// The cursor moved one cell left, right, up or down (kinds 0 to 3),
/// wrapping around the board.
fn moved(cursor: u32, kind: u32) -> u32 {
    let (row, column) = (cursor / 9 % 9, cursor % 9);
    let (row, column) = match kind {
        0 => (row, column.saturating_add(8) % 9),
        1 => (row, column.saturating_add(1) % 9),
        2 => (row.saturating_add(8) % 9, column),
        _ => (row.saturating_add(1) % 9, column),
    };
    row.saturating_mul(9).saturating_add(column)
}

/// The cells, in reading order, whose digit another cell in their row,
/// column or box repeats; givens are never marked.
fn clashes(digits: &[u8]) -> BTreeSet<usize> {
    let mut marked = BTreeSet::new();
    for a in 0..81 {
        for b in 0..81 {
            if a != b && digits[a] != 0 && digits[a] == digits[b] && sees(a, b) {
                marked.insert(a);
            }
        }
    }
    marked
}

/// Whether two cells share a row, a column or a box.
fn sees(a: usize, b: usize) -> bool {
    a / 9 == b / 9 || a % 9 == b % 9 || (a / 27 == b / 27 && a % 9 / 3 == b % 9 / 3)
}

/// A puzzle with one solution and as few givens as reach `clues`, and its
/// solution: a solved grid shuffled with `random`, emptied cell by cell
/// while the solution stays the only one.
fn make_puzzle(random: &mut impl FnMut(usize) -> usize, clues: usize) -> ([u8; 81], [u8; 81]) {
    let mut shuffled = |count: usize| {
        let mut items: Vec<usize> = (0..count).collect();
        for i in (1..count).rev() {
            items.swap(i, random(i.saturating_add(1)));
        }
        items
    };
    let symbols = shuffled(9);
    let (bands, stacks) = (shuffled(3), shuffled(3));
    let rows: Vec<usize> = bands
        .iter()
        .flat_map(|band| {
            shuffled(3)
                .into_iter()
                .map(move |row| band.saturating_mul(3).saturating_add(row))
        })
        .collect();
    let columns: Vec<usize> = stacks
        .iter()
        .flat_map(|stack| {
            shuffled(3)
                .into_iter()
                .map(move |column| stack.saturating_mul(3).saturating_add(column))
        })
        .collect();
    let mut solution = [0u8; 81];
    for (index, cell) in solution.iter_mut().enumerate() {
        let (row, column) = (rows[index / 9], columns[index % 9]);
        let base = row
            .saturating_mul(3)
            .saturating_add(row / 3)
            .saturating_add(column)
            % 9;
        *cell = u8::try_from(symbols[base].saturating_add(1)).unwrap_or(1);
    }
    let mut puzzle = solution;
    let mut left = 81;
    for index in shuffled(81) {
        if left <= clues {
            break;
        }
        let digit = puzzle[index];
        puzzle[index] = 0;
        if solutions(&mut puzzle.clone(), 2) == 1 {
            left = left.saturating_sub(1);
        } else {
            puzzle[index] = digit;
        }
    }
    (puzzle, solution)
}

/// How many solutions a grid has, counting no further than `limit`.
fn solutions(grid: &mut [u8; 81], limit: u32) -> u32 {
    let candidates = |grid: &[u8; 81], index: usize| {
        (0..81)
            .filter(|&other| sees(index, other))
            .fold(0b11_1111_1110u16, |mask, other| {
                mask & !(1u16 << grid[other])
            })
    };
    let best = (0..81)
        .filter(|&index| grid[index] == 0)
        .map(|index| (candidates(grid, index), index))
        .min_by_key(|(mask, _)| mask.count_ones());
    let Some((mask, index)) = best else { return 1 };
    let mut found = 0;
    for digit in 1..=9u8 {
        if mask & (1 << digit) != 0 && found < limit {
            grid[index] = digit;
            found = found.saturating_add(solutions(grid, limit.saturating_sub(found)));
        }
    }
    grid[index] = 0;
    found
}

static SCHEMAS: [SchemaEntry; 3] = [Tile::SCHEMA, Sudoku::SCHEMA, SudokuCell::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("sudoku"),
    reads: FfiSlice::new(&SudokuGameReads::NAMES),
    writes: FfiSlice::new(&SudokuGameWrites::NAMES),
    spawns: FfiSlice::new(&SudokuGameWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<SudokuGame>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_sudoku"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(
            run_system(
                system().as_ref(),
                &[column(Tile::WORDS as u32, &[])],
                &mut [],
                0,
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn every_puzzle_has_one_solution() {
        for seed in 0..5usize {
            let mut count = seed;
            let mut random = |below: usize| {
                count = count
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (count >> 33) % below
            };
            let (mut puzzle, solution) = make_puzzle(&mut random, 24);
            assert!(
                puzzle
                    .iter()
                    .zip(solution)
                    .all(|(given, answer)| *given == 0 || *given == answer)
            );
            assert_eq!(solutions(&mut puzzle, 2), 1);
        }
        assert_eq!(solutions(&mut [0; 81], 2), 2);
    }
}
