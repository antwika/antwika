//! What a CPU kernel receives, and the safe API plugin authors write
//! kernels with.
pub mod bridge;
mod columns;
mod context;
mod cpu_kernel;
mod kernel;
mod memo;
mod shared;

pub use antwika_domain::storage::ColumnRef;
pub use columns::index_of;
pub use context::{ColumnMut, ColumnView, CommandSink, ConfigEntry, InputView, KernelContext};
pub use cpu_kernel::{CpuKernel, run_kernel};
pub use kernel::{Kernel, WriteColumn};
pub use memo::Memo;
pub use shared::Shared;
