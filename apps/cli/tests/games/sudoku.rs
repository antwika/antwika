//! The sudoku game.

use super::*;

/// Presses, one a tick from `tick` on, that move the cursor from
/// `from` to `to` and type `kind`.
fn go(from: usize, to: usize, kind: u32, tick: u64) -> Vec<InputEvent> {
    let down = (to / 9 + 9 - from / 9) % 9;
    let right = (to % 9 + 9 - from % 9) % 9;
    std::iter::repeat_n(3, down)
        .chain(std::iter::repeat_n(1, right))
        .chain([kind])
        .zip(tick..)
        .map(|(kind, tick)| key(tick, kind, true))
        .collect()
}

/// Runs until every press has been read.
fn play(
    world: World,
    schedule: &antwika_use_cases::wiring::Schedule,
    presses: Vec<InputEvent>,
) -> World {
    let last = presses
        .iter()
        .map(|press| press.tick + 1)
        .max()
        .unwrap_or(0);
    let ticks = last - world.tick();
    run(world, schedule, presses, ticks)
}

#[test]
fn makes_a_puzzle_whose_givens_agree_with_a_solved_grid() {
    let (world, schedule) = start("sudoku", None);
    let world = run(world, &schedule, vec![], 1);
    let cells = by_place(&world, "SudokuCell");
    assert_eq!(cells.len(), 81);
    assert_eq!(cells.iter().filter(|cell| cell[1] == 1).count(), 30);
    assert!(cells.iter().all(|cell| cell[1] == 0 || cell[0] == cell[2]));
    for group in 0..9 {
        let row: Vec<u32> = (0..9).map(|i| cells[group * 9 + i][2]).collect();
        let column: Vec<u32> = (0..9).map(|i| cells[i * 9 + group][2]).collect();
        let square: Vec<u32> = (0..9)
            .map(|i| cells[(group / 3 * 3 + i / 3) * 9 + group % 3 * 3 + i % 3][2])
            .collect();
        for mut digits in [row, column, square] {
            digits.sort();
            assert_eq!(digits, (1..=9).collect::<Vec<_>>());
        }
    }
}

#[test]
fn filling_in_the_solution_solves_it() {
    let (world, schedule) = start("sudoku", None);
    let world = run(world, &schedule, vec![], 1);
    let cells = by_place(&world, "SudokuCell");
    let mut presses: Vec<InputEvent> = Vec::new();
    let mut at = 0;
    for (index, cell) in cells.iter().enumerate().filter(|(_, cell)| cell[1] == 0) {
        let tick = presses.last().map_or(1, |press| press.tick + 1);
        presses.extend(go(at, index, 10 + cell[2], tick));
        at = index;
    }
    let world = play(world, &schedule, presses);
    assert!(
        by_place(&world, "SudokuCell")
            .iter()
            .all(|cell| cell[3] / 10 == 6)
    );
}

#[test]
fn marks_clashes_keeps_givens_and_clears() {
    let (world, schedule) = start("sudoku", None);
    let world = run(world, &schedule, vec![], 1);
    let cells = by_place(&world, "SudokuCell");
    // An empty cell and a given in its row.
    let empty = (0..81)
        .find(|&i| cells[i][1] == 0 && (0..9).any(|c| cells[i / 9 * 9 + c][1] == 1))
        .unwrap();
    let given = (0..9)
        .map(|c| empty / 9 * 9 + c)
        .find(|&i| cells[i][1] == 1)
        .unwrap();
    let clash = cells[given][0];
    let world = play(world, &schedule, go(0, empty, 10 + clash, 1));
    let cells = by_place(&world, "SudokuCell");
    assert_eq!(cells[empty][3], 50 + clash, "a clash under the cursor");
    assert_eq!(cells[given][3], clash, "the given is never marked");
    // A given cannot be typed over; 0 clears an entered digit.
    let tick = world.tick();
    let world = play(world, &schedule, go(empty, given, 11 + clash % 9, tick));
    assert_eq!(by_place(&world, "SudokuCell")[given][..2], [clash, 1]);
    let tick = world.tick();
    let world = play(world, &schedule, go(given, empty, 10, tick));
    assert_eq!(by_place(&world, "SudokuCell")[empty][0], 0);
}

#[test]
fn the_cursor_wraps_and_n_makes_a_new_puzzle() {
    let (world, schedule) = start("sudoku", None);
    let first = run(
        world,
        &schedule,
        vec![key(0, 0, true), key(0, 2, true), key(0, 99, true)],
        1,
    );
    assert_eq!(values(&first, "Sudoku")[0].1[0], 80);
    let second = run(first.clone(), &schedule, vec![key(1, 20, true)], 1);
    assert_ne!(
        by_place(&first, "SudokuCell"),
        by_place(&second, "SudokuCell")
    );
}

#[test]
fn waits_for_a_whole_board() {
    let board = r#"(name: "sudoku", entities: [(id: "board", components: {"Sudoku": {}})])"#;
    let (world, schedule) = start("sudoku", Some(board));
    let world = run(world, &schedule, vec![], 1);
    assert_eq!(values(&world, "Sudoku")[0].1[1], 0);
}
