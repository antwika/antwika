//! The clock source system: counts ticks and toggles its output every
//! `period` ticks (D-32). Its phase is a component, so it survives
//! snapshots and hot swaps (D-18).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use logic_gates_components::{ClockOut, ClockPhase};

/// The clock-source kernel.
pub struct ClockSource;

impl CpuKernel for ClockSource {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let period = u32::try_from(kernel.setting("period", 60))
            .unwrap_or(1)
            .max(1);
        let [out, phase] = kernel.writes() else {
            return Err(1);
        };
        if out.slots != phase.slots {
            return Err(2);
        }
        for ((_, out), (_, phase_words)) in out.entries().zip(phase.entries()) {
            let mut level = ClockOut::read(out);
            let mut phase = ClockPhase::read(phase_words);
            phase.count = phase.count.saturating_add(1);
            if phase.count >= period {
                phase.count = 0;
                level.level = !level.level;
            }
            level.write(out);
            phase.write(phase_words);
        }
        Ok(())
    }
}

static WRITES: [FfiStr; 2] = [FfiStr::new(ClockOut::NAME), FfiStr::new(ClockPhase::NAME)];
static SCHEMAS: [SchemaEntry; 2] = [ClockOut::SCHEMA, ClockPhase::SCHEMA];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("clock-source"),
    reads: FfiSlice::new(&[]),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<ClockSource>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("logic_gates_clock_source"),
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

    #[test]
    fn toggles_every_period() {
        let config = BTreeMap::from([("period".to_string(), 3)]);
        let mut writes = [
            column(1, &[(0, &[0]), (1, &[1])]),
            column(1, &[(0, &[1]), (1, &[2])]),
        ];
        run_system(system().as_ref(), &[], &mut writes, 2, &config).unwrap();
        assert_eq!(writes[0].values(), &[0, 0]);
        assert_eq!(writes[1].values(), &[2, 0]);
    }

    #[test]
    fn refuses_columns_that_do_not_match() {
        let config = BTreeMap::new();
        let mut uneven = [column(1, &[(0, &[0])]), column(1, &[(1, &[0])])];
        assert!(run_system(system().as_ref(), &[], &mut uneven, 2, &config).is_err());
        assert!(run_system(system().as_ref(), &[], &mut [], 0, &config).is_err());
    }
}
