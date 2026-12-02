//! The idle game.

use super::*;

fn mine(world: &World) -> u64 {
    let value = values(world, "Mine")[0].1.clone();
    u64::from(value[0]) | u64::from(value[1]) << 32
}

#[test]
fn digs_buys_and_produces() {
    let (world, schedule) = start("idle", None);
    let digs: Vec<InputEvent> = (0..20).map(|_| key(0, 6, true)).collect();
    // The readouts show the numbers a tick after the game sets them.
    let world = run(world, &schedule, digs, 2);
    assert_eq!(mine(&world), 20_000);
    assert_eq!(readout(&world, 0), "20");
    // A pickaxe for 15; the sixth producer is too dear.
    let world = run(world, &schedule, vec![key(2, 0, true), key(2, 5, true)], 2);
    let tiers = by_place(&world, "Tier");
    assert_eq!(tiers[0][1..4], [1, 18, 0]);
    assert_eq!(tiers[5][1], 0);
    assert_eq!(tiers[0][4], 6, "dim: 18 is more than 5");
    assert_eq!(readout(&world, 20), "18");
    assert_eq!(readout(&world, 35), "6");
    // A tenth of a gold piece a second, from the tick it was bought.
    let world = run(world, &schedule, vec![], 600);
    assert_eq!(mine(&world), 5000 + 602 * 100 / 60);
    assert_eq!(readout(&world, 10), "1");
}
