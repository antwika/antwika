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
    /// More components it may give the entities it spawns, without
    /// writing them (D-69).
    pub spawns: Vec<String>,
    /// The WGSL source of its GPU kernel, if any.
    pub wgsl: Option<String>,
    /// Whether its CPU kernel may run on part of its written columns at
    /// a time, on several threads (D-17): only a kernel whose every value
    /// depends on nothing but the frozen world and its own entry, which
    /// sends no commands, may be split, or the result would depend on
    /// how many threads there are.
    pub split: bool,
}
