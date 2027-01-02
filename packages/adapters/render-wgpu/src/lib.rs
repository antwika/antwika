//! The render adapter. Drawing may use floats: nothing here changes
//! state (D-14).
//!
//! A world becomes a grid of key texels ([`scene`]); each key's red and
//! green bytes pick a tile from the tileset, blue a variant and alpha
//! flags (D-20). The grid is split into chunks, each with a mip chain of
//! dominant tiles ([`mips`]), and each chunk is one draw call. Zoomed
//! out past two pixels a tile, the shader draws tiles' average colors
//! instead of their pixels (D-21).
#![forbid(unsafe_code)]

pub mod appearance;
pub mod camera;
pub mod figure;
pub mod font;
pub mod mips;
pub mod overlay;
mod renderer;
pub mod scene;
pub mod season;
pub mod shadow;
mod stroll;
pub mod tileset;
pub mod tongue;

pub use renderer::{Cut, Image, Layers, Renderer, Slice, headless, render_offscreen};

/// Key flags in the alpha byte.
pub mod flags {
    /// Mirror the tile left to right.
    pub const FLIP_X: u8 = 1;
    /// Mirror the tile top to bottom.
    pub const FLIP_Y: u8 = 2;
    /// Turn the tile a quarter clockwise.
    pub const ROTATE: u8 = 4;
    /// Draw nothing.
    pub const EMPTY: u8 = 8;
}

/// A key texel: tile index (low, high), variant, flags. Index 0 draws
/// nothing.
pub type Key = [u8; 4];

/// The key of a tile index.
#[must_use]
pub fn key(index: u16) -> Key {
    let [low, high] = index.to_le_bytes();
    [low, high, 0, 0]
}

/// The tile index of a key.
#[must_use]
pub fn index(key: Key) -> u16 {
    u16::from_le_bytes([key[0], key[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_hold_sixteen_bit_indices() {
        assert_eq!(key(0x1234), [0x34, 0x12, 0, 0]);
        assert_eq!(index(key(513)), 513);
    }
}
