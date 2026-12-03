//! Packs a kernel's columns into the four buffers the prelude reads.

use antwika_domain::schema::{FieldKind, Merge, limited};
use antwika_ports::system::{KernelInput, KernelOutput};

/// Where a written column that is not merged has no accumulators.
const ABSENT: u32 = u32::MAX;
/// Flips a signed word so that unsigned order is signed order.
const SIGN: u32 = 1 << 31;

/// The four buffers of one kernel run, as words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packed {
    /// Offsets, lengths and the tick and seed.
    pub header: Vec<u32>,
    /// Generations, read columns and written slots.
    pub data: Vec<u32>,
    /// The written values.
    pub out: Vec<u32>,
    /// Two words for each word of a merged column's values, which a
    /// kernel's contributions go into atomically (D-71).
    pub merged: Vec<u32>,
    /// Where each written column's values start in `out`.
    pub write_offsets: Vec<usize>,
    /// How many threads to run: the longest written column.
    pub invocations: u32,
}

fn len(values: &[u32]) -> u32 {
    u32::try_from(values.len()).unwrap_or(u32::MAX)
}

fn append(data: &mut Vec<u32>, values: &[u32]) -> u32 {
    let offset = len(data);
    data.extend_from_slice(values);
    offset
}

/// Packs a kernel run's input and written columns.
#[must_use]
pub fn pack(input: &KernelInput<'_>, output: &KernelOutput<'_>) -> Packed {
    let [tick_low, tick_high] = split(input.tick);
    let [seed_low, seed_high] = split(input.seed);
    let mut data = Vec::new();
    let generations = append(&mut data, input.generations);
    let mut header = vec![
        tick_low,
        tick_high,
        seed_low,
        seed_high,
        generations,
        len(input.generations),
        len_of(input.reads.len()),
        len_of(output.writes.len()),
    ];
    for column in input.reads {
        let slots = append(&mut data, column.slots);
        let values = append(&mut data, column.values);
        let sparse = append(&mut data, column.sparse);
        header.extend([
            column.words,
            slots,
            len(column.slots),
            values,
            sparse,
            len(column.sparse),
        ]);
    }
    let mut out = Vec::new();
    let mut merged = Vec::new();
    let mut write_offsets = Vec::new();
    let mut invocations = 0;
    for column in &output.writes {
        let slots = append(&mut data, column.slots);
        write_offsets.push(out.len());
        let values = append(&mut out, column.values);
        let accumulators = if column.merge.is_empty() {
            ABSENT
        } else {
            let at = len(&merged);
            for (&value, &code) in column.values.iter().zip(column.merge.iter().cycle()) {
                merged.extend(accumulate(value, code));
            }
            at
        };
        header.extend([column.words, slots, len(column.slots), values, accumulators]);
        invocations = invocations.max(len(column.slots));
    }
    Packed {
        header,
        data,
        out,
        merged,
        write_offsets,
        invocations,
    }
}

fn len_of(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn split(value: u64) -> [u32; 2] {
    let [a, b, c, d, e, f, g, h] = value.to_le_bytes();
    [
        u32::from_le_bytes([a, b, c, d]),
        u32::from_le_bytes([e, f, g, h]),
    ]
}

/// A merged word as its accumulator: a sum as 64 bits, a signed least
/// or most with its sign bit flipped, the rest as it is.
fn accumulate(value: u32, code: u32) -> [u32; 2] {
    match Merge::from_word_code(code) {
        Some((Merge::Sum, kind)) => {
            let negative = kind != FieldKind::U32 && value & SIGN != 0;
            [value, if negative { u32::MAX } else { 0 }]
        }
        Some((Merge::Min | Merge::Max, kind)) if kind != FieldKind::U32 => [value ^ SIGN, 0],
        _ => [value, 0],
    }
}

/// An accumulator back as a word: a sum limited to the field's range.
fn settle([low, high]: [u32; 2], code: u32) -> u32 {
    match Merge::from_word_code(code) {
        Some((Merge::Sum, kind)) => {
            let wide = (u64::from(high) << 32 | u64::from(low)).cast_signed();
            limited(kind, wide)
        }
        Some((Merge::Min | Merge::Max, kind)) if kind != FieldKind::U32 => low ^ SIGN,
        _ => low,
    }
}

/// Copies the values a kernel wrote back into the written columns, and
/// a merged column's from its accumulators.
pub fn unpack(packed: &Packed, out: &[u32], merged: &[u32], output: &mut KernelOutput<'_>) {
    let mut accumulators = merged.as_chunks::<2>().0.iter();
    for (column, &offset) in output.writes.iter_mut().zip(&packed.write_offsets) {
        let end = offset.saturating_add(column.values.len());
        if let Some(values) = out.get(offset..end) {
            column.values.copy_from_slice(values);
        }
        if column.merge.is_empty() {
            continue;
        }
        for ((value, &code), pair) in column
            .values
            .iter_mut()
            .zip(column.merge.iter().cycle())
            .zip(accumulators.by_ref())
        {
            *value = settle(*pair, code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;
    use antwika_ports::system::ColumnWrite;
    use std::collections::BTreeMap;

    #[test]
    fn packs_offsets_the_prelude_understands() {
        let read = SparseSet::from_parts(1, vec![1], vec![7]).unwrap();
        let reads = [read.view()];
        let config = BTreeMap::new();
        let input = KernelInput {
            tick: (2 << 32) | 1,
            seed: 3,
            lineage: 0,
            frame: 0,
            generations: &[0, 0],
            reads: &reads,
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let (mut slots, mut values) = (vec![0, 1], vec![5, 6]);
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 1,
                slots: &mut slots,
                values: &mut values,
                merge: &[],
            }],
            commands: vec![],
        };
        let packed = pack(&input, &output);
        assert_eq!(&packed.header[..8], &[1, 2, 3, 0, 0, 2, 1, 1]);
        // generations, then slots [1], values [7], sparse [ABSENT, 0],
        // then the written slots.
        assert_eq!(packed.data, vec![0, 0, 1, 7, u32::MAX, 0, 0, 1]);
        assert_eq!(&packed.header[8..14], &[1, 2, 1, 3, 4, 2]);
        assert_eq!(&packed.header[14..], &[1, 6, 2, 0, u32::MAX]);
        assert_eq!(packed.invocations, 2);
        unpack(&packed, &[8, 9], &[], &mut output);
        assert_eq!(output.writes[0].values, &[8, 9]);
        unpack(&packed, &[], &[], &mut output);
        assert_eq!(output.writes[0].values, &[8, 9]);
    }

    #[test]
    fn merged_words_go_through_accumulators_and_back() {
        let code = |merge, kind| Merge::word_code(Some(merge), kind);
        let sum = code(Merge::Sum, FieldKind::I32);
        let low = code(Merge::Min, FieldKind::Fx);
        let high = code(Merge::Max, FieldKind::U32);
        let any = code(Merge::Any, FieldKind::Bool);
        assert_eq!(
            accumulate((-2i32).cast_unsigned(), sum),
            [u32::MAX - 1, u32::MAX]
        );
        assert_eq!(accumulate(5, code(Merge::Sum, FieldKind::U32)), [5, 0]);
        assert_eq!(accumulate(0, low), [SIGN, 0]);
        assert_eq!(accumulate(7, high), [7, 0]);
        assert_eq!(
            settle([u32::MAX - 1, u32::MAX], sum),
            (-2i32).cast_unsigned()
        );
        assert_eq!(
            settle([0, 1], sum),
            i32::MAX.cast_unsigned(),
            "past the top"
        );
        assert_eq!(settle([SIGN, 0], low), 0);
        assert_eq!(settle([1, 0], any), 1);
        let config = BTreeMap::new();
        let input = KernelInput {
            tick: 0,
            seed: 0,
            lineage: 0,
            frame: 0,
            generations: &[],
            reads: &[],
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let merges = [sum, any];
        let (mut slots, mut values) = (vec![3], vec![0, 0]);
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 2,
                slots: &mut slots,
                values: &mut values,
                merge: &merges,
            }],
            commands: vec![],
        };
        let packed = pack(&input, &output);
        assert_eq!(packed.merged, vec![0, 0, 0, 0]);
        assert_eq!(packed.header[8 + 4], 0, "where its accumulators start");
        unpack(&packed, &[0, 0], &[9, 0, 1, 0], &mut output);
        assert_eq!(output.writes[0].values, &[9, 1]);
    }
}
