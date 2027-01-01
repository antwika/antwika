//! What is drawn over the world, in screen pixels: boxes and text in a
//! small font of its own, the same in every game (D-93).

/// A glyph's cell in pixels at a scale of one: five by seven, and a
/// pixel's space after and below.
pub const CELL: (f32, f32) = (6.0, 8.0);

/// The first and last characters the font has; any other is drawn as
/// `?`.
const FIRST: u8 = b' ';
const LAST: u8 = b'~';

/// The font: each printable character's seven rows of five pixels,
/// left pixel highest.
const FONT: [[u8; 7]; 95] = [
    [
        0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
    ], // ' '
    [
        0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100,
    ], // '!'
    [
        0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
    ], // '"'
    [
        0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
    ], // '#'
    [
        0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100,
    ], // '$'
    [
        0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011,
    ], // '%'
    [
        0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
    ], // '&'
    [
        0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
    ], // "'"
    [
        0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
    ], // '('
    [
        0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
    ], // ')'
    [
        0b00000, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0b00000,
    ], // '*'
    [
        0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
    ], // '+'
    [
        0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b00100, 0b01000,
    ], // ','
    [
        0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
    ], // '-'
    [
        0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
    ], // '.'
    [
        0b00000, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b00000,
    ], // '/'
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ], // '0'
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // '1'
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ], // '2'
    [
        0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
    ], // '3'
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ], // '4'
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ], // '5'
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ], // '6'
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ], // '7'
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ], // '8'
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ], // '9'
    [
        0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
    ], // ':'
    [
        0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b00100, 0b01000,
    ], // ';'
    [
        0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
    ], // '<'
    [
        0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
    ], // '='
    [
        0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000,
    ], // '>'
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100,
    ], // '?'
    [
        0b01110, 0b10001, 0b00001, 0b01101, 0b10101, 0b10101, 0b01110,
    ], // '@'
    [
        0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ], // 'A'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
    ], // 'B'
    [
        0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
    ], // 'C'
    [
        0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
    ], // 'D'
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
    ], // 'E'
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
    ], // 'F'
    [
        0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
    ], // 'G'
    [
        0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ], // 'H'
    [
        0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // 'I'
    [
        0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
    ], // 'J'
    [
        0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
    ], // 'K'
    [
        0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
    ], // 'L'
    [
        0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
    ], // 'M'
    [
        0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
    ], // 'N'
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ], // 'O'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
    ], // 'P'
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
    ], // 'Q'
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
    ], // 'R'
    [
        0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
    ], // 'S'
    [
        0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ], // 'T'
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ], // 'U'
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
    ], // 'V'
    [
        0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
    ], // 'W'
    [
        0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
    ], // 'X'
    [
        0b10001, 0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100,
    ], // 'Y'
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
    ], // 'Z'
    [
        0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110,
    ], // '['
    [
        0b00000, 0b10000, 0b01000, 0b00100, 0b00010, 0b00001, 0b00000,
    ], // '\\'
    [
        0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110,
    ], // ']'
    [
        0b00100, 0b01010, 0b10001, 0b00000, 0b00000, 0b00000, 0b00000,
    ], // '^'
    [
        0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
    ], // '_'
    [
        0b01000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
    ], // '`'
    [
        0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111,
    ], // 'a'
    [
        0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b11110,
    ], // 'b'
    [
        0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10001, 0b01110,
    ], // 'c'
    [
        0b00001, 0b00001, 0b01101, 0b10011, 0b10001, 0b10001, 0b01111,
    ], // 'd'
    [
        0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110,
    ], // 'e'
    [
        0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000,
    ], // 'f'
    [
        0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
    ], // 'g'
    [
        0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001,
    ], // 'h'
    [
        0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // 'i'
    [
        0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100,
    ], // 'j'
    [
        0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010,
    ], // 'k'
    [
        0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ], // 'l'
    [
        0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10001, 0b10001,
    ], // 'm'
    [
        0b00000, 0b00000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001,
    ], // 'n'
    [
        0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110,
    ], // 'o'
    [
        0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000,
    ], // 'p'
    [
        0b00000, 0b00000, 0b01101, 0b10011, 0b01111, 0b00001, 0b00001,
    ], // 'q'
    [
        0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000,
    ], // 'r'
    [
        0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110,
    ], // 's'
    [
        0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110,
    ], // 't'
    [
        0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101,
    ], // 'u'
    [
        0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
    ], // 'v'
    [
        0b00000, 0b00000, 0b10001, 0b10001, 0b10101, 0b10101, 0b01010,
    ], // 'w'
    [
        0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001,
    ], // 'x'
    [
        0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
    ], // 'y'
    [
        0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111,
    ], // 'z'
    [
        0b00010, 0b00100, 0b00100, 0b01000, 0b00100, 0b00100, 0b00010,
    ], // '{'
    [
        0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ], // '|'
    [
        0b01000, 0b00100, 0b00100, 0b00010, 0b00100, 0b00100, 0b01000,
    ], // '}'
    [
        0b00000, 0b00000, 0b01000, 0b10101, 0b00010, 0b00000, 0b00000,
    ], // '~'
];

/// One box drawn over the world: where its top left is and its size, in
/// pixels; a glyph of the font, or a solid fill; and its color, sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Its top left corner.
    pub at: (f32, f32),
    /// Its width and height.
    pub size: (f32, f32),
    /// The character it shows, or none for a solid box.
    pub glyph: Option<u8>,
    /// The tile of the tileset it shows, if any, in place of a glyph or a
    /// fill (D-427): a thing in a hand or a pack, drawn as it is in the
    /// world.
    pub tile: Option<u16>,
    /// How dark the dark over a tile is at most, if it is that (D-592); its color is
    /// then how near a light its corners are, left to right and then down.
    pub dark: Option<u8>,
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
            color: near,
        });
    }

    /// `text` on one line from `at`, each pixel of the font `scale`
    /// pixels wide; returns how wide it is.
    pub fn text(&mut self, at: (f32, f32), scale: f32, color: [u8; 4], text: &str) -> f32 {
        let (width, height) = (CELL.0 * scale, CELL.1 * scale);
        let mut x = at.0;
        for character in text.chars() {
            let code = u8::try_from(character)
                .ok()
                .filter(|code| (FIRST..=LAST).contains(code))
                .unwrap_or(b'?');
            if code != FIRST {
                self.quads.push(Quad {
                    at: (x, at.1),
                    size: (width, height),
                    glyph: Some(code),
                    tile: None,
                    dark: None,
                    color,
                });
            }
            x += width;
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

/// The font as an image: every glyph's cell side by side, white where it
/// is drawn and clear elsewhere.
#[must_use]
pub fn font_image() -> crate::Image {
    let (cell_width, cell_height) = (6usize, 8usize);
    let width = cell_width * FONT.len();
    let mut rgba = vec![0u8; width * cell_height * 4];
    for (index, rows) in FONT.iter().enumerate() {
        for (y, bits) in rows.iter().enumerate() {
            for x in 0..5 {
                if bits >> (4 - x) & 1 == 1 {
                    let at = (y * width + index * cell_width + x) * 4;
                    rgba[at..at + 4].copy_from_slice(&[255; 4]);
                }
            }
        }
    }
    crate::Image {
        width: u32::try_from(width).unwrap_or(0),
        height: u32::try_from(cell_height).unwrap_or(0),
        rgba,
    }
}

/// The bit an overlay instance's glyph has set for a tile of the
/// tileset (D-427). Not tuning: the top bit of a word.
pub(crate) const TILE_BIT: u32 = 1 << 31;
/// The bits it has for the dark over a tile (D-592).
const DARK_BITS: u32 = 3 << 30;

/// The quads as instance bytes: corner and size in pixels, the glyph's
/// place in the font, or `u32::MAX` for a solid box, and the color.
#[must_use]
pub(crate) fn instances(overlay: &Overlay) -> Vec<u8> {
    let mut bytes = Vec::new();
    for quad in overlay.quads() {
        for value in [quad.at.0, quad.at.1, quad.size.0, quad.size.1] {
            bytes.extend(value.to_le_bytes());
        }
        // A glyph by its number, a tile by its with the top bit set, a
        // fill all bits set.
        let glyph = match (quad.tile, quad.glyph, quad.dark) {
            (Some(tile), ..) => TILE_BIT | u32::from(tile),
            (None, Some(code), _) => u32::from(code - FIRST),
            (None, None, Some(dark)) => DARK_BITS | u32::from(dark),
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
        let bytes = instances(&overlay);
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(word(16), TILE_BIT | 7);
        assert_eq!(word(OVERLAY_STRIDE + 16), u32::MAX);
        assert_eq!(word(OVERLAY_STRIDE * 2 + 16), DARK_BITS | 200);
        assert_eq!(overlay.quads()[0].tile, Some(7));
    }

    #[test]
    fn text_is_laid_out_a_cell_a_character_and_spaces_are_skipped() {
        let mut overlay = Overlay::default();
        overlay.fill((0.0, 0.0), (10.0, 10.0), [1, 2, 3, 4]);
        let width = overlay.text((5.0, 7.0), 2.0, [9; 4], "A b\u{e9}");
        assert_eq!(width, 48.0);
        let glyphs: Vec<(f32, Option<u8>)> = overlay
            .quads()
            .iter()
            .map(|quad| (quad.at.0, quad.glyph))
            .collect();
        assert_eq!(
            glyphs,
            vec![
                (0.0, None),
                (5.0, Some(b'A')),
                (29.0, Some(b'b')),
                (41.0, Some(b'?'))
            ]
        );
        assert_eq!(instances(&overlay).len(), 4 * 24);
        let font = font_image();
        assert_eq!((font.width, font.height), (570, 8));
        // The top of `!` in its cell, and the space before it empty.
        assert_eq!(font.pixel(6 + 2, 0), [255; 4]);
        assert_eq!(font.pixel(2, 0), [0; 4]);
    }
}
