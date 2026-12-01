//! The system port.

use super::{KernelError, KernelInput, KernelOutput, SystemDescriptor};

/// A system, wherever it comes from: a native plugin, a static plugin or
/// a test. It holds no state (D-18).
pub trait System: Send + Sync {
    /// What the system declares.
    fn descriptor(&self) -> &SystemDescriptor;

    /// Runs the CPU kernel over the part of the written columns in
    /// `output`.
    ///
    /// # Errors
    ///
    /// The kernel could not finish.
    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError>;
}
