// The NAND kernel on the GPU: the same rule as `src/lib.rs`, over the
// same columns. The compute adapter prepends its prelude, which defines
// `is_alive`, `read_has`, `read_get`, `write_len`, `write_slot` and
// `write_set`. Reads: InputA, InputB, NandOut, ClockOut. Writes: NandOut.

fn level(slot: u32, generation: u32) -> bool {
    if (!is_alive(slot, generation)) {
        return false;
    }
    if (read_has(2u, slot)) {
        return read_get(2u, slot, 0u) != 0u;
    }
    if (read_has(3u, slot)) {
        return read_get(3u, slot, 0u) != 0u;
    }
    return false;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= write_len(0u)) {
        return;
    }
    let slot = write_slot(0u, index);
    var a = false;
    var b = false;
    if (read_has(0u, slot)) {
        a = level(read_get(0u, slot, 0u), read_get(0u, slot, 1u));
    }
    if (read_has(1u, slot)) {
        b = level(read_get(1u, slot, 0u), read_get(1u, slot, 1u));
    }
    write_set(0u, index, 0u, select(1u, 0u, a && b));
}
