//! The ants, on the CPU: the same rule as `kernels/gpu.wgsl`, step for
//! step, so both reach the same state.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::storage::ColumnRef;

/// The ants kernel.
pub struct Forage;

/// The field's size; the world file makes it.
pub const WIDTH: i32 = 64;
pub const HEIGHT: i32 = 40;
/// Patch kinds.
pub const NEST: u32 = 1;
pub const SUGAR: u32 = 2;
const ROCK: u32 = 3;
/// How far ahead an ant smells.
const SENSE: i32 = 3;
const DIR_X: [i32; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
const DIR_Y: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];

fn dir(heading: u32) -> (i32, i32) {
    let at = usize::try_from(heading % 8).unwrap_or(0);
    (DIR_X[at], DIR_Y[at])
}

/// How far an ant walks a tick, in fixed point: an eighth of a tile.
fn step(heading: u32) -> i32 {
    if heading.is_multiple_of(2) {
        8192
    } else {
        5793
    }
}

/// An integer hash, the same as the kernel's.
pub fn mix(a: u32, b: u32, c: u32) -> u32 {
    let mut h =
        a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b) ^ c.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

/// A heading `by` eighths of a turn clockwise.
fn turn(heading: u32, by: u32) -> u32 {
    heading.wrapping_add(by) % 8
}

fn inside(x: i32, y: i32) -> bool {
    (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)
}

/// The index of a tile among the patches: they are made row by row.
pub fn cell(x: i32, y: i32) -> u32 {
    u32::try_from(y.wrapping_mul(WIDTH).wrapping_add(x)).unwrap_or(u32::MAX)
}

fn word(column: ColumnRef<'_>, index: u32, word: usize) -> u32 {
    column
        .value_at(index)
        .and_then(|value| value.get(word))
        .copied()
        .unwrap_or(0)
}

/// A tile's index among the patches; off the field, one past them all.
fn index(x: i32, y: i32) -> u32 {
    [u32::MAX, cell(x, y)][usize::from(inside(x, y))]
}

/// A tile's patch kind; off the field, rock.
fn kind(patches: ColumnRef<'_>, x: i32, y: i32) -> u32 {
    patches
        .value_at(index(x, y))
        .and_then(|value| value.first())
        .copied()
        .unwrap_or(ROCK)
}

/// How much a heading draws an ant: its goal three tiles away, or the
/// trail it follows there.
fn score(
    trails: ColumnRef<'_>,
    patches: ColumnRef<'_>,
    (x, y): (i32, i32),
    heading: u32,
    carrying: bool,
) -> u32 {
    let (dx, dy) = dir(heading);
    let (sx, sy) = (
        x.wrapping_add(dx.wrapping_mul(SENSE)),
        y.wrapping_add(dy.wrapping_mul(SENSE)),
    );
    if !inside(sx, sy) {
        return 0;
    }
    let goal = if carrying { NEST } else { SUGAR };
    if kind(patches, sx, sy) == goal {
        return 0x7fff_ffff;
    }
    word(trails, cell(sx, sy), usize::from(carrying))
}

antwika_abi::reads! {
    /// The components `ants` reads.
    pub struct ForageReads {
        trail: crate::Trail,
        patch: crate::Patch,
    }
}

antwika_abi::writes! {
    /// The components `ants` writes.
    pub struct ForageWrites {
        ant: crate::Ant,
        body: crate::Body,
        scent: crate::Scent,
        haul: crate::Haul,
    }
}

impl CpuKernel for Forage {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = ForageReads::of(kernel);
        let (trails, patches) = (reading.trail, reading.patch);
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let tick_low = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let seed_low = u32::try_from(seed & u64::from(u32::MAX)).unwrap_or(0);
        let Some(ForageWrites {
            ant: ants,
            body: bodies,
            scent: scents,
            haul: hauls,
            ..
        }) = ForageWrites::of(kernel)
        else {
            return Err(1);
        };
        let each = ants
            .slots
            .iter()
            .zip(ants.values.chunks_mut(3))
            .zip(bodies.values.chunks_mut(4));
        for ((&slot, ant), body) in each {
            let mut heading = ant[0] % 8;
            let mut carrying = ant[1] != 0;
            let mut trip = ant[2].wrapping_add(1);
            let (mut x, mut y) = (body[0].cast_signed(), body[1].cast_signed());
            let (cx, cy) = (x >> 16, y >> 16);
            let here = kind(patches, cx, cy);
            if !carrying && here == SUGAR {
                (carrying, trip, heading) = (true, 0, turn(heading, 4));
            } else if carrying && here == NEST {
                (carrying, trip, heading) = (false, 0, turn(heading, 4));
                hauls
                    .values
                    .first_mut()
                    .into_iter()
                    .for_each(|count| *count = count.saturating_add(1));
            }
            // Scent thins out the longer an ant has been away; off the
            // field, there is no tile to scent.
            let at = usize::try_from(index(cx, cy))
                .unwrap_or(usize::MAX)
                .saturating_mul(2)
                .saturating_add(usize::from(!carrying));
            scents.values.get_mut(at).into_iter().for_each(|scent| {
                let left = 4096u32.checked_div(trip.saturating_add(16)).unwrap_or(0);
                *scent = scent.saturating_add(left);
            });
            let mut best = heading;
            let mut most = score(trails, patches, (cx, cy), heading, carrying);
            let (left, right) = (turn(heading, 7), turn(heading, 1));
            for turn in [left, right] {
                let pull = score(trails, patches, (cx, cy), turn, carrying);
                if pull > most {
                    (best, most) = (turn, pull);
                }
            }
            if most == 0 {
                match mix(slot, tick_low, seed_low) % 8 {
                    0 => best = right,
                    1 => best = left,
                    _ => {}
                }
            }
            heading = best;
            let (dx, dy) = dir(heading);
            let (nx, ny) = (
                x.wrapping_add(dx.wrapping_mul(step(heading))),
                y.wrapping_add(dy.wrapping_mul(step(heading))),
            );
            if kind(patches, nx >> 16, ny >> 16) == ROCK {
                heading = turn(heading, 4);
            } else {
                (x, y) = (nx, ny);
            }
            ant.copy_from_slice(&[heading, u32::from(carrying), trip.min(1_000_000)]);
            body[..2].copy_from_slice(&[x.cast_unsigned(), y.cast_unsigned()]);
        }
        Ok(())
    }
}
