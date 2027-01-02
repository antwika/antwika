//! What the pictures are made of (D-618): a slab of the same rock the colony is dug in,
//! under a beam of its wood, somebody small and round looking over its edge, bars that
//! are alive, and frames of brass.

use super::{BAD, eased_in, popped};
use crate::vary::mixed;
use antwika_gui::Rect;
use antwika_render_wgpu::overlay::{Overlay, Tie};

/// What is fond, as wool by a lamp; not the green of what is good (D-676).
pub(super) const FOND: [u8; 4] = [238, 158, 104, 255];
pub(super) const GOLD: [u8; 4] = [226, 178, 88, 255];
/// What is behind a thing in a box, and what a bar is not yet.
pub(super) const BOX: [u8; 4] = [32, 27, 41, 255];
pub(super) const DIM: [u8; 4] = [29, 25, 37, 255];
/// A faint line, or what a bar runs in.
pub(super) const TRACE: [u8; 4] = [18, 14, 26, 120];
pub(super) const EDGE: [u8; 4] = [20, 16, 27, 255];
/// The slab, where the light falls on it, and where it does not.
const SLAB: [u8; 4] = [51, 44, 63, 250];
const LIT: [u8; 4] = [86, 76, 102, 255];
const SHADED: [u8; 4] = [36, 31, 46, 255];
/// The beam along its head: its wood, its grain and its edge in the light.
const BEAM: [u8; 4] = [104, 70, 46, 255];
const GRAIN: [u8; 4] = [82, 53, 36, 255];
const SUNNY: [u8; 4] = [142, 100, 64, 255];
const BRASS: [u8; 4] = [188, 146, 72, 255];
const WHITE: [u8; 4] = [238, 232, 216, 255];
/// What is dark in an eye, and a mouth.
const PUPIL: [u8; 4] = [24, 18, 30, 255];
/// Behind faces, one colour for each, as of cloth in the dark.
const CLOTHS: [[u8; 4]; 5] = [
    [58, 84, 98, 255],
    [104, 72, 56, 255],
    [70, 88, 60, 255],
    [88, 62, 92, 255],
    [104, 88, 52, 255],
];

/// Somebody small and round, its eyes open and shut: `o` its edge, `c` what it is of,
/// `w` the white of an eye, `p` what it looks with, `m` its mouth, `r` its cheeks.
const WHO: [&str; 9] = [
    "....oo.......",
    "...oooooo....",
    "..occcccco...",
    ".occhcccccco.",
    ".ocwwcccwwco.",
    "occwpcccwpcco",
    "occcccmccccco",
    "ocrrcmmmcrrco",
    "occcccccccccc",
];

/// A stone over a grave, and what is on it.
const STONE: &[&str] = &[
    "...kkkkkkkkk...",
    "..kllllllllsk..",
    ".klsssssssssdk.",
    ".ksrrssrsrrsdk.",
    ".ksrsrsrsrsrdk.",
    ".ksrrssrsrrsdk.",
    ".ksrsrsrsrssdk.",
    ".kssssssssssdk.",
    ".ksssssssssddk.",
    ".kssssssssdddk.",
    "gkmmgmmmmmgmmkg",
    "kmmmmmmgmmmmmmk",
    ".kkkkkkkkkkkkk.",
];

/// A box with its corners cut, as many `cut` as that.
pub(super) fn rounded(
    overlay: &mut Overlay,
    (x, y): (f32, f32),
    (w, h): (f32, f32),
    cut: f32,
    ink: [u8; 4],
) {
    let cut = cut.min(w / 2.0).min(h / 2.0).max(0.0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // No pixel twice, or what is faint would show its seams.
    overlay.fill((x + cut, y), (w - cut * 2.0, cut), ink);
    overlay.fill((x, y + cut), (w, h - cut * 2.0), ink);
    overlay.fill((x + cut, y + h - cut), (w - cut * 2.0, cut), ink);
}

/// Two eyes that look about and blink, and a mouth, glad or not: their middle at `at`,
/// each so many pixels a dot.
fn eyes(overlay: &mut Overlay, at: (f32, f32), dot: f32, glad: bool, age: f32) {
    let blinks = (age * 0.37 + at.1 * 0.013).fract() > 0.95;
    let looks = (age * 1.3 + at.1 * 0.05).sin().round() * 0.5;
    for side in [-1.0, 1.0] {
        let x = at.0 + side * 2.0 * dot - dot * 1.2;
        if blinks {
            overlay.fill((x, at.1 - dot * 0.3), (dot * 2.4, dot * 0.7), PUPIL);
            continue;
        }
        overlay.fill((x, at.1 - dot * 1.4), (dot * 2.4, dot * 2.6), WHITE);
        let pupil = (x + (0.65 + looks) * dot, at.1 - dot * 0.7);
        overlay.fill(pupil, (dot * 1.2, dot * 1.5), PUPIL);
    }
    let mouth = at.1 + dot * 1.9;
    overlay.fill((at.0 - dot, mouth), (dot * 2.0, dot * 0.7), PUPIL);
    let ends = if glad { -0.6 } else { 0.6 };
    for side in [-1.5, 0.9] {
        let corner = (at.0 + side * dot, mouth + ends * dot);
        overlay.fill(corner, (dot * 0.7, dot * 0.7), PUPIL);
    }
}

/// A bar that is alive: round, lit along its back, with a face where it ends, if it is
/// large enough for one.
pub(super) fn bar(
    overlay: &mut Overlay,
    at: (f32, f32),
    (long, high): (f32, f32),
    ink: [u8; 4],
    (k, age): (f32, f32),
) {
    let cut = (high * 0.22).min(2.5 * k);
    // As lit by a lamp, not by the sun.
    let [r, g, b] = [ink[0], ink[1], ink[2]].map(|tone| tone / 8 * 7);
    rounded(overlay, at, (long, high), cut, [r, g, b, ink[3]]);
    if long > high && high > 3.0 * k {
        let lit = (long - cut * 4.0).max(0.0);
        let shine = [255, 240, 210, 60];
        overlay.fill((at.0 + cut * 2.0, at.1 + cut), (lit, high * 0.16), shine);
    }
    if long > high * 1.6 && high >= 8.0 * k {
        // It breathes.
        let up = (age * 5.0 + at.1).sin() * 0.3 * k;
        let middle = (at.0 + long - high * 0.62, at.1 + high * 0.44 + up);
        eyes(overlay, middle, high / 9.5, ink != BAD, age);
    }
}

/// Behind a face, `side` across from `corner`: a frame of brass, nailed to the slab, and
/// a cloth of its own colour by `who`.
pub(super) fn framed(overlay: &mut Overlay, corner: (f32, f32), side: f32, k: f32, who: u32) {
    let grown = |by: f32| {
        let at = (corner.0 - by, corner.1 - by);
        (at, (side + by * 2.0, side + by * 2.0))
    };
    let (at, size) = grown(2.8 * k);
    rounded(overlay, at, size, 1.5 * k, EDGE);
    let (at, size) = grown(1.8 * k);
    rounded(overlay, at, size, k, BRASS);
    // Darker to the south and the east, from where no light comes.
    let low = [124, 90, 46, 255];
    overlay.fill((at.0 + k, at.1 + size.1 - k), (size.0 - 2.0 * k, k), low);
    overlay.fill((at.0 + size.0 - k, at.1 + k), (k, size.1 - 2.0 * k), low);
    overlay.fill(
        corner,
        (side, side),
        CLOTHS[mixed(who) as usize % CLOTHS.len()],
    );
    let shade = [14, 10, 20, 90];
    overlay.fill(corner, (side, 1.5 * k), shade);
}

/// Whoever is small and round, its foot in the middle at `at`, `dot` a pixel of it, in
/// `tint`.
pub(super) fn somebody(
    overlay: &mut Overlay,
    at: (f32, f32),
    dot: f32,
    [r, g, b]: [u8; 3],
    age: f32,
) {
    let blinks = (age * 0.41).fract() > 0.94;
    // In the half light, but for where it shines.
    let [dr, dg, db] = [r, g, b].map(|tone| tone / 4 * 3);
    let tinted = [dr, dg, db, 255];
    let looks = (age * 0.9).sin() > 0.0;
    let left = at.0 - WHO[0].len() as f32 * dot / 2.0;
    let top = at.1 - WHO.len() as f32 * dot;
    for (row, letters) in WHO.iter().enumerate() {
        for (column, letter) in letters.chars().enumerate() {
            let ink = match letter {
                '.' => continue,
                'o' => EDGE,
                'h' => [r, g, b, 255],
                'w' | 'p' if blinks => [r / 2, g / 2, b / 2, 255],
                // It looks the one way, and the other.
                'w' if looks || row == 4 => WHITE,
                'p' if !looks => WHITE,
                'w' | 'p' => PUPIL,
                'm' => [122, 40, 52, 255],
                'r' => [206, 104, 104, 255],
                _ => tinted,
            };
            let place = (left + column as f32 * dot, top + row as f32 * dot);
            overlay.fill(place, (dot, dot), ink);
        }
    }
}

/// The slab all of a picture is on, under a beam `head` high for its heading, with a band
/// of `tint` along it.
pub(super) fn slab(overlay: &mut Overlay, area: Rect, k: f32, age: f32, head: f32, tint: [u8; 3]) {
    let [r, g, b] = tint;
    // Somebody looks over its edge, and goes, and comes again.
    let peeks = ((age - 0.9) / 5.5).rem_euclid(1.0);
    if age > 0.9 && peeks < 0.72 {
        let up = (peeks / 0.07).min((0.72 - peeks) / 0.07).clamp(0.0, 1.0);
        let bob = (age * 4.0).sin() * 0.6 * k;
        let foot = area.y + 10.0 * k * (1.0 - up) - 2.0 * k + bob * up;
        let at = (area.x + area.w * 0.82, foot + 1.5 * k);
        somebody(overlay, at, 1.25 * k, tint, age);
    }
    let (corner, size) = ((area.x, area.y), (area.w, area.h));
    let round = 4.0 * k;
    let shade = (corner.0 + 3.0 * k, corner.1 + 3.0 * k);
    rounded(overlay, shade, size, round, [6, 4, 10, 130]);
    rounded(overlay, corner, size, round, EDGE);
    let within = |by: f32| {
        let at = (corner.0 + by, corner.1 + by);
        (at, (size.0 - by * 2.0, size.1 - by * 2.0))
    };
    let (at, inner) = within(1.5 * k);
    rounded(overlay, at, inner, round - k, SHADED);
    overlay.fill((at.0, at.1 + round), (k, inner.1 - round * 2.0), LIT);
    let (at, inner) = within(2.5 * k);
    rounded(overlay, at, inner, round - 2.0 * k, SLAB);
    // Chips and cracks in it, always the same of one size.
    let many = (area.w * area.h / (900.0 * k * k)) as u32;
    for nth in 0..many {
        let drawn = |salt: u32| {
            let of = mixed(nth.wrapping_mul(7919) ^ salt.wrapping_mul(104_729));
            (of % 1000) as f32 / 999.0
        };
        let x = at.0 + 3.0 * k + drawn(1) * (inner.0 - 14.0 * k);
        let y = area.y + head + 4.0 * k + drawn(2) * (inner.1 - head - 12.0 * k);
        let long = (2.0 + (drawn(3) * 4.0).floor()) * k;
        overlay.fill((x, y), (long, k), [28, 23, 37, 120]);
        overlay.fill((x + k, y + k), (long, k), [96, 86, 112, 60]);
    }
    // The beam, longer than the slab is wide, and let down on it.
    let come = eased_in(age, 0.1, 0.4);
    let over = 4.0 * k;
    let long = (area.w + over * 2.0) * come;
    let beam = (area.x - over, area.y + 2.0 * k);
    overlay.fill(
        (beam.0 - k, beam.1 - k),
        (long + 2.0 * k, head + 3.0 * k),
        EDGE,
    );
    overlay.fill(beam, (long, head), BEAM);
    overlay.fill(beam, (long, k), SUNNY);
    for (nth, down) in [(0_u8, 4.0), (1, 7.0), (2, 10.0)] {
        let from = long * (0.06 + 0.11 * f32::from(nth));
        let grain = (beam.0 + from, beam.1 + down * k);
        overlay.fill(grain, (long * 0.66, k), GRAIN);
    }
    overlay.fill(
        (beam.0, beam.1 + head - 1.5 * k),
        (long, 1.5 * k),
        [r, g, b, 255],
    );
    for x in [beam.0 + 2.0 * k, beam.0 + long - 4.0 * k] {
        if long > 12.0 * k {
            overlay.fill((x, beam.1 + 3.0 * k), (2.0 * k, 2.0 * k), BRASS);
            overlay.fill((x, beam.1 + 3.0 * k), (k, k), [236, 208, 140, 255]);
        }
    }
}

/// A plaster across, its middle at `at`, for one that was hurt.
pub(super) fn plaster(overlay: &mut Overlay, at: (f32, f32), k: f32, pop: f32) {
    let (long, high) = (15.0 * k * pop, 5.0 * k * pop);
    for (w, h) in [(long, high), (high, long)] {
        let corner = (at.0 - w / 2.0, at.1 - h / 2.0);
        let rim = (corner.0 - 0.8 * k, corner.1 - 0.8 * k);
        rounded(overlay, rim, (w + 1.6 * k, h + 1.6 * k), 1.5 * k, EDGE);
    }
    for (w, h) in [(long, high), (high, long)] {
        let corner = (at.0 - w / 2.0, at.1 - h / 2.0);
        rounded(overlay, corner, (w, h), k, [206, 160, 124, 255]);
    }
    let dot = 2.4 * k * pop;
    let corner = (at.0 - dot / 2.0, at.1 - dot / 2.0);
    overlay.fill(corner, (dot, dot), [172, 120, 92, 255]);
}

/// What one feels for another along the way from `from` to `to`, as far as it has come
/// (D-676): a woven cord with a light that goes along it, to whom it is for; or, ill, a
/// bolt that strikes. The stronger, the thicker and the brighter.
pub(super) fn feeling(
    overlay: &mut Overlay,
    ends: ((f32, f32), (f32, f32)),
    warmth: i64,
    (k, age): (f32, f32),
    share: f32,
) {
    if share <= 0.0 {
        return;
    }
    let ill = warmth < 0;
    let [r, g, b, _] = if ill { BAD } else { FOND };
    // A bolt strikes twice in a second; a light is along a cord in some two.
    let pace = if ill { 8.0 } else { 40.0 };
    let tie = Tie {
        ill,
        strong: warmth.abs().min(1000) as f32 / 1000.0,
        unit: k,
        share,
        beat: ((age * pace) as u32 % 256) as u8,
    };
    overlay.tie(ends, [r, g, b], tie);
}

/// Over the lower corner of a frame `side` across whose middle is at `at`: a stone, for
/// one that is dead (D-680), and its picture in the dark.
pub(super) fn grave(overlay: &mut Overlay, at: (f32, f32), side: f32, pop: f32) {
    let corner = (at.0 - side / 2.0, at.1 - side / 2.0);
    overlay.fill(
        corner,
        (side, side),
        [16, 12, 24, (130.0 * pop.min(1.0)) as u8],
    );
    let dot = side / 20.0 * pop;
    let foot = (at.0 + side * 0.24, at.1 + side * 0.24);
    crate::variety::drawn(overlay, STONE, foot, (dot, 1.0), |it| match it {
        'k' => Some([26, 20, 32]),
        'l' => Some([196, 190, 194]),
        's' => Some([150, 144, 154]),
        'd' => Some([104, 98, 114]),
        'r' => Some([44, 36, 52]),
        'g' => Some([96, 140, 76]),
        'm' => Some([84, 60, 48]),
        _ => None,
    });
}

/// How large, and how far up, one that stands there for fun is: it bobs, each in its
/// own time.
pub(super) fn bob(who: u32, k: f32, age: f32) -> f32 {
    (age * 3.2 + who as f32 * 1.7).sin().abs() * -1.6 * k * popped(age, 0.4).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(draw: impl Fn(&mut Overlay)) -> usize {
        let mut overlay = Overlay::default();
        draw(&mut overlay);
        overlay.quads().len()
    }

    #[test]
    fn a_bar_has_a_face_if_there_is_room_and_what_is_nothing_is_not_drawn() {
        let bar = |long: f32, high: f32| {
            count(|overlay| bar(overlay, (0.0, 0.0), (long, high), GOLD, (1.0, 0.0)))
        };
        assert_eq!(bar(0.0, 9.0), 0);
        assert!(bar(4.0, 9.0) < bar(60.0, 3.0) + 1 && bar(60.0, 3.0) < bar(60.0, 12.0));
        // It blinks now and then, and so does whoever looks over the edge.
        let shut = |age: f32| count(|overlay| eyes(overlay, (0.0, 0.0), 1.0, true, age));
        let all: Vec<usize> = (0..400).map(|at| shut(at as f32 * 0.02)).collect();
        assert!(all.contains(&5) && all.contains(&7), "{all:?}");
        let inks = |age: f32| {
            let mut overlay = Overlay::default();
            somebody(&mut overlay, (0.0, 0.0), 1.0, [200, 80, 60], age);
            let quads = overlay.quads().iter();
            quads.map(|it| it.color).collect::<Vec<_>>()
        };
        let all: Vec<_> = (0..200).map(|at| inks(at as f32 * 0.05)).collect();
        let first = &all[0];
        assert!(all.iter().filter(|it| *it != first).count() > 20);
    }

    #[test]
    fn what_one_feels_is_a_cord_or_a_bolt_as_strong_as_it_is() {
        // D-676.
        let feels = |warmth: i64, share: f32, age: f32| {
            let mut overlay = Overlay::default();
            let way = ((0.0, 0.0), (100.0, 0.0));
            feeling(&mut overlay, way, warmth, (1.0, age), share);
            let quads = overlay.quads().iter();
            quads.map(|it| (it.made, it.color)).collect::<Vec<_>>()
        };
        assert!(feels(300, 0.0, 2.0).is_empty());
        let (fond, ill) = (feels(300, 1.0, 2.0), feels(-900, 1.0, 2.0));
        assert!(fond.len() == 1 && ill.len() == 1 && fond[0].0 != ill[0].0);
        assert!(ill[0].1[3] > fond[0].1[3] && feels(9000, 1.0, 2.0)[0].1[3] == 255);
        assert_ne!(feels(300, 1.0, 2.1), fond, "it goes on");
        assert!((0..40).all(|at| bob(at, 1.0, 3.0) <= 0.0));
    }

    #[test]
    fn a_stone_has_all_its_rows_as_long_and_every_colour() {
        // D-680.
        assert!(STONE.iter().all(|row| row.len() == STONE[0].len()));
        let mut overlay = Overlay::default();
        grave(&mut overlay, (50.0, 50.0), 34.0, 1.0);
        let inks: std::collections::BTreeSet<_> =
            overlay.quads().iter().map(|it| it.color).collect();
        assert_eq!(inks.len(), 8);
    }
}
