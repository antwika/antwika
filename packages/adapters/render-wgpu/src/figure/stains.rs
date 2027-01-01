//! What is on a creature of what it did and got into (D-609): its looks `blood`, `dirt`
//! and `dust`, each `1` to `3`, painted over it pixel by pixel. They are where they
//! were however it stands, and the more there is, the more of them: none moves.

use super::paint::Picture;
use std::collections::BTreeMap;

const BLOOD: [f32; 3] = [158.0, 26.0, 36.0];
const DIRT: [f32; 3] = [104.0, 74.0, 46.0];
const DUST: [f32; 3] = [186.0, 176.0, 164.0];

/// A number from none to a hundred drawn by `of`.
fn drawn(of: [i32; 3]) -> i32 {
    let mut lot = 0x9e37_79b9_u32;
    for part in of {
        lot = (lot ^ part.cast_unsigned()).wrapping_mul(0x85eb_ca6b);
        lot ^= lot >> 13;
    }
    (lot % 101).cast_signed()
}

/// Paints what `looks` has of them over `picture`, `by` pixels to one of the art,
/// but for its lines, in `ink`.
pub(super) fn lay(picture: &mut Picture, looks: &BTreeMap<String, String>, ink: [u8; 3], by: i32) {
    let much = |of: &str| -> i32 {
        let much = looks.get(of).and_then(|much| much.parse().ok());
        much.unwrap_or(0)
    };
    let (blood, dirt, dust) = (much("blood"), much("dirt"), much("dust"));
    if blood + dirt + dust == 0 {
        return;
    }
    let side = picture.side;
    let filled = picture
        .pixels
        .iter()
        .enumerate()
        .filter(|(_, it)| it[3] > 0);
    let rows = filled.map(|(at, _)| at as i32 / side);
    let (Some(top), Some(foot)) = (rows.clone().min(), rows.max()) else {
        return;
    };
    let high = ((foot - top) / by).max(1);
    // Where it was splashed: all over its front and its arms, and a little in its
    // face, but for its eyes.
    let blots: Vec<(i32, i32, i32)> = (0..blood * (blood + 3))
        .map(|nth| {
            // Evenly about, whatever there is of them.
            let across = (nth * 13 + 4) % 23 - 11;
            let down = high * (44 + (nth * 17 + drawn([nth, 2, 7]) / 9) % 50) / 100;
            (across, down, [0, 4, 2, 0, 5][(nth % 5) as usize])
        })
        .chain((0..blood).map(|nth| (nth * 11 % 17 - 8, high * (16 + nth * 9) / 100, 0)))
        .collect();
    for (at, pixel) in picture.pixels.iter_mut().enumerate() {
        let (x, y) = (at as i32 % side, at as i32 / side);
        // By whole pixels of the art, from its middle and its top.
        let (x, y) = ((x - side / 2).div_euclid(by), (y - top).div_euclid(by));
        if pixel[3] == 0 || pixel[..3] == ink {
            continue;
        }
        // As light as it was there.
        let light = f32::from(pixel[0]) * 0.3 + f32::from(pixel[1]) * 0.59;
        let light = ((light + f32::from(pixel[2]) * 0.11) / 150.0).clamp(0.6, 1.25);
        let mut cover = |color: [f32; 3], share: f32| {
            for (to, color) in pixel.iter_mut().zip(color) {
                let to_ = f32::from(*to);
                *to = (to_ + (color * light - to_) * share).clamp(0.0, 255.0) as u8;
            }
        };
        if dust > 0 {
            let patch = drawn([x.div_euclid(2), y.div_euclid(2), 3]) < dust * 12;
            cover(DUST, dust as f32 * 0.09 + if patch { 0.34 } else { 0.0 });
        }
        // Up from its feet.
        let low = y * 100 / high;
        let patch = drawn([x.div_euclid(2), y, 5]);
        if dirt > 0 && patch < (low - 40).max(4) * dirt * 2 / 3 {
            cover(DIRT, 0.72);
        }
        let wet = (0..).zip(&blots).any(|(nth, &(across, down, size))| {
            // Longer one way than the other, as far out to each side as it happened
            // to be thrown, and with specks about it.
            let (dx, dy) = (x - across, y - down);
            let long = drawn([nth, 4, 7]);
            let (wide, high) = match long % 3 {
                0 => (1, 3),
                1 => (3, 1),
                _ => (2, 2),
            };
            let far = dx * dx * wide + dy * dy * high;
            let side = (dx.signum() + 1) * 3 + dy.signum() + 1;
            let reach = size * 2 * (35 + drawn([nth, side, 9]) * 3 / 2) / 100;
            let speck = far <= size * 7 + 2 && drawn([x, y, nth]) < 9;
            far <= reach || speck || (dx == 0 && (0..=1 + size / 3).contains(&dy))
        });
        if wet {
            cover(BLOOD, 0.86);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [u8; 3] = [9, 9, 9];

    fn stained(looks: &[(&str, &str)], by: i32) -> Vec<[u8; 4]> {
        let side = 40 * by;
        let pixels = (0..side * side).map(|at| {
            let (x, y) = (at % side / by, at / side / by);
            match ((8..32).contains(&x), (4..36).contains(&y)) {
                (true, true) if x == 8 => [INK[0], INK[1], INK[2], 255],
                (true, true) => [150, 150, 150, 255],
                _ => [0; 4],
            }
        });
        let mut picture = Picture {
            side,
            pixels: pixels.collect(),
            near: Vec::new(),
        };
        let looks = looks
            .iter()
            .map(|(of, much)| (of.to_string(), much.to_string()));
        lay(&mut picture, &looks.collect(), INK, by);
        picture.pixels
    }

    #[test]
    fn the_more_there_is_on_it_the_more_shows_and_its_lines_and_the_air_stay_clean() {
        let clean = stained(&[], 1);
        for of in ["blood", "dirt", "dust"] {
            let changed = |much: &str| {
                let own = stained(&[(of, much)], 1);
                let pairs = clean.iter().zip(&own);
                for (was, is) in pairs
                    .clone()
                    .filter(|(was, _)| was[..3] == INK || was[3] == 0)
                {
                    assert_eq!(was, is);
                }
                let far = |(was, is): (&[u8; 4], &[u8; 4])| {
                    (0..3)
                        .map(|at| u32::from(was[at].abs_diff(is[at])))
                        .sum::<u32>()
                };
                pairs.map(far).sum::<u32>()
            };
            assert!(changed("1") > 0, "{of}");
            assert!(
                changed("1") < changed("2") && changed("2") < changed("3"),
                "{of}"
            );
        }
        // Dirt is on its feet more than on its head.
        let dirty = stained(&[("dirt", "3")], 1);
        let brown = |rows: std::ops::Range<usize>| {
            let all = dirty[rows.start * 40..rows.end * 40].iter();
            all.filter(|it| it[3] > 0 && it[0] > it[2] + 20).count()
        };
        assert!(brown(26..36) > brown(4..14) * 3);
    }

    #[test]
    fn close_up_each_is_where_it_is_from_afar() {
        let looks = [("blood", "3"), ("dirt", "2"), ("dust", "1")];
        let (small, large) = (stained(&looks, 1), stained(&looks, 3));
        for (at, pixel) in small.iter().enumerate() {
            let (x, y) = (at % 40 * 3 + 1, at / 40 * 3 + 1);
            assert_eq!(*pixel, large[y * 120 + x]);
        }
        // Nothing there, nothing to stain.
        let mut none = Picture {
            side: 2,
            pixels: vec![[0; 4]; 4],
            near: Vec::new(),
        };
        let looks = [("dust".to_string(), "3".to_string())].into();
        lay(&mut none, &looks, INK, 1);
        assert_eq!(none.pixels, [[0; 4]; 4]);
    }
}
