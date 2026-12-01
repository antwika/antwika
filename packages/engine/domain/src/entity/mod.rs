//! Entity identity (D-08).
mod allocator;
mod entity;

pub use allocator::{AllocatorError, EntityAllocator};
pub use entity::Entity;
