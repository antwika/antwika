//! The hash that identifies one version of one schema.

use std::fmt;

/// A BLAKE3 hash of a schema's canonical bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SchemaHash(pub [u8; 32]);

impl fmt::Display for SchemaHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for SchemaHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SchemaHash({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_as_hex() {
        let mut bytes = [0; 32];
        bytes[0] = 0xab;
        let hash = SchemaHash(bytes);
        assert!(hash.to_string().starts_with("ab00"));
        assert_eq!(hash.to_string().len(), 64);
        assert!(format!("{hash:?}").starts_with("SchemaHash(ab00"));
    }
}
