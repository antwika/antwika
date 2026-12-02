//! The snake game.

use super::*;

fn layout(head: (i32, i32), segments: &[(i32, i32)], food: (i32, i32)) -> String {
    let tile = |(x, y): (i32, i32)| (x as usize, y as usize);
    let mut entities = vec![
        r#"(id: "keyboard", components: {"Held": {"bits": Int(0)}})"#.to_string(),
        entity_at(
            "head",
            tile(head),
            &format!(
                r#""SnakeHead": {{"dir": Int(1), "length": Int(3), "steps": Int({})}}, "Tile": {{"x": X(0), "y": Y(0)}}"#,
                segments.len()
            ),
        ),
        entity_at(
            "food",
            tile(food),
            r#""Food": {}, "Tile": {"x": X(0), "y": Y(0)}"#,
        ),
    ];
    entities.extend(segments.iter().enumerate().map(|(i, &at)| {
        entity_at(
            &format!("s{i}"),
            tile(at),
            &format!(r#""Segment": {{"order": Int({i})}}, "Tile": {{"x": X(0), "y": Y(0)}}"#),
        )
    }));
    world_from_map("snake", entities, (&[], 0), |_| None, &[])
}

/// Where an entity is: its Tile.
fn tile(world: &World, slot: u32) -> (i32, i32) {
    let tile = values(world, "Tile")
        .into_iter()
        .find(|(at, _)| *at == slot)
        .unwrap()
        .1;
    (tile[0].cast_signed(), tile[1].cast_signed())
}

fn head(world: &World) -> ((i32, i32), Vec<u32>) {
    let (slot, value) = values(world, "SnakeHead")[0].clone();
    (tile(world, slot), value)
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
    assert_ne!(tile(&world, food), (22, 15));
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
