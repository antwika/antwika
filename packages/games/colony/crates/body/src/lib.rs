//! The colony's systems of bodies: newcomers arrive, wounds, slips, wear and fuel burnt (D-76, D-217, D-423, D-428).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod aging;
mod arrive;
mod burn;
mod fray;
mod grime;
mod injury;
mod melee;
mod slip;
mod wear;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use arrive::Arrive;
use burn::Burn;
use colony_core::*;
use injury::Injure;
use slip::Slip;
use wear::Wearing;

/// The `arrive` system.
pub const ARRIVE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("arrive"),
    reads: FfiSlice::new(&ArriveReads::NAMES),
    writes: FfiSlice::new(&ArriveWrites::NAMES),
    spawns: FfiSlice::new(&ArriveWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Arrive>,
};

/// The `injury` system.
pub const INJURY_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("injury"),
    reads: FfiSlice::new(&InjuryReads::NAMES),
    writes: FfiSlice::new(&InjuryWrites::NAMES),
    spawns: FfiSlice::new(&InjuryWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Injure>,
};

/// The `grime` system.
pub const GRIME_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("grime"),
    reads: FfiSlice::new(&colony_core::grime::GrimeReads::NAMES),
    writes: FfiSlice::new(&colony_core::grime::GrimeWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::grime::GrimeWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<grime::Soiling>,
};

/// The `slip` system.
pub const SLIP_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("slip"),
    reads: FfiSlice::new(&colony_core::slip::SlipReads::NAMES),
    writes: FfiSlice::new(&colony_core::slip::SlipWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::slip::SlipWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Slip>,
};

/// The `wear` system.
pub const WEAR_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("wear"),
    reads: FfiSlice::new(&WearReads::NAMES),
    writes: FfiSlice::new(&WearWrites::NAMES),
    spawns: FfiSlice::new(&WearWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Wearing>,
};

/// The `aging` system.
pub const AGING_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("aging"),
    reads: FfiSlice::new(&colony_core::aging::AgingReads::NAMES),
    writes: FfiSlice::new(&colony_core::aging::AgingWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::aging::AgingWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<aging::Aging>,
};

/// The `burn` system.
pub const BURN_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("burn"),
    reads: FfiSlice::new(&BurnReads::NAMES),
    writes: FfiSlice::new(&BurnWrites::NAMES),
    spawns: FfiSlice::new(&BurnWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Burn>,
};

/// The `fray` system.
pub const FRAY_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("fray"),
    reads: FfiSlice::new(&colony_core::fray::FrayReads::NAMES),
    writes: FfiSlice::new(&colony_core::fray::FrayWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::fray::FrayWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<fray::Fallen>,
};

/// The `melee` system.
pub const MELEE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("melee"),
    reads: FfiSlice::new(&colony_core::melee::MeleeReads::NAMES),
    writes: FfiSlice::new(&colony_core::melee::MeleeWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::melee::MeleeWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<melee::Fighting>,
};

/// This crate's systems as a plugin, for its tests.
#[cfg(test)]
fn descriptor() -> &'static antwika_abi::descriptor::PluginDescriptor {
    use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
    static SYSTEMS: [SystemEntry; 6] = [
        ARRIVE_SYSTEM,
        INJURY_SYSTEM,
        SLIP_SYSTEM,
        WEAR_SYSTEM,
        BURN_SYSTEM,
        AGING_SYSTEM,
    ];
    static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
        abi_version: antwika_abi::ABI_VERSION,
        name: FfiStr::new("game_colony"),
        version: FfiStr::new(env!("CARGO_PKG_VERSION")),
        schemas: FfiSlice::new(&colony_core::SCHEMAS),
        systems: FfiSlice::new(&SYSTEMS),
    };
    &DESCRIPTOR
}
