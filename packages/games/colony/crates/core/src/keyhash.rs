//! A quick hash for the keys of what is kept from tick to tick (D-371,
//! D-453): what a kept thing is worked out of, hashed every tick to
//! see whether it changed. The standard hasher, made to withstand
//! attack, took a millisecond a tick over a crowd's columns, longer than
//! working the thing out again; this one takes a tenth of that. The
//! same words give the same key in every run.

use std::hash::Hasher;

/// The multiplier of each step: odd, its bits mixed.
const MIX: u64 = 0x51_7c_c1_b7_27_22_0a_95;

/// A hasher of a word at a time: each word folded in by a rotation, an
/// exclusive or and a multiplication, the whole mixed once more at the
/// end.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyHasher {
    hash: u64,
}

impl KeyHasher {
    fn fold(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(MIX);
    }
}

impl Hasher for KeyHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for &word in words {
            self.fold(u64::from_le_bytes(word));
        }
        let mut last = [0_u8; 8];
        last.get_mut(..rest.len())
            .into_iter()
            .for_each(|to| to.copy_from_slice(rest));
        self.fold(
            u64::from_le_bytes(last) ^ u64::try_from(rest.len()).unwrap_or(0).rotate_right(8),
        );
    }

    fn finish(&self) -> u64 {
        let mut hash = self.hash;
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        hash ^= hash >> 33;
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::KeyHasher;
    use std::hash::{Hash, Hasher};

    fn key(words: &[u32]) -> u64 {
        let mut hasher = KeyHasher::default();
        words.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn the_same_words_give_the_same_key_and_others_another() {
        assert_eq!(key(&[1, 2, 3]), key(&[1, 2, 3]));
        assert_ne!(key(&[1, 2, 3]), key(&[1, 2, 4]));
        assert_ne!(key(&[1, 2, 3]), key(&[3, 2, 1]));
        assert_ne!(key(&[]), key(&[0]));
        assert_ne!(key(&[0, 0]), key(&[0]));
    }
}
