//! The platformer game.

use super::*;

/// A level from a map, its first row at y 1: G grass, M masonry, C a
/// crate, o a coin, e a beetle's start, @ the hero's, | the goal; both
/// ends of the map are solid.
fn level(map: &[&str]) -> String {
    let tile = r#""Tile": {"x": X(0), "y": Y(0)}"#;
    let mut entities = vec![
        r#"(id: "keyboard", components: {"Held": {"bits": Int(0)}})"#.to_string(),
        r#"(id: "game", components: {"Platformer": {}})"#.to_string(),
        r#"(id: "view", components: {"View": {}})"#.to_string(),
        r#"(id: "coins", components: {"Number": {"source": Int(0)}})"#.to_string(),
    ];
    let width = map[0].len();
    for y in 0..=map.len() {
        for x in [-1, width as i32] {
            entities.push(format!(
                r#"(id: "edge-{x}-{y}", at: ({x}, {y}), components: {{"Solid": {{}}, {tile}}})"#
            ));
        }
    }
    let legend = |c| {
        let components = match c {
            'G' => r#""Block": {"kind": Int(0)}, "Solid": {}, "Scrolls": {}"#,
            'M' => r#""Block": {"kind": Int(2)}, "Solid": {}, "Scrolls": {}"#,
            'C' => r#""Block": {"kind": Int(3)}, "Solid": {}, "Scrolls": {}"#,
            'o' => r#""Coin": {}, "Hide": {}, "Scrolls": {}"#,
            'e' => r#""Start": {"kind": Int(1)}"#,
            '@' => r#""Start": {"kind": Int(0)}"#,
            '|' => r#""Goal": {}, "Scrolls": {}"#,
            _ => return None,
        };
        Some(format!("{components}, {tile}"))
    };
    world_from_map(
        "platformer",
        entities,
        (map, 1),
        legend,
        &[readouts(0, (2, 0), 3)],
    )
}

/// Started, phase, timer, lives, coins, banked and clears.
fn game(world: &World) -> Vec<u32> {
    values(world, "Platformer")[0].1.clone()
}

/// The first column in view.
fn camera(world: &World) -> i32 {
    values(world, "View")[0].1[0].cast_signed()
}

/// A body's tile: the one under its middle.
fn body_tile(world: &World, slot: u32) -> (i32, i32) {
    let body = values(world, "Body")
        .into_iter()
        .find(|(at, _)| *at == slot)
        .unwrap()
        .1;
    let fx = |word: u32| word.cast_signed();
    (
        (fx(body[0]) + fx(body[2]) / 2) >> 16,
        (fx(body[1]) + fx(body[3]) / 2) >> 16,
    )
}

/// The hero's tile in the level, and its pose.
fn hero(world: &World) -> ((i32, i32), u32) {
    let (slot, hero) = values(world, "Hero")[0].clone();
    (body_tile(world, slot), hero[2])
}

/// Each beetle's state.
fn crawlers(world: &World) -> Vec<u32> {
    values(world, "Crawler")
        .iter()
        .map(|(_, value)| value[0])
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
    let camera = camera(&world);
    assert!(x > 8 && y == 13, "ran to {x}");
    assert_eq!(pose, 0);
    // The view keeps the hero a third of the way in, and the level
    // moves under it.
    assert_eq!(camera, x - 32 / 3);
    let grass = values(&world, "Tile")
        .into_iter()
        .find(|(slot, tile)| {
            tile == &[0, 14, 0] && values(&world, "Block").iter().any(|(b, _)| b == slot)
        })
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
    assert_eq!(values(&world, "Crawler")[0].1[2], 2, "drawn flat");
    let world = run(world, &schedule, vec![], 40);
    assert!(crawlers(&world).is_empty(), "gone");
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
    let mut world = run(world, &schedule, vec![], 1);
    // The first beetle's speed: one way, round at the wall, back at the
    // ledge.
    let beetle = values(&world, "Crawler")
        .into_iter()
        .map(|(slot, _)| slot)
        .find(|&slot| body_tile(&world, slot).0 == 8)
        .unwrap();
    let mut seen = vec![];
    for _ in 0..150 {
        world = run(world, &schedule, vec![], 1);
        let velocity = values(&world, "Velocity")
            .into_iter()
            .find(|(slot, _)| *slot == beetle)
            .unwrap()
            .1;
        seen.push(velocity[0].cast_signed().signum());
    }
    seen.retain(|&sign| sign != 0);
    seen.dedup();
    assert_eq!(seen[..3], [-1, 1, -1], "turned at the wall, then the ledge");
    assert_eq!(crawlers(&world).len(), 1, "the other fell off the level");
    let tick = world.tick();
    let world = run(world, &schedule, vec![key(tick, 1, true)], 90);
    assert_eq!(game(&world)[1], 1, "and so does the hero");
}
