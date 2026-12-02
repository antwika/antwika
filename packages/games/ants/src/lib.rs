//! An ant colony: a thousand ants look for sugar and carry it home,
//! finding their way by scent (D-71). Ants out looking leave a scent
//! toward home and follow the scent toward sugar; ants carrying sugar
//! leave the scent toward sugar and follow the one toward home. A trail
//! is stronger nearer where it starts, and fades.
//!
//! Its systems:
//!
//! - `ants` moves every ant, on the GPU with a CPU twin. Many ants stand
//!   on one tile, so the scent they leave there and the sugar they bring
//!   home are merged contributions, added atomically on the GPU.
//! - `lure` adds scent where the nest and the sugar are, to the same
//!   merged Scent as the ants: CPU and GPU contributions together.
//! - `trail` keeps each tile's scent, fading, with this tick's added.
//! - `tally` counts the sugar brought home.
//!
//! The shared `place` draws the ants and `readout` the count.
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

/// The game's own component types, generated from `data/schemas`.
pub mod components {
    include!(concat!(env!("OUT_DIR"), "/components.rs"));
}

mod ants;

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use common_components::rules::split;
use common_components::{Body, Number};
use components::{Ant, Haul, Hill, Patch, Scent, Trail};

pub use ants::{HEIGHT, WIDTH, cell, mix};

/// How much scent the nest and each pile of sugar give off a tick.
const LURE: u32 = 256;
/// A trail loses this fraction of itself a tick, as a shift.
const FADE: u32 = 7;
/// The strongest a trail gets.
const STRONGEST: u32 = 65_535;
/// From these strengths on, a trail is drawn one shade stronger.
const SHADES: [u32; 4] = [256, 1024, 4096, 16384];

/// The lure kernel.
pub struct Lure;

impl CpuKernel for Lure {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let patches = kernel.read(0);
        let [scents] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in scents.entries() {
            let kind = patches.get(slot).map_or(0, |words| Patch::read(words).kind);
            let scent = Scent {
                food: if kind == ants::SUGAR { LURE } else { 0 },
                home: if kind == ants::NEST { LURE } else { 0 },
            };
            scent.write(value);
        }
        Ok(())
    }
}

/// How strong a trail is drawn: 0 not at all, 1 to 4.
fn shade(strength: u32) -> u32 {
    u32::try_from(SHADES.iter().filter(|&&from| strength >= from).count()).unwrap_or(0)
}

/// The trail kernel.
pub struct Fade;

impl CpuKernel for Fade {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let scents = kernel.read(0);
        let [trails] = kernel.writes() else {
            return Err(1);
        };
        for (slot, value) in trails.entries() {
            let mut trail = Trail::read(value);
            let added = scents.get(slot).map_or(Scent::default(), Scent::read);
            let keep = |held: u32, new: u32| {
                held.saturating_sub(held >> FADE)
                    .saturating_add(new)
                    .min(STRONGEST)
            };
            trail.food = keep(trail.food, added.food);
            trail.home = keep(trail.home, added.home);
            let (food, home) = (shade(trail.food), shade(trail.home));
            trail.look = if food > 0 && trail.food >= trail.home {
                food.saturating_add(4)
            } else {
                home
            };
            trail.write(value);
        }
        Ok(())
    }
}

/// The tally kernel.
pub struct Tally;

impl CpuKernel for Tally {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let brought = kernel
            .read(0)
            .value_at(0)
            .map_or(0, |words| Haul::read(words).count);
        let [hills, numbers] = kernel.writes() else {
            return Err(1);
        };
        let mut total = 0;
        for (_, value) in hills.entries() {
            let mut hill = Hill::read(value);
            hill.delivered = hill.delivered.saturating_add(brought);
            total = hill.delivered;
            hill.write(value);
        }
        for (_, value) in numbers.entries() {
            let mut number = Number::read(value);
            (number.low, number.high) = split(u64::from(total));
            number.write(value);
        }
        Ok(())
    }
}

static ANTS_READS: [FfiStr; 2] = [FfiStr::new(Trail::NAME), FfiStr::new(Patch::NAME)];
static ANTS_WRITES: [FfiStr; 4] = [
    FfiStr::new(Ant::NAME),
    FfiStr::new(Body::NAME),
    FfiStr::new(Scent::NAME),
    FfiStr::new(Haul::NAME),
];
static LURE_READS: [FfiStr; 1] = [FfiStr::new(Patch::NAME)];
static LURE_WRITES: [FfiStr; 1] = [FfiStr::new(Scent::NAME)];
static TRAIL_READS: [FfiStr; 1] = [FfiStr::new(Scent::NAME)];
static TRAIL_WRITES: [FfiStr; 1] = [FfiStr::new(Trail::NAME)];
static TALLY_READS: [FfiStr; 1] = [FfiStr::new(Haul::NAME)];
static TALLY_WRITES: [FfiStr; 2] = [FfiStr::new(Hill::NAME), FfiStr::new(Number::NAME)];
static SCHEMAS: [SchemaEntry; 8] = [
    Ant::SCHEMA,
    Body::SCHEMA,
    Haul::SCHEMA,
    Hill::SCHEMA,
    Number::SCHEMA,
    Patch::SCHEMA,
    Scent::SCHEMA,
    Trail::SCHEMA,
];
static SYSTEMS: [SystemEntry; 4] = [
    SystemEntry {
        name: FfiStr::new("ants"),
        reads: FfiSlice::new(&ANTS_READS),
        writes: FfiSlice::new(&ANTS_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::new(include_str!("../kernels/gpu.wgsl")),
        cpu: run_kernel::<ants::Forage>,
    },
    SystemEntry {
        name: FfiStr::new("lure"),
        reads: FfiSlice::new(&LURE_READS),
        writes: FfiSlice::new(&LURE_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Lure>,
    },
    SystemEntry {
        name: FfiStr::new("trail"),
        reads: FfiSlice::new(&TRAIL_READS),
        writes: FfiSlice::new(&TRAIL_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Fade>,
    },
    SystemEntry {
        name: FfiStr::new("tally"),
        reads: FfiSlice::new(&TALLY_READS),
        writes: FfiSlice::new(&TALLY_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<Tally>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("game_ants"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_host_static::load_alone;
    use antwika_test_kit::{column, empty, run_system};
    use std::collections::BTreeMap;

    #[test]
    fn every_system_fails_without_its_written_columns() {
        for system in load_alone(descriptor).unwrap().systems {
            assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        }
    }

    #[test]
    fn trails_fade_and_take_the_stronger_shade() {
        let system = load_alone(descriptor).unwrap().systems.remove(2);
        let scent = Scent {
            food: 600,
            home: 70,
        }
        .to_words();
        let reads = [column(Scent::WORDS as u32, &[(0, &scent)])];
        let mut writes = [column(
            Trail::WORDS as u32,
            &[
                (0, &Trail::default().to_words()),
                (
                    1,
                    &Trail {
                        food: 0,
                        home: 640,
                        look: 0,
                    }
                    .to_words(),
                ),
            ],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 2, &BTreeMap::new()).unwrap();
        let trail = |slot| Trail::read(writes[0].get(slot).unwrap());
        assert_eq!(
            trail(0),
            Trail {
                food: 600,
                home: 70,
                look: 5
            }
        );
        assert_eq!(
            trail(1),
            Trail {
                food: 0,
                home: 635,
                look: 1
            }
        );
        assert_eq!(shade(0), 0);
        assert_eq!(shade(STRONGEST), 4);
        let mut writes = empty(&[Hill::WORDS, Number::WORDS]);
        let tally = load_alone(descriptor).unwrap().systems.remove(3);
        run_system(
            tally.as_ref(),
            &[column(1, &[])],
            &mut writes,
            0,
            &BTreeMap::new(),
        )
        .unwrap();
    }

    #[test]
    fn cells_count_row_by_row_and_the_hash_spreads() {
        assert_eq!(cell(3, 2), 2 * WIDTH as u32 + 3);
        assert_ne!(mix(1, 2, 3), mix(1, 2, 4));
        assert_eq!(HEIGHT, 40);
    }
}
