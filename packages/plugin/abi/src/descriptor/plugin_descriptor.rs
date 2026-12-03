//! What a plugin exports.

use super::{FfiSlice, FfiStr};
use crate::kernel::KernelContext;

/// A CPU kernel. Returns `0` on success and a plugin-defined error code
/// otherwise.
pub type CpuKernelFn = unsafe extern "C" fn(context: *const KernelContext) -> u32;

/// The hash of a schema a plugin was built against.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SchemaEntry {
    /// The component's name.
    pub component: FfiStr,
    /// The BLAKE3 hash of its canonical schema bytes.
    pub hash: [u8; 32],
}

/// One system a plugin provides.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SystemEntry {
    /// The system's name.
    pub name: FfiStr,
    /// The components it reads, in the order its kernel receives them.
    pub reads: FfiSlice<FfiStr>,
    /// The components it writes, in the order its kernel receives them.
    pub writes: FfiSlice<FfiStr>,
    /// More components it may give the entities it spawns, without
    /// writing them; a spawn names them after its writes (D-69).
    pub spawns: FfiSlice<FfiStr>,
    /// The WGSL source of its GPU kernel, or empty.
    pub wgsl: FfiStr,
    /// Whether its CPU kernel may be split across threads, each run
    /// given part of the written columns: see
    /// [`antwika_ports::system::SystemDescriptor::split`].
    pub split: bool,
    /// Its CPU kernel.
    pub cpu: CpuKernelFn,
}

/// Everything a plugin exports through [`crate::ENTRY_SYMBOL`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PluginDescriptor {
    /// Must equal [`crate::ABI_VERSION`].
    pub abi_version: u32,
    /// The plugin's name.
    pub name: FfiStr,
    /// The plugin's version.
    pub version: FfiStr,
    /// The schemas it was built against.
    pub schemas: FfiSlice<SchemaEntry>,
    /// Its systems.
    pub systems: FfiSlice<SystemEntry>,
}
