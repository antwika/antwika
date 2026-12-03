//! What a kernel receives and produces.

use antwika_domain::command::Command;
use antwika_domain::input::InputEvent;
use antwika_domain::storage::ColumnRef;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// The last frame handed out.
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// A number no other run of a tick has had, for [`KernelInput::frame`].
#[must_use]
pub fn fresh_frame() -> u64 {
    FRAMES.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

/// The frozen state of tick N, as one kernel run sees it.
#[derive(Clone, Copy, Debug)]
pub struct KernelInput<'a> {
    /// The tick being computed from.
    pub tick: u64,
    /// The world's random seed.
    pub seed: u64,
    /// The world's lineage, under which a kernel may keep what it can
    /// work out again (D-86).
    pub lineage: u64,
    /// This run of the tick, the same for every system in it and never
    /// for another run, even of the same tick: what the systems of a
    /// plugin work out from the frozen world once and share (D-99) is
    /// kept under it. `0` shares nothing.
    pub frame: u64,
    /// The generation of every slot, to check entity references.
    pub generations: &'a [u32],
    /// The columns of the components the system reads, in declared order.
    pub reads: &'a [ColumnRef<'a>],
    /// The ids of the components the system's commands name: those it
    /// writes, in declared order, then those it only spawns with.
    pub write_ids: &'a [u32],
    /// The system's settings.
    pub config: &'a BTreeMap<String, i64>,
    /// The input events of this tick.
    pub inputs: &'a [InputEvent],
}

/// One written column, or the part of it this run owns.
#[derive(Debug, PartialEq, Eq)]
pub struct ColumnWrite<'a> {
    /// Words per value.
    pub words: u32,
    /// The slots of the values below.
    pub slots: &'a [u32],
    /// The values of tick N+1, filled with tick N's values to start; for
    /// a merged component, with the values that change nothing (D-71).
    pub values: &'a mut [u32],
    /// For a merged component, how each word of a value merges, as
    /// `Merge::word_code`s; empty otherwise.
    pub merge: &'a [u32],
}

/// What a kernel run writes: its columns of tick N+1 and its commands.
#[derive(Debug, Default)]
pub struct KernelOutput<'a> {
    /// The written columns, in declared order.
    pub writes: Vec<ColumnWrite<'a>>,
    /// Structural changes for the end of the tick.
    pub commands: Vec<Command>,
}

/// A kernel's report that it could not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelError(pub String);

impl KernelInput<'_> {
    /// An integer setting, or `default` when unset.
    #[must_use]
    pub fn setting(&self, key: &str, default: i64) -> i64 {
        self.config.get(key).copied().unwrap_or(default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_with_defaults() {
        let config = BTreeMap::from([("period".to_string(), 60)]);
        let input = KernelInput {
            tick: 0,
            seed: 0,
            lineage: 0,
            frame: 0,
            generations: &[],
            reads: &[],
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        assert_eq!(input.setting("period", 1), 60);
        assert_eq!(input.setting("missing", 1), 1);
        assert!(KernelOutput::default().writes.is_empty());
    }
}
