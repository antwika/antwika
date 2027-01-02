//! The finished pictures of creatures, each in a cell of a texture of their
//! own (D-559): made when first needed, kept while they are used, and given
//! way to others once they have not been for the longest.

use super::large::BY;
use super::{Book, SIDE, Stance};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The cells across and down the texture: two thousand pixels at the most
/// each way, which any screen's card has. The shaders have how many across too.
/// With half as many, thirty that walked wanted more than there were, and each
/// picture was thrown out before it was wanted again (D-671).
pub const ACROSS: u32 = 32;
pub const DOWN: u32 = 32;
/// What a cell's number has set, where a tile's is meant, to be told from one.
pub const FIGURE: u16 = 0x8000;

/// What a picture is of.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Of {
    /// One that stands so, a frame of what it is at, and the way it faces.
    Pose(Rc<Stance>, u32, u8),
    /// The portrait of one.
    Portrait(Rc<Stance>),
    /// A part of one close up (D-589), by its number.
    Large(Rc<Stance>, u32, u8, u8),
    /// What of a tile is before one that stands on it.
    Front(u16),
}

/// The pictures there are, and which are new.
#[derive(Clone, Debug, Default)]
pub struct Cells {
    kept: BTreeMap<Of, u16>,
    /// When each cell was last used, and what is in it.
    used: Vec<(u64, Option<Of>)>,
    now: u64,
    /// Those drawn since they were last sent, and how many this frame.
    fresh: Vec<(u16, Vec<u8>)>,
    drawn: usize,
}

impl Cells {
    /// Another frame begins.
    pub fn turn(&mut self) {
        self.now += 1;
        self.drawn = 0;
    }

    /// How many pictures were drawn this frame.
    #[must_use]
    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// The cell of the picture `of`, if there is one, used now.
    pub fn found(&mut self, of: &Of) -> Option<u16> {
        let cell = *self.kept.get(of)?;
        self.used[usize::from(cell)].0 = self.now;
        Some(cell | FIGURE)
    }

    /// The cell of the picture `of`, drawn from `book` if there is none yet.
    pub fn cell(&mut self, book: &Book, of: &Of) -> u16 {
        if let Some(cell) = self.found(of) {
            return cell;
        }
        self.drawn += 1;
        self.put(of, picture(book, of))
    }

    /// The cell of the picture `of`, new, `rgba` in it.
    pub fn put(&mut self, of: &Of, rgba: Vec<u8>) -> u16 {
        let most = (ACROSS * DOWN) as usize;
        let cell = if self.used.len() < most {
            self.used.push((0, None));
            self.used.len() - 1
        } else {
            // The one not used for the longest.
            let used = self.used.iter().enumerate();
            used.min_by_key(|(_, used)| used.0).map_or(0, |it| it.0)
        };
        if let Some(gone) = self.used[cell].1.take() {
            self.kept.remove(&gone);
        }
        let number = u16::try_from(cell).unwrap_or(0);
        self.fresh.push((number, rgba));
        self.used[cell] = (self.now, Some(of.clone()));
        self.kept.insert(of.clone(), number);
        number | FIGURE
    }

    /// All the pictures used this frame, drawn again, each with its cell.
    #[must_use]
    pub fn used(&self, book: &Book) -> Vec<(u16, Vec<u8>)> {
        let used = self.used.iter().zip(0_u16..);
        used.filter(|((when, _), _)| *when == self.now)
            .filter_map(|((_, of), cell)| Some((cell, picture(book, of.as_ref()?))))
            .collect()
    }

    /// The pictures drawn since this was last asked, each with its cell.
    pub fn fresh(&mut self) -> Vec<(u16, Vec<u8>)> {
        std::mem::take(&mut self.fresh)
    }
}

fn picture(book: &Book, of: &Of) -> Vec<u8> {
    match of {
        Of::Pose(stance, frame, way) => book.drawn(stance, *frame, *way),
        Of::Portrait(stance) => book.portrait(stance),
        Of::Large(stance, frame, way, part) => {
            let at = (i32::from(*part) % BY, i32::from(*part) / BY);
            let mut cells = book.close_up(stance, *frame, *way).cells.into_iter();
            let own = cells.find(|cell| cell.0 == at);
            own.map_or_else(|| vec![0; (SIDE * SIDE * 4) as usize], |own| own.1)
        }
        Of::Front(tile) => book.front(*tile),
    }
}

/// Where the cell `cell` is in the texture, in pixels.
#[must_use]
pub fn corner(cell: u16) -> (u32, u32) {
    let side = SIDE.unsigned_abs();
    let cell = u32::from(cell & !FIGURE);
    (cell % ACROSS * side, cell / ACROSS * side)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{book, man};
    use super::*;

    #[test]
    fn a_picture_is_made_once_and_gives_way_when_it_is_not_used() {
        let book = book();
        let mut cells = Cells::default();
        let of = |look: usize, at| {
            let mut stance = man("stand");
            stance.looks.insert("name".into(), look.to_string());
            match at {
                Some((frame, way)) => Of::Pose(Rc::new(stance), frame, way),
                None => Of::Portrait(Rc::new(stance)),
            }
        };
        cells.turn();
        let first = cells.cell(&book, &of(0, Some((0, 0))));
        assert_eq!(first, FIGURE);
        assert_eq!(cells.cell(&book, &of(0, Some((0, 0)))), first);
        assert_eq!(cells.cell(&book, &of(0, None)), FIGURE | 1);
        assert_eq!((cells.drawn(), cells.fresh().len()), (2, 2));
        assert!(cells.fresh().is_empty());
        // Those used this frame, and none of the last.
        cells.turn();
        assert!(cells.used(&book).is_empty() && cells.drawn() == 0);
        cells.found(&of(0, None)).unwrap();
        assert_eq!(cells.used(&book), [(1, book.portrait(&man("stand")))]);
        // Full, the one not used for the longest goes.
        for look in 1..(ACROSS * DOWN) as usize {
            cells.cell(&book, &of(look, Some((0, 0))));
        }
        assert!(cells.found(&of(0, Some((0, 0)))).is_none());
        assert!(cells.found(&of(0, None)).is_some());
        assert_eq!(corner(FIGURE | 33), (64, 64));
    }
}
