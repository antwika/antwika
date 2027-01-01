//! What is drawn over the world, in screen pixels: boxes and text, in a font the
//! same in every game (D-93, D-605).

use crate::font::{Font, NARROW, OVER, SQUARE, doubled};

/// A glyph's cell in pixels at a scale of one.
pub const CELL: (f32, f32) = (6.0, 8.0);

/// How many cells `text` is wide.
#[must_use]
pub fn cells(text: &str) -> usize {
    text.chars().map(|it| 1 + usize::from(doubled(it))).sum()
}

/// One box drawn over the world: where its top left is and its size, in
/// pixels; a glyph of the font, or a solid fill; and its color, sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Its top left corner.
    pub at: (f32, f32),
    /// Its width and height.
    pub size: (f32, f32),
    /// The character it shows, or none for a solid box.
    pub glyph: Option<char>,
    /// The tile of the tileset it shows, if any, in place of a glyph or a
    /// fill (D-427): a thing in a hand or a pack, drawn as it is in the
    /// world.
    pub tile: Option<u16>,
    /// How dark the dark over a tile is at most, if it is that (D-592); its color is
    /// then how near a light its corners are, left to right and then down.
    pub dark: Option<u8>,
    /// Whether it is dark along its edges, and clear in its middle (D-611).
    pub tunnel: bool,
    /// Its color, red, green, blue and opacity.
    pub color: [u8; 4],
}

/// What is drawn over the world in one frame, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    quads: Vec<Quad>,
}

impl Overlay {
    /// A solid box.
    pub fn fill(&mut self, at: (f32, f32), size: (f32, f32), color: [u8; 4]) {
        self.quads.push(Quad {
            at,
            size,
            glyph: None,
            tile: None,
            dark: None,
            tunnel: false,
            color,
        });
    }

    /// The tile `tile` of the tileset, drawn into the box at `at` of
    /// `size` (D-427).
    pub fn icon(&mut self, at: (f32, f32), size: (f32, f32), tile: u16) {
        self.quads.push(Quad {
            at,
            size,
            glyph: None,
            tile: Some(tile),
            dark: None,
            tunnel: false,
            color: [255; 4],
        });
    }

    /// The dark over the tile drawn at `at`, `size` large, `dark` of opaque at most,
    /// by how near a light each of its corners is (D-592).
    pub fn dark(&mut self, at: (f32, f32), size: (f32, f32), dark: u8, near: [u8; 4]) {
        self.quads.push(Quad {
            at,
            size,
            glyph: None,
            tile: None,
            dark: Some(dark),
            tunnel: false,
            color: near,
        });
    }

    /// The edges of a screen `size` large in the dark, `share` of all, as if one saw
    /// nothing but what is before one (D-611).
    pub fn tunnel(&mut self, size: (f32, f32), share: f32) {
        self.quads.push(Quad {
            at: (0.0, 0.0),
            size,
            glyph: None,
            tile: None,
            dark: None,
            tunnel: true,
            color: [14, 4, 10, (share.clamp(0.0, 1.0) * 255.0) as u8],
        });
    }

    /// `text` on one line from `at`, each pixel of the font `scale`
    /// pixels wide; returns how wide it is.
    pub fn text(&mut self, at: (f32, f32), scale: f32, color: [u8; 4], text: &str) -> f32 {
        let (width, height) = (CELL.0 * scale, CELL.1 * scale);
        let mut x = at.0;
        for character in text.chars() {
            let wide = width * if doubled(character) { 2.0 } else { 1.0 };
            if !character.is_whitespace() {
                self.quads.push(Quad {
                    at: (x, at.1),
                    size: (wide, height),
                    glyph: Some(character),
                    tile: None,
                    dark: None,
                    tunnel: false,
                    color,
                });
            }
            x += wide;
        }
        x - at.0
    }

    /// Draws `other`'s boxes after its own, over them (D-427).
    pub fn append(&mut self, other: Overlay) {
        self.quads.extend(other.quads);
    }

    /// The boxes, in the order they are drawn.
    #[must_use]
    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }
}

/// The bit an overlay instance's glyph has set for a tile of the
/// tileset (D-427). Not tuning: the top bit of a word.
pub(crate) const TILE_BIT: u32 = 1 << 31;
/// The bits it has for the dark over a tile (D-592).
const DARK_BITS: u32 = 3 << 30;
/// What it is for the dark along the edges of a screen (D-611).
const TUNNEL: u32 = DARK_BITS | 0x100;
/// The bit it has for a character two cells wide (D-605).
const WIDE_BIT: u32 = 1 << 29;

/// The quads as instance bytes: corner and size in pixels, the glyph's
/// place in `font`, painted there if it was not, or `u32::MAX` for a solid box, and the color.
#[must_use]
pub(crate) fn instances(overlay: &Overlay, font: &mut Font) -> Vec<u8> {
    let mut bytes = Vec::new();
    for quad in overlay.quads() {
        // A character's square is larger than its cell.
        let wide = quad.size.0 > quad.size.1;
        let (at, size) = quad.glyph.map_or((quad.at, quad.size), |_| {
            let scale = quad.size.1 / CELL.1;
            let across = if wide { SQUARE } else { NARROW };
            (
                (quad.at.0 - OVER.0 * scale, quad.at.1 - OVER.1 * scale),
                (across * scale, SQUARE * scale),
            )
        });
        for value in [at.0, at.1, size.0, size.1] {
            bytes.extend(value.to_le_bytes());
        }
        // A glyph by its number, a tile by its with the top bit set, a
        // fill all bits set.
        let glyph = match (quad.tile, quad.glyph, quad.dark) {
            (Some(tile), ..) => TILE_BIT | u32::from(tile),
            (None, Some(code), _) => font.square(code) | if wide { WIDE_BIT } else { 0 },
            (None, None, Some(dark)) => DARK_BITS | u32::from(dark),
            (None, None, None) if quad.tunnel => TUNNEL,
            (None, None, None) => u32::MAX,
        };
        bytes.extend(glyph.to_le_bytes());
        bytes.extend(quad.color);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of one instance: four floats, a word and a color.
    const OVERLAY_STRIDE: usize = 24;

    #[test]
    fn an_icon_is_a_tile_with_the_top_bit_set() {
        // D-427: a fill all bits, a glyph its number, a tile the top bit.
        let mut overlay = Overlay::default();
        overlay.icon((1.0, 2.0), (16.0, 16.0), 7);
        overlay.fill((0.0, 0.0), (1.0, 1.0), [0; 4]);
        overlay.dark((0.0, 0.0), (1.0, 1.0), 200, [1, 2, 3, 4]);
        overlay.tunnel((9.0, 9.0), 0.5);
        let bytes = instances(&overlay, &mut Font::default());
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(word(16), TILE_BIT | 7);
        assert_eq!(word(OVERLAY_STRIDE + 16), u32::MAX);
        assert_eq!(word(OVERLAY_STRIDE * 2 + 16), DARK_BITS | 200);
        assert_eq!(word(OVERLAY_STRIDE * 3 + 16), TUNNEL);
        assert_eq!(overlay.quads()[0].tile, Some(7));
    }

    #[test]
    fn text_is_laid_out_a_cell_a_character_or_two_and_spaces_are_skipped() {
        let mut overlay = Overlay::default();
        overlay.fill((0.0, 0.0), (10.0, 10.0), [1, 2, 3, 4]);
        let width = overlay.text((5.0, 7.0), 2.0, [9; 4], "A \u{3072}\u{e9}");
        assert_eq!(width, 60.0);
        assert_eq!(cells("A \u{3072}\u{e9}"), 5);
        let glyphs: Vec<(f32, Option<char>)> = overlay
            .quads()
            .iter()
            .map(|quad| (quad.at.0, quad.glyph))
            .collect();
        assert_eq!(
            glyphs,
            vec![
                (0.0, None),
                (5.0, Some('A')),
                (29.0, Some('\u{3072}')),
                (53.0, Some('\u{e9}'))
            ]
        );
        let bytes = instances(&overlay, &mut Font::default());
        assert_eq!(bytes.len(), 4 * 24);
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        // Its square begins left of its cell and over it, and is as wide as it is.
        assert_eq!((float(24), float(28)), (3.0, -1.0));
        assert_eq!((float(24 + 8), float(48 + 8)), (16.0, 28.0));
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!((word(24 + 16), word(48 + 16)), (0, WIDE_BIT | 1));
    }
}
