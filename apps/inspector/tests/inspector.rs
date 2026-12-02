//! The inspector on real states of the logic-gate clock.

use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
use antwika_domain::snapshot::{encode, to_texture};
use antwika_domain::system_config::SystemConfig;
use antwika_domain::world::World;
use antwika_inspector::{USAGE, diff, run, show};
use std::process::Command as Process;

const SINGLE_CLOCK: &str = "../../packages/games/logic-gates/compositions/single-clock.ron";

fn call(args: &[&str]) -> Result<String, String> {
    run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// Runs the single clock for `ticks` and saves it in both forms.
fn saved(dir: &tempfile::TempDir, ticks: u64) -> (String, String) {
    let mut host = antwika_host_static::StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        );
    let instance =
        antwika_composition::compose(SINGLE_CLOCK, &antwika_storage_fs::FsData, &mut host).unwrap();
    let world = antwika_use_cases::tick::run_ticks(instance.world, &instance.schedule, None, ticks)
        .unwrap();
    let bin = dir
        .path()
        .join(format!("t{ticks}.bin"))
        .to_string_lossy()
        .to_string();
    let png = dir
        .path()
        .join(format!("t{ticks}.png"))
        .to_string_lossy()
        .to_string();
    std::fs::write(&bin, encode(&world)).unwrap();
    std::fs::write(
        &png,
        antwika_storage_fs::encode_png(&to_texture(&encode(&world)).unwrap()).unwrap(),
    )
    .unwrap();
    (bin, png)
}

#[test]
fn shows_diffs_and_steps_saved_states() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, png) = saved(&dir, 60);
    let shown = call(&["show", &png]).unwrap();
    assert!(shown.starts_with("tick      60\n"), "{shown}");
    assert!(shown.contains("NandOut"));
    assert!(shown.contains("segment-display"));
    assert_eq!(call(&["diff", &bin, &png]).unwrap(), "no differences\n");
    let stepped = call(&["step", &bin, "--composition", SINGLE_CLOCK, "--ticks", "3"]).unwrap();
    assert!(stepped.starts_with("tick: 60 -> 63\n"), "{stepped}");
    assert!(stepped.contains("NandOut:"), "{stepped}");
    assert!(stepped.contains("  ...") || stepped.contains("NandOut"));
    assert!(
        call(&["step", &bin, "--composition", SINGLE_CLOCK])
            .unwrap()
            .starts_with("tick: 60 -> 61")
    );
}

#[test]
fn reports_every_kind_of_difference() {
    let schema = |name: &str| ComponentSchema {
        name: name.into(),
        version: 1,
        fields: vec![FieldSchema {
            name: "v".into(),
            kind: FieldKind::U32,
            merge: None,
            conserved: false,
        }],
    };
    let mut a = World::new(vec![schema("A"), schema("Old")], 1).unwrap();
    for value in 0..7 {
        a.spawn(vec![(0, vec![value])]).unwrap();
    }
    let mut b = World::new(vec![schema("A"), schema("New")], 2).unwrap();
    for value in 10..17 {
        b.spawn(vec![(0, vec![value])]).unwrap();
    }
    b.apply(vec![Command::Despawn(Entity::new(6, 0))]);
    b.set_systems(vec![SystemConfig {
        name: "s".into(),
        config: [("period".to_string(), 3)].into(),
        ..SystemConfig::default()
    }])
    .unwrap();
    b.advance();
    let report = diff(&a, &b);
    for line in [
        "tick: 0 -> 1",
        "seed: 1 -> 2",
        "entities: 7 -> 6 alive",
        "A: 7 values differ",
        "  slot 0: [0] -> [10]",
        "  ...",
        "New: only in the second",
        "Old: only in the first",
        "systems differ",
    ] {
        assert!(report.contains(line), "missing `{line}` in\n{report}");
    }
    let mut c = a.clone();
    c.apply(vec![Command::Despawn(Entity::new(0, 0))]);
    assert!(diff(&a, &c).contains("slot 0: [0] -> absent"));
    assert!(show(&b).contains("inputs    0 pending"));
    assert!(show(&b).contains("period=3"));
}

#[test]
fn refuses_bad_arguments_and_files() {
    assert_eq!(call(&[]).unwrap(), format!("{USAGE}\n"));
    assert!(call(&["fly"]).unwrap_err().starts_with("unknown arguments"));
    assert!(call(&["show", "/nonexistent"]).is_err());
    assert!(call(&["diff", "/nonexistent", "/nonexistent"]).is_err());
    assert!(
        call(&["step", "/nonexistent"])
            .unwrap_err()
            .contains("--composition is required")
    );
    assert!(
        call(&["step", "x", "--ticks", "y"])
            .unwrap_err()
            .contains("not a number")
    );
    assert!(
        call(&["step", "x", "--fly", "y"])
            .unwrap_err()
            .starts_with("unknown arguments")
    );
    let dir = tempfile::tempdir().unwrap();
    let (bin, _) = saved(&dir, 1);
    assert!(call(&["step", &bin, "--composition", "/nonexistent"]).is_err());
    assert!(call(&["step", "/nonexistent", "--composition", SINGLE_CLOCK]).is_err());
    // A state from another game cannot be stepped with this composition.
    let other = dir.path().join("other.bin");
    let world = World::new(vec![], 0).unwrap();
    std::fs::write(&other, encode(&world)).unwrap();
    assert!(
        call(&[
            "step",
            &other.to_string_lossy(),
            "--composition",
            SINGLE_CLOCK
        ])
        .is_err()
    );
    let _ = to_texture(&encode(&world));
}

#[test]
fn the_binary_prints_and_fails() {
    let binary = env!("CARGO_BIN_EXE_antwika-inspector");
    let ok = Process::new(binary).arg("help").output().unwrap();
    assert!(ok.status.success());
    assert!(String::from_utf8_lossy(&ok.stdout).starts_with("usage:"));
    let failed = Process::new(binary).arg("fly").output().unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).starts_with("error: unknown arguments"));
}
