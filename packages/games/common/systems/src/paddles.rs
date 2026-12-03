//! Paddles moved by held keys.

use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::rules::{held, move_paddle, value_mut};
use common_components::{Paddle, Tile};

/// The paddles kernel.
pub struct Paddles;

antwika_abi::reads! {
    /// The components `paddles` reads.
    pub struct PaddlesReads {
        held: crate::Held,
        paddle: crate::Paddle,
    }
}

antwika_abi::writes! {
    /// The components `paddles` writes.
    pub struct PaddlesWrites {
        tile: crate::Tile,
    }
}

impl CpuKernel for Paddles {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PaddlesReads::of(kernel);
        let (keys, paddles) = (held(reading.held), reading.paddle);
        let tick = kernel.tick();
        let Some(PaddlesWrites { tile: tiles, .. }) = PaddlesWrites::of(kernel) else {
            return Err(1);
        };
        for (&slot, words) in paddles
            .slots
            .iter()
            .zip(paddles.values.chunks(Paddle::WORDS))
        {
            let paddle = Paddle::read(words);
            value_mut(tiles, slot).into_iter().for_each(|value| {
                let mut at = Tile::read(value);
                move_paddle(&paddle, &mut at, keys, tick);
                at.write(value);
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::Held;
    use std::collections::BTreeMap;

    #[test]
    fn held_keys_move_paddles_within_their_range() {
        let system = system("paddles");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let paddle = |axis| {
            Paddle {
                axis,
                length: 3,
                minus: 0,
                plus: 1,
                min: 0,
                max: 5,
            }
            .to_words()
        };
        // Bit 1 held: plus, for both. Slot 2 is a paddle with no tile.
        let reads = [
            column(Held::WORDS as u32, &[(9, &[0b10])]),
            column(
                Paddle::WORDS as u32,
                &[(0, &paddle(0)), (1, &paddle(1)), (2, &paddle(0))],
            ),
        ];
        let mut writes = [column(
            Tile::WORDS as u32,
            &[
                (0, &Tile::at(2, 5).to_words()),
                (1, &Tile::at(2, 2).to_words()),
            ],
        )];
        run_system(system.as_ref(), &reads, &mut writes, 3, &BTreeMap::new()).unwrap();
        let at = |slot| Tile::read(writes[0].get(slot).unwrap());
        assert_eq!(at(0), Tile::at(2, 5), "at its end");
        assert_eq!(at(1), Tile::at(3, 2), "across");
    }
}
