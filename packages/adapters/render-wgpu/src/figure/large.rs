//! Creatures close up (D-589): the same solid forms as they are made of, larger,
//! and so with more to be seen of them, rimmed in white; a piece at a time, so
//! that no frame waits for a whole one. A picture of one is many cells.

use super::cells::Of;
use super::shade::{Form, Mark, Picture, Place, Solid};
use super::{Book, Clip, FEET, Figure, Figures, Key, Piece, SIDE, Stance, Thing};
use std::collections::BTreeMap;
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

fn grown(at: Place) -> Place {
    let by = BY as f32;
    (at.0 * by, at.1 * by, at.2 * by)
}

fn form(of: &Form) -> Form {
    let by = BY as f32;
    match of {
        Form::Ball(at, size) => Form::Ball(grown(*at), grown(*size)),
        Form::Rod(from, to, thick, thin) => {
            Form::Rod(grown(*from), grown(*to), thick * by, thin * by)
        }
        Form::Block(at, size, round) => Form::Block(grown(*at), grown(*size), round * by),
        // The way a plane faces is as it was, only how far off it is not.
        Form::Cut(of, planes) => {
            let planes = planes.iter().map(|(way, far)| (*way, far * by));
            Form::Cut(Box::new(form(of)), planes.collect())
        }
    }
}

fn solid(of: &Solid) -> Solid {
    let marks = of.marks.iter().map(|mark| Mark {
        form: form(&mark.form),
        ..mark.clone()
    });
    Solid {
        form: form(&of.form),
        marks: marks.collect(),
        grows: grown(of.grows),
        ..of.clone()
    }
}

fn piece(of: &Piece) -> Piece {
    let mut limb = of.limb.clone();
    limb.iter_mut().for_each(|limb| {
        let by = BY as f32;
        limb.thick = (limb.thick.0 * by, limb.thick.1 * by);
        limb.end.iter_mut().for_each(|end| end.0 *= by);
    });
    Piece {
        at: grown(of.at),
        solids: of.solids.iter().map(solid).collect(),
        limb,
        half: if of.half > 0 { of.half * BY } else { 0 },
        ..of.clone()
    }
}

fn places(of: &BTreeMap<String, Place>) -> BTreeMap<String, Place> {
    let all = of.iter().map(|(name, at)| (name.clone(), grown(*at)));
    all.collect()
}

fn clip(of: &Clip) -> Clip {
    let keys = of.keys.iter().map(|(at, key)| {
        let key = Key {
            places: places(&key.places),
            tips: key.tips.clone(),
        };
        (*at, key)
    });
    Clip {
        keys: keys.collect(),
        lies: of.lies.map(|(tip, at)| (tip, grown(at))),
        ..of.clone()
    }
}

/// All figures and shapes of `file`, larger.
pub(super) fn enlarged(file: &Figures) -> Figures {
    let figure = |of: &Figure| Figure {
        rest: places(&of.rest),
        pieces: of.pieces.iter().map(piece).collect(),
        clips: of
            .clips
            .iter()
            .map(|(name, of)| (name.clone(), clip(of)))
            .collect(),
        ..of.clone()
    };
    let figures = file.figures.iter();
    let shapes = file.shapes.iter();
    Figures {
        figures: figures
            .map(|(name, of)| (name.clone(), figure(of)))
            .collect(),
        shapes: shapes
            .map(|(name, of)| (name.clone(), of.iter().map(solid).collect()))
            .collect(),
        ..Figures::default()
    }
}

impl Book {
    /// Draws one more piece of `stance` close up, at `frame` of what it is at, facing
    /// `way`, if any is not drawn yet: whether all were already.
    #[must_use]
    pub fn readies(&self, stance: &Stance, frame: u32, way: u8) -> bool {
        self.spare.set(Some(1));
        self.pieces(&self.large, stance, frame, way);
        let idle = self.spare.replace(None) == Some(1);
        !self.short.take() && idle
    }

    /// `stance` close up, in cells: each that anything is in, by its number across
    /// and down, and what of them all is filled.
    #[must_use]
    pub fn close_up(&self, stance: &Stance, frame: u32, way: u8) -> CloseUp {
        let side = SIDE * BY;
        let count = (side * side) as usize;
        let mut near = vec![f32::MIN; count];
        let mut pixels = vec![[0_u8; 4]; count];
        for put in self.pieces(&self.large, stance, frame, way) {
            let picture = &put.picture;
            let wide = picture.half * 2 + 1;
            let left = FEET.0 * BY + put.at.0.round() as i32 - picture.half;
            let top = FEET.1 * BY + put.at.1.round() as i32 - picture.half;
            for (index, pixel) in picture.pixels.iter().enumerate() {
                let (x, y) = (left + index as i32 % wide, top + index as i32 / wide);
                let within = (0..side).contains(&x) && (0..side).contains(&y);
                if pixel[3] == 0 || !within {
                    continue;
                }
                let at = (y * side + x) as usize;
                let nearer = picture.near[index] + put.at.2;
                if nearer > near[at] {
                    (near[at], pixels[at]) = (nearer, *pixel);
                }
            }
        }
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

/// Nothing yet: a piece there was no time to draw.
pub(super) fn blank() -> Picture {
    Picture {
        half: 0,
        pixels: vec![[0; 4]],
        near: vec![f32::MIN],
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{book, man};
    use super::*;

    #[test]
    fn one_close_up_is_drawn_a_piece_at_a_time_larger_and_rimmed_in_white() {
        let book = book();
        let stance = man("stand");
        let mut tries = 0;
        while !book.readies(&stance, 0, 1) {
            tries += 1;
            assert!(tries < 40);
        }
        assert!(tries > 1, "not all at once");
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

    #[test]
    fn a_form_grows_whole_and_a_plane_faces_as_it_did() {
        let by = BY as f32;
        let block = Form::Block((1.0, 0.0, 0.0), (1.0, 2.0, 3.0), 0.5);
        let cut = Form::Cut(Box::new(block), vec![((0.0, 0.0, 1.0), 2.0)]);
        let Form::Cut(of, planes) = form(&cut) else {
            panic!("no cut");
        };
        assert_eq!(planes, [((0.0, 0.0, 1.0), 2.0 * by)]);
        let grown = Form::Block((by, 0.0, 0.0), (by, 2.0 * by, 3.0 * by), 0.5 * by);
        assert_eq!(*of, grown);
    }
}
