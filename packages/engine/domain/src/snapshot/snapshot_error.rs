//! Why a snapshot could not be read.

use crate::world::WorldError;

/// Why a snapshot or state texture could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// The data ends early.
    Truncated,
    /// The data does not start with the magic bytes.
    BadMagic,
    /// The format version is not one this code reads.
    UnsupportedVersion(u32),
    /// A string is not UTF-8.
    InvalidUtf8,
    /// A value is out of range or inconsistent.
    InvalidData(&'static str),
    /// The parts do not form a valid world.
    World(WorldError),
}
