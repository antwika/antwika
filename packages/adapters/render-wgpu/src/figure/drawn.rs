//! What is drawn on a creature (D-595): its eyes, brows and mouth. They are pieces
//! of its model as all else, but of two or three pixels, and cannot be left to how
//! a grid falls: each is fitted to whole pixels, and laid on the picture flat.

use super::paint::Picture;
use super::sheet::{Place, slope, square};

/// How much nearer than it what hides it is: hair over an eye is not enough.
const HIDES: f32 = 5.0;

/// A flat piece of it, where it is seen, and its colour.
pub(super) type Part = (Vec<Place>, [u8; 3]);

/// From where a piece is along one side, and how long it is there, to the whole
/// pixels it is fitted to.
fn whole(parts: &[Part], of: fn(&Place) -> f32, least: f32) -> (f32, f32, f32, f32) {
    let all = parts.iter().flat_map(|part| part.0.iter().map(of));
    let (from, to) = all.fold((f32::MAX, f32::MIN), |(from, to), at| {
        (from.min(at), to.max(at))
    });
    let long = (to - from).max(1e-3);
    let pixels = long.round().max(least);
    let first = (from + (long - pixels) / 2.0).round();
    (from, long, first, pixels)
}

/// Lays `parts`, all of one piece, on `picture`, `by` pixels to an art pixel: those
/// that look at the viewer, where nothing much nearer is, and only on what is there.
/// One lower than half a pixel is not drawn.
pub(super) fn lay(picture: &mut Picture, mut parts: Vec<Part>, by: i32) {
    // Right and down make a mirror of what is to its right and up.
    parts.retain(|part| square(&part.0).2 < 0.0);
    if parts.is_empty() {
        return;
    }
    let (left, wide, column, columns) = whole(&parts, |at| at.0, 1.0);
    let (top, high, row, rows) = whole(&parts, |at| at.1, 0.0);
    for (corners, _) in &mut parts {
        for at in corners {
            at.0 = (at.0 - left) / wide * columns;
            at.1 = (at.1 - top) / high * rows;
        }
    }
    for (x, y) in (0..rows as i32).flat_map(|y| (0..columns as i32).map(move |x| (x, y))) {
        let (across, down) = (x as f32 + 0.5, y as f32 + 0.5);
        let on = parts.iter().filter(|part| within(&part.0, across, down));
        let near = on.filter_map(|(corners, color)| {
            let (right, foot, first) = slope(corners)?;
            Some((first + right * across + foot * down, *color))
        });
        let Some((near, color)) = near.max_by(|a, b| a.0.total_cmp(&b.0)) else {
            continue;
        };
        let to = (column as i32 + x, row as i32 + y);
        let shown = picture.index(to.0, to.1).is_some_and(|at| {
            picture.pixels[at][3] > 0 && picture.near[at] <= near + HIDES * by as f32
        });
        if shown {
            picture.put(to, color);
        }
    }
}

/// Whether the place across and down is within `corners`.
fn within(corners: &[Place], across: f32, down: f32) -> bool {
    let next = corners.iter().cycle().skip(1);
    let cuts = corners.iter().zip(next).filter(|(a, b)| {
        (a.1 <= down) != (b.1 <= down) && across < a.0 + (b.0 - a.0) * (down - a.1) / (b.1 - a.1)
    });
    cuts.count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [200, 0, 0];
    const BLUE: [u8; 3] = [0, 0, 200];

    /// What looks at the viewer, from one corner to the other, so near.
    fn part((left, top): (f32, f32), (right, foot): (f32, f32), near: f32) -> Vec<Place> {
        vec![
            (left, top, near),
            (left, foot, near),
            (right, foot, near),
            (right, top, near),
        ]
    }

    /// Where `color` is, once `parts` are laid on a picture filled but for its last
    /// column, its first row far nearer than the rest.
    fn laid(parts: Vec<Part>, color: [u8; 3]) -> Vec<(i32, i32)> {
        let filled = |at: i32| if at % 8 == 7 { [0; 4] } else { [9, 9, 9, 255] };
        let mut picture = Picture {
            side: 8,
            pixels: (0..64).map(filled).collect(),
            near: (0..64).map(|at| if at < 8 { 9.0 } else { 0.0 }).collect(),
        };
        lay(&mut picture, parts, 1);
        let is = |at: &i32| picture.pixels[*at as usize][..3] == color;
        (0..64).filter(is).map(|at| (at % 8, at / 8)).collect()
    }

    #[test]
    fn a_piece_is_fitted_to_whole_pixels_wherever_it_falls() {
        for off in [0.0, 0.2, 0.4] {
            let eye = part((2.0 + off, 3.1), (3.8 + off, 5.0), 1.0);
            let all = laid(vec![(eye, RED)], RED);
            assert_eq!(all.len(), 4, "{off}: {all:?}");
        }
        // One seen nearly from its edge is a pixel wide; one too low is none.
        let thin = part((2.4, 3.0), (2.6, 5.0), 1.0);
        assert_eq!(laid(vec![(thin, RED)], RED), [(2, 3), (2, 4)]);
        let low = part((2.0, 3.0), (4.0, 3.4), 1.0);
        assert_eq!(laid(vec![(low, RED)], RED), []);
    }

    #[test]
    fn the_nearest_of_it_is_seen_and_none_that_looks_away_or_is_hidden() {
        let (back, front) = (
            part((2.0, 2.0), (4.0, 4.0), 1.0),
            part((2.0, 2.0), (4.0, 3.0), 1.5),
        );
        let both = vec![(front, BLUE), (back.clone(), RED)];
        assert_eq!(laid(both.clone(), BLUE), [(2, 2), (3, 2)]);
        assert_eq!(laid(both, RED), [(2, 3), (3, 3)]);
        let away: Vec<Place> = back.into_iter().rev().collect();
        assert_eq!(laid(vec![(away, RED)], RED), []);
        // Under what is far nearer, off the picture, or where nothing is.
        let over = part((5.0, -1.0), (9.0, 2.0), 1.0);
        assert_eq!(laid(vec![(over, RED)], RED), [(5, 1), (6, 1)]);
    }
}
