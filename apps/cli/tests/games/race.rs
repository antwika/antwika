//! The race game.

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
