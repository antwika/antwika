//! The segment display system: a segment is lit at tick N+1 when its
//! source is high at tick N.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use logic_gates_components::signal::Sources;
use logic_gates_components::{ClockOut, NandOut, SegmentInput, SegmentLit};

/// The segment display kernel.
pub struct SegmentDisplay;

impl CpuKernel for SegmentDisplay {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let input = kernel.read(0);
        let sources = Sources {
            generations: kernel.generations(),
            nand: kernel.read(1),
            clock: kernel.read(2),
        };
        let [lit] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in lit.entries() {
            let level = input
                .get(slot)
                .is_some_and(|w| sources.level(SegmentInput::read(w).source));
            SegmentLit { level }.write(value);
        }
        Ok(())
    }
}

static READS: [FfiStr; 3] = [
    FfiStr::new(SegmentInput::NAME),
    FfiStr::new(NandOut::NAME),
    FfiStr::new(ClockOut::NAME),
];
static WRITES: [FfiStr; 1] = [FfiStr::new(SegmentLit::NAME)];
static SCHEMAS: [SchemaEntry; 4] = [
    SegmentInput::SCHEMA,
    NandOut::SCHEMA,
    ClockOut::SCHEMA,
    SegmentLit::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("segment-display"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<SegmentDisplay>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("logic_gates_segment_display"),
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
    fn lights_segments_whose_source_is_high() {
        let (high, low) = (Entity::new(0, 0).to_words(), Entity::new(1, 0).to_words());
        let reads = [
            column(2, &[(2, &high), (3, &low)]),
            column(1, &[(0, &[1]), (1, &[0])]),
            column(1, &[]),
        ];
        let mut writes = [column(1, &[(2, &[0]), (3, &[1]), (4, &[1])])];
        run_system(system().as_ref(), &reads, &mut writes, 5, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].values(), &[1, 0, 0]);
        assert!(run_system(system().as_ref(), &reads, &mut [], 5, &BTreeMap::new()).is_err());
    }
}
