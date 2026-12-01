//! The schema of one component.

use super::{FieldKind, SchemaHash};
use crate::snapshot::ByteWriter;
use serde::{Deserialize, Serialize};

/// One field of a component.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FieldSchema {
    /// The field's name.
    pub name: String,
    /// The field's kind.
    pub kind: FieldKind,
}

/// A component's declared name, version and fields.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ComponentSchema {
    /// The component's name, unique in an instance.
    pub name: String,
    /// Raised whenever the fields change.
    pub version: u32,
    /// The fields, in storage order.
    pub fields: Vec<FieldSchema>,
}

impl ComponentSchema {
    /// How many 32-bit words one value takes.
    #[must_use]
    pub fn words(&self) -> u32 {
        self.fields
            .iter()
            .fold(0u32, |sum, field| sum.saturating_add(field.kind.words()))
    }

    /// Where a field starts, in words, and its kind.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<(u32, FieldKind)> {
        let mut offset = 0u32;
        for field in &self.fields {
            if field.name == name {
                return Some((offset, field.kind));
            }
            offset = offset.saturating_add(field.kind.words());
        }
        None
    }

    /// Writes the canonical bytes that snapshots store and hashes cover.
    pub fn encode(&self, out: &mut ByteWriter) {
        out.string(&self.name);
        out.u32(self.version);
        out.len(self.fields.len());
        for field in &self.fields {
            out.string(&field.name);
            out.u32(field.kind.code());
        }
    }

    /// The hash of the canonical bytes.
    #[must_use]
    pub fn hash(&self) -> SchemaHash {
        let mut out = ByteWriter::default();
        self.encode(&mut out);
        SchemaHash(*blake3::hash(out.bytes()).as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> ComponentSchema {
        ComponentSchema {
            name: "InputA".into(),
            version: 1,
            fields: vec![
                FieldSchema {
                    name: "source".into(),
                    kind: FieldKind::Entity,
                },
                FieldSchema {
                    name: "weight".into(),
                    kind: FieldKind::Fx,
                },
            ],
        }
    }

    #[test]
    fn lays_out_fields_in_words() {
        let schema = schema();
        assert_eq!(schema.words(), 3);
        assert_eq!(schema.field("source"), Some((0, FieldKind::Entity)));
        assert_eq!(schema.field("weight"), Some((2, FieldKind::Fx)));
        assert_eq!(schema.field("missing"), None);
    }

    #[test]
    fn the_hash_changes_with_the_version() {
        let mut changed = schema();
        changed.version = 2;
        assert_ne!(schema().hash(), changed.hash());
        assert_eq!(schema().hash(), schema().hash());
    }
}
