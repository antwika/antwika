//! The arcade games, driven by scripted key events through their real
//! compositions, some on small worlds made for one case.

use antwika_composition::compose;
use antwika_domain::input::InputEvent;
use antwika_domain::world::World;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::run_ticks;
use std::path::Path;

fn data() -> MemoryData {
    let arcade = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/arcade");
    MemoryData::new()
        .with_dir(&arcade.join("data"), "arcade/data")
        .with_dir(&arcade.join("compositions"), "arcade/compositions")
}

/// The game's world, with the world file replaced when `world` is given.
fn start(game: &str, world: Option<&str>) -> (World, antwika_use_cases::wiring::Schedule) {
    let mut data = data();
    if let Some(world) = world {
        data = data.with(&format!("arcade/data/worlds/{game}.ron"), world);
    }
    let instance = compose(
        &format!("arcade/compositions/{game}.ron"),
        &data,
        &mut antwika_cli::host(),
    )
    .unwrap();
    (instance.world, instance.schedule)
}

fn key(tick: u64, kind: u32, pressed: bool) -> InputEvent {
    InputEvent {
        tick,
        kind,
        words: vec![u32::from(pressed)],
    }
}

fn run(
    mut world: World,
    schedule: &antwika_use_cases::wiring::Schedule,
    inputs: Vec<InputEvent>,
    ticks: u64,
) -> World {
    world.push_inputs(inputs);
    run_ticks(world, schedule, None, ticks).unwrap()
}

/// The values of a component, slot by slot.
fn values(world: &World, component: &str) -> Vec<(u32, Vec<u32>)> {
    let set = world.set(world.component_id(component).unwrap()).unwrap();
    let words = set.words().max(1) as usize;
    set.slots()
        .iter()
        .copied()
        .zip(
            set.values()
                .chunks(words)
                .map(<[u32]>::to_vec)
                .chain(std::iter::repeat(vec![])),
        )
        .collect()
}

fn position(world: &World, slot: u32) -> (i32, i32) {
    let at = world
        .set(world.component_id("Position").unwrap())
        .unwrap()
        .get(slot)
        .unwrap();
    (at[0].cast_signed(), at[1].cast_signed())
}

fn count(world: &World, component: &str) -> usize {
    world
        .set(world.component_id(component).unwrap())
        .unwrap()
        .len()
}

mod pong {
    use super::*;

    fn paddles(world: &World) -> Vec<(i32, i32)> {
        values(world, "Paddle")
            .iter()
            .map(|(slot, _)| position(world, *slot))
            .collect()
    }

    #[test]
    fn paddles_follow_held_keys_and_stop_at_their_ends() {
        let (world, schedule) = start("pong", None);
        assert_eq!(paddles(&world), vec![(2, 13), (61, 13)]);
        // S held for 10 ticks moves the left paddle 5 tiles down.
        let moved = run(
            world,
            &schedule,
            vec![key(0, 5, true), key(10, 5, false), key(10, 2, true)],
            40,
        );
        assert_eq!(paddles(&moved), vec![(2, 18), (61, 1)]);
    }

    #[test]
    fn the_ball_bounces_off_a_paddle_in_its_way() {
        let (world, schedule) = start("pong", None);
        // The right paddle goes down to meet the ball.
        let world = run(world, &schedule, vec![key(0, 3, true)], 62);
        let ball = values(&world, "Ball")[0].1.clone();
        assert!(ball[2].cast_signed() < 0, "the ball heads left again");
        assert_eq!(values(&world, "Score")[0].1, vec![0, 0]);
    }

    #[test]
    fn a_missed_ball_scores_for_the_other_side_and_marks_the_point() {
        let (world, schedule) = start("pong", None);
        // Each serve goes toward the side that lost the point: unplayed,
        // the right side keeps losing.
        let world = run(world, &schedule, vec![], 1200);
        let score = values(&world, "Score")[0].1.clone();
        assert!(
            score[0] > 1 && score[1] == 0,
            "the left side scored: {score:?}"
        );
        assert_eq!(count(&world, "Point"), score[0] as usize);
    }

    #[test]
    fn a_ball_past_the_left_paddle_scores_for_the_right() {
        let pong = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/games/arcade/data/worlds/pong.ron"),
        )
        .unwrap();
        let leftward = pong.replace("\"vx\": FxBits(32768)", "\"vx\": FxBits(-32768)");
        assert_ne!(leftward, pong);
        let (world, schedule) = start("pong", Some(&leftward));
        let world = run(world, &schedule, vec![], 200);
        let score = values(&world, "Score")[0].1.clone();
        assert!(
            score[0] == 0 && score[1] > 0,
            "the right side scored: {score:?}"
        );
    }
}

mod breakout {
    use super::*;

    const ONE_BRICK: &str = r#"(
        name: "breakout",
        entities: [
            (id: "keyboard", components: {"Held": {"bits": Int(0)}}),
            (id: "paddle", at: (20, 34), components: {
                "Paddle": {"axis": Int(1), "length": Int(7), "minus": Int(0), "plus": Int(1), "min": Int(1), "max": Int(40)},
                "Position": {"x": X(0), "y": Y(0)}}),
            (id: "ball", at: (23, 30), components: {
                "Ball": {"x": FxBits(1507328), "y": FxBits(1966080), "vx": FxBits(16384), "vy": FxBits(-32768)},
                "Position": {"x": X(0), "y": Y(0)}}),
            (id: "brick", at: (32, 10), components: {"Brick": {"width": Int(3)}, "Position": {"x": X(0), "y": Y(0)}}),
        ],
    )"#;

    #[test]
    fn breaking_the_last_brick_brings_a_new_wall() {
        let (world, schedule) = start("breakout", Some(ONE_BRICK));
        assert_eq!(count(&world, "Brick"), 1);
        let world = run(world, &schedule, vec![], 45);
        assert_eq!(count(&world, "Brick"), 66);
    }

    #[test]
    fn the_paddle_moves_bounces_the_ball_and_loses_it() {
        let falling = ONE_BRICK.replace(
            "FxBits(16384), \"vy\": FxBits(-32768)",
            "FxBits(0), \"vy\": FxBits(32768)",
        );
        let (world, schedule) = start("breakout", Some(&falling));
        let bounced = run(world.clone(), &schedule, vec![], 10);
        assert!(
            values(&bounced, "Ball")[0].1[3].cast_signed() < 0,
            "bounced off the paddle"
        );
        // Moved away, the paddle misses: the ball is served again above it.
        let missed = run(world, &schedule, vec![key(0, 0, true)], 20);
        let paddle = values(&missed, "Paddle")[0].0;
        // Held keys reach the game a tick after they are pressed.
        assert_eq!(position(&missed, paddle), (11, 34));
        let ball = values(&missed, "Ball")[0].1.clone();
        assert!(ball[3].cast_signed() < 0, "served upward");
    }

    #[test]
    fn the_full_game_breaks_bricks() {
        let (world, schedule) = start("breakout", None);
        let world = run(world, &schedule, vec![], 600);
        assert!(count(&world, "Brick") < 66);
    }
}

mod snake {
    use super::*;

    fn layout(head: (i32, i32), segments: &[(i32, i32)], food: (i32, i32)) -> String {
        let parts: Vec<String> = segments
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!(r#"(id: "s{i}", at: ({x}, {y}), components: {{"Segment": {{"order": Int({i})}}, "Position": {{"x": X(0), "y": Y(0)}}}})"#))
            .collect();
        format!(
            r#"(name: "snake", entities: [
                (id: "keyboard", components: {{"Held": {{"bits": Int(0)}}}}),
                (id: "head", at: ({}, {}), components: {{"SnakeHead": {{"dir": Int(1), "length": Int(3), "steps": Int({})}}, "Position": {{"x": X(0), "y": Y(0)}}}}),
                (id: "food", at: ({}, {}), components: {{"Food": {{}}, "Position": {{"x": X(0), "y": Y(0)}}}}),
                {}
            ])"#,
            head.0,
            head.1,
            segments.len(),
            food.0,
            food.1,
            parts.join(", ")
        )
    }

    fn head(world: &World) -> ((i32, i32), Vec<u32>) {
        let (slot, value) = values(world, "SnakeHead")[0].clone();
        (position(world, slot), value)
    }

    #[test]
    fn moves_every_period_and_keeps_its_length() {
        let (world, schedule) = start("snake", None);
        let world = run(world, &schedule, vec![], 31);
        assert_eq!(head(&world).0, (26, 15));
        assert_eq!(count(&world, "Segment"), 2);
    }

    #[test]
    fn turns_but_never_straight_back() {
        let (world, schedule) = start("snake", None);
        let world = run(world, &schedule, vec![key(0, 0, true)], 13);
        assert_eq!(head(&world).0, (23, 15), "left is straight back: ignored");
        let world = run(
            world,
            &schedule,
            vec![key(13, 0, false), key(13, 2, true)],
            12,
        );
        assert_eq!(head(&world).0, (23, 13));
    }

    #[test]
    fn eats_grows_and_the_food_moves() {
        let (world, schedule) = start("snake", Some(&layout((20, 15), &[], (22, 15))));
        let world = run(world, &schedule, vec![], 13);
        assert_eq!(head(&world).1[1], 4);
        let food = values(&world, "Food")[0].0;
        assert_ne!(position(&world, food), (22, 15));
    }

    #[test]
    fn starts_over_after_a_wall_or_its_own_body() {
        let (world, schedule) = start("snake", Some(&layout((37, 15), &[(36, 15)], (5, 5))));
        let world = run(world, &schedule, vec![], 13);
        assert_eq!(head(&world).0, (21, 15), "back in the middle, one step on");
        assert_eq!(head(&world).1[1], 3);
        let (world, schedule) = start(
            "snake",
            Some(&layout((20, 15), &[(21, 15), (19, 15)], (5, 5))),
        );
        let world = run(world, &schedule, vec![], 1);
        assert_eq!(head(&world).0, (20, 15));
        assert_eq!(count(&world, "Segment"), 0);
    }
}

/// A component's values in reading order: by row, then column.
fn by_place(world: &World, component: &str) -> Vec<Vec<u32>> {
    let mut placed: Vec<((i32, i32), Vec<u32>)> = values(world, component)
        .into_iter()
        .map(|(slot, value)| {
            let (x, y) = position(world, slot);
            ((y, x), value)
        })
        .collect();
    placed.sort();
    placed.into_iter().map(|(_, value)| value).collect()
}

/// What the readouts of `source` spell, blanks dropped.
fn readout(world: &World, source: u32) -> String {
    let mut glyphs: Vec<(i32, u32)> = values(world, "Readout")
        .into_iter()
        .filter(|(_, value)| value[0] == source)
        .map(|(slot, value)| (position(world, slot).0, value[1]))
        .collect();
    glyphs.sort();
    glyphs
        .iter()
        .filter(|(_, glyph)| *glyph != 0)
        .map(|(_, glyph)| match glyph {
            1..=10 => char::from(b'0' + *glyph as u8 - 1),
            11 => '.',
            _ => ['K', 'M', 'B', 'T', 'Q'][*glyph as usize - 12],
        })
        .collect()
}

mod sudoku {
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
}

mod defense {
    use super::*;

    fn towers(world: &World) -> Vec<(i32, i32)> {
        let mut at: Vec<_> = values(world, "Tower")
            .iter()
            .map(|(slot, _)| position(world, *slot))
            .collect();
        at.sort();
        at
    }

    fn with_towers(at: &[(i32, i32)]) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/arcade/data/worlds/defense.ron");
        let towers: String = at
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!(r#"(id: "t{i}", at: ({x}, {y}), components: {{"Tower": {{}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#))
            .collect();
        std::fs::read_to_string(path).unwrap().replace(
            "        (id: \"cursor\"",
            &format!("        {towers}\n        (id: \"cursor\""),
        )
    }

    fn state(world: &World, component: &str) -> Vec<u32> {
        values(world, component)[0].1.clone()
    }

    #[test]
    fn builds_towers_at_the_cursor_while_gold_lasts() {
        // Presses in one tick come in order of kind: Space twice builds
        // once, the second press finding the tile taken.
        let (world, schedule) = start("defense", None);
        let world = run(world, &schedule, vec![key(0, 4, true), key(0, 4, true)], 1);
        assert_eq!(towers(&world), vec![(16, 15)]);
        // One a tick: Space twice, left, up, down, Space, then right
        // four times onto the castle and Space, which builds nothing.
        let (world, schedule) = start("defense", None);
        let presses = [4, 4, 0, 2, 3, 4, 1, 1, 1, 1, 4]
            .into_iter()
            .zip(0..)
            .map(|(kind, tick)| key(tick, kind, true))
            .collect();
        let world = run(world, &schedule, presses, 11);
        assert_eq!(towers(&world), vec![(15, 15), (16, 15)]);
        // 50 gold and one for the first tick, less 20 and 25.
        assert_eq!(state(&world, "Defense")[0], 6);
        assert_eq!(state(&world, "Cursor")[0], 1, "over the castle");
        let world = run(world, &schedule, vec![key(11, 0, true)], 1);
        assert_eq!(state(&world, "Cursor")[0], 2, "too poor");
        assert_eq!(readout(&world, 3), "30");
    }

    #[test]
    fn waves_march_on_the_castle() {
        let (world, schedule) = start("defense", None);
        let world = run(world, &schedule, vec![], 700);
        let hp = state(&world, "Castle")[0];
        assert!(hp < 20, "hurt: {hp}");
        assert_eq!(readout(&world, 0), hp.to_string());
    }

    #[test]
    fn towers_shoot_enemies_down_for_gold() {
        let ring = [(22, 13), (17, 18), (21, 18), (16, 12), (23, 17)];
        let (world, schedule) = start("defense", Some(&with_towers(&ring)));
        let defended = run(world, &schedule, vec![], 2500);
        let (world, schedule) = start("defense", None);
        let open = run(world, &schedule, vec![], 2500);
        // Undefended, the castle has fallen and started over by now.
        let (wave, gold) = (
            state(&defended, "Defense")[1],
            state(&defended, "Defense")[0],
        );
        let (open_wave, open_gold) = (state(&open, "Defense")[1], state(&open, "Defense")[0]);
        assert!(
            wave > open_wave && gold > open_gold,
            "{wave} {gold} against {open_wave} {open_gold}"
        );
        assert!(state(&defended, "Defense")[1] >= 4, "orcs come from wave 3");
    }

    #[test]
    fn a_fallen_castle_starts_everything_over() {
        let world = with_towers(&[(1, 28)]).replace(
            r#""Castle": {"hp": Int(20)}"#,
            r#""Castle": {"hp": Int(1)}"#,
        );
        let (mut world, schedule) = start("defense", Some(&world));
        while state(&world, "Castle")[0] == 1 {
            world = run(world, &schedule, vec![], 1);
        }
        assert_eq!(state(&world, "Castle")[0], 20);
        assert_eq!(count(&world, "Tower"), 0);
        assert_eq!(state(&world, "Defense")[..2], [50, 0]);
    }
}

mod dungeon {
    use super::*;

    fn generator(world: &World) -> Vec<u32> {
        values(world, "Dungeon")[0].1.clone()
    }

    #[test]
    fn grows_until_every_cell_is_one_tile() {
        let (world, schedule) = start("dungeon", None);
        let growing = run(world, &schedule, vec![], 20);
        assert!(
            by_place(&growing, "DungeonTile")
                .iter()
                .any(|tile| tile[1] >= 25)
        );
        let done = run(growing, &schedule, vec![], 300);
        assert!(generator(&done)[2] > 0);
        assert!(
            by_place(&done, "DungeonTile")
                .iter()
                .all(|tile| tile[0].count_ones() == 1 && tile[1] < 25)
        );
    }

    #[test]
    fn a_new_dungeon_grows_after_a_pause_or_on_space() {
        let (world, schedule) = start("dungeon", None);
        let later = run(world.clone(), &schedule, vec![], 600);
        assert_eq!(generator(&later)[1], 1);
        let asked = run(world, &schedule, vec![key(50, 0, true)], 51);
        assert_eq!(generator(&asked)[1..], [1, 0]);
    }
}

mod idle {
    use super::*;

    fn mine(world: &World) -> u64 {
        let value = values(world, "Mine")[0].1.clone();
        u64::from(value[0]) | u64::from(value[1]) << 32
    }

    #[test]
    fn digs_buys_and_produces() {
        let (world, schedule) = start("idle", None);
        let digs: Vec<InputEvent> = (0..20).map(|_| key(0, 6, true)).collect();
        let world = run(world, &schedule, digs, 1);
        assert_eq!(mine(&world), 20_000);
        assert_eq!(readout(&world, 0), "20");
        // A pickaxe for 15; the sixth producer is too dear.
        let world = run(world, &schedule, vec![key(1, 0, true), key(1, 5, true)], 1);
        let tiers = by_place(&world, "Tier");
        assert_eq!(tiers[0][1..4], [1, 18, 0]);
        assert_eq!(tiers[5][1], 0);
        assert_eq!(tiers[0][4], 6, "dim: 18 is more than 5");
        assert_eq!(readout(&world, 20), "18");
        assert_eq!(readout(&world, 35), "6");
        // A tenth of a gold piece a second, from the tick it was bought.
        let world = run(world, &schedule, vec![], 600);
        assert_eq!(mine(&world), 5000 + 601 * 100 / 60);
        assert_eq!(readout(&world, 10), "1");
    }
}

mod colony {
    use super::*;

    #[test]
    fn dwarves_mine_drink_eat_and_sleep_in_turn() {
        let (mut world, schedule) = start("colony", None);
        let walls = count(&world, "Wall");
        let dwarves = count(&world, "Dwarf");
        let mut tasks = vec![[false; 4]; dwarves];
        let mut worst = [0u32; 3];
        for _ in 0..120 {
            world = run(world, &schedule, vec![], 60);
            for (dwarf, (_, value)) in values(&world, "Dwarf").iter().enumerate() {
                tasks[dwarf][value[0] as usize] = true;
                for (need, worst) in value[5..8].iter().zip(&mut worst) {
                    *worst = (*worst).max(*need);
                }
            }
        }
        assert!(
            tasks.iter().all(|seen| seen.iter().all(|&seen| seen)),
            "{tasks:?}"
        );
        // Needs are seen to, never left to grow far past their limits.
        assert!(
            worst[0] < 1800 && worst[1] < 2500 && worst[2] < 3200,
            "{worst:?}"
        );
        let mined = values(&world, "Colony")[0].1[0];
        assert_eq!(count(&world, "Wall"), walls - mined as usize);
        assert_eq!(readout(&world, 0), mined.to_string());
        assert_eq!(readout(&world, 1), count(&world, "Food").to_string());
    }
}
