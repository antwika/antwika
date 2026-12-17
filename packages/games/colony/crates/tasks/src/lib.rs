//! The colony's minds: `think` chooses each dwarf's task, and `tasks` carries it out (D-100, D-131).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod tasks;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use colony_core::*;
use tasks::Tasks;
use tasks::Think;

/// The `tasks` system.
pub const TASKS_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("tasks"),
    reads: FfiSlice::new(&ActReads::NAMES),
    writes: FfiSlice::new(&TasksWrites::NAMES),
    spawns: FfiSlice::new(&TasksWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Tasks>,
};

/// The `think` system.
pub const THINK_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("think"),
    reads: FfiSlice::new(&ThinkReads::NAMES),
    writes: FfiSlice::new(&ThinkWrites::NAMES),
    spawns: FfiSlice::new(&ThinkWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: true,
    cpu: run_kernel::<Think>,
};
