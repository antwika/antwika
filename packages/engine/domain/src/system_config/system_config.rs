//! One system's placement and configuration.

use serde::{Deserialize, Serialize};

/// Where a system's kernel runs (D-16).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Placement {
    /// The Rust kernel, on the CPU.
    #[default]
    Cpu,
    /// The WGSL kernel, on the GPU.
    Gpu,
}

/// How many threads a CPU kernel may use (D-17).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Threads {
    /// As many as the machine offers.
    #[default]
    Auto,
    /// At most this many; `0` means one.
    Count(u32),
}

/// A system as an instance runs it.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SystemConfig {
    /// The system's name, as its plugin declares it.
    pub name: String,
    /// Where it runs.
    #[serde(default)]
    pub run_on: Placement,
    /// How many threads it may use.
    #[serde(default)]
    pub threads: Threads,
    /// Integer settings, sorted by key.
    #[serde(default)]
    pub config: std::collections::BTreeMap<String, i64>,
}

impl Placement {
    /// The number written to snapshots.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Cpu => 0,
            Self::Gpu => 1,
        }
    }

    /// The placement a snapshot code stands for.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Cpu),
            1 => Some(Self::Gpu),
            _ => None,
        }
    }
}

impl Threads {
    /// The number written to snapshots: `0` for automatic.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::Auto => 0,
            Self::Count(count) => count.saturating_add(1),
        }
    }

    /// The setting a snapshot code stands for.
    #[must_use]
    pub const fn from_code(code: u32) -> Self {
        match code.checked_sub(1) {
            None => Self::Auto,
            Some(count) => Self::Count(count),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for placement in [Placement::Cpu, Placement::Gpu] {
            assert_eq!(Placement::from_code(placement.code()), Some(placement));
        }
        assert_eq!(Placement::from_code(7), None);
        for threads in [Threads::Auto, Threads::Count(0), Threads::Count(8)] {
            assert_eq!(Threads::from_code(threads.code()), threads);
        }
    }
}
