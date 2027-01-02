//! The pictures of what a colony has and can do (D-554): its stores, where
//! things lie, what there is more and less of; what one carries, and how its
//! body fares; what came between two; and all there is to learn to make.

use super::toy::{self, BOX, DIM, GOLD, TRACE};
use super::{BAD, FAINT, Faces, GOOD, INK, Look, eased_in, face, line, popped, rimmed, wide};
use antwika_gui::{CELL, Rect, cut};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::{fill, say};

/// What a body needs, and how full; a hurt part, how well it is and what is wrong
/// with it; what came between two, when, and whether it was good; an office and
/// who holds it; a law, as it is told, and its change; and who runs, and whose
/// votes it has.
type Need = (String, u32);
type Hurt = (String, u32, String);
type Pair = [(u32, String); 2];
type Came = (String, String, bool);
type Office = (String, u32, String);
type Law = (String, String, i64);
type Run = (u32, String, Vec<u32>);

/// The colours of the parts of a whole, one after another.
const PARTS: [[u8; 4]; 6] = [
    [120, 190, 200, 255],
    [240, 200, 80, 255],
    [190, 140, 230, 255],
    [120, 210, 140, 255],
    [240, 150, 100, 255],
    [150, 150, 170, 255],
];

/// A row of a store: a sort of things, how many there are, how many more or
/// fewer than a while ago, and the kinds there are the most of.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    pub name: String,
    pub count: i64,
    pub change: i64,
    pub kinds: Vec<(u32, i64)>,
}

/// A place one carries things in: what it is called, what it is itself, if it
/// is a thing, how worn that is, in hundredths, how many things fit in it, and
/// what is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bag {
    pub name: String,
    pub kind: Option<u32>,
    pub worn: Option<u32>,
    pub room: u32,
    pub inside: Vec<(u32, u32)>,
}

/// A thing or a workshop on the way from what it is made of to what comes of
/// it: how it looks, what it is called, and whether there has been one here.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub look: Look,
    pub name: String,
    pub known: bool,
}

/// `text` cut to what fits in `room` pixels.
fn fit(text: &str, room: f32, scale: f32) -> String {
    let most = (room / (CELL.0 * scale)).floor().max(1.0) as usize;
    if antwika_gui::cells(text) <= most {
        return text.to_string();
    }
    let cut = cut(text, most.saturating_sub(1));
    format!("{}.", cut.trim_end())
}

/// `+3`, `-2`, or nothing.
fn signed(change: i64) -> String {
    match change {
        0 => String::new(),
        _ => format!("{change:+}"),
    }
}

/// The ink of more, or of fewer.
fn ink(change: i64) -> [u8; 4] {
    if change < 0 { BAD } else { GOOD }
}

/// A thing in a box, with how many of it, if more than one.
#[allow(clippy::too_many_arguments)]
fn boxed(
    overlay: &mut Overlay,
    faces: Faces<'_>,
    look: Look,
    count: i64,
    (x, y): (f32, f32),
    size: f32,
    k: f32,
    pop: f32,
) {
    if pop <= 0.0 {
        return;
    }
    let side = size * pop;
    let corner = (x + (size - side) / 2.0, y + (size - side) / 2.0);
    toy::rounded(overlay, corner, (side, side), 2.0 * k, BOX);
    super::pictured(overlay, faces, look, corner, side);
    if count > 1 {
        let told = count.to_string();
        let at = x + size - wide(&told, k) / 2.0 - k;
        rimmed(overlay, (at, y + size - 7.0 * k), k, INK, &told);
    }
}

pub(super) fn shelves(
    overlay: &mut Overlay,
    shelves: &[Shelf],
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let row = (area.h / shelves.len().max(1) as f32).min(26.0 * k);
    let size = row * 0.86;
    let named = shelves
        .iter()
        .map(|it| wide(&it.name, k))
        .fold(0.0, f32::max);
    let counts = area.x + named + 6.0 * k;
    let left = counts + 34.0 * k;
    let right = area.x + area.w - 30.0 * k;
    for (at, shelf) in shelves.iter().enumerate() {
        let come = eased_in(age, 0.3 + at as f32 * 0.1, 0.4);
        if come <= 0.0 {
            break;
        }
        let y = area.y + at as f32 * row;
        let middle = y + (row - 8.0 * k) / 2.0;
        overlay.fill((area.x, y + row - 1.0), (area.w * come, 1.0), TRACE);
        overlay.text((area.x, middle), k, INK, &shelf.name);
        let shown = (shelf.count as f32 * come).round() as i64;
        overlay.text((counts, middle), k, GOLD, &shown.to_string());
        for (nth, &(kind, count)) in shelf.kinds.iter().enumerate() {
            let x = left + nth as f32 * (size + 3.0 * k);
            if x + size > right {
                break;
            }
            let pop = popped(age, 0.5 + at as f32 * 0.1 + nth as f32 * 0.07);
            boxed(
                overlay,
                faces,
                Look::Kind(kind),
                count,
                (x, y),
                size,
                k,
                pop,
            );
        }
        overlay.text(
            (right + 4.0 * k, middle),
            k,
            ink(shelf.change),
            &signed(shelf.change),
        );
    }
}

/// A whole in its parts, side by side in one bar, and what each is.
pub(super) fn whole(overlay: &mut Overlay, parts: &[(String, i64)], area: Rect, k: f32, age: f32) {
    let all = parts.iter().map(|part| part.1.max(0)).sum::<i64>().max(1) as f32;
    let grown = eased_in(age, 0.3, 1.0);
    let high = (area.h * 0.24).min(34.0 * k);
    let mut x = area.x;
    let row = ((area.h - high - 8.0 * k) / parts.len().max(1) as f32).min(16.0 * k);
    for (at, (name, count)) in parts.iter().enumerate() {
        let color = PARTS[at % PARTS.len()];
        let share = (*count).max(0) as f32 / all;
        let long = area.w * share * grown;
        let size = ((long - k).max(0.0), high);
        toy::bar(
            overlay,
            (x, area.y),
            size,
            color,
            (k, age + at as f32 * 0.7),
        );
        x += long;
        let y = area.y + high + 8.0 * k + at as f32 * row;
        if age < 0.6 + at as f32 * 0.2 {
            continue;
        }
        toy::rounded(overlay, (area.x, y), (8.0 * k, 8.0 * k), 1.5 * k, color);
        let told = format!("{name}: {count}  ({:.0}%)", share * 100.0);
        overlay.text(
            (area.x + 12.0 * k, y),
            k,
            INK,
            &fit(&told, area.w - 12.0 * k, k),
        );
    }
}

/// What there is more of, to the right, and fewer of, to the left.
pub(super) fn moves(
    overlay: &mut Overlay,
    moves: &[(u32, String, i64)],
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let row = (area.h / moves.len().max(1) as f32).min(24.0 * k);
    let size = row * 0.86;
    let far = moves.iter().map(|it| it.2.abs()).max().unwrap_or(1).max(1) as f32;
    let middle = area.x + area.w / 2.0;
    let room = area.w / 2.0 - size / 2.0 - 30.0 * k;
    for (at, (kind, name, change)) in moves.iter().enumerate() {
        let after = 0.3 + at as f32 * 0.14;
        let y = area.y + at as f32 * row;
        let pop = popped(age, after);
        boxed(
            overlay,
            faces,
            Look::Kind(*kind),
            1,
            (middle - size / 2.0, y),
            size,
            k,
            pop,
        );
        let long = room * change.abs() as f32 / far * eased_in(age, after + 0.15, 0.5);
        if long <= 0.0 {
            continue;
        }
        let up = *change >= 0;
        let from = if up {
            middle + size / 2.0 + 2.0 * k
        } else {
            middle - size / 2.0 - 2.0 * k - long
        };
        let thick = (long, row * 0.5);
        toy::bar(
            overlay,
            (from, y + row * 0.2),
            thick,
            ink(*change),
            (k, age),
        );
        let told = signed(*change);
        let beside = if up {
            from + long + 3.0 * k
        } else {
            from - 3.0 * k - wide(&told, k)
        };
        let text = y + (row - 8.0 * k) / 2.0;
        overlay.text((beside, text), k, ink(*change), &told);
        // Its name, on the side that is free.
        let name = fit(name, area.w / 2.0 - size, k);
        let free = if up {
            middle - size / 2.0 - 4.0 * k - wide(&name, k)
        } else {
            middle + size / 2.0 + 4.0 * k
        };
        overlay.text((free, text), k, INK, &name);
    }
}

pub(super) fn kit(
    overlay: &mut Overlay,
    (who, bags): (u32, &[Bag]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let portrait = (area.w * 0.24).min(40.0 * k);
    let at = (area.x + portrait * 0.55, area.y + portrait * 0.55);
    face(overlay, faces, who, "", at, portrait, k, (age, 0.2));
    let left = area.x + portrait + 10.0 * k;
    let across = area.x + area.w - left;
    let row = (area.h / bags.len().max(1) as f32).min(34.0 * k);
    let size = (row - 11.0 * k).clamp(6.0 * k, 22.0 * k);
    for (at, bag) in bags.iter().enumerate() {
        let after = 0.4 + at as f32 * 0.22;
        if age < after {
            break;
        }
        let y = area.y + at as f32 * row;
        let room = if bag.room > 0 {
            let with = [
                ("name", &*bag.name),
                ("count", &bag.inside.len().to_string()),
                ("room", &bag.room.to_string()),
            ];
            fill("{name} ({count} of {room})", &with)
        } else {
            bag.name.clone()
        };
        overlay.text((left, y), k, FAINT, &fit(&room, across - 40.0 * k, k));
        // How much there is left of it.
        if let Some(worn) = bag.worn {
            let left_of_it = 100_u32.saturating_sub(worn) as f32 / 100.0;
            let bar = (area.x + area.w - 36.0 * k, y + 2.0 * k);
            overlay.fill(bar, (36.0 * k, 4.0 * k), DIM);
            let color = if left_of_it < 0.25 { BAD } else { GOOD };
            let grown = eased_in(age, after + 0.1, 0.5);
            overlay.fill(bar, (36.0 * k * left_of_it * grown, 4.0 * k), color);
        }
        let own = bag.kind.map(|kind| (kind, 1));
        let things = own.into_iter().chain(bag.inside.iter().copied());
        for (nth, (kind, count)) in things.enumerate() {
            let x = left + nth as f32 * (size + 3.0 * k);
            if x + size > area.x + area.w {
                break;
            }
            let pop = popped(age, after + 0.1 + nth as f32 * 0.06);
            let place = (x, y + 9.0 * k);
            boxed(
                overlay,
                faces,
                Look::Kind(kind),
                i64::from(count),
                place,
                size,
                k,
                pop,
            );
        }
    }
}

/// A deal: the two, and between them what each gives the other, on its way from
/// the one to the other and, once there, told of (D-575).
pub(super) fn deal(
    overlay: &mut Overlay,
    pair: &[(u32, String); 2],
    gives: &[(Look, String); 2],
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.w * 0.2).min(46.0 * k);
    let edges = [area.x + size * 0.6, area.x + area.w - size * 0.6];
    let middle = area.x + area.w / 2.0;
    for (nth, (who, name)) in pair.iter().enumerate() {
        let at = (edges[nth], area.y + size * 0.62);
        face(
            overlay,
            faces,
            *who,
            name,
            at,
            size,
            k,
            (age, 0.2 + nth as f32 * 0.25),
        );
    }
    let side = 24.0 * k;
    let (from, to) = (edges[0] + size * 0.75, edges[1] - size * 0.75);
    for (nth, (look, _)) in gives.iter().enumerate() {
        // Over and over, so that nobody misses which way it goes.
        let y = area.y + 14.0 * k + nth as f32 * 30.0 * k;
        let come = eased_in(age, 0.7 + nth as f32 * 0.3, 0.4);
        let gone = ((age - 1.2) * 0.45 + nth as f32 * 0.5).rem_euclid(1.0);
        let gone = if age < 1.2 {
            0.0
        } else {
            eased_in(gone, 0.1, 0.7)
        };
        let (start, end) = if nth == 0 { (from, to) } else { (to, from) };
        let ink = [GOLD[0], GOLD[1], GOLD[2], 170];
        line(overlay, (start, y), (end, y), 1.4 * k, come, ink);
        let tip = if nth == 0 { -1.0 } else { 1.0 };
        for up in [-1.0, 1.0] {
            let back = (end + tip * 6.0 * k, y + up * 5.0 * k);
            line(overlay, (end, y), back, 1.4 * k, come, ink);
        }
        let x = start + (end - start) * gone;
        let large = side * popped(age, 0.5 + nth as f32 * 0.3);
        let corner = (x - large / 2.0, y - large / 2.0);
        super::pictured(overlay, faces, *look, corner, large);
    }
    for (nth, ((_, name), (_, thing))) in pair.iter().zip(gives).enumerate() {
        if age > 1.0 + nth as f32 * 0.6 {
            let gives = fill("{name} gives {thing}", &[("name", name), ("thing", thing)]);
            let told = fit(&gives, area.w, k);
            let y = area.y + area.h - (22.0 - nth as f32 * 11.0) * k;
            overlay.text((middle - wide(&told, k) / 2.0, y), k, INK, &told);
        }
    }
}

/// A body: what it needs, and each part of it that is hurt, or all is well.
pub(super) fn body(
    overlay: &mut Overlay,
    (who, needs, parts): (u32, &[Need], &[Hurt]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let portrait = (area.w * 0.24).min(40.0 * k);
    let at = (area.x + portrait * 0.55, area.y + portrait * 0.55);
    face(overlay, faces, who, "", at, portrait, k, (age, 0.2));
    let left = area.x + portrait + 10.0 * k;
    let across = area.x + area.w - left;
    let rows = needs.len() + parts.len().max(1) + 1;
    let row = (area.h / rows as f32).min(13.0 * k);
    let named = needs.iter().map(|it| wide(&it.0, k)).fold(0.0, f32::max);
    let mut bar = |at: usize, name: &str, share: u32, said: &str, named: f32| {
        let grown = eased_in(age, 0.3 + at as f32 * 0.1, 0.5);
        if grown <= 0.0 {
            return;
        }
        let y = area.y + at as f32 * row;
        overlay.text((left, y), k, INK, name);
        let from = left + named + 5.0 * k;
        let long = (across - named - 5.0 * k - wide(said, k) - 4.0 * k).max(8.0 * k);
        overlay.fill((from, y + k), (long, 5.0 * k), DIM);
        let share = share.min(100);
        let color = match share {
            0..=30 => BAD,
            31..=60 => GOLD,
            _ => GOOD,
        };
        overlay.fill(
            (from, y + k),
            (long * share as f32 / 100.0 * grown, 5.0 * k),
            color,
        );
        overlay.text((from + long + 4.0 * k, y), k, FAINT, said);
    };
    for (at, (name, share)) in needs.iter().enumerate() {
        bar(at, name, *share, "", named);
    }
    let hurt = parts.iter().map(|it| wide(&it.0, k)).fold(0.0, f32::max);
    for (at, (name, share, said)) in parts.iter().enumerate() {
        bar(needs.len() + 1 + at, name, *share, said, hurt);
    }
    if parts.is_empty() && age > 1.0 {
        let y = area.y + (needs.len() + 1) as f32 * row;
        overlay.text((left, y), k, GOOD, &say("not a scratch"));
    }
}

/// What came between two, one thing after another down a line, good on one
/// side and ill on the other; and how each feels for the other now.
pub(super) fn thread(
    overlay: &mut Overlay,
    (pair, rows, warmth): (&Pair, &[Came], (i64, i64)),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.h * 0.34).min(30.0 * k);
    let top = area.y + size * 0.55;
    let (left, right) = (area.x + size * 0.7, area.x + area.w - size * 0.7);
    for (at, (x, (who, name))) in [left, right].into_iter().zip(pair).enumerate() {
        face(
            overlay,
            faces,
            *who,
            name,
            (x, top),
            size,
            k,
            (age, 0.25 + at as f32 * 0.2),
        );
    }
    for (above, value, from, to) in [
        (-5.0, warmth.0, left + size * 0.8, right - size * 0.8),
        (5.0, warmth.1, right - size * 0.8, left + size * 0.8),
    ] {
        let share = eased_in(age, 0.8, 0.6);
        let y = top + above * k;
        toy::feeling(overlay, ((from, y), (to, y)), value, (k, age), share);
        let told = format!("{}%", value.abs() / 10);
        let middle = f32::midpoint(from, to);
        let y = if above < 0.0 {
            y - 11.0 * k
        } else {
            y + 4.0 * k
        };
        if share >= 1.0 {
            let tint = if value < 0 { BAD } else { toy::FOND };
            rimmed(overlay, (middle, y), k, tint, &told);
        }
    }
    let from = area.y + size + 22.0 * k;
    let step = ((area.y + area.h - from) / rows.len().max(1) as f32).min(26.0 * k);
    let down = eased_in(age, 1.0, 0.25 * rows.len() as f32 + 0.3);
    let long = step * rows.len() as f32;
    overlay.fill((area.x + 3.0 * k, from), (1.5 * k, long * down), FAINT);
    for (at, (when, what, good)) in rows.iter().enumerate() {
        if age < 1.1 + at as f32 * 0.25 {
            break;
        }
        let y = from + at as f32 * step;
        let color = if *good { GOOD } else { BAD };
        overlay.fill((area.x, y), (7.0 * k, 7.0 * k), color);
        overlay.text((area.x + 12.0 * k, y), k, FAINT, when);
        let what = fit(what, area.w - 12.0 * k, k);
        overlay.text((area.x + 12.0 * k, y + 10.5 * k), k, INK, &what);
    }
}

/// One step of all there is to learn (D-557): in the middle, large, a thing or
/// a workshop; to its left what it takes, to its right what comes of it, those
/// there have been lit and the others in the dark; and along the foot how much
/// of it all has been done.
pub(super) fn path(
    overlay: &mut Overlay,
    (takes, middle, gives, (done, all)): (&[Step], &Step, &[Step], (usize, usize)),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let foot = 16.0 * k;
    let high = area.h - foot - 10.0 * k;
    let across = area.w / 3.0;
    let center = (area.x + area.w / 2.0, area.y + 10.0 * k + high / 2.0);
    let large = (high * 0.5).min(across * 0.6).min(64.0 * k);
    // More than a few parts stand in two columns (D-583), or each is over the
    // name of the one before.
    let columns = if takes.len() > 4 { 2 } else { 1 };
    let down = takes.len().div_ceil(columns);
    let rows = down.max(gives.len()).max(3) as f32;
    let size = (high / rows * 0.62).min(26.0 * k);
    // Down a side, evenly.
    let place = |at: usize, many: usize, x: f32| {
        let step = high / many.max(1) as f32;
        (x, area.y + 10.0 * k + step * (at as f32 + 0.5) - 4.0 * k)
    };
    let (left, right) = (area.x + across * 0.42, area.x + area.w - across * 0.42);
    let taken = |at: usize| {
        let (row, column) = (at / columns, at % columns);
        let aside = if columns == 1 {
            0.0
        } else {
            [-0.17, 0.31][column]
        };
        place(row, down, left + across * aside)
    };
    let lit = |known: bool| if known { GOLD } else { [92, 84, 106, 255] };
    let edge = large * 0.5 + 5.0 * k;
    for (at, step) in takes.iter().enumerate() {
        let (x, y) = taken(at);
        let share = eased_in(age, 0.5 + at as f32 * 0.12, 0.4);
        let to = (center.0 - edge, center.1);
        line(
            overlay,
            (x + size * 0.7, y),
            to,
            1.6 * k,
            share,
            lit(step.known),
        );
    }
    for (at, step) in gives.iter().enumerate() {
        let (x, y) = place(at, gives.len(), right);
        let share = eased_in(age, 1.3 + at as f32 * 0.15, 0.4);
        let from = (center.0 + edge, center.1);
        line(
            overlay,
            from,
            (x - size * 0.7, y),
            1.6 * k,
            share,
            lit(step.known),
        );
    }
    let mut stands = |step: &Step, (x, y): (f32, f32), size: f32, pop: f32, scale: f32| {
        if pop <= 0.0 {
            return;
        }
        let side = size * pop;
        let corner = (x - side / 2.0, y - side / 2.0);
        let rim = 1.5 * scale;
        let framed = (side + rim * 2.0, side + rim * 2.0);
        overlay.fill((corner.0 - rim, corner.1 - rim), framed, lit(step.known));
        overlay.fill(corner, (side, side), BOX);
        super::pictured(overlay, faces, step.look, corner, side);
        if !step.known {
            overlay.fill(corner, (side, side), [30, 26, 38, 160]);
        }
        let name = fit(&step.name, across * 0.98, scale);
        let ink = if step.known { INK } else { FAINT };
        rimmed(
            overlay,
            (x, y + size / 2.0 + 3.0 * scale),
            scale,
            ink,
            &name,
        );
    };
    for (at, step) in takes.iter().enumerate() {
        let pop = popped(age, 0.3 + at as f32 * 0.12);
        stands(step, taken(at), size, pop, k);
    }
    stands(middle, center, large, popped(age, 0.8), 1.3 * k);
    for (at, step) in gives.iter().enumerate() {
        let pop = popped(age, 1.6 + at as f32 * 0.15);
        stands(step, place(at, gives.len(), right), size, pop, k);
    }
    for (told, x) in [(say("it takes"), left), (say("it gives"), right)] {
        overlay.text((x - wide(&told, k) / 2.0, area.y), k, FAINT, &told);
    }
    // How far they have come in all.
    let y = area.y + area.h - 7.0 * k;
    let with = [("done", &*done.to_string()), ("all", &all.to_string())];
    let told = fill("{done} of {all} ever made here", &with);
    overlay.text((area.x, y), k, FAINT, &told);
    let from = area.x + wide(&told, k) + 6.0 * k;
    let long = (area.x + area.w - from).max(1.0);
    let share = done as f32 / all.max(1) as f32;
    overlay.fill((from, y + k), (long, 5.0 * k), DIM);
    let grown = long * share * eased_in(age, 1.0, 0.8);
    overlay.fill((from, y + k), (grown, 5.0 * k), GOLD);
}

/// Who holds which office, and under them the laws, one after another.
pub(super) fn laws(
    overlay: &mut Overlay,
    (offices, laws): (&[Office], &[Law]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.h * 0.24).min(38.0 * k);
    let across = area.w / offices.len().max(1) as f32;
    for (at, (office, who, name)) in offices.iter().enumerate() {
        let x = area.x + across * (at as f32 + 0.5);
        let place = (x, area.y + 10.0 * k + size / 2.0);
        face(
            overlay,
            faces,
            *who,
            name,
            place,
            size,
            k,
            (age, 0.25 + at as f32 * 0.25),
        );
        let shown = [
            GOLD[0],
            GOLD[1],
            GOLD[2],
            (eased_in(age, 0.25 + at as f32 * 0.25, 0.3) * 255.0) as u8,
        ];
        rimmed(overlay, (x, area.y), k, shown, &office.to_uppercase());
    }
    let top = area.y + size + 26.0 * k;
    let row = ((area.y + area.h - top) / laws.len().max(1) as f32).min(16.0 * k);
    for (at, (name, told, change)) in laws.iter().enumerate() {
        let come = eased_in(age, 0.8 + at as f32 * 0.12, 0.35);
        if come <= 0.0 {
            break;
        }
        let y = top + at as f32 * row;
        let x = area.x + (1.0 - come) * 30.0 * k;
        overlay.fill((x, y + row - 2.0), (area.w, 1.0), TRACE);
        overlay.text((x, y), k, INK, name);
        let right = area.x + area.w - 22.0 * k;
        overlay.text((right - wide(told, k), y), k, GOLD, told);
        let mark = match change.signum() {
            1 => "+",
            -1 => "-",
            _ => "",
        };
        overlay.text((right + 8.0 * k, y), k, ink(*change), mark);
    }
}

/// Who would have how many votes: a row for each, the faces of those who would
/// give it theirs; a crown on the one that holds the office.
pub(super) fn vote(
    overlay: &mut Overlay,
    (runs, holder): (&[Run], Option<u32>),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let row = (area.h / runs.len().max(1) as f32).min(44.0 * k);
    let size = (row - 18.0 * k).max(8.0 * k);
    for (at, (who, name, voters)) in runs.iter().enumerate() {
        let after = 0.3 + at as f32 * 0.3;
        let y = area.y + at as f32 * row;
        let middle = (area.x + size * 0.7 + 4.0 * k, y + 4.0 * k + size / 2.0);
        face(overlay, faces, *who, name, middle, size, k, (age, after));
        if holder == Some(*who) && age > after + 0.3 {
            let told = say("in office");
            let place = (area.x + size * 1.6 + 22.0 * k, y - 2.0 * k);
            overlay.text(place, k, GOLD, &told);
        }
        let small = size * 0.66;
        let left = area.x + size * 1.6 + 22.0 * k;
        let mut x = left;
        for (nth, &voter) in voters.iter().enumerate() {
            let pop = popped(age, after + 0.4 + nth as f32 * 0.12);
            if x + small > area.x + area.w - 16.0 * k {
                break;
            }
            let place = (x, y + 4.0 * k + (size - small) / 2.0);
            boxed(overlay, faces, Look::One(voter), 1, place, small, k, pop);
            x += small + 2.0 * k;
        }
        if age > after + 0.4 {
            let counted = ((age - after - 0.4) / 0.12) as usize + 1;
            let told = voters.len().min(counted).to_string();
            overlay.text((x + 4.0 * k, middle.1 - 5.0 * k), 1.5 * k, GOLD, &told);
        }
    }
}
