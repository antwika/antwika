//! Component schemas (D-11): the declared layout of every component.
mod component_schema;
mod field_kind;
mod merge;
mod schema_hash;

pub use component_schema::{ComponentSchema, FieldSchema};
pub use field_kind::FieldKind;
pub use merge::{Merge, limited};
pub use schema_hash::SchemaHash;
