//! Faces (D-590): put pixel by pixel where they belong, as eyes two pixels wide
//! cannot be left to how a grid falls; and, close up, drawn large.

use super::paint::{Picture, blend};
use super::sheet::Place;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The eyes of a creature, and what goes with them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Face {
    /// The place it goes with, and where from there the face is, in the middle
    /// and as high as the eyes are.
    pub on: String,
    pub at: Place,
    /// The ramps of its eyes, its skin and its brows.
    pub iris: String,
    #[serde(default)]
    pub skin: String,
    #[serde(default)]
    pub brow: String,
    /// A beast's eye, each where it is from there and the way it looks: a dot, and
    /// no more of a face.
    #[serde(default)]
    pub beast: Vec<(Place, Place)>,
}

/// The colours of a face.
#[derive(Clone, Copy, Debug)]
pub(super) struct Colors {
    pub iris: [u8; 3],
    pub skin: [u8; 3],
    pub brow: [u8; 3],
    pub ink: [u8; 3],
}

/// How a face is seen: the way it looks, whether it lies, and the pixels to an
/// art pixel.
#[derive(Clone, Copy, Debug)]
pub(super) struct View {
    pub way: u8,
    pub lies: bool,
    pub by: i32,
}

const WHITE: [u8; 3] = [255, 250, 240];
const LIPS: [u8; 3] = [184, 82, 90];
/// How much nearer than an eye what hides it is.
const HIDES: f32 = 3.0;

/// One eye: its left column, how many it has, and the side of the face it is on
/// as it is seen, left or right.
type Eye = (i32, i32, i32);

/// What a face shows, by its looks.
#[derive(Clone, Copy, Debug, Default)]
struct Mien {
    shut: bool,
    angry: bool,
    lashes: bool,
    mouth: bool,
    glad: bool,
    worried: bool,
    tired: bool,
}

impl Mien {
    fn of(looks: &BTreeMap<String, String>) -> Self {
        let is = |name: &str, what: &str| looks.get(name).is_some_and(|it| it == what);
        let angry = is("brows", "angry") || is("mood", "angry");
        Self {
            shut: is("eyes", "shut"),
            angry,
            lashes: is("sex", "f"),
            mouth: looks.get("beard").is_none_or(|it| it == "none") || is("sex", "f"),
            glad: is("mood", "glad") && !angry,
            worried: is("mood", "worried") && !angry,
            tired: is("mood", "tired") && !angry,
        }
    }
}

impl Face {
    /// Puts it on `picture`; `seen` where a place of its own is in it, and how
    /// near.
    pub(super) fn put(
        &self,
        picture: &mut Picture,
        seen: impl Fn(Place) -> Place,
        looks: &BTreeMap<String, String>,
        colors: &Colors,
        view: View,
    ) {
        let mien = Mien::of(looks);
        if !self.beast.is_empty() {
            return self.beastly(picture, seen, mien, colors, view);
        }
        let (front, middle) = (seen((0.0, 0.0, 0.0)), seen((0.0, -self.at.1, 0.0)));
        // From behind there is none.
        if (3..=5).contains(&view.way) && !view.lies {
            return;
        }
        if view.lies {
            return Self::asleep(picture, front, middle, colors.ink, view.by);
        }
        let by = view.by as f32;
        let (x, side) = (middle.0 / by, front.0 / by);
        let top = front.1 / by;
        // The two eyes, where the blush is, and the mouth; each by its columns.
        let (at, left) = (x.round() as i32, view.way > 4);
        let (eyes, blush, mouth): ([Option<Eye>; 2], [Option<i32>; 2], i32) = match view.way {
            0 => (
                [Some((at - 5, 2, -1)), Some((at + 3, 2, 1))],
                [Some(at - 6), Some(at + 5)],
                at - 1,
            ),
            1 => (
                [Some((at - 1, 2, -1)), Some((at + 5, 1, 1))],
                [Some(at - 2), None],
                at + 3,
            ),
            7 => (
                [Some((at - 1, 2, 1)), Some((at - 6, 1, -1))],
                [Some(at + 1), None],
                at - 4,
            ),
            _ => {
                let at = side.round() as i32 + if left { 1 } else { -3 };
                let way = if left { -1 } else { 1 };
                let (blush, mouth) = if left {
                    (at + 2, at - 1)
                } else {
                    (at - 1, at + 2)
                };
                ([Some((at, 2, way)), None], [Some(blush), None], mouth)
            }
        };
        let row = top.round() as i32 - 1;
        let near = middle.2 + self.at.1;
        if view.by > 1 {
            let large = Large {
                by,
                top: top - 1.0,
                shift: if view.way % 4 == 2 {
                    0.0
                } else {
                    x - x.round()
                },
                colors: *colors,
                mien,
            };
            return large.put(picture, eyes, blush, mouth);
        }
        let mut put = |x: i32, y: i32, color: [u8; 3]| {
            let hidden = picture
                .index(x, y)
                .is_none_or(|at| picture.near[at] > near + HIDES);
            if !hidden {
                picture.put((x, y), color);
            }
        };
        for eye in eyes.into_iter().flatten() {
            small(&mut put, eye, row, mien, colors);
        }
        if !mien.angry {
            let red = blend(colors.skin, [226, 84, 92], 0.42);
            blush
                .into_iter()
                .flatten()
                .for_each(|x| put(x, row + 4, red));
        }
        if mien.mouth {
            put(mouth, row + 5, LIPS);
            if view.way == 0 {
                put(mouth + 1, row + 5, LIPS);
            }
        }
    }

    /// A beast's eyes: each that looks this way a dot, or shut.
    fn beastly(
        &self,
        picture: &mut Picture,
        seen: impl Fn(Place) -> Place,
        mien: Mien,
        colors: &Colors,
        view: View,
    ) {
        for &(at, out) in &self.beast {
            let (own, past) = (seen(at), seen(super::sheet::added(at, out)));
            if past.2 <= own.2 {
                continue;
            }
            let color = if mien.shut { colors.ink } else { colors.iris };
            let (x, y) = (own.0.floor() as i32, own.1.floor() as i32);
            let wide = if (past.0 - own.0).abs() > past.2 - own.2 {
                1
            } else {
                2
            };
            for (right, down) in
                (0..wide * view.by).flat_map(|x| (0..2 * view.by).map(move |y| (x, y)))
            {
                let (x, y) = (x + right, y + down);
                // Round, close up.
                let round = |at: i32, all: i32| ((at * 2 + 1 - all) as f32 / all as f32).powi(2);
                let corner = round(right, wide * view.by) + round(down, 2 * view.by) > 1.2;
                if view.by > 1 && corner {
                    continue;
                }
                let near = picture.index(x, y).map(|at| picture.near[at]);
                let shown = near.is_some_and(|near| near <= own.2 + HIDES * view.by as f32);
                if shown && (!mien.shut || down >= view.by) {
                    picture.put((x, y), color);
                }
            }
        }
    }

    /// One that lies: an eye shut, as a line along its face.
    fn asleep(picture: &mut Picture, front: Place, middle: Place, ink: [u8; 3], by: i32) {
        let along = (front.0 - middle.0, front.1 - middle.1);
        let long = along.0.hypot(along.1).max(1.0);
        for step in 0..2 * by {
            let share = 0.45 + step as f32 / long;
            let x = middle.0 + along.0 * share;
            let y = middle.1 + along.1 * share;
            picture.put((x.round() as i32, y.round() as i32), ink);
        }
    }
}

/// An eye of few pixels.
fn small(
    put: &mut dyn FnMut(i32, i32, [u8; 3]),
    (x, wide, side): Eye,
    y: i32,
    mien: Mien,
    colors: &Colors,
) {
    let ink = colors.ink;
    let (outer, inner) = if side < 0 {
        (x - 1, x + wide)
    } else {
        (x + wide, x - 1)
    };
    let mut row = |down: i32, first: [u8; 3], last: [u8; 3]| {
        put(x, y + down, first);
        if wide > 1 {
            put(x + 1, y + down, last);
        }
    };
    if mien.glad {
        row(1, ink, ink);
        put(x - 1, y + 2, ink);
        put(x + wide, y + 2, ink);
        return;
    }
    let bright = blend(colors.iris, [255, 240, 210], 0.5);
    if mien.shut {
        row(2, ink, ink);
    } else if mien.tired {
        row(1, ink, ink);
        row(2, colors.iris, colors.iris);
        let under = if side < 0 { x } else { x + wide - 1 };
        put(under, y + 3, blend(colors.skin, ink, 0.35));
    } else {
        row(0, ink, ink);
        row(1, if wide > 1 { WHITE } else { ink }, ink);
        row(2, colors.iris, colors.iris);
        row(3, bright, bright);
    }
    if mien.lashes {
        put(outer, y + 1, ink);
    }
    if mien.worried {
        let (high, low) = if side < 0 {
            (x + wide - 1, x)
        } else {
            (x, x + wide - 1)
        };
        put(high, y - 2, ink);
        put(low, y - 1, ink);
    }
    if mien.angry {
        put(outer, y - 1, ink);
        put(inner, y + 1, ink);
    }
}

/// A face close up, drawn as large as it is.
struct Large {
    by: f32,
    /// The row its eyes begin at, in art pixels, and how far its columns are off.
    top: f32,
    shift: f32,
    colors: Colors,
    mien: Mien,
}

impl Large {
    /// Fills what of a box is `within`, across and down by share of its half
    /// sizes.
    fn fill(
        picture: &mut Picture,
        (x, y): (f32, f32),
        (wide, high): (f32, f32),
        color: [u8; 3],
        within: impl Fn(f32, f32) -> bool,
    ) {
        let (left, right) = ((x - wide).floor() as i32, (x + wide).ceil() as i32);
        let (top, foot) = ((y - high).floor() as i32, (y + high).ceil() as i32);
        for (column, row) in (top..=foot).flat_map(|row| (left..=right).map(move |x| (x, row))) {
            let across = (column as f32 + 0.5 - x) / wide;
            let down = (row as f32 + 0.5 - y) / high;
            if across.abs() <= 1.0 && down.abs() <= 1.0 && within(across, down) {
                picture.put((column, row), color);
            }
        }
    }

    fn round(picture: &mut Picture, at: (f32, f32), size: (f32, f32), color: [u8; 3]) {
        Self::fill(picture, at, size, color, |x, y| x * x + y * y <= 1.0);
    }

    fn put(
        &self,
        picture: &mut Picture,
        eyes: [Option<Eye>; 2],
        blush: [Option<i32>; 2],
        mouth: i32,
    ) {
        let (by, ink, mien) = (self.by, self.colors.ink, self.mien);
        let across = |x: f32| (x + self.shift) * by;
        let red = blend(self.colors.skin, [226, 84, 92], 0.42);
        if !mien.angry {
            for x in blush.into_iter().flatten() {
                let at = (across(x as f32 + 0.5), (self.top + 4.9) * by);
                Self::round(picture, at, (by * 1.1, by * 0.5), red);
            }
        }
        if mien.mouth {
            let at = (across(mouth as f32 + 1.0), (self.top + 5.6) * by);
            let smile = |x: f32, y: f32| y > x * x - 0.9 && y < 0.6 - 0.9 * x * x;
            Self::fill(picture, at, (by * 0.95, by * 0.45), LIPS, smile);
        }
        let iris = self.colors.iris;
        for (x, wide, side) in eyes.into_iter().flatten() {
            let side = side as f32;
            let at = (across(x as f32 + wide as f32 / 2.0), (self.top + 2.0) * by);
            let (w, h) = (by * if wide > 1 { 1.3 } else { 0.85 }, by * 2.15);
            let arc = |y: f32, thick: f32| {
                move |x: f32, down: f32| {
                    let up = y - (1.0 - x * x).max(0.0).sqrt() * 0.62;
                    down > up - thick * (1.2 - x.abs()) && down < up + 0.08
                }
            };
            if mien.shut || mien.glad {
                let flip = if mien.glad { 1.0 } else { -1.0 };
                let line = |x: f32, y: f32| arc(0.45, 0.24)(x, y * flip);
                Self::fill(picture, at, (w * 1.15, h * 0.7), ink, line);
            } else {
                Self::round(picture, at, (w * 0.98, h * 0.95), WHITE);
                Self::round(picture, at, (w * 0.8, h * 0.9), iris);
                let low = (at.0, at.1 + h * 0.42);
                let bright = blend(iris, [255, 240, 210], 0.5);
                Self::round(picture, low, (w * 0.58, h * 0.42), bright);
                Self::round(picture, (at.0, at.1 - h * 0.04), (w * 0.42, h * 0.5), ink);
                let glint = (at.0 - w * 0.34, at.1 - h * 0.42);
                Self::round(picture, glint, (w * 0.3, h * 0.24), WHITE);
                let small = (at.0 + w * 0.34, at.1 + h * 0.42);
                Self::round(picture, small, (w * 0.15, h * 0.12), WHITE);
                if mien.tired {
                    let lid = |_: f32, y: f32| y < 0.0;
                    Self::fill(
                        picture,
                        (at.0, at.1 - h * 0.3),
                        (w, h * 0.65),
                        self.colors.skin,
                        lid,
                    );
                    Self::fill(
                        picture,
                        (at.0, at.1 - h * 0.28),
                        (w, h * 0.08),
                        ink,
                        |_, _| true,
                    );
                } else {
                    let high = (at.0, at.1 - h * 0.12);
                    Self::fill(picture, high, (w * 1.2, h * 1.15), ink, arc(-0.24, 0.16));
                }
                if mien.lashes {
                    let flick = (at.0 + side * w * 1.3, at.1 - h * 0.5);
                    let wing = |x: f32, y: f32| {
                        y < -x * side + 0.2 && y > -x * side - 0.9 && x * side < 0.8
                    };
                    Self::fill(picture, flick, (w * 0.42, h * 0.26), ink, wing);
                }
            }
            // A brow: level, or down to the nose, or up to it.
            let slant = match mien {
                _ if mien.angry => -0.75,
                _ if mien.worried => 0.6,
                _ => 0.12,
            };
            let down = if mien.angry { 0.95 } else { 1.5 };
            let thick = if mien.angry { 0.5 } else { 0.28 };
            let brow = |x: f32, y: f32| {
                let on = x * side * slant - (1.0 - x * x) * 0.25;
                (y - on).abs() < thick * (1.1 - (x * side).max(0.0) * 0.6)
            };
            let high = (at.0 + side * w * 0.1, at.1 - h * down);
            Self::fill(picture, high, (w * 1.3, by * 1.1), self.colors.brow, brow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sheet::seen;
    use super::*;

    const INK: [u8; 3] = [1, 2, 3];
    const IRIS: [u8; 3] = [20, 40, 220];
    const SKIN: [u8; 3] = [200, 160, 120];

    fn colors() -> Colors {
        Colors {
            iris: IRIS,
            skin: SKIN,
            brow: [90, 50, 20],
            ink: INK,
        }
    }

    /// A face put on a plain picture, `by` pixels to an art pixel.
    fn faced(face: &Face, looks: &[(&str, &str)], way: u8, by: i32, lies: bool) -> Picture {
        let side = 40 * by;
        let mut picture = Picture {
            side,
            pixels: vec![[200, 160, 120, 255]; (side * side) as usize],
            near: vec![-99.0; (side * side) as usize],
        };
        let looks = looks.iter().map(|(a, b)| ((*a).into(), (*b).into()));
        let scale = by as f32;
        let shown = |own: Place| {
            let at = super::super::sheet::added(face.at, own);
            let (x, y, near) = seen(at, way);
            ((x + 20.0) * scale, (y + 20.0) * scale, near * scale)
        };
        let view = View { way, lies, by };
        face.put(&mut picture, shown, &looks.collect(), &colors(), view);
        picture
    }

    fn face() -> Face {
        Face {
            at: (0.0, 6.0, 0.0),
            ..Face::default()
        }
    }

    fn count(picture: &Picture, color: [u8; 3]) -> usize {
        let is = |it: &&[u8; 4]| it[..3] == color;
        picture.pixels.iter().filter(is).count()
    }

    #[test]
    fn it_has_two_eyes_from_before_one_from_the_side_and_none_from_behind() {
        let eyes = |way| count(&faced(&face(), &[], way, 1, false), IRIS);
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7].map(eyes), [4, 3, 2, 0, 0, 0, 2, 3]);
        // What is nearer hides them.
        let mut picture = faced(&face(), &[("beard", "long")], 0, 1, false);
        assert_eq!(count(&picture, LIPS), 0, "a beard has no mouth in it");
        picture = faced(&face(), &[("beard", "long"), ("sex", "f")], 0, 1, false);
        assert_eq!(count(&picture, LIPS), 2);
        let hidden = Picture {
            near: vec![99.0; 1600],
            ..picture.clone()
        };
        let mut shown = hidden.clone();
        let seen = |_: Place| (20.0, 20.0, 0.0);
        let view = View {
            way: 0,
            lies: false,
            by: 1,
        };
        face().put(&mut shown, seen, &BTreeMap::new(), &colors(), view);
        assert_eq!(shown, hidden);
    }

    #[test]
    fn what_it_feels_is_in_its_eyes_small_and_large() {
        for by in [1, 4] {
            let plain = faced(&face(), &[], 0, by, false);
            let look = |looks: &[(&str, &str)]| faced(&face(), looks, 0, by, false);
            let ways = [
                look(&[("mood", "glad")]),
                look(&[("mood", "worried")]),
                look(&[("mood", "tired")]),
                look(&[("brows", "angry")]),
                look(&[("eyes", "shut")]),
                look(&[("sex", "f"), ("beard", "none")]),
            ];
            for (at, one) in ways.iter().enumerate() {
                assert_ne!(*one, plain, "{at} by {by}");
                assert!(ways[..at].iter().all(|other| other != one), "{at} by {by}");
            }
            // Shut, or shut with joy, they show no colour.
            assert!([0, 4].iter().all(|&at| count(&ways[at], IRIS) == 0));
            assert!(count(&plain, IRIS) > 0);
        }
        // Seen from the side it is large as well.
        assert!(count(&faced(&face(), &[], 2, 4, false), IRIS) > 4);
        assert!(count(&faced(&face(), &[], 7, 4, false), IRIS) > 4);
    }

    #[test]
    fn one_that_lies_has_an_eye_shut() {
        let lies = faced(&face(), &[], 2, 1, true);
        assert_eq!((count(&lies, IRIS), count(&lies, INK)), (0, 2));
    }

    #[test]
    fn a_beast_has_a_dot_for_an_eye_on_each_side_that_is_seen() {
        let beast = Face {
            beast: vec![
                ((3.0, 0.0, 0.0), (1.0, 0.3, 0.0)),
                ((-3.0, 0.0, 0.0), (-1.0, 0.3, 0.0)),
            ],
            ..face()
        };
        let eyes = |looks: &[(&str, &str)], way, by, color| {
            count(&faced(&beast, looks, way, by, false), color)
        };
        assert_eq!([0, 2, 4].map(|way| eyes(&[], way, 1, IRIS)), [4, 4, 0]);
        let shut = [("eyes", "shut")];
        assert_eq!((eyes(&shut, 2, 1, IRIS), eyes(&shut, 2, 1, INK)), (0, 2));
        let large = eyes(&[], 2, 4, IRIS);
        assert!(large > 30 && large < 64, "{large}: round");
    }
}
