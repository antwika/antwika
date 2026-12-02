//! The pong game.

use super::*;

fn paddles(world: &World) -> Vec<(i32, i32)> {
    let tiles = values(world, "Tile");
    values(world, "Paddle")
        .iter()
        .map(|(slot, _)| {
            let tile = &tiles.iter().find(|(at, _)| at == slot).unwrap().1;
            (tile[0].cast_signed(), tile[1].cast_signed())
        })
        .collect()
}

/// The ball's speed across.
fn across(world: &World) -> i32 {
    let ball = values(world, "Ball")[0].0;
    values(world, "Velocity")
        .into_iter()
        .find(|(slot, _)| *slot == ball)
        .unwrap()
        .1[0]
        .cast_signed()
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
    assert!(across(&world) < 0, "the ball heads left again");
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
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/pong/data/world.ron"),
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
