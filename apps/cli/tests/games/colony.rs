//! The colony game.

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
        }
        for (_, needs) in values(&world, "Needs") {
            for (need, worst) in needs.iter().zip(&mut worst) {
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
    let colony = values(&world, "Colony")[0].1.clone();
    let (mined, dug) = (colony[0], colony[1]);
    assert_eq!(count(&world, "Wall"), walls - mined as usize);
    // Gold was dug out and spent on meals, and none came from nowhere:
    // the purses, the till and this tick's sale, not yet in the till,
    // hold the ten each dwarf had and all that was dug.
    let held: u32 = values(&world, "Purse").iter().map(|(_, p)| p[0]).sum();
    let market = values(&world, "Market")[0].1.clone();
    let sale = values(&world, "Sale")[0].1.clone();
    assert!(dug > 0 && market[2] > 0, "dug {dug}, took {}", market[2]);
    assert_eq!(held + market[2] + sale[1], 10 * dwarves as u32 + dug);
    // The numbers, and a tick later the readouts showing them.
    let numbers: Vec<u32> = values(&world, "Number").iter().map(|(_, n)| n[1]).collect();
    assert_eq!(numbers[..2], [mined, held]);
    let world = run(world, &schedule, vec![], 1);
    for source in 0..4 {
        assert_eq!(
            readout(&world, source),
            numbers[source as usize].to_string()
        );
    }
}

/// The colony's world with every dwarf starving and holding `gold`, and
/// the stall holding `stock` meals.
fn starving(gold: u32, stock: u32) -> String {
    let mut world = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/colony/data/world.ron"),
    )
    .unwrap()
    .replace(
        r#""Purse": {"gold": Int(10)}"#,
        &format!(r#""Purse": {{"gold": Int({gold})}}"#),
    )
    .replace(
        r#""Market": {"stock": Int(6)"#,
        &format!(r#""Market": {{"stock": Int({stock})"#),
    );
    for hunger in [200, 1100, 600, 400, 1300] {
        world = world.replace(
            &format!(r#""hunger": Int({hunger})"#),
            r#""hunger": Int(1500)"#,
        );
    }
    world
}

#[test]
fn dwarves_that_cannot_pay_eat_mushrooms_and_a_sold_out_stall_turns_them_away() {
    // Broke, they eat the three mushrooms and buy nothing.
    let (world, schedule) = start("colony", Some(&starving(0, 6)));
    let world = run(world, &schedule, vec![], 400);
    assert_eq!(count(&world, "Food"), 0);
    assert_eq!(values(&world, "Market")[0].1[2], 0, "nothing sold");
    // One meal left and every dwarf can pay: all set off for it, one
    // eats it for three gold and two for each of the five meals the
    // stall is short, and the rest find it gone.
    let (world, schedule) = start("colony", Some(&starving(50, 1)));
    let world = run(world, &schedule, vec![], 300);
    let market = values(&world, "Market")[0].1.clone();
    assert_eq!((market[0], market[2]), (0, 3 + 5 * 2));
}

#[test]
fn meals_cost_more_as_the_stall_runs_low_and_it_brings_more_in() {
    // Every dwarf starving and rich: they empty the stall, the price
    // climbing as they do, and it fills up again in time.
    let (world, schedule) = start("colony", Some(&starving(500, 6)));
    let market = |world: &World| values(world, "Market")[0].1.clone();
    assert_eq!(market(&world)[..2], [6, 3]);
    let mut world = world;
    let mut prices = vec![3];
    while market(&world)[0] > 1 {
        world = run(world, &schedule, vec![], 1);
        prices.push(market(&world)[1]);
        assert!(world.tick() < 600, "never sold out: {:?}", market(&world));
    }
    assert!(
        prices.windows(2).all(|pair| pair[1] >= pair[0]),
        "{prices:?}"
    );
    assert!(*prices.last().unwrap() > 3);
    // Fed, nobody buys for a while: the stall fills and the price falls.
    let (low, high) = (market(&world)[0], market(&world)[1]);
    let world = run(world, &schedule, vec![], 1300);
    assert!(market(&world)[0] >= low + 2, "{:?}", market(&world));
    assert!(market(&world)[1] < high);
}
