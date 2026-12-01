//! Why an instance could not be wired.

/// A broken wiring rule. Each names what broke it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WiringError {
    /// A configured system is not provided by any loaded plugin.
    UnknownSystem(String),
    /// Two loaded systems share a name.
    DuplicateSystem(String),
    /// A system reads or writes a component no schema declares.
    UnknownComponent {
        /// The system.
        system: String,
        /// The component.
        component: String,
    },
    /// Two systems write the same component (D-06).
    TwoWriters {
        /// The component.
        component: String,
        /// The first writer, by name.
        first: String,
        /// The second writer, by name.
        second: String,
    },
    /// A system is placed on the GPU but has no WGSL kernel.
    NoGpuKernel(String),
}
