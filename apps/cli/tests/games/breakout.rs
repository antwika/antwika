//! The breakout game.

use super::*;

const ONE_BRICK: &str = r#"(
    name: "breakout",
    entities: [
        (id: "keyboard", components: {"Held": {"bits": Int(0)}}),
        (id: "paddle", at: (20, 34), components: {
            "Paddle": {"axis": Int(1), "length": Int(7), "minus": Int(0), "plus": Int(1), "min": Int(1), "max": Int(40)},
            "Tile": {"x": X(0), "y": Y(0)}, "Solid": {}, "Size": {"w": Int(7), "h": Int(1)},
            "Position": {"x": X(0), "y": Y(0)}}),
        (id: "ball", at: (23, 30), components: {
            "Ball": {},
            "Body": {"x": FxBits(1507328), "y": FxBits(1966080), "w": FxBits(65536), "h": FxBits(65536)},
            "Velocity": {"vx": FxBits(16384), "vy": FxBits(-32768)},
            "Contact": {}, "Bouncy": {}, "Kick": {},
            "Position": {"x": X(0), "y": Y(0)}}),
        (id: "brick", at: (32, 10), components: {"Brick": {}, "Solid": {}, "Size": {"w": Int(3), "h": Int(1)},
            "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),
    ],
)"#;

/// The ball's speed down the screen.
fn down(world: &World) -> i32 {
    let ball = values(world, "Ball")[0].0;
    values(world, "Velocity")
        .into_iter()
        .find(|(slot, _)| *slot == ball)
        .unwrap()
        .1[1]
        .cast_signed()
}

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
        "\"vx\": FxBits(16384), \"vy\": FxBits(-32768)",
        "\"vx\": FxBits(0), \"vy\": FxBits(32768)",
    );
    let (world, schedule) = start("breakout", Some(&falling));
    let bounced = run(world.clone(), &schedule, vec![], 10);
    assert!(down(&bounced) < 0, "bounced off the paddle");
    // Moved away, the paddle misses: the ball is served again above it.
    let missed = run(world, &schedule, vec![key(0, 0, true)], 20);
    let paddle = values(&missed, "Paddle")[0].0;
    // Held keys reach the game a tick after they are pressed.
    let tile = values(&missed, "Tile")
        .into_iter()
        .find(|(slot, _)| *slot == paddle)
        .unwrap()
        .1;
    assert_eq!(tile, vec![11, 34, 0]);
    assert!(down(&missed) < 0, "served upward");
}

#[test]
fn the_full_game_breaks_bricks() {
    let (world, schedule) = start("breakout", None);
    let world = run(world, &schedule, vec![], 600);
    assert!(count(&world, "Brick") < 66);
}
