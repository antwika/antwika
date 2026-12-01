//! The prototype's behavior (R-32 to R-35): the clock counts 0 to 7 and
//! repeats, and every NAND-composed part has the truth table it claims.

use antwika_composition::compose;
use antwika_domain::world::World;
use antwika_storage_fs::FsData;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::run_ticks;
use std::collections::BTreeSet;
use std::path::Path;

const SINGLE_CLOCK: &str = "../../packages/games/logic-gates/compositions/single-clock.ron";
/// Where the clock template puts its display.
const DISPLAY: (i32, i32) = (36, 8);
/// One tile of each segment, relative to the display.
const SEGMENTS: [(char, (i32, i32)); 7] = [
    ('a', (2, 0)),
    ('b', (4, 2)),
    ('c', (4, 6)),
    ('d', (2, 8)),
    ('e', (0, 6)),
    ('f', (0, 2)),
    ('g', (2, 4)),
];
const DIGITS: [&str; 8] = [
    "abcdef", "bc", "abdeg", "abcdg", "bcfg", "acdfg", "acdefg", "abc",
];

/// The level of every lit-able entity, by position.
fn lit_positions(world: &World, component: &str) -> BTreeSet<(i32, i32)> {
    let lit = world.set(world.component_id(component).unwrap()).unwrap();
    let position = world.set(world.component_id("Position").unwrap()).unwrap();
    lit.slots()
        .iter()
        .zip(lit.values())
        .filter(|(_, level)| **level != 0)
        .filter_map(|(slot, _)| position.get(*slot))
        .map(|words| (words[0].cast_signed(), words[1].cast_signed()))
        .collect()
}

fn digit(world: &World) -> Option<usize> {
    let lit = lit_positions(world, "SegmentLit");
    let shown: String = SEGMENTS
        .iter()
        .filter(|(_, (x, y))| lit.contains(&(DISPLAY.0 + x, DISPLAY.1 + y)))
        .map(|(name, _)| *name)
        .collect();
    DIGITS.iter().position(|digit| *digit == shown)
}

#[test]
fn the_digit_changes_in_one_step_every_60_ticks() {
    let instance = compose(SINGLE_CLOCK, &FsData, &mut antwika_cli::host()).unwrap();
    let mut world = instance.world;
    // (tick, digit) for each change, and every shown state is a whole digit.
    let mut changes: Vec<(u64, usize)> = Vec::new();
    let mut last = None;
    for _ in 0..(22 + 60 * 9) {
        world = run_ticks(world, &instance.schedule, None, 1).unwrap();
        let shown = digit(&world);
        if world.tick() >= 22 {
            assert!(shown.is_some(), "a partial digit at tick {}", world.tick());
        }
        if shown != last && shown.is_some() {
            changes.push((world.tick(), shown.unwrap_or_default()));
        }
        last = shown;
    }
    let digits: Vec<usize> = changes.iter().map(|change| change.1).collect();
    assert_eq!(digits, vec![0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
    let gaps: Vec<u64> = changes
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .collect();
    assert_eq!(gaps, vec![60; 9]);
}

/// Every two-input part, fed every pair of constant levels; each output
/// drives a display segment so its level can be read back by position.
#[test]
fn every_part_has_its_truth_table() {
    let parts = [
        ("and", [false, false, false, true]),
        ("or", [false, true, true, true]),
        ("xor", [false, true, true, false]),
        ("xnor", [true, false, false, true]),
    ];
    let mut instances = vec![
        r#"(id: "high", template: "nand", at: (0, 100), inputs: {"a": None, "b": None})"#
            .to_string(),
        r#"(id: "low", template: "not", at: (1, 100), inputs: {"in": Out("high", "out")})"#
            .to_string(),
    ];
    let mut probes = vec![];
    for (row, (part, _)) in parts.iter().enumerate() {
        for (column, (a, b)) in [
            ("low", "low"),
            ("low", "high"),
            ("high", "low"),
            ("high", "high"),
        ]
        .iter()
        .enumerate()
        {
            let (x, y) = (column * 10, row * 10);
            instances.push(format!(
                r#"(id: "{part}{column}", template: "{part}", at: ({x}, {y}), inputs: {{"a": Out("{a}", "out"), "b": Out("{b}", "out")}})"#
            ));
            probes.push(format!(
                r#"(id: "probe-{part}{column}", at: ({x}, {}), components: {{"SegmentInput": {{"source": Signal(Out("{part}{column}", "out")), "inverse": Signal(None)}}, "SegmentLit": {{"level": Bool(false)}}, "Position": {{"x": X(0), "y": Y(0)}}}})"#,
                y + 5
            ));
        }
    }
    let world_file = format!(
        "(name: \"parts\", entities: [{}], instances: [{}])",
        probes.join(", "),
        instances.join(", ")
    );
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/logic-gates");
    let composition = std::fs::read_to_string(game.join("compositions/single-clock.ron"))
        .unwrap()
        .replace("single-clock.ron", "parts.ron");
    let data = MemoryData::new()
        .with_dir(&game.join("data"), "game/data")
        .with("game/data/worlds/parts.ron", world_file)
        .with("game/compositions/parts.ron", composition);
    let instance = compose(
        "game/compositions/parts.ron",
        &data,
        &mut antwika_cli::host(),
    )
    .unwrap();
    let world = run_ticks(instance.world, &instance.schedule, None, 30).unwrap();
    let lit = lit_positions(&world, "SegmentLit");
    for (row, (part, table)) in parts.iter().enumerate() {
        for (column, expected) in table.iter().enumerate() {
            let at = (
                i32::try_from(column * 10).unwrap(),
                i32::try_from(row * 10 + 5).unwrap(),
            );
            assert_eq!(lit.contains(&at), *expected, "{part} row {column}");
        }
    }
}
