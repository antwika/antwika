//! Component storage (D-09, D-45): sparse sets kept sorted by slot.
mod column_ref;
mod sparse_set;

pub use column_ref::ColumnRef;
pub use sparse_set::{SparseSet, StorageError};

/// The sparse-index value of a slot that has no value.
pub const ABSENT: u32 = u32::MAX;
