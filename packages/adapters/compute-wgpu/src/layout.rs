//! Packs a kernel's columns into the three buffers the prelude reads.

use antwika_ports::system::{KernelInput, KernelOutput};

/// The three buffers of one kernel run, as words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packed {
    /// Offsets, lengths and the tick and seed.
    pub header: Vec<u32>,
    /// Generations, read columns and written slots.
    pub data: Vec<u32>,
    /// The written values.
    pub out: Vec<u32>,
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
    let mut write_offsets = Vec::new();
    let mut invocations = 0;
    for column in &output.writes {
        let slots = append(&mut data, column.slots);
        write_offsets.push(out.len());
        let values = append(&mut out, column.values);
        header.extend([column.words, slots, len(column.slots), values]);
        invocations = invocations.max(len(column.slots));
    }
    Packed {
        header,
        data,
        out,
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

/// Copies the values a kernel wrote back into the written columns.
pub fn unpack(packed: &Packed, out: &[u32], output: &mut KernelOutput<'_>) {
    for (column, &offset) in output.writes.iter_mut().zip(&packed.write_offsets) {
        let end = offset.saturating_add(column.values.len());
        if let Some(values) = out.get(offset..end) {
            column.values.copy_from_slice(values);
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
            }],
            commands: vec![],
        };
        let packed = pack(&input, &output);
        assert_eq!(&packed.header[..8], &[1, 2, 3, 0, 0, 2, 1, 1]);
        // generations, then slots [1], values [7], sparse [ABSENT, 0],
        // then the written slots.
        assert_eq!(packed.data, vec![0, 0, 1, 7, u32::MAX, 0, 0, 1]);
        assert_eq!(&packed.header[8..14], &[1, 2, 1, 3, 4, 2]);
        assert_eq!(&packed.header[14..], &[1, 6, 2, 0]);
        assert_eq!(packed.invocations, 2);
        unpack(&packed, &[8, 9], &mut output);
        assert_eq!(output.writes[0].values, &[8, 9]);
        unpack(&packed, &[], &mut output);
        assert_eq!(output.writes[0].values, &[8, 9]);
    }
}
