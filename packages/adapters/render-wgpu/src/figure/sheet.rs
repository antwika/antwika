//! What creatures are made of (D-590): flat sheets, as if cut of paper, each with
//! one sharp fold at the most, laid over one another; and how each is seen from
//! one of eight sides.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_4, TAU};

/// A place or a size in a creature's own directions, in art pixels, of which a
/// tile has thirty-two: to its right, before it, and up.
pub type Place = (f32, f32, f32);

/// How far above the ground it is looked at from, in radians: low enough to
/// see a face under a brim.
const PITCH: f32 = 0.34;

/// Seen so, a creature is seen as in the isometric view (D-597): an eighth turned,
/// and from higher up. To be added to the way it faces.
pub const ISOMETRIC: u8 = 8;
/// How far above the ground that is, in radians: each way along the ground is as
/// long as the other, and as what is up.
pub const HIGHER: f32 = 0.615_479_7;

/// How far above the ground what faces `way` is looked at from.
fn pitch(way: u8) -> f32 {
    if way < ISOMETRIC { PITCH } else { HIGHER }
}

/// Where the light comes from: the left, before, and above, as it is seen.
const LIGHT: Place = (-0.283, 0.678, 0.678);
/// How bright a sheet is that looks at the sky, one that looks at the ground, and
/// what it has more of that looks into the light.
const SKY: f32 = 0.71;
const GROUND: f32 = 0.36;
const SUN: f32 = 0.567;

/// Every other leaf of a ring is a little farther out, so that none cuts through
/// the next.
const ASIDE: f32 = 0.18;

/// How a leaf is cut: how wide it is along its length, both by share of the whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Cut {
    /// Widest near where it begins, to a point.
    Leaf,
    /// Widest near its end, which is round.
    #[default]
    Petal,
    /// Widest where it begins, to a fine point: hair.
    Lock,
    /// Nearly as wide all along.
    Limb,
}

impl Cut {
    const fn edge(self) -> &'static [(f32, f32)] {
        match self {
            Self::Leaf => &[
                (0.0, 0.3),
                (0.1, 0.68),
                (0.25, 0.95),
                (0.4, 1.0),
                (0.56, 0.88),
                (0.72, 0.62),
                (0.87, 0.3),
                (1.0, 0.02),
            ],
            Self::Petal => &[
                (0.0, 0.42),
                (0.2, 0.66),
                (0.45, 0.88),
                (0.66, 1.0),
                (0.82, 0.92),
                (0.93, 0.62),
                (1.0, 0.12),
            ],
            Self::Lock => &[
                (0.0, 0.5),
                (0.15, 0.9),
                (0.32, 1.0),
                (0.5, 0.86),
                (0.68, 0.58),
                (0.84, 0.28),
                (1.0, 0.01),
            ],
            Self::Limb => &[
                (0.0, 0.62),
                (0.12, 0.92),
                (0.32, 1.0),
                (0.6, 0.84),
                (0.85, 0.7),
                (0.96, 0.5),
                (1.0, 0.2),
            ],
        }
    }
}

fn folded() -> f32 {
    0.35
}

fn flatter() -> f32 {
    0.3
}

fn deep() -> f32 {
    0.9
}

/// A sheet, or some that are alike.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Form {
    /// From one place to another, half so wide at its widest, looking `out`; its
    /// two halves bent back from the fold along its middle, by an angle each.
    Leaf {
        from: Place,
        to: Place,
        wide: f32,
        out: Place,
        #[serde(default)]
        cut: Cut,
        #[serde(default = "folded")]
        fold: f32,
    },
    /// Leaves hung round a place: so many, each from one ring to another, a ring
    /// its height and how far out it is; all round, or from one angle to another
    /// from straight ahead.
    Ring {
        #[serde(default)]
        at: Place,
        count: u8,
        from: (f32, f32),
        to: (f32, f32),
        wide: f32,
        #[serde(default)]
        cut: Cut,
        #[serde(default = "flatter")]
        fold: f32,
        #[serde(default)]
        arc: Option<(f32, f32)>,
        /// How deep the rings are, by how wide they are.
        #[serde(default = "deep")]
        deep: f32,
        /// How much farther down every other one reaches.
        #[serde(default)]
        wave: f32,
    },
    /// Round: its middle, half its sizes across and up, and the way it looks.
    Oval {
        at: Place,
        size: (f32, f32),
        out: Place,
    },
    /// By its corners, in order.
    Flat(Vec<Place>),
    /// As an artist has made it (D-593): its points, and each flat face by theirs;
    /// and its shape keys (D-595), each how far some of the points are moved in it.
    Mesh {
        points: Vec<Place>,
        faces: Vec<Vec<u16>>,
        #[serde(default)]
        keys: BTreeMap<String, Vec<(u16, Place)>>,
    },
}

pub(super) fn dot(a: Place, b: Place) -> f32 {
    a.0 * b.0 + a.1 * b.1 + a.2 * b.2
}

fn less(a: Place, b: Place) -> Place {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

pub(super) fn added(a: Place, b: Place) -> Place {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

pub(super) fn times(a: Place, by: f32) -> Place {
    (a.0 * by, a.1 * by, a.2 * by)
}

fn cross(a: Place, b: Place) -> Place {
    (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}

fn unit(a: Place) -> Place {
    times(a, 1.0 / dot(a, a).sqrt().max(1e-4))
}

/// Between two places, so far along.
pub(super) fn mixed(from: Place, to: Place, along: f32) -> Place {
    added(from, times(less(to, from), along))
}

/// Two ways across `along`, square to each other.
fn across(along: Place) -> (Place, Place) {
    let along = unit(along);
    let up = if along.1.abs() > 0.9 {
        (0.0, 0.0, 1.0)
    } else {
        (0.0, 1.0, 0.0)
    };
    let one = unit(cross(along, up));
    (one, cross(along, one))
}

impl Form {
    /// Every flat piece of it, with the number of the leaf it is of.
    pub(super) fn faces(&self, put: &mut dyn FnMut(Vec<Place>, usize)) {
        match *self {
            Self::Leaf {
                from,
                to,
                wide,
                out,
                cut,
                fold,
            } => {
                let long = less(to, from);
                let along = unit(long);
                let out = unit(less(out, times(along, dot(out, along))));
                let side = cross(along, out);
                let (back, wider) = (fold.sin() * wide, fold.cos() * wide);
                for side in [side, times(side, -1.0)] {
                    let edge = cut.edge().iter().map(|&(share, by)| {
                        let middle = added(from, times(long, share));
                        let aside = added(times(side, wider * by), times(out, -back * by));
                        added(middle, aside)
                    });
                    put([from].into_iter().chain(edge).chain([to]).collect(), 0);
                }
            }
            Self::Ring {
                at,
                count,
                from,
                to,
                wide,
                cut,
                fold,
                arc,
                deep,
                wave,
            } => {
                let (first, last) = arc.unwrap_or((0.0, TAU));
                for nth in 0..count {
                    let share = (f32::from(nth) + 0.5) / f32::from(count);
                    let (sin, cos) = (first + (last - first) * share).sin_cos();
                    let odd = f32::from(nth % 2);
                    let on = |(up, far): (f32, f32)| {
                        let far = far + odd * ASIDE;
                        added(at, (sin * far, cos * far * deep, up))
                    };
                    let leaf = Self::Leaf {
                        from: on(from),
                        to: on((to.0 - wave * odd, to.1)),
                        wide,
                        out: (sin, cos, 0.15),
                        cut,
                        fold,
                    };
                    leaf.faces(&mut |face, _| put(face, usize::from(nth)));
                }
            }
            Self::Oval { at, size, out } => {
                let (one, other) = across(out);
                // Up, or ahead if it lies, is the second.
                let up = |way: Place| way.2.abs() * 2.0 + way.1.abs();
                let (wide, high) = if up(other) < up(one) {
                    (other, one)
                } else {
                    (one, other)
                };
                let corner = |nth: u8| {
                    let (sin, cos) = (f32::from(nth) / 12.0 * TAU).sin_cos();
                    let to = added(times(wide, cos * size.0), times(high, sin * size.1));
                    added(at, to)
                };
                put((0..12).map(corner).collect(), 0);
            }
            Self::Flat(ref corners) => put(corners.clone(), 0),
            Self::Mesh {
                ref points,
                ref faces,
                ..
            } => {
                for face in faces {
                    let corners = face.iter().filter_map(|&at| points.get(usize::from(at)));
                    put(corners.copied().collect(), 0);
                }
            }
        }
    }

    /// It with each of its shape keys as much on as `much` says: none, if it has
    /// none that is.
    pub(super) fn posed(&self, much: &dyn Fn(&str) -> f32) -> Option<Self> {
        let Self::Mesh {
            points,
            faces,
            keys,
        } = self
        else {
            return None;
        };
        let on = keys.iter().map(|(name, moves)| (much(name), moves));
        let on: Vec<(f32, &Vec<(u16, Place)>)> = on.filter(|it| it.0 != 0.0).collect();
        if on.is_empty() {
            return None;
        }
        let mut points = points.clone();
        for (much, moves) in on {
            for &(at, by) in moves {
                if let Some(point) = points.get_mut(usize::from(at)) {
                    *point = added(*point, times(by, much));
                }
            }
        }
        Some(Self::Mesh {
            points,
            faces: faces.clone(),
            keys: BTreeMap::new(),
        })
    }

    /// An arm or a leg as leaves about it, from `from` to `to`, so thick at each
    /// end.
    pub(super) fn limb(from: Place, to: Place, thick: (f32, f32), cut: Cut) -> Vec<Self> {
        let (one, other) = across(less(to, from));
        let ways = [one, other, times(one, -1.0), times(other, -1.0)];
        let leaf = |out: Place| Self::Leaf {
            from: added(from, times(out, thick.0)),
            to: added(to, times(out, thick.1)),
            wide: thick.0.max(thick.1) * 1.25,
            out,
            cut,
            fold: folded(),
        };
        ways.map(leaf).to_vec()
    }
}

/// The eight ways to face, from toward the viewer round to its left, each as
/// how far east and how far south; and the same in the isometric view.
#[must_use]
pub fn faces(way: u8) -> (f32, f32) {
    let eighths = if way < ISOMETRIC { way } else { way + 7 };
    let turn = f32::from(eighths % 8) * FRAC_PI_4;
    (turn.sin(), turn.cos())
}

/// A way or a place of a creature that faces `way`, as the world has it: east,
/// south, and up.
fn turned(at: Place, way: u8) -> Place {
    let (east, south) = faces(way);
    (
        -south * at.0 + east * at.1,
        east * at.0 + south * at.1,
        at.2,
    )
}

/// Where a place in a creature that faces `way` is in the picture: across,
/// down, and how near the viewer.
#[must_use]
pub fn seen(at: Place, way: u8) -> Place {
    let (x, y, z) = turned(at, way);
    let (rise, fall) = pitch(way).sin_cos();
    (x, y * rise - z * fall, y * fall + z * rise)
}

/// `at` tipped forward by `angle` about the way across: what is up goes
/// forward.
#[must_use]
pub fn tipped(at: Place, angle: f32) -> Place {
    let (sin, cos) = angle.sin_cos();
    (at.0, at.1 * cos + at.2 * sin, at.2 * cos - at.1 * sin)
}

/// The way a flat piece looks, about: as long as it is large.
pub(super) fn square(corners: &[Place]) -> Place {
    let next = corners.iter().cycle().skip(1);
    let all = corners.iter().zip(next).map(|(&a, &b)| cross(a, b));
    all.fold((0.0, 0.0, 0.0), added)
}

/// How bright the flat piece `corners` of a creature that faces `way` is, on the
/// side of it that is seen.
pub(super) fn bright(corners: &[Place], way: u8) -> f32 {
    let (rise, fall) = pitch(way).sin_cos();
    let looks = turned(unit(square(corners)), way);
    let toward = looks.1 * fall + looks.2 * rise;
    let looks = times(looks, if toward < 0.0 { -1.0 } else { 1.0 });
    let sky = GROUND + (SKY - GROUND) * (looks.2 * 0.5 + 0.5);
    sky + SUN * dot(looks, LIGHT).max(0.0)
}

/// How near each place of the flat piece `corners`, as it is seen, is: how much
/// nearer a pixel to the right, and down, and at the corner; none, if it is seen
/// from its edge.
pub(super) fn slope(corners: &[Place]) -> Option<Place> {
    let looks = square(corners);
    let first = *corners.first()?;
    (looks.2.abs() > 1e-3).then(|| {
        let (right, down) = (-looks.0 / looks.2, -looks.1 / looks.2);
        (right, down, first.2 - right * first.0 - down * first.1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(form: &Form) -> Vec<(Vec<Place>, usize)> {
        let mut all = Vec::new();
        form.faces(&mut |corners, nth| all.push((corners, nth)));
        all
    }

    #[test]
    fn a_leaf_is_two_halves_bent_back_from_its_fold() {
        for cut in [Cut::Leaf, Cut::Petal, Cut::Lock, Cut::Limb] {
            let leaf = Form::Leaf {
                from: (0.0, 0.0, 0.0),
                to: (0.0, 0.0, 10.0),
                wide: 2.0,
                out: (0.0, 1.0, 0.0),
                cut,
                fold: 0.5,
            };
            let halves = parts(&leaf);
            assert_eq!(halves.len(), 2);
            let (one, other) = (&halves[0].0, &halves[1].0);
            let widest = |half: &[Place]| half.iter().map(|at| at.0).fold(0.0, f32::max);
            assert!((widest(one) + widest(other) - 2.0 * 0.5_f32.cos()).abs() < 1e-3);
            assert!(one.iter().chain(other).all(|at| at.1 <= 0.0));
            // Each half takes the light in its own way.
            assert!((bright(one, 0) - bright(other, 0)).abs() > 0.05);
        }
    }

    #[test]
    fn a_ring_is_leaves_all_round_or_on_an_arc() {
        let ring = |arc| Form::Ring {
            at: (0.0, 0.0, 3.0),
            count: 4,
            from: (4.0, 1.0),
            to: (0.0, 5.0),
            wide: 2.0,
            cut: Cut::Petal,
            fold: 0.0,
            arc,
            deep: 1.0,
            wave: 1.0,
        };
        let all = parts(&ring(None));
        assert_eq!(all.len(), 8);
        let ends = |nth: usize| *all[nth * 2].0.last().unwrap();
        // Every other reaches farther down, and a little farther out.
        assert!((ends(0).2 - 3.0).abs() < 1e-3 && (ends(1).2 - 2.0).abs() < 1e-3);
        assert!(ends(0).0 > 0.0 && ends(2).0 < 0.0);
        let ahead = parts(&ring(Some((-0.5, 0.5))));
        assert!(ahead.iter().all(|(half, _)| half.last().unwrap().1 > 0.0));
    }

    #[test]
    fn an_oval_looks_its_way_and_is_as_high_as_it_is_said_to_be() {
        let size = |out: Place| {
            let (corners, _) = &parts(&Form::Oval {
                at: (0.0, 0.0, 0.0),
                size: (2.0, 5.0),
                out,
            })[0];
            let most = |of: fn(&Place) -> f32| corners.iter().map(of).fold(0.0, f32::max);
            (most(|at| at.0), most(|at| at.1), most(|at| at.2))
        };
        let near = |a: Place, b: Place| {
            let far = less(a, b);
            dot(far, far) < 0.1
        };
        assert!(near(size((0.0, 1.0, 0.0)), (2.0, 0.0, 5.0)));
        assert!(near(size((1.0, 0.0, 0.0)), (0.0, 2.0, 5.0)));
        assert!(near(size((0.0, 0.0, 1.0)), (2.0, 5.0, 0.0)));
    }

    #[test]
    fn a_mesh_is_its_faces_by_the_points_it_has() {
        let mesh = Form::Mesh {
            points: vec![(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 0.0, 1.0)],
            faces: vec![vec![0, 1, 2], vec![2, 1, 9]],
            keys: [
                (
                    "up".to_string(),
                    vec![(2, (0.0, 0.0, 4.0)), (9, (1.0, 1.0, 1.0))],
                ),
                ("on".to_string(), vec![(2, (0.0, 2.0, 0.0))]),
            ]
            .into(),
        };
        let all = parts(&mesh);
        assert_eq!(all[0].0[2], (1.0, 0.0, 1.0));
        assert_eq!(
            (all.len(), all[1].0.len()),
            (2, 2),
            "none has no point nine"
        );
        // Its keys move what points they have, each as much as it is on.
        let much = |name: &str| if name == "up" { 0.5 } else { 1.0 };
        let moved = parts(&mesh.posed(&much).unwrap());
        assert_eq!(moved[0].0[1..], [(1.0, 0.0, 0.0), (1.0, 2.0, 3.0)]);
        assert_eq!(mesh.posed(&|_| 0.0), None);
        assert_eq!(Form::Flat(Vec::new()).posed(&|_| 1.0), None);
    }

    #[test]
    fn a_place_is_seen_where_it_is_from_each_side() {
        // Before it: nearer the viewer it faces, and farther from behind.
        let front = |way| seen((0.0, 10.0, 0.0), way);
        assert!(front(0).2 > 0.0 && front(4).2 < 0.0);
        assert!(front(2).0 > 9.0 && front(6).0 < -9.0);
        // In the isometric view what it has before it, and to a side, are both down
        // the picture, as far as each other, and up is up (D-597).
        let front = front(ISOMETRIC);
        let side = seen((10.0, 0.0, 0.0), ISOMETRIC);
        assert!(front.0 < -7.0 && (front.1 - 4.08).abs() < 0.01);
        assert!((side.0 - front.0).abs() < 0.01 && (side.1 + front.1).abs() < 0.01);
        assert!((seen((0.0, 0.0, 10.0), ISOMETRIC).1 + 8.165).abs() < 0.01);
        // Up is up, and tipped a quarter forward it is before.
        assert!(seen((0.0, 0.0, 10.0), 3).1 < -8.0);
        let fell = tipped((0.0, 0.0, 10.0), std::f32::consts::FRAC_PI_2);
        assert!((fell.1 - 10.0).abs() < 1e-3 && fell.2.abs() < 1e-3);
    }

    #[test]
    fn a_limb_is_leaves_about_it_and_a_sheet_from_its_edge_is_nothing() {
        let arm = Form::limb((0.0, 0.0, 0.0), (0.0, 8.0, 0.0), (1.0, 2.0), Cut::Limb);
        assert_eq!(arm.len(), 4);
        let leg = Form::limb((0.0, 0.0, 8.0), (0.0, 0.0, 0.0), (1.0, 1.0), Cut::Limb);
        assert_eq!(leg.iter().map(|leaf| parts(leaf).len()).sum::<usize>(), 8);
        let edge = [(0.0, 0.0, 0.0), (0.0, 4.0, 0.0), (0.0, 4.0, 4.0)];
        assert_eq!(slope(&edge), None);
        assert_eq!(slope(&[]), None);
        let level = [(0.0, 0.0, 3.0), (4.0, 0.0, 3.0), (4.0, 4.0, 3.0)];
        assert_eq!(slope(&level), Some((0.0, 0.0, 3.0)));
    }
}
