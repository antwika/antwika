//! The idle game: a gold mine. Digging (input kind 6) gives a gold piece;
//! six kinds of producers, bought with input kinds 0 to 5, give gold
//! every tick, and each costs more than the last. Gold is counted in
//! thousandths, so slow producers still add up. Readouts show the gold
//! (source 0), the gold a second (1), and for producer `i` how many are
//! owned (10 + i), the next one's price (20 + i) and the key that buys
//! it (30 + i).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::{CpuKernel, Kernel, run_kernel};
use antwika_abi::{ABI_VERSION, export_plugin};
use arcade_components::rules::{join, show, split};
use arcade_components::{Mine, Position, Tier};

/// The idle kernel.
pub struct IdleMine;

/// Each producer's gold a second, in thousandths.
const RATES: [u64; 6] = [100, 1000, 8000, 47_000, 260_000, 1_400_000];
const TICKS_PER_SECOND: u64 = 60;
const THOUSANDTHS: u64 = 1000;

/// The next producer's price: 15% more, rounded up.
fn raised(cost: u64) -> u64 {
    cost.saturating_mul(115).div_ceil(100)
}

impl CpuKernel for IdleMine {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let positions = kernel.read(0);
        let presses: Vec<u32> = kernel
            .inputs()
            .filter(|(_, words)| words.first() == Some(&1))
            .map(|(kind, _)| kind)
            .collect();
        let [mines, tiers, readouts] = kernel.writes() else {
            return Err(1);
        };
        let Some(state) = mines.values.get_mut(..Mine::WORDS) else {
            return Ok(());
        };
        let mine = Mine::read(state);
        let mut gold = join(mine.gold_low, mine.gold_high);
        let mut all: Vec<Tier> = tiers.values.chunks(Tier::WORDS).map(Tier::read).collect();
        for press in presses {
            if press == 6 {
                gold = gold.saturating_add(THOUSANDTHS);
            }
            for tier in all.iter_mut().filter(|tier| tier.index == press) {
                let cost = join(tier.cost_low, tier.cost_high);
                if gold >= cost.saturating_mul(THOUSANDTHS) {
                    gold = gold.saturating_sub(cost.saturating_mul(THOUSANDTHS));
                    tier.owned = tier.owned.saturating_add(1);
                    (tier.cost_low, tier.cost_high) = split(raised(cost));
                }
            }
        }
        let rate: u64 = all
            .iter()
            .map(|tier| {
                let each = RATES
                    .get(usize::try_from(tier.index).unwrap_or(usize::MAX))
                    .copied()
                    .unwrap_or(0);
                each.saturating_mul(u64::from(tier.owned))
            })
            .fold(0, u64::saturating_add);
        let produced = rate.saturating_add(u64::from(mine.carry));
        gold = gold.saturating_add(produced / TICKS_PER_SECOND);
        let carry = u32::try_from(produced % TICKS_PER_SECOND).unwrap_or(0);
        for (tier, words) in all.iter_mut().zip(tiers.values.chunks_mut(Tier::WORDS)) {
            let affordable =
                gold >= join(tier.cost_low, tier.cost_high).saturating_mul(THOUSANDTHS);
            tier.glyph = tier.index.saturating_add(if affordable { 0 } else { 6 });
            tier.write(words);
        }
        let (gold_low, gold_high) = split(gold);
        Mine {
            gold_low,
            gold_high,
            carry,
        }
        .write(state);
        let number = |source: u32| {
            let tier = |offset: u32| {
                all.iter()
                    .find(|tier| tier.index == source.saturating_sub(offset))
            };
            match source {
                0 => gold / THOUSANDTHS,
                1 => rate / THOUSANDTHS,
                10..20 => tier(10).map_or(0, |tier| u64::from(tier.owned)),
                20..30 => tier(20).map_or(0, |tier| join(tier.cost_low, tier.cost_high)),
                _ => u64::from(source.saturating_sub(29)),
            }
        };
        show(
            readouts,
            |slot| positions.get(slot).map(|words| Position::read(words).x),
            number,
        );
        Ok(())
    }
}

static READS: [FfiStr; 1] = [FfiStr::new(Position::NAME)];
static WRITES: [FfiStr; 3] = [
    FfiStr::new(Mine::NAME),
    FfiStr::new(Tier::NAME),
    FfiStr::new(arcade_components::Readout::NAME),
];
static SCHEMAS: [SchemaEntry; 4] = [
    Position::SCHEMA,
    Mine::SCHEMA,
    Tier::SCHEMA,
    arcade_components::Readout::SCHEMA,
];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: FfiStr::new("idle"),
    reads: FfiSlice::new(&READS),
    writes: FfiSlice::new(&WRITES),
    wgsl: FfiStr::EMPTY,
    cpu: run_kernel::<IdleMine>,
}];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("arcade_idle"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use antwika_abi::host::load_descriptor;
    use antwika_domain::schema::SchemaHash;
    use antwika_ports::system::System;
    use antwika_test_kit::{column, run_system};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn system() -> Arc<dyn System> {
        let schemas: BTreeMap<String, SchemaHash> = SCHEMAS
            .iter()
            // SAFETY: static strings.
            .map(|entry| {
                (
                    unsafe { entry.component.as_str() }.unwrap().to_string(),
                    SchemaHash(entry.hash),
                )
            })
            .collect();
        // SAFETY: the descriptor is static.
        let plugin = unsafe { load_descriptor(descriptor(), &schemas, None) }.unwrap();
        Arc::clone(&plugin.systems[0])
    }

    #[test]
    fn fails_without_its_written_columns() {
        assert!(
            run_system(
                system().as_ref(),
                &[column(Position::WORDS as u32, &[])],
                &mut [],
                0,
                &BTreeMap::new()
            )
            .is_err()
        );
    }

    #[test]
    fn waits_without_a_mine() {
        let mut writes = [
            column(Mine::WORDS as u32, &[]),
            column(Tier::WORDS as u32, &[]),
            column(2, &[]),
        ];
        assert!(
            run_system(
                system().as_ref(),
                &[column(2, &[])],
                &mut writes,
                0,
                &BTreeMap::new()
            )
            .is_ok()
        );
    }
}
