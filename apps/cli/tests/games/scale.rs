//! The colony at scale (D-126): how long its ticks take, and where the
//! time goes, with 50 and 200 dwarves. Run with
//! `cargo test --release -p antwika-cli --test games scale -- --ignored --nocapture`.

use super::*;
use antwika_use_cases::tick::{Timings, tick_timed};

/// The colony with `crowd` dwarves played for `ticks`: the time a tick
/// took on average, and each system's share.
fn measure(crowd: u32, ticks: u64) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../packages/games/colony/data/scenes/scale-{crowd}.ron"
    ));
    let text = std::fs::read_to_string(path).unwrap();
    timed(&format!("{crowd} dwarves"), Some(&text), ticks);
}

/// The colony of `world`, or its own, played for `ticks`, and where the
/// time went, as `label`.
fn timed(label: &str, world: Option<&str>, ticks: u64) {
    let (mut world, schedule) = start("colony", world);
    let mut timings = Timings::default();
    let began = std::time::Instant::now();
    for _ in 0..ticks {
        tick_timed(&mut world, &schedule, None, &mut timings).unwrap();
    }
    let total = began.elapsed();
    eprintln!(
        "{label}, {} entities: {:.2} ms a tick",
        world.entities().alive_count(),
        total.as_secs_f64() * 1000.0 / ticks as f64
    );
    let mut counts: Vec<(usize, String)> = world
        .schemas()
        .iter()
        .zip(world.sets())
        .map(|(schema, set)| (set.len(), schema.name.clone()))
        .collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    eprintln!("  most held: {:?}", &counts[..6]);
    // How deep the dwarves went: the deepest level a dwarf stands on,
    // and the stairs' (D-150).
    let places = values(&world, "Position");
    let level = |slot: u32| {
        places
            .iter()
            .find(|(at, _)| *at == slot)
            .map(|(_, place)| place[4].cast_signed())
    };
    let deepest = |component: &str| {
        values(&world, component)
            .iter()
            .filter_map(|&(slot, _)| level(slot))
            .max()
    };
    let vital: Vec<u32> = values(&world, "Vital")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let dead = values(&world, "Health")
        .iter()
        .filter(|(slot, health)| health[0] == 0 && vital.contains(slot))
        .count();
    eprintln!(
        "  deepest: a dwarf {:?}, a stair {:?}; mined {}; vital parts broken {dead}",
        deepest("Mind"),
        deepest("Stair"),
        values(&world, "Colony").first().map_or(0, |(_, c)| c[0])
    );
    for (name, took, runs) in timings.ranked().into_iter().take(16) {
        eprintln!(
            "  {name:>12}: {:>8.3} ms a tick, {:>5.1}%",
            took.as_secs_f64() * 1000.0 / ticks as f64,
            took.as_secs_f64() * 100.0 / total.as_secs_f64(),
        );
        let _ = runs;
    }
}

#[test]
#[ignore = "a measurement: run it on purpose"]
fn the_colony_at_fifty_and_two_hundred_dwarves() {
    measure(50, 600);
    measure(200, 300);
}

/// The colony as it starts, its earth 256 levels deep (D-150), played
/// for `TICKS` (default 600; an hour of play is 216,000): what digging
/// down costs a tick, and how deep the dwarves went.
#[test]
#[ignore = "a measurement: run it on purpose"]
fn the_colony_digging_down() {
    let ticks: u64 = std::env::var("TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(600);
    timed("the colony", None, ticks);
}

/// The colony of the world at the path in `CROWD`, made by `scripts/
/// worlds.py crowd <n> <path>`, in a cave as wide as the file says, played
/// for `TICKS` (default 60) after `WARM` ticks not timed (D-134, D-455).
#[test]
#[ignore = "a measurement: run it on purpose, with CROWD set"]
fn a_crowd_from_a_file() {
    let Ok(file) = std::env::var("CROWD") else {
        return;
    };
    let ticks: u64 = std::env::var("TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(60);
    let text = std::fs::read_to_string(file).unwrap();
    // The cave's size is the world's own, in its settings (D-455).
    let data = data().with("games/colony/data/world.ron", text.as_str());
    let began = std::time::Instant::now();
    let instance = compose(
        "games/colony/compositions/colony.ron",
        &data,
        &mut antwika_cli::host(),
    )
    .unwrap();
    eprintln!("composed in {:.1} s", began.elapsed().as_secs_f64());
    let (mut world, schedule) = (instance.world, instance.schedule);
    // `WARM` ticks first, not timed (D-455): a crowd's first ticks, each
    // dwarf seeing all about it for the first time, are not how it plays.
    let warm: u64 = std::env::var("WARM")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    let mut timings = Timings::default();
    for _ in 0..warm {
        tick_timed(&mut world, &schedule, None, &mut timings).unwrap();
    }
    eprintln!("WARMED");
    let mut timings = Timings::default();
    let began = std::time::Instant::now();
    for _ in 0..ticks {
        tick_timed(&mut world, &schedule, None, &mut timings).unwrap();
    }
    let total = began.elapsed();
    eprintln!(
        "{} entities: {:.2} ms a tick",
        world.entities().alive_count(),
        total.as_secs_f64() * 1000.0 / ticks as f64
    );
    for (name, took, _) in timings.ranked().into_iter().take(40) {
        eprintln!(
            "  {name:>12}: {:>8.3} ms a tick",
            took.as_secs_f64() * 1000.0 / ticks as f64
        );
    }
    let mut counts: Vec<(usize, String)> = world
        .schemas()
        .iter()
        .zip(world.sets())
        .map(|(schema, set)| (set.len(), schema.name.clone()))
        .collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    eprintln!("  most held: {:?}", &counts[..8]);
    // The same, however many cores worked it out (D-135).
    let sum = world.sets().iter().fold(0u64, |sum, set| {
        set.slots()
            .iter()
            .chain(set.values())
            .fold(sum, |sum, &word| {
                sum.wrapping_mul(31).wrapping_add(u64::from(word))
            })
    });
    eprintln!("  checksum: {sum:016x}");
    // What following the world costs an app that mirrors it (D-455): the
    // whole of it as a snapshot, written and read back.
    let began = std::time::Instant::now();
    let bytes = antwika_domain::snapshot::encode(&world);
    let wrote = began.elapsed();
    let began = std::time::Instant::now();
    let read = antwika_domain::snapshot::decode(&bytes).map(|world| world.tick());
    eprintln!(
        "  snapshot: {} MB, written in {:.1} ms, read in {:.1} ms ({read:?})",
        bytes.len() / 1_000_000,
        wrote.as_secs_f64() * 1000.0,
        began.elapsed().as_secs_f64() * 1000.0,
    );
}
