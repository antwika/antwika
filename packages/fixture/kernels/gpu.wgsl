// The blink kernel on the GPU: the same rule as `src/lib.rs`, over the
// same columns. The compute adapter prepends its prelude, which defines
// `is_alive`, `read_has`, `read_get`, `write_len`, `write_slot` and
// `write_set`. Reads: Follows, Lamp. Writes: Lamp.

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= write_len(0u)) {
        return;
    }
    let slot = write_slot(0u, index);
    var lit = false;
    if (read_has(0u, slot)) {
        let source = read_get(0u, slot, 0u);
        if (is_alive(source, read_get(0u, slot, 1u))) {
            lit = read_has(1u, source) && read_get(1u, source, 0u) != 0u;
        }
    }
    write_set(0u, index, 0u, select(1u, 0u, lit));
}
