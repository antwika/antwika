//! A stateless random-number function, the same on CPU and GPU.

/// One round of the PCG hash. WGSL kernels use the same function, so it
/// is written with 32-bit wrapping operations only.
#[must_use]
pub const fn pcg_hash(input: u32) -> u32 {
    let state = input.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let shift = (state >> 28).wrapping_add(4);
    let word = (state.wrapping_shr(shift) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// A random number for one draw: the hash of seed, tick, entity slot and
/// stream. It needs no state, so the order of draws never matters.
#[must_use]
pub const fn random_u32(seed: u64, tick: u64, entity: u32, stream: u32) -> u32 {
    let words = [stream, entity, low(tick), high(tick), low(seed), high(seed)];
    let mut hash = 0u32;
    let mut index = 0;
    while index < words.len() {
        hash = pcg_hash(hash ^ words[index]);
        index = index.saturating_add(1);
    }
    hash
}

const fn low(value: u64) -> u32 {
    let [a, b, c, d, ..] = value.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

const fn high(value: u64) -> u32 {
    let [.., a, b, c, d] = value.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_never_change() {
        assert_eq!(pcg_hash(0), 129_708_002);
        assert_eq!(random_u32(1, 2, 3, 4), random_u32(1, 2, 3, 4));
        assert_ne!(random_u32(1, 2, 3, 4), random_u32(1, 2, 3, 5));
        assert_ne!(random_u32(1, 1 << 40, 3, 4), random_u32(1, 0, 3, 4));
        assert_ne!(random_u32(1 << 40, 2, 3, 4), random_u32(0, 2, 3, 4));
    }
}
