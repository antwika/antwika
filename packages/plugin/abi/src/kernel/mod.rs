//! What a CPU kernel receives, and the safe API plugin authors write
//! kernels with.
pub mod bridge;
mod context;
mod cpu_kernel;
mod kernel;
mod memo;

pub use context::{ColumnMut, ColumnView, CommandSink, ConfigEntry, InputView, KernelContext};
pub use cpu_kernel::{CpuKernel, run_kernel};
pub use kernel::{Kernel, WriteColumn};
pub use memo::Memo;
