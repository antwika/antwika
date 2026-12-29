//! The colony's systems of how dwarves feel, talk, show it, heed, unwind and discover (D-83, D-92, D-105).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod appeal;
mod discover;
mod faces;
mod feel;
mod heed;
mod mourn;
mod muse;
mod smell;
mod talk;
mod unwind;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use appeal::Desire;
use colony_core::*;
use discover::Discover;
use faces::Faces;
use feel::Feel;
use heed::Heed;
use smell::Smelling;
use talk::Talk;
use unwind::Unwind;

/// The `feel` system.
pub const FEEL_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("feel"),
    reads: FfiSlice::new(&FeelReads::NAMES),
    writes: FfiSlice::new(&FeelWrites::NAMES),
    spawns: FfiSlice::new(&FeelWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Feel>,
};

/// The `talk` system.
pub const TALK_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("talk"),
    reads: FfiSlice::new(&colony_core::talk::TalkReads::NAMES),
    writes: FfiSlice::new(&colony_core::talk::TalkWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::talk::TalkWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Talk>,
};

/// The `faces` system.
pub const FACES_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("faces"),
    reads: FfiSlice::new(&FacesReads::NAMES),
    writes: FfiSlice::new(&FacesWrites::NAMES),
    spawns: FfiSlice::new(&FacesWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Faces>,
};

/// The `heed` system.
pub const HEED_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("heed"),
    reads: FfiSlice::new(&HeedReads::NAMES),
    writes: FfiSlice::new(&HeedWrites::NAMES),
    spawns: FfiSlice::new(&HeedWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Heed>,
};

/// The `unwind` system.
pub const UNWIND_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("unwind"),
    reads: FfiSlice::new(&UnwindReads::NAMES),
    writes: FfiSlice::new(&UnwindWrites::NAMES),
    spawns: FfiSlice::new(&UnwindWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Unwind>,
};

/// The `discover` system.
pub const DISCOVER_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("discover"),
    reads: FfiSlice::new(&DiscoverReads::NAMES),
    writes: FfiSlice::new(&DiscoverWrites::NAMES),
    spawns: FfiSlice::new(&DiscoverWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Discover>,
};

/// The `mourn` system.
pub const MOURN_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("mourn"),
    reads: FfiSlice::new(&colony_core::mourn::MournReads::NAMES),
    writes: FfiSlice::new(&colony_core::mourn::MournWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::mourn::MournWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<mourn::Mourning>,
};

/// The `muse` system.
pub const MUSE_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("muse"),
    reads: FfiSlice::new(&colony_core::muse::MuseReads::NAMES),
    writes: FfiSlice::new(&colony_core::muse::MuseWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::muse::MuseWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<muse::Musings>,
};

/// The `smell` system.
pub const SMELL_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("smell"),
    reads: FfiSlice::new(&colony_core::smell::SmellReads::NAMES),
    writes: FfiSlice::new(&colony_core::smell::SmellWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::smell::SmellWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Smelling>,
};

/// The `appeal` system.
pub const APPEAL_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("appeal"),
    reads: FfiSlice::new(&colony_core::appeal::AppealReads::NAMES),
    writes: FfiSlice::new(&colony_core::appeal::AppealWrites::NAMES),
    spawns: FfiSlice::new(&colony_core::appeal::AppealWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Desire>,
};

/// This crate's systems as a plugin, for its tests.
#[cfg(test)]
fn descriptor() -> &'static antwika_abi::descriptor::PluginDescriptor {
    use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SystemEntry};
    static SYSTEMS: [SystemEntry; 7] = [
        FEEL_SYSTEM,
        TALK_SYSTEM,
        FACES_SYSTEM,
        HEED_SYSTEM,
        UNWIND_SYSTEM,
        DISCOVER_SYSTEM,
        APPEAL_SYSTEM,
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
