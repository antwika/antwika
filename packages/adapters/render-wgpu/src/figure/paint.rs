//! Creatures painted small (D-590): their sheets laid on a grid finer than the
//! picture; each pixel the colour most of it is of, in one of its few tones; no
//! pixel alone among others; and a line about it all that takes after what it is
//! about.

use super::sheet::{Place, slope};
use serde::Deserialize;

/// The places looked at across a pixel; and across one of a picture close up,
/// which are many.
const FINE: usize = 4;
const COARSE: usize = 2;
/// How much of a pixel is to be covered for it to be filled.
const LEAST: f32 = 0.45;
/// How much nearer what is beside a pixel is to be to shade it.
const SHADES: f32 = 1.36;
/// How bright a pixel is that is light, and one that is not dark.
const LIGHT: f32 = 1.02;
const DIM: f32 = 0.66;

/// A colour's four tones: deep, dark, its own, and light.
pub type Tones = [[u8; 3]; 4];

/// How what is of a colour is shaded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Shade {
    /// By the light.
    #[default]
    Lit,
    /// Not by the light: a face.
    Even,
    /// Dark at its ragged lower edge: a beard.
    Ragged,
}

/// What a flat piece is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub tones: Tones,
    /// The line about it, but below it.
    pub line: [u8; 3],
    pub shade: Shade,
    /// Whether it shines: as light as can be, and its pixels never another's.
    pub glows: bool,
}

pub(super) fn blend(from: [u8; 3], to: [u8; 3], by: f32) -> [u8; 3] {
    let mut mixed = from;
    for (own, to) in mixed.iter_mut().zip(to) {
        let (a, b) = (f32::from(*own), f32::from(to));
        *own = (a + (b - a) * by).round().clamp(0.0, 255.0) as u8;
    }
    mixed
}

/// Which of its tones what is so bright is in.
fn by_light(light: f32) -> u8 {
    match light {
        light if light > LIGHT => 3,
        light if light > DIM => 2,
        _ => 1,
    }
}

/// The four tones of a colour: its shadows cool, its lights warm.
#[must_use]
pub fn tones(base: [u8; 3]) -> Tones {
    let less = |by: [f32; 3]| {
        let mut all = base;
        let each = all.iter_mut().zip(by);
        each.for_each(|(own, by)| *own = (f32::from(*own) * by).round() as u8);
        all
    };
    let red = f32::from(base[0]) > f32::from(base[1]) * 2.2;
    let light = if red {
        blend(base, [255, 150, 110], 0.3)
    } else {
        blend(base, [255, 244, 214], 0.34)
    };
    [
        blend(less([0.41, 0.36, 0.446]), [40, 22, 58], 0.25),
        blend(less([0.66, 0.58, 0.72]), [70, 40, 90], 0.1),
        base,
        light,
    ]
}

#[derive(Clone, Copy, Debug)]
struct Dot {
    near: f32,
    light: f32,
    paint: u16,
}

/// Nothing.
const NONE: u16 = u16::MAX;

#[derive(Clone, Copy, Debug)]
struct Pixel {
    near: f32,
    light: f32,
    paint: u16,
    tone: u8,
}

fn pixel_of_none() -> Pixel {
    Pixel {
        near: f32::MIN,
        light: 0.0,
        paint: NONE,
        tone: 0,
    }
}

/// The fine grid, before it is a picture.
pub struct Canvas {
    side: usize,
    fine: usize,
    by: i32,
    dots: Vec<Dot>,
    paints: Vec<Paint>,
    /// The pixels anything is laid on: from, and to, across and down.
    from: (usize, usize),
    to: (usize, usize),
}

/// A picture: its pixels, clear where there is nothing, and how near each is.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub side: i32,
    pub pixels: Vec<[u8; 4]>,
    pub near: Vec<f32>,
}

impl Picture {
    pub(super) fn index(&self, x: i32, y: i32) -> Option<usize> {
        let within = (0..self.side).contains(&x) && (0..self.side).contains(&y);
        within.then(|| (y * self.side + x) as usize)
    }

    pub(super) fn put(&mut self, (x, y): (i32, i32), color: [u8; 3]) {
        if let Some(at) = self.index(x, y) {
            self.pixels[at] = [color[0], color[1], color[2], 255];
        }
    }
}

impl Canvas {
    /// One for a picture `side` art pixels each way, `by` pixels to each.
    #[must_use]
    pub fn new(side: i32, by: i32) -> Self {
        let side = (side * by).unsigned_abs() as usize;
        let fine = if by > 1 { COARSE } else { FINE };
        let none = Dot {
            near: f32::MIN,
            light: 0.0,
            paint: NONE,
        };
        Self {
            side,
            fine,
            by,
            dots: vec![none; side * side * fine * fine],
            paints: Vec::new(),
            from: (side, side),
            to: (0, 0),
        }
    }

    /// One for a picture that is looked at a place a pixel, its middle: for what is
    /// made to the pixel, as ground is (D-596).
    pub(super) fn exact(side: i32) -> Self {
        let mut own = Self::new(side, 1);
        own.dots.truncate(own.side * own.side);
        own.fine = 1;
        own
    }

    /// The picture of all laid on it as it is: each pixel the nearest there, in the
    /// tone the light gives it, and no line.
    pub(super) fn plain(&self) -> Picture {
        let all = self.gathered();
        let mut picture = Picture {
            side: self.side as i32,
            pixels: vec![[0; 4]; all.len()],
            near: all.iter().map(|it| it.near).collect(),
        };
        let filled = all.iter().enumerate().filter(|it| it.1.paint != NONE);
        for (at, pixel) in filled {
            let paint = &self.paints[usize::from(pixel.paint)];
            let tone = match paint.shade {
                Shade::Lit => by_light(pixel.light),
                _ => 2,
            };
            let [a, b, c] = paint.tones[usize::from(tone)];
            picture.pixels[at] = [a, b, c, 255];
        }
        picture
    }

    /// The number of `paint`, one more if there was none like it.
    fn paint(&mut self, paint: Paint) -> u16 {
        let found = self.paints.iter().position(|own| *own == paint);
        let at = found.unwrap_or_else(|| {
            self.paints.push(paint);
            self.paints.len() - 1
        });
        u16::try_from(at).unwrap_or(0)
    }

    /// Lays the flat piece `corners` on it, each across, down, and how near it
    /// is: shown wherever nothing nearer is.
    pub fn lay(&mut self, corners: &[Place], light: f32, paint: Paint) {
        let Some((right, down, first)) = slope(corners) else {
            return;
        };
        let paint = self.paint(paint);
        let (fine, wide) = (self.fine as f32, self.side * self.fine);
        let edges = corners.iter().zip(corners.iter().cycle().skip(1));
        let edges: Vec<(Place, Place)> = edges.map(|(a, b)| (*a, *b)).collect();
        let highs = corners.iter().map(|at| at.1);
        let top = highs.clone().fold(f32::MAX, f32::min);
        let foot = highs.fold(f32::MIN, f32::max);
        let wides = corners.iter().map(|at| at.0);
        let left = wides.clone().fold(f32::MAX, f32::min);
        let right_most = wides.fold(f32::MIN, f32::max);
        let within = |at: f32| (at.max(0.0) as usize).min(self.side);
        let from = (within(left.floor()), within(top.floor()));
        let to = (within(right_most.ceil()), within(foot.ceil()));
        self.from = (self.from.0.min(from.0), self.from.1.min(from.1));
        self.to = (self.to.0.max(to.0), self.to.1.max(to.1));
        let first_row = (top * fine).floor().max(0.0) as usize;
        let last_row = ((foot * fine).ceil().max(0.0) as usize).min(wide);
        let mut cuts: Vec<f32> = Vec::with_capacity(4);
        for row in first_row..last_row {
            let y = (row as f32 + 0.5) / fine;
            cuts.clear();
            cuts.extend(edges.iter().filter_map(|(a, b)| {
                let over = (a.1 <= y) != (b.1 <= y);
                over.then(|| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
            }));
            cuts.sort_by(f32::total_cmp);
            for span in cuts.as_chunks::<2>().0 {
                let from = (span[0] * fine - 0.5).ceil().max(0.0) as usize;
                let to = ((span[1] * fine - 0.5).ceil().max(0.0) as usize).min(wide);
                for column in from..to {
                    let x = (column as f32 + 0.5) / fine;
                    let near = first + right * x + down * y;
                    let dot = &mut self.dots[row * wide + column];
                    if near > dot.near {
                        *dot = Dot { near, light, paint };
                    }
                }
            }
        }
    }

    /// The pixels anything is laid on, and no others.
    fn laid(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let (from, to) = (self.from, self.to);
        (from.1..to.1).flat_map(move |y| (from.0..to.0).map(move |x| (x, y)))
    }

    /// What most of each pixel is.
    fn gathered(&self) -> Vec<Pixel> {
        let (fine, wide) = (self.fine, self.side * self.fine);
        let mut found: Vec<(u16, f32, f32, f32)> = Vec::with_capacity(8);
        let mut pixel = |at: usize| {
            let (x, y) = (at % self.side, at / self.side);
            found.clear();
            let mut all = 0;
            for row in 0..fine {
                let from = (y * fine + row) * wide + x * fine;
                for dot in &self.dots[from..from + fine] {
                    if dot.paint == NONE {
                        continue;
                    }
                    all += 1;
                    // What shines counts for more.
                    let glows = self.paints[usize::from(dot.paint)].glows;
                    let by = if glows { 1.6 } else { 1.0 };
                    let own = match found.iter().position(|it| it.0 == dot.paint) {
                        Some(own) => own,
                        None => {
                            found.push((dot.paint, 0.0, 0.0, 0.0));
                            found.len() - 1
                        }
                    };
                    let own = &mut found[own];
                    own.1 += by;
                    own.2 += dot.light * by;
                    own.3 += dot.near * by;
                }
            }
            let most = found.iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let most = most.filter(|_| all as f32 > LEAST * (fine * fine) as f32);
            most.map_or(pixel_of_none(), |&(paint, count, light, near)| Pixel {
                near: near / count,
                light: light / count,
                paint,
                tone: 2,
            })
        };
        let none = pixel_of_none();
        let mut all = vec![none; self.side * self.side];
        for (x, y) in self.laid() {
            all[y * self.side + x] = pixel(y * self.side + x);
        }
        all
    }

    /// The picture of all laid on it, its line in `ink`.
    #[must_use]
    pub fn painted(&self, ink: [u8; 3]) -> Picture {
        let by = self.by;
        let mut all = self.gathered();
        let side = self.side as i32;
        let at = |all: &[Pixel], x: i32, y: i32| {
            let within = (0..side).contains(&x) && (0..side).contains(&y);
            let pixel = within.then(|| all[(y * side + x) as usize]);
            pixel.filter(|pixel| pixel.paint != NONE)
        };
        let beside = |all: &[Pixel], x: i32, y: i32| {
            [(0, -1), (-1, 0), (1, 0), (0, 1)].map(|(dx, dy)| at(all, x + dx, y + dy))
        };
        let each = |all: &[Pixel]| {
            let places = self.laid().map(|(x, y)| (x as i32, y as i32));
            let there = places.filter_map(|(x, y)| Some(((x, y), at(all, x, y)?)));
            there.collect::<Vec<((i32, i32), Pixel)>>()
        };
        // None alone in its colour.
        for _ in 0..2 {
            let mut fixed = Vec::new();
            for ((x, y), own) in each(&all) {
                let near = beside(&all, x, y);
                let near: Vec<Pixel> = near.into_iter().flatten().collect();
                let alone = near.len() > 2 && near.iter().all(|it| it.paint != own.paint);
                if alone && !self.paints[usize::from(own.paint)].glows {
                    let of = |it: &&Pixel| near.iter().filter(|a| a.paint == it.paint).count();
                    fixed.extend(near.iter().rev().max_by_key(of).map(|it| ((x, y), *it)));
                }
            }
            for ((x, y), pixel) in fixed {
                all[(y * side + x) as usize] = pixel;
            }
        }
        // Its tone: by the light, one down beside what is nearer.
        let toned = each(&all).into_iter().map(|((x, y), own)| {
            let paint = &self.paints[usize::from(own.paint)];
            let lit = own.light + if paint.glows { 0.4 } else { 0.0 };
            let by_light = by_light(lit);
            let same =
                |down: i32| at(&all, x, y + down * by).is_some_and(|it| it.paint == own.paint);
            let column = x / by;
            let tone = match paint.shade {
                Shade::Lit => by_light,
                Shade::Even => 2,
                Shade::Ragged if !same(1) || (!same(2) && column % 2 == 1) => 1,
                Shade::Ragged if same(-1) && by_light == 3 && column % 3 == 0 => 3,
                Shade::Ragged => 2,
            };
            let over = own.near + SHADES * by as f32;
            let under = beside(&all, x, y).into_iter().flatten();
            let under = under.filter(|it| it.paint != own.paint && it.near > over);
            // And it lies on what is a little below it.
            let casts = |up: i32| {
                let over_it = at(&all, x, y - up);
                over_it.is_some_and(|it| it.paint != own.paint && it.near > over)
            };
            let shaded =
                under.count() > 0 || (paint.shade != Shade::Even && (casts(2 * by) || casts(by)));
            ((x, y), tone - u8::from(shaded))
        });
        for ((x, y), tone) in toned.collect::<Vec<((i32, i32), u8)>>() {
            all[(y * side + x) as usize].tone = tone;
        }
        // Nor alone in its tone.
        for _ in 0..2 {
            let mut fixed = Vec::new();
            for ((x, y), own) in each(&all) {
                let near = beside(&all, x, y).into_iter().flatten();
                let near = near.filter(|it| it.paint == own.paint).map(|it| it.tone);
                let near: Vec<u8> = near.collect();
                if near.len() > 1 && near.iter().all(|it| *it != own.tone) {
                    let of = |it: &&u8| near.iter().filter(|a| a == it).count();
                    fixed.extend(near.iter().rev().max_by_key(of).map(|it| ((x, y), *it)));
                }
            }
            for ((x, y), tone) in fixed {
                all[(y * side + x) as usize].tone = tone;
            }
        }
        let mut picture = Picture {
            side,
            pixels: vec![[0; 4]; all.len()],
            near: all.iter().map(|it| it.near).collect(),
        };
        for index in 0..side * side {
            let (x, y) = (index % side, index / side);
            if let Some(own) = at(&all, x, y) {
                let tones = self.paints[usize::from(own.paint)].tones;
                picture.put((x, y), tones[usize::from(own.tone)]);
                continue;
            }
            // The line: ink below it, and else of what it is about.
            let [up, left, right, down] = beside(&all, x, y);
            if let Some(of) = down.or(left).or(right) {
                picture.put((x, y), self.paints[usize::from(of.paint)].line);
                picture.near[index as usize] = of.near - 0.4;
            } else if let Some(of) = up {
                picture.put((x, y), ink);
                picture.near[index as usize] = of.near - 0.4;
            }
        }
        picture
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [1, 2, 3];

    fn paint(color: [u8; 3], shade: Shade) -> Paint {
        Paint {
            tones: tones(color),
            line: blend(tones(color)[0], INK, 0.5),
            shade,
            glows: false,
        }
    }

    /// A box from one corner to another, all as near.
    fn square((left, top): (f32, f32), (right, foot): (f32, f32), near: f32) -> [Place; 4] {
        [
            (left, top, near),
            (right, top, near),
            (right, foot, near),
            (left, foot, near),
        ]
    }

    fn at(picture: &Picture, x: i32, y: i32) -> [u8; 4] {
        picture.pixels[picture.index(x, y).unwrap()]
    }

    fn whole(color: [u8; 3]) -> [u8; 4] {
        [color[0], color[1], color[2], 255]
    }

    #[test]
    fn a_colour_has_cool_shadows_and_a_warm_light() {
        let [deep, dark, own, light] = tones([100, 140, 180]);
        assert_eq!(own, [100, 140, 180]);
        let sum = |it: [u8; 3]| it.iter().map(|it| u32::from(*it)).sum::<u32>();
        assert!(sum(deep) < sum(dark) && sum(dark) < sum(own) && sum(own) < sum(light));
        // A red's light is red, not pale.
        let red = tones([200, 50, 50])[3];
        assert!(red[1] < 110, "{red:?}");
    }

    #[test]
    fn the_nearest_is_shown_with_a_line_about_it_that_is_of_it_but_below() {
        let mut canvas = Canvas::new(16, 1);
        let (red, blue) = ([200, 50, 50], [50, 50, 200]);
        canvas.lay(
            &square((4.0, 4.0), (12.0, 12.0), 0.0),
            0.8,
            paint(red, Shade::Lit),
        );
        canvas.lay(
            &square((6.0, 6.0), (10.0, 10.0), 5.0),
            0.8,
            paint(blue, Shade::Lit),
        );
        // Farther away than what is there, and seen from its edge: neither shown.
        canvas.lay(
            &square((4.0, 4.0), (12.0, 12.0), -5.0),
            0.8,
            paint(blue, Shade::Lit),
        );
        let edge = [(5.0, 5.0, 9.0), (9.0, 5.0, 9.0), (5.0, 5.0, 1.0)];
        canvas.lay(&edge, 0.8, paint(blue, Shade::Lit));
        let mut picture = canvas.painted(INK);
        // What is past its edge is not put on it.
        let before = picture.clone();
        picture.put((-1, 3), red);
        assert_eq!(picture, before);
        assert_eq!(at(&picture, 8, 8), whole(blue));
        assert_eq!(at(&picture, 4, 4), whole(red));
        // Beside what is nearer it is a tone down.
        assert_eq!(at(&picture, 5, 8), whole(tones(red)[1]));
        let line = blend(tones(red)[0], INK, 0.5);
        assert_eq!(at(&picture, 3, 8), whole(line));
        assert_eq!(at(&picture, 8, 3), whole(line));
        assert_eq!(at(&picture, 8, 12), whole(INK));
        assert_eq!([at(&picture, 1, 1), at(&picture, 3, 3)], [[0; 4]; 2]);
        assert!(picture.near[picture.index(3, 8).unwrap()] < 0.0);
        assert_eq!(picture.index(-1, 3), None);
    }

    #[test]
    fn its_tone_is_by_the_light_or_all_one_or_dark_at_a_ragged_edge() {
        let drawn = |shade: Shade, light: f32, glows: bool| {
            let mut canvas = Canvas::new(16, 1);
            let paint = Paint {
                glows,
                ..paint([150, 150, 90], shade)
            };
            canvas.lay(&square((3.0, 3.0), (13.0, 13.0), 0.0), light, paint);
            canvas.painted(INK)
        };
        let all = tones([150, 150, 90]);
        let middle = |shade, light, glows| at(&drawn(shade, light, glows), 8, 8);
        assert_eq!(middle(Shade::Lit, 0.5, false), whole(all[1]));
        assert_eq!(middle(Shade::Lit, 0.8, false), whole(all[2]));
        assert_eq!(middle(Shade::Lit, 1.1, false), whole(all[3]));
        assert_eq!(middle(Shade::Lit, 0.8, true), whole(all[3]));
        assert_eq!(middle(Shade::Even, 0.5, false), whole(all[2]));
        let ragged = drawn(Shade::Ragged, 1.1, false);
        assert_eq!(at(&ragged, 8, 12), whole(all[1]));
        assert_eq!(
            [7, 8].map(|x| at(&ragged, x, 11)),
            [whole(all[1]), whole(all[2])]
        );
    }

    #[test]
    fn what_is_nearer_casts_a_shadow_two_pixels_down_but_on_a_face() {
        let drawn = |shade: Shade| {
            let mut canvas = Canvas::new(16, 1);
            let (red, blue) = ([200, 50, 50], [50, 50, 200]);
            let under = square((3.0, 3.0), (13.0, 13.0), 0.0);
            canvas.lay(&under, 0.8, paint(red, shade));
            let over = square((3.0, 3.0), (13.0, 6.0), 5.0);
            canvas.lay(&over, 0.8, paint(blue, Shade::Lit));
            let picture = canvas.painted(INK);
            [6, 7, 8].map(|y| at(&picture, 8, y))
        };
        let [_, dark, own, _] = tones([200, 50, 50]).map(whole);
        assert_eq!(drawn(Shade::Lit), [dark, dark, own]);
        assert_eq!(drawn(Shade::Even), [dark, own, own]);
    }

    #[test]
    fn no_pixel_is_alone_but_one_that_shines() {
        let drawn = |glows: bool| {
            let mut canvas = Canvas::new(16, 1);
            let (red, blue) = ([200, 50, 50], [50, 50, 200]);
            canvas.lay(
                &square((3.0, 3.0), (13.0, 13.0), 0.0),
                0.8,
                paint(red, Shade::Lit),
            );
            let paint = Paint {
                glows,
                ..paint(blue, Shade::Lit)
            };
            canvas.lay(&square((8.0, 8.0), (9.0, 9.0), 0.5), 0.8, paint);
            // And one of its own colour, in the dark.
            canvas.lay(
                &square((5.0, 5.0), (6.0, 6.0), 0.5),
                0.4,
                self::paint(red, Shade::Lit),
            );
            canvas.painted(INK)
        };
        assert_eq!(at(&drawn(false), 8, 8), whole([200, 50, 50]));
        assert_eq!(at(&drawn(true), 8, 8), whole(tones([50, 50, 200])[3]));
        assert_eq!(at(&drawn(false), 5, 5), whole([200, 50, 50]));
    }
}
