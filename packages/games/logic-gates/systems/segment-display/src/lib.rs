//! The segment display system: a segment shows its source's level at
//! tick N+1. With an inverse source, it follows the source only while
//! the two disagree, so a flip-flop's outputs briefly agreeing while they
//! change never shows, and every segment of a digit changes on one tick.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use logic_gates_components::signal::Sources;
use logic_gates_components::{NandOut, SegmentInput, SegmentLit};

/// The segment display kernel.
pub struct SegmentDisplay;

impl CpuKernel for SegmentDisplay {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let input = kernel.read(0);
        let sources = Sources {
            generations: kernel.generations(),
            nand: kernel.read(1),
        };
        let [lit] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in lit.entries() {
            let Some(words) = input.get(slot) else {
                SegmentLit { level: false }.write(value);
                continue;
            };
            let segment = SegmentInput::read(words);
            let level = sources.level(segment.source);
            let follow = segment.inverse == Entity::NONE || level != sources.level(segment.inverse);
            if follow {
                SegmentLit { level }.write(value);
            }
        }
        Ok(())
    }
}

static READS: [FfiStr; 2] = [FfiStr::new(SegmentInput::NAME), FfiStr::new(NandOut::NAME)];
static WRITES: [FfiStr; 1] = [FfiStr::new(SegmentLit::NAME)];
static SCHEMAS: [SchemaEntry; 3] = [SegmentInput::SCHEMA, NandOut::SCHEMA, SegmentLit::SCHEMA];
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

    fn input(source: u32, inverse: Entity) -> Vec<u32> {
        [Entity::new(source, 0).to_words(), inverse.to_words()].concat()
    }

    #[test]
    fn follows_the_source_while_its_inverse_disagrees() {
        // Slots 0 and 1 are high, slot 2 low.
        let (high, low) = (Entity::new(1, 0), Entity::new(2, 0));
        let reads = [
            column(
                4,
                &[
                    (3, &input(0, Entity::NONE)),
                    (4, &input(2, Entity::NONE)),
                    (5, &input(0, low)),
                    (6, &input(2, high)),
                    (7, &input(0, high)),
                    (8, &input(2, low)),
                ],
            ),
            column(1, &[(0, &[1]), (1, &[1]), (2, &[0])]),
        ];
        // Segment 9 has no input; 7 and 8 see equal levels and hold.
        let mut writes = [column(
            1,
            &[
                (3, &[0]),
                (4, &[1]),
                (5, &[0]),
                (6, &[1]),
                (7, &[0]),
                (8, &[1]),
                (9, &[1]),
            ],
        )];
        run_system(system().as_ref(), &reads, &mut writes, 10, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].values(), &[1, 0, 1, 0, 0, 1, 0]);
        assert!(run_system(system().as_ref(), &reads, &mut [], 10, &BTreeMap::new()).is_err());
    }
}
