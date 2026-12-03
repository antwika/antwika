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
use common_components::Held;

/// The input kernel.
pub struct Input;

antwika_abi::reads! {
    /// The components `input` reads.
    pub struct InputReads {
    }
}

antwika_abi::writes! {
    /// The components `input` writes.
    pub struct InputWrites {
        held: crate::Held,
    }
}

impl CpuKernel for Input {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let events: Vec<(u32, bool)> = kernel
            .inputs()
            .map(|(kind, words)| (kind, words.first() == Some(&1)))
            .collect();
        let Some(InputWrites { held, .. }) = InputWrites::of(kernel) else {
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

static SCHEMAS: [SchemaEntry; 1] = [Held::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("input"),
    reads: FfiSlice::new(&InputReads::NAMES),
    writes: FfiSlice::new(&InputWrites::NAMES),
    spawns: FfiSlice::new(&InputWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Input>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("common_input"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::run_system;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(0)
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
    }
}
