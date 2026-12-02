//! The defense game.

use super::*;

fn towers(world: &World) -> Vec<(i32, i32)> {
    let mut at: Vec<_> = values(world, "Tower")
        .iter()
        .map(|(slot, _)| {
            let tile = values(world, "Tile")
                .into_iter()
                .find(|(at, _)| at == slot)
                .unwrap()
                .1;
            (tile[0] as i32, tile[1] as i32)
        })
        .collect();
    at.sort();
    at
}

fn with_towers(at: &[(i32, i32)]) -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/defense/data/world.ron");
    let towers: String = at
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            entity_at(
                &format!("t{i}"),
                (x as usize, y as usize),
                r#""Tower": {}, "Tile": {"x": X(0), "y": Y(0)}, "Solid": {}"#,
            ) + ","
        })
        .collect();
    std::fs::read_to_string(path).unwrap().replace(
        "        (id: \"cursor\"",
        &format!("        {towers}\n        (id: \"cursor\""),
    )
}

fn state(world: &World, component: &str) -> Vec<u32> {
    values(world, component)[0].1.clone()
}

#[test]
fn builds_towers_at_the_cursor_while_gold_lasts() {
    // Presses in one tick come in order of kind: Space twice builds
    // once, the second press finding the tile taken.
    let (world, schedule) = start("defense", None);
    let world = run(world, &schedule, vec![key(0, 4, true), key(0, 4, true)], 1);
    assert_eq!(towers(&world), vec![(16, 15)]);
    // One a tick: Space twice, left, up, down, Space, then right
    // four times onto the castle and Space, which builds nothing.
    let (world, schedule) = start("defense", None);
    let presses = [4, 4, 0, 2, 3, 4, 1, 1, 1, 1, 4]
        .into_iter()
        .zip(0..)
        .map(|(kind, tick)| key(tick, kind, true))
        .collect();
    let world = run(world, &schedule, presses, 11);
    assert_eq!(towers(&world), vec![(15, 15), (16, 15)]);
    // 50 gold and one for the first tick, less 20 and 25.
    assert_eq!(state(&world, "Defense")[0], 6);
    assert_eq!(state(&world, "Cursor")[0], 1, "over the castle");
    let world = run(world, &schedule, vec![key(11, 0, true)], 1);
    assert_eq!(state(&world, "Cursor")[0], 2, "too poor");
    assert_eq!(readout(&world, 3), "30");
}

#[test]
fn waves_march_on_the_castle() {
    let (world, schedule) = start("defense", None);
    let world = run(world, &schedule, vec![], 700);
    let hp = state(&world, "Castle")[0];
    assert!(hp < 20, "hurt: {hp}");
    assert_eq!(readout(&world, 0), hp.to_string());
}

#[test]
fn towers_shoot_enemies_down_for_gold() {
    let ring = [(22, 13), (17, 18), (21, 18), (16, 12), (23, 17)];
    let (world, schedule) = start("defense", Some(&with_towers(&ring)));
    let defended = run(world, &schedule, vec![], 2500);
    let (world, schedule) = start("defense", None);
    let open = run(world, &schedule, vec![], 2500);
    // Undefended, the castle has fallen and started over by now.
    let (wave, gold) = (
        state(&defended, "Defense")[1],
        state(&defended, "Defense")[0],
    );
    let (open_wave, open_gold) = (state(&open, "Defense")[1], state(&open, "Defense")[0]);
    assert!(
        wave > open_wave && gold > open_gold,
        "{wave} {gold} against {open_wave} {open_gold}"
    );
    assert!(state(&defended, "Defense")[1] >= 4, "orcs come from wave 3");
}

#[test]
fn a_fallen_castle_starts_everything_over() {
    let world = with_towers(&[(1, 28)]).replace(
        r#""Castle": {"hp": Int(20)}"#,
        r#""Castle": {"hp": Int(1)}"#,
    );
    let (mut world, schedule) = start("defense", Some(&world));
    while state(&world, "Castle")[0] == 1 {
        world = run(world, &schedule, vec![], 1);
    }
    assert_eq!(state(&world, "Castle")[0], 20);
    assert_eq!(count(&world, "Tower"), 0);
    assert_eq!(state(&world, "Defense")[..2], [50, 0]);
}
