//! The colony's plan: where to dig, build and lay out its rooms, and its
//! architect (D-127, D-157, D-332).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

pub mod plan;

use antwika_abi::descriptor::{FfiSlice, FfiStr, SystemEntry};
use antwika_abi::kernel::run_kernel;
use plan::{PlanReads, PlanWrites, Planner};

/// The `plan` system.
pub const PLAN_SYSTEM: SystemEntry = SystemEntry {
    name: FfiStr::new("plan"),
    reads: FfiSlice::new(&PlanReads::NAMES),
    writes: FfiSlice::new(&PlanWrites::NAMES),
    spawns: FfiSlice::new(&PlanWrites::SPAWNS),
    wgsl: FfiStr::EMPTY,
    split: false,
    cpu: run_kernel::<Planner>,
};
