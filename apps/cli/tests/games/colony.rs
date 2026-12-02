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
