//! How the channel and the alerts are drawn (D-540, D-541): bars above and
//! below, as a film has them, the words along the foot, what has been in a
//! line that runs by, and each alert in a box, with a ring where it is.

use crate::broadcast::{ALERT_LASTS, Again, Alert, Director, Shot, Travel};
use crate::card::{self, Faces, eased_in, popped, rimmed};
use crate::variety;
use antwika_gui::{CELL, FONT, Rect, cut, unit, wrap};
use antwika_render_wgpu::appearance::Tone;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::{Overlay, PATTERNS};
use antwika_render_wgpu::tongue::{fill, say};

/// How many letters a second the words are written at.
const WRITES: f32 = 56.0;
/// How long after the first word on a thing it is at its height, in seconds.
const HITS: f32 = 0.8;
/// How far the line that runs by goes in a second, in letters.
const RUNS: f32 = 7.0;

/// The colour of a tone.
fn color(tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Plain => [120, 190, 200],
        Tone::Tense => [230, 80, 70],
        Tone::Sad => [120, 140, 200],
        Tone::Funny => [240, 200, 80],
        Tone::Warm => [240, 150, 100],
        Tone::Grand => [190, 140, 230],
    }
}

fn opaque([r, g, b]: [u8; 3], share: f32) -> [u8; 4] {
    [r, g, b, (share.clamp(0.0, 1.0) * 255.0) as u8]
}

/// How wide `text` is drawn at `scale`.
fn wide(text: &str, scale: f32) -> f32 {
    card::wide(text, scale)
}

/// The channel as `director` has it, over a screen of `size` pixels: a news
/// channel's bars and strips, the words of what is on with the face of whom it
/// is about, its picture if it has one, and what pops up over it; `clock` is
/// the world's and `place` where it looks; `faces` the tile each is drawn as.
pub fn channel(
    overlay: &mut Overlay,
    director: &Director,
    size: (f32, f32),
    name: &str,
    clock: &str,
    place: &str,
    faces: Faces<'_>,
) {
    let k = unit(size) * FONT;
    let on = (director.age / 0.8).clamp(0.0, 1.0);
    let shot = director.shot();
    let tone = shot.map_or(Tone::Plain, |shot| shot.tone);
    let seen = director.camera().filter(|_| director.dark() <= 0.0);
    shot.zip(seen)
        .into_iter()
        .for_each(|(shot, (camera, _))| about(overlay, shot, &camera, (size, k), faces));
    let dark = (director.dark() * 235.0) as u8;
    overlay.fill((0.0, 0.0), size, [10, 8, 16, dark]);
    shot.into_iter()
        .for_each(|shot| struck(overlay, shot, size, k));
    // The bars, sliding in: the channel's above, what has been along the lower.
    let bar = (18.0 * k * on).round();
    let black = [6, 6, 10, 255];
    let first = overlay.quads().len();
    overlay.fill((0.0, 0.0), (size.0, bar), black);
    overlay.fill((0.0, size.1 - bar), (size.0, bar), black);
    if on < 1.0 {
        return;
    }
    // All the way in, the wall of the studio hides the rest (D-718).
    if shot.is_some_and(|shot| shot.away() >= 1.0 && shot.page().is_some()) {
        overlay.cover(first);
    }
    header(overlay, director, (size, bar, k), name, clock, place);
    ticker(overlay, director, (size, bar, k));
    shot.into_iter().for_each(|shot| {
        studio(
            overlay,
            (shot, director.nth()),
            (size, bar, k),
            color(tone),
            faces,
        )
    });
    shot.into_iter()
        .for_each(|shot| pictured(overlay, shot, (size, bar, k), color(tone), faces));
    shot.into_iter()
        .for_each(|shot| words(overlay, shot, (size, bar, k), color(tone), faces));
    spliced(overlay, director.covered(), size);
    director
        .travel()
        .into_iter()
        .for_each(|travel| dive(overlay, travel, (size, bar, k)));
}

/// Along the top: on air, blinking, whose channel, and where and when it is.
fn header(
    overlay: &mut Overlay,
    director: &Director,
    (size, bar, k): ((f32, f32), f32, f32),
    name: &str,
    clock: &str,
    place: &str,
) {
    let pad = 6.0 * k;
    let row = (bar - 7.0 * k) / 2.0;
    let lit = director.age.fract() < 0.6;
    let red = if lit {
        [214, 36, 40, 255]
    } else {
        [140, 26, 30, 255]
    };
    let live = say("LIVE");
    let badge = wide(&live, k) + 8.0 * k;
    overlay.fill((0.0, 0.0), (badge, bar), red);
    overlay.text((4.0 * k, row), k, [255, 255, 255, 255], &live);
    let channel = name.to_uppercase();
    overlay.text((badge + pad, row), k, [245, 225, 170, 255], &channel);
    let left = badge + pad * 2.0 + wide(&channel, k);
    let right = format!("{place}   {clock}");
    let from = size.0 - pad - wide(&right, k);
    // On a phone, under it, where there is no room beside.
    let at = if from < left {
        overlay.fill((0.0, bar), (size.0, bar), [6, 6, 10, 170]);
        (pad, bar + row)
    } else {
        (from, row)
    };
    overlay.text(at, k, [210, 210, 222, 255], &right);
}

/// Where along the top there is room for a small sign (D-625), beside what is told
/// there of `place` and `clock`, and not over it: left of it, as far as it mostly
/// goes, so that it does not shift with each letter; on a phone, in the corner over it;
/// and with no room there, in the corner under the bar.
pub(crate) fn nook(size: (f32, f32), name: &str, clock: &str, place: &str) -> Rect {
    let k = unit(size) * FONT;
    let (pad, side, letter) = (6.0 * k, 11.0 * k, CELL.0 * k);
    let bar = (18.0 * k).round();
    let left = wide(&say("LIVE"), k) + 8.0 * k + pad * 2.0 + wide(&name.to_uppercase(), k);
    let told = wide(&format!("{place}   {clock}"), k);
    let corner = size.0 - pad - side;
    let steps = 8.0 * letter;
    let beside = corner - pad - (told / steps).ceil() * steps;
    let row = (bar - side) / 2.0;
    let (x, y) = if size.0 - pad - told < left {
        (corner, row)
    } else if beside >= left {
        (beside, row)
    } else {
        (corner, bar + 2.0 * k)
    };
    Rect {
        x,
        y,
        w: side,
        h: side,
    }
}

/// Along the foot: what has been, running by.
fn ticker(overlay: &mut Overlay, director: &Director, (size, bar, k): ((f32, f32), f32, f32)) {
    let letter = CELL.0 * k;
    let row = size.1 - bar + (bar - 7.0 * k) / 2.0;
    let mut headlines = director.headlines();
    headlines.truncate(8);
    if !headlines.is_empty() {
        let line = format!("{}   *   ", headlines.join("   *   "));
        let letters = antwika_gui::cells(&line);
        let gone = (director.age * RUNS) % letters as f32;
        let across = (size.0 / letter).ceil() as usize + 2;
        let first = gone.floor() as usize;
        let shown = running(&line, first, across);
        overlay.text(
            (-gone.fract() * letter, row),
            k,
            [165, 165, 180, 255],
            &shown,
        );
    }
    let news = say("NEWS");
    let badge = wide(&news, k) + 8.0 * k;
    overlay.fill((0.0, size.1 - bar), (badge, bar), [32, 58, 120, 255]);
    overlay.text((4.0 * k, row), k, [255, 255, 255, 255], &news);
}

/// What is seen of `line`, which goes round without end, from its cell `first` on,
/// `across` of them: one wide letter half gone leaves a space.
fn running(line: &str, first: usize, across: usize) -> String {
    let (mut at, mut shown) = (0, String::new());
    for letter in line.chars().cycle() {
        let wide = antwika_gui::across(letter);
        if at >= first + across {
            break;
        }
        if at >= first {
            shown.push(letter);
        } else if at + wide > first {
            shown.push(' ');
        }
        at += wide;
    }
    shown
}

/// Bands that close over the view from its left and open to its right as it cuts to
/// another moment (D-585), `share` of the way.
fn spliced(overlay: &mut Overlay, (share, closes): (f32, bool), size: (f32, f32)) {
    const BANDS: u8 = 9;
    if share <= 0.0 {
        return;
    }
    let high = size.1 / f32::from(BANDS);
    for band in 0..BANDS {
        // One after another, all of them there at the end.
        let late = f32::from(band % 3) * 0.12;
        let along = ((share - late) / (1.0 - late)).clamp(0.0, 1.0);
        let along = if share >= 1.0 { 1.0 } else { along };
        let wide = along * size.0;
        let from = if closes { 0.0 } else { size.0 - wide };
        let ink = [16 + band * 2, 14, 26 + band * 2, 255];
        overlay.fill((from, f32::from(band) * high), (wide, high + 1.0), ink);
    }
}

/// What strikes as `shot` begins: a flash and lines rushing in at something
/// tense, and bands sweeping by before a picture or what cuts in (D-546).
fn struck(overlay: &mut Overlay, shot: &Shot, size: (f32, f32), k: f32) {
    let tint = color(shot.tone);
    if shot.tone == Tone::Tense && shot.age < 1.1 {
        let flash = (0.5 - shot.age).max(0.0) * 0.6;
        overlay.fill((0.0, 0.0), size, opaque(tint, flash));
        let share = 1.0 - (shot.age / 1.1);
        let middle = (size.0 / 2.0, size.1 / 2.0);
        for ray in 0..28_u8 {
            // Uneven, and another way each few frames, as if drawn by hand.
            let beat = (shot.age * 14.0) as u32;
            let odd = (u32::from(ray) * 73 + beat * 31) % 17;
            let turn = (f32::from(ray) + odd as f32 / 17.0) / 28.0 * std::f32::consts::TAU;
            let (dx, dy) = (turn.cos() * size.0 * 0.75, turn.sin() * size.1 * 0.75);
            let inner = 0.62 + odd as f32 / 90.0;
            let from = (middle.0 + dx, middle.1 + dy);
            let to = (middle.0 + dx * inner, middle.1 + dy * inner);
            let ink = [255, 255, 255, (share * 190.0) as u8];
            card::line(overlay, from, to, (1.0 + odd as f32 / 8.0) * k, 1.0, ink);
        }
    }
    // Not over what is just about to happen, which was cut to (D-585).
    let swept = (shot.card.is_some() || shot.breaking) && !shot.stood;
    if swept && shot.age < 0.6 {
        const BANDS: usize = 7;
        let high = size.1 / BANDS as f32;
        for band in 0..BANDS {
            let along = (shot.age - band as f32 * 0.03) / 0.36;
            let from = (along - 0.5).max(0.0) * 2.0 * size.0;
            let to = (along * 2.0).clamp(0.0, 1.0) * size.0;
            if to > from {
                let ink = if band % 2 == 0 {
                    opaque(tint, 1.0)
                } else {
                    [22, 20, 34, 255]
                };
                overlay.fill((from, band as f32 * high), (to - from, high + 1.0), ink);
            }
        }
    }
}

/// A sign of warning over whom something is about, its foot at `at` in pixels: it
/// hops, and rings go out from it (D-563).
fn warn(overlay: &mut Overlay, at: (f32, f32), tone: Tone, age: f32, (zoom, k): (f32, f32)) {
    let side = (zoom * 0.62).clamp(12.0 * k, 30.0 * k) * popped(age, 0.0).max(0.05);
    let hop = (age * 7.0).sin().abs() * 3.0 * k;
    let foot = at.1 - hop;
    let tint = color(tone);
    // A triangle, row by row, in a dark rim.
    let rows = 11_u8;
    let step = side / f32::from(rows);
    for (grow, ink) in [(1.5 * k, [16, 12, 18, 255]), (0.0, [255, 208, 64, 255])] {
        for row in 0..rows {
            let share = (f32::from(row) + 1.0) / f32::from(rows);
            let w = side * 1.1 * share + grow * 2.0;
            let y = foot - side + f32::from(row) * step - grow;
            overlay.fill((at.0 - w / 2.0, y), (w, step + grow * 2.0), ink);
        }
    }
    let ink = [40, 16, 20, 255];
    let w = side * 0.15;
    overlay.fill((at.0 - w / 2.0, foot - side * 0.64), (w, side * 0.34), ink);
    overlay.fill((at.0 - w / 2.0, foot - side * 0.2), (w, side * 0.13), ink);
    // The ring about the one itself.
    let along = (age * 1.1).fract();
    let half = zoom * (0.55 + 0.75 * along);
    let middle = at.1 + zoom * 0.62;
    let thick = 1.5 * k;
    let ink = opaque(tint, 1.0 - along);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0_f32)];
    for (dx, dy) in corners {
        let (x, y) = (at.0 + dx * half, middle + dy * half);
        let long = half * 0.5;
        overlay.fill((x.min(x - dx * long), y), (long, thick), ink);
        overlay.fill((x, y.min(y - dy * long)), (thick, long), ink);
    }
}

/// Over what is shown again (D-581): that it is, what it was, `told`, and how it
/// goes; and, if it is again and again (D-587), which time it is, in large.
pub(crate) fn replaying(
    overlay: &mut Overlay,
    told: &str,
    (again, tone): (&Again, Tone),
    size: (f32, f32),
) {
    let k = unit(size) * FONT;
    let age = again.age;
    // A flash as it cuts to it, and the lines of an old tape.
    let flash = (1.0 - age / 0.3).clamp(0.0, 1.0);
    overlay.fill((0.0, 0.0), size, [255, 255, 255, (flash * 210.0) as u8]);
    let step = 6.0 * k;
    for row in 0..(size.1 / step) as u32 {
        overlay.fill((0.0, row as f32 * step), (size.0, 1.0 * k), [0, 0, 0, 34]);
    }
    let bar = 26.0 * k;
    let black = [6, 6, 10, 255];
    overlay.fill((0.0, 0.0), (size.0, bar), black);
    overlay.fill((0.0, size.1 - bar), (size.0, bar), black);
    // It blinks, as such do.
    let large = 2.0 * k;
    let y = (bar - CELL.1 * large) / 2.0;
    let mut x = 10.0 * k;
    if ((age * 1.6) as u32).is_multiple_of(2) {
        overlay.fill((x, y + 1.0 * k), (12.0 * k, 12.0 * k), [225, 40, 40, 255]);
    }
    x += 18.0 * k;
    overlay.text((x, y), large, [245, 245, 245, 255], &say("REPLAY"));
    let room = ((size.0 - 16.0 * k) / (CELL.0 * k * 1.2)).max(1.0) as usize;
    let told = cut(told, room);
    let across = wide(&told, k * 1.2);
    let at = (
        (size.0 - across) / 2.0,
        size.1 - bar + (bar - CELL.1 * k * 1.2) / 2.0,
    );
    overlay.text(at, k * 1.2, [245, 230, 190, 255], &told);
    if again.times > 1 {
        let time = f32::from(u8::try_from(again.time).unwrap_or(0));
        let count = format!("X{}", again.time + 1);
        let at = (size.0 - 26.0 * k, bar / 2.0);
        variety::burst(overlay, &count, at, Tone::Grand, (age, 17.0 * k, 40.0 * k));
        // The larger the later.
        let how = (age, (26.0 + time * 9.0) * k, size.0 * 0.86);
        let at = (size.0 / 2.0, bar + 36.0 * k);
        variety::burst(overlay, &again.told, at, tone, how);
    }
}

/// Over the place where something is being built: what it will be, and how far
/// it is (D-575).
pub(crate) fn rising(
    overlay: &mut Overlay,
    built: &crate::deeper::Built,
    camera: &Camera,
    size: (f32, f32),
    faces: Faces<'_>,
) {
    let k = unit(size) * FONT;
    let x = (built.at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0;
    // A place for work is three tiles across: over the whole of it.
    let over = if built.look.is_some() { 1.0 } else { 0.0 };
    let foot = (built.at.1 - over - camera.center.1) * camera.zoom + size.1 / 2.0 - 5.0 * k;
    let icon = built.look.map_or(0.0, |_| 18.0 * k);
    let name = built.name.to_uppercase();
    let w = (wide(&name, k) + icon + 10.0 * k).max(54.0 * k);
    let h = icon.max(10.0 * k) + 11.0 * k;
    let (left, top) = (x - w / 2.0, foot - h);
    overlay.fill((left, top), (w, h), [14, 14, 22, 215]);
    built.look.into_iter().for_each(|look| {
        let corner = (left + 3.0 * k, top + 3.0 * k);
        card::pictured(overlay, faces, look, corner, icon - 2.0 * k);
    });
    let y = top + (h - 8.0 * k - CELL.1 * k) / 2.0;
    overlay.text((left + icon + 5.0 * k, y), k, [245, 230, 190, 255], &name);
    let (room, bar) = (w - 6.0 * k, (left + 3.0 * k, top + h - 6.0 * k));
    overlay.fill(bar, (room, 3.5 * k), [255, 255, 255, 40]);
    overlay.fill(bar, (room * built.done, 3.5 * k), [255, 196, 70, 255]);
}

/// Over those `shot` is about: their names under their feet, and what pops up
/// over the first.
fn about(
    overlay: &mut Overlay,
    shot: &Shot,
    camera: &Camera,
    (size, k): ((f32, f32), f32),
    faces: Faces<'_>,
) {
    let since = shot.age - shot.lands;
    let share = ((since - 0.8) / 0.4)
        .min((7.0 - since) / 0.8)
        .clamp(0.0, 1.0);
    let on_screen = |at: (f32, f32), down: f32| {
        (
            (at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0,
            (at.1 + down - camera.center.1) * camera.zoom + size.1 / 2.0,
        )
    };
    // All is sweet, till it is not (D-603).
    let flat = shot.card.is_none() && !shot.studio;
    if shot.gore >= 0.3 {
        variety::splatter(overlay, shot.gore, (since - HITS, k), size);
    } else if flat && !matches!(shot.tone, Tone::Tense | Tone::Sad) {
        variety::glow(overlay, shot.tone, (since, k), size);
    }
    for (name, at) in shot.names.iter().filter(|_| share > 0.0) {
        let (x, y) = on_screen(*at, 1.08);
        let w = wide(name, k) + 6.0 * k;
        let ink = |color: [u8; 3]| opaque(color, share);
        overlay.fill(
            (x - w / 2.0, y),
            (w, 11.0 * k),
            opaque([14, 14, 22], share * 0.75),
        );
        overlay.text(
            (x - w / 2.0 + 3.0 * k, y + 2.0 * k),
            k,
            ink([245, 230, 190]),
            name,
        );
    }
    // Whom something that cannot wait is about (D-563), till all have seen it.
    let alarmed = shot.tone == Tone::Tense || shot.breaking;
    // What it feels says as much, over the same head (D-587).
    let signs = alarmed && since < 6.0 && shot.feels.is_empty();
    let first = shot.names.first().filter(|_| signs);
    if let Some((_, at)) = first.filter(|_| since > 0.0) {
        warn(
            overlay,
            on_screen(*at, -0.2),
            shot.tone,
            since,
            (camera.zoom, k),
        );
    }
    // What it has made, held up (D-563).
    if let Some((tile, (_, at))) = shot
        .gift
        .and_then(|kind| faces(card::Look::Kind(kind)))
        .zip(shot.names.first())
    {
        let grown = popped(since, 0.5).max(0.0);
        let side = (camera.zoom * 0.72).min(52.0 * k) * grown;
        // Right on its head, however near the view is (D-575, D-610), before a star
        // that turns.
        let (x, y) = on_screen(*at, -0.2 - 0.03 * (since * 3.0).sin());
        let y = y - side * 0.62;
        variety::star(overlay, (x, y), side * 0.86, since * 0.9, grown.min(1.0));
        overlay.icon((x - side / 2.0, y - side / 2.0), (side, side), tile);
    }
    // What it feels, and the one it is at odds with (D-587).
    for (nth, (_, at)) in shot.names.iter().enumerate() {
        let vexed = [String::from("vein")];
        let feels = match nth {
            0 => &shot.feels[..],
            _ if alarmed && !shot.feels.is_empty() => &vexed[..],
            _ => &[],
        };
        let head = on_screen(*at, 0.12);
        // Anew with each line that is said.
        let felt = shot.line().1.min(since - HITS);
        variety::feels(overlay, feels, head, felt, (camera.zoom, k));
    }
    let stamp = shot.stamp.as_ref().zip(shot.names.first());
    if let Some((stamp, (_, at))) = stamp {
        // Over the sign of warning, if there is one, and all of it in view.
        let (x, y) = on_screen(*at, if signs { -1.9 } else { -1.45 });
        let high = if shot.loud() { 38.0 } else { 26.0 } * k;
        let most = size.0
            * if shot.card.is_some() && size.0 > size.1 {
                0.6
            } else {
                0.92
            };
        let half = variety::across(stamp, high, most) / 2.0 + 6.0 * k;
        let x = x.clamp(half, (size.0 - half).max(half));
        let y = y.max(size.1 * 0.16);
        let how = (since - HITS, high, most);
        variety::burst(overlay, stamp, (x, y), shot.tone, how);
    }
    // And one who saw it (D-587).
    if let Some((who, told)) = &shot.gasp {
        let tall = size.1 > size.0;
        let side = size.0.min(size.1) * if tall { 0.24 } else { 0.27 };
        let down = if tall { 0.56 } else { 0.3 };
        let at = (10.0 * k + side * 0.16, size.1 * down);
        let how = (shot.tone, since - HITS - 1.1);
        variety::gasp(overlay, (who.slot, told), (at, side), how, faces);
    }
}

/// The picture of `shot`, if it has one: at the right of a wide screen, along
/// the top of a tall one.
fn pictured(
    overlay: &mut Overlay,
    shot: &Shot,
    (size, bar, k): ((f32, f32), f32, f32),
    tint: [u8; 3],
    faces: Faces<'_>,
) {
    let Some((card, on, (page, _))) = shot.page().filter(|_| !shot.studio) else {
        return;
    };
    let pad = 8.0 * k;
    // One's own is small.
    let own = matches!(card, card::Card::Profile { .. });
    let area = if size.0 > size.1 {
        let w = size.0 * if own { 0.3 } else { 0.44 };
        let h = size.1 * 0.62;
        Rect {
            x: size.0 - w - pad * 1.5,
            y: bar + pad * 2.8,
            w,
            h,
        }
    } else {
        Rect {
            x: pad,
            y: bar * 2.0 + pad,
            w: size.0 - pad * 2.0,
            h: size.1 * 0.38,
        }
    };
    let age = on - shot.lands - 0.45;
    let area = fitted(area, card, shot.since.get(page), k);
    // What changed since it was last shown, along its foot (D-565).
    let area = match shot.since.get(page) {
        Some(since) => card::since(overlay, since, area, k, age),
        None => area,
    };
    card::draw(overlay, card, area, k, age, tint, faces);
}

/// `area`, no higher than `card` and what is told `since` along its foot ask for
/// (D-570).
fn fitted(area: Rect, card: &card::Card, since: Option<&card::Since>, k: f32) -> Rect {
    let foot = since.map_or(
        0.0,
        |since| if since.by.is_empty() { 0.0 } else { 15.0 * k },
    );
    let h = area.h.min(card.high(area.w, k) + foot);
    Rect { h, ..area }
}

/// What is told away from the colony (D-554): a wall slides in over it, with a
/// picture as large as there is room for, one after another, and how many there
/// are along its head; the `nth` thing told.
fn studio(
    overlay: &mut Overlay,
    (shot, nth): (&Shot, usize),
    (size, bar, k): ((f32, f32), f32, f32),
    tint: [u8; 3],
    faces: Faces<'_>,
) {
    let come = shot.away();
    let Some((card, on, (at, many))) = shot.page().filter(|_| come > 0.0) else {
        return;
    };
    let left = size.0 * (1.0 - come);
    let high = size.1 - bar * 2.0;
    overlay.fill((left, bar), (size.0, high), [20, 20, 34, 255]);
    overlay.fill((left - 5.0 * k, bar), (5.0 * k, high), opaque(tint, 1.0));
    // A pattern that goes by, slowly, so that it is never quite still, another behind
    // each thing told (D-677).
    let [r, g, b] = tint;
    let kind = (nth % usize::from(PATTERNS)) as u8;
    let step = [46.0, 62.0, 58.0, 30.0, 44.0][usize::from(kind)];
    let gone = shot.age * 6.0 / step;
    overlay.pattern(
        ((left, bar), (size.0, high)),
        [r, g, b, 9],
        kind,
        (step * k, gone),
    );
    // A beat for each picture, the one that is on lit.
    let pad = 8.0 * k;
    for nth in 0..many {
        let ink = if nth == at {
            opaque(tint, 1.0)
        } else {
            [90, 90, 110, 255]
        };
        let across = 16.0 * k;
        let x = left + pad * 1.5 + nth as f32 * (across + 4.0 * k);
        overlay.fill((x, bar + 5.0 * k), (across, 3.0 * k), ink);
    }
    let tall = size.1 > size.0;
    let foot = if tall { 0.3 } else { 0.27 };
    let w = size.0 - pad * 3.0;
    let across = if tall { w } else { w.min(high * 1.5) };
    let area = Rect {
        x: left + pad * 1.5 + (w - across) / 2.0,
        y: bar + 14.0 * k,
        w: across,
        h: high * (1.0 - foot) - 16.0 * k,
    };
    let since = if at == 0 { on - 0.7 } else { on - 0.1 };
    let k = k * if tall { 1.0 } else { 1.2 };
    // In the middle of what room there is.
    let room = area.h;
    let area = fitted(area, card, shot.since.get(at), k);
    let area = Rect {
        y: area.y + (room - area.h) / 2.0,
        ..area
    };
    let area = match shot.since.get(at) {
        Some(changed) => card::since(overlay, changed, area, k, since),
        None => area,
    };
    card::draw(overlay, card, area, k, since, tint, faces);
}

/// The view on its way to another level (D-544): which it leaves and which it
/// comes to, in large, how far down each is on a scale at the side, and, there,
/// what the place is called.
fn dive(overlay: &mut Overlay, travel: &Travel, (size, bar, k): ((f32, f32), f32, f32)) {
    let along = (travel.age / travel.lasts).clamp(0.0, 1.0);
    let after = travel.age - travel.lasts;
    let share = (travel.age / 0.25).min((1.5 - after) / 0.4).clamp(0.0, 1.0);
    let s = along * along * (3.0 - 2.0 * along);
    let down = travel.to > travel.from;
    let gold = [250, 215, 120];
    // The scale: a mark for each level, the ones between it goes by.
    let (first, last) = (travel.from.min(travel.to), travel.from.max(travel.to));
    let (first, last) = ((first - 1).max(0), last + 1);
    let top = bar + 24.0 * k;
    let high = size.1 - bar * 2.0 - 48.0 * k;
    let step = high / (last - first).max(1) as f32;
    let x = 16.0 * k;
    overlay.fill(
        (0.0, bar),
        (52.0 * k, size.1 - bar * 2.0),
        opaque([10, 10, 18], share * 0.72),
    );
    overlay.fill((x, top), (2.0 * k, high), opaque([120, 120, 140], share));
    let every = ((9.0 * k) / step).ceil().max(1.0) as i32;
    for level in first..=last {
        let y = top + (level - first) as f32 * step;
        let named = level == travel.from || level == travel.to;
        let long = if named { 8.0 } else { 4.0 };
        let ink = if level == travel.to {
            gold
        } else {
            [190, 190, 205]
        };
        overlay.fill((x, y), (long * k, 1.5 * k), opaque(ink, share));
        if named || (level - first) % every == 0 {
            let told = if level == 0 {
                say("sky")
            } else {
                level.to_string()
            };
            overlay.text((x + 11.0 * k, y - 3.0 * k), k, opaque(ink, share), &told);
        }
    }
    let here = travel.from as f32 + (travel.to - travel.from) as f32 * s;
    let y = top + (here - first as f32) * step;
    let dot = 7.0 * k;
    overlay.fill(
        (x - dot / 2.0 + k, y - dot / 2.0),
        (dot, dot),
        opaque([255, 90, 70], share),
    );
    // The number, large: rolling by on the way, and settled there.
    let level = here.round() as i32;
    let called = |level: i32| {
        if level == 0 {
            say("SURFACE")
        } else {
            fill("LEVEL {level}", &[("level", &level.to_string())])
        }
    };
    // After one it is with, small, by the scale: in large it was over all there
    // was to see of a flight (D-587).
    if travel.follows {
        let told = called(level);
        let at = (62.0 * k + wide(&told, 2.0 * k) / 2.0, bar + 10.0 * k);
        rimmed(overlay, at, 2.0 * k, opaque(gold, share), &told);
        return;
    }
    let settled = popped(travel.age, travel.lasts * 0.5).max(0.0);
    let most = (size.0 / (10.0 * CELL.0)).min(6.5 * k);
    let large = if along < 0.5 {
        most * 0.8
    } else {
        most * settled.clamp(0.6, 1.25)
    };
    // Over the middle, where whatever it comes to is seen first (D-626).
    let middle = (size.0 / 2.0 + 14.0 * k, size.1 * 0.24);
    let told = called(if along < 0.5 { level } else { travel.to });
    rimmed(overlay, middle, large, opaque(gold, share), &told);
    let arrows = if down { "v" } else { "^" };
    let beat = (travel.age * 9.0) as usize % 3 + 1;
    let by = (travel.to - travel.from).abs();
    let way = match (down, by) {
        (true, 1) => say("down 1 level"),
        (false, 1) => say("up 1 level"),
        (true, _) => fill("down {by} levels", &[("by", &by.to_string())]),
        (false, _) => fill("up {by} levels", &[("by", &by.to_string())]),
    };
    let way = format!("{0} {way} {0}", arrows.repeat(beat));
    let under = middle.1 + CELL.1 * large + 5.0 * k;
    if along < 1.0 {
        let ink = opaque([235, 235, 245], share);
        // Letters two cells wide are taller, too.
        let tall = told.chars().any(|it| antwika_gui::across(it) > 1);
        let over = 14.0 * k + if tall { 2.0 * large } else { 0.0 };
        rimmed(overlay, (middle.0, middle.1 - over), 1.5 * k, ink, &way);
    }
    if along >= 0.5 && !travel.place.is_empty() {
        let ink = opaque([170, 215, 235], share);
        let most = (size.0 * 0.8 / wide(&travel.place, 1.0)).min(2.2 * k);
        rimmed(overlay, (middle.0, under), most, ink, &travel.place);
    }
}

/// The words of `shot` along the foot of a screen: what it is, how it came
/// to it, and what is said now, written letter by letter, beside the face of
/// whom it is about; names in another colour.
fn words(
    overlay: &mut Overlay,
    shot: &Shot,
    (size, bar, k): ((f32, f32), f32, f32),
    tint: [u8; 3],
    faces: Faces<'_>,
) {
    let since = shot.age - 0.35;
    if since <= 0.0 || shot.lines.is_empty() {
        return;
    }
    let slid = eased_in(since, 0.0, 0.35);
    let (pad, large) = (6.0 * k, 1.5 * k);
    let most = if size.1 > size.0 {
        size.0 - pad * 2.0
    } else {
        size.0 * 0.66
    };
    let known = shot.event.who != antwika_domain::entity::Entity::NONE && !shot.names.is_empty();
    let step = (CELL.1 + 3.0) * large;
    let portrait = if known { step * 2.0 + pad * 1.6 } else { 0.0 };
    let columns = ((most - portrait - pad * 3.0) / (CELL.0 * large)).floor();
    let columns = columns.max(8.0) as usize;
    let (line, age) = shot.line();
    // What is shouted is larger, in as few words as it is (D-587).
    let shouted = |line: &str| line.contains('!') && antwika_gui::cells(line) * 3 <= columns * 4;
    let laid = |line: &str| {
        let grown = if shouted(line) { 1.5 } else { 1.0 };
        let columns = (columns as f32 / grown) as usize;
        (wrap(line, columns.max(6)), grown)
    };
    let (lines, grown) = laid(line);
    // As high as the longest of its lines asks for, all the while.
    let high = shot.lines.iter().map(|line| {
        let (lines, grown) = laid(line);
        lines.len() as f32 * grown
    });
    let least = if known { 2.0 } else { 1.0 };
    let rows = high.fold(least, f32::max);
    let (w, h) = (most, rows * step + pad * 1.6);
    let left = (size.0 - w) / 2.0 - (1.0 - slid) * w * 0.4;
    let top = size.1 - bar - pad * 2.0 - h;
    // The mole looks up from behind it, if there is anything to feel (D-587).
    if !shot.feels.is_empty() || shot.stamp.is_some() {
        let feet = (left + w - 30.0 * k, top);
        variety::mole(overlay, feet, 2.6 * k, shot.tone, since - HITS);
    }
    overlay.fill((left, top), (w, h), [14, 14, 24, (238.0 * slid) as u8]);
    overlay.fill((left, top + h - 2.0 * k), (w, 2.0 * k), opaque(tint, slid));
    if known {
        let speaks = line.starts_with('"');
        // It bobs while it speaks, and nods as something new is said.
        let bob = if speaks {
            (since * 11.0).sin().abs() * 2.0 * k
        } else {
            (1.0 - (age / 0.25).clamp(0.0, 1.0)) * 3.0 * k
        };
        overlay.fill((left, top), (portrait, h), opaque(tint, slid * 0.55));
        let side = portrait.min(h);
        let who = shot.event.who.slot;
        faces(card::Look::One(who)).into_iter().for_each(|tile| {
            overlay.icon((left, top + h - side - bob), (side, side), tile);
        });
    }
    // Over it, strips as a news channel has them: that it cuts in, what it is,
    // and how it came to it.
    let tag = 13.0 * k;
    let mut from = left;
    let mut strip = |told: &str, back: [u8; 4], ink: [u8; 4], scale: f32| {
        let across = wide(told, scale) + pad * 1.6;
        if told.is_empty() || from + across > left + w + 1.0 {
            return;
        }
        overlay.fill((from, top - tag), (across, tag), back);
        let row = (tag - 7.0 * scale) / 2.0;
        overlay.text((from + pad * 0.8, top - tag + row), scale, ink, told);
        from += across;
    };
    let shown = (255.0 * slid) as u8;
    let white = [255, 255, 255, shown];
    let breaking = say("BREAKING");
    let breaking = if shot.breaking { &*breaking } else { "" };
    strip(breaking, [204, 30, 36, shown], white, 1.2 * k);
    strip(
        &shot.title,
        opaque(tint, slid),
        [14, 14, 22, shown],
        1.2 * k,
    );
    strip(
        &shot.link,
        [14, 14, 24, (205.0 * slid) as u8],
        [215, 215, 225, shown],
        k,
    );
    // What it says itself, in another colour; and names, in the tone's.
    let ink = if line.starts_with('"') {
        [250, 225, 160, 255]
    } else {
        [240, 240, 240, 255]
    };
    let bright = |value: u8| value.saturating_add(50);
    let named = [bright(tint[0]), bright(tint[1]), bright(tint[2]), 255];
    let is_name = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let word = word.strip_suffix("'s").unwrap_or(word);
        // In another language what a word ends with may be joined to it.
        let joined = antwika_render_wgpu::tongue::spoken().is_some();
        let mut names = shot.names.iter().filter(|it| !it.0.is_empty());
        names.any(|(name, _)| name == word || (joined && word.starts_with(name)))
    };
    let (large, step) = (large * grown, step * grown);
    let written_for = age.min(since).max(0.0);
    let mut gone = 0_usize;
    for (at, line) in lines.iter().enumerate() {
        let y = top + pad * 0.9 + at as f32 * step;
        let mut x = left + portrait + pad * 1.4;
        for word in line.split_inclusive(' ') {
            let letters = antwika_gui::cells(word);
            let since = written_for - gone as f32 / WRITES;
            let written = (since.max(0.0) * WRITES) as usize;
            gone += letters;
            let told = cut(word, written);
            // It hops as it is said out loud, and stays bright.
            let loud = word.contains('!');
            let hop = if loud {
                (since * 9.0).clamp(0.0, std::f32::consts::PI).sin() * 4.0 * k
            } else {
                0.0
            };
            let ink = match (is_name(word), loud) {
                (true, _) => named,
                (_, true) => [255, 226, 96, 255],
                _ => ink,
            };
            x += overlay.text((x, y - hop), large, ink, &told);
        }
    }
}

/// The alerts `shown`, in boxes under one another from `top` down, in the
/// middle of what is left between `sides` of a screen of `size` pixels (D-544);
/// `key` goes to them. Where each box is, with its place among them.
pub fn alerts(
    overlay: &mut Overlay,
    shown: &[&Alert],
    size: (f32, f32),
    (sides, top): ((f32, f32), f32),
    key: &str,
    faces: Faces<'_>,
) -> Vec<Rect> {
    let k = unit(size) * FONT;
    let pad = 5.0 * k;
    let most = (sides.1 - sides.0 - pad * 2.0).min(320.0 * k);
    let columns = ((most - pad * 3.0) / (CELL.0 * k)).floor().max(8.0) as usize;
    let mut y = top + pad;
    let mut boxes = Vec::new();
    for (at, alert) in shown.iter().enumerate() {
        // In from above, and gone at the end little by little.
        let share = (alert.age / 0.25)
            .min((ALERT_LASTS - alert.age) / 2.0)
            .clamp(0.0, 1.0);
        let more = match alert.more {
            0 => String::new(),
            more => fill(" (and {more} more)", &[("more", &more.to_string())]),
        };
        let mut text = wrap(&format!("{}{more}", alert.text), columns);
        let hint =
            (at == 0 && !antwika_gui::touch()).then(|| fill("{key}: go there", &[("key", key)]));
        let title = alert.title.to_uppercase();
        let across = text.iter().map(|line| wide(line, k)).fold(0.0, f32::max);
        let head = wide(&title, k) + hint.as_ref().map_or(0.0, |hint| wide(hint, k) + pad * 2.0);
        text.insert(0, title);
        let row = (CELL.1 + 3.0) * k;
        // Beside the face of whom it is about (D-563).
        let who = faces(card::Look::One(alert.event.who.slot));
        let h = (text.len() as f32 * row + pad).max(if who.is_some() { 26.0 * k } else { 0.0 });
        let face = if who.is_some() { h } else { 0.0 };
        let w = across.max(head) + pad * 3.0 + face;
        let left = (sides.0 + sides.1 - w) / 2.0;
        // Lit as it comes, to be noticed.
        let lit = (1.0 - alert.age).clamp(0.0, 1.0) * 0.5;
        let tint = color(alert.tone);
        overlay.fill((left, y), (w, h), [14, 14, 22, (225.0 * share) as u8]);
        overlay.fill((left, y), (w, h), opaque(tint, lit));
        overlay.fill((left, y), (2.0 * k, h), opaque(tint, share));
        if let Some(tile) = who.filter(|_| share > 0.3) {
            let corner = (left + 2.0 * k, y);
            overlay.fill(corner, (face, h), opaque(tint, share * 0.45));
            overlay.icon(corner, (face, face), tile);
        }
        for (at, line) in text.iter().enumerate() {
            let ink = if at == 0 { tint } else { [235, 235, 235] };
            let from = (left + pad * 1.6 + face, y + pad * 0.7 + at as f32 * row);
            overlay.text(from, k, opaque(ink, share), line);
        }
        hint.map(|hint| {
            let from = (left + w - pad - wide(&hint, k), y + pad * 0.7);
            overlay.text(from, k, opaque([150, 150, 160], share), &hint)
        });
        boxes.push(Rect { x: left, y, w, h });
        y += h + pad * 0.6;
    }
    boxes
}

/// How far a skip has got, `share` of it, and the seconds of play `left`, over
/// the middle of a screen of `size` pixels, and how to stop it (D-566).
pub fn skipping(overlay: &mut Overlay, (share, left): (f32, u64), size: (f32, f32)) {
    let k = unit(size) * FONT;
    let w = (size.0 * 0.8).min(240.0 * k);
    let h = 52.0 * k;
    let (x, y) = ((size.0 - w) / 2.0, size.1 * 0.42 - h / 2.0);
    overlay.fill((x, y), (w, h), [14, 14, 24, 240]);
    overlay.fill((x, y), (w, 2.0 * k), [240, 200, 80, 255]);
    let middle = size.0 / 2.0;
    let gold = [250, 215, 120, 255];
    rimmed(
        overlay,
        (middle, y + 7.0 * k),
        1.6 * k,
        gold,
        &say("SKIPPING AHEAD"),
    );
    let bar = (x + 10.0 * k, y + 25.0 * k);
    let long = w - 20.0 * k;
    overlay.fill(bar, (long, 7.0 * k), [255, 255, 255, 36]);
    overlay.fill(bar, (long * share.clamp(0.0, 1.0), 7.0 * k), gold);
    let left = format!("{}:{:02}", left / 60, left % 60);
    let told = fill("{left} to go   pause: stop here", &[("left", &left)]);
    let from = middle - wide(&told, k) / 2.0;
    overlay.text((from, y + 37.0 * k), k, [220, 220, 230, 255], &told);
}

/// The way from one to where it is headed, both places in tiles, told of for
/// `age` seconds (D-563): dots that run along it, and a ring where it ends.
pub fn way(
    overlay: &mut Overlay,
    from: (f32, f32),
    to: (f32, f32),
    camera: &Camera,
    size: (f32, f32),
    age: f32,
) {
    let k = unit(size) * FONT;
    let pixel = |at: (f32, f32)| {
        (
            (at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0,
            (at.1 + 0.6 - camera.center.1) * camera.zoom + size.1 / 2.0,
        )
    };
    let (a, b) = (pixel(from), pixel(to));
    let far = (b.0 - a.0).hypot(b.1 - a.1);
    let step = 9.0 * k;
    let many = (far / step) as u32;
    let shown = card::eased_in(age, 0.0, 0.9);
    for dot in 0..many.min(200) {
        let along = (dot as f32 + (age * 3.0).fract()) * step / far.max(1.0);
        if along < shown {
            let at = (a.0 + (b.0 - a.0) * along, a.1 + (b.1 - a.1) * along);
            let side = 3.0 * k;
            overlay.fill(
                (at.0 - side / 2.0, at.1 - side / 2.0),
                (side, side),
                [120, 210, 140, 230],
            );
        }
    }
    if shown >= 1.0 && many > 1 {
        let half = camera.zoom * (0.4 + 0.06 * (age * 5.0).sin());
        let thick = 1.5 * k;
        let ink = [120, 210, 140, 255];
        overlay.fill((b.0 - half, b.1 - half), (half * 2.0, thick), ink);
        overlay.fill((b.0 - half, b.1 + half), (half * 2.0, thick), ink);
        overlay.fill((b.0 - half, b.1 - half), (thick, half * 2.0), ink);
        overlay.fill((b.0 + half, b.1 - half), (thick, half * 2.0 + thick), ink);
    }
}

/// Where an alert is, `at` a tile's corner on the shown level: a ring
/// closing on it again and again; out of sight, an arrowhead at the edge of
/// the screen it is past.
pub fn mark(
    overlay: &mut Overlay,
    (alert, name): (&Alert, &str),
    at: (f32, f32),
    camera: &Camera,
    size: (f32, f32),
) {
    let k = unit(size) * FONT;
    let tint = color(alert.tone);
    // A sign over its head, and its name under its feet.
    let zoom = camera.zoom;
    let pixel = (
        (at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0,
        (at.1 + 0.5 - camera.center.1) * camera.zoom + size.1 / 2.0,
    );
    // No more than half of a screen smaller than its edges.
    let edge = (14.0 * k).min(size.0 / 2.0).min(size.1 / 2.0);
    let inside =
        (edge..size.0 - edge).contains(&pixel.0) && (edge..size.1 - edge).contains(&pixel.1);
    if inside {
        let along = (alert.age * 0.9).fract();
        let half = camera.zoom * (0.6 + 1.6 * (1.0 - along));
        let thick = 1.5 * k;
        let ink = opaque(tint, 0.25 + along * 0.7);
        let (x, y, side) = (pixel.0 - half, pixel.1 - half, half * 2.0);
        overlay.fill((x, y), (side, thick), ink);
        overlay.fill((x, y + side - thick), (side, thick), ink);
        overlay.fill((x, y), (thick, side), ink);
        overlay.fill((x + side - thick, y), (thick, side), ink);
        let over = (pixel.0, pixel.1 - zoom * 0.62);
        warn(overlay, over, alert.tone, alert.age, (zoom, k));
        let ink = [245, 230, 190, 255];
        rimmed(overlay, (pixel.0, pixel.1 + zoom * 0.56), k, ink, name);
        return;
    }
    let blink = if alert.age.fract() < 0.6 { 1.0 } else { 0.5 };
    let held = (
        pixel.0.clamp(edge, size.0 - edge),
        pixel.1.clamp(edge, size.1 - edge),
    );
    // An arrowhead of dots, its point toward what it is of.
    let (dx, dy) = (pixel.0 - held.0, pixel.1 - held.1);
    let far = dx.hypot(dy).max(1.0);
    let (ux, uy) = (dx / far, dy / far);
    let dot = 2.5 * k;
    for step in 0..5_u8 {
        let back = f32::from(step) * dot;
        for side in [-1.0_f32, 1.0] {
            let x = held.0 - ux * back - uy * back * side;
            let y = held.1 - uy * back + ux * back * side;
            overlay.fill(
                (x - dot / 2.0, y - dot / 2.0),
                (dot, dot),
                opaque(tint, blink),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_runs_by_goes_round_a_cell_at_a_time_however_wide_its_letters_are() {
        // D-711.
        assert_eq!(running("ab*", 1, 4), "b*ab");
        assert_eq!(running("\u{ac00}\u{b098}*", 0, 4), "\u{ac00}\u{b098}");
        assert_eq!(running("\u{ac00}\u{b098}*", 1, 4), " \u{b098}*");
    }
    use crate::broadcast::Shot;

    #[test]
    fn an_alert_is_pointed_at_on_a_screen_however_small() {
        let alert = Alert {
            event: Shot::of(Tone::Plain, &[], 0.0).event,
            title: "A TITLE".into(),
            text: "A text.".into(),
            tone: Tone::Tense,
            more: 0,
            age: 0.0,
        };
        let camera = Camera {
            center: (0.0, 0.0),
            zoom: 8.0,
        };
        for size in [(16.0, 16.0), (640.0, 9.0), (640.0, 360.0)] {
            for at in [(0.0, 0.0), (900.0, -900.0)] {
                let mut overlay = Overlay::default();
                mark(&mut overlay, (&alert, "Dorna"), at, &camera, size);
                assert!(!overlay.quads().is_empty(), "{size:?} {at:?}");
            }
        }
    }

    #[test]
    fn what_is_being_built_stands_over_its_place_with_how_far_it_is() {
        // D-575.
        let camera = Camera {
            center: (0.0, 0.0),
            zoom: 32.0,
        };
        let gold = |look: Option<card::Look>, done: f32| {
            let built = crate::deeper::Built {
                name: "door".into(),
                look,
                done,
                at: (0.0, 0.0),
                level: 0,
            };
            let mut overlay = Overlay::default();
            rising(&mut overlay, &built, &camera, (640.0, 360.0), &|_| Some(3));
            let bar = [255, 196, 70, 255];
            let bar = overlay.quads().iter().find(|quad| quad.color == bar);
            bar.map(|quad| (quad.size.0, quad.at.1)).unwrap()
        };
        let (little, much) = (gold(None, 0.1), gold(None, 0.9));
        assert!(much.0 > little.0 * 8.0);
        // Over the whole of a place for work.
        assert!(gold(Some(card::Look::Shop(1)), 0.5).1 < little.1);
    }

    #[test]
    fn what_is_shown_again_says_so_and_flashes_first() {
        // D-581.
        let drawn = |age: f32| {
            let mut overlay = Overlay::default();
            let once = (&Again::of(age, 0, 1), Tone::Sad);
            replaying(&mut overlay, "They came to blows", once, (640.0, 360.0));
            let quads = overlay.quads();
            let flash = quads.iter().find(|quad| quad.color[..3] == [255; 3]);
            let red = quads.iter().any(|quad| quad.color == [225, 40, 40, 255]);
            (flash.map_or(0, |quad| quad.color[3]), red)
        };
        assert!(drawn(0.0).0 > 150 && drawn(1.0).0 == 0);
        assert!(drawn(0.1).1 && !drawn(0.8).1, "it blinks");
        // Again and again it is told how many times, larger each time (D-587).
        let largest = |time: usize| {
            let mut overlay = Overlay::default();
            let thrice = (&Again::of(0.9, time, 3), Tone::Tense);
            replaying(&mut overlay, "They came to blows", thrice, (1280.0, 720.0));
            let word = overlay
                .quads()
                .iter()
                .filter(|quad| quad.color[..3] == [46, 26, 52]);
            word.map(|quad| quad.at.0 + quad.size.0)
                .fold(
                    0.0,
                    |far, at| {
                        if at < 1100.0 { f32::max(far, at) } else { far }
                    },
                )
        };
        assert!(largest(0) < largest(1));
    }

    #[test]
    fn what_one_feels_and_who_saw_it_are_put_over_the_picture() {
        // D-587.
        for size in [(1280.0, 720.0), (360.0, 640.0)] {
            let drawn = |tone: Tone, feels: &[&str], gasp: Option<&str>, line: &str| {
                let mut shot = Shot::of(tone, &[line], 2.6);
                shot.names = vec![("Dorna".into(), (0.0, 0.0)), ("Brakk".into(), (1.0, 0.0))];
                shot.event.who = antwika_domain::entity::Entity::new(1, 0);
                shot.feels = feels.iter().map(ToString::to_string).collect();
                shot.stamp = Some("NO WAY!".into());
                let saw = antwika_domain::entity::Entity::new(2, 0);
                shot.gasp = gasp.map(|told| (saw, told.into()));
                let mut overlay = Overlay::default();
                let director = Director::airing(shot);
                channel(&mut overlay, &director, size, "TV", "1:00", "", &|_| {
                    Some(3)
                });
                overlay.quads().to_vec()
            };
            let plain = drawn(Tone::Warm, &[], None, "Look.").len();
            assert!(drawn(Tone::Warm, &["heart"], None, "Look.").len() > plain);
            assert!(drawn(Tone::Warm, &[], Some("OH MY!"), "Look.").len() > plain);
            // The one it is at odds with is vexed, and no sign hides either.
            let tense = drawn(Tone::Tense, &["sweat"], None, "Look.").len();
            assert!(tense > drawn(Tone::Sad, &[], None, "Look.").len());
            // A glow about what is sweet, and none about what is not (D-603).
            let sad = drawn(Tone::Sad, &[], None, "Look.").len();
            assert!(plain > sad);
            // With nothing it feels, the sign says that something is up.
            let sign = drawn(Tone::Tense, &[], None, "Look.");
            assert!(sign.iter().any(|quad| quad.color == [255, 208, 64, 255]));
            // What is shouted is larger than what is said.
            let large = |line: &str| {
                let quads = drawn(Tone::Warm, &[], None, line);
                let foot = quads
                    .iter()
                    .filter(|quad| quad.glyph == Some('k') && quad.at.1 > size.1 * 0.6);
                foot.map(|quad| quad.size.1).fold(0.0, f32::max)
            };
            assert!(large("Look!") > large("Look.") * 1.3);
        }
    }

    #[test]
    fn a_small_sign_along_the_top_is_over_nothing_that_is_told_there() {
        // D-625.
        let k = |size| unit(size) * FONT;
        let at = |size: (f32, f32), place: &str| nook(size, "Deep TV", "12:34", place);
        let wide_ = (1280.0, 720.0);
        let told = |place: &str, k: f32| wide(&format!("{place}   12:34"), k) + 6.0 * k;
        for place in ["surface", "level 12", "The Old Hall, level 12"] {
            let sign = at(wide_, place);
            assert!(sign.x + sign.w < wide_.0 - told(place, k(wide_)), "{place}");
            assert!(sign.y > 0.0 && sign.y + sign.h < 18.0 * k(wide_));
        }
        // It stays where it is as a level more is told.
        assert_eq!(at(wide_, "level 9"), at(wide_, "level 12"));
        // In the corner on a phone, and under the bar where it is full.
        let phone = at(
            (360.0, 640.0),
            "The Old Hall of many letters, level 12, and then some of it",
        );
        assert!(phone.x + phone.w > 340.0 && phone.y < 9.0, "{phone:?}");
        let most = (0..90).map(|many| at(wide_, &"x".repeat(many)).y);
        assert!(most.fold(0.0, f32::max) > 18.0 * k(wide_));
    }

    #[test]
    fn an_alert_says_how_many_more_like_it_there_were() {
        let written = |more: u32| {
            let alert = Alert {
                event: Shot::of(Tone::Plain, &[], 0.0).event,
                title: "A TITLE".into(),
                text: "A text.".into(),
                tone: Tone::Tense,
                more,
                age: 1.0,
            };
            let mut overlay = Overlay::default();
            let sides = ((0.0, 640.0), 0.0);
            let size = (640.0, 360.0);
            let boxes = alerts(&mut overlay, &[&alert], size, sides, "J", &|_| None);
            assert_eq!(boxes.len(), 1);
            let quads = overlay.quads().iter();
            quads.filter(|quad| quad.glyph.is_some()).count()
        };
        assert!(written(3) > written(0));
    }

    #[test]
    fn each_tone_has_a_colour_of_its_own() {
        let tones = [
            Tone::Plain,
            Tone::Tense,
            Tone::Sad,
            Tone::Funny,
            Tone::Warm,
            Tone::Grand,
        ];
        let colors: std::collections::BTreeSet<[u8; 3]> = tones.map(color).into();
        assert_eq!(colors.len(), 6);
    }

    #[test]
    fn what_one_thinks_is_in_another_colour_than_what_is_told() {
        let size = (1280.0, 720.0);
        let inked = |line: &str, ink: [u8; 4]| {
            let mut overlay = Overlay::default();
            let director = Director::airing(Shot::of(Tone::Warm, &[line], 2.0));
            channel(
                &mut overlay,
                &director,
                size,
                "TV",
                "1:00",
                "level 1",
                &|_| None,
            );
            overlay.quads().iter().any(|quad| quad.color == ink)
        };
        let (thought, told) = ([250, 225, 160, 255], [240, 240, 240, 255]);
        assert!(inked("\"Hm.\"", thought) && !inked("\"Hm.\"", told));
        assert!(inked("Hm.", told) && !inked("Hm.", thought));
        // With nothing on, only the bars and the channel's name.
        let mut overlay = Overlay::default();
        let mut director = Director::default();
        director.age = 5.0;
        channel(&mut overlay, &director, size, "TV", "1:00", "", &|_| None);
        assert!(!overlay.quads().is_empty());
    }

    #[test]
    fn a_picture_a_face_and_the_way_to_a_level_are_drawn_wide_and_tall() {
        let drawn = |size: (f32, f32), shot: Shot, travel: Option<Travel>| {
            let mut director = Director::airing(shot);
            director.travel = travel;
            let mut overlay = Overlay::default();
            let faces = |_: card::Look| Some(7);
            channel(&mut overlay, &director, size, "TV", "1:00", "", &faces);
            overlay.quads().len()
        };
        let who = antwika_domain::entity::Entity::new(3, 0);
        let gore = std::cell::Cell::new(0.0);
        let shot = |card: Option<card::Card>| {
            let mut shot = Shot::of(Tone::Sad, &["\"Hm.\""], 4.0);
            shot.gore = gore.get();
            shot.event.who = who;
            shot.card = card;
            shot
        };
        let own = card::Card::Profile {
            who: 3,
            name: "Dorna".into(),
            role: "miner".into(),
            fares: 500,
            lines: vec![(true, "has a friend".into())],
        };
        let list = card::Card::List {
            title: "LIST".into(),
            rows: vec![("now".into(), "a deed".into())],
        };
        let way = |from: i32, to: i32, age: f32| Travel {
            from,
            to,
            age,
            lasts: 2.0,
            place: "The Old Hall".into(),
            follows: false,
        };
        let after = Travel {
            follows: true,
            ..way(0, 5, 0.9)
        };
        let small = drawn((1280.0, 720.0), shot(None), Some(after));
        assert!(small < drawn((1280.0, 720.0), shot(None), Some(way(0, 5, 0.9))));
        for size in [(1280.0, 720.0), (360.0, 640.0)] {
            let bare = drawn(size, shot(None), None);
            // Blood on the glass (D-603).
            gore.set(1.0);
            assert!(drawn(size, shot(None), None) > bare);
            gore.set(0.0);
            for card in [&own, &list] {
                assert!(drawn(size, shot(Some(card.clone())), None) > bare);
            }
            // Under way, down over many levels, and up to the surface; there.
            for travel in [way(0, 90, 0.5), way(3, 0, 1.6), way(1, 2, 2.4)] {
                assert!(drawn(size, shot(None), Some(travel)) > bare);
            }
        }
    }

    #[test]
    fn what_is_told_away_from_the_colony_covers_it_and_makes_way_again() {
        let list = |row: &str| card::Card::List {
            title: "LIST".into(),
            rows: vec![("now".into(), row.into())],
        };
        let wall = [20, 20, 34, 255];
        for size in [(1280.0, 720.0), (360.0, 640.0)] {
            let covers = |age: f32| {
                let mut shot = Shot::of(Tone::Plain, &["One thing.", "And another."], age);
                shot.studio = true;
                (shot.card, shot.more) = (Some(list("a")), vec![(1, list("b"))]);
                let mut overlay = Overlay::default();
                let director = Director::airing(shot);
                channel(&mut overlay, &director, size, "TV", "1:00", "", &|_| None);
                let wall = overlay.quads().iter().find(|quad| quad.color == wall);
                wall.map(|quad| quad.at.0)
            };
            assert_eq!(covers(0.0), None);
            assert!(covers(0.3).unwrap() > 0.0, "on its way in");
            assert_eq!((covers(2.0), covers(8.0)), (Some(0.0), Some(0.0)));
            assert!(covers(19.8).unwrap() > 0.0, "and out");
        }
    }

    #[test]
    fn how_far_a_skip_has_got_and_the_way_one_goes_are_drawn() {
        let size = (640.0, 360.0);
        let bar = |share: f32| {
            let mut overlay = Overlay::default();
            skipping(&mut overlay, (share, 125), size);
            let gold = [250, 215, 120, 255];
            let quads = overlay.quads().iter();
            let quads = quads.filter(|quad| quad.color == gold && quad.glyph.is_none());
            quads.map(|quad| quad.size.0).fold(0.0, f32::max)
        };
        assert!(bar(0.5) > bar(0.1) * 4.0 && bar(1.0) > bar(0.5) * 1.9);
        // Dots along the way, and, once they are there, a ring round its end.
        let camera = Camera {
            center: (0.0, 0.0),
            zoom: 30.0,
        };
        let dots = |to: (f32, f32), age: f32| {
            let mut overlay = Overlay::default();
            way(&mut overlay, (0.0, 0.0), to, &camera, size, age);
            overlay.quads().len()
        };
        assert!(dots((6.0, 2.0), 0.1) < dots((6.0, 2.0), 0.4));
        assert!(dots((6.0, 2.0), 0.4) < dots((6.0, 2.0), 2.0));
        assert_eq!(dots((0.0, 0.0), 2.0), 0);
    }
}
