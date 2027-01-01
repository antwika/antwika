//! Creatures close up (D-589): the same sheets as they are made of, larger, and
//! so with more to be seen of them, rimmed in white. A picture of one is many
//! cells.

use super::cells::Of;
use super::{Book, SIDE, Stance, Thing};
use std::rc::Rc;

/// How much larger one is.
pub const BY: i32 = 4;
/// How wide the white about it is, in its pixels.
const RIM: i32 = 3;

/// One close up: the cells it is in, each with where it is among them, across
/// and down; and what of them all is filled, from where to where, in pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Large {
    pub cells: Vec<(u16, (i32, i32))>,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

impl Book {
    /// `stance` close up, in cells: each that anything is in, by its number across
    /// and down, and what of them all is filled.
    #[must_use]
    pub fn close_up(&self, stance: &Stance, frame: u32, way: u8) -> CloseUp {
        let side = SIDE * BY;
        let mut pixels = self.painted(stance, frame, way, BY).pixels;
        rimmed(&mut pixels, side);
        let mut all = CloseUp {
            cells: Vec::new(),
            from: (side, side),
            to: (0, 0),
        };
        for (index, _) in pixels.iter().enumerate().filter(|it| it.1[3] > 0) {
            let (x, y) = (index as i32 % side, index as i32 / side);
            all.from = (all.from.0.min(x), all.from.1.min(y));
            all.to = (all.to.0.max(x + 1), all.to.1.max(y + 1));
        }
        for cell in 0..BY * BY {
            let (across, down) = (cell % BY, cell / BY);
            let rows = (0..SIDE).flat_map(|y| {
                let from = ((down * SIDE + y) * side + across * SIDE) as usize;
                pixels[from..from + SIDE as usize].iter().flatten().copied()
            });
            let rgba: Vec<u8> = rows.collect();
            let any = rgba.chunks(4).any(|pixel| pixel[3] > 0);
            all.cells.extend(any.then_some(((across, down), rgba)));
        }
        all
    }
}

/// One close up as it is drawn: each cell of it that anything is in.
#[derive(Clone, Debug)]
pub struct CloseUp {
    pub cells: Vec<((i32, i32), Vec<u8>)>,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

/// White about all there is in `pixels`, `side` a row: so that it stands off
/// whatever is behind it.
fn rimmed(pixels: &mut [[u8; 4]], side: i32) {
    // How far each is from what is filled, along its row; and then down.
    let far = |filled: &dyn Fn(i32) -> i32| -> Vec<i32> {
        let mut all = vec![RIM + 1; side as usize];
        let mut last = RIM + 1;
        for at in (0..side).chain((0..side).rev()) {
            last = (last + 1).min(filled(at));
            let own = &mut all[at as usize];
            *own = last.min(*own);
        }
        all
    };
    let rows: Vec<Vec<i32>> = (0..side)
        .map(|y| {
            far(&|x| {
                let filled = pixels[(y * side + x) as usize][3] > 0;
                if filled { 0 } else { RIM + 1 }
            })
        })
        .collect();
    for y in 0..side {
        for x in 0..side {
            let at = (y * side + x) as usize;
            if pixels[at][3] > 0 {
                continue;
            }
            let near = (-RIM..=RIM).any(|dy| {
                let row = usize::try_from(y + dy).ok().and_then(|y| rows.get(y));
                row.is_some_and(|row| {
                    let dx = row[x as usize];
                    dx <= RIM && dx * dx + dy * dy <= RIM * RIM
                })
            });
            if near {
                pixels[at] = [255; 4];
            }
        }
    }
}

/// Which picture the cell `(across, down)` of one close up is.
pub(super) fn part(stance: &Rc<Stance>, (frame, way): (u32, u8), at: (i32, i32)) -> Of {
    let part = u8::try_from(at.1 * BY + at.0).unwrap_or(0);
    Of::Large(Rc::clone(stance), frame, way, part)
}

/// Whatever of what one holds has a shape, if it is to be seen at `all`: a tile is
/// not drawn larger.
pub(super) fn shapes_only(stance: &mut Stance, all: bool) {
    stance
        .holds
        .retain(|_, thing| all && matches!(thing, Thing::Shape(..)));
}

#[cfg(test)]
mod tests {
    use super::super::tests::{book, man};

    #[test]
    fn one_close_up_is_larger_and_rimmed_in_white() {
        let book = book();
        let stance = man("stand");
        let close = book.close_up(&stance, 0, 1);
        let (wide, high) = (close.to.0 - close.from.0, close.to.1 - close.from.1);
        assert!(wide > 40 && high > 60, "{wide} by {high}");
        assert!(close.cells.len() > 1 && close.cells.len() < 16);
        let filled = close.cells.iter().flat_map(|cell| cell.1.chunks(4));
        let white = filled.clone().filter(|pixel| *pixel == [255; 4]).count();
        let filled = filled.filter(|pixel| pixel[3] > 0).count();
        assert!(
            white * 2 < filled && white > wide as usize,
            "{white} of {filled}"
        );
    }
}
