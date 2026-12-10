//! Loads fixture plugins compiled from `fixtures/plugin.rs`.

use antwika_host_native::{NativeHost, file_name};
use antwika_ports::plugin_host::{PluginError, PluginHost};
use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
use std::collections::BTreeMap;

fn host() -> (NativeHost, tempfile::TempDir) {
    let copies = tempfile::tempdir().unwrap();
    (
        NativeHost::with_copies(env!("FIXTURE_DIR"), copies.path()),
        copies,
    )
}

#[test]
fn loads_a_plugin_and_runs_its_kernel() {
    let (mut host, copies) = host();
    assert_eq!(host.dir().to_string_lossy(), env!("FIXTURE_DIR"));
    let plugin = host.load("fixture", &BTreeMap::new()).unwrap();
    assert_eq!(
        (plugin.name.as_str(), plugin.version.as_str()),
        ("fixture", "0.0.1")
    );
    let system = &plugin.systems[0];
    assert_eq!(system.descriptor().writes, vec!["Answer"]);
    let config = BTreeMap::new();
    let input = KernelInput {
        tick: 0,
        seed: 0,
        lineage: 0,
        frame: 0,
        generations: &[],
        reads: &[],
        write_ids: &[0],
        config: &config,
        inputs: &[],
    };
    let (slots, mut values) = ([0, 1], [0, 0]);
    let mut output = KernelOutput {
        writes: vec![ColumnWrite {
            words: 1,
            slots: &slots,
            values: &mut values,
            merge: &[],
        }],
        commands: vec![],
    };
    system.run_cpu(&input, &mut output).unwrap();
    assert_eq!(values, [42, 42]);
    // The copy was removed once mapped; loading again makes a new one.
    // Windows keeps a loaded library's file: its copy stays until the
    // library is unloaded.
    let left = std::fs::read_dir(copies.path()).unwrap().count();
    assert_eq!(left, usize::from(cfg!(windows)));
    assert!(host.load("fixture", &BTreeMap::new()).is_ok());
}

#[test]
fn refuses_missing_and_mismatched_plugins() {
    let (mut host, _copies) = host();
    assert!(matches!(
        host.load("missing", &BTreeMap::new()),
        Err(PluginError::NotFound(_))
    ));
    assert!(matches!(
        host.load("fixture_old", &BTreeMap::new()),
        Err(PluginError::AbiVersion {
            found: 99,
            expected: antwika_abi::ABI_VERSION,
            ..
        })
    ));
    assert_eq!(
        host.load("fixture_empty", &BTreeMap::new()).err(),
        Some(PluginError::Invalid {
            plugin: "fixture_empty".into(),
            reason: "no `antwika_plugin_v1` symbol".into()
        })
    );
}

#[test]
fn reports_libraries_that_cannot_be_loaded_or_copied() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(file_name("junk")), b"not a library").unwrap();
    let copies = tempfile::tempdir().unwrap();
    let mut host = NativeHost::with_copies(dir.path(), copies.path());
    assert!(matches!(
        host.load("junk", &BTreeMap::new()),
        Err(PluginError::Invalid { .. })
    ));
    // The copies folder cannot be made inside a file.
    let blocked = copies.path().join("file");
    std::fs::write(&blocked, b"").unwrap();
    let mut host = NativeHost::with_copies(dir.path(), blocked.join("sub"));
    assert!(matches!(
        host.load("junk", &BTreeMap::new()),
        Err(PluginError::Invalid { .. })
    ));
    assert_eq!(NativeHost::new(dir.path()).dir(), dir.path());
}

#[test]
fn loads_engine_and_composition_libraries() {
    let copies = tempfile::tempdir().unwrap();
    let dir = |name: &str| format!("{}/{name}", env!("FIXTURE_DIR"));
    assert!(
        NativeHost::with_copies(dir("runtime"), copies.path())
            .runtime()
            .is_ok()
    );
    let old = NativeHost::with_copies(dir("runtime-old"), copies.path())
        .runtime()
        .err()
        .unwrap();
    assert!(old.contains("ABI 99"), "{old}");
    let missing = NativeHost::with_copies(dir("nowhere"), copies.path())
        .runtime()
        .err()
        .unwrap();
    assert!(missing.starts_with("NotFound"), "{missing}");
    // The engine is there but the composition is not.
    let half = tempfile::tempdir().unwrap();
    let engine = antwika_host_native::file_name("antwika_engine");
    std::fs::copy(
        format!("{}/{engine}", dir("runtime")),
        half.path().join(&engine),
    )
    .unwrap();
    assert!(
        NativeHost::with_copies(half.path(), copies.path())
            .runtime()
            .is_err()
    );
}

#[test]
fn hands_out_raw_plugins() {
    use antwika_abi::runtime::RawPluginHost;
    let (mut host, _copies) = host();
    let raw = host.raw("fixture").unwrap();
    assert!(!raw.descriptor.is_null() && raw.library.is_some());
    assert!(host.raw("missing").is_err());
    assert_eq!(
        host.raw("fixture_null").err(),
        Some(PluginError::Invalid {
            plugin: "fixture_null".into(),
            reason: "null descriptor".into()
        })
    );
}
