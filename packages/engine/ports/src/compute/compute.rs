//! The compute port.

use crate::system::{KernelInput, KernelOutput};

/// Why a GPU kernel could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputeError(pub String);

/// Runs WGSL kernels over the same columns the CPU kernels see.
pub trait Compute: Send + Sync {
    /// Runs `wgsl` and writes the results into `output`.
    ///
    /// # Errors
    ///
    /// The kernel could not compile or run.
    fn run(
        &self,
        wgsl: &str,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError>;
}
