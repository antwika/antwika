//! The colony's systems of its society: rooms, coffer, votes and justice, roles, and practice (D-170, D-318, D-428).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod practice;
mod society;
mod trades;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use colony_core::*;
use practice::Practise;
use society::Society;
use trades::Roles;

/// The `society` system.
pub const SOCIETY_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("society"),
    reads: FfiSlice::new(&SocietyReads::NAMES),
    writes: FfiSlice::new(&SocietyWrites::NAMES),
    spawns: FfiSlice::new(&SocietyWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Society>,
};

/// The `roles` system.
pub const ROLES_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("roles"),
    reads: FfiSlice::new(&RolesReads::NAMES),
    writes: FfiSlice::new(&RolesWrites::NAMES),
    spawns: FfiSlice::new(&RolesWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Roles>,
};

/// The `practice` system.
pub const PRACTICE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("practice"),
    reads: FfiSlice::new(&PracticeReads::NAMES),
    writes: FfiSlice::new(&PracticeWrites::NAMES),
    spawns: FfiSlice::new(&PracticeWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Practise>,
};

/// This crate's systems as a plugin, for its tests.
#[cfg(test)]
fn descriptor() -> &'static antwika_abi::descriptor::PluginDescriptor {
    use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
    static SYSTEMS: [SystemEntry; 3] = [SOCIETY_SYSTEM, ROLES_SYSTEM, PRACTICE_SYSTEM];
    static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
        abi_version: antwika_abi::ABI_VERSION,
        name: FfiStr::new("game_colony"),
        version: FfiStr::new(env!("CARGO_PKG_VERSION")),
        schemas: FfiSlice::new(&colony_core::SCHEMAS),
        systems: FfiSlice::new(&SYSTEMS),
    };
    &DESCRIPTOR
}
