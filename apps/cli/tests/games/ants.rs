//! The ants game, on the CPU; `commands.rs` checks the GPU agrees.

use super::*;
use antwika_domain::system_config::Placement;

fn start_on_cpu() -> (World, antwika_use_cases::wiring::Schedule) {
    let (world, schedule) = start("ants", None);
    (world, schedule.placed(Placement::Cpu))
}

#[test]
fn every_ant_and_the_nest_scent_the_same_tile_and_it_adds_up() {
    let (world, schedule) = start_on_cpu();
    let world = run(world, &schedule, vec![], 1);
    // All 1024 ants stand on the nest's middle tile, (9, 19), a tick
    // after setting off: 4096 / 17 each, and the nest's own 256.
    let nest = values(&world, "Scent")[19 * 64 + 9].1.clone();
    assert_eq!(nest, vec![0, 1024 * (4096 / 17) + 256]);
    let corner = values(&world, "Scent")[64 + 1].1.clone();
    assert_eq!(corner, vec![0, 0], "nobody there yet");
}

#[test]
fn ants_find_the_sugar_and_bring_it_home() {
    let (world, schedule) = start_on_cpu();
    let world = run(world, &schedule, vec![], 6000);
    let delivered = values(&world, "Hill")[0].1[0];
    assert!(delivered > 100, "{delivered}");
    assert!(
        values(&world, "Trail")
            .iter()
            .any(|(_, trail)| trail[2] > 4),
        "a trail toward the sugar"
    );
    let number = values(&world, "Number")[0].1[1];
    let world = run(world, &schedule, vec![], 1);
    assert_eq!(readout(&world, 0), number.to_string());
}
