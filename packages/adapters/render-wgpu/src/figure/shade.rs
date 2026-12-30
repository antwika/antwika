//! A piece of a creature as a small picture (D-559): solid forms, seen from
//! one of eight sides, shaded in the five steps of a ramp and rimmed in ink;
//! and, for each of its pixels, how near the viewer it is.

use serde::Deserialize;

/// A place or a size in a creature's own directions, in art pixels, of which a
/// tile has thirty-two: to its right, before it, and up.
pub type Place = (f32, f32, f32);

/// Five colours, from shadow to highlight.
pub type Ramp = [[u8; 3]; 5];

/// How far above the ground it is looked at from, in radians: low enough to
/// see a face under a brim.
const PITCH: f32 = 0.5;

/// How near a form a point is on it.
const ON: f32 = 0.06;

/// A solid form.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Form {
    /// Round, or longer one way than another: its middle and its radii.
    Ball(Place, Place),
    /// From one place to another, so thick at the one and at the other.
    Rod(Place, Place, f32, f32),
    /// Its middle, half its sizes, and how round its edges are.
    Block(Place, Place, f32),
    /// What of a form is on the near side of each plane: the way it faces, and
    /// how far that way it is.
    Cut(Box<Form>, Vec<(Place, f32)>),
}

fn dot(a: Place, b: Place) -> f32 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

fn less(a: Place, b: Place) -> Place {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

fn length(a: Place) -> f32 {
    dot(a, a).sqrt()
}

impl Form {
    /// How far `at` is from the form: less than nothing, within it. Grown by
    /// `more` each way, if it is a block.
    fn away(&self, at: Place, more: Place) -> f32 {
        match self {
            Self::Ball(middle, size) => {
                let from = less(at, *middle);
                let unit = (from.0 / size.0, from.1 / size.1, from.2 / size.2);
                let far = length(unit);
                let slope = length((unit.0 / size.0, unit.1 / size.1, unit.2 / size.2));
                if slope < 1e-4 {
                    -size.0.min(size.1).min(size.2)
                } else {
                    far * (far - 1.0) / slope
                }
            }
            Self::Rod(from, to, thick, end) => {
                let (along, out) = (less(*to, *from), less(at, *from));
                let share = (dot(out, along) / dot(along, along).max(1e-4)).clamp(0.0, 1.0);
                let on = (along.0 * share, along.1 * share, along.2 * share);
                length(less(out, on)) - (thick + (end - thick) * share)
            }
            Self::Block(middle, size, round) => {
                let from = less(at, *middle);
                let past = (
                    from.0.abs() - size.0 - more.0 + round,
                    from.1.abs() - size.1 - more.1 + round,
                    from.2.abs() - size.2 - more.2 + round,
                );
                let out = (past.0.max(0.0), past.1.max(0.0), past.2.max(0.0));
                length(out) + past.0.max(past.1).max(past.2).min(0.0) - round
            }
            Self::Cut(form, planes) => planes
                .iter()
                .map(|&(way, far)| dot(at, way) - far)
                .fold(form.away(at, more), f32::max),
        }
    }
}

/// Where on a form's surface another colour or shade is: within `form`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Mark {
    pub form: Form,
    /// The ramp it is in; the solid's own, if empty; `clear`, an opening.
    #[serde(default)]
    pub ramp: String,
    /// How many steps lighter, or darker.
    #[serde(default)]
    pub step: i32,
    /// The one step it all has, whatever the light.
    #[serde(default)]
    pub flat: Option<i32>,
}

/// A form with its colours, and by how much it grows, a step of fullness.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Solid {
    pub form: Form,
    pub ramp: String,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub grows: Place,
}

/// What a solid's ramp is called when it shows nothing: an opening.
pub const CLEAR: &str = "clear";

/// A solid to be drawn: its ramps found, and how much it has grown.
pub struct Ready<'a> {
    pub solid: &'a Solid,
    pub ramp: Ramp,
    /// Each mark's: none, an opening.
    pub marks: Vec<Option<Ramp>>,
    pub more: Place,
}

/// A piece seen from one side, about its own middle: its pixels, clear where
/// there is nothing of it, and how near each is.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Its middle pixel, counted from its corner; it is square.
    pub half: i32,
    pub pixels: Vec<[u8; 4]>,
    pub near: Vec<f32>,
}

/// The eight ways to face, from toward the viewer round to its left, each as
/// how far east and how far south.
#[must_use]
pub fn faces(way: u8) -> (f32, f32) {
    let turn = f32::from(way % 8) * std::f32::consts::FRAC_PI_4;
    (turn.sin(), turn.cos())
}

/// Where a place in a creature that faces `way` is in the picture: across,
/// down, and how near the viewer.
#[must_use]
pub fn seen(at: Place, way: u8) -> (f32, f32, f32) {
    let (east, south) = faces(way);
    let (x, y) = (-south * at.0 + east * at.1, east * at.0 + south * at.1);
    let (rise, fall) = PITCH.sin_cos();
    (x, y * rise - at.2 * fall, y * fall + at.2 * rise)
}

/// `at` tipped forward by `angle` about the way across: what is up goes
/// forward.
#[must_use]
pub fn tipped(at: Place, angle: f32) -> Place {
    let (sin, cos) = angle.sin_cos();
    (at.0, at.1 * cos + at.2 * sin, at.2 * cos - at.1 * sin)
}

/// The five steps of light, by how squarely a face looks into it.
fn lit(light: f32) -> i32 {
    match light {
        l if l > 0.93 => 4,
        l if l > 0.74 => 3,
        l if l > 0.5 => 2,
        l if l > 0.27 => 1,
        _ => 0,
    }
}

/// `solids` seen by one they face `way` to, tipped by `angle`, `half` pixels
/// each way about their middle; rimmed in `ink`, if it is given.
#[must_use]
pub fn shade(
    solids: &[Ready<'_>],
    angle: f32,
    way: u8,
    half: i32,
    ink: Option<[u8; 3]>,
) -> Picture {
    let side = half * 2 + 1;
    let count = (side * side) as usize;
    let mut picture = Picture {
        half,
        pixels: vec![[0; 4]; count],
        near: vec![f32::MIN; count],
    };
    let (east, south) = faces(way);
    let (rise, fall) = PITCH.sin_cos();
    // From the world's directions to the creature's, and to the piece's own.
    let own =
        |x: f32, y: f32, z: f32| tipped((-south * x + east * y, east * x + south * y, z), -angle);
    let into = own(0.0, -fall, -rise);
    // The light, from above and the left, a little before what is looked at.
    let light = (-0.543, 0.368, 0.754);
    let light = own(light.0, light.1, light.2);
    let away = |at: Place| {
        solids
            .iter()
            .map(|ready| ready.solid.form.away(at, ready.more))
            .fold(f32::MAX, f32::min)
    };
    let mut there = vec![false; count];
    for (index, hit) in there.iter_mut().enumerate() {
        let index_ = index as i32;
        let (across, down) = ((index_ % side - half) as f32, (index_ / side - half) as f32);
        let start = own(across, down * rise + 60.0 * fall, 60.0 * rise - down * fall);
        let at = |far: f32| {
            (
                start.0 + into.0 * far,
                start.1 + into.1 * far,
                start.2 + into.2 * far,
            )
        };
        let mut far = 0.0;
        let mut found = false;
        for _ in 0..48 {
            let step = away(at(far));
            if step < ON {
                found = true;
                break;
            }
            far += step;
            if far > 120.0 {
                break;
            }
        }
        if !found {
            continue;
        }
        let place = at(far);
        let Some(color) = coloured(solids, place, light, &away) else {
            continue;
        };
        *hit = true;
        picture.pixels[index] = [color[0], color[1], color[2], 255];
        picture.near[index] = 60.0 - far;
    }
    if let Some(ink) = ink {
        rim(&mut picture, &there, ink);
    }
    picture
}

/// The colour at `place` on the nearest of `solids`; none, in an opening.
fn coloured(
    solids: &[Ready<'_>],
    place: Place,
    light: Place,
    away: &dyn Fn(Place) -> f32,
) -> Option<[u8; 3]> {
    let nearest = solids.iter().min_by(|a, b| {
        let of = |ready: &Ready<'_>| ready.solid.form.away(place, ready.more);
        of(a).total_cmp(&of(b))
    })?;
    // The way the surface looks: that in which it is left the quickest.
    let e = 0.35;
    let (x, y, z) = place;
    let slope = (
        away((x + e, y, z)) - away((x - e, y, z)),
        away((x, y + e, z)) - away((x, y - e, z)),
        away((x, y, z + e)) - away((x, y, z - e)),
    );
    let looks = dot(slope, light) / length(slope).max(1e-4);
    let (mut ramp, mut step) = (nearest.ramp, lit(looks * 0.5 + 0.5));
    // The first mark it is in.
    let marks = nearest.solid.marks.iter().zip(&nearest.marks);
    for (mark, own) in marks {
        if mark.form.away(place, (0.0, 0.0, 0.0)) < ON {
            ramp = (*own)?;
            step = mark.flat.unwrap_or(step + mark.step);
            break;
        }
    }
    Some(ramp[step.clamp(0, 4) as usize])
}

/// Ink round what of `picture` is `there`, a little behind what it rims.
fn rim(picture: &mut Picture, there: &[bool], ink: [u8; 3]) {
    let side = picture.half * 2 + 1;
    for index in 0..side * side {
        if there[index as usize] {
            continue;
        }
        let (x, y) = (index % side, index / side);
        let beside = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
        let beside = beside.into_iter().filter(|&(x, y)| {
            (0..side).contains(&x) && (0..side).contains(&y) && there[(y * side + x) as usize]
        });
        let nearest = beside
            .map(|(x, y)| picture.near[(y * side + x) as usize])
            .fold(f32::MIN, f32::max);
        if nearest > f32::MIN {
            picture.pixels[index as usize] = [ink[0], ink[1], ink[2], 255];
            picture.near[index as usize] = nearest - 0.4;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREYS: Ramp = [[10; 3], [60; 3], [110; 3], [160; 3], [210; 3]];
    const REDS: Ramp = [[200, 0, 0]; 5];

    fn solid(form: Form, marks: Vec<Mark>) -> Solid {
        Solid {
            form,
            ramp: "grey".into(),
            marks,
            grows: (0.0, 0.0, 0.0),
        }
    }

    fn drawn(solid: &Solid, marks: Vec<Option<Ramp>>, way: u8, ink: Option<[u8; 3]>) -> Picture {
        let ready = Ready {
            solid,
            ramp: GREYS,
            marks,
            more: (0.0, 0.0, 0.0),
        };
        shade(&[ready], 0.0, way, 10, ink)
    }

    fn at(picture: &Picture, x: i32, y: i32) -> [u8; 4] {
        let side = picture.half * 2 + 1;
        picture.pixels[((y + picture.half) * side + x + picture.half) as usize]
    }

    #[test]
    fn a_ball_is_round_lit_from_the_top_left_and_rimmed() {
        let ball = solid(Form::Ball((0.0, 0.0, 0.0), (6.0, 6.0, 6.0)), vec![]);
        let picture = drawn(&ball, vec![], 0, Some([1, 2, 3]));
        assert!(at(&picture, -3, -3)[0] > at(&picture, 3, 3)[0]);
        assert_eq!(at(&picture, 9, 9), [0; 4]);
        let inked = (0..=9).map(|x| at(&picture, x, 0)).find(|it| it[0] == 1);
        assert_eq!(inked, Some([1, 2, 3, 255]));
        // Its middle is nearer than its edge.
        let near = |x: i32| picture.near[(10 * 21 + 10 + x) as usize];
        assert!(near(0) > near(5) && near(5) > near(9));
    }

    #[test]
    fn a_mark_colours_what_is_in_it_and_an_opening_shows_nothing() {
        let front = Form::Ball((0.0, 6.0, 0.0), (3.0, 3.0, 3.0));
        let mark = |ramp: &str| Mark {
            form: front.clone(),
            ramp: ramp.into(),
            step: 0,
            flat: Some(4),
        };
        let ball = Form::Ball((0.0, 0.0, 0.0), (6.0, 6.0, 6.0));
        let red = solid(ball.clone(), vec![mark("red")]);
        // Seen from before, and not from behind.
        let picture = |way| drawn(&red, vec![Some(REDS)], way, None);
        let reds = |picture: &Picture| {
            let reds = picture.pixels.iter().filter(|it| **it == [200, 0, 0, 255]);
            reds.count()
        };
        assert!(reds(&picture(0)) > 8);
        assert_eq!(reds(&picture(4)), 0);
        // On its right, it is on the left of one who sees its face.
        assert!(reds(&picture(2)) > 0 && reds(&picture(6)) > 0);
        let open = solid(ball, vec![mark(CLEAR)]);
        let whole = drawn(&red, vec![Some(REDS)], 0, None);
        let holed = drawn(&open, vec![None], 0, None);
        let filled = |it: &Picture| it.pixels.iter().filter(|it| it[3] > 0).count();
        assert!(filled(&holed) < filled(&whole));
    }

    #[test]
    fn a_place_is_seen_where_it_is_from_each_side() {
        // Before it: nearer the viewer it faces, and farther from behind.
        let front = |way| seen((0.0, 10.0, 0.0), way);
        assert!(front(0).2 > 0.0 && front(4).2 < 0.0);
        assert!(front(2).0 > 9.0 && front(6).0 < -9.0);
        // Up is up, and tipped a quarter forward it is before.
        assert!(seen((0.0, 0.0, 10.0), 3).1 < -8.0);
        let fell = tipped((0.0, 0.0, 10.0), std::f32::consts::FRAC_PI_2);
        assert!((fell.1 - 10.0).abs() < 1e-3 && fell.2.abs() < 1e-3);
    }

    #[test]
    fn a_rod_a_block_and_what_is_cut_off_have_their_sizes() {
        let none = (0.0, 0.0, 0.0);
        let rod = Form::Rod((0.0, 0.0, 0.0), (10.0, 0.0, 0.0), 1.0, 3.0);
        assert!((rod.away((5.0, 0.0, 4.0), none) - 2.0).abs() < 1e-4);
        let block = Form::Block((0.0, 0.0, 0.0), (4.0, 2.0, 2.0), 0.5);
        assert!((block.away((6.0, 0.0, 0.0), none) - 2.0).abs() < 1e-4);
        assert!((block.away((6.0, 0.0, 0.0), (1.0, 0.0, 0.0)) - 1.0).abs() < 1e-4);
        assert!(block.away(none, none) < 0.0);
        let ball = Form::Ball(none, (5.0, 5.0, 5.0));
        assert!(ball.away(none, none) < 0.0);
        let half = Form::Cut(Box::new(ball), vec![((0.0, 0.0, 1.0), 0.0)]);
        assert!(half.away((0.0, 0.0, 3.0), none) > 0.0);
        assert!(half.away((0.0, 0.0, -3.0), none) < 0.0);
    }
}
