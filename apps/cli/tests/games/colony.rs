//! The colony game.

use super::*;

/// How much of `kind` each dwarf's body holds.
fn levels(world: &World, kind: &str) -> Vec<u32> {
    let dwarves = values(world, "Mind");
    values(world, kind)
        .into_iter()
        .filter(|(slot, _)| dwarves.iter().any(|(dwarf, _)| dwarf == slot))
        .map(|(_, held)| held[0])
        .collect()
}

/// Each dwarf's energy.
fn energies(world: &World) -> Vec<u32> {
    levels(world, "Energy")
}

/// Every coin in the world, in every stack of them.
fn coins(world: &World) -> usize {
    values(world, "Stack")
        .iter()
        .filter(|(_, stack)| stack[0] == kind_number("coin"))
        .map(|(_, stack)| stack[1] as usize)
        .sum()
}

#[test]
fn the_ground_past_the_colonys_edge_is_rock() {
    // The surface is 40 by 30 (`data/world.ron`), but its chunks are 16
    // across and run on to 48 by 32. A woodcutter once walked out past
    // the edge, where no path back was looked for, and died of thirst
    // there: every tile past the edge, on every level, is rock (D-181).
    let (world, _) = start("colony", None);
    let (width, height) = (40, 30);
    let mut beyond = 0;
    for (_, chunk) in values(&world, "Chunk") {
        let (cx, cy) = (chunk[0] as i32, chunk[1] as i32);
        for row in 0..16 {
            for column in 0..16 {
                let (x, y) = (cx * 16 + column, cy * 16 + row);
                if x >= width || y >= height {
                    beyond += 1;
                    let rows = chunk[4 + row as usize];
                    assert_eq!(rows >> column & 1, 1, "rock at {x},{y}");
                }
            }
        }
    }
    assert!(beyond > 0, "the chunks run past the edge");
}

#[test]
fn what_systems_keep_between_ticks_never_changes_what_happens() {
    // The same colony, digging and walking, run once as one world, and
    // once as a fresh copy each tick, whose lineage is new, so that
    // nothing walk kept carries over (D-86): every tick alike.
    let (world, schedule) = start("colony", None);
    let mut kept = world.clone();
    let mut cold = world;
    // Long enough to dig the first tile, with the workshops in their bays
    // (D-292).
    for tick in 0..1100 {
        kept = run(kept, &schedule, vec![], 1);
        cold = run(cold.clone(), &schedule, vec![], 1);
        assert!(kept == cold, "they parted at tick {tick}");
    }
    let mined = values(&kept, "Colony")[0].1[0];
    assert!(mined > 0, "the ground changed under the cache");
}

/// The colony, sown from `seed` instead of its own.
fn seeded(seed: u64) -> (World, antwika_use_cases::wiring::Schedule) {
    let path = "games/colony/compositions/colony.ron";
    let composition = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/compositions/colony.ron"),
    )
    .unwrap();
    let sown = composition.replacen("seed: 1,", &format!("seed: {seed},"), 1);
    assert!(sown.contains(&format!("seed: {seed},")));
    let data = data().with(path, sown.as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    (instance.world, instance.schedule)
}

/// How a colony fared, looked at every ten seconds: its broken vital
/// parts are its dead.
#[derive(Debug, Default)]
struct Fared {
    /// Vital parts broken at the end.
    dead: usize,
    /// Looks at which some dwarf had no water left.
    dry: usize,
    /// Looks at which a dwarf lay spent as it had at the look before.
    left_spent: usize,
    /// The most offers and wants ever heard at a look (D-139).
    bartered: usize,
    /// Looks at which some dwarf was striking a deal.
    dealing: usize,
    /// Whether no coin was lost; coins are minted (D-172).
    coins_kept: bool,
}

fn fare(seed: u64, looks: usize) -> (Fared, Vec<i32>) {
    let (mut world, schedule) = seeded(seed);
    let dwarves: Vec<u32> = values(&world, "Mind")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let mut fared = Fared {
        coins_kept: true,
        ..Fared::default()
    };
    let mut spent_before: Vec<u32> = Vec::new();
    let start = coins(&world);
    for _ in 0..looks {
        world = run(world, &schedule, vec![], 600);
        let water = levels(&world, "Water");
        fared.dry += usize::from(water.iter().take(dwarves.len()).any(|&water| water == 0));
        let spent: Vec<u32> = energies(&world)
            .iter()
            .zip(&dwarves)
            .filter(|(energy, _)| **energy == 0)
            .map(|(_, &dwarf)| dwarf)
            .collect();
        fared.left_spent += spent
            .iter()
            .filter(|dwarf| spent_before.contains(dwarf))
            .count();
        spent_before = spent;
        // Coins are minted into the coffer (D-172), sooner now that bars
        // asked for go to picks and the rest to the mint (D-190): none is
        // ever lost.
        fared.coins_kept &= coins(&world) >= start;
        let heard = values(&world, "Heard")
            .iter()
            .filter(|(_, heard)| heard[4] == OFFER_TOPIC || heard[4] == WANT_TOPIC)
            .count();
        fared.bartered = fared.bartered.max(heard);
        let deal = values(&world, "Mind")
            .iter()
            .any(|(_, dwarf)| dwarf[0] == word("tasks", "deal"));
        fared.dealing += usize::from(deal);
    }
    let broken: Vec<u32> = values(&world, "Health")
        .iter()
        .filter(|(_, health)| health[0] == 0)
        .map(|(slot, _)| *slot)
        .collect();
    fared.dead = values(&world, "Vital")
        .iter()
        .filter(|(slot, _)| broken.contains(slot))
        .count();
    let moods = values(&world, "Mood")
        .iter()
        .map(|(_, mood)| mood[0] as i32)
        .collect();
    (fared, moods)
}

#[test]
#[ignore = "slow: `cargo xtask check` runs it, or `--include-ignored`"]
fn the_colony_fares_well_across_seeds() {
    // Five minutes of the colony from each of four seeds, looked at every
    // ten seconds (D-103), the seeds side by side: nobody dies, runs dry
    // or lies spent at two looks running; no coin is lost, though the
    // mint makes more (D-172); and the dwarves trade aloud (D-139).
    let runs: Vec<_> = (1..=4)
        .map(|seed| std::thread::spawn(move || (seed, fare(seed, 30))))
        .collect();
    for run in runs {
        let (seed, (fared, moods)) = run.join().unwrap();
        assert!(
            fared.dead == 0 && fared.dry == 0 && fared.left_spent == 0,
            "seed {seed}: {fared:?}"
        );
        assert!(
            fared.coins_kept && fared.bartered > 0,
            "seed {seed}: {fared:?}"
        );
        // Their moods are not all at the bottom.
        assert!(
            moods.iter().any(|&mood| mood > -500),
            "seed {seed}: {moods:?}"
        );
    }
}

#[test]
fn the_catalogue_numbers_every_kind_and_the_appearance_draws_and_names_each() {
    // The world's kinds are numbered 0 on without a gap, and the
    // appearance has a tile and a name for each, in that order (D-109).
    let (world, _) = start("colony", None);
    let mut numbers: Vec<u32> = values(&world, "Kind")
        .iter()
        .map(|(_, kind)| kind[0])
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (0..numbers.len() as u32).collect::<Vec<_>>());
    let appearance = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/data/appearance.ron"),
    )
    .unwrap();
    let lists: Vec<usize> = appearance
        .split(r#"(component: "Stack", field: "kind", values: ["#)
        .skip(1)
        .map(|rest| rest.split(']').next().unwrap().matches('"').count() / 2)
        .collect();
    assert_eq!(
        lists,
        vec![numbers.len(); 2],
        "a tile and a name for each kind"
    );
}

/// The colony with its composition's `edits` made, each a text and what
/// it becomes.
fn composed(edits: &[(&str, &str)]) -> (World, antwika_use_cases::wiring::Schedule) {
    let path = "games/colony/compositions/colony.ron";
    let mut composition = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/compositions/colony.ron"),
    )
    .unwrap();
    for (from, to) in edits {
        assert!(composition.contains(from), "{from}");
        composition = composition.replacen(from, to, 1);
    }
    let data = data().with(path, composition.as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    (instance.world, instance.schedule)
}

/// How newcomers come (D-145): every ten seconds, at once, however the
/// colony does, and children only to dwarves fond past `bond`.
fn welcoming(bond: &str) -> (World, antwika_use_cases::wiring::Schedule) {
    composed(&[
        (
            r#""look_every": 18000, "odds": 2, "food": 1500, "mood": 100, "bond": 200,"#,
            &format!(r#""look_every": 600, "odds": 1, "food": 0, "mood": -1000, "bond": {bond},"#),
        ),
        (r#""grow_up": 36000"#, r#""grow_up": 1200"#),
    ])
}

#[test]
fn a_migrant_comes_to_a_colony_that_does_well_whole_with_an_empty_purse() {
    // The colony as newcomers come at once (D-145), none born.
    let (world, schedule) = welcoming("100000");
    let start = coins(&world);
    let world = run(world, &schedule, vec![], 700);
    let dwarves: Vec<u32> = values(&world, "Mind")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    assert!(dwarves.len() > 5, "newcomers came");
    assert!(values(&world, "Arrival").is_empty(), "whole");
    let newcomer = *dwarves.iter().max().unwrap();
    let pieces = values(&world, "Piece")
        .iter()
        .filter(|(_, piece)| piece[1] == newcomer)
        .count();
    assert_eq!(
        pieces, 34,
        "its body and belongings, its belt too, no purse (D-151, D-174)"
    );
    let energy = values(&world, "Energy")
        .into_iter()
        .find(|(slot, _)| *slot == newcomer)
        .unwrap()
        .1;
    assert!(energy[0] > 0, "fed from the earth");
    // An account with the treasury, and its things its own (D-164).
    assert!(
        values(&world, "Account")
            .iter()
            .any(|(slot, _)| *slot == newcomer)
    );
    let owned = values(&world, "Owner")
        .iter()
        .filter(|(_, owner)| owner[0] == newcomer)
        .count();
    assert!(owned >= 4, "its pick, pack, waterskin and belt: {owned}");
    let dug = values(&world, "Colony")[0].1[1] as usize;
    assert_eq!(coins(&world), start + dug, "no coin made but what is dug");
}

#[test]
fn two_dwarves_fond_of_each_other_have_a_child_who_plays_and_grows_up() {
    // The colony as newcomers come at once, any two dwarves with a regard
    // for each other parents (D-145).
    let (mut world, schedule) = welcoming("-100000");
    let mut child = None;
    // Within two minutes: dwarves felling trees see less of each other,
    // and grow fond later (D-153).
    for _ in 0..120 {
        world = run(world, &schedule, vec![], 60);
        if let Some((slot, _)) = values(&world, "Youth").into_iter().next() {
            child = Some(slot);
            break;
        }
    }
    let child = child.expect("a child is born");
    world = run(world, &schedule, vec![], 30);
    let kin = values(&world, "Regard")
        .iter()
        .filter(|(_, regard)| regard[0] == child)
        .count();
    assert!(kin >= 2, "fond of its parents");
    // Young, it never works.
    for _ in 0..10 {
        world = run(world, &schedule, vec![], 60);
        let dwarf = values(&world, "Mind")
            .into_iter()
            .find(|(slot, _)| *slot == child)
            .unwrap()
            .1;
        assert!(
            !(dwarf[1] == 1
                && ["mine", "craft", "build", "haul"]
                    .iter()
                    .any(|&task| dwarf[0] == word("tasks", task))),
            "at work: {dwarf:?}"
        );
    }
    world = run(world, &schedule, vec![], 1200);
    assert!(
        values(&world, "Youth")
            .iter()
            .all(|(slot, _)| *slot != child),
        "grown up"
    );
}

#[test]
fn zz_probe_dry() {
    let value = |w: &World, c: &str, slot: u32| {
        values(w, c)
            .into_iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, v)| v)
    };
    let (mut world, schedule) = seeded(1);
    world = run(world, &schedule, vec![], 15500);
    let near: Vec<_> = values(&world, "Tile")
        .into_iter()
        .filter(|(_, t)| t[0].abs_diff(15) <= 1 && t[1].abs_diff(9) <= 1 && t[2] == 0)
        .map(|(s, t)| {
            (
                s,
                t,
                value(&world, "Stack", s),
                value(&world, "Attached", s),
                value(&world, "Workshop", s),
                value(&world, "Mark", s),
                value(&world, "Solid", s).is_some(),
            )
        })
        .collect();
    eprintln!("PROBE near {near:?}");
    eprintln!(
        "PROBE intent {:?} errand {:?} grip {:?}",
        value(&world, "Intent", 38),
        value(&world, "Errand", 38),
        values(&world, "Grip")
            .into_iter()
            .filter(|(s, _)| value(&world, "Attached", *s).is_some_and(|a| a[0] == 38))
            .collect::<Vec<_>>()
    );
}
