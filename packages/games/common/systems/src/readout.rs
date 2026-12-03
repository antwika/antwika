//! Numbers shown on readouts.

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::rules::{join, show};
use common_components::{Number, Position};

/// The readout kernel.
pub struct ShowNumbers;

antwika_abi::reads! {
    /// The components `readout` reads.
    pub struct ShowNumbersReads {
        number: crate::Number,
        position: crate::Position,
    }
}

antwika_abi::writes! {
    /// The components `readout` writes.
    pub struct ShowNumbersWrites {
        readout: crate::Readout,
    }
}

impl CpuKernel for ShowNumbers {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = ShowNumbersReads::of(kernel);
        let (numbers, positions) = (reading.number, reading.position);
        let by_source: Vec<(u32, u64)> = numbers
            .values
            .chunks(Number::WORDS)
            .map(|words| {
                let number = Number::read(words);
                (number.source, join(number.low, number.high))
            })
            .collect();
        let Some(ShowNumbersWrites {
            readout: readouts, ..
        }) = ShowNumbersWrites::of(kernel)
        else {
            return Err(1);
        };
        show(
            readouts,
            |slot| positions.get(slot).map(|words| Position::read(words).x),
            |source| {
                by_source
                    .iter()
                    .find(|(shown, _)| *shown == source)
                    .map_or(0, |&(_, value)| value)
            },
        );
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::Readout;
    use std::collections::BTreeMap;

    #[test]
    fn shows_each_number_on_the_readouts_of_its_source() {
        let system = system("readout");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let number = |source, low| {
            Number {
                source,
                low,
                high: 0,
            }
            .to_words()
        };
        let reads = [
            column(Number::WORDS as u32, &[(0, &number(1, 42))]),
            column(
                Position::WORDS as u32,
                &[
                    (1, &Position::at(4, 0).to_words()),
                    (2, &Position::at(5, 0).to_words()),
                    (3, &Position::at(9, 0).to_words()),
                ],
            ),
        ];
        let glyph = |source| Readout { source, glyph: 0 }.to_words();
        // Source 1 in two places shows 42; source 2, with no number, 0.
        let mut writes = [column(
            Readout::WORDS as u32,
            &[(1, &glyph(1)), (2, &glyph(1)), (3, &glyph(2))],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 4, &BTreeMap::new()).unwrap();
        let shown: Vec<u32> = (1..4)
            .map(|slot| Readout::read(writes[0].get(slot).unwrap()).glyph)
            .collect();
        assert_eq!(shown, vec![5, 3, 1]);
    }
}
