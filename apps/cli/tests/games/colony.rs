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
    // The surface is as wide and high as the world says, 60 by 45
    // (`data/world.ron`, D-455), but its chunks are 16 across and run on
    // to 128 by 96. A woodcutter once walked out past the edge, where no
    // path back was looked for, and died of thirst there: every tile
    // past the edge, on every level, is rock (D-181).
    let (world, _) = start("colony", None);
    let setting = |key: &str| {
        let given = world
            .systems()
            .iter()
            .find_map(|system| system.config.get(key));
        i32::try_from(*given.unwrap()).unwrap()
    };
    let (width, height) = (setting("width"), setting("height"));
    assert_eq!((width, height), (60, 45));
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
    // nothing walk kept carries over (D-86): every tick alike. On the
    // camp's ground alone (D-455): a copy anew each tick works out all
    // 256 levels of the earth each tick, and the whole map's take long.
    let (world, schedule) = start("colony", Some(&camp()));
    let mut kept = world.clone();
    let mut cold = world;
    // Till the first tile is dug, with the workshops in their bays
    // (D-292), and a while after, the ground changed under the cache; the
    // weighing architect drafts every so often (D-349).
    let mut dug_at = None;
    for tick in 0..4000 {
        kept = run(kept, &schedule, vec![], 1);
        cold = run(cold.clone(), &schedule, vec![], 1);
        assert!(kept == cold, "they parted at tick {tick}");
        let mined = values(&kept, "Colony")[0].1[0];
        dug_at = dug_at.or((mined > 0).then_some(tick));
        if dug_at.is_some_and(|at| tick >= at + 100) {
            break;
        }
    }
    assert!(dug_at.is_some(), "the ground changed under the cache");
}

/// The colony's world on its camp's ground alone, 40 by 30 (D-455): what
/// the tests that play it long play, the whole map's ticks being several
/// times as long.
fn camp() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/games/colony/data/scenes/camp.ron");
    std::fs::read_to_string(path).unwrap()
}

/// The colony, sown from `seed` instead of its own, on its `whole` map or
/// on the camp's ground.
fn seeded(seed: u64, whole: bool) -> (World, antwika_use_cases::wiring::Schedule) {
    let path = "games/colony/compositions/colony.ron";
    let composition = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/compositions/colony.ron"),
    )
    .unwrap();
    let sown = composition.replacen("seed: 1,", &format!("seed: {seed},"), 1);
    assert!(sown.contains(&format!("seed: {seed},")));
    // On its whole map, or on the camp's ground alone (D-455).
    let mut data = data().with(path, sown.as_str());
    if !whole {
        data = data.with("games/colony/data/world.ron", camp().as_str());
    }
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
    /// What ever stood where another thing did (D-405).
    overlaps: Vec<String>,
}

/// What stands where another thing does (D-405): two of a workshop's
/// bay, a stair's two ends, a bed, a wall, a door, the coffer or a pool
/// on one tile; and two crafting at one workshop (D-406).
fn overlaps(world: &World) -> Vec<String> {
    let tiles: std::collections::BTreeMap<u32, (i64, i64, i64)> = values(world, "Tile")
        .into_iter()
        .map(|(slot, tile)| {
            let at = |at: usize| i64::from(tile[at] as i32);
            (slot, (at(0), at(1), at(2)))
        })
        .collect();
    let mut taken: std::collections::BTreeMap<(i64, i64, i64), String> =
        std::collections::BTreeMap::new();
    let mut found = Vec::new();
    for kind in ["Workshop", "Stair", "Bed", "Wall", "Door", "Coffer", "Pool"] {
        for (slot, _) in values(world, kind) {
            let Some(&(x, y, z)) = tiles.get(&slot) else {
                continue;
            };
            let footprint: Vec<(i64, i64, i64)> = match kind {
                "Workshop" => (-1..=1)
                    .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy, z)))
                    .collect(),
                "Stair" => vec![(x, y, z), (x, y, z + 1)],
                _ => vec![(x, y, z)],
            };
            for at in footprint {
                let this = format!("{kind} {slot}");
                if let Some(had) = taken.insert(at, this.clone()) {
                    found.push(format!("{this} on {had} at {at:?}"));
                }
            }
        }
    }
    // And no workshop worked by two at once (D-406).
    let craft = word("tasks", "craft");
    let mut at_work: std::collections::BTreeMap<(i64, i64, i64), u32> =
        std::collections::BTreeMap::new();
    for (slot, mind) in values(world, "Mind") {
        if mind[0] == craft
            && mind[1] == 1
            && let Some((_, walker)) = values(world, "Walker")
                .into_iter()
                .find(|(at, _)| *at == slot)
        {
            let at = (
                i64::from(walker[0] as i32),
                i64::from(walker[1] as i32),
                i64::from(walker[6] as i32),
            );
            *at_work.entry(at).or_default() += 1;
        }
    }
    found.extend(
        at_work
            .into_iter()
            .filter(|&(_, count)| count > 1)
            .map(|(at, count)| format!("{count} at work at one workshop at {at:?}")),
    );
    found
}

fn fare(seed: u64, looks: usize, whole: bool) -> (Fared, Vec<i32>) {
    let (mut world, schedule) = seeded(seed, whole);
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
        fared.overlaps.extend(overlaps(&world));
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
    // mint makes more (D-172); and the dwarves trade aloud (D-139); and
    // no two things ever stand on one tile (D-405). The four on the
    // camp's ground, and the first on the whole map for fifty seconds
    // (D-455), once the four are done: its ticks are several times as
    // long, and what systems keep between ticks is kept for four worlds
    // at once, a fifth beside them putting each other's out every tick.
    let runs: Vec<_> = (1..=4)
        .map(|seed| std::thread::spawn(move || (seed, false, fare(seed, 30, false))))
        .collect();
    let fared: Vec<_> = runs.into_iter().map(|run| run.join().unwrap()).collect();
    for (seed, whole, (fared, moods)) in fared.into_iter().chain([(1, true, fare(1, 5, true))]) {
        assert!(
            fared.dead == 0 && fared.dry == 0 && fared.left_spent == 0,
            "seed {seed}: {fared:?}"
        );
        // In fifty seconds nobody has yet cried its wares.
        assert!(
            fared.coins_kept && (whole || fared.bartered > 0),
            "seed {seed}: {fared:?}"
        );
        // Nothing ever stands where another thing does (D-405).
        assert!(
            fared.overlaps.is_empty(),
            "seed {seed}: {:?}",
            fared.overlaps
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
    // On the camp's ground (D-455).
    let data = data()
        .with(path, composition.as_str())
        .with("games/colony/data/world.ron", camp().as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    (instance.world, instance.schedule)
}

/// How newcomers come (D-145): every ten seconds, at once, however the
/// colony does, one more at once for each `group` of its renown, and
/// children only to dwarves fond past `bond`.
fn welcoming(odds: u32, bond: &str, group: &str) -> (World, antwika_use_cases::wiring::Schedule) {
    composed(&[
        (
            r#""migrant_odds": 20"#,
            &format!(r#""migrant_odds": {odds}"#),
        ),
        (
            r#""group_renown": 2000"#,
            &format!(r#""group_renown": {group}"#),
        ),
        (
            r#""look_every": 4500, "odds": 1, "food": 1500, "mood": 100,"#,
            &format!(r#""look_every": 600, "odds": 1, "food": 0, "mood": -1000, "bond": {bond},"#),
        ),
        (r#""grow_up": 36000"#, r#""grow_up": 1200"#),
    ])
}

#[test]
fn each_seed_has_founders_of_its_own_and_the_same_seed_the_same() {
    // D-647: drawn as the colony begins, whole within a second.
    let founded = |seed: u64| {
        let (world, schedule) = seeded(seed, true);
        assert!(values(&world, "Name").is_empty(), "none before it begins");
        let world = run(world, &schedule, vec![], 12);
        assert!(values(&world, "Founder").is_empty() && values(&world, "Arrival").is_empty());
        let of = |component: &str| -> Vec<Vec<u32>> {
            let all = values(&world, component).into_iter();
            all.map(|(_, words)| words).collect()
        };
        // Each feels something for each other, and they are no news.
        assert_eq!(
            (of("Mind").len() - 2, of("Regard").len()),
            (5, 20),
            "and two goats"
        );
        assert!(of("Note").iter().all(|note| note[2] != 13), "nor news");
        let sexes: std::collections::BTreeSet<u32> = of("Sex").iter().map(|it| it[0]).collect();
        assert_eq!(sexes.len(), 2, "so that it may live on");
        let names: std::collections::BTreeSet<u32> = of("Name").iter().map(|it| it[0]).collect();
        assert_eq!(names.len(), 5, "no name twice");
        let held: Vec<u32> = of("Role").iter().map(|it| it[0]).collect();
        let many = |role: &str| {
            let bit = 1 << word("roles", role);
            held.iter().filter(|held| **held & bit != 0).count()
        };
        assert!(many("architect") >= 1 && many("miner") >= 2 && many("mason") >= 1);
        ["Name", "Sex", "Age", "Temper", "Nature", "Skill", "Regard"].map(of)
    };
    let (one, other) = (founded(1), founded(2));
    assert_eq!(one, founded(1));
    for (one, other) in one.iter().zip(&other) {
        assert_ne!(one, other);
    }
}

#[test]
fn a_migrant_comes_to_a_colony_that_does_well_whole_with_an_empty_purse() {
    // The colony as newcomers come at once (D-145), none born.
    let (world, schedule) = welcoming(1, "100000", "100");
    let start = coins(&world);
    let world = run(world, &schedule, vec![], 700);
    let dwarves: Vec<u32> = values(&world, "Mind")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    assert!(dwarves.len() > 5, "newcomers came");
    assert!(values(&world, "Arrival").is_empty(), "whole");
    // Each of its own name, though several came at once (D-424).
    let names: std::collections::BTreeSet<u32> = values(&world, "Name")
        .iter()
        .map(|(_, name)| name[0])
        .collect();
    assert_eq!(names.len(), values(&world, "Name").len(), "{names:?}");
    let newcomer = *dwarves.iter().max().unwrap();
    let pieces = values(&world, "Piece")
        .iter()
        .filter(|(_, piece)| piece[1] == newcomer)
        .count();
    assert_eq!(
        pieces, 29,
        "its body alone: what it carries it makes or is made (D-516)"
    );
    let energy = values(&world, "Energy")
        .into_iter()
        .find(|(slot, _)| *slot == newcomer)
        .unwrap()
        .1;
    assert!(energy[0] > 0, "fed from the earth");
    // An account with the treasury (D-164).
    assert!(
        values(&world, "Account")
            .iter()
            .any(|(slot, _)| *slot == newcomer)
    );
    let dug = values(&world, "Colony")[0].1[1] as usize;
    assert_eq!(coins(&world), start + dug, "no coin made but what is dug");
}

#[test]
fn two_dwarves_fond_of_each_other_have_a_child_who_plays_and_grows_up() {
    // The colony as newcomers come at once, any two dwarves with a regard
    // for each other parents (D-145).
    // One at a time (D-426): with more at once, the beds fell short of
    // the newcomers, and none was born; and seldom (D-651), as a colony in a
    // better mood drew one at every look, and had never a bed for each.
    let (mut world, schedule) = welcoming(20, "-100000", "1000");
    let mut child = None;
    // Within four minutes: dwarves felling trees see less of each other,
    // and grow fond later (D-153); two-handed picks, set aside for other
    // work, later still (D-343): born at the 170th look, where it was
    // within the 120th; fewer hurt at heart, and washing (D-644), at the 431st.
    for _ in 0..600 {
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
