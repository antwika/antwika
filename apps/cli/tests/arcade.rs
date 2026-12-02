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
