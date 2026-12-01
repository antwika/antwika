//! Snapshots (D-12, D-37, D-38): the canonical binary form of a world,
//! its hash, and its texture form.
mod bytes;
mod decode;
mod encode;
mod snapshot_error;
mod snapshot_hash;
mod texture;

pub use bytes::{ByteReader, ByteWriter};
pub use decode::decode;
pub use encode::encode;
pub use snapshot_error::SnapshotError;
pub use snapshot_hash::SnapshotHash;
pub use texture::{StateTexture, TEXTURE_WIDTH, from_texture, to_texture};

/// The four bytes every snapshot starts with.
pub const MAGIC: [u8; 4] = *b"ANTW";
/// The snapshot format version this code writes and reads.
pub const FORMAT_VERSION: u32 = 1;
/// The length of the header: magic, version, tick and seed.
pub const HEADER_LEN: usize = 24;

/// Section kinds, in the order they are written.
pub mod section {
    /// Component schemas.
    pub const SCHEMAS: u32 = 1;
    /// The entity allocator.
    pub const ENTITIES: u32 = 2;
    /// One component's values.
    pub const COMPONENT: u32 = 3;
    /// Systems configuration and placement.
    pub const SYSTEMS: u32 = 4;
    /// Pending input events.
    pub const INPUTS: u32 = 5;
}

#[cfg(test)]
mod tests;
