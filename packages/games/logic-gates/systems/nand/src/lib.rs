//! The NAND system: every gate's output at tick N+1 is the NAND of its
//! inputs at tick N (D-22).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use logic_gates_components::signal::Sources;
use logic_gates_components::{ClockOut, InputA, InputB, NandOut};

/// The NAND kernel.
pub struct Nand;

impl CpuKernel for Nand {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let (input_a, input_b) = (kernel.read(0), kernel.read(1));
        let sources = Sources {
            generations: kernel.generations(),
            nand: kernel.read(2),
            clock: kernel.read(3),
        };
        let [out] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in out.entries() {
            let a = input_a
                .get(slot)
                .is_some_and(|w| sources.level(InputA::read(w).source));
            let b = input_b
                .get(slot)
                .is_some_and(|w| sources.level(InputB::read(w).source));
            NandOut { level: !(a && b) }.write(value);
        }
        Ok(())
    }
}

static READS: [FfiStr; 4] = [
    FfiStr::new(InputA::NAME),
    FfiStr::new(InputB::NAME),
    FfiStr::new(NandOut::NAME),
    FfiStr::new(ClockOut::NAME),
];
static WRITES: [FfiStr; 1] = [FfiStr::new(NandOut::NAME)];
static SCHEMAS: [SchemaEntry; 4] = [
    InputA::SCHEMA,
    InputB::SCHEMA,
    NandOut::SCHEMA,
    ClockOut::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("nand"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::new(include_str!("../kernels/gpu.wgsl")),
    cpu: run_kernel::<Nand>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("logic_gates_nand"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_abi::host::load_descriptor;
    use antwika_domain::entity::Entity;
    use antwika_domain::schema::SchemaHash;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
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
    fn computes_the_truth_table_from_tick_n() {
        // Slots 0 and 1 are clocks, low and high. Gates 2 to 5 read every
        // pair, gate 6 reads a dead entity, gate 7 has no inputs.
        let (low, high) = (Entity::new(0, 0).to_words(), Entity::new(1, 0).to_words());
        let dead = Entity::new(0, 9).to_words();
        let reads = [
            column(
                2,
                &[(2, &low), (3, &low), (4, &high), (5, &high), (6, &dead)],
            ),
            column(
                2,
                &[(2, &low), (3, &high), (4, &low), (5, &high), (6, &high)],
            ),
            column(
                1,
                &[
                    (2, &[0]),
                    (3, &[0]),
                    (4, &[0]),
                    (5, &[0]),
                    (6, &[0]),
                    (7, &[0]),
                ],
            ),
            column(1, &[(0, &[0]), (1, &[1])]),
        ];
        let mut writes = [reads[2].clone()];
        run_system(system().as_ref(), &reads, &mut writes, 8, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].values(), &[1, 1, 1, 0, 1, 1]);
    }

    #[test]
    fn fails_without_its_written_column() {
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
    }
}
