//! Composes the logic-gate game from its real data files.

use antwika_composition::{ComposeError, compose, compose_world, rewire};
use antwika_host_static::StaticHost;
use antwika_ports::plugin_host::PluginError;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::run_ticks;
use antwika_use_cases::wiring::WiringError;
use std::path::Path;

const COMPOSITION: &str = "game/compositions/single-clock.ron";

fn data() -> MemoryData {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../games/logic-gates");
    MemoryData::new()
        .with_dir(&game.join("data"), "game/data")
        .with_dir(&game.join("compositions"), "game/compositions")
}

fn host() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

#[test]
fn composes_and_runs_the_single_clock() {
    let instance = compose(COMPOSITION, &data(), &mut host()).unwrap();
    assert_eq!(instance.composition.name, "single-clock");
    assert_eq!(instance.path, COMPOSITION);
    assert_eq!(instance.plugins.len(), 2);
    assert_eq!(instance.systems.len(), 2);
    assert_eq!(instance.schedule.systems().len(), 2);
    let nand = instance.world.component_id("NandOut").unwrap();
    // A 15-gate ring, a halving flip-flop and three counter flip-flops of
    // 9 NANDs, 10 for the counter's logic, a decoder of 79 and a register
    // of seven flip-flops.
    assert_eq!(instance.world.set(nand).unwrap().len(), 203);
    let world = run_ticks(instance.world.clone(), &instance.schedule, None, 10).unwrap();
    assert_eq!(world.tick(), 10);
    assert!(rewire(&instance, &world, &mut host()).is_ok());
    assert_eq!(
        rewire(&instance, &world, &mut StaticHost::new()).err(),
        Some(ComposeError::Plugin(PluginError::NotFound(
            "logic_gates_nand".into()
        )))
    );
}

#[test]
fn names_what_is_wrong() {
    let composition = std::str::from_utf8(
        &antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap(),
    )
    .unwrap()
    .to_string();
    let with = |path: &str, text: &str| data().with(path, text.as_bytes().to_vec());
    let message =
        |data: MemoryData, host: &mut StaticHost| compose(COMPOSITION, &data, host).err().unwrap();

    assert!(matches!(
        compose("nope.ron", &data(), &mut host()),
        Err(ComposeError::Data(_))
    ));

    let not_utf8 = data().with(COMPOSITION, vec![0xff]);
    assert_eq!(
        message(not_utf8, &mut host()).to_string(),
        format!("{COMPOSITION}: not UTF-8")
    );
    let bad_ron = message(with(COMPOSITION, "("), &mut host());
    assert!(bad_ron.to_string().starts_with(COMPOSITION));

    let bad_schema = message(
        with(
            "game/data/schemas/z.ron",
            "(name: \"bad name\", version: 1, fields: [])",
        ),
        &mut host(),
    );
    assert!(matches!(bad_schema, ComposeError::Parse { .. }));

    let bad_template = message(with("game/data/templates/zz.ron", "("), &mut host());
    assert!(
        bad_template
            .to_string()
            .starts_with("game/data/templates/zz.ron")
    );

    let no_schemas = composition.replace("../data/schemas", "../data/none");
    let no_dir = message(with(COMPOSITION, &no_schemas), &mut host());
    assert_eq!(no_dir.to_string(), "game/data/none: no such folder");

    let no_plugin = message(data(), &mut StaticHost::new());
    assert!(no_plugin.to_string().starts_with("plugin: NotFound"));

    let bad_world = message(
        with(
            "game/data/worlds/single-clock.ron",
            "(name: \"single-clock\", instances: [(id: \"x\", template: \"nope\")])",
        ),
        &mut host(),
    );
    assert!(bad_world.to_string().starts_with("world: UnknownTemplate"));

    let two_writers = composition.replace(
        "(name: \"segment-display\", run_on: Cpu)",
        "(name: \"segment-display\", run_on: Gpu)",
    );
    let wiring = message(with(COMPOSITION, &two_writers), &mut host());
    assert_eq!(
        wiring,
        ComposeError::Wiring(WiringError::NoGpuKernel("segment-display".into()))
    );
    assert!(wiring.to_string().starts_with("wiring: NoGpuKernel"));
}

#[test]
fn input_maps_are_read_in_order_under_the_composition_s_own_keys() {
    let composition = std::str::from_utf8(
        &antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap(),
    )
    .unwrap()
    .replace(
        "    systems:",
        "    input_maps: [\"../data/a.ron\", \"../data/b.ron\"],\n    inputs: {\"x\": 9},\n    systems:",
    );
    let data = data()
        .with(COMPOSITION, composition.as_bytes().to_vec())
        .with(
            "game/data/a.ron",
            b"{\"w\": 1, \"x\": 1, \"y\": 1}".to_vec(),
        )
        .with("game/data/b.ron", b"{\"y\": 2}".to_vec());
    let (_, manifest) = compose_world(COMPOSITION, &data).unwrap();
    assert_eq!(
        manifest.inputs,
        vec![("w".into(), 1), ("x".into(), 9), ("y".into(), 2)]
    );
    let missing = data.with("game/data/b.ron", b"(".to_vec());
    assert!(
        compose_world(COMPOSITION, &missing)
            .err()
            .unwrap()
            .to_string()
            .starts_with("game/data/b.ron")
    );
}

#[test]
fn settings_files_are_given_to_every_system_under_its_own_config() {
    // Shared settings, read in order, a later file's over an earlier's,
    // and a system's own `config` over them all.
    let composition = std::str::from_utf8(
        &antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap(),
    )
    .unwrap()
    .replace(
        "    systems:",
        "    settings: [\"../data/a.ron\", \"../data/b.ron\"],\n    systems:",
    )
    .replace(
        "(name: \"nand\", run_on: Cpu, threads: Auto)",
        "(name: \"nand\", run_on: Cpu, threads: Auto, config: {\"x\": 9})",
    );
    let data = data()
        .with(COMPOSITION, composition.as_bytes().to_vec())
        .with("game/data/a.ron", b"{\"w\": 1, \"x\": 1}".to_vec())
        .with("game/data/b.ron", b"{\"w\": 2}".to_vec());
    let (world, _) = compose_world(COMPOSITION, &data).unwrap();
    let config = |name: &str| {
        world
            .systems()
            .iter()
            .find(|system| system.name == name)
            .unwrap()
            .config
            .clone()
    };
    assert_eq!(config("nand").get("x"), Some(&9));
    assert_eq!(config("nand").get("w"), Some(&2));
    assert_eq!(config("segment-display").get("x"), Some(&1));
    let missing = data.with("game/data/b.ron", b"(".to_vec());
    assert!(
        compose_world(COMPOSITION, &missing)
            .err()
            .unwrap()
            .to_string()
            .starts_with("game/data/b.ron")
    );
}

#[test]
fn schemas_come_from_every_folder_listed() {
    let composition = std::str::from_utf8(
        &antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap(),
    )
    .unwrap()
    .replace(
        "schemas: [\"../data/schemas\"]",
        "schemas: [\"../data/schemas\", \"../more\"]",
    );
    let data = data()
        .with(COMPOSITION, composition.as_bytes().to_vec())
        .with(
            "game/more/extra.ron",
            b"(name: \"Extra\", version: 1, fields: [])".to_vec(),
        );
    let (world, _) = compose_world(COMPOSITION, &data).unwrap();
    assert!(world.component_id("Extra").is_some());
    assert!(world.component_id("NandOut").is_some());
}
