//! The colony's systems of the land: digging, groves, sprouting mushrooms, its maps and the market (D-75, D-84, D-97).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod compost;
mod delve;
mod dig;
mod grove;
mod maps;
mod market;
mod seasons;
mod sprout;
mod strain;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use colony_core::*;
use compost::{Compost, CompostReads, CompostWrites};
use dig::Dig;
use grove::Grove;
use maps::Maps;
use market::Trade;
use sprout::Sprout;
use strain::Straining;

/// The `dig` system.
pub const DIG_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("dig"),
    reads: FfiSlice::new(&DigReads::NAMES),
    writes: FfiSlice::new(&DigWrites::NAMES),
    spawns: FfiSlice::new(&DigWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Dig>,
};

/// The `strain` system.
pub const STRAIN_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("strain"),
    reads: FfiSlice::new(&colony_core::strain::StrainReads::NAMES),
    writes: FfiSlice::new(&colony_core::strain::StrainWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::strain::StrainWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Straining>,
};

/// The `seasons` system.
pub const SEASONS_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("seasons"),
    reads: FfiSlice::new(&colony_core::season::SeasonsReads::NAMES),
    writes: FfiSlice::new(&colony_core::season::SeasonsWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::season::SeasonsWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<seasons::Seasons>,
};

/// The `compost` system.
pub const COMPOST_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("compost"),
    reads: FfiSlice::new(&CompostReads::NAMES),
    writes: FfiSlice::new(&CompostWrites::NAMES),
    spawns: FfiSlice::new(&CompostWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Compost>,
};

/// The `grove` system.
pub const GROVE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("grove"),
    reads: FfiSlice::new(&GroveReads::NAMES),
    writes: FfiSlice::new(&GroveWrites::NAMES),
    spawns: FfiSlice::new(&GroveWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Grove>,
};

/// The `sprout` system.
pub const SPROUT_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("sprout"),
    reads: FfiSlice::new(&SproutReads::NAMES),
    writes: FfiSlice::new(&SproutWrites::NAMES),
    spawns: FfiSlice::new(&SproutWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Sprout>,
};

/// The `maps` system.
pub const MAPS_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("maps"),
    reads: FfiSlice::new(&MapsReads::NAMES),
    writes: FfiSlice::new(&MapsWrites::NAMES),
    spawns: FfiSlice::new(&MapsWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Maps>,
};

/// The `market` system.
pub const MARKET_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("market"),
    reads: FfiSlice::new(&TradeReads::NAMES),
    writes: FfiSlice::new(&TradeWrites::NAMES),
    spawns: FfiSlice::new(&TradeWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Trade>,
};

/// The `delve` system.
pub const DELVE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("delve"),
    reads: FfiSlice::new(&colony_core::delve::DelveReads::NAMES),
    writes: FfiSlice::new(&colony_core::delve::DelveWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::delve::DelveWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<delve::Delving>,
};

/// This crate's systems as a plugin, for its tests.
#[cfg(test)]
fn descriptor() -> &'static antwika_abi::descriptor::PluginDescriptor {
    use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
    static SYSTEMS: [SystemEntry; 6] = [
        SEASONS_SYSTEM,
        DIG_SYSTEM,
        GROVE_SYSTEM,
        SPROUT_SYSTEM,
        MAPS_SYSTEM,
        MARKET_SYSTEM,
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
