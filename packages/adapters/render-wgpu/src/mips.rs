//! The key mip chain and chunks (D-21).

use crate::{Key, index, key};

/// One level of a mip chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    /// Texels across.
    pub width: u32,
    /// Texels down.
    pub height: u32,
    /// The keys, row by row.
    pub keys: Vec<Key>,
}

/// The next smaller level, sized as GPUs size mip levels: half, rounded
/// down, at least one. Each texel is the most common tile of the 2x2
/// block it covers (the last texel of an odd row or column also covers
/// the leftover tile), ties going to the lower index, so the result never
/// depends on anything but the keys. Empty tiles count only when the
/// whole block is empty.
#[must_use]
pub fn reduce(level: &Level) -> Level {
    let width = (level.width / 2).max(1);
    let height = (level.height / 2).max(1);
    let mut keys = Vec::with_capacity(usize::try_from(width * height).unwrap_or(0));
    for y in 0..height {
        for x in 0..width {
            keys.push(texel(level, (x, y), (width, height)));
        }
    }
    Level {
        width,
        height,
        keys,
    }
}

/// One texel of the level below `level`, which is `size` texels: the
/// dominant tile of the block of `level` it covers.
#[must_use]
pub fn texel(level: &Level, at: (u32, u32), size: (u32, u32)) -> Key {
    let span = |texel: u32, full: u32, reduced: u32| {
        let start = texel * 2;
        let end = if texel + 1 == reduced {
            full
        } else {
            start + 2
        };
        start..end.max(start + 1).min(full.max(start + 1))
    };
    let mut block: Vec<u16> = Vec::with_capacity(4);
    for row in span(at.1, level.height, size.1) {
        for column in span(at.0, level.width, size.0) {
            let i = usize::try_from(row * level.width + column).unwrap_or(usize::MAX);
            if let Some(&key) = level.keys.get(i).filter(|&&k| index(k) != 0) {
                block.push(index(key));
            }
        }
    }
    block.sort_unstable();
    let mut best = (0usize, 0u16);
    for run in block.chunk_by(|a, b| a == b) {
        if run.len() > best.0 {
            best = (run.len(), run[0]);
        }
    }
    key(best.1)
}

/// The whole chain, from the full grid down to one texel.
#[must_use]
pub fn chain(width: u32, height: u32, keys: Vec<Key>) -> Vec<Level> {
    let mut levels = vec![Level {
        width,
        height,
        keys,
    }];
    while let Some(last) = levels.last().filter(|l| l.width > 1 || l.height > 1) {
        let next = reduce(last);
        levels.push(next);
    }
    levels
}

/// A rectangle of the grid drawn with one draw call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// The first column.
    pub x: u32,
    /// The first row.
    pub y: u32,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
}

/// Splits a grid into chunks of at most `size` by `size`.
#[must_use]
pub fn chunks(width: u32, height: u32, size: u32) -> Vec<Chunk> {
    let size = size.max(1);
    let mut chunks = Vec::new();
    for y in (0..height.max(1)).step_by(usize::try_from(size).unwrap_or(1)) {
        for x in (0..width.max(1)).step_by(usize::try_from(size).unwrap_or(1)) {
            chunks.push(Chunk {
                x,
                y,
                width: size.min(width.max(1).saturating_sub(x)),
                height: size.min(height.max(1).saturating_sub(y)),
            });
        }
    }
    chunks
}

/// The keys of one chunk of a grid `width` wide.
#[must_use]
pub fn cut(keys: &[Key], width: u32, chunk: Chunk) -> Vec<Key> {
    let mut out = Vec::new();
    for row in chunk.y..chunk.y.saturating_add(chunk.height) {
        let start = usize::try_from(row.saturating_mul(width).saturating_add(chunk.x))
            .unwrap_or(usize::MAX);
        let end = start.saturating_add(usize::try_from(chunk.width).unwrap_or(0));
        out.extend(keys.get(start..end).unwrap_or(&[]));
    }
    out.resize(
        usize::try_from(chunk.width.saturating_mul(chunk.height)).unwrap_or(0),
        key(0),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(width: u32, height: u32, tiles: &[u16]) -> Level {
        Level {
            width,
            height,
            keys: tiles.iter().map(|&t| key(t)).collect(),
        }
    }

    fn tiles(level: &Level) -> Vec<u16> {
        level.keys.iter().map(|&k| index(k)).collect()
    }

    #[test]
    fn keeps_the_dominant_tile_and_breaks_ties_low() {
        let reduced = reduce(&level(4, 2, &[3, 3, 0, 0, 5, 3, 0, 0]));
        assert_eq!((reduced.width, reduced.height), (2, 1));
        assert_eq!(tiles(&reduced), vec![3, 0]);
        assert_eq!(tiles(&reduce(&level(2, 2, &[7, 4, 0, 0]))), vec![4]);
        // An odd width: the last texel covers three tiles.
        assert_eq!(tiles(&reduce(&level(3, 1, &[9, 1, 1]))), vec![1]);
        assert_eq!(tiles(&reduce(&level(1, 1, &[6]))), vec![6]);
    }

    #[test]
    fn chains_down_to_one_texel() {
        let levels = chain(5, 3, vec![key(1); 15]);
        let sizes: Vec<(u32, u32)> = levels.iter().map(|l| (l.width, l.height)).collect();
        // GPU sizes: 5x3, 2x1, 1x1.
        assert_eq!(sizes, vec![(5, 3), (2, 1), (1, 1)]);
        assert_eq!(tiles(levels.last().unwrap()), vec![1]);
    }

    #[test]
    fn splits_into_chunks() {
        assert_eq!(
            chunks(5, 3, 4),
            vec![
                Chunk {
                    x: 0,
                    y: 0,
                    width: 4,
                    height: 3
                },
                Chunk {
                    x: 4,
                    y: 0,
                    width: 1,
                    height: 3
                }
            ]
        );
        assert_eq!(
            chunks(0, 0, 0),
            vec![Chunk {
                x: 0,
                y: 0,
                width: 1,
                height: 1
            }]
        );
        let keys: Vec<Key> = (0..6).map(key).collect();
        assert_eq!(
            cut(
                &keys,
                3,
                Chunk {
                    x: 1,
                    y: 0,
                    width: 2,
                    height: 2
                }
            ),
            vec![key(1), key(2), key(4), key(5)]
        );
        assert_eq!(
            cut(
                &[],
                3,
                Chunk {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1
                }
            ),
            vec![key(0)]
        );
    }
}
