// Prepended to every system's WGSL kernel. Three bindings carry every
// column, so a kernel never needs more than the default limit of storage
// buffers:
//
// header: [0] tick low, [1] tick high, [2] seed low, [3] seed high,
//         [4] generations offset, [5] generations length,
//         [6] read count, [7] write count,
//         then per read:  words, slots offset, length, values offset,
//                         sparse offset, sparse length,
//         then per write: words, slots offset, length, values offset.
// data:   generations, every read column's arrays, every write's slots.
// out:    every written column's values, to read and write.

@group(0) @binding(0) var<storage, read> header: array<u32>;
@group(0) @binding(1) var<storage, read> data: array<u32>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;

const ABSENT: u32 = 0xffffffffu;

fn tick_low() -> u32 { return header[0u]; }
fn seed_low() -> u32 { return header[2u]; }

fn read_base(column: u32) -> u32 { return 8u + column * 6u; }
fn write_base(column: u32) -> u32 { return 8u + header[6u] * 6u + column * 4u; }

fn is_alive(slot: u32, generation: u32) -> bool {
    if (slot >= header[5u]) {
        return false;
    }
    return data[header[4u] + slot] == generation;
}

fn read_index(column: u32, slot: u32) -> u32 {
    let base = read_base(column);
    if (slot >= header[base + 5u]) {
        return ABSENT;
    }
    return data[header[base + 4u] + slot];
}

fn read_has(column: u32, slot: u32) -> bool {
    return read_index(column, slot) != ABSENT;
}

fn read_get(column: u32, slot: u32, word: u32) -> u32 {
    let index = read_index(column, slot);
    if (index == ABSENT) {
        return 0u;
    }
    let base = read_base(column);
    return data[header[base + 3u] + index * header[base] + word];
}

fn write_len(column: u32) -> u32 { return header[write_base(column) + 2u]; }

fn write_slot(column: u32, index: u32) -> u32 {
    return data[header[write_base(column) + 1u] + index];
}

fn write_get(column: u32, index: u32, word: u32) -> u32 {
    let base = write_base(column);
    return out[header[base + 3u] + index * header[base] + word];
}

fn write_set(column: u32, index: u32, word: u32, value: u32) {
    let base = write_base(column);
    out[header[base + 3u] + index * header[base] + word] = value;
}
