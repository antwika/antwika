//! What applying a tick's commands did.

/// Counts of the commands applied and rejected. A command is rejected
/// when it names a dead entity, an unknown component, a value of the
/// wrong length, or a slot another command of the same tick already
/// filled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplyReport {
    /// Commands that changed the world.
    pub applied: u32,
    /// Commands that were dropped.
    pub rejected: u32,
}

impl ApplyReport {
    pub(crate) fn count(&mut self, applied: bool) {
        if applied {
            self.applied = self.applied.saturating_add(1);
        } else {
            self.rejected = self.rejected.saturating_add(1);
        }
    }
}
