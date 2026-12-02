//! The input system: keeps which keys are held. An input event of kind k
//! with word 1 sets bit k of every `Held`, with word 0 clears it (D-58).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use arcade_components::Held;

/// The input kernel.
pub struct Input;

impl CpuKernel for Input {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let events: Vec<(u32, bool)> = kernel
            .inputs()
            .map(|(kind, words)| (kind, words.first() == Some(&1)))
            .collect();
        let [held] = kernel.writes() else {
            return Err(1);
        };
        for (_, value) in held.entries() {
            let mut keys = Held::read(value);
            for &(kind, pressed) in &events {
                let bit = 1u32.checked_shl(kind).unwrap_or(0);
                keys.bits = if pressed {
                    keys.bits | bit
                } else {
                    keys.bits & !bit
                };
            }
            keys.write(value);
        }
        Ok(())
    }
}

static WRITES: [FfiStr; 1] = [FfiStr::new(Held::NAME)];
static SCHEMAS: [SchemaEntry; 1] = [Held::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("input"),
    reads: FfiSlice::new(&[]),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<Input>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_input"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_abi::host::load_descriptor;
    use antwika_domain::schema::SchemaHash;
    use antwika_ports::system::System;
    use antwika_test_kit::run_system;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        let schemas: BTreeMap<String, SchemaHash> = SCHEMAS
            .iter()
            // SAFETY: static strings.
            .map(|entry| {
                (
                    unsafe { entry.component.as_str() }.unwrap().to_string(),
                    SchemaHash(entry.hash),
                )
            })
            .collect();
        // SAFETY: the descriptor is static.
        let plugin = unsafe { load_descriptor(descriptor(), &schemas, None) }.unwrap();
        Arc::clone(&plugin.systems[0])
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
    }
}
