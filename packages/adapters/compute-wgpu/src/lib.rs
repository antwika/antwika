//! The GPU compute adapter (D-16): runs a system's WGSL kernel over the
//! same columns its CPU kernel sees.
//!
//! [`layout`] packs the columns into three buffers and the prelude in
//! `prelude.wgsl` gives kernels functions to read them. GPU kernels write
//! values only; they cannot send commands.
#![forbid(unsafe_code)]

pub mod layout;
mod wgpu_compute;

pub use wgpu_compute::WgpuCompute;

/// The functions every WGSL kernel can call.
pub const PRELUDE: &str = include_str!("prelude.wgsl");
