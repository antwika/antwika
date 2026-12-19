//! Composes the engine's fixture from its real data files.

use antwika_composition::{ComposeError, compose, compose_world, rewire};
use antwika_host_static::StaticHost;
use antwika_ports::plugin_host::PluginError;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::run_ticks;
use antwika_use_cases::wiring::WiringError;
use std::path::Path;

const COMPOSITION: &str = "game/compositions/rings.ron";

fn data() -> MemoryData {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixture");
    MemoryData::new()
        .with_dir(&game.join("data"), "game/data")
        .with_dir(&game.join("compositions"), "game/compositions")
}

fn host() -> StaticHost {
    StaticHost::new().with("fixture", antwika_fixture::descriptor)
}

#[test]
fn composes_and_runs_the_rings() {
    let instance = compose(COMPOSITION, &data(), &mut host()).unwrap();
    assert_eq!(instance.composition.name, "rings");
    assert_eq!(instance.path, COMPOSITION);
    assert_eq!(instance.plugins.len(), 1);
    assert_eq!(instance.systems.len(), 2);
    assert_eq!(instance.schedule.systems().len(), 2);
    let lamp = instance.world.component_id("Lamp").unwrap();
    // Twelve rings of fifteen lamps.
    assert_eq!(instance.world.set(lamp).unwrap().len(), 180);
    let world = run_ticks(instance.world.clone(), &instance.schedule, None, 10).unwrap();
    assert_eq!(world.tick(), 10);
    assert!(rewire(&instance, &world, &mut host()).is_ok());
    assert_eq!(
        rewire(&instance, &world, &mut StaticHost::new()).err(),
        Some(ComposeError::Plugin(PluginError::NotFound(
            "fixture".into()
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
            "game/data/worlds/rings.ron",
            "(name: \"rings\", instances: [(id: \"x\", template: \"nope\")])",
        ),
        &mut host(),
    );
    assert!(bad_world.to_string().starts_with("world: UnknownTemplate"));

    let two_writers = composition.replace(
        "(name: \"tally\", run_on: Cpu)",
        "(name: \"tally\", run_on: Gpu)",
    );
    let wiring = message(with(COMPOSITION, &two_writers), &mut host());
    assert_eq!(
        wiring,
        ComposeError::Wiring(WiringError::NoGpuKernel("tally".into()))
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
        "    inputs: {\"ArrowUp\": 0},",
        "    input_maps: [\"../data/a.ron\", \"../data/b.ron\"],\n    inputs: {\"x\": 9},",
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
        "(name: \"blink\", run_on: Cpu, threads: Auto)",
        "(name: \"blink\", run_on: Cpu, threads: Auto, config: {\"x\": 9})",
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
    assert_eq!(config("blink").get("x"), Some(&9));
    assert_eq!(config("blink").get("w"), Some(&2));
    assert_eq!(config("tally").get("x"), Some(&1));
    // The world's own settings over the files', under a system's own
    // (D-455).
    let rings = std::str::from_utf8(
        &antwika_ports::data_source::DataSource::read(&data, "game/data/worlds/rings.ron").unwrap(),
    )
    .unwrap()
    .replace(
        "    name: \"rings\",",
        "    name: \"rings\",\n    settings: {\"w\": 7, \"x\": 7},",
    );
    let sized = data
        .clone()
        .with("game/data/worlds/rings.ron", rings.as_bytes().to_vec());
    let (world, _) = compose_world(COMPOSITION, &sized).unwrap();
    let of = |name: &str, key: &str| {
        let system = world.systems().iter().find(|system| system.name == name);
        system.unwrap().config.get(key).copied()
    };
    assert_eq!((of("blink", "w"), of("blink", "x")), (Some(7), Some(9)));
    assert_eq!((of("tally", "w"), of("tally", "x")), (Some(7), Some(7)));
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
    assert!(world.component_id("Lamp").is_some());
}
