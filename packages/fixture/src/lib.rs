//! The engine's test fixture, not a game: rings of lamps, each lit the
//! tick after the lamp it follows is dark (`blink`, on the CPU or the
//! GPU), and a tally of the ticks each was lit (`tally`, on the CPU
//! only), which a key pressed raises by a hundred. The engine's own tests
//! compose, run, save, steer and draw it.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;

/// The fixture's components, generated from `data/schemas/*.ron`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

use components::{Follows, Lamp, Tally};

/// Whether `source` is a live entity with a lit lamp. A dead or missing
/// one is dark.
fn lit(generations: &[u32], lamps: ColumnRef<'_>, source: Entity) -> bool {
    let alive = usize::try_from(source.slot)
        .ok()
        .and_then(|slot| generations.get(slot))
        == Some(&source.generation);
    alive
        && lamps
            .get(source.slot)
            .is_some_and(|words| Lamp::read(words).lit)
}

/// The blink kernel.
pub struct Blink;

antwika_abi::reads! {
    /// The components `blink` reads.
    pub struct BlinkReads {
        follows: crate::Follows,
        lamp: crate::Lamp,
    }
}

antwika_abi::writes! {
    /// The components `blink` writes.
    pub struct BlinkWrites {
        lamp: crate::Lamp,
    }
}

impl CpuKernel for Blink {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = BlinkReads::of(kernel);
        let generations = kernel.generations();
        let Some(BlinkWrites { lamp: out, .. }) = BlinkWrites::of(kernel) else {
            return Err(1);
        };
        for (slot, value) in out.entries() {
            let source = reading
                .follows
                .get(slot)
                .is_some_and(|w| lit(generations, reading.lamp, Follows::read(w).source));
            Lamp { lit: !source }.write(value);
        }
        Ok(())
    }
}

/// The tally kernel: a lit lamp's tally goes up by one a tick, and every
/// tally by a hundred for each key pressed.
pub struct Count;

antwika_abi::reads! {
    /// The components `tally` reads.
    pub struct TallyReads {
        lamp: crate::Lamp,
    }
}

antwika_abi::writes! {
    /// The components `tally` writes.
    pub struct TallyWrites {
        tally: crate::Tally,
    }
}

impl CpuKernel for Count {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let lamps = TallyReads::of(kernel).lamp;
        let pressed = kernel
            .inputs()
            .filter(|(_, words)| words.first() == Some(&1))
            .count();
        let bonus = u32::try_from(pressed)
            .unwrap_or(u32::MAX)
            .saturating_mul(100);
        let Some(TallyWrites { tally, .. }) = TallyWrites::of(kernel) else {
            return Err(1);
        };
        for (slot, value) in tally.entries() {
            let on = lamps.get(slot).is_some_and(|w| Lamp::read(w).lit);
            let count = Tally::read(value)
                .count
                .saturating_add(u32::from(on))
                .saturating_add(bonus);
            Tally { count }.write(value);
        }
        Ok(())
    }
}

static SCHEMAS: [SchemaEntry; 3] = [Follows::SCHEMA, Lamp::SCHEMA, Tally::SCHEMA];
static SYSTEMS: [SystemEntry; 2] = [
    SystemEntry {
        name: FfiStr::new("blink"),
        reads: FfiSlice::new(&BlinkReads::NAMES),
        writes: FfiSlice::new(&BlinkWrites::NAMES),
        spawns: FfiSlice::new(&BlinkWrites::SPAWNS),
        wgsl: FfiStr::new(include_str!("../kernels/gpu.wgsl")),
        split: true,
        cpu: run_kernel::<Blink>,
    },
    SystemEntry {
        name: FfiStr::new("tally"),
        reads: FfiSlice::new(&TallyReads::NAMES),
        writes: FfiSlice::new(&TallyWrites::NAMES),
        spawns: FfiSlice::new(&TallyWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: true,
        cpu: run_kernel::<Count>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("fixture"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system(index: usize) -> Arc<dyn System> {
        load_alone(descriptor).unwrap().systems.remove(index)
    }

    #[test]
    fn a_lamp_is_lit_after_the_one_it_follows_is_dark() {
        // Slots 0 and 1 are dark and lit; 2 follows 0, 3 follows 1, 4 a
        // dead entity, and 5 follows nothing.
        let (dark, lit) = (Entity::new(0, 0).to_words(), Entity::new(1, 0).to_words());
        let dead = Entity::new(0, 9).to_words();
        let reads = [
            column(2, &[(2, &dark), (3, &lit), (4, &dead)]),
            column(
                1,
                &[
                    (0, &[0]),
                    (1, &[1]),
                    (2, &[0]),
                    (3, &[0]),
                    (4, &[0]),
                    (5, &[0]),
                ],
            ),
        ];
        let mut writes = [reads[1].clone()];
        run_system(system(0).as_ref(), &reads, &mut writes, 6, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].values(), &[1, 1, 1, 0, 1, 1]);
    }

    #[test]
    fn a_tally_counts_the_ticks_its_lamp_is_lit() {
        let reads = [column(1, &[(0, &[1]), (1, &[0])])];
        let mut writes = [column(1, &[(0, &[4]), (1, &[4]), (2, &[4])])];
        run_system(system(1).as_ref(), &reads, &mut writes, 3, &BTreeMap::new()).unwrap();
        assert_eq!(writes[0].values(), &[5, 4, 4]);
    }

    #[test]
    fn fails_without_its_written_column() {
        for index in [0, 1] {
            assert!(run_system(system(index).as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        }
    }
}
