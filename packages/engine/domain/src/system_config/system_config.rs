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

impl SystemConfig {
    /// Whether the system runs at `tick` (D-97). Two settings choose:
    /// `every`, the ticks between runs (one or less runs it every tick),
    /// and `phase`, the tick of each period it runs at. Only the tick
    /// decides, so the result is the same however the world is shown.
    #[must_use]
    pub fn runs_at(&self, tick: u64) -> bool {
        let setting = |key: &str| self.config.get(key).copied().unwrap_or(0);
        let Ok(every @ 2..) = u64::try_from(setting("every")) else {
            return true;
        };
        let phase = setting("phase").rem_euclid(i64::try_from(every).unwrap_or(i64::MAX));
        tick.checked_rem(every) == Some(phase.cast_unsigned())
    }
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

    #[test]
    fn runs_every_so_many_ticks_at_its_phase() {
        let config = |settings: &[(&str, i64)]| SystemConfig {
            config: settings
                .iter()
                .map(|&(key, value)| (key.to_string(), value))
                .collect(),
            ..SystemConfig::default()
        };
        let runs = |config: &SystemConfig| {
            (0..8)
                .filter(|&tick| config.runs_at(tick))
                .collect::<Vec<_>>()
        };
        assert_eq!(runs(&config(&[])), (0..8).collect::<Vec<_>>());
        assert_eq!(runs(&config(&[("every", 1)])).len(), 8);
        assert_eq!(runs(&config(&[("every", -3)])).len(), 8);
        assert_eq!(runs(&config(&[("every", 3)])), [0, 3, 6]);
        assert_eq!(runs(&config(&[("every", 3), ("phase", 4)])), [1, 4, 7]);
        assert_eq!(runs(&config(&[("every", 3), ("phase", -1)])), [2, 5]);
    }
}
