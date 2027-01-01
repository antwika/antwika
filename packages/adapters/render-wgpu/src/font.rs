//! The font all text is written in (D-605), read from the font files in `fonts/`: one,
//! and, for what it has not, the next. Each character is painted the first time it is
//! asked for, into a square of its own of one texture.

use ab_glyph::{Font as _, FontRef, Glyph, OutlinedGlyph, PxScale, ScaleFont as _, point};
use std::collections::BTreeMap;

/// The files, the first that has a character the one it is written in. For a language
/// neither has, such as Chinese, another is added here.
const FILES: [&[u8]; 3] = [
    include_bytes!("../fonts/mplus-1-code.ttf"),
    include_bytes!("../fonts/fira-code.ttf"),
    include_bytes!("../fonts/noto-sans-symbols-2.ttf"),
];

/// How many texels a pixel of a cell at a scale of one is painted with.
const FINE: f32 = 4.0;
/// How high the letters are made, line to line, and where they stand in their cell, in
/// its pixels from its top.
const EM: f32 = 11.6;
const STANDS: f32 = 8.3;
/// What of a character's square is over and left of its cell, in the cell's pixels:
/// marks over letters, and what hangs, reach out of that.
pub(crate) const OVER: (f32, f32) = (1.0, 4.0);
/// How large a square is, in the cell's pixels, and how wide that of one of a single
/// cell is.
pub(crate) const SQUARE: f32 = 14.0;
pub(crate) const NARROW: f32 = 8.0;
/// A square's side, and how many there are across and down, in texels.
pub(crate) const SIDE: u32 = 56;
pub(crate) const ACROSS: u32 = 36;
const DOWN: u32 = 18;

/// Whether `character` is as wide as two others: Chinese, Japanese and Korean, and
/// what is made to go with them.
#[must_use]
pub fn doubled(character: char) -> bool {
    matches!(u32::from(character),
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x20000..=0x3fffd)
}

/// A square that was painted: its number, and how much there is of each texel.
pub(crate) type Painted = (u32, Vec<u8>);

/// The font, and what of it has been painted.
pub struct Font {
    files: Vec<FontRef<'static>>,
    squares: BTreeMap<char, u32>,
    fresh: Vec<Painted>,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.debug_struct("Font")
            .field("squares", &self.squares.len())
            .finish_non_exhaustive()
    }
}

impl Default for Font {
    fn default() -> Self {
        let files = FILES.into_iter().map(FontRef::try_from_slice);
        Self {
            files: files.map(|file| file.expect("a font file")).collect(),
            squares: BTreeMap::new(),
            fresh: Vec::new(),
        }
    }
}

impl Font {
    /// The file `character` is written in, if any has it.
    fn of(&self, character: char) -> Option<&FontRef<'static>> {
        let mut files = self.files.iter();
        files.find(|file| file.glyph_id(character).0 != 0)
    }

    /// Whether there is a way to write `character`.
    #[must_use]
    pub fn has(&self, character: char) -> bool {
        self.of(character).is_some()
    }

    /// The number of the square `character` is in, painted now if it was not; a
    /// question mark's, of one there is no way to write.
    pub(crate) fn square(&mut self, character: char) -> u32 {
        if let Some(&square) = self.squares.get(&character) {
            return square;
        }
        // Full: from the beginning again, all that is written painted anew.
        if self.squares.len() as u32 >= ACROSS * DOWN {
            self.squares.clear();
        }
        let square = self.squares.len() as u32;
        let painted = self.painted(if self.has(character) { character } else { '?' });
        self.fresh.push((square, painted));
        self.squares.insert(character, square);
        square
    }

    /// The squares painted since this was asked last.
    pub(crate) fn fresh(&mut self) -> Vec<Painted> {
        std::mem::take(&mut self.fresh)
    }

    fn painted(&self, character: char) -> Vec<u8> {
        let side = SIDE as usize;
        let mut texels = vec![0_u8; side * side];
        // None, of a space.
        let outline = self
            .of(character)
            .and_then(|file| Self::outline(file, character));
        let Some(outline) = outline else {
            return texels;
        };
        let corner = outline.px_bounds().min;
        outline.draw(|x, y, much| {
            let (x, y) = (corner.x + x as f32, corner.y + y as f32);
            let within = |at: f32| (0.0..SIDE as f32).contains(&at);
            if within(x) && within(y) {
                let texel = &mut texels[y as usize * side + x as usize];
                *texel = (*texel).max((much.clamp(0.0, 1.0) * 255.0) as u8);
            }
        });
        texels
    }

    /// The outline of `character` as `file` has it, where it stands in its square.
    fn outline(file: &FontRef<'static>, character: char) -> Option<OutlinedGlyph> {
        let upem = file.units_per_em().unwrap_or(1000.0);
        let cells = if doubled(character) { 2.0 } else { 1.0 };
        let room = 6.0 * cells * FINE;
        let scaled = |em: f32| PxScale::from(em * FINE * file.height_unscaled() / upem);
        let id = file.glyph_id(character);
        // No wider than its cells: one of another file may be.
        let wide = file.as_scaled(scaled(EM)).h_advance(id);
        let em = EM * (room / wide.max(1.0)).min(1.0);
        let wide = wide * em / EM;
        let at = point(
            OVER.0 * FINE + (room - wide) / 2.0,
            (OVER.1 + STANDS) * FINE,
        );
        let glyph = Glyph {
            id,
            scale: scaled(em),
            position: at,
        };
        file.outline_glyph(glyph)
    }
}

/// How large the texture of all squares is.
pub(crate) const TEXTURE: (u32, u32) = (ACROSS * SIDE, DOWN * SIDE);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_writes_many_languages_and_a_question_mark_for_the_rest() {
        let mut font = Font::default();
        for character in "Az09!?~ÅäöéñçßłПриветΓειάếひカ→♥★€—“”…".chars()
        {
            assert!(font.has(character), "{character}");
            let square = font.square(character);
            assert_eq!(square, font.square(character));
        }
        let fresh = font.fresh();
        assert!(
            fresh
                .iter()
                .all(|(_, texels)| texels.iter().any(|it| *it > 200))
        );
        assert!(font.fresh().is_empty());
        // None has it: as a question mark.
        assert!(!font.has('\u{1f410}'));
        font.square('\u{1f410}');
        let question = font.painted('?');
        assert_eq!(font.fresh()[0].1, question);
        assert!(font.painted(' ').iter().all(|it| *it == 0));
        assert!(format!("{font:?}").contains("squares"));
    }

    #[test]
    fn a_wide_one_has_two_cells_and_none_reaches_out_of_its_own() {
        assert!(doubled('ひ') && doubled('山') && !doubled('H') && !doubled('я'));
        let font = Font::default();
        let reach = |character: char| {
            let texels = font.painted(character);
            let side = SIDE as usize;
            let columns = (0..side).filter(|x| (0..side).any(|y| texels[y * side + x] > 60));
            columns.max().unwrap()
        };
        assert!(reach('W') < (NARROW * FINE) as usize);
        assert!(reach('♥') < (NARROW * FINE) as usize);
        assert!(reach('ひ') > (NARROW * FINE) as usize);
    }

    #[test]
    fn full_it_begins_again() {
        let mut font = Font::default();
        let many = (0x21..0x250_u32).chain(0x391..0x3ce).chain(0x400..0x480);
        for character in many.filter_map(char::from_u32) {
            assert!(font.square(character) < ACROSS * DOWN);
        }
        assert!(font.squares.len() < 300);
        assert!(font.squares.contains_key(&'я') && !font.squares.contains_key(&'A'));
    }
}
