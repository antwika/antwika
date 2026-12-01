//! What a system declares about itself.

/// A system's name, the components it reads and writes, and its GPU
/// kernel if it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemDescriptor {
    /// The system's name, unique in an instance.
    pub name: String,
    /// The components it reads, in the order its kernel receives them.
    pub reads: Vec<String>,
    /// The components it writes, in the order its kernel receives them.
    pub writes: Vec<String>,
    /// The WGSL source of its GPU kernel, if any.
    pub wgsl: Option<String>,
}
