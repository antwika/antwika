//! The gems game.

use super::*;

type Board = [[Option<u32>; 8]; 8];

/// A started game on a board of kinds, 0 to 5, or a to f for stars of
/// those kinds; `phase` 4 lets it settle first.
fn game_on(rows: [&str; 8], phase: u32) -> String {
    let entities = vec![
        format!(
            r#"(id: "game", components: {{"Gems": {{"started": Int(1), "phase": Int({phase}), "timer": Int(1)}}}})"#
        ),
        r#"(id: "score", components: {"Number": {"source": Int(0)}})"#.to_string(),
    ];
    let legend = |tile: char| {
        let (kind, star) = match tile {
            '0'..='5' => (u32::from(tile) - u32::from('0'), 0),
            'a'..='f' => (u32::from(tile) - u32::from('a'), 1),
            _ => return None,
        };
        Some(format!(
            r#""Gem": {{"kind": Int({kind}), "star": Int({star})}}, "Tile": {{"x": X(0), "y": Y(0)}}"#
        ))
    };
    world_from_map(
        "gems",
        entities,
        (&rows, 0),
        legend,
        &[readouts(0, (2, 8), 5)],
    )
}

/// Phase, timer, score, moves, chain, cursor x and y, and picked.
fn game(world: &World) -> Vec<u32> {
    values(world, "Gems")[0].1[1..9].to_vec()
}

/// The cell an entity's Tile keeps.
fn cell(world: &World, slot: u32) -> (i32, i32) {
    let tile = values(world, "Tile")
        .into_iter()
        .find(|(at, _)| *at == slot)
        .unwrap()
        .1;
    (tile[0].cast_signed(), tile[1].cast_signed())
}

fn board(world: &World) -> Board {
    let mut board = [[None; 8]; 8];
    for (slot, gem) in values(world, "Gem") {
        let (x, y) = cell(world, slot);
        if (0..8).contains(&x) && (0..8).contains(&y) {
            board[y as usize][x as usize] = Some(gem[0]);
        }
    }
    board
}

fn has_line(board: &Board) -> bool {
    (0..8).any(|a| {
        (0..6).any(|b| {
            let across = (0..3).map(|i| board[a][b + i]).collect::<Vec<_>>();
            let down = (0..3).map(|i| board[b + i][a]).collect::<Vec<_>>();
            [across, down]
                .iter()
                .any(|run| run[0].is_some() && run.iter().all(|kind| *kind == run[0]))
        })
    })
}

/// The first swap, cell and direction (1 right, 3 down), that makes a
/// line or, with `lines` false, does not.
fn swap(board: &Board, lines: bool) -> ((usize, usize), u32) {
    (0..8)
        .flat_map(|y| (0..8).flat_map(move |x| [((x, y), 1), ((x, y), 3)]))
        .find(|&((x, y), direction)| {
            let (nx, ny) = if direction == 1 {
                (x + 1, y)
            } else {
                (x, y + 1)
            };
            if nx > 7 || ny > 7 {
                return false;
            }
            let mut swapped = *board;
            swapped[y][x] = board[ny][nx];
            swapped[ny][nx] = board[y][x];
            has_line(&swapped) == lines
        })
        .unwrap()
}

/// Presses keys one a tick, then runs `after` more ticks.
fn press(
    mut world: World,
    schedule: &antwika_use_cases::wiring::Schedule,
    keys: &[u32],
    after: u64,
) -> World {
    for &kind in keys {
        let tick = world.tick();
        world = run(world, schedule, vec![key(tick, kind, true)], 1);
    }
    run(world, schedule, vec![], after)
}

/// The presses that move the cursor from the corner to `(x, y)`.
fn to(x: usize, y: usize) -> Vec<u32> {
    [vec![1; x], vec![3; y]].concat()
}

#[test]
fn the_board_fills_up_without_lines_and_waits_for_a_move() {
    let (world, schedule) = start("gems", None);
    let world = run(world, &schedule, vec![], 100);
    let board = board(&world);
    assert!(board.iter().flatten().all(Option::is_some), "full");
    assert!(!has_line(&board));
    assert_eq!(game(&world)[..4], [0, 0, 0, 0]);
    let (cursor, state) = values(&world, "Cursor")[0].clone();
    assert_eq!((cell(&world, cursor), state), ((0, 0), vec![0]));
}

#[test]
fn a_swap_without_a_line_goes_back_and_one_with_a_line_scores() {
    let (world, schedule) = start("gems", None);
    let world = run(world, &schedule, vec![], 100);
    let before = board(&world);
    // Off the board, a picked gem stays put; picked twice, it is put
    // down again.
    let world = press(world, &schedule, &[4, 0, 2, 4, 4], 0);
    assert_eq!(game(&world)[5..], [0, 0, 1]);
    assert_eq!(values(&world, "Cursor")[0].1, vec![1], "drawn picked up");
    let world = press(world, &schedule, &[4], 0);
    assert_eq!(game(&world)[7], 0);
    let ((x, y), direction) = swap(&before, false);
    let world = press(
        world,
        &schedule,
        &[to(x, y), vec![4, direction]].concat(),
        3,
    );
    assert_eq!(game(&world)[0], 1, "swapping");
    let world = run(world, &schedule, vec![], 20);
    assert_eq!(board(&world), before, "swapped back");
    assert_eq!(game(&world)[..4], [0, 0, 0, 0]);
    // Back to the corner, then a swap that lines up.
    let ((x2, y2), direction) = swap(&before, true);
    let home = [vec![0; x], vec![2; y]].concat();
    let world = press(
        world,
        &schedule,
        &[home, to(x2, y2), vec![4, direction]].concat(),
        300,
    );
    let state = game(&world);
    assert_eq!((state[0], state[3]), (0, 1));
    assert!(state[2] >= 30, "{state:?}");
    assert_eq!(readout(&world, 0), state[2].to_string());
    assert!(!has_line(&board(&world)));
}

#[test]
fn a_star_in_a_line_clears_its_row_and_column() {
    let rows = [
        "01234501", "23450123", "45012345", "01234501", "23450123", "45012345", "01f34501",
        "55400123",
    ];
    let (world, schedule) = start("gems", Some(&game_on(rows, 0)));
    let world = press(world, &schedule, &[to(2, 6), vec![4, 3]].concat(), 8);
    let state = game(&world);
    assert_eq!((state[0], state[2], state[3]), (3, 150, 1));
    let clearing = values(&world, "Gem")
        .iter()
        .filter(|(_, gem)| gem[2] == 1)
        .count();
    assert_eq!(clearing, 15, "the row and the column");
}

#[test]
fn four_in_a_line_leave_a_star_and_falling_gems_carry_the_chain_on() {
    // The 5 swapped down makes four 5s; the 3 above them then falls
    // in beside two more.
    let rows = [
        "01234501", "23450123", "45012345", "01234501", "23450123", "45012345", "01534501",
        "55453301",
    ];
    let (world, schedule) = start("gems", Some(&game_on(rows, 0)));
    let mut world = press(world, &schedule, &[to(2, 6), vec![4, 3]].concat(), 0);
    let mut chain = 0;
    for _ in 0..200 {
        world = run(world, &schedule, vec![], 1);
        chain = chain.max(game(&world)[4]);
    }
    assert!(chain >= 2, "a second line fell into place");
    assert!(game(&world)[2] >= 90, "{:?}", game(&world));
    assert!(values(&world, "Gem").iter().any(|(_, gem)| gem[1] == 1));
}

#[test]
fn a_board_without_a_move_is_shuffled() {
    let rows = [
        "01010101", "23232323", "01010101", "23232323", "01010101", "23232323", "01010101",
        "23232323",
    ];
    let (world, schedule) = start("gems", Some(&game_on(rows, 4)));
    let world = run(world, &schedule, vec![], 2);
    let board = board(&world);
    assert_eq!(game(&world)[0], 0);
    assert!(!has_line(&board));
    swap(&board, true);
}
