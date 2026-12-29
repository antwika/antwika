//! How the channel and the alerts are drawn (D-540, D-541): bars above and
//! below, as a film has them, the words along the foot, what has been in a
//! line that runs by, and each alert in a box, with a ring where it is.

use crate::broadcast::{ALERT_LASTS, Alert, Director};
use antwika_gui::{CELL, FONT, Rect, unit, wrap};
use antwika_render_wgpu::appearance::Tone;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;

/// How many letters a second the words are written at.
const WRITES: f32 = 42.0;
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
    text.chars().count() as f32 * CELL.0 * scale
}

/// The channel as `director` has it, over a screen of `size` pixels: the
/// words of what is on, the `clock` of the world and `place`, where it looks.
pub fn channel(
    overlay: &mut Overlay,
    director: &Director,
    size: (f32, f32),
    name: &str,
    clock: &str,
    place: &str,
) {
    let k = unit(size) * FONT;
    let on = (director.age / 0.8).clamp(0.0, 1.0);
    overlay.fill((0.0, 0.0), size, [0, 0, 0, (director.dark() * 255.0) as u8]);
    let shot = director.shot();
    let tone = shot.map_or(Tone::Plain, |shot| shot.tone);
    // A flash as something tense comes on.
    if let Some(shot) = shot.filter(|shot| shot.tone == Tone::Tense && shot.age < 0.5) {
        let flash = (0.5 - shot.age) * 0.6;
        overlay.fill((0.0, 0.0), size, opaque(color(shot.tone), flash));
    }
    // The bars, sliding in, with what has been running along the lower.
    let bar = (18.0 * k * on).round();
    let black = [6, 6, 10, 255];
    overlay.fill((0.0, 0.0), (size.0, bar), black);
    overlay.fill((0.0, size.1 - bar), (size.0, bar), black);
    if on < 1.0 {
        return;
    }
    let (pad, letter) = (6.0 * k, CELL.0 * k);
    let row = (bar - 7.0 * k) / 2.0;
    // On air, blinking.
    let lit = director.age.fract() < 0.6;
    let red = if lit {
        [230, 50, 50, 255]
    } else {
        [110, 30, 30, 255]
    };
    overlay.fill((pad, row), (7.0 * k, 7.0 * k), red);
    let live = format!("LIVE  {name}");
    overlay.text((pad + 11.0 * k, row), k, [235, 235, 235, 255], &live);
    let right = [place, clock].join("   ");
    let from = size.0 - pad - wide(&right, k);
    // As much of it as there is room for: on a phone, where it is.
    let from = if from < pad + 15.0 * k + wide(&live, k) {
        overlay.fill((0.0, bar), (size.0, bar), [6, 6, 10, 170]);
        overlay.text((pad, bar + row), k, [190, 190, 200, 255], &right);
        None
    } else {
        Some(from)
    };
    if let Some(from) = from {
        overlay.text((from, row), k, [190, 190, 200, 255], &right);
    }
    let mut headlines = director.headlines();
    headlines.truncate(8);
    if !headlines.is_empty() {
        let line = format!("{}   *   ", headlines.join("   *   "));
        let letters = line.chars().count();
        let gone = (director.age * RUNS) % letters as f32;
        let across = (size.0 / letter).ceil() as usize + 2;
        let first = gone.floor() as usize;
        let shown: String = line.chars().cycle().skip(first).take(across).collect();
        overlay.text(
            (-gone.fract() * letter, size.1 - bar + row),
            k,
            [150, 150, 165, 255],
            &shown,
        );
    }
    let seen = director.camera().filter(|_| director.dark() <= 0.0);
    shot.zip(seen)
        .into_iter()
        .for_each(|(shot, (camera, _))| names(overlay, shot, &camera, (size, k)));
    shot.into_iter()
        .for_each(|shot| words(overlay, shot, (size, bar, k), color(tone)));
}

/// The names of those `shot` is about, each under its feet, for the first
/// seconds: so that it is plain who is who.
fn names(
    overlay: &mut Overlay,
    shot: &crate::broadcast::Shot,
    camera: &Camera,
    (size, k): ((f32, f32), f32),
) {
    let share = ((shot.age - 0.8) / 0.4)
        .min((7.0 - shot.age) / 0.8)
        .clamp(0.0, 1.0);
    if share <= 0.0 {
        return;
    }
    for (name, at) in &shot.names {
        let x = (at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0;
        let y = (at.1 + 1.08 - camera.center.1) * camera.zoom + size.1 / 2.0;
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
}

/// The words of `shot` along the foot of a screen: what it is, how it came
/// to it, and what is said now, written letter by letter.
fn words(
    overlay: &mut Overlay,
    shot: &crate::broadcast::Shot,
    (size, bar, k): ((f32, f32), f32, f32),
    tint: [u8; 3],
) {
    let since = shot.age - 0.35;
    if since <= 0.0 {
        return;
    }
    let slid = (since / 0.3).clamp(0.0, 1.0);
    let (pad, large) = (6.0 * k, 1.5 * k);
    let most = if size.1 > size.0 {
        size.0 - pad * 2.0
    } else {
        size.0 * 0.62
    };
    let columns = ((most - pad * 3.0) / (CELL.0 * large)).floor().max(8.0) as usize;
    let (line, age) = shot.line();
    let lines = wrap(line, columns);
    let step = (CELL.1 + 2.0) * large;
    // As high as the longest of its lines asks for, all the while.
    let rows = shot.lines.iter().map(|line| wrap(line, columns).len());
    let rows = rows.max().unwrap_or(1);
    let (w, h) = (most, rows as f32 * step + pad * 1.6);
    let left = (size.0 - w) / 2.0 - (1.0 - slid) * w * 0.15;
    let top = size.1 - bar - pad * 2.0 - h;
    overlay.fill((left, top), (w, h), [14, 14, 22, (235.0 * slid) as u8]);
    overlay.fill((left, top), (2.0 * k, h), opaque(tint, slid));
    // What it is, on its own colour, and how it came to it beside that.
    let tag = 11.0 * k;
    let tagged = wide(&shot.title, k) + pad * 1.6;
    overlay.fill((left, top - tag), (tagged, tag), opaque(tint, slid));
    overlay.text(
        (left + pad * 0.8, top - tag + 2.0 * k),
        k,
        [14, 14, 22, (255.0 * slid) as u8],
        &shot.title,
    );
    if !shot.link.is_empty() && tagged + wide(&shot.link, k) + pad < w {
        let from = left + tagged;
        overlay.fill(
            (from, top - tag),
            (wide(&shot.link, k) + pad * 1.6, tag),
            [14, 14, 22, (170.0 * slid) as u8],
        );
        overlay.text(
            (from + pad * 0.8, top - tag + 2.0 * k),
            k,
            [215, 215, 225, (255.0 * slid) as u8],
            &shot.link,
        );
    }
    // What it says itself, in another colour.
    let ink = if line.starts_with('"') {
        [250, 225, 160, 255]
    } else {
        [240, 240, 240, 255]
    };
    let mut left_to_write = (age.min(since).max(0.0) * WRITES) as usize;
    for (at, line) in lines.iter().enumerate() {
        let written: String = line.chars().take(left_to_write).collect();
        left_to_write = left_to_write.saturating_sub(line.chars().count());
        let y = top + pad * 0.9 + at as f32 * step;
        overlay.text((left + pad * 1.6, y), large, ink, &written);
    }
}

/// The alerts `shown`, in boxes under one another from `top` down, in the
/// middle of a screen of `size` pixels; `key` goes to them. Where each box
/// is, with its place among them.
pub fn alerts(
    overlay: &mut Overlay,
    shown: &[&Alert],
    size: (f32, f32),
    top: f32,
    key: &str,
) -> Vec<Rect> {
    let k = unit(size) * FONT;
    let pad = 5.0 * k;
    let most = (size.0 - pad * 2.0).min(320.0 * k);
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
            more => format!(" (and {more} more)"),
        };
        let mut text = wrap(&format!("{}{more}", alert.text), columns);
        let hint = (at == 0 && !antwika_gui::touch()).then(|| format!("{key}: go there"));
        let title = alert.title.to_uppercase();
        let across = text.iter().map(|line| wide(line, k)).fold(0.0, f32::max);
        let head = wide(&title, k) + hint.as_ref().map_or(0.0, |hint| wide(hint, k) + pad * 2.0);
        let w = across.max(head) + pad * 3.0;
        text.insert(0, title);
        let row = (CELL.1 + 2.0) * k;
        let h = text.len() as f32 * row + pad;
        let left = (size.0 - w) / 2.0;
        // Lit as it comes, to be noticed.
        let lit = (1.0 - alert.age).clamp(0.0, 1.0) * 0.5;
        let tint = color(alert.tone);
        overlay.fill((left, y), (w, h), [14, 14, 22, (225.0 * share) as u8]);
        overlay.fill((left, y), (w, h), opaque(tint, lit));
        overlay.fill((left, y), (2.0 * k, h), opaque(tint, share));
        for (at, line) in text.iter().enumerate() {
            let ink = if at == 0 { tint } else { [235, 235, 235] };
            let from = (left + pad * 1.6, y + pad * 0.7 + at as f32 * row);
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

/// Where an alert is, `at` a tile's corner on the shown level: a ring
/// closing on it again and again; out of sight, an arrowhead at the edge of
/// the screen it is past.
pub fn mark(
    overlay: &mut Overlay,
    alert: &Alert,
    at: (f32, f32),
    camera: &Camera,
    size: (f32, f32),
) {
    let k = unit(size) * FONT;
    let tint = color(alert.tone);
    let pixel = (
        (at.0 + 0.5 - camera.center.0) * camera.zoom + size.0 / 2.0,
        (at.1 + 0.5 - camera.center.1) * camera.zoom + size.1 / 2.0,
    );
    let edge = 14.0 * k;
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
    use crate::broadcast::Shot;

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
            channel(&mut overlay, &director, size, "TV", "1:00", "level 1");
            overlay.quads().iter().any(|quad| quad.color == ink)
        };
        let (thought, told) = ([250, 225, 160, 255], [240, 240, 240, 255]);
        assert!(inked("\"Hm.\"", thought) && !inked("\"Hm.\"", told));
        assert!(inked("Hm.", told) && !inked("Hm.", thought));
        // With nothing on, only the bars and the channel's name.
        let mut overlay = Overlay::default();
        let mut director = Director::default();
        director.age = 5.0;
        channel(&mut overlay, &director, size, "TV", "1:00", "");
        assert!(!overlay.quads().is_empty());
    }
}
