//! The engine and composition tables, linked in, driven through the
//! runtime as an app drives them.

use antwika_abi::descriptor::FfiStr;
use antwika_abi::runtime::{ByteSink, RawPlugin, RawPluginHost};
use antwika_domain::snapshot::{SnapshotHash, encode};
use antwika_domain::world::World;
use antwika_host_static::StaticHost;
use antwika_ports::compute::{Compute, ComputeError};
use antwika_ports::system::{KernelInput, KernelOutput};
use antwika_runtime::Runtime;
use antwika_test_kit::MemoryData;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const COMPOSITION: &str = "game/compositions/rings.ron";

fn data() -> MemoryData {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixture");
    MemoryData::new()
        .with_dir(&game.join("data"), "game/data")
        .with_dir(&game.join("compositions"), "game/compositions")
}

fn runtime() -> Runtime {
    Runtime::linked(antwika_engine::api(), antwika_composition::api()).unwrap()
}

fn host() -> StaticHost {
    StaticHost::new().with("fixture", antwika_fixture::descriptor)
}

fn plugins(names: &[String]) -> Vec<RawPlugin> {
    names.iter().map(|name| host().raw(name).unwrap()).collect()
}

#[test]
fn composes_wires_ticks_saves_and_loads() {
    let runtime = runtime();
    let (world, manifest) = runtime.compose(COMPOSITION, &data()).unwrap();
    assert_eq!(manifest.name, "rings");
    assert_eq!(manifest.ticks_per_second, 60);
    assert_eq!(
        manifest.appearance.as_deref(),
        Some("game/data/appearance.ron")
    );
    let mut engine = runtime.engine(&world).unwrap();
    assert_eq!(engine.tick(1), Err("wire the systems first".into()));
    for plugin in plugins(&manifest.plugins) {
        engine.add_plugin(plugin).unwrap();
    }
    assert_eq!(engine.plugins().len(), 1);
    engine.wire().unwrap();
    engine.tick(100).unwrap();
    let saved = engine.snapshot();
    engine.tick(50).unwrap();
    let later = engine.snapshot();
    engine.load(&saved).unwrap();
    engine.tick(50).unwrap();
    assert_eq!(
        SnapshotHash::of(&engine.snapshot()),
        SnapshotHash::of(&later)
    );
    assert!(engine.load(b"junk").is_err());
    assert_eq!(engine.snapshot(), later);
}

#[test]
fn swaps_plugins_and_keeps_the_old_ones_when_the_new_do_not_wire() {
    let runtime = runtime();
    let (world, manifest) = runtime.compose(COMPOSITION, &data()).unwrap();
    let mut engine = runtime.engine(&world).unwrap();
    engine.replace_plugins(plugins(&manifest.plugins)).unwrap();
    engine.tick(5).unwrap();
    let error = engine.replace_plugins(plugins(&[])).unwrap_err();
    assert!(error.starts_with("wiring: UnknownSystem"), "{error}");
    assert_eq!(engine.plugins().len(), 1);
    engine.tick(5).unwrap();
}

#[test]
fn refuses_what_does_not_fit() {
    let runtime = runtime();
    assert!(runtime.compose("game/nowhere.ron", &data()).is_err());
    assert!(
        runtime
            .engine(b"junk")
            .err()
            .unwrap()
            .starts_with("snapshot:")
    );
    let empty = encode(&World::new(vec![], 0).unwrap());
    let mut engine = runtime.engine(&empty).unwrap();
    let error = engine
        .add_plugin(host().raw("fixture").unwrap())
        .unwrap_err();
    assert!(error.starts_with("plugin: SchemaMismatch"), "{error}");
    let null = RawPlugin {
        descriptor: std::ptr::null(),
        library: None,
    };
    assert_eq!(
        engine.add_plugin(null).err().as_deref(),
        Some("plugin: null descriptor")
    );
    let (world, _) = runtime.compose(COMPOSITION, &data()).unwrap();
    let mut unwired = runtime.engine(&world).unwrap();
    assert!(unwired.wire().unwrap_err().starts_with("wiring:"));
    // The composition table refuses a missing data source.
    let mut error = Vec::new();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    // SAFETY: every argument outlives the call.
    let status = unsafe {
        (antwika_composition::api().compose)(
            FfiStr::borrowed(COMPOSITION),
            std::ptr::null(),
            ByteSink::into(&mut a),
            ByteSink::into(&mut b),
            ByteSink::into(&mut error),
        )
    };
    assert_eq!((status, error.as_slice()), (1, &b"no data source"[..]));
}

#[test]
fn refuses_tables_for_another_abi() {
    let mut old_engine = *antwika_engine::api();
    old_engine.abi_version = 99;
    let mut old_composition = *antwika_composition::api();
    old_composition.abi_version = 98;
    // SAFETY: the tables outlive the calls.
    unsafe {
        let error = Runtime::from_tables(&old_engine, &old_composition, None)
            .err()
            .unwrap();
        assert_eq!(
            error,
            format!(
                "engine ABI 99, composition ABI 98, expected {}",
                antwika_abi::ABI_VERSION
            )
        );
        assert!(Runtime::from_tables(std::ptr::null(), antwika_composition::api(), None).is_err());
        assert!(Runtime::from_tables(antwika_engine::api(), std::ptr::null(), None).is_err());
    }
}

/// Counts runs and leaves the columns as they are.
struct Counting(AtomicU32);

impl Compute for Counting {
    fn run(
        &self,
        _: &str,
        _: &KernelInput<'_>,
        _: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn lends_a_gpu_to_systems_placed_on_it() {
    let text = String::from_utf8(
        antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap(),
    )
    .unwrap();
    let gpu = text.replace(
        "(name: \"blink\", run_on: Cpu",
        "(name: \"blink\", run_on: Gpu",
    );
    let data = data().with(COMPOSITION, gpu.into_bytes());
    let runtime = runtime();
    let (world, manifest) = runtime.compose(COMPOSITION, &data).unwrap();
    let mut engine = runtime.engine(&world).unwrap();
    engine.replace_plugins(plugins(&manifest.plugins)).unwrap();
    assert!(engine.tick(1).unwrap_err().contains("NoCompute"));
    let counting = Arc::new(Counting(AtomicU32::new(0)));
    engine.set_compute(Arc::clone(&counting) as Arc<dyn Compute>);
    engine.tick(3).unwrap();
    assert_eq!(counting.0.load(Ordering::Relaxed), 3);
}

#[test]
fn reports_only_what_changed() {
    use antwika_abi::runtime::Delta;
    let runtime = runtime();
    let (world, manifest) = runtime.compose(COMPOSITION, &data()).unwrap();
    let mut engine = runtime.engine(&world).unwrap();
    engine.replace_plugins(plugins(&manifest.plugins)).unwrap();
    assert!(matches!(engine.delta().unwrap(), Delta::Everything(_)));
    engine.tick(3).unwrap();
    let Delta::Values { tick, columns } = engine.delta().unwrap() else {
        panic!("values expected")
    };
    assert_eq!(tick, 3);
    assert_eq!(columns.len(), 2);
    assert_eq!(
        engine.delta().unwrap(),
        Delta::Values {
            tick: 3,
            columns: vec![]
        }
    );
    let saved = engine.snapshot();
    engine.load(&saved).unwrap();
    assert!(matches!(engine.delta().unwrap(), Delta::Everything(_)));
}

#[test]
fn works_a_tick_out_in_pieces_as_one_run_whole() {
    // D-462: an engine stepped a piece at a time comes to the state of
    // one ticked at once, and is as it was until its last piece.
    let runtime = runtime();
    let (world, manifest) = runtime.compose(COMPOSITION, &data()).unwrap();
    let wired = || {
        let mut engine = runtime.engine(&world).unwrap();
        for plugin in plugins(&manifest.plugins) {
            engine.add_plugin(plugin).unwrap();
        }
        engine.wire().unwrap();
        engine
    };
    let mut unwired = runtime.engine(&world).unwrap();
    assert_eq!(unwired.slice(), Err("wire the systems first".into()));
    let (mut whole, mut pieces) = (wired(), wired());
    let before = pieces.snapshot();
    assert_eq!(pieces.slice(), Ok(false), "a system's run, and more to do");
    assert_eq!(pieces.snapshot(), before, "as it was, under way");
    let mut steps = 1;
    while !pieces.slice().unwrap() {
        steps += 1;
    }
    assert!(steps >= 1);
    whole.tick(1).unwrap();
    assert_eq!(pieces.snapshot(), whole.snapshot());
    // A tick under way is the first of those run whole.
    assert_eq!(pieces.slice(), Ok(false));
    pieces.tick(2).unwrap();
    whole.tick(2).unwrap();
    assert_eq!(pieces.snapshot(), whole.snapshot());
    // An input pushed while one is under way begins it again, so that it
    // sees it; a load forgets it.
    let event = antwika_domain::input::InputEvent {
        tick: 3,
        kind: 0,
        words: vec![1],
    };
    assert_eq!(pieces.slice(), Ok(false));
    pieces.push_input(&event);
    while !pieces.slice().unwrap() {}
    whole.push_input(&event);
    whole.tick(1).unwrap();
    assert_eq!(pieces.snapshot(), whole.snapshot());
    assert_eq!(pieces.slice(), Ok(false));
    pieces.load(&before).unwrap();
    assert_eq!(pieces.snapshot(), before);
    while !pieces.slice().unwrap() {}
    let mut again = wired();
    again.tick(1).unwrap();
    assert_eq!(pieces.snapshot(), again.snapshot());
}
