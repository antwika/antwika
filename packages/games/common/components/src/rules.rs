//! Rules games share: finding a value in a written column,
//! entities by slot, keys held and pressed, moving a paddle, a speed that
//! eases toward a goal, numbers in two words, and numbers as readout
//! glyphs.

use crate::Readout;
use antwika_abi::kernel::WriteColumn;
use antwika_domain::entity::Entity;

/// A slot's value in a written column.
#[must_use]
pub fn value_mut<'a>(column: &'a mut WriteColumn<'_>, slot: u32) -> Option<&'a mut [u32]> {
    let index = column.slots.binary_search(&slot).ok()?;
    let words = usize::try_from(column.words).ok()?;
    let start = index.checked_mul(words)?;
    column.values.get_mut(start..start.checked_add(words)?)
}

/// The entity in `slot`, at the generation the kernel sees.
#[must_use]
pub fn entity(generations: &[u32], slot: u32) -> Entity {
    let generation = usize::try_from(slot)
        .ok()
        .and_then(|index| generations.get(index))
        .copied()
        .unwrap_or(0);
    Entity::new(slot, generation)
}

/// A number from its low and high words.
#[must_use]
pub fn join(low: u32, high: u32) -> u64 {
    u64::from(high).checked_shl(32).unwrap_or(0) | u64::from(low)
}

/// A number's low and high words.
#[must_use]
pub fn split(value: u64) -> (u32, u32) {
    let low = u32::try_from(value & u64::from(u32::MAX)).unwrap_or(0);
    let high = u32::try_from(value.checked_shr(32).unwrap_or(0)).unwrap_or(0);
    (low, high)
}

/// The glyph of a digit.
fn digit(value: u64) -> u32 {
    u32::try_from(value % 10).unwrap_or(0).saturating_add(1)
}

/// How a number reads in five places at most, as readout glyphs (0
/// blank, 1 to 10 the digits, 11 ".", then K, M, B, T and Q): whole up
/// to 99999, then three significant digits and a suffix, like "12.3K".
#[must_use]
pub fn readout(value: u64) -> [u32; 5] {
    let mut glyphs = [0; 5];
    if value < 100_000 {
        let text: Vec<u32> = value
            .to_string()
            .bytes()
            .map(|byte| u32::from(byte.saturating_sub(b'0')).saturating_add(1))
            .collect();
        glyphs[..text.len()].copy_from_slice(&text);
        return glyphs;
    }
    // In hundredths of the suffix (12 K, then M, B, T and Q): 100 to
    // 99999, or as many as fit past Q.
    let mut units = value / 10;
    let mut suffix = 12u32;
    while units >= 100_000 && suffix < 16 {
        units /= 1000;
        suffix = suffix.saturating_add(1);
    }
    let units = units.min(99_999);
    let shown = match units {
        10_000.. => [
            digit(units / 10_000),
            digit(units / 1000),
            digit(units / 100),
            suffix,
            0,
        ],
        1000.. => [
            digit(units / 1000),
            digit(units / 100),
            11,
            digit(units / 10),
            suffix,
        ],
        _ => [
            digit(units / 100),
            11,
            digit(units / 10),
            digit(units),
            suffix,
        ],
    };
    glyphs.copy_from_slice(&shown);
    glyphs
}

/// Writes every readout's glyph: the number its source shows, from
/// `number`, in the place its column, from `column`, gives it.
pub fn show(
    readouts: &mut WriteColumn<'_>,
    mut column: impl FnMut(u32) -> Option<i32>,
    number: impl Fn(u32) -> u64,
) {
    let placed: Vec<Option<(u32, i32)>> = readouts
        .slots
        .iter()
        .zip(readouts.values.chunks(Readout::WORDS))
        .map(|(&slot, words)| Some((Readout::read(words).source, column(slot)?)))
        .collect();
    for ((_, words), place) in readouts.entries().zip(&placed) {
        let Some((source, x)) = *place else { continue };
        let first = placed
            .iter()
            .flatten()
            .filter(|other| other.0 == source)
            .map(|other| other.1)
            .min()
            .unwrap_or(x);
        let place = usize::try_from(x.saturating_sub(first)).unwrap_or(usize::MAX);
        let glyph = readout(number(source)).get(place).copied().unwrap_or(0);
        Readout { source, glyph }.write(words);
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::Position;

    #[test]
    fn readouts_show_their_number_by_place() {
        // Source 0 at x 4, 5 and 6; source 1 at x 9; slot 7 has no
        // position and is left as it is.
        let slots = [1, 2, 3, 4, 7];
        let mut values = [0, 9, 0, 9, 0, 9, 1, 9, 0, 9];
        let mut readouts = WriteColumn {
            words: 2,
            slots: &slots,
            values: &mut values,
        };
        let position_slots = [1, 2, 3, 4];
        let mut places = [5, 0, 4, 0, 6, 0, 9, 0];
        let mut positions = WriteColumn {
            words: 2,
            slots: &position_slots,
            values: &mut places,
        };
        let column = |slot| value_mut(&mut positions, slot).map(|words| Position::read(words).x);
        show(
            &mut readouts,
            column,
            |source| {
                if source == 0 { 42 } else { 7 }
            },
        );
        assert_eq!(values, [0, 3, 0, 5, 0, 0, 1, 8, 0, 9]);
    }

    #[test]
    fn entities_by_number() {
        assert_eq!(entity(&[3, 9], 1), Entity::new(1, 9));
        assert_eq!(entity(&[], 5), Entity::new(5, 0));
    }

    #[test]
    fn numbers_cross_in_two_words() {
        assert_eq!(split(join(7, 9)), (7, 9));
        assert_eq!(join(1, 1), (1 << 32) + 1);
    }

    #[test]
    fn numbers_read_in_five_places() {
        let text = |value| {
            readout(value)
                .iter()
                .map(|&glyph| match glyph {
                    0 => ' ',
                    1..=10 => char::from(b'0' + glyph as u8 - 1),
                    11 => '.',
                    _ => ['K', 'M', 'B', 'T', 'Q'][glyph as usize - 12],
                })
                .collect::<String>()
        };
        assert_eq!(text(0), "0    ");
        assert_eq!(text(99_999), "99999");
        assert_eq!(text(100_000), "100K ");
        assert_eq!(text(1_234_567), "1.23M");
        assert_eq!(text(12_345_678), "12.3M");
        assert_eq!(text(4_200_000_000_000_000), "4.20Q");
        assert_eq!(text(u64::MAX), "999Q ");
    }

    #[test]
    fn finds_values_in_written_columns() {
        let slots = [2, 5];
        let mut values = [20, 21, 50, 51];
        let mut column = WriteColumn {
            words: 2,
            slots: &slots,
            values: &mut values,
        };
        assert_eq!(value_mut(&mut column, 5), Some(&mut [50, 51][..]));
        assert_eq!(value_mut(&mut column, 3), None);
    }
}
