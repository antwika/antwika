//! The schema of one component.

use super::{FieldKind, Merge, SchemaHash};
use crate::snapshot::ByteWriter;
use serde::{Deserialize, Serialize};

/// One field of a component.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FieldSchema {
    /// The field's name.
    pub name: String,
    /// The field's kind.
    pub kind: FieldKind,
    /// How several systems' contributions to it combine (D-71); a
    /// component's fields are all merged or none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<Merge>,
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

    /// Whether several systems may contribute to it (D-71).
    #[must_use]
    pub fn merged(&self) -> bool {
        self.fields.iter().any(|field| field.merge.is_some())
    }

    /// How each word of a value merges, as [`Merge::word_code`]s; empty
    /// for a component that is not merged.
    #[must_use]
    pub fn word_merges(&self) -> Vec<u32> {
        if !self.merged() {
            return Vec::new();
        }
        self.fields
            .iter()
            .flat_map(|field| {
                let words = usize::try_from(field.kind.words()).unwrap_or(1);
                std::iter::repeat_n(Merge::word_code(field.merge, field.kind), words)
            })
            .collect()
    }

    /// Writes the canonical bytes that snapshots store and hashes cover.
    pub fn encode(&self, out: &mut ByteWriter) {
        out.string(&self.name);
        out.u32(self.version);
        out.len(self.fields.len());
        for field in &self.fields {
            out.string(&field.name);
            // A merged field's rule rides above its kind, so unmerged
            // schemas keep their bytes and hashes.
            out.u32(field.kind.code() | field.merge.map_or(0, |merge| merge.code() << 8));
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
                    merge: None,
                },
                FieldSchema {
                    name: "weight".into(),
                    kind: FieldKind::Fx,
                    merge: None,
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
    fn merged_fields_tell_their_rule_for_every_word_and_change_the_hash() {
        let plain = schema();
        assert!(!plain.merged() && plain.word_merges().is_empty());
        let mut merged = ComponentSchema {
            name: "Push".into(),
            version: 1,
            fields: vec![
                FieldSchema {
                    name: "x".into(),
                    kind: FieldKind::Fx,
                    merge: Some(Merge::Sum),
                },
                FieldSchema {
                    name: "hit".into(),
                    kind: FieldKind::Bool,
                    merge: Some(Merge::Any),
                },
            ],
        };
        assert_eq!(
            merged.word_merges(),
            vec![
                Merge::word_code(Some(Merge::Sum), FieldKind::Fx),
                Merge::word_code(Some(Merge::Any), FieldKind::Bool)
            ]
        );
        let hash = merged.hash();
        merged.fields[1].merge = Some(Merge::All);
        assert_ne!(merged.hash(), hash);
    }

    #[test]
    fn the_hash_changes_with_the_version() {
        let mut changed = schema();
        changed.version = 2;
        assert_ne!(schema().hash(), changed.hash());
        assert_eq!(schema().hash(), schema().hash());
    }
}
