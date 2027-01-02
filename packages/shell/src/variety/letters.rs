//! The letters large words are written in (D-588): heavy and round, each drawn
//! small by hand and made twice as fine, its corners smoothed, with an edge about
//! it. The font the rest is written in is made to be read small: blown up it was
//! all steps. A letter of another writing, as Hangul, is made of the font's all the
//! same, finer than these and as heavy (D-714).

use antwika_render_wgpu::font::Font;
use antwika_render_wgpu::overlay::Overlay;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Each letter, a row after another; how wide each is, is its own.
const DRAWN: &[(char, [&str; 9])] = &[
    (
        '0',
        [
            ".#####.", "#######", "##...##", "##..###", "##.####", "####.##", "###..##", "#######",
            ".#####.",
        ],
    ),
    (
        '4',
        [
            "....##.", "...###.", "..####.", ".##.##.", "##..##.", "#######", "#######", "....##.",
            "....##.",
        ],
    ),
    (
        '5',
        [
            "#######", "#######", "##.....", "######.", "#######", ".....##", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        '6',
        [
            ".#####.", "######.", "##.....", "######.", "#######", "##...##", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        '7',
        [
            "#######", "#######", ".....##", "....##.", "...###.", "...##..", "..###..", "..##...",
            "..##...",
        ],
    ),
    (
        '8',
        [
            ".#####.", "#######", "##...##", "#######", ".#####.", "#######", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        '9',
        [
            ".#####.", "#######", "##...##", "##...##", "#######", ".######", ".....##", ".######",
            ".#####.",
        ],
    ),
    (
        '&',
        [
            ".###...", "##.##..", "##.##..", ".###...", "####.##", "##.####", "##..##.", "#######",
            ".###.##",
        ],
    ),
    (
        '+',
        [
            "......", "......", "..##..", "..##..", "######", "######", "..##..", "..##..",
            "......",
        ],
    ),
    (
        'A',
        [
            ".#####.", "#######", "###.###", "##...##", "#######", "#######", "##...##", "##...##",
            "##...##",
        ],
    ),
    (
        'B',
        [
            "######.", "#######", "##...##", "##..###", "######.", "##..###", "##...##", "#######",
            "######.",
        ],
    ),
    (
        'C',
        [
            ".#####.", "#######", "##...##", "##.....", "##.....", "##.....", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        'D',
        [
            "#####..", "######.", "##..###", "##...##", "##...##", "##...##", "##..###", "######.",
            "#####..",
        ],
    ),
    (
        'E',
        [
            "######", "######", "##....", "##....", "#####.", "##....", "##....", "######",
            "######",
        ],
    ),
    (
        'F',
        [
            "######", "######", "##....", "##....", "#####.", "#####.", "##....", "##....",
            "##....",
        ],
    ),
    (
        'G',
        [
            ".#####.", "#######", "##...##", "##.....", "##.####", "##.####", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        'H',
        [
            "##...##", "##...##", "##...##", "#######", "#######", "#######", "##...##", "##...##",
            "##...##",
        ],
    ),
    (
        'I',
        [
            "####", "####", ".##.", ".##.", ".##.", ".##.", ".##.", "####", "####",
        ],
    ),
    (
        'J',
        [
            "...###", "...###", "....##", "....##", "....##", "##..##", "##..##", "######",
            ".####.",
        ],
    ),
    (
        'K',
        [
            "##...##", "##..###", "##.###.", "#####..", "####...", "#####..", "##.###.", "##..###",
            "##...##",
        ],
    ),
    (
        'L',
        [
            "##....", "##....", "##....", "##....", "##....", "##....", "##....", "######",
            "######",
        ],
    ),
    (
        'M',
        [
            "##....##", "###..###", "########", "########", "##.##.##", "##.##.##", "##....##",
            "##....##", "##....##",
        ],
    ),
    (
        'N',
        [
            "##...##", "###..##", "####.##", "#######", "##.####", "##..###", "##...##", "##...##",
            "##...##",
        ],
    ),
    (
        'O',
        [
            ".#####.", "#######", "##...##", "##...##", "##...##", "##...##", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        'P',
        [
            "######.", "#######", "##...##", "##...##", "#######", "######.", "##.....", "##.....",
            "##.....",
        ],
    ),
    (
        'Q',
        [
            ".#####.", "#######", "##...##", "##...##", "##...##", "##.#.##", "##.####", "######.",
            ".###.##",
        ],
    ),
    (
        'R',
        [
            "######.", "#######", "##...##", "##...##", "#######", "######.", "##.###.", "##..###",
            "##...##",
        ],
    ),
    (
        'S',
        [
            ".#####.", "#######", "##...##", "###....", ".#####.", "....###", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        'T',
        [
            "########", "########", "...##...", "...##...", "...##...", "...##...", "...##...",
            "...##...", "...##...",
        ],
    ),
    (
        'U',
        [
            "##...##", "##...##", "##...##", "##...##", "##...##", "##...##", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        'V',
        [
            "##...##", "##...##", "##...##", "##...##", "##...##", "###.###", ".#####.", "..###..",
            "...#...",
        ],
    ),
    (
        'W',
        [
            "##....##", "##....##", "##....##", "##.##.##", "##.##.##", "########", "########",
            "###..###", "##....##",
        ],
    ),
    (
        'X',
        [
            "##...##", "###.###", ".#####.", "..###..", "..###..", "..###..", ".#####.", "###.###",
            "##...##",
        ],
    ),
    (
        'Y',
        [
            "##....##", "##....##", "###..###", ".######.", "..####..", "...##...", "...##...",
            "...##...", "...##...",
        ],
    ),
    (
        'Z',
        [
            "#######", "#######", "....###", "...###.", "..###..", ".###...", "###....", "#######",
            "#######",
        ],
    ),
    (
        '1',
        [
            ".###", "####", "####", ".###", ".###", ".###", ".###", ".###", ".###",
        ],
    ),
    (
        '2',
        [
            ".#####.", "#######", "##...##", "....###", "...###.", "..###..", ".###...", "#######",
            "#######",
        ],
    ),
    (
        '3',
        [
            ".#####.", "#######", "##...##", "....###", "..####.", "....###", "##...##", "#######",
            ".#####.",
        ],
    ),
    (
        '!',
        [
            "###", "###", "###", "###", "###", ".#.", "...", "###", "###",
        ],
    ),
    (
        '?',
        [
            ".#####.", "#######", "##...##", "....###", "...###.", "...##..", ".......", "...##..",
            "...##..",
        ],
    ),
    ('.', ["..", "..", "..", "..", "..", "..", "..", "##", "##"]),
    (
        ',',
        [
            "...", "...", "...", "...", "...", "...", ".##", ".##", "##.",
        ],
    ),
    ('\'', ["##", "##", "#.", "..", "..", "..", "..", "..", ".."]),
    (
        '-',
        [
            ".....", ".....", ".....", ".....", "#####", "#####", ".....", ".....", ".....",
        ],
    ),
    (
        '~',
        [
            ".......", ".......", ".......", ".##...#", "#######", "#...##.", ".......", ".......",
            ".......",
        ],
    ),
    (
        ' ',
        [
            "...", "...", "...", "...", "...", "...", "...", "...", "...",
        ],
    ),
];

/// How many fine rows a letter is high, and how far its edge goes about it.
const HIGH: i32 = 18;
const EDGE: i32 = 2;
/// How many dots of one made of the font there are to a fine pixel, each way.
const GRAIN: i32 = 2;

/// Runs of what is filled: from where across, in which row, and how long.
type Runs = Vec<(i32, i32, i32)>;

/// A letter made fine: how wide it is, and what of it, and of its edge, is
/// filled, in parts of a fine pixel, `grain` to one.
struct Letter {
    wide: i32,
    grain: i32,
    body: Runs,
    edge: Runs,
}

/// The runs of the tiles, `wide` across and from row `rows.0` to `rows.1`, that
/// are filled.
fn runs((from, to): (i32, i32), rows: (i32, i32), filled: impl Fn(i32, i32) -> bool) -> Runs {
    let mut all = Runs::new();
    for y in rows.0..rows.1 {
        let mut x = from;
        while x < to {
            let long = (x..to).take_while(|&x| filled(x, y)).count() as i32;
            all.extend((long > 0).then_some((x, y, long)));
            x += long + 1;
        }
    }
    all
}

/// `drawn` made twice as fine, each corner that is one cut off or filled in.
fn fine(drawn: &[&str; 9]) -> Letter {
    let at = |x: i32, y: i32| {
        let row = usize::try_from(y).ok().and_then(|y| drawn.get(y));
        let row = row.map(|row| row.as_bytes());
        let is = usize::try_from(x)
            .ok()
            .zip(row)
            .and_then(|(x, row)| row.get(x));
        is == Some(&b'#')
    };
    // Of each quarter of a tile: as its two neighbours there are, if they are
    // alike and the other two are not as they are.
    let body = |x: i32, y: i32| {
        let (tx, ty) = (x.div_euclid(2), y.div_euclid(2));
        let across = if x.rem_euclid(2) == 0 { -1 } else { 1 };
        let down = if y.rem_euclid(2) == 0 { -1 } else { 1 };
        let (side, up) = (at(tx + across, ty), at(tx, ty + down));
        let (far, below) = (at(tx - across, ty), at(tx, ty - down));
        if side == up && side != below && up != far {
            side
        } else {
            at(tx, ty)
        }
    };
    let wide = drawn[0].len() as i32 * 2;
    // Round about it, its corners off.
    let edge = |x: i32, y: i32| {
        (-EDGE..=EDGE).any(|dy| {
            (-EDGE..=EDGE).any(|dx| dx * dx + dy * dy <= EDGE * EDGE + 1 && body(x + dx, y + dy))
        })
    };
    Letter {
        wide,
        grain: 1,
        body: runs((0, wide), (0, HIGH), body),
        edge: runs((-EDGE, wide + EDGE), (-EDGE, HIGH + EDGE), edge),
    }
}

/// The letter for `of` as the font has it, heavier, if it has it.
fn lettered(font: &Font, of: char) -> Option<Letter> {
    let high = HIGH * GRAIN;
    let (across, dots) = font.dots(of, high as usize)?;
    let across = across as i32;
    let at = |x: i32, y: i32| {
        let within = (0..across).contains(&x) && (0..high).contains(&y);
        within && dots[(y * across + x) as usize]
    };
    let body = |x: i32, y: i32| at(x, y) || at(x - 1, y) || at(x, y - 1);
    let far = EDGE * GRAIN;
    let edge = |x: i32, y: i32| {
        let mut round = (-far..=far).flat_map(|dy| (-far..=far).map(move |dx| (dx, dy)));
        round.any(|(dx, dy)| dx * dx + dy * dy <= far * far + 1 && body(x + dx, y + dy))
    };
    Some(Letter {
        wide: (across + GRAIN - 1) / GRAIN,
        grain: GRAIN,
        body: runs((0, across + 1), (0, high + 1), body),
        edge: runs((-far, across + far + 1), (-far, high + far + 1), edge),
    })
}

/// The letters made so far, and the font for those that are not drawn by hand.
struct Made {
    font: Font,
    all: BTreeMap<char, Rc<Letter>>,
}

thread_local! {
    static MADE: RefCell<Made> = RefCell::new(Made {
        font: Font::default(),
        all: DRAWN.iter().map(|(of, drawn)| (*of, Rc::new(fine(drawn)))).collect(),
    });
}

/// The letter for `of`, as a capital; what there is none for is a gap.
fn letter(of: char) -> Rc<Letter> {
    MADE.with_borrow_mut(|made| {
        let of = of.to_ascii_uppercase();
        if let Some(letter) = made.all.get(&of) {
            return Rc::clone(letter);
        }
        let own = of.is_alphabetic().then(|| lettered(&made.font, of));
        let letter = own.flatten().map(Rc::new);
        let letter = letter.unwrap_or_else(|| Rc::clone(&made.all[&' ']));
        made.all.insert(of, Rc::clone(&letter));
        letter
    })
}

/// How wide `text` is, each fine pixel `size` wide.
pub(crate) fn wide(text: &str, size: f32) -> f32 {
    let all = text.chars().map(|of| letter(of).wide + EDGE);
    (all.sum::<i32>() - EDGE).max(0) as f32 * size
}

/// How high any is.
pub(crate) fn high(size: f32) -> f32 {
    HIGH as f32 * size
}

/// How a word is coloured: its letters from the top of them to the foot, its edge,
/// and how much of all of it is seen.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inks {
    pub(crate) top: [u8; 3],
    pub(crate) foot: [u8; 3],
    pub(crate) edge: [u8; 3],
    pub(crate) share: f32,
}

/// Writes `text` with the middle of it at `at`, each fine pixel `size` wide; `moves`
/// has how large each letter is of that, by its place, and how far up it is, in
/// fine pixels.
pub(crate) fn write(
    overlay: &mut Overlay,
    text: &str,
    at: (f32, f32),
    size: f32,
    inks: Inks,
    moves: impl Fn(usize) -> (f32, f32),
) {
    let mut left = at.0 - wide(text, size) / 2.0;
    let mut placed = Vec::new();
    for (nth, of) in text.chars().enumerate() {
        let letter = letter(of);
        let across = letter.wide as f32 * size;
        let (grown, up) = moves(nth);
        let own = size * grown;
        let corner = (
            left + across / 2.0 - letter.wide as f32 * own / 2.0,
            at.1 - HIGH as f32 * own / 2.0 - up * size,
        );
        placed.extend((grown > 0.05).then_some((letter, corner, own)));
        left += across + EDGE as f32 * size;
    }
    let ink = |[r, g, b]: [u8; 3], share: f32| {
        [r, g, b, (share * inks.share.clamp(0.0, 1.0) * 255.0) as u8]
    };
    let mut put = |(x, y, long): (i32, i32, i32), corner: (f32, f32), own: f32, ink: [u8; 4]| {
        // Whole pixels of the screen, so that no row shows through between two.
        let row = |y: i32| (corner.1 + y as f32 * own).round();
        let from = (corner.0 + x as f32 * own, row(y));
        overlay.fill(from, (long as f32 * own, row(y + 1) - row(y)), ink);
    };
    // The shadow of all of it, then every edge, then the letters: none lies on
    // the one before.
    for (letter, corner, own) in &placed {
        let under = (corner.0, corner.1 + 2.0 * own);
        let own = own / letter.grain as f32;
        for run in &letter.edge {
            put(*run, under, own, ink(inks.edge, 1.0));
        }
    }
    for (letter, corner, own) in &placed {
        let own = own / letter.grain as f32;
        for run in &letter.edge {
            put(*run, *corner, own, ink(inks.edge, 1.0));
        }
    }
    for (letter, corner, own) in &placed {
        let own = own / letter.grain as f32;
        for run in &letter.body {
            let along = (run.1 as f32 / (HIGH * letter.grain - 1) as f32).min(1.0);
            let mix = |at: usize| {
                let (top, foot) = (f32::from(inks.top[at]), f32::from(inks.foot[at]));
                (top + (foot - top) * along) as u8
            };
            put(*run, *corner, own, ink([mix(0), mix(1), mix(2)], 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_as_wide_all_the_way_down_and_has_an_edge_about_it() {
        for (of, drawn) in DRAWN {
            assert!(drawn.iter().all(|row| row.len() == drawn[0].len()), "{of}");
            assert!(
                drawn
                    .iter()
                    .all(|row| row.chars().all(|it| "#.".contains(it)))
            );
            let area = |runs: &Runs| runs.iter().map(|run| run.2).sum::<i32>();
            let made = letter(*of);
            assert!(*of == ' ' || area(&made.edge) > area(&made.body), "{of}");
            assert!(*of == ' ' || area(&made.body) > 8, "{of}");
        }
        // Small ones as capitals, and what is none a gap.
        assert_eq!(wide("wow", 2.0), wide("WOW", 2.0));
        assert_eq!(wide("%", 1.0), wide(" ", 1.0));
        assert_eq!(wide("", 1.0), 0.0);
        // One of another writing is as the font has it, as high and no lighter (D-714).
        let hangul = letter('\u{d55c}');
        assert!((14..22).contains(&hangul.wide) && hangul.grain == GRAIN);
        let last = hangul.body.iter().map(|run| run.1).max().unwrap();
        assert!((HIGH * GRAIN - 4..=HIGH * GRAIN).contains(&last), "{last}");
        assert!(hangul.edge.iter().all(|run| run.1 >= -EDGE * GRAIN));
    }

    #[test]
    fn a_word_is_written_about_its_middle_and_each_letter_moves_by_itself() {
        let inks = Inks {
            top: [255; 3],
            foot: [200; 3],
            edge: [0; 3],
            share: 1.0,
        };
        let drawn = |moves: &dyn Fn(usize) -> (f32, f32)| {
            let mut overlay = Overlay::default();
            write(&mut overlay, "OH NO!", (200.0, 100.0), 2.0, inks, moves);
            let quads = overlay.quads();
            let left = quads.iter().map(|it| it.at.0).fold(f32::MAX, f32::min);
            let right = quads
                .iter()
                .map(|it| it.at.0 + it.size.0)
                .fold(0.0, f32::max);
            let top = quads.iter().map(|it| it.at.1).fold(f32::MAX, f32::min);
            (quads.len(), (left + right) / 2.0, top)
        };
        let still = drawn(&|_| (1.0, 0.0));
        assert!((still.1 - 200.0).abs() < 2.0);
        assert!(drawn(&|nth| (1.0, if nth == 0 { 9.0 } else { 0.0 })).2 < still.2 - 10.0);
        assert!(drawn(&|nth| (if nth > 2 { 0.0 } else { 1.0 }, 0.0)).0 < still.0);
    }
}
