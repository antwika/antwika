//! A fight opened as a bout is (D-589): the picture stops, a blade cuts it in two,
//! the halves slide apart, and there is each side of it, close up on a colour of its
//! own, all of a band abreast; `VS` comes down between them, their names come
//! up, and it snaps shut as the first blow lands. Any number are on either side.

use crate::card::popped;
use crate::variety::letters::{self, Inks};
use antwika_domain::entity::Entity;
use antwika_render_wgpu::figure::large::Large;
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::{Cut, Slice};

/// The moments of it, in seconds: the halves part, the fields come in, `VS` is
/// down, the names come, it shuts, and is over.
const PARTS: f32 = 0.12;
const FIELDS: f32 = 0.32;
const STRIKES: f32 = 0.72;
const NAMES: f32 = 0.84;
const SHUTS: f32 = 2.4;
pub(crate) const LASTS: f32 = 2.62;
/// And of those who jump into a fight that is on: for how long that is shown, when they
/// have landed, and when it makes way again.
const LEAPS: f32 = 1.9;
const LANDS: f32 = 0.5;
const GOES: f32 = 1.66;
/// How many of a side there is room for.
const SEEN: usize = 4;

/// Blue against orange, each by the cut and at the edge.
const COLORS: [[[u8; 3]; 2]; 2] = [
    [[25, 180, 230], [11, 47, 122]],
    [[255, 122, 60], [163, 18, 60]],
];
const EDGE: [u8; 3] = [46, 26, 52];

/// Who is on each side of a fight, whoever it is told of on the first; and what each
/// side is called.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bill {
    pub sides: [Vec<Entity>; 2],
    pub names: [String; 2],
    /// What is cried over those who jump into one that is on (D-690): then they are all
    /// that is shown.
    pub cry: Option<String>,
}

/// One close up that is wanted: its slot, whether it strikes, and the way it faces.
pub type Wanted = (u32, bool, u8);

impl Bill {
    /// For how long it is on, in seconds.
    pub(crate) fn lasts(&self) -> f32 {
        if self.cry.is_some() { LEAPS } else { LASTS }
    }

    /// All that must be drawn for it: each on its guard, and the first of each side
    /// as it strikes.
    #[must_use]
    pub fn wants(&self) -> Vec<Wanted> {
        let of = |side: usize| {
            let way = way(side);
            let all = self.sides[side].iter().take(SEEN).enumerate();
            all.flat_map(move |(nth, who)| {
                let strikes = (nth == 0).then_some((who.slot, true, way));
                [(who.slot, false, way)].into_iter().chain(strikes)
            })
        };
        of(0).chain(of(1)).collect()
    }
}

/// Which way those of a side face: to the other, and to the viewer.
fn way(side: usize) -> u8 {
    if side == 0 { 1 } else { 7 }
}

/// What several are called together: by name, if they are two at the most; as so many
/// of their kind, if they are all of one; else the first and how many more.
#[must_use]
pub(crate) fn called(names: &[String]) -> String {
    let upper = |name: &String| name.to_uppercase();
    match names {
        [] => String::new(),
        [one] => upper(one),
        [one, rest @ ..] if rest.iter().all(|it| it == one) => {
            let many = i64::try_from(names.len()).unwrap_or(0);
            crate::report::many(many, one).to_uppercase()
        }
        [one, other] => format!("{} & {}", upper(one), upper(other)),
        [one, rest @ ..] => format!("{} +{}", upper(one), rest.len()),
    }
}

/// How the picture is cut at a moment, and what is drawn over it.
#[derive(Clone, Debug)]
pub struct Bout {
    slice: Slice,
    marks: [Overlay; 3],
}

impl Bout {
    /// To be drawn with a frame.
    #[must_use]
    pub fn cut(&self) -> Cut<'_> {
        let [one, two, over] = &self.marks;
        Cut {
            slice: self.slice,
            marks: [one, two, over],
        }
    }
}

/// Past its goal, and back to it.
fn springs(share: f32) -> f32 {
    let over = share.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.9 * over.powi(3) + 1.9 * over.powi(2)
}

/// `bill`'s bout, `age` seconds in, on a screen of `size` pixels; `close` has each
/// that is wanted.
#[must_use]
pub fn bout(
    bill: &Bill,
    age: f32,
    size: (f32, f32),
    close: &dyn Fn(Wanted) -> Option<Large>,
) -> Bout {
    if let Some(cry) = &bill.cry {
        return leap(bill, cry, age, size, close);
    }
    let tall = size.1 > size.0;
    let turn: f32 = if tall { -0.24 } else { -1.17 };
    // As large as in a picture so many pixels high.
    let k = size.1 / if tall { 640.0 } else { 360.0 };
    let shut = age >= SHUTS;
    let open = if shut {
        1.0 - ((age - SHUTS) / (LASTS - SHUTS)).clamp(0.0, 1.0).powi(3)
    } else {
        springs((age - PARTS) / 0.34)
    };
    let open = if age >= PARTS { open.max(0.0) } else { 0.0 };
    // It never stands quite still.
    let drift = ((age - PARTS) / (SHUTS - PARTS)).clamp(0.0, 1.0) * 10.0;
    let slid = open * (if tall { 26.0 } else { 44.0 } + drift);
    let come = ((age - FIELDS) / 0.24).clamp(0.0, 1.0);
    let struck = |at: f32, lasts: f32| 1.0 - ((age - at).abs() / lasts).min(1.0);
    let cuts = age < PARTS + 0.06;
    let slice = Slice {
        turn,
        age,
        slid: slid * k,
        gap: open * k * if tall { 5.0 } else { 7.0 },
        field: 1.0 - (1.0 - come).powi(3),
        flash: struck(PARTS, 0.08).max(struck(LASTS, 0.06)),
        blade: if cuts { (age / 0.09).min(1.0) } else { 0.0 },
        wide: (9.0 + age * 60.0) * k,
        colors: COLORS,
    };
    let mut marks = [(); 3].map(|()| Overlay::default());
    for (side, overlay) in marks.iter_mut().take(2).enumerate() {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        // With the half it is on.
        let with = sign * drift * 0.8 * k;
        let place = Place {
            size,
            k,
            tall,
            side,
            turn,
            with: (turn.cos() * with, turn.sin() * with),
        };
        lined(overlay, bill, place, age, close);
    }
    // The letters come down, too large, and shake what they strike.
    let over = &mut marks[2];
    let since = age - STRIKES + 0.12;
    if since > 0.0 && !shut {
        let fell = (since / 0.12).min(1.0);
        let shakes = (1.0 - (since - 0.12) / 0.3).clamp(0.0, 1.0) * fell.floor();
        let grown = 5.0 - 4.0 * fell.powi(3) + 0.12 * shakes * (since * 50.0).cos();
        sparks(over, size, since - 0.12, k);
        let shaken = (age * 90.0).sin() * 5.0 * shakes * k;
        let inks = Inks {
            top: [255, 247, 176],
            foot: [255, 180, 0],
            edge: EDGE,
            share: (since / 0.06).min(1.0),
        };
        let fine = if tall { 3.5 } else { 4.6 } * k * grown;
        let at = (size.0 / 2.0 + shaken, size.1 / 2.0);
        letters::write(over, "VS", at, fine, inks, |nth| {
            (1.0, if nth == 0 { 2.5 } else { -2.5 })
        });
    }
    if age > NAMES && !shut {
        for (side, name) in bill.names.iter().enumerate() {
            named(over, name, side, (size, k, tall), age - NAMES);
        }
    }
    Bout { slice, marks }
}

/// Those of `bill` as they jump into a fight that is on, `cry` over them (D-690): a
/// band of their side's colour tears across the picture, they leap in from that side,
/// and the picture is as it was. The picture itself is not cut.
fn leap(
    bill: &Bill,
    cry: &str,
    age: f32,
    size: (f32, f32),
    close: &dyn Fn(Wanted) -> Option<Large>,
) -> Bout {
    let tall = size.1 > size.0;
    let k = size.1 / if tall { 640.0 } else { 360.0 };
    let struck = |at: f32, lasts: f32| 1.0 - ((age - at).abs() / lasts).min(1.0);
    let slice = Slice {
        turn: 0.0,
        age,
        slid: 0.0,
        gap: 0.0,
        field: 0.0,
        flash: struck(LANDS, 0.07) * 0.5,
        blade: 0.0,
        wide: 0.0,
        colors: COLORS,
    };
    let mut marks = [(); 3].map(|()| Overlay::default());
    let over = &mut marks[2];
    let both = bill.sides.iter().all(|side| !side.is_empty());
    let come = springs(age / 0.3).clamp(0.0, 1.0);
    let goes = ((age - GOES) / (LEAPS - GOES)).clamp(0.0, 1.0).powi(2);
    for (side, all) in bill.sides.iter().enumerate() {
        if all.is_empty() {
            continue;
        }
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let high = size.1 * if both { 0.34 } else { 0.42 } * if tall { 0.72 } else { 1.0 };
        let middle = size.1 * if both { 0.28 + 0.4 * side as f32 } else { 0.46 };
        banner(over, side, (middle, high), (come, goes), (size, age, k));
        // They leap in over its edge, and come down hard.
        let many = all.len().min(SEEN);
        for nth in (0..many).rev() {
            let who = all[nth].slot;
            let along = ((age - 0.1 - nth as f32 * 0.08) / (LANDS - 0.1)).clamp(0.0, 1.0);
            let strikes = nth == 0 && along < 1.0;
            let own = |strikes: bool| close((who, strikes, way(side))).unwrap_or_default();
            let (still, large) = (own(false), own(strikes));
            let wide = (still.to.0 - still.from.0).max(1) as f32;
            let tall_ = (still.to.1 - still.from.1).max(1) as f32;
            let fine = (high * 1.16 / tall_).min(size.0 * 0.3 / wide);
            let hop = (std::f32::consts::PI * along).sin() * high * 0.45;
            let lands = (1.0 - (age - LANDS) / 0.25).clamp(0.0, 1.0) * along.floor();
            let shakes = (age * 95.0).sin() * 3.0 * lands * k;
            let to = 0.2 + nth as f32 * if tall { 0.14 } else { 0.1 };
            let from = -0.25 + (to + 0.25) * along - goes * 0.7;
            let x = if side == 0 { from } else { 1.0 - from } * size.0 + shakes;
            let foot = middle + high * 0.52 - hop;
            let left = x - wide * fine / 2.0 - still.from.0 as f32 * fine;
            let top = foot - tall_ * fine - still.from.1 as f32 * fine;
            celled(over, &large, (left, top), fine);
        }
        // Who it is, and what they do, beside them.
        let since = age - LANDS + 0.08;
        if since > 0.0 && goes <= 0.0 {
            let fits = |told: &str, most: f32| most / letters::wide(told, 1.0).max(1.0);
            let taken = 0.2 + many.saturating_sub(1) as f32 * if tall { 0.14 } else { 0.1 } + 0.13;
            let room = size.0 * (0.96 - taken);
            let x = size.0 * (0.5 + sign * (taken + 0.96 - 1.0) / 2.0);
            let inks = |foot: [u8; 3]| Inks {
                top: [255; 3],
                foot,
                edge: EDGE,
                share: 1.0,
            };
            let name = &bill.names[side];
            let fine = (3.2 * k).min(fits(name, room));
            let at = (x, middle - high * 0.13);
            letters::write(over, name, at, fine, inks([255, 226, 150]), |nth| {
                (popped(since - nth as f32 * 0.03, 0.0), 0.0)
            });
            let fine = (2.3 * k).min(fits(cry, room));
            let at = (x, middle + high * 0.22);
            letters::write(over, cry, at, fine, inks([255, 196, 60]), |nth| {
                let own = since - 0.15 - nth as f32 * 0.03;
                (popped(own, 0.0), (own * 9.0).sin().max(0.0))
            });
        }
    }
    Bout { slice, marks }
}

/// The band those of `side` come in on: in from that side, aslant, and out after them.
fn banner(
    overlay: &mut Overlay,
    side: usize,
    (middle, high): (f32, f32),
    (come, goes): (f32, f32),
    (size, age, k): ((f32, f32), f32, f32),
) {
    const ROWS: u8 = 36;
    let [near, far] = COLORS[side];
    let each = high / f32::from(ROWS);
    for row in 0..ROWS {
        let down = f32::from(row) / f32::from(ROWS - 1);
        let top = middle - high / 2.0 + f32::from(row) * each;
        // Aslant at its head, and its tail after it.
        let slant = (0.5 - down) * 0.12;
        let head = (come * 1.2 + slant) * size.0;
        let tail = (goes * 1.24 - 0.12 + slant) * size.0;
        let (from, to) = (tail.clamp(0.0, size.0), head.clamp(0.0, size.0));
        let wide = (to - from).max(0.0);
        let x = if side == 0 { from } else { size.0 - to };
        let edge = row < 2 || row + 2 >= ROWS;
        let mixed = |part: usize| {
            let (a, b) = (f32::from(near[part]), f32::from(far[part]));
            (a + (b - a) * down) as u8
        };
        let ink = if edge {
            [255, 255, 255, 255]
        } else {
            [mixed(0), mixed(1), mixed(2), 236]
        };
        overlay.fill((x, top), (wide, each + 0.6), ink);
    }
    // What rushes by along it.
    for nth in 0..9_u8 {
        let way = (age * 2.6 + f32::from(nth) * 0.37).fract();
        let along = if side == 0 { way } else { 1.0 - way };
        let y = middle + (f32::from(nth * 5 % 9) / 8.0 - 0.5) * high * 0.84;
        let long = size.0 * 0.12;
        let shown = come >= 1.0 && goes <= 0.0;
        if shown {
            let x = (along * size.0).min(size.0 - long);
            overlay.fill((x, y), (long, 1.5 * k), [255, 255, 255, 60]);
        }
    }
}

/// `large`, its first cell from `left` and `top`, each of its pixels `fine` across: each
/// cell from where the one before it ends, in whole pixels.
fn celled(overlay: &mut Overlay, large: &Large, (left, top): (f32, f32), fine: f32) {
    let edge = |from: f32, cell: i32| (from + (cell * 64) as f32 * fine).round();
    for &(cell, (across, down)) in &large.cells {
        let from = (edge(left, across), edge(top, down));
        let to = (edge(left, across + 1), edge(top, down + 1));
        overlay.icon(from, (to.0 - from.0, to.1 - from.1), cell);
    }
}

/// Where a side is drawn: on what screen, which side it is, how the cut runs, and how
/// far it has moved with its half.
#[derive(Clone, Copy)]
struct Place {
    size: (f32, f32),
    k: f32,
    tall: bool,
    side: usize,
    turn: f32,
    with: (f32, f32),
}

/// All of a side, abreast (D-589): shoulder to shoulder along the cut, each as large
/// as the next and as far from those it is to fight, the first nearest the viewer.
fn lined(
    overlay: &mut Overlay,
    bill: &Bill,
    place: Place,
    age: f32,
    close: &dyn Fn(Wanted) -> Option<Large>,
) {
    if age < FIELDS {
        return;
    }
    let Place {
        size,
        k,
        tall,
        side,
        turn,
        with,
    } = place;
    let sign = if side == 0 { -1.0 } else { 1.0 };
    let shut = age >= SHUTS;
    let all = &bill.sides[side];
    let many = all.len().min(SEEN);
    let of = |sizes: [f32; SEEN]| sizes[many.clamp(1, SEEN) - 1];
    // How high each is, how broad at the most, and how far on the next is: back into
    // the picture, along the cut, or, where that is flat, as if it were steep. Each
    // head is seen over the one before it.
    let (room, broad, next) = if tall {
        (
            size.1 * of([0.44, 0.33, 0.28, 0.24]),
            size.0 * of([0.62, 0.62, 0.54, 0.46]),
            (
                size.0 * of([0.0, 0.24, 0.19, 0.15]),
                -size.1 * of([0.0, 0.115, 0.082, 0.064]),
            ),
        )
    } else {
        let apart = size.1 * of([0.0, 0.42, 0.32, 0.25]);
        (
            size.1 * of([1.0, 0.74, 0.6, 0.5]),
            size.0 * of([0.46, 0.38, 0.32, 0.27]),
            (turn.cos() * apart, turn.sin() * apart),
        )
    };
    // Its middle: as far off the cut as leaves the letters room.
    let middle = match (tall, many > 1) {
        (true, _) => (size.0 * if many > 1 { 0.5 } else { 0.5 + sign * 0.13 }, {
            size.1 * (0.5 + sign * 0.235 + if side == 0 { 0.0 } else { 0.01 })
        }),
        (false, true) => {
            // Straight off the cut, and along it to half way down.
            let off = size.0 * 0.265 * sign;
            let down = size.1 * 0.62;
            let along = (down - size.1 / 2.0 - turn.cos() * off) / turn.sin();
            (size.0 / 2.0 - turn.sin() * off + turn.cos() * along, down)
        }
        (false, false) => (
            size.0 * (0.5 + sign * 0.255),
            size.1 * if side == 0 { 0.6 } else { 0.67 },
        ),
    };
    // Those farther off first.
    for nth in (0..many).rev() {
        let who = all[nth];
        let strikes = shut && nth == 0;
        let own = |strikes: bool| close((who.slot, strikes, way(side))).unwrap_or_default();
        let (still, large) = (own(false), own(strikes));
        // As large as it is on its guard, and its feet where they were.
        let wide = (still.to.0 - still.from.0).max(1) as f32;
        let high = (still.to.1 - still.from.1).max(1) as f32;
        let fine = (room / high).min(broad / wide);
        let step = nth as f32 - (many as f32 - 1.0) / 2.0;
        let along = (next.0 * step, next.1 * step);
        // In from its side, past where it is to be, and back; one after another.
        let late = nth as f32 * 0.05;
        let come = springs((age - FIELDS - 0.05 - late) / 0.34);
        let hit = if shut {
            1.0
        } else {
            (1.0 - (age - STRIKES) / 0.35).clamp(0.0, 1.0) * f32::from(u8::from(age > STRIKES))
        };
        let shakes = (age * 95.0).sin() * 3.0 * hit * k;
        let from_side = sign * (1.0 - come) * size.0 * 0.55;
        let x = middle.0 + along.0 + from_side + with.0 + shakes;
        let y = middle.1 + along.1 + with.1 + high * fine / 2.0;
        let left = x - wide * fine / 2.0 - still.from.0 as f32 * fine;
        let top = y - high * fine - still.from.1 as f32 * fine;
        celled(overlay, &large, (left, top), fine);
    }
}

/// Sparks from where the letters came down.
fn sparks(overlay: &mut Overlay, size: (f32, f32), since: f32, k: f32) {
    if !(0.0..0.3).contains(&since) {
        return;
    }
    for nth in 0..14_u8 {
        let turn = f32::from(nth) / 14.0 * std::f32::consts::TAU + 0.2;
        let far = (40.0 + since * 620.0 * (1.0 + f32::from(nth % 3) * 0.25)) * k;
        let side = (9.0 - since * 26.0).max(1.0) * k;
        let at = (
            size.0 / 2.0 + turn.cos() * far - side / 2.0,
            size.1 / 2.0 + turn.sin() * far - side / 2.0,
        );
        let ink = [[255, 180, 0, 255], [255; 4]][usize::from(nth % 2)];
        overlay.fill(at, (side, side), ink);
    }
}

/// What a side is called, a letter after another: at the foot of the first and the
/// head of the other, where neither hides a face.
fn named(
    overlay: &mut Overlay,
    name: &str,
    side: usize,
    (size, k, tall): ((f32, f32), f32, bool),
    since: f32,
) {
    let since = since - side as f32 * 0.1;
    let most = size.0 * if tall { 0.62 } else { 0.4 };
    let fine = (2.6 * k).min(most / letters::wide(name, 1.0).max(1.0));
    let half = letters::wide(name, fine) / 2.0 + 14.0 * k;
    let down = match (tall, side) {
        (true, 0) => 0.06,
        (true, _) => 0.945,
        (false, 0) => 0.89,
        (false, _) => 0.115,
    };
    let across = if tall { 0.29 } else { 0.2 };
    let x = if side == 0 {
        (size.0 * across).max(half)
    } else {
        (size.0 * (1.0 - across)).min(size.0 - half)
    };
    let pale = |part: u8| u8::try_from((u16::from(part) * 11 + 255 * 9) / 20).unwrap_or(255);
    let inks = Inks {
        top: [255; 3],
        foot: COLORS[side][0].map(pale),
        edge: EDGE,
        share: 1.0,
    };
    letters::write(overlay, name, (x, size.1 * down), fine, inks, |nth| {
        let own = since - nth as f32 * 0.035;
        let wave = (since * 6.0 - nth as f32 * 0.6).sin().max(0.0) * 1.2;
        (popped(own, 0.0), wave)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    fn bill(one: usize, two: usize) -> Bill {
        let side = |from: u32, many: usize| {
            let slots = (from..).take(many);
            slots.map(|slot| Entity::new(slot, 0)).collect()
        };
        Bill {
            sides: [side(1, one), side(20, two)],
            names: ["ONE".into(), "TWO".into()],
            cry: None,
        }
    }

    #[test]
    fn a_side_is_called_by_its_names_or_as_so_many_of_a_kind() {
        assert_eq!(called(&all(&["Dorna"])), "DORNA");
        assert_eq!(called(&all(&["Dorna", "Brakk"])), "DORNA & BRAKK");
        assert_eq!(called(&all(&["Dorna", "Brakk", "Masa"])), "DORNA +2");
        assert_eq!(called(&all(&["gloom stalker"; 3])), "3 GLOOM STALKERS");
        assert_eq!(called(&[]), "");
    }

    #[test]
    fn those_who_jump_in_leap_over_a_band_and_the_picture_is_not_cut() {
        // D-690.
        let close = |(slot, strikes, _): Wanted| {
            let cell = u16::try_from(slot).unwrap() + if strikes { 100 } else { 0 };
            Some(Large {
                cells: vec![(cell, (0, 0))],
                from: (0, 0),
                to: (64, 64),
            })
        };
        let joins = |one: usize, two: usize| Bill {
            cry: Some("JUMPS IN!".into()),
            ..bill(one, two)
        };
        assert!(joins(1, 0).lasts() < bill(1, 1).lasts());
        for size in [(1280.0, 720.0), (390.0, 844.0)] {
            let at = |many: (usize, usize), age: f32| {
                let bout = bout(&joins(many.0, many.1), age, size, &close);
                let slice = bout.slice;
                assert!(slice.slid == 0.0 && slice.gap == 0.0 && slice.field == 0.0);
                assert!(bout.marks[0].quads().is_empty() && bout.marks[1].quads().is_empty());
                let quads = bout.marks[2].quads().iter();
                let all = quads.map(|it| (it.tile, it.at.0 + it.size.0 / 2.0, it.at.1));
                all.collect::<Vec<_>>()
            };
            let stands = |many: (usize, usize), age: f32| -> Vec<(u16, f32, f32)> {
                let all = at(many, age).into_iter();
                all.filter_map(|it| Some((it.0?, it.1, it.2))).collect()
            };
            // In the air it strikes, over where it lands.
            let (flies, lands) = (stands((1, 0), 0.3), stands((1, 0), 1.2));
            assert_eq!((flies[0].0, lands[0].0), (101, 1));
            assert!(flies[0].1 < lands[0].1 && flies[0].2 < lands[0].2);
            // Each from its own side; of many as many as there is room for.
            let both = stands((6, 1), 1.2);
            assert_eq!(both.len(), SEEN + 1);
            assert!(both[SEEN].1 > size.0 / 2.0 && both[0].1 < size.0 * 0.8);
            // The name and what is cried come, and go before they do.
            let marks = |age: f32| at((1, 0), age).len();
            assert!(marks(1.2) > marks(0.4) && marks(1.8) < marks(1.2));
        }
    }

    #[test]
    fn each_is_wanted_close_up_and_the_first_of_a_side_striking_too() {
        let wants = bill(1, 6).wants();
        assert_eq!(wants.iter().filter(|it| it.2 == 1).count(), 2);
        // Four of six there is room for.
        assert_eq!(wants.iter().filter(|it| it.2 == 7).count(), 5);
        assert_eq!(wants.iter().filter(|it| it.1).count(), 2);
    }

    #[test]
    fn it_is_cut_parts_fills_strikes_and_shuts_with_all_of_both_sides_in_line() {
        // Each its own cell, by its slot, as wide as high.
        let close = |(slot, strikes, _): Wanted| {
            let cell = u16::try_from(slot).unwrap() + if strikes { 100 } else { 0 };
            Some(Large {
                cells: vec![(cell, (0, 0))],
                from: (0, 0),
                to: (64, 64),
            })
        };
        for size in [(1280.0, 720.0), (390.0, 844.0)] {
            let at =
                |age: f32, (one, two): (usize, usize)| bout(&bill(one, two), age, size, &close);
            // The blade, and then the halves part, and the fields come in.
            let cut = at(0.05, (1, 1)).slice;
            assert!(cut.blade > 0.3 && cut.gap == 0.0 && cut.slid == 0.0);
            let parted = at(0.3, (1, 1)).slice;
            assert!(parted.gap > 3.0 && parted.slid > 20.0 && parted.field == 0.0);
            assert!((at(1.0, (1, 1)).slice.field - 1.0).abs() < 1e-3);
            // It shuts at the end, white as it does.
            let shut = at(LASTS, (1, 1)).slice;
            assert!(shut.gap.abs() < 0.1 && shut.flash > 0.9);
            // Where each stands, by its cell.
            let stands = |age: f32, many: (usize, usize), side: usize| {
                let bout = at(age, many);
                let quads = bout.marks[side].quads().iter();
                let all = quads.filter_map(|quad| {
                    Some((quad.tile?, quad.at.0 + quad.size.0 / 2.0, quad.size.0))
                });
                all.collect::<Vec<_>>()
            };
            assert!(stands(0.2, (1, 1), 0).is_empty(), "not there yet");
            for many in 2..=4_usize {
                let line = stands(1.8, (1, many), 1);
                assert_eq!(line.len(), many);
                // Abreast: each as large as the next, all as far from one another; the
                // first drawn last.
                assert_eq!(line.last().unwrap().0, 20);
                let apart = line[1].1 - line[0].1;
                for pair in line.windows(2) {
                    assert!((pair[1].2 - pair[0].2).abs() <= 1.0, "{line:?}");
                    let off = pair[1].1 - pair[0].1;
                    assert!((off - apart).abs() <= 2.0 && off.abs() > 20.0, "{line:?}");
                }
                assert!(
                    line.iter().all(|it| it.1 < size.0 && it.1 > 0.0),
                    "{line:?}"
                );
            }
            assert_eq!(stands(1.8, (4, 2), 0).len(), 4);
            // The first of each strikes as it shuts.
            assert_eq!(stands(2.45, (2, 1), 0).last().unwrap().0, 101);
            // The letters, the sparks and the names over it all.
            let marks = |age: f32| at(age, (1, 1)).marks[2].quads().len();
            assert_eq!((marks(0.4), marks(2.5)), (0, 0));
            assert!(marks(0.65) > 0 && marks(0.75) > marks(0.65) && marks(1.6) > marks(0.9));
        }
        // One that is not drawn leaves its place empty.
        let none = bout(&bill(1, 1), 1.8, (1280.0, 720.0), &|_| None);
        assert!(none.marks[0].quads().is_empty() && none.cut().marks[2].quads().len() > 20);
    }
}
