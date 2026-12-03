//! A system: a kernel over component columns.
mod kernel_io;
mod system;
mod system_descriptor;

pub use kernel_io::{ColumnWrite, KernelError, KernelInput, KernelOutput, fresh_frame};
pub use system::System;
pub use system_descriptor::SystemDescriptor;
