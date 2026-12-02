// The ants on the GPU: the same rule as `src/ants.rs`, over the same
// columns, one invocation an ant. Many ants share a tile, so the scent
// they leave and the sugar they bring home are merged contributions
// (D-71), added atomically by the prelude's `merge_sum_u`.
// Reads: Trail, Patch. Writes: Ant, Body, Scent (merged), Haul (merged).

const WIDTH: i32 = 64;
const HEIGHT: i32 = 40;
const NEST: u32 = 1u;
const SUGAR: u32 = 2u;
const ROCK: u32 = 3u;
const SENSE: i32 = 3;

fn dir_x(heading: u32) -> i32 {
    var x = array<i32, 8>(1, 1, 0, -1, -1, -1, 0, 1);
    return x[heading % 8u];
}

fn dir_y(heading: u32) -> i32 {
    var y = array<i32, 8>(0, 1, 1, 1, 0, -1, -1, -1);
    return y[heading % 8u];
}

fn step(heading: u32) -> i32 {
    if (heading % 2u == 0u) {
        return 8192;
    }
    return 5793;
}

fn mix(a: u32, b: u32, c: u32) -> u32 {
    var h = (a * 0x9e3779b1u) ^ (b * 0x85ebca6bu) ^ (c * 0xc2b2ae35u);
    h = h ^ (h >> 16u);
    h = h * 0x7feb352du;
    h = h ^ (h >> 15u);
    h = h * 0x846ca68bu;
    return h ^ (h >> 16u);
}

fn inside(x: i32, y: i32) -> bool {
    return x >= 0 && y >= 0 && x < WIDTH && y < HEIGHT;
}

fn cell(x: i32, y: i32) -> u32 {
    return u32(y * WIDTH + x);
}

fn kind(x: i32, y: i32) -> u32 {
    if (!inside(x, y)) {
        return ROCK;
    }
    return read_at(1u, cell(x, y), 0u);
}

// How much a heading draws an ant: its goal three tiles away, or the
// trail it follows there.
fn score(x: i32, y: i32, heading: u32, carrying: bool) -> u32 {
    let sx = x + dir_x(heading) * SENSE;
    let sy = y + dir_y(heading) * SENSE;
    if (!inside(sx, sy)) {
        return 0u;
    }
    let goal = select(SUGAR, NEST, carrying);
    if (kind(sx, sy) == goal) {
        return 0x7fffffffu;
    }
    return read_at(0u, cell(sx, sy), select(0u, 1u, carrying));
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x;
    if (index >= write_len(0u)) {
        return;
    }
    var heading = write_get(0u, index, 0u) % 8u;
    var carrying = write_get(0u, index, 1u) != 0u;
    var trip = write_get(0u, index, 2u) + 1u;
    var x = bitcast<i32>(write_get(1u, index, 0u));
    var y = bitcast<i32>(write_get(1u, index, 1u));
    let cx = x >> 16u;
    let cy = y >> 16u;
    let here = kind(cx, cy);
    if (!carrying && here == SUGAR) {
        carrying = true;
        trip = 0u;
        heading = (heading + 4u) % 8u;
    } else if (carrying && here == NEST) {
        carrying = false;
        trip = 0u;
        heading = (heading + 4u) % 8u;
        merge_sum_u(3u, 0u, 0u, 1u);
    }
    // Scent thins out the longer an ant has been away.
    if (inside(cx, cy)) {
        merge_sum_u(2u, cell(cx, cy), select(1u, 0u, carrying), 4096u / (16u + trip));
    }
    var best = heading;
    var most = score(cx, cy, heading, carrying);
    let left = (heading + 7u) % 8u;
    let right = (heading + 1u) % 8u;
    let toward_left = score(cx, cy, left, carrying);
    if (toward_left > most) {
        best = left;
        most = toward_left;
    }
    let toward_right = score(cx, cy, right, carrying);
    if (toward_right > most) {
        best = right;
        most = toward_right;
    }
    if (most == 0u) {
        let wander = mix(write_slot(0u, index), tick_low(), seed_low()) % 8u;
        if (wander == 0u) {
            best = right;
        } else if (wander == 1u) {
            best = left;
        }
    }
    heading = best;
    let nx = x + dir_x(heading) * step(heading);
    let ny = y + dir_y(heading) * step(heading);
    if (kind(nx >> 16u, ny >> 16u) == ROCK) {
        heading = (heading + 4u) % 8u;
    } else {
        x = nx;
        y = ny;
    }
    write_set(0u, index, 0u, heading);
    write_set(0u, index, 1u, select(0u, 1u, carrying));
    write_set(0u, index, 2u, min(trip, 1000000u));
    write_set(1u, index, 0u, bitcast<u32>(x));
    write_set(1u, index, 1u, bitcast<u32>(y));
}
