//! Why a tick failed.

use antwika_ports::compute::ComputeError;
use antwika_ports::system::KernelError;

/// Why a tick could not be computed. The world is left at tick N.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TickError {
    /// The schedule was wired for other schemas.
    ScheduleMismatch,
    /// A CPU kernel failed.
    Kernel {
        /// The system.
        system: String,
        /// Its report.
        error: KernelError,
    },
    /// A system is placed on the GPU but no compute adapter was given.
    NoCompute(String),
    /// A GPU kernel failed.
    Compute {
        /// The system.
        system: String,
        /// The adapter's report.
        error: ComputeError,
    },
    /// A conserved field's total over every entity changed (D-79):
    /// something was made from nothing, or lost.
    Unconserved {
        /// The component.
        component: String,
        /// The field.
        field: String,
        /// Its total at tick N.
        before: i128,
        /// Its total the tick would have left.
        after: i128,
    },
}
