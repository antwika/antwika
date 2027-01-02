//! How the game itself works, in pictures (D-631): a search for a way over the map
//! itself, a mind as lights that fire, a tick as a ring of all that runs in it, and
//! the core with what is plugged into it. In the slab's own dark colours, with the
//! light of lamps and fungi.

use super::toy::{BOX, DIM, EDGE, GOLD, TRACE, bar, rounded, somebody};
use super::{FAINT, Faces, INK, eased_in, face, line, popped, rimmed, wide};
use crate::vary::mixed;
use antwika_gui::{CELL, FONT, Rect, unit};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::say;

/// The light of fungi, and of the deep.
const GLOW: [u8; 3] = [92, 190, 168];
const DEEP: [u8; 3] = [92, 84, 158];
const LAMP: [u8; 3] = [232, 172, 84];
/// Those that came second and third.
const LESS: [[u8; 3]; 2] = [GLOW, [132, 116, 196]];

/// How long after it is on a search begins, how long it spreads, and how long the way
/// then takes to light up, in seconds.
const BEGINS: f32 = 0.5;
const SPREADS: f32 = 2.8;
const LIGHTS: f32 = 0.9;
/// How long a tick is shown.
const BEAT: f32 = 2.6;

/// A way looked for: each tile that was looked at, in order, with what it costs from
/// the goal, and how many those are with the ones in the dark; the gates between the
/// chunks; and the way, from who walks it on.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    pub seen: Vec<((i32, i32), u32)>,
    pub tried: usize,
    pub gates: Vec<(i32, i32)>,
    pub way: Vec<(i32, i32)>,
}

impl Search {
    /// Whether it still goes on, or is hardly over, `age` seconds after it is shown.
    pub(crate) fn goes_on(age: f32) -> bool {
        age < BEGINS + SPREADS + LIGHTS
    }

    /// The middle of the way, and how many tiles wide and high it is.
    pub(crate) fn round(&self) -> ((f32, f32), (f32, f32)) {
        let ends = |of: fn(&(i32, i32)) -> i32| {
            let all = || self.way.iter().map(of);
            (all().min().unwrap_or(0), all().max().unwrap_or(0))
        };
        let (x, y) = (ends(|at| at.0), ends(|at| at.1));
        let middle = ((x.0 + x.1) as f32 / 2.0, (y.0 + y.1) as f32 / 2.0);
        (middle, ((x.1 - x.0 + 1) as f32, (y.1 - y.0 + 1) as f32))
    }

    /// How much of what was looked at is shown, of all; and of the way.
    fn shown(&self, age: f32) -> (f32, f32) {
        let spread = ((age - BEGINS) / SPREADS).clamp(0.0, 1.0);
        let lit = ((age - BEGINS - SPREADS) / LIGHTS).clamp(0.0, 1.0);
        // Slow at first, as it is but a few tiles, and then a flood.
        (spread * (0.4 + 0.6 * spread), lit)
    }
}

/// A mind: whose; how many rules it has and how many senses they read; which rule
/// reads which; and the rules it weighed the most, each by its place, its name and
/// what it weighed.
#[derive(Clone, Debug, PartialEq)]
pub struct Mind {
    pub who: u32,
    pub rules: u16,
    pub senses: u16,
    pub wires: Vec<(u16, u16)>,
    pub wants: Vec<(u16, String, i64)>,
}

/// From one colour to another, `share` of the way.
fn between(from: [u8; 3], to: [u8; 3], share: f32) -> [u8; 3] {
    let at = |nth: usize| {
        let (from, to) = (f32::from(from[nth]), f32::from(to[nth]));
        (from + (to - from) * share.clamp(0.0, 1.0)) as u8
    };
    [at(0), at(1), at(2)]
}

fn faint([r, g, b]: [u8; 3], share: f32) -> [u8; 4] {
    [r, g, b, (share.clamp(0.0, 1.0) * 255.0) as u8]
}

/// Over the map, as `camera` sees it on a screen of `size`: `search` spreading from
/// where it goes, tile after tile as they were looked at, and then the way.
pub(crate) fn searched(
    overlay: &mut Overlay,
    search: &Search,
    (camera, size): (&Camera, (f32, f32)),
    age: f32,
) {
    let side = camera.zoom;
    let k = unit(size) * FONT;
    let pixel = |at: (f32, f32)| {
        (
            (at.0 - camera.center.0) * side + size.0 / 2.0,
            (at.1 - camera.center.1) * side + size.1 / 2.0,
        )
    };
    let (spread, lit) = search.shown(age);
    let all = search.seen.len() as f32;
    let many = all * spread;
    let most = search.seen.iter().map(|it| it.1).max().unwrap_or(1).max(1) as f32;
    let thin = (side / 24.0).max(1.0);
    // All else in the half dark meanwhile, till it is walked.
    let over = ((age - BEGINS - SPREADS - LIGHTS) / 1.2).clamp(0.0, 1.0);
    let veil = eased_in(age, 0.0, BEGINS) * (1.0 - 0.6 * over);
    overlay.fill((0.0, 0.0), size, [14, 10, 24, (150.0 * veil) as u8]);
    let seen = search.seen.iter().take(many as usize).enumerate();
    let seen = seen.map(|(nth, &(at, cost))| (nth, at, cost, pixel((at.0 as f32, at.1 as f32))));
    let seen = seen
        .filter(|&(.., (left, top))| left > -side && top > -side && left < size.0 && top < size.1);
    for (nth, (x, y), cost, (left, top)) in seen {
        let share = cost as f32 / most;
        let color = if share < 0.5 {
            between(LAMP, GLOW, share * 2.0)
        } else {
            between(GLOW, DEEP, share * 2.0 - 1.0)
        };
        // Bright as it is looked at, and then it dims for the way to be seen.
        let fresh = (1.0 - (many - nth as f32) / (all * 0.06).max(6.0)).clamp(0.0, 1.0);
        let fresh = fresh * (1.0 - lit);
        let glow = 0.5 + 0.4 * fresh - 0.2 * lit;
        let gap = thin * (1.0 - fresh);
        let (at, wide) = ((left + gap, top + gap), side - gap * 2.0);
        overlay.fill(at, (wide, wide), faint(color, glow));
        // Where one chunk ends and the next begins.
        let edge = faint(GLOW, 0.4);
        if x.rem_euclid(16) == 0 {
            overlay.fill((left, top), (thin, side), edge);
        }
        if y.rem_euclid(16) == 0 {
            overlay.fill((left, top), (side, thin), edge);
        }
    }
    // The gates of the chunks, as it comes by.
    let first = search.seen.first().map_or((0, 0), |it| it.0);
    let far = search.round().1;
    let reach = far.0.max(far.1) * spread * 1.2;
    for &(x, y) in &search.gates {
        let off = ((x - first.0) as f32).hypot((y - first.1) as f32);
        if age > BEGINS && off < reach {
            let at = pixel((x as f32 + 0.5, y as f32 + 0.5));
            let wide = side * 0.2;
            for (grown, ink) in [(thin, EDGE), (0.0, faint(GLOW, 0.9))] {
                let half = wide / 2.0 + grown;
                overlay.fill((at.0 - half, at.1 - half), (half * 2.0, half * 2.0), ink);
            }
        }
    }
    let middle = |at: &(i32, i32)| pixel((at.0 as f32 + 0.5, at.1 as f32 + 0.5));
    // The way, lit from who walks it, and lights that run along it.
    let steps = search.way.len().saturating_sub(1).max(1) as f32;
    for (rim, ink) in [(2.0, EDGE), (0.0, faint(LAMP, 1.0))] {
        for (nth, pair) in search.way.windows(2).enumerate() {
            let share = (lit * steps - nth as f32).clamp(0.0, 1.0);
            let (from, to) = (middle(&pair[0]), middle(&pair[1]));
            if share > 0.0 {
                line(overlay, from, to, side * 0.14 + rim * thin, share, ink);
            }
        }
    }
    if lit >= 1.0 {
        for nth in 0..3_u8 {
            let along = (age * 0.45 + f32::from(nth) / 3.0).fract() * steps;
            let on = along as usize;
            let pair = search.way.get(on).zip(search.way.get(on + 1));
            pair.into_iter().for_each(|(from, to)| {
                let (from, to, part) = (middle(from), middle(to), along.fract());
                let at = (
                    from.0 + (to.0 - from.0) * part,
                    from.1 + (to.1 - from.1) * part,
                );
                let wide = side * 0.26;
                let corner = (at.0 - wide / 2.0, at.1 - wide / 2.0);
                overlay.fill(corner, (wide, wide), [255, 236, 190, 255]);
            });
        }
    }
    // Where it goes: a ring that beats, from the first.
    let goal = middle(&first);
    let half = side * (0.5 + 0.08 * (age * 5.0).sin()) * popped(age, 0.1);
    let ink = faint(LAMP, 1.0);
    let thick = 1.5 * k;
    for (at, wide) in [
        ((goal.0 - half, goal.1 - half), (half * 2.0, thick)),
        ((goal.0 - half, goal.1 + half - thick), (half * 2.0, thick)),
        ((goal.0 - half, goal.1 - half), (thick, half * 2.0)),
        ((goal.0 + half - thick, goal.1 - half), (thick, half * 2.0)),
    ] {
        overlay.fill(at, wide, ink);
    }
}

/// Beside it: what a step costs each way, and how many tiles were tried and how many
/// steps it is, counting up as it goes.
pub(super) fn costs(overlay: &mut Overlay, search: &Search, area: Rect, k: f32, age: f32) {
    // As its picture comes in a little after the map.
    let (spread, lit) = search.shown(age + 0.45);
    let each = 20.0 * k;
    for nth in 0..9_u8 {
        let (x, y) = (nth % 3, nth / 3);
        let at = (
            area.x + f32::from(x) * (each + k),
            area.y + f32::from(y) * (each + k),
        );
        let own = nth == 4;
        let pop = popped(
            age,
            0.3 + if own {
                0.0
            } else {
                0.1 + f32::from(nth) * 0.06
            },
        );
        if pop <= 0.0 {
            continue;
        }
        let corner = nth % 2 == 0;
        let color = if corner { DEEP } else { GLOW };
        // One after another lights, as it looks about.
        let on = (age * 6.0) as usize % 9 == usize::from(nth);
        let ink = if own {
            BOX
        } else {
            faint(color, if on { 0.75 } else { 0.4 })
        };
        rounded(overlay, at, (each, each), 2.0 * k, ink);
        let middle = (at.0 + each / 2.0, at.1 + each / 2.0);
        if own {
            somebody(overlay, (middle.0, middle.1 + 6.0 * k), 1.2 * k, LAMP, age);
        } else {
            let told = if corner { "14" } else { "10" };
            let scale = k * pop.min(1.0);
            let at = (middle.0, middle.1 - CELL.1 * scale / 2.0);
            rimmed(overlay, at, scale, INK, told);
        }
    }
    let x = area.x + each * 3.0 + 12.0 * k;
    let steps = search.way.len().saturating_sub(1) as f32;
    let told = [
        (search.tried as f32 * spread, say("tiles tried"), spread),
        (steps * lit, say("steps"), lit),
    ];
    for (nth, (count, name, share)) in (0_u8..).zip(told) {
        let y = area.y + f32::from(nth) * 32.0 * k;
        let large = 2.0 * k;
        let count = (count as usize).to_string();
        overlay.text((x, y), large, INK, &count);
        let by = x + wide(&count, large) + 5.0 * k;
        overlay.text((by, y + 8.0 * k), k, FAINT, &name);
        let long = area.x + area.w - x;
        overlay.fill((x, y + 23.0 * k), (long, 2.0 * k), TRACE);
        overlay.fill((x, y + 23.0 * k), (long * share, 2.0 * k), GOLD);
    }
}

/// A mind as lights: a row for each rule, a light wherever it reads a sense; they fire
/// as it senses, and the rules it weighs the most light up, the first what it does.
pub(super) fn mind(
    overlay: &mut Overlay,
    mind: &Mind,
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = 34.0 * k;
    let foot = mind.wants.len() as f32 * 15.0 * k + 6.0 * k;
    let gutter = 14.0 * k;
    let field = Rect {
        x: area.x + size + 14.0 * k,
        y: area.y + 2.0 * k,
        w: area.w - size - 14.0 * k - gutter,
        h: area.h - foot - 4.0 * k,
    };
    let at = (area.x + size / 2.0 + 2.0 * k, field.y + field.h / 2.0);
    face(overlay, faces, mind.who, "", at, size, k, (age, 0.1));
    let ground = (field.x - 2.0 * k, field.y - 2.0 * k);
    let whole = (field.w + 4.0 * k, field.h + 4.0 * k);
    rounded(overlay, ground, whole, 2.0 * k, DIM);
    let each = (
        field.w / f32::from(mind.senses.max(1)),
        field.h / f32::from(mind.rules.max(1)),
    );
    // What it senses comes in from it, all along the field.
    let sweep = (age - 0.5) / 1.9;
    for nth in 0..7_u8 {
        let along = (age * 1.4 + f32::from(nth) * 0.37).fract();
        let down = f32::from(nth) / 6.0 - 0.5;
        let from = (at.0 + size * 0.6, at.1 + down * size * 0.5);
        let to = (field.x - 2.0 * k, field.y + field.h * (down + 0.5));
        let dot = (
            from.0 + (to.0 - from.0) * along,
            from.1 + (to.1 - from.1) * along,
        );
        overlay.fill(dot, (1.5 * k, 1.5 * k), faint(LAMP, popped(age, 0.3)));
    }
    for sense in 0..=mind.senses {
        let x = field.x + f32::from(sense) * each.0 - each.0 * 0.14;
        overlay.fill((x, field.y), (1.0, field.h), faint(DEEP, 0.16));
    }
    let won = age > 2.5;
    // What makes it want that most: down from each sense the first of them reads.
    let first = mind.wants.first().map_or(0, |want| want.0);
    for &(row, sense) in mind.wires.iter().filter(|wire| won && wire.0 == first) {
        let high = f32::from(row) * each.1 * eased_in(age, 2.5, 0.4);
        let x = field.x + f32::from(sense) * each.0;
        overlay.fill((x, field.y), (each.0 * 0.72, high), faint(LAMP, 0.22));
    }
    for (nth, &(row, _, _)) in mind.wants.iter().enumerate().filter(|_| won) {
        let color = [LAMP, LESS[0], LESS[1]][nth.min(2)];
        let share = eased_in(age, 2.5 + nth as f32 * 0.2, 0.3);
        let y = field.y + f32::from(row) * each.1;
        overlay.fill((field.x, y), (field.w * share, each.1), faint(color, 0.35));
    }
    let blinks = (age * 5.0) as u32;
    for (nth, &(row, sense)) in (0_u32..).zip(&mind.wires) {
        let along = (f32::from(sense) + 0.5) / f32::from(mind.senses.max(1));
        // It fires as the sweep comes by, and now and then after.
        let since = sweep - along;
        if since < 0.0 {
            continue;
        }
        let again = mixed(nth.wrapping_mul(7919) ^ blinks).is_multiple_of(9);
        let hot = (1.0 - since * 4.0).max(if again { 0.7 } else { 0.0 });
        let place = mind.wants.iter().position(|want| want.0 == row);
        let place = place.filter(|_| won);
        let color = match place {
            Some(nth) => [[255, 214, 130], LESS[0], LESS[1]][nth.min(2)],
            None => between([112, 102, 186], [150, 236, 208], hot),
        };
        let glow = if place.is_some() {
            1.0
        } else {
            0.7 + 0.3 * hot
        };
        let wide = ((each.0 * 0.72).max(k), (each.1 * 0.8).max(k));
        let corner = (
            field.x + f32::from(sense) * each.0,
            field.y + f32::from(row) * each.1,
        );
        overlay.fill(corner, wide, faint(color, glow));
    }
    if (0.0..1.0).contains(&sweep) {
        let x = field.x + field.w * sweep;
        overlay.fill((x, field.y), (k, field.h), [255, 236, 190, 150]);
    }
    // From each that it weighed, out and down to its name, and how much that was.
    let most = mind.wants.iter().map(|it| it.2).max().unwrap_or(1).max(1) as f32;
    for (nth, (row, name, score)) in mind.wants.iter().enumerate() {
        let color = [LAMP, LESS[0], LESS[1]][nth.min(2)];
        let ink = faint(color, 1.0);
        let share = eased_in(age, 2.7 + nth as f32 * 0.25, 0.4);
        let from = field.y + (f32::from(*row) + 0.5) * each.1;
        let down = area.y + area.h - foot + 10.0 * k + nth as f32 * 15.0 * k;
        let out = field.x + field.w + (9.0 - nth as f32 * 3.0) * k;
        if share <= 0.0 {
            continue;
        }
        overlay.fill((field.x + field.w, from), (out - field.x - field.w, k), ink);
        overlay.fill((out, from), (k, (down - from) * share), ink);
        // Of what it wants the most: a bare number says nothing (D-686).
        let told = format!("{:.0}%", (*score as f32).max(0.0) / most * 100.0 * share);
        let right = field.x + field.w - 2.0 * k - wide(&told, 1.2 * k);
        if share >= 1.0 {
            let to = field.x + field.w;
            overlay.fill((to, down), (out - to, k), ink);
        }
        let top = down - 5.0 * k;
        overlay.text(
            (area.x, top),
            1.2 * k,
            if nth == 0 { INK } else { FAINT },
            name,
        );
        overlay.text((right, top), 1.2 * k, ink, &told);
        let from = area.x + wide(name, 1.2 * k) + 6.0 * k;
        let room = (right - 5.0 * k - from).max(0.0);
        let long = room * (*score).max(0) as f32 / most * share;
        bar(overlay, (from, top), (long, 8.0 * k), ink, (k, age));
    }
}

/// A tick after another: the world as it is in the middle, read by all that run, each a
/// light on the ring, and what each has written coming back to make the next.
pub(super) fn tick(
    overlay: &mut Overlay,
    (now, systems): (u64, &[(String, Vec<bool>)]),
    area: Rect,
    k: f32,
    age: f32,
) {
    let middle = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let names = systems.iter().map(|it| wide(&it.0, k)).fold(0.0, f32::max);
    let across = (area.w / 2.0 - names - 8.0 * k).max(30.0 * k);
    let far = (across, (area.h / 2.0 - 12.0 * k).min(across).max(20.0 * k));
    let since = (age - 0.7).max(0.0);
    let (beat, part) = ((since / BEAT) as usize, (since % BEAT) / BEAT);
    let many = systems.len().max(1) as f32;
    let place = |nth: usize, share: f32| {
        let turn = nth as f32 / many * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        (
            middle.0 + turn.cos() * far.0 * share,
            middle.1 + turn.sin() * far.1 * share,
        )
    };
    let mut dot = |at: (f32, f32), wide: f32, ink: [u8; 4]| {
        overlay.fill((at.0 - wide / 2.0, at.1 - wide / 2.0), (wide, wide), ink);
    };
    for (nth, (_, runs)) in systems.iter().enumerate() {
        let pop = popped(age, 0.2 + nth as f32 / many * 0.5).max(0.0);
        let run = runs.get(beat % runs.len().max(1)).is_some_and(|&run| run);
        // One after another round the ring, and all at work at once.
        let late = nth as f32 / many * 0.3;
        let read = ((part - 0.05 - late) / 0.14).clamp(0.0, 1.0);
        let wrote = ((part - 0.72) / 0.2).clamp(0.0, 1.0);
        let works = run && read >= 1.0 && wrote <= 0.0;
        let (at, wide) = (place(nth, 1.0), 7.0 * k * pop);
        dot(at, wide + 2.0 * k * pop, EDGE);
        let shakes = 1.0 + 0.15 * (age * 18.0 + nth as f32).sin();
        let (wide, ink) = match (works, run) {
            (true, _) => (wide * shakes, faint(LAMP, 1.0)),
            (_, true) => (wide, [88, 74, 62, 255]),
            _ => (wide, BOX),
        };
        dot(at, wide, ink);
        if !run || age < 0.7 {
            continue;
        }
        // What it works on runs to and fro meanwhile.
        for more in 0..3_u8 {
            let along = (age * 0.7 + f32::from(more) / 3.0 + nth as f32 * 0.13).fract();
            if works {
                dot(place(nth, 0.34 + 0.58 * along), 1.3 * k, faint(GLOW, 0.45));
            }
        }
        if read > 0.0 && read < 1.0 {
            dot(place(nth, 0.3 + 0.62 * read), 2.0 * k, faint(GLOW, 1.0));
        }
        if wrote > 0.0 && wrote < 1.0 {
            dot(place(nth, 0.95 - 0.65 * wrote), 2.0 * k, faint(LAMP, 1.0));
        }
    }
    // A few of them named, others each tick.
    for (nth, (name, _)) in systems.iter().enumerate() {
        let named = (nth + beat * 3) % 8 == 0;
        if !named || age < 0.9 {
            continue;
        }
        let (x, y) = place(nth, 1.0);
        let off = (x - middle.0) / far.0;
        // Beside it, or, at the head and the foot, in from it.
        let text = wide(name, k);
        let x = match off {
            off if off > 0.25 => x + 7.0 * k,
            off if off < -0.25 => x - 7.0 * k - text,
            _ => x - text / 2.0,
        };
        let y = if off.abs() > 0.25 {
            y - 4.0 * k
        } else {
            y + if y < middle.1 { 6.0 } else { -14.0 } * k
        };
        overlay.text((x, y), k, INK, name);
    }
    // The world, and the next once all have written.
    let next = part > 0.94;
    let told = now + beat as u64 + u64::from(next);
    let beats = 1.0 + 0.25 * (1.0 - ((part + 0.06) % 1.0) / 0.12).max(0.0);
    let (w, h) = (54.0 * k * beats.min(1.2), 26.0 * k * beats.min(1.2));
    let corner = (middle.0 - w / 2.0, middle.1 - h / 2.0);
    let rim = (corner.0 - 1.5 * k, corner.1 - 1.5 * k);
    rounded(overlay, rim, (w + 3.0 * k, h + 3.0 * k), 3.0 * k, GOLD);
    rounded(overlay, corner, (w, h), 2.0 * k, BOX);
    let tick = say("TICK");
    let small = (middle.0 - wide(&tick, k) / 2.0, middle.1 - 9.0 * k);
    overlay.text(small, k, FAINT, &tick);
    let told = told.to_string();
    let scale = (1.3 * k).min(48.0 * k / wide(&told, 1.0));
    let at = (middle.0 - wide(&told, scale) / 2.0, middle.1 + k);
    overlay.text(at, scale, [255, 214, 130, 255], &told);
}

/// The core in the middle, its ports to either side, and what is made for each
/// plugged into it, one after another.
pub(super) fn ports(
    overlay: &mut Overlay,
    ports: &[(String, Vec<String>)],
    area: Rect,
    k: f32,
    age: f32,
) {
    let core = (62.0 * k, area.h - 8.0 * k);
    let left = (area.x + (area.w - core.0) / 2.0, area.y + 4.0 * k);
    let middle = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let pop = popped(age, 0.1);
    let rim = (left.0 - 1.5 * k, left.1 - 1.5 * k);
    rounded(
        overlay,
        rim,
        (core.0 + 3.0 * k, core.1 + 3.0 * k),
        4.0 * k,
        GOLD,
    );
    rounded(overlay, left, core, 3.0 * k, BOX);
    let halves = ports.len().div_ceil(2);
    let named = ports.iter().flat_map(|port| &port.1);
    let broad = named.map(|name| wide(name, k)).fold(0.0, f32::max) + 8.0 * k;
    for (nth, (port, plugs)) in ports.iter().enumerate() {
        let east = nth >= halves;
        let way = if east { 1.0 } else { -1.0 };
        let (row, of) = if east {
            (nth - halves, ports.len() - halves)
        } else {
            (nth, halves)
        };
        let y = area.y + area.h * (row as f32 + 0.5) / of.max(1) as f32;
        let edge = middle.0 + way * core.0 / 2.0;
        // The box of it, so wide from `x` on its own side.
        let mut boxed = |from: f32, (w, h): (f32, f32), y: f32, ink: [u8; 4]| {
            let x = if east { from } else { from - w };
            let rim = (x - k, y - h / 2.0 - k);
            rounded(overlay, rim, (w + 2.0 * k, h + 2.0 * k), 2.0 * k, EDGE);
            rounded(overlay, (x, y - h / 2.0), (w, h), 1.5 * k, ink);
        };
        // The socket, lit once something is in it.
        let comes = |plug: usize| 0.9 + nth as f32 * 0.35 + plug as f32 * 0.2;
        let on = age > comes(0) + 0.4;
        let socket = if on { faint(GLOW, 1.0) } else { BOX };
        boxed(edge, (5.0 * k, 24.0 * k), y, [74, 64, 90, 255]);
        boxed(edge + way * 5.0 * k, (3.0 * k, 10.0 * k), y, socket);
        let high = 14.0 * k;
        for (plug, _) in plugs.iter().enumerate() {
            // In from its side, and it strikes home.
            let come = popped(age, comes(plug)).min(1.05);
            let (from, down) = plugged(edge, way, (plug, plugs.len()), (y, k, come));
            if come > 0.0 {
                boxed(from - way * 9.0 * k, (9.0 * k, 3.0 * k), down, GOLD);
                boxed(from, (broad, high), down, [104, 70, 46, 255]);
            }
        }
        for (plug, name) in plugs.iter().enumerate() {
            let come = popped(age, comes(plug)).min(1.05);
            if come <= 0.0 {
                continue;
            }
            let (from, down) = plugged(edge, way, (plug, plugs.len()), (y, k, come));
            let x = from + way * broad / 2.0 - wide(name, k) / 2.0;
            overlay.text((x, down - 3.5 * k), k, [255, 228, 168, 255], name);
            // A spark as it does.
            let spark = age - comes(plug) - 0.2;
            if (0.0..0.35).contains(&spark) {
                for ray in 0..6_u8 {
                    let turn = f32::from(ray) / 6.0 * std::f32::consts::TAU;
                    let far = spark * 50.0 * k;
                    let at = (from + turn.cos() * far, down + turn.sin() * far);
                    overlay.fill(at, (2.0 * k, 2.0 * k), [255, 236, 190, 230]);
                }
            }
        }
        // What goes in and out by it, within.
        if on {
            let along = (age * 0.8 + nth as f32 * 0.3).fract();
            let along = if nth % 2 == 0 { along } else { 1.0 - along };
            let at = (edge + (middle.0 - edge) * along, y + (middle.1 - y) * along);
            line(overlay, (edge, y), middle, k, 1.0, faint(GLOW, 0.3));
            overlay.fill((at.0 - k, at.1 - k), (3.0 * k, 3.0 * k), faint(LAMP, 1.0));
        }
        let text = wide(port, k);
        let x = if east {
            edge + 11.0 * k
        } else {
            edge - 11.0 * k - text
        };
        let top = y - (plugs.len().max(1) as f32 * 8.5 + 10.0) * k;
        overlay.text((x, top), k, FAINT, port);
    }
    // The colony itself, who knows of none of it.
    let side = 30.0 * k;
    let corner = (middle.0 - side / 2.0, middle.1 - side / 2.0);
    rounded(overlay, corner, (side, side), 4.0 * k, DIM);
    let hop = (age * 4.0).sin().abs() * 2.0 * k;
    let feet = (middle.0, middle.1 + 11.0 * k - hop);
    somebody(overlay, feet, 2.0 * k * pop.max(0.1), LAMP, age);
    rimmed(
        overlay,
        (middle.0, left.1 + 5.0 * k),
        1.2 * k,
        INK,
        &say("CORE"),
    );
    let under = (middle.0, left.1 + core.1 - 13.0 * k);
    rimmed(overlay, under, k, FAINT, &say("rules"));
}

/// Where a plug is, the `nth` of how many of a port on the edge `edge`, at `y`: its near
/// side, `come` of its way in, and its middle down.
fn plugged(
    edge: f32,
    way: f32,
    (nth, many): (usize, usize),
    (y, k, come): (f32, f32, f32),
) -> (f32, f32) {
    let off = (1.0 - come) * 60.0 * k;
    let down = y + (nth as f32 - (many as f32 - 1.0) / 2.0) * 17.0 * k;
    (edge + way * (17.0 * k + off), down)
}
