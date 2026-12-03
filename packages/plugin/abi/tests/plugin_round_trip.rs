//! A plugin defined here is loaded and run through the host adapter.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::host::load_descriptor;
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, ENTRY_SYMBOL, export_plugin};
use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::input::InputEvent;
use antwika_domain::schema::SchemaHash;
use antwika_domain::storage::SparseSet;
use antwika_ports::plugin_host::PluginError;
use antwika_ports::system::{ColumnWrite, KernelError, KernelInput, KernelOutput};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Writes `2 * A + add` and turns each input event into commands.
struct Doubler;

impl CpuKernel for Doubler {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let a = kernel.read(0);
        assert!(kernel.read(5).is_empty());
        let add = u32::try_from(kernel.setting("add", 0)).unwrap_or(0);
        let offset = u32::try_from(kernel.tick() + kernel.seed()).unwrap_or(0);
        for (slot, value) in kernel.writes()[0].entries() {
            value[0] = a.get(slot).map_or(0, |v| v[0] * 2) + add + offset;
        }
        let inputs: Vec<(u32, Vec<u32>)> = kernel
            .inputs()
            .map(|(kind, words)| (kind, words.to_vec()))
            .collect();
        for (kind, words) in inputs {
            let entity = Entity::new(words[0], 0);
            if !kernel.is_alive(entity) {
                return Err(7);
            }
            let command = match kind {
                0 => PluginCommand::Insert {
                    entity,
                    write: 0,
                    value: vec![99],
                },
                1 => PluginCommand::Remove { entity, write: 0 },
                2 => PluginCommand::Despawn(entity),
                3 => PluginCommand::Spawn(vec![(0, vec![5])]),
                4 => PluginCommand::Spawn(vec![(9, vec![5])]),
                _ => PluginCommand::Remove { entity, write: 9 },
            };
            kernel.command(&command);
        }
        Ok(())
    }
}

/// Fails with code 0, which the ABI turns into 1.
struct Fails;

impl CpuKernel for Fails {
    fn run(_: &mut Kernel<'_>) -> Result<(), u32> {
        Err(0)
    }
}

static READS: [FfiStr; 1] = [FfiStr::new("A")];
static WRITES: [FfiStr; 1] = [FfiStr::new("B")];
static SCHEMAS: [SchemaEntry; 1] = [SchemaEntry {
    component: FfiStr::new("A"),
    hash: [1; 32],
}];
static SYSTEMS: [SystemEntry; 2] = [
    SystemEntry {
        name: FfiStr::new("double"),
        reads: FfiSlice::new(&READS),
        writes: FfiSlice::new(&WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::new("@compute fn main() {}"),
        split: true,
        cpu: run_kernel::<Doubler>,
    },
    SystemEntry {
        name: FfiStr::new("fails"),
        reads: FfiSlice::new(&[]),
        writes: FfiSlice::new(&[]),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<Fails>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("test"),
    version: FfiStr::new("1.2.3"),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

fn schemas() -> BTreeMap<String, SchemaHash> {
    BTreeMap::from([("A".to_string(), SchemaHash([1; 32]))])
}

fn load() -> antwika_ports::plugin_host::LoadedPlugin {
    // SAFETY: the descriptor is static.
    unsafe { load_descriptor(descriptor(), &schemas(), Some(Arc::new(()))) }.unwrap()
}

fn run(system: usize, inputs: &[InputEvent]) -> (Result<(), KernelError>, Vec<u32>, Vec<Command>) {
    let plugin = load();
    let a = SparseSet::from_parts(1, vec![0, 2], vec![10, 20]).unwrap();
    let mut b = SparseSet::from_parts(1, vec![0, 1, 2], vec![0, 0, 0]).unwrap();
    let config = BTreeMap::from([("add".to_string(), 1)]);
    let reads = [a.view()];
    let input = KernelInput {
        tick: 2,
        seed: 3,
        lineage: 0,
        frame: 0,
        generations: &[0, 0, 0],
        reads: &reads,
        write_ids: &[4],
        config: &config,
        inputs,
    };
    let (slots, values) = b.split_mut();
    let mut output = KernelOutput {
        writes: vec![ColumnWrite {
            words: 1,
            slots,
            values,
            merge: &[],
        }],
        commands: vec![],
    };
    let result = plugin.systems[system].run_cpu(&input, &mut output);
    let commands = output.commands;
    (result, b.values().to_vec(), commands)
}

#[test]
fn loads_and_describes_the_plugin() {
    let plugin = load();
    assert_eq!(ENTRY_SYMBOL, "antwika_plugin_v1");
    assert_eq!(
        (plugin.name.as_str(), plugin.version.as_str()),
        ("test", "1.2.3")
    );
    let double = plugin.systems[0].descriptor();
    assert_eq!(double.name, "double");
    assert_eq!(double.reads, vec!["A"]);
    assert_eq!(double.writes, vec!["B"]);
    assert!(double.wgsl.is_some() && double.split);
    assert!(!plugin.systems[1].descriptor().split);
    assert_eq!(plugin.systems[1].descriptor().wgsl, None);
}

#[test]
fn runs_kernels_and_maps_commands_to_component_ids() {
    let event = |kind, slot| InputEvent {
        tick: 2,
        kind,
        words: vec![slot],
    };
    let (result, values, commands) = run(0, &[event(0, 1), event(1, 1), event(2, 2), event(3, 0)]);
    assert_eq!(result, Ok(()));
    assert_eq!(values, vec![26, 6, 46]);
    let one = Entity::new(1, 0);
    assert_eq!(
        commands,
        vec![
            Command::Insert {
                entity: one,
                component: 4,
                value: vec![99]
            },
            Command::Remove {
                entity: one,
                component: 4
            },
            Command::Despawn(Entity::new(2, 0)),
            Command::Spawn(vec![(4, vec![5])]),
        ]
    );
}

#[test]
fn reports_kernel_failures_and_bad_commands() {
    let (result, _, _) = run(1, &[]);
    assert_eq!(result, Err(KernelError("fails failed with code 1".into())));
    let (result, _, _) = run(
        0,
        &[InputEvent {
            tick: 2,
            kind: 0,
            words: vec![9],
        }],
    );
    assert_eq!(result, Err(KernelError("double failed with code 7".into())));
    for kind in [4, 5] {
        let (result, _, _) = run(
            0,
            &[InputEvent {
                tick: 2,
                kind,
                words: vec![0],
            }],
        );
        assert_eq!(
            result,
            Err(KernelError("double sent a malformed command".into()))
        );
    }
    // SAFETY: a null context is allowed and refused.
    assert_eq!(unsafe { run_kernel::<Fails>(std::ptr::null()) }, u32::MAX);
}

#[test]
fn refuses_mismatched_plugins() {
    let mut other = BTreeMap::from([("A".to_string(), SchemaHash([2; 32]))]);
    // SAFETY: the descriptor is static.
    let mismatch = unsafe { load_descriptor(descriptor(), &other, None) };
    assert_eq!(
        mismatch.err(),
        Some(PluginError::SchemaMismatch {
            plugin: "test".into(),
            component: "A".into()
        })
    );
    other.clear();
    // SAFETY: as above.
    assert!(unsafe { load_descriptor(descriptor(), &other, None) }.is_err());

    let mut wrong = *descriptor();
    wrong.abi_version = 99;
    // SAFETY: as above.
    assert_eq!(
        unsafe { load_descriptor(&wrong, &schemas(), None) }.err(),
        Some(PluginError::AbiVersion {
            plugin: "test".into(),
            found: 99,
            expected: ABI_VERSION
        })
    );

    let bad = [0xffu8];
    let mut unnamed = *descriptor();
    // SAFETY: the pointer outlives the call.
    unnamed.name = unsafe { FfiStr::from_raw(bad.as_ptr(), 1) };
    // SAFETY: as above.
    assert_eq!(
        unsafe { load_descriptor(&unnamed, &schemas(), None) }.err(),
        Some(PluginError::Invalid {
            plugin: "?".into(),
            reason: "name is not UTF-8".into()
        })
    );
    let mut unversioned = *descriptor();
    // SAFETY: as above.
    unversioned.version = unsafe { FfiStr::from_raw(bad.as_ptr(), 1) };
    // SAFETY: as above.
    assert_eq!(
        unsafe { load_descriptor(&unversioned, &schemas(), None) }.err(),
        Some(PluginError::Invalid {
            plugin: "test".into(),
            reason: "version is not UTF-8".into()
        })
    );
}

#[test]
fn runs_over_an_empty_written_column() {
    let plugin = load();
    let a = SparseSet::new(1);
    let reads = [a.view()];
    let config = BTreeMap::new();
    let input = KernelInput {
        tick: 0,
        seed: 0,
        lineage: 0,
        frame: 0,
        generations: &[0],
        reads: &reads,
        write_ids: &[0],
        config: &config,
        inputs: &[],
    };
    let mut output = KernelOutput {
        writes: vec![ColumnWrite {
            words: 1,
            slots: &[],
            values: &mut [],
            merge: &[],
        }],
        commands: vec![],
    };
    assert_eq!(plugin.systems[0].run_cpu(&input, &mut output), Ok(()));
}
