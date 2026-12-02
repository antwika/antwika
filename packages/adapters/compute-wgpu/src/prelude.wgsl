// Prepended to every system's WGSL kernel. Four bindings carry every
// column, so a kernel never needs more than the default limit of storage
// buffers:
//
// header: [0] tick low, [1] tick high, [2] seed low, [3] seed high,
//         [4] generations offset, [5] generations length,
//         [6] read count, [7] write count,
//         then per read:  words, slots offset, length, values offset,
//                         sparse offset, sparse length,
//         then per write: words, slots offset, length, values offset,
//                         accumulators offset (ABSENT if not merged).
// data:   generations, every read column's arrays, every write's slots.
// out:    every written column's values, to read and write.
// merged: two words for each word of a merged column's values (D-71).
//         Many invocations may contribute to the same value with the
//         merge_* functions, in any order: a sum is kept in 64 bits and
//         limited to the field's range when read back.

@group(0) @binding(0) var<storage, read> header: array<u32>;
@group(0) @binding(1) var<storage, read> data: array<u32>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;
@group(0) @binding(3) var<storage, read_write> merged: array<atomic<u32>>;

const ABSENT: u32 = 0xffffffffu;

fn tick_low() -> u32 { return header[0u]; }
fn seed_low() -> u32 { return header[2u]; }

fn read_base(column: u32) -> u32 { return 8u + column * 6u; }
fn write_base(column: u32) -> u32 { return 8u + header[6u] * 6u + column * 5u; }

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

// A read column's length, and its value at a dense index rather than
// by slot.
fn read_len(column: u32) -> u32 { return header[read_base(column) + 2u]; }

fn read_at(column: u32, index: u32, word: u32) -> u32 {
    if (index >= read_len(column)) {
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

// Where a written column holds a slot's value: its index, or ABSENT.
fn write_index(column: u32, slot: u32) -> u32 {
    let base = write_base(column);
    var low = 0u;
    var high = header[base + 2u];
    while (low < high) {
        let middle = (low + high) / 2u;
        let at = data[header[base + 1u] + middle];
        if (at == slot) {
            return middle;
        }
        if (at < slot) {
            low = middle + 1u;
        } else {
            high = middle;
        }
    }
    return ABSENT;
}

fn merge_at(column: u32, index: u32, word: u32) -> u32 {
    let base = write_base(column);
    return header[base + 4u] + (index * header[base] + word) * 2u;
}

// Adds to a merged value's sum: `high` is the value's upper 32 bits.
fn merge_add(at: u32, value: u32, high: u32) {
    let old = atomicAdd(&merged[at], value);
    let carry = select(0u, 1u, old + value < old);
    if (high + carry != 0u) {
        atomicAdd(&merged[at + 1u], high + carry);
    }
}

fn merge_sum_u(column: u32, index: u32, word: u32, value: u32) {
    merge_add(merge_at(column, index, word), value, 0u);
}

fn merge_sum_i(column: u32, index: u32, word: u32, value: i32) {
    merge_add(merge_at(column, index, word), bitcast<u32>(value), select(0u, 0xffffffffu, value < 0));
}

fn merge_min_u(column: u32, index: u32, word: u32, value: u32) {
    atomicMin(&merged[merge_at(column, index, word)], value);
}

fn merge_max_u(column: u32, index: u32, word: u32, value: u32) {
    atomicMax(&merged[merge_at(column, index, word)], value);
}

fn merge_min_i(column: u32, index: u32, word: u32, value: i32) {
    atomicMin(&merged[merge_at(column, index, word)], bitcast<u32>(value) ^ 0x80000000u);
}

fn merge_max_i(column: u32, index: u32, word: u32, value: i32) {
    atomicMax(&merged[merge_at(column, index, word)], bitcast<u32>(value) ^ 0x80000000u);
}

fn merge_any(column: u32, index: u32, word: u32, value: bool) {
    atomicOr(&merged[merge_at(column, index, word)], select(0u, 1u, value));
}

fn merge_all(column: u32, index: u32, word: u32, value: bool) {
    atomicAnd(&merged[merge_at(column, index, word)], select(0u, 1u, value));
}
