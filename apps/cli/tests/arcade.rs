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
        let tile = |(x, y): (i32, i32)| (x as usize, y as usize);
        let mut entities = vec![
            r#"(id: "keyboard", components: {"Held": {"bits": Int(0)}})"#.to_string(),
            entity_at(
                "head",
                tile(head),
                &format!(
                    r#""SnakeHead": {{"dir": Int(1), "length": Int(3), "steps": Int({})}}"#,
                    segments.len()
                ),
            ),
            entity_at("food", tile(food), r#""Food": {}"#),
        ];
        entities.extend(segments.iter().enumerate().map(|(i, &at)| {
            entity_at(
                &format!("s{i}"),
                tile(at),
                &format!(r#""Segment": {{"order": Int({i})}}"#),
            )
        }));
        world_from_map("snake", entities, (&[], 0), |_| None, &[])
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

/// One entity of a world file: `components` and a position at `at`.
fn entity_at(id: &str, (x, y): (usize, usize), components: &str) -> String {
    format!(
        r#"(id: "{id}", at: ({x}, {y}), components: {{{components}, "Position": {{"x": X(0), "y": Y(0)}}}})"#
    )
}

/// `columns` readout glyphs showing `source`, the first at `at`.
fn readouts(source: u32, (x, y): (usize, usize), columns: usize) -> String {
    format!(
        r#"(id: "readout-{source}", template: "readout", at: ({x}, {y}), repeat: Some((columns: {columns}, rows: 1, step: (1, 0))), set: {{"Readout": {{"source": Int({source})}}}})"#
    )
}

/// A world of `entities`, more drawn as a map whose first row is at y
/// `top` (`legend` gives a tile's components, `None` for no entity), and
/// `instances`.
fn world_from_map(
    name: &str,
    mut entities: Vec<String>,
    (map, top): (&[&str], usize),
    mut legend: impl FnMut(char) -> Option<String>,
    instances: &[String],
) -> String {
    for (row, line) in map.iter().enumerate() {
        for (x, tile) in line.chars().enumerate() {
            if let Some(components) = legend(tile) {
                entities.push(entity_at(
                    &format!("tile-{x}-{row}"),
                    (x, row + top),
                    &components,
                ));
            }
        }
    }
    format!(
        r#"(name: "{name}", entities: [{}], instances: [{}])"#,
        entities.join(", "),
        instances.join(", ")
    )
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
            .map(|(i, &(x, y))| {
                entity_at(&format!("t{i}"), (x as usize, y as usize), r#""Tower": {}"#) + ","
            })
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

mod platformer {
    use super::*;

    /// A level from a map, its first row at y 1: G grass, M masonry, C a
    /// crate, o a coin, e a beetle, @ the hero, | the goal.
    fn level(map: &[&str]) -> String {
        let entities = vec![
            r#"(id: "keyboard", components: {"Held": {"bits": Int(0)}})"#.to_string(),
            r#"(id: "game", components: {"Platformer": {}})"#.to_string(),
        ];
        let legend = |tile| {
            let components = match tile {
                'G' => r#""Block": {"kind": Int(0)}"#,
                'M' => r#""Block": {"kind": Int(2)}"#,
                'C' => r#""Block": {"kind": Int(3)}"#,
                'o' => r#""Coin": {}"#,
                'e' => r#""Crawler": {}"#,
                '@' => r#""Hero": {}"#,
                '|' => r#""Goal": {}"#,
                _ => return None,
            };
            Some(format!(r#"{components}, "Level": {{}}"#))
        };
        world_from_map(
            "platformer",
            entities,
            (map, 1),
            legend,
            &[readouts(0, (2, 0), 3)],
        )
    }

    /// Started, phase, timer, lives, coins, banked, clears and camera.
    fn game(world: &World) -> Vec<u32> {
        values(world, "Platformer")[0].1.clone()
    }

    /// The hero's tile in the level, and its pose.
    fn hero(world: &World) -> ((i32, i32), u32) {
        let (slot, hero) = values(world, "Hero")[0].clone();
        let (x, y) = position(world, slot);
        ((x + game(world)[7] as i32, y), hero[4])
    }

    fn crawlers(world: &World) -> Vec<u32> {
        values(world, "Crawler")
            .iter()
            .map(|(_, value)| value[4])
            .collect()
    }

    #[test]
    fn the_hero_runs_and_jumps_while_the_level_scrolls_along() {
        let (world, schedule) = start("platformer", None);
        let world = run(
            world,
            &schedule,
            vec![key(0, 1, true), key(60, 1, false)],
            60,
        );
        assert!(matches!(hero(&world).1, 0 | 2), "runs right");
        // Let go, it slows to a stop.
        let world = run(world, &schedule, vec![], 30);
        let ((x, y), pose) = hero(&world);
        let camera = game(&world)[7] as i32;
        assert!(x > 8 && y == 13, "ran to {x}");
        assert_eq!(pose, 0);
        // The view keeps the hero a third of the way in, and the level
        // moves under it.
        assert_eq!(camera, x - 32 / 3);
        let grass = values(&world, "Level")
            .into_iter()
            .find(|(_, level)| level == &[0, 14])
            .unwrap()
            .0;
        assert_eq!(position(&world, grass), (-camera, 14));
        // Held, a jump goes higher than tapped.
        let peak = |mut world: World, release: u64| {
            let mut top = 13;
            let tick = world.tick();
            world.push_inputs(vec![key(tick, 2, true), key(tick + release, 2, false)]);
            for _ in 0..70 {
                world = run(world, &schedule, vec![], 1);
                top = top.min(hero(&world).0.1);
            }
            (top, hero(&world))
        };
        let (high, (landed, pose)) = peak(world.clone(), 30);
        let (low, _) = peak(world, 2);
        assert!(high < low && low < 13, "{high} {low}");
        assert_eq!((landed, pose), ((x, 13), 0), "back on the ground");
    }

    #[test]
    fn coins_and_crates_hit_from_below_pay_a_coin_each() {
        let map = [
            "..........",
            "..C.......",
            "..........",
            "..o.......",
            "..@......e",
            "GGGGGGGGGG",
        ];
        let (world, schedule) = start("platformer", Some(&level(&map)));
        let world = run(
            world,
            &schedule,
            vec![key(1, 2, true), key(40, 2, false)],
            80,
        );
        assert_eq!(game(&world)[4], 2);
        assert_eq!(readout(&world, 0), "2");
        assert!(
            values(&world, "Block")
                .iter()
                .any(|(_, block)| block == &[4])
        );
        let (slot, _) = values(&world, "Coin")[0].clone();
        assert!(position(&world, slot).1 < -100, "a coin taken is hidden");
        // Hurt by the beetle, the hero starts the level over: the coins
        // and the crate's coin are back.
        let world = run(world, &schedule, vec![], 200);
        assert_eq!(game(&world)[3..5], [2, 0]);
        assert!(
            values(&world, "Block")
                .iter()
                .any(|(_, block)| block == &[3])
        );
    }

    #[test]
    fn a_beetle_stomped_from_above_is_squashed_and_gone() {
        let map = [
            "..........",
            "..........",
            "....@.....",
            "....e.....",
            "GGGGGGGGGG",
        ];
        let (world, schedule) = start("platformer", Some(&level(&map)));
        let world = run(world, &schedule, vec![], 12);
        assert_eq!(crawlers(&world), vec![2]);
        assert_eq!(values(&world, "Crawler")[0].1[6], 2, "drawn flat");
        let world = run(world, &schedule, vec![], 40);
        assert_eq!(crawlers(&world), vec![3]);
        assert_eq!(game(&world)[1..4], [0, 0, 3], "unhurt");
    }

    #[test]
    fn beetles_hurt_from_the_side_and_three_hurts_end_the_game() {
        let map = ["@.........", "o.....e...", "GGGGGGGGGG"];
        let (world, schedule) = start("platformer", Some(&level(&map)));
        let world = run(world, &schedule, vec![], 20);
        assert_eq!(game(&world)[4], 1, "fell through a coin");
        let mut world = run(world, &schedule, vec![], 160);
        assert_eq!((game(&world)[1], hero(&world).1), (1, 6), "hurt");
        let mut lives = vec![3];
        for _ in 0..12 {
            world = run(world, &schedule, vec![], 60);
            lives.push(game(&world)[3]);
        }
        lives.dedup();
        assert_eq!(lives[..4], [3, 2, 1, 3], "the game starts over");
        assert_eq!(crawlers(&world), vec![1], "the beetle is back");
    }

    #[test]
    fn the_goal_clears_the_level_and_keeps_the_coins() {
        let map = ["@o.|......", "GGGGGGGGGG"];
        let (world, schedule) = start("platformer", Some(&level(&map)));
        // Left at the start of the level goes nowhere.
        let world = run(
            world,
            &schedule,
            vec![key(1, 0, true), key(10, 0, false)],
            10,
        );
        assert_eq!(hero(&world).0, (0, 1));
        let world = run(
            world,
            &schedule,
            vec![key(10, 1, true), key(40, 1, false)],
            40,
        );
        assert_eq!((game(&world)[1], hero(&world).1), (2, 7), "cheering");
        let world = run(world, &schedule, vec![], 130);
        let state = game(&world);
        assert_eq!((state[4], state[5], state[6]), (1, 1, 1));
        assert_eq!(values(&world, "Coin")[0].1, vec![0], "the coin is back");
    }

    #[test]
    fn falling_off_the_level_hurts_and_beetles_turn_at_walls_and_ledges() {
        let map = [
            "......M.e.",
            "......MMMM",
            "....e.....",
            "@.........",
            "GG........",
        ];
        let (world, schedule) = start("platformer", Some(&level(&map)));
        let mut world = world;
        let mut seen = vec![];
        for _ in 0..150 {
            world = run(world, &schedule, vec![], 1);
            let vx = values(&world, "Crawler")[0].1[2].cast_signed();
            seen.push(vx.signum());
        }
        seen.dedup();
        assert_eq!(
            seen[..4],
            [0, -1, 1, -1],
            "woke, turned at the wall, then the ledge"
        );
        let tick = world.tick();
        let world = run(world, &schedule, vec![key(tick, 1, true)], 90);
        assert_eq!(crawlers(&world)[1], 3, "fell off the level");
        assert_eq!(game(&world)[1], 1, "and so did the hero");
    }
}

mod race {
    use super::*;

    /// A race from a map: # tarmac, . grass, B a barrier, digits the
    /// waypoints in order, P the player's car and R a rival's, both on
    /// tarmac.
    fn track(map: &[&str], laps: u32) -> String {
        let entities = vec![
            r#"(id: "keyboard", components: {"Held": {"bits": Int(0)}})"#.to_string(),
            format!(r#"(id: "race", components: {{"Race": {{"laps": Int({laps})}}}})"#),
            entity_at("lamp", (0, 9), r#""Lamp": {"index": Int(0)}"#),
        ];
        let mut rivals = 0;
        let legend = |tile| match tile {
            '.' => Some(r#""Ground": {}"#.to_string()),
            'B' => Some(r#""Wall": {}"#.to_string()),
            'P' => Some(r#""Car": {}, "Level": {}"#.to_string()),
            'R' => {
                rivals += 1;
                Some(format!(
                    r#""Car": {{"driver": Int({rivals})}}, "Level": {{}}"#
                ))
            }
            '0'..='9' => Some(format!(r#""Waypoint": {{"order": Int({tile})}}"#)),
            _ => None,
        };
        let instances = [
            readouts(0, (0, 10), 3),
            readouts(1, (4, 10), 1),
            readouts(2, (6, 10), 1),
        ];
        world_from_map("race", entities, (map, 0), legend, &instances)
    }

    /// Phase, timer, time and cars finished.
    fn race(world: &World) -> Vec<u32> {
        values(world, "Race")[0].1[1..5].to_vec()
    }

    /// A car's values: x, y, speed, heading, wait, stuck, lap, next,
    /// place, driver and look.
    fn car(world: &World, driver: u32) -> Vec<u32> {
        values(world, "Car")
            .into_iter()
            .map(|(_, car)| car)
            .find(|car| car[8 + 1] == driver)
            .unwrap()
    }

    fn speed(car: &[u32]) -> i32 {
        car[2].cast_signed()
    }

    #[test]
    fn the_lights_count_down_and_then_the_rivals_race_three_laps() {
        let (world, schedule) = start("race", None);
        let lamps = |world: &World| -> Vec<u32> {
            by_place(world, "Lamp").iter().map(|lamp| lamp[1]).collect()
        };
        let world = run(world, &schedule, vec![], 70);
        assert_eq!(lamps(&world), vec![1, 0, 0]);
        let world = run(world, &schedule, vec![], 140);
        assert_eq!(lamps(&world), vec![1, 1, 1]);
        assert_eq!(speed(&car(&world, 1)), 0, "nobody starts early");
        let world = run(world, &schedule, vec![], 40);
        assert_eq!((race(&world)[0], lamps(&world)), (1, vec![2, 2, 2]));
        let world = run(world, &schedule, vec![], 60);
        assert_eq!(lamps(&world), vec![0, 0, 0]);
        // Unplayed, the player watches the rivals finish one by one.
        let world = run(world, &schedule, vec![], 2400);
        let places: Vec<u32> = (1..4).map(|driver| car(&world, driver)[8]).collect();
        let mut sorted = places.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![1, 2, 3], "{places:?}");
        assert_eq!(race(&world)[3], 3);
        assert_eq!(readout(&world, 1), "1", "the player's lap");
        assert_eq!(readout(&world, 2), "4", "and place");
        assert_eq!(readout(&world, 0), (race(&world)[2] / 60).to_string());
    }

    #[test]
    fn the_player_speeds_up_steers_brakes_and_backs_up() {
        let (world, schedule) = start("race", None);
        let world = run(world, &schedule, vec![key(241, 2, true)], 300);
        let ahead = car(&world, 0);
        assert!(speed(&ahead) > 6000, "{}", speed(&ahead));
        assert_eq!(ahead[10], 0, "drawn red, heading east");
        let world = run(
            world,
            &schedule,
            vec![key(300, 1, true), key(303, 1, false)],
            10,
        );
        assert_eq!(car(&world, 0)[3], 1, "one step right");
        let world = run(world, &schedule, vec![key(310, 2, false)], 10);
        let coasting = speed(&car(&world, 0));
        assert!(coasting < speed(&ahead) && coasting > 0);
        let world = run(world, &schedule, vec![key(320, 3, true)], 120);
        assert!(speed(&car(&world, 0)) < 0, "backing up");
    }

    #[test]
    fn grass_slows_a_car_and_barriers_bounce_it_back() {
        let map = ["P.........B", "BBBBBBBBBBB", "R....B.0...", "BBBBBBBBBBB"];
        let (world, schedule) = start("race", Some(&track(&map, 3)));
        let world = run(world, &schedule, vec![key(241, 2, true)], 360);
        let player = car(&world, 0);
        assert!(speed(&player) <= 5243, "held back on the grass");
        // Into the barrier at the end of the grass: thrown back.
        let world = run(world, &schedule, vec![], 600);
        assert!(car(&world, 0)[0].cast_signed() < 10 << 16);
        // The rival, its waypoint beyond a barrier, keeps backing off.
        let rival = car(&world, 1);
        assert!(rival[0].cast_signed() < 5 << 16, "{rival:?}");
    }

    #[test]
    fn the_player_finishing_ends_the_race_which_starts_over() {
        // One lap: past the finish (waypoint 1), back to waypoint 0, and
        // over the finish again.
        let map = ["##P#####0#####1####"];
        let (mut world, schedule) = start("race", Some(&track(&map, 1)));
        world = run(world, &schedule, vec![key(241, 2, true)], 242);
        let mut backing = false;
        while race(&world)[0] == 1 {
            let next = car(&world, 0)[7];
            let tick = world.tick();
            if next == 0 && !backing {
                world.push_inputs(vec![key(tick, 2, false), key(tick, 3, true)]);
                backing = true;
            } else if next == 1 && backing {
                world.push_inputs(vec![key(tick, 3, false), key(tick, 2, true)]);
                backing = false;
            }
            world = run(world, &schedule, vec![], 1);
            assert!(world.tick() < 3000, "never finished");
        }
        let finished = car(&world, 0);
        assert_eq!((finished[6], finished[8]), (1, 1));
        assert_eq!(readout(&world, 2), "1");
        let time = race(&world)[2];
        // Coasting, then the race starts over.
        let world = run(world, &schedule, vec![], 299);
        assert_eq!(race(&world)[..3], [2, 1, time]);
        let world = run(world, &schedule, vec![], 1);
        assert_eq!(race(&world), vec![0, 0, 0, 0]);
        let home = car(&world, 0);
        assert_eq!(
            (home[0], home[1], home[7], home[8]),
            ((2 << 16) + (1 << 15), 1 << 15, 1, 0)
        );
    }
}

mod gems {
    use super::*;

    type Board = [[Option<u32>; 8]; 8];

    /// A started game on a board of kinds, 0 to 5, or a to f for stars of
    /// those kinds; `phase` 4 lets it settle first.
    fn game_on(rows: [&str; 8], phase: u32) -> String {
        let entities = vec![format!(
            r#"(id: "game", components: {{"Gems": {{"started": Int(1), "phase": Int({phase}), "timer": Int(1)}}}})"#
        )];
        let legend = |tile: char| {
            let (kind, star) = match tile {
                '0'..='5' => (u32::from(tile) - u32::from('0'), 0),
                'a'..='f' => (u32::from(tile) - u32::from('a'), 1),
                _ => return None,
            };
            Some(format!(
                r#""Gem": {{"kind": Int({kind}), "star": Int({star})}}"#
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

    fn board(world: &World) -> Board {
        let mut board = [[None; 8]; 8];
        for (slot, gem) in values(world, "Gem") {
            let (x, y) = position(world, slot);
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
        let under = values(&world, "Gem")
            .into_iter()
            .find(|(slot, _)| position(&world, *slot) == (0, 0))
            .unwrap()
            .1;
        assert_eq!(under[3], under[0] + 18, "framed by the cursor");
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
}
