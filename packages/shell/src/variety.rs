//! What a variety show puts over its pictures (D-587): little drawings that say
//! what one feels, words that burst out a letter at a time, the face of one who
//! saw it, and a mole that takes it all to heart. Which of it goes with what, the
//! game's appearance says; here is how it looks and moves.

pub(crate) mod letters;

use crate::card::{Faces, Look, popped};
use crate::vary::mixed;
use antwika_render_wgpu::appearance::Tone;
use antwika_render_wgpu::overlay::Overlay;
use letters::Inks;

/// The colour of a letter of a drawing; none for what is left open.
fn ink(letter: char) -> Option<[u8; 3]> {
    Some(match letter {
        'k' => [38, 24, 38],
        'w' => [255, 255, 255],
        'r' => [238, 62, 78],
        'p' => [255, 158, 186],
        'b' => [88, 160, 240],
        'c' => [176, 224, 255],
        'y' => [255, 220, 84],
        'o' => [255, 152, 56],
        'g' => [150, 144, 176],
        'n' => [146, 100, 76],
        't' => [240, 200, 164],
        _ => return None,
    })
}

const HEART: &[&str] = &[
    "..kkk.kkk..",
    ".kpprkrrrk.",
    "kpwprrrrrrk",
    "kpprrrrrrrk",
    "krrrrrrrrrk",
    ".krrrrrrrk.",
    "..krrrrrk..",
    "...krrrk...",
    "....krk....",
    ".....k.....",
];
const SWEAT: &[&str] = &[
    "...k...", "..kck..", "..kck..", ".kcbck.", ".kcbbk.", "kcbbbbk", "kwcbbbk", "kwcbbbk",
    ".kcbbk.", "..kkk..",
];
const VEIN: &[&str] = &[
    "...kk.kk...",
    "..krk.krk..",
    ".krrk.krrk.",
    "krrk...krrk",
    "kkk.....kkk",
    "...........",
    "kkk.....kkk",
    "krrk...krrk",
    ".krrk.krrk.",
    "..krk.krk..",
    "...kk.kk...",
];
const STAR: &[&str] = &[
    ".....k.....",
    "....kyk....",
    "....kyk....",
    "kkkkywykkkk",
    "kyywwwyyyyk",
    ".kyywyyyyk.",
    "..kyyyyyk..",
    "..kyyyyyk..",
    ".kyyykyyyk.",
    ".kyyk.kyyk.",
    ".kkk...kkk.",
];
const SPARKLE: &[&str] = &[
    "....w....",
    "....w....",
    "...wyw...",
    "..wyyyw..",
    "wwyywyyww",
    "..wyyyw..",
    "...wyw...",
    "....w....",
    "....w....",
];
const CLOUD: &[&str] = &[
    "....kkkk.......",
    "..kkggggkkk....",
    ".kggggggggggkk.",
    "kgggggggggggggk",
    "kggkkggggkkgggk",
    "kggggggkggggggk",
    ".kggggkkkggggk.",
    "..kkkkkkkkkkk..",
];
const FLOWER: &[&str] = &[
    "..kk.kk..",
    ".kppkppk.",
    ".kppyppk.",
    "..kyyyk..",
    ".kppyppk.",
    ".kppkppk.",
    "..kk.kk..",
];
const NOTE: &[&str] = &[
    "...kkkkkk",
    "...kbbbbk",
    "...kbkkbk",
    "...kbk.kbk",
    ".kkkbkkkbk",
    "kbbbkkbbbk",
    "kbbbkkbbbk",
    ".kkk..kkk.",
];
const COIN: &[&str] = &[
    "..kkkkk..",
    ".kyyyyyk.",
    "kywyoyyyk",
    "kywyoyyok",
    "kyyyoyyok",
    "kyyyoyyok",
    "kyyyyyook",
    ".kyyoook.",
    "..kkkkk..",
];
/// A mole in a miner's helmet: its eyes are `1` over `2`, its mouth `3` over `4`.
const MOLE: &[&str] = &[
    ".....kkkkkk.....",
    "...kkyyyyyykk...",
    "..kyyyywwyyyyk..",
    "..kyyyywwyyyyk..",
    ".kkkkkkkkkkkkkk.",
    ".knnnnnnnnnnnnk.",
    "knn11nnnnnn11nnk",
    "knn22nnttnn22nnk",
    "knppnttkkttnppnk",
    "knnnnttttttnnnnk",
    ".knnnn3333nnnnk.",
    ".knnnnn44nnnnnk.",
    "kttknnnnnnnnkttk",
    "kttknnnnnnnnkttk",
    ".kk.knnnnnnk.kk.",
    "....kkkkkkkk....",
];

/// The drawing called `name`, as the appearance names it.
fn drawing(name: &str) -> &'static [&'static str] {
    match name {
        "heart" => HEART,
        "sweat" => SWEAT,
        "vein" => VEIN,
        "star" => STAR,
        "sparkle" => SPARKLE,
        "cloud" => CLOUD,
        "flower" => FLOWER,
        "note" => NOTE,
        "coin" => COIN,
        _ => &[],
    }
}

/// Draws `art` with its middle at `at`, each of its pixels `size` wide, its
/// letters as `inks` have them: a run of one colour at a time.
pub(crate) fn drawn(
    overlay: &mut Overlay,
    art: &[&str],
    at: (f32, f32),
    (size, share): (f32, f32),
    inks: impl Fn(char) -> Option<[u8; 3]>,
) {
    let wide = art.first().map_or(0, |row| row.len()) as f32;
    let left = (at.0 - wide * size / 2.0).round();
    let top = (at.1 - art.len() as f32 * size / 2.0).round();
    for (down, row) in art.iter().enumerate() {
        let mut across = 0;
        for run in row.as_bytes().chunk_by(|a, b| a == b) {
            let from = (left + across as f32 * size, top + down as f32 * size);
            across += run.len();
            let color = inks(char::from(run[0]));
            color.into_iter().for_each(|[r, g, b]| {
                let color = [r, g, b, (share.clamp(0.0, 1.0) * 255.0) as u8];
                overlay.fill(from, (run.len() as f32 * size, size), color);
            });
        }
    }
}

/// From none to all and back over what lasts from `from` to `to`.
fn shown(age: f32, from: f32, to: f32) -> f32 {
    ((age - from) / 0.15).min((to - age) / 0.25).clamp(0.0, 1.0)
}

/// How long what one feels is seen, in seconds.
const FEELS: f32 = 4.2;

/// What one whose head is at `head` feels, by the drawings `named`, `age` seconds
/// in: each moves as such a thing does. `tile` is how large a tile is.
pub(crate) fn feels(
    overlay: &mut Overlay,
    named: &[String],
    head: (f32, f32),
    age: f32,
    (tile, k): (f32, f32),
) {
    let share = shown(age, 0.0, FEELS);
    if share <= 0.0 {
        return;
    }
    // Whole pixels of the drawing, as large as goes with how near it is.
    let size = (tile / 23.0).clamp(1.2 * k, 4.0 * k);
    let pop = popped(age, 0.0).max(0.05);
    let mut put = |name: &str, dx: f32, dy: f32, scale: f32, share: f32| {
        let at = (head.0 + dx * tile, head.1 + dy * tile);
        drawn(overlay, drawing(name), at, (size * scale, share), ink);
    };
    for name in named {
        match name.as_str() {
            // Off the brow to both sides, again and again.
            "sweat" => {
                for nth in 0..4_u8 {
                    let side = if nth % 2 == 0 { -1.0 } else { 1.0 };
                    let go = (age * 1.7 + f32::from(nth) * 0.27).fract();
                    let up = 0.2 + 0.75 * go - 1.1 * go * go;
                    put(
                        name,
                        side * (0.35 + go * 0.55),
                        -up,
                        0.75,
                        share * (1.2 - go),
                    );
                }
            }
            // It throbs on the brow (D-610): over the eyes, and within the outline of
            // the head, whichever way it faces, a child's too (D-627).
            "vein" => {
                let beat = 1.0 + 0.18 * (age * 13.0).sin().max(0.0);
                put(name, 0.06, 0.16, 0.45 * pop * beat, share);
            }
            // Up, swaying, and larger as they go.
            "heart" | "note" | "flower" => {
                for nth in 0..4_u8 {
                    let go = (age * 0.65 + f32::from(nth) * 0.25).fract();
                    let sway = (age * 3.0 + f32::from(nth) * 2.1).sin() * 0.16;
                    let out = (f32::from(nth) - 1.5) * 0.3;
                    let here = share * ((1.0 - go) * 3.0).min(1.0);
                    put(name, out + sway, -0.1 - go * 1.3, 0.55 + go * 0.5, here);
                }
            }
            // All about, each lit in its turn.
            "star" | "sparkle" => {
                for nth in 0..6_u8 {
                    let turn = f32::from(nth) / 6.0 * std::f32::consts::TAU + age * 0.7;
                    let lit = (age * 6.0 + f32::from(nth) * 1.9).sin().max(0.0);
                    let far = 0.8 * pop.min(1.2);
                    let (dx, dy) = (turn.cos() * far, turn.sin() * far * 0.8 + 0.15);
                    put(name, dx, dy, 0.35 + lit * 0.65, share);
                }
            }
            // Out of the pocket and down again.
            "coin" => {
                for nth in 0..5_u8 {
                    let go = (age * 0.9 + f32::from(nth) * 0.2).fract();
                    let up = 2.6 * go - 2.6 * go * go;
                    put(
                        name,
                        (f32::from(nth) - 2.0) * 0.5 * go,
                        0.2 - up,
                        0.7,
                        share,
                    );
                }
            }
            // Over its head, and it rains.
            "cloud" => {
                let sway = (age * 1.8).sin() * 0.06;
                put(name, sway, -0.65, pop * 0.9, share);
                for nth in 0..5_u8 {
                    let go = (age * 1.9 + f32::from(nth) * 0.37).fract();
                    let dx = (f32::from(nth) - 2.0) * 0.16 + sway;
                    put("sweat", dx, -0.42 + go * 0.6, 0.35, share * (1.0 - go));
                }
            }
            _ => {}
        }
    }
}

/// How long words that burst out stay.
pub(crate) const BURSTS: f32 = 2.6;

/// The edge of all that is written large.
const EDGE: [u8; 3] = [46, 26, 52];

/// From the top of a letter to its foot, in something of `tone`.
fn glows(tone: Tone) -> ([u8; 3], [u8; 3]) {
    match tone {
        Tone::Tense => ([255, 214, 92], [246, 72, 62]),
        Tone::Sad => ([198, 224, 255], [104, 132, 236]),
        Tone::Funny => ([255, 244, 140], [255, 160, 48]),
        Tone::Warm => ([255, 214, 226], [255, 96, 148]),
        Tone::Grand => ([255, 246, 176], [250, 170, 40]),
        Tone::Plain => ([214, 246, 255], [70, 168, 236]),
    }
}

/// How large the fine pixels of `told` are for it to be `high` pixels high, and no
/// wider than `most`.
fn fits(told: &str, high: f32, most: f32) -> f32 {
    (high / letters::high(1.0)).min(most / letters::wide(told, 1.0).max(1.0))
}

/// How wide `told` is, `high` pixels high and no wider than `most`.
pub(crate) fn across(told: &str, high: f32, most: f32) -> f32 {
    letters::wide(told, fits(told, high, most))
}

/// `told` bursts out in the middle about `at`, a letter after another, and sways,
/// in the colours of `tone`: `high` pixels high, and no wider than `most`.
pub(crate) fn burst(
    overlay: &mut Overlay,
    told: &str,
    at: (f32, f32),
    tone: Tone,
    (age, high, most): (f32, f32, f32),
) {
    let share = ((BURSTS - age) / 0.25).clamp(0.0, 1.0);
    if age <= 0.0 || share <= 0.0 {
        return;
    }
    let size = fits(told, high, most);
    // It trembles at something tense.
    let shiver = if tone == Tone::Tense {
        (age * 47.0).sin() * (0.8 - age).max(0.0) * size * 4.0
    } else {
        0.0
    };
    let (top, foot) = glows(tone);
    let inks = Inks {
        top,
        foot,
        edge: EDGE,
        share,
    };
    letters::write(overlay, told, (at.0 + shiver, at.1), size, inks, |nth| {
        let late = nth as f32;
        let grown = popped(age, late * 0.04);
        // A wave through it, now and then.
        let wave = (age * 6.0 - late * 0.55).sin().max(0.0) * 2.4;
        (grown, wave)
    });
}

/// How long the face of one who saw it is on.
pub(crate) const GASPS: f32 = 2.4;

/// The face of `who`, who saw it, cut in at `at`, `side` wide, before beams that
/// turn, trembling, and what it has to say to that.
pub(crate) fn gasp(
    overlay: &mut Overlay,
    (who, told): (u32, &str),
    (at, side): ((f32, f32), f32),
    (tone, age): (Tone, f32),
    faces: Faces<'_>,
) {
    let share = shown(age, 0.0, GASPS);
    let Some(tile) = faces(Look::One(who)).filter(|_| share > 0.0) else {
        return;
    };
    let k = side / 48.0;
    // In from the side, too far, and back.
    let slid = (1.0 - popped(age, 0.0)).clamp(-0.12, 1.0);
    let (x, y) = (at.0 - slid * side * 1.4, at.1);
    let [back, beam] = match tone {
        Tone::Tense => [[226, 66, 74], [250, 128, 96]],
        Tone::Sad => [[82, 98, 176], [120, 140, 214]],
        Tone::Funny => [[250, 196, 62], [255, 226, 128]],
        Tone::Warm => [[250, 138, 168], [255, 184, 202]],
        _ => [[134, 98, 222], [178, 146, 246]],
    };
    let solid = |[r, g, b]: [u8; 3]| [r, g, b, (share * 255.0) as u8];
    let rim = 2.0 * k;
    let frame = side + rim * 4.0;
    overlay.fill(
        (x - rim * 2.0, y - rim * 2.0),
        (frame, frame),
        solid([40, 22, 44]),
    );
    let white = (x - rim, y - rim);
    overlay.fill(
        white,
        (side + rim * 2.0, side + rim * 2.0),
        solid([255, 255, 255]),
    );
    overlay.fill((x, y), (side, side), solid(back));
    let step = side / 6.0;
    for band in 0..7_u8 {
        let from = ((f32::from(band) * 2.0 + age * 5.0) % 14.0 - 1.0) * step / 2.0;
        let wide = (step / 2.0).min(side - from).min(from + step / 2.0);
        overlay.fill((x + from.max(0.0), y), (wide.max(0.0), side), solid(beam));
    }
    let shake = (age * 40.0).sin() * (0.7 - age).max(0.0) * 3.0 * k;
    let near = 1.0 + 0.08 * (age / GASPS);
    let large = side * near;
    let from = (x + (side - large) / 2.0 + shake, y + side - large);
    overlay.icon(from, (large, large), tile);
    let under = (x + side / 2.0, y + side + 9.0 * k);
    let size = fits(told, 11.0 * k, side * 1.2);
    let inks = Inks {
        top: [255, 255, 255],
        foot: [255, 232, 150],
        edge: EDGE,
        share,
    };
    letters::write(overlay, told, under, size, inks, |_| (1.0, 0.0));
}

/// The mole at the foot of the picture, its feet at `at`, each of its pixels
/// `size` wide: up from under it, as `tone` has it feel, and down again.
pub(crate) fn mole(overlay: &mut Overlay, at: (f32, f32), size: f32, tone: Tone, age: f32) {
    const STAYS: f32 = 3.6;
    if !(0.0..STAYS).contains(&age) {
        return;
    }
    let up = (age / 0.18).min((STAYS - age) / 0.25);
    let [top, under, lip, tongue] = match tone {
        Tone::Tense => ['w', 'k', 'r', 'r'],
        Tone::Sad => ['k', 'c', 'n', 'k'],
        Tone::Plain => ['k', 'k', 'k', 'n'],
        _ => ['k', 'n', 'r', 'p'],
    };
    let hop = match tone {
        Tone::Tense => (age * 33.0).sin() * 0.7,
        Tone::Sad => (age * 3.0).sin() * 0.4,
        _ => -(age * 9.0).sin().abs() * 3.0,
    };
    let high = MOLE.len() as f32;
    // As much of it as is up yet.
    let rows = ((high * up.clamp(0.0, 1.0)) as usize).min(MOLE.len());
    let middle = at.1 - rows as f32 * size / 2.0 + hop.min(0.0) * size;
    let sway = if tone == Tone::Tense { hop * size } else { 0.0 };
    drawn(
        overlay,
        &MOLE[..rows],
        (at.0 + sway, middle),
        (size, 1.0),
        |letter| {
            ink(match letter {
                '1' => top,
                '2' => under,
                '3' => lip,
                '4' => tongue,
                other => other,
            })
        },
    );
}

/// A breath of the soft colour of its tone along the edges of what is calm and sweet
/// (D-610), still, and hardly there.
pub(crate) fn glow(overlay: &mut Overlay, tone: Tone, (age, k): (f32, f32), size: (f32, f32)) {
    let share = (age / 1.2).clamp(0.0, 1.0);
    let [r, g, b] = match tone {
        Tone::Warm => [255, 178, 204],
        Tone::Funny => [255, 222, 140],
        Tone::Grand => [255, 208, 110],
        _ => [170, 216, 232],
    };
    const STEPS: u8 = 8;
    let step = 2.5 * k;
    // Within the bars above and below; thinner, the farther in.
    let bar = 18.0 * k;
    let (wide, high) = (size.0, size.1 - bar * 2.0);
    for nth in 0..STEPS {
        let left = 1.0 - f32::from(nth) / f32::from(STEPS);
        let ink = [r, g, b, (share * left * left * 9.0) as u8];
        let far = f32::from(nth) * step;
        overlay.fill((far, bar + far), (wide - far * 2.0, step), ink);
        overlay.fill(
            (far, bar + high - far - step),
            (wide - far * 2.0, step),
            ink,
        );
        let down = high - (far + step) * 2.0;
        overlay.fill((far, bar + far + step), (step, down), ink);
        overlay.fill((wide - far - step, bar + far + step), (step, down), ink);
    }
}

/// A star of seven points that turns, `half` from its middle at `at` to each, behind
/// what is held up (D-610): an edge, and within it two colours.
pub(crate) fn star(overlay: &mut Overlay, at: (f32, f32), half: f32, turn: f32, share: f32) {
    if half < 2.0 {
        return;
    }
    let corner = |nth: u8, half: f32| {
        let way = f32::from(nth) / 14.0 * std::f32::consts::TAU + turn;
        let out = if nth.is_multiple_of(2) {
            half
        } else {
            half * 0.66
        };
        (way.sin() * out, -way.cos() * out)
    };
    let step = (half / 24.0).max(1.0);
    for (half, [r, g, b]) in [
        (half, [72, 40, 62]),
        (half * 0.92, [255, 196, 72]),
        (half * 0.66, [255, 236, 168]),
    ] {
        let ink = [r, g, b, (share.clamp(0.0, 1.0) * 255.0) as u8];
        let mut y = -half;
        while y < half {
            // Where this row crosses its edges: in and out again, by turns.
            let middle = y + step / 2.0;
            let mut across: Vec<f32> = (0..14_u8)
                .filter_map(|nth| {
                    let (a, b) = (corner(nth, half), corner((nth + 1) % 14, half));
                    let over = (a.1 > middle) != (b.1 > middle);
                    over.then(|| a.0 + (b.0 - a.0) * (middle - a.1) / (b.1 - a.1))
                })
                .collect();
            across.sort_by(f32::total_cmp);
            for pair in across.as_chunks::<2>().0 {
                overlay.fill((at.0 + pair[0], at.1 + y), (pair[1] - pair[0], step), ink);
            }
            y += step;
        }
    }
}

/// How long what hit the glass is on it, in seconds.
const RUNS_DOWN: f32 = 4.5;

/// A white flash, and blood on the glass of the camera, `gore` of it: splats that run
/// down, and are wiped by and by (D-603).
pub(crate) fn splatter(overlay: &mut Overlay, gore: f32, (age, k): (f32, f32), size: (f32, f32)) {
    if !(0.0..RUNS_DOWN).contains(&age) {
        return;
    }
    let flash = (1.0 - age / 0.14).max(0.0);
    overlay.fill((0.0, 0.0), size, [255, 255, 255, (flash * 235.0) as u8]);
    let red = (1.0 - age / 0.9).max(0.0) * 0.34 * gore.min(1.0);
    overlay.fill((0.0, 0.0), size, [170, 10, 20, (red * 255.0) as u8]);
    let gone = ((RUNS_DOWN - age) / 1.2).min(1.0);
    let drawn = |nth: u32, salt: u32| (mixed(nth * 31 + salt) % 1000) as f32 / 999.0;
    let px = 3.0 * k;
    let inks = [[124, 21, 34], [179, 33, 43]];
    for nth in 0..(4.0 + gore.min(1.5) * 14.0) as u32 {
        // One after another, and about the edges more than in the middle.
        let since = age - drawn(nth, 1) * 0.16;
        if since < 0.0 {
            continue;
        }
        let turn = drawn(nth, 2) * std::f32::consts::TAU;
        let far = 0.3 + drawn(nth, 3) * 0.26;
        let at = (
            size.0 * (0.5 + turn.cos() * far),
            size.1 * (0.5 + turn.sin() * far),
        );
        let large = 2.5 + drawn(nth, 4) * drawn(nth, 4) * 8.0;
        let grown = large * (since / 0.07).min(1.0);
        let ran = (since * (0.4 + drawn(nth, 5)) * large * 1.6).min(large * 6.0);
        // One round, others half in it, and drops thrown out of it, long the way
        // they went.
        let mut rounds = vec![((0.0, 0.0), grown)];
        for bit in 0..9_u32 {
            let lot = nth * 131 + bit;
            let way = (bit as f32 + drawn(lot, 6)) / 9.0 * std::f32::consts::TAU;
            let out = if bit % 3 == 0 { 1.5 } else { 0.85 } + drawn(lot, 7) * 0.3;
            let size = if bit % 3 == 0 { 0.16 } else { 0.42 } + drawn(lot, 8) * 0.16;
            rounds.push((
                (way.cos() * out * grown, way.sin() * out * grown),
                size * grown,
            ));
        }
        for (edge, [r, g, b]) in [1.0, 0.0].into_iter().zip(inks) {
            let ink = [r, g, b, (gone * 255.0) as u8];
            for &((east, south), reach) in &rounds {
                let reach = reach + edge;
                let rows = reach.ceil() as i32;
                for row in -rows..=rows {
                    let high = row as f32;
                    let half = (reach * reach - high * high).max(0.0).sqrt().round();
                    if half > 0.0 {
                        let (x, y) = ((east - half).round(), south.round() + high);
                        let place = (at.0 + x * px, at.1 + y * px);
                        overlay.fill(place, (half * 2.0 * px, px), ink);
                    }
                }
            }
            if large > 4.0 {
                let wide = 2.0 + edge * 2.0;
                let place = (at.0 - wide * px / 2.0, at.1);
                overlay.fill(place, (wide * px, (ran + edge) * px), ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 9] = [
        "heart", "sweat", "vein", "star", "sparkle", "cloud", "flower", "note", "coin",
    ];
    const TONES: [Tone; 6] = [
        Tone::Plain,
        Tone::Tense,
        Tone::Sad,
        Tone::Funny,
        Tone::Warm,
        Tone::Grand,
    ];

    #[test]
    fn a_glow_is_about_what_is_sweet_and_blood_on_the_glass_runs_and_goes() {
        let size = (320.0, 240.0);
        for tone in TONES {
            let mut overlay = Overlay::default();
            glow(&mut overlay, tone, (3.0, 1.0), size);
            let last = *overlay.quads().last().unwrap();
            assert!(overlay.quads()[0].color[3] > last.color[3] && last.size.0 < 4.0);
            // Hardly there.
            assert!(
                overlay.quads().iter().all(|quad| quad.color[3] < 12),
                "{tone:?}"
            );
        }
        let blood = |gore: f32, age: f32| {
            let mut overlay = Overlay::default();
            splatter(&mut overlay, gore, (age, 1.0), size);
            overlay.quads().to_vec()
        };
        assert!(blood(1.0, -0.1).is_empty() && blood(1.0, RUNS_DOWN).is_empty());
        // It is white at first; then there is the more blood, the more there was.
        assert!(blood(1.0, 0.0)[0].color[3] > 200 && blood(1.0, 1.0)[0].color[3] == 0);
        assert!(blood(1.0, 1.0).len() > blood(0.2, 1.0).len());
        let low = |age: f32| {
            let quads = blood(1.0, age).into_iter().skip(2);
            quads.map(|quad| quad.size.1).fold(0.0, f32::max)
        };
        assert!(low(2.0) > low(0.5));
    }

    #[test]
    fn a_star_turns_behind_what_is_held_up() {
        let drawn = |half: f32, turn: f32| {
            let mut overlay = Overlay::default();
            star(&mut overlay, (100.0, 100.0), half, turn, 1.0);
            overlay.quads().to_vec()
        };
        assert!(drawn(1.0, 0.0).is_empty());
        let all = drawn(40.0, 0.3);
        assert!(all.len() > 60 && all != drawn(40.0, 0.5));
        let out = |at: f32| (at - 100.0).abs() < 42.0;
        assert!(
            all.iter()
                .all(|quad| out(quad.at.0) && out(quad.at.1) && quad.size.0 >= 0.0)
        );
    }

    #[test]
    fn every_drawing_is_made_of_colours_there_are_and_moves_and_goes() {
        for name in ALL {
            let art = drawing(name);
            assert!(art.len() > 5, "{name}");
            let mut letters = art.iter().flat_map(|row| row.chars());
            assert!(letters.all(|it| it == '.' || ink(it).is_some()), "{name}");
            let quads = |age: f32| {
                let mut overlay = Overlay::default();
                let named = [name.to_string()];
                feels(&mut overlay, &named, (100.0, 100.0), age, (32.0, 1.0));
                overlay.quads().to_vec()
            };
            assert!(!quads(1.0).is_empty() && quads(1.0) != quads(1.2), "{name}");
            assert!(quads(FEELS + 0.1).is_empty());
        }
        assert!(drawing("nothing").is_empty());
        let mut overlay = Overlay::default();
        let named = ["nothing".to_string()];
        feels(&mut overlay, &named, (100.0, 100.0), 1.0, (32.0, 1.0));
        assert!(overlay.quads().is_empty());
    }

    #[test]
    fn words_burst_out_letter_by_letter_no_wider_than_there_is_room() {
        for tone in TONES {
            let quads = |age: f32, most: f32| {
                let mut overlay = Overlay::default();
                let how = (age, 40.0, most);
                burst(&mut overlay, "AMAZING!", (300.0, 100.0), tone, how);
                overlay.quads().to_vec()
            };
            assert!(quads(0.0, 600.0).is_empty() && quads(BURSTS + 0.1, 600.0).is_empty());
            assert!(quads(0.1, 600.0).len() < quads(1.0, 600.0).len());
            let wide = |most: f32| {
                let all = quads(1.0, most);
                let left = all.iter().map(|it| it.at.0).fold(f32::MAX, f32::min);
                all.iter().map(|it| it.at.0 + it.size.0).fold(0.0, f32::max) - left
            };
            assert!(wide(90.0) < 120.0 && wide(600.0) > 150.0);
        }
    }

    #[test]
    fn one_who_saw_it_and_the_mole_come_and_go() {
        for tone in TONES {
            let face = |age: f32, tile: Option<u16>| {
                let mut overlay = Overlay::default();
                let place = ((10.0, 10.0), 96.0);
                gasp(&mut overlay, (3, "OH MY!"), place, (tone, age), &|_| tile);
                overlay.quads().len()
            };
            assert!(face(1.0, Some(4)) > 10);
            assert_eq!((face(1.0, None), face(GASPS + 0.1, Some(4))), (0, 0));
            let mole = |age: f32| {
                let mut overlay = Overlay::default();
                super::mole(&mut overlay, (50.0, 90.0), 2.0, tone, age);
                overlay.quads().len()
            };
            assert!(mole(0.05) < mole(1.0) && mole(1.0) > 60);
            assert_eq!((mole(-0.1), mole(9.0)), (0, 0));
        }
    }
}
