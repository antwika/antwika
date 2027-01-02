//! The pictures of what is looked deeper into (D-563): one thing or one dwarf in
//! large, what one owns, a fight counted, a choice weighed, the game's figures,
//! and a word for the game itself.

use super::toy::{self, BOX, GOLD, TRACE};
use super::{BAD, FAINT, Faces, GOOD, INK, Look, eased_in, face, popped, rimmed, wide};
use antwika_gui::{CELL, Rect, wrap};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::fill;

/// `text` no longer than fits in `room` at `scale`.
fn cut(text: &str, room: f32, scale: f32) -> String {
    let fits = (room / (CELL.0 * scale)).floor().max(1.0) as usize;
    antwika_gui::cut(text, fits)
}

/// One out of many, in large under a glass that closes in on it, and its facts.
pub(super) fn focus(
    overlay: &mut Overlay,
    (look, name, facts): (Look, &str, &[(String, String)]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.w * 0.34).min(area.h * 0.62).min(72.0 * k);
    // From all of the picture down to it.
    let close = eased_in(age, 0.15, 0.7);
    let most = area.w.min(area.h).max(size);
    let grown = size + (most - size) * (1.0 - close);
    let middle = (area.x + size * 0.55, area.y + size * 0.55);
    // Never out of the picture.
    let corner = (
        (middle.0 - grown / 2.0).max(area.x),
        (middle.1 - grown / 2.0).max(area.y),
    );
    let rim = 2.0 * k;
    overlay.fill(
        (corner.0 - rim, corner.1 - rim),
        (grown + rim * 2.0, grown + rim * 2.0),
        [GOLD[0], GOLD[1], GOLD[2], (90.0 + 165.0 * close) as u8],
    );
    overlay.fill(corner, (grown, grown), BOX);
    super::pictured(overlay, faces, look, corner, grown);
    let left = area.x + size * 1.1 + 8.0 * k;
    let room = area.x + area.w - left;
    let mut y = area.y;
    for line in wrap(name, (room / (CELL.0 * k * 1.5)).floor().max(4.0) as usize) {
        overlay.text((left, y), k * 1.5, GOLD, &line);
        y += 14.0 * k;
    }
    y += 3.0 * k;
    for (nth, (label, told)) in facts.iter().enumerate() {
        let come = eased_in(age, 0.8 + nth as f32 * 0.22, 0.3);
        if come <= 0.0 || y + 18.0 * k > area.y + area.h {
            break;
        }
        // Beside the glass, and then under it, as wide as all of it.
        let under = y > middle.1 + size * 0.55 + 4.0 * k;
        let (from, room) = if under {
            (area.x, area.w)
        } else {
            (left, room)
        };
        overlay.text((from, y), k, FAINT, label);
        for line in wrap(told, (room / (CELL.0 * k)).floor().max(4.0) as usize) {
            y += 10.5 * k;
            overlay.text((from + (1.0 - come) * 12.0 * k, y), k, INK, &line);
        }
        y += 13.0 * k;
    }
}

/// What one owns, row by row with what it is worth, how much that is in all, and
/// where among the others that puts it.
#[allow(clippy::type_complexity)]
pub(super) fn estate(
    overlay: &mut Overlay,
    (who, standing, (rank, all), total, rows): (
        u32,
        &str,
        (usize, usize),
        i64,
        &[(Option<Look>, String, i64)],
    ),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = 34.0 * k;
    let at = (area.x + size * 0.55, area.y + size * 0.55);
    face(overlay, faces, who, "", at, size, k, (age, 0.2));
    let left = area.x + size + 10.0 * k;
    let counted = (total as f32 * eased_in(age, 0.5, 1.4)).round() as i64;
    overlay.text(
        (left, area.y),
        k * 1.7,
        GOLD,
        &fill("{count} coins", &[("count", &counted.to_string())]),
    );
    overlay.text((left, area.y + 17.8 * k), k, INK, standing);
    // From the poorest to the richest, and where it stands.
    let (bar, y) = (area.x + area.w - left, area.y + 28.0 * k);
    overlay.fill((left, y), (bar, 4.0 * k), TRACE);
    let share = 1.0 - rank as f32 / all.saturating_sub(1).max(1) as f32;
    let along = share * eased_in(age, 0.8, 0.9);
    overlay.fill((left, y), (bar * along, 4.0 * k), GOLD);
    let dot = 7.0 * k;
    overlay.fill(
        (left + bar * along - dot / 2.0, y + 2.0 * k - dot / 2.0),
        (dot, dot),
        INK,
    );
    let top = area.y + size + 12.0 * k;
    let step = ((area.y + area.h - top) / rows.len().max(1) as f32).min(20.0 * k);
    let most = rows.iter().map(|row| row.2).max().unwrap_or(1).max(1) as f32;
    for (nth, (look, name, worth)) in rows.iter().enumerate() {
        let come = eased_in(age, 1.0 + nth as f32 * 0.2, 0.4);
        if come <= 0.0 {
            break;
        }
        let y = top + nth as f32 * step;
        let long = area.w * 0.96 * (*worth as f32 / most) * come;
        let high = step - 3.0 * k;
        toy::rounded(
            overlay,
            (area.x, y),
            (long, high),
            2.0 * k,
            [232, 184, 88, 24],
        );
        let tile = look.and_then(faces);
        tile.into_iter()
            .for_each(|tile| overlay.icon((area.x, y), (high, high), tile));
        let row = y + (high - 7.0 * k) / 2.0;
        let told = worth.to_string();
        let from = area.x + high + 4.0 * k;
        let right = area.x + area.w - wide(&told, k);
        let name = cut(name, right - from - 4.0 * k, k);
        overlay.text((from, row), k, INK, &name);
        overlay.text((right, row), k, GOLD, &told);
    }
}

/// All who were in a fight, by sides (D-687): face by face, those who came into it
/// after with a mark.
pub(super) fn sides(
    overlay: &mut Overlay,
    sides: &[Vec<(u32, String, bool)>; 2],
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let half = area.w / 2.0;
    let across = (half / (48.0 * k)).floor().clamp(1.0, 3.0) as usize;
    let most = sides.iter().map(Vec::len).max().unwrap_or(1);
    let down = most.div_ceil(across).clamp(1, SIDES);
    let each = (half / across as f32, (area.h / down as f32).min(56.0 * k));
    let size = (each.0 * 0.8).min(each.1 - 19.0 * k);
    for (side, all) in sides.iter().enumerate() {
        let left = area.x + half * side as f32;
        // As many as there is room for, and how many more.
        let room = across * down;
        let shown = if all.len() > room {
            room - 1
        } else {
            all.len()
        };
        for (nth, (who, name, late)) in all.iter().take(shown).enumerate() {
            let at = (
                left + (nth % across) as f32 * each.0 + each.0 / 2.0,
                area.y + (nth / across) as f32 * each.1 + size * 0.55,
            );
            // Those who came after, after.
            let after = 0.2 + nth as f32 * 0.12 + if *late { 1.2 } else { 0.0 };
            let name = cut(name, each.0, k);
            face(overlay, faces, *who, &name, at, size, k, (age, after));
            if *late && age > after {
                let at = (at.0 + size * 0.4, at.1 - size * 0.5);
                rimmed(
                    overlay,
                    at,
                    1.6 * k * popped(age, after).max(0.05),
                    GOLD,
                    "+",
                );
            }
        }
        if shown < all.len() && age > 1.0 {
            let at = (
                left + (shown % across) as f32 * each.0 + each.0 / 2.0,
                area.y + (shown / across) as f32 * each.1 + size * 0.4,
            );
            let more = format!("+{}", all.len() - shown);
            rimmed(overlay, at, 1.8 * k, INK, &more);
        }
    }
    let high = (area.h - 4.0 * k) * eased_in(age, 0.1, 0.5);
    overlay.fill((area.x + half - 0.5 * k, area.y), (k, high), FAINT);
}

/// How many rows of faces a side has at the most.
pub(super) const SIDES: usize = 3;

/// A fight, blow by blow: the first of each side, how often that side struck, and how
/// much of all the harm there was it did.
#[allow(clippy::type_complexity)]
pub(super) fn fight(
    overlay: &mut Overlay,
    (pair, struck, harm, labels): (&[(u32, String); 2], [i64; 2], [i64; 2], &[String; 2]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let half = area.w / 2.0;
    let size = (area.h * 0.34).min(half * 0.6).min(52.0 * k);
    // Each of what there was of it in all: a bare number of harm says nothing (D-686).
    let of = |all: [i64; 2]| (all[0] + all[1]).max(1) as f32;
    // They shake as the blows are counted.
    let count = eased_in(age, 0.9, 1.6);
    let shiver = if (0.9..2.5).contains(&age) {
        (age * 55.0).sin() * 1.6 * k
    } else {
        0.0
    };
    for (nth, (who, name)) in pair.iter().enumerate() {
        let left = area.x + half * nth as f32;
        let side = if nth == 0 { 1.0 } else { -1.0 };
        let at = (left + half / 2.0 + shiver * side, area.y + size * 0.55);
        face(
            overlay,
            faces,
            *who,
            name,
            at,
            size,
            k,
            (age, 0.25 + nth as f32 * 0.25),
        );
        let mut y = area.y + size + 18.0 * k;
        let room = half - 12.0 * k;
        let (blows, harmed) = (struck[nth] as f32, harm[nth] as f32 / of(harm));
        for (label, told, share, ink) in [
            (
                &labels[0],
                format!("{:.0}", blows * count),
                blows / of(struck),
                INK,
            ),
            (
                &labels[1],
                format!("{:.0}%", harmed * 100.0 * count),
                harmed,
                BAD,
            ),
        ] {
            overlay.text((left + 4.0 * k, y), k, FAINT, label);
            overlay.text((left + room - wide(&told, k), y), k, ink, &told);
            y += 9.0 * k;
            overlay.fill((left + 4.0 * k, y), (room, 5.0 * k), TRACE);
            let long = room * share * count;
            toy::bar(overlay, (left + 4.0 * k, y), (long, 5.0 * k), ink, (k, age));
            y += 11.0 * k;
        }
    }
    // Who had the worst of it is patched up.
    if harm[0] != harm[1] && age > 2.5 {
        let worst = if harm[0] > harm[1] { 1.5 } else { 0.5 };
        let at = (area.x + half * worst + size * 0.38, area.y + size * 0.22);
        toy::plaster(overlay, at, k, popped(age, 2.5).max(0.05));
    }
    let burst = size * 0.5 * popped(age, 0.55) * (1.0 + 0.06 * (age * 7.0).sin());
    let middle = (area.x + half, area.y + size * 0.55);
    crate::variety::star(overlay, middle, burst.max(0.1), age * 0.7, 1.0);
    let large = 3.0 * k * popped(age, 0.6).max(0.02);
    let middle = (area.x + half, area.y + size * 0.55 - CELL.1 * large / 2.0);
    rimmed(overlay, middle, large, [250, 90, 70, 255], "VS");
}

/// What one has weighed, the one that won lit, and how much each was wanted.
pub(super) fn choice(
    overlay: &mut Overlay,
    (who, wants): (u32, &[(String, i64)]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = 40.0 * k;
    let at = (area.x + size * 0.55, area.y + size * 0.55);
    face(overlay, faces, who, "", at, size, k, (age, 0.2));
    // It thinks: three dots, one after another, till it has weighed them.
    let dots = ((age * 4.0) as usize % 4).min(3);
    let thinks = if age < 1.4 {
        ".".repeat(dots)
    } else {
        "!".into()
    };
    let from = (area.x + size + 12.0 * k, area.y + size * 0.3);
    overlay.text(from, 3.0 * k, GOLD, &thinks);
    let top = area.y + size + 12.0 * k;
    let step = ((area.y + area.h - top) / wants.len().max(1) as f32).min(30.0 * k);
    let most = wants.iter().map(|want| want.1).max().unwrap_or(1).max(1) as f32;
    for (nth, (name, score)) in wants.iter().enumerate() {
        let y = top + nth as f32 * step;
        let grown = eased_in(age, 0.4 + nth as f32 * 0.15, 1.0);
        let won = nth == 0 && age > 1.4;
        let ink = if won { GOOD } else { FAINT };
        overlay.text((area.x, y), k * 1.2, if won { INK } else { FAINT }, name);
        let told = format!("{:.0}%", (*score).max(0) as f32 / most * 100.0 * grown);
        let right = area.x + area.w - wide(&told, k * 1.2);
        overlay.text((right, y), k * 1.2, ink, &told);
        let y = y + 11.0 * k;
        overlay.fill((area.x, y), (area.w, 8.0 * k), TRACE);
        let long = area.w * (*score).max(0) as f32 / most * grown;
        toy::bar(overlay, (area.x, y), (long, 8.0 * k), ink, (k, age));
    }
}

/// Figures, each large, rolling up to what it is.
pub(super) fn figures(
    overlay: &mut Overlay,
    rows: &[(String, i64)],
    area: Rect,
    k: f32,
    age: f32,
    [r, g, b]: [u8; 3],
) {
    let across = if area.w > area.h && rows.len() > 3 {
        2
    } else {
        1
    };
    let down = rows.len().div_ceil(across).max(1);
    let (w, h) = (area.w / across as f32, (area.h / down as f32).min(40.0 * k));
    for (nth, (name, value)) in rows.iter().enumerate() {
        let come = eased_in(age, 0.3 + nth as f32 * 0.25, 0.3);
        if come <= 0.0 {
            break;
        }
        let x = area.x + (nth % across) as f32 * w + (1.0 - come) * 20.0 * k;
        let y = area.y + (nth / across) as f32 * h;
        let rolled = eased_in(age, 0.3 + nth as f32 * 0.25, 1.3);
        let told = (*value as f64 * f64::from(rolled)).round() as i64;
        let large = (h / 20.0).min(2.6 * k).max(k);
        let size = (w - 4.0 * k, h - 4.0 * k);
        toy::rounded(overlay, (x, y), size, 2.0 * k, [r, g, b, 18]);
        overlay.fill((x, y + 2.0 * k), (2.5 * k, h - 8.0 * k), [r, g, b, 255]);
        overlay.text((x + 6.0 * k, y), large, INK, &told.to_string());
        let under = y + (CELL.1 + 2.0) * large;
        overlay.text((x + 6.0 * k, under), k, FAINT, &cut(name, w - 8.0 * k, k));
    }
}

/// A word for the game: in large, in a sunburst, over those it is about.
pub(super) fn advert(
    overlay: &mut Overlay,
    (big, small, looks): (&str, &str, &[Look]),
    area: Rect,
    k: f32,
    age: f32,
    [r, g, b]: [u8; 3],
    faces: Faces<'_>,
) {
    let middle = (area.x + area.w / 2.0, area.y + area.h * 0.42);
    // Rays that go round, of small squares, kept within the picture.
    for ray in 0..14_u8 {
        let turn = f32::from(ray) / 14.0 * std::f32::consts::TAU + age * 0.25;
        for step in 2..16_u8 {
            let far = f32::from(step) / 16.0;
            let at = (
                middle.0 + turn.cos() * far * area.w * 0.6,
                middle.1 + turn.sin() * far * area.h * 0.75,
            );
            let side = (2.0 + far * 7.0) * k;
            let inside = at.0 > area.x
                && at.1 > area.y
                && at.0 + side < area.x + area.w
                && at.1 + side < area.y + area.h;
            if inside {
                overlay.fill(at, (side, side), [r, g, b, 40]);
            }
        }
    }
    let lines = wrap(big, 16);
    let widest = lines.iter().map(|line| wide(line, 1.0)).fold(1.0, f32::max);
    let large = (area.w * 0.92 / widest).min(area.h * 0.34 / (CELL.1 * lines.len() as f32));
    for (nth, line) in lines.iter().enumerate() {
        let grown = popped(age, 0.3 + nth as f32 * 0.25);
        if grown > 0.0 {
            let scale = large * grown.min(1.08);
            let y = area.y + area.h * 0.06 + nth as f32 * CELL.1 * large * 1.1;
            rimmed(overlay, (middle.0, y), scale, [255, 226, 120, 255], line);
        }
    }
    // Those it is about, jumping for joy one after another.
    let size = (area.w / (looks.len().max(1) as f32 + 0.5)).min(area.h * 0.36);
    for (nth, look) in looks.iter().enumerate() {
        let come = popped(age, 0.9 + nth as f32 * 0.15);
        let jump = ((age * 5.0 - nth as f32 * 0.9).sin()).max(0.0) * size * 0.12;
        let x = middle.0 + (nth as f32 - looks.len() as f32 / 2.0) * size;
        let y = area.y + area.h * 0.44 - jump;
        let side = size * come;
        let corner = (x + (size - side) / 2.0, y + (size - side) / 2.0);
        if let Some(tile) = faces(*look).filter(|_| come > 0.0) {
            overlay.icon(corner, (side, side), tile);
        }
    }
    if age > 1.6 {
        let fits = area.w * 0.94 / wide(small, 1.0).max(1.0);
        let scale = fits.min(1.8 * k) * (1.0 + 0.04 * (age * 4.0).sin());
        let y = area.y + area.h - CELL.1 * scale - 4.0 * k;
        rimmed(overlay, (middle.0, y), scale, INK, small);
    }
}
