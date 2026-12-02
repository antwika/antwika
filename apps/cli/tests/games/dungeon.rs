//! The dungeon game.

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
