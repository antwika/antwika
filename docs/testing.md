# Testing

## Kinds of tests

| Kind | What it proves | Where |
| --- | --- | --- |
| Unit | One function or kernel does what it should | `#[cfg(test)]` beside the code |
| Property | Laws hold for any input: fixed-point math, sparse-set merges, command ordering, snapshot round trips | `tests/` with proptest |
| Determinism | The same snapshot and input give the same hash, twice, in parallel and serially | `tests/determinism*.rs`, `cli` |
| Golden | Known ticks of known worlds have known hashes | `tests/golden/*.ron` |
| Replay | Snapshot plus input log reaches the recorded hash | `cli replay` in tests |
| CPU/GPU parity | Each GPU kernel gives the same columns as its CPU kernel | `tests/parity.rs` per system |
| Boundary | Crates depend only on what [boundaries.md](boundaries.md) allows; state crates have no floats | `cargo xtask check-boundaries`, `check-floats` |
| Game behavior | The clock shows 0–7 and repeats (R-34, R-35) | `packages/games/logic-gates/tests` |

Render tests against reference images are not required (D-26). Drawing
code is covered by headless tests that check what the adapter sends to
wgpu, not by comparing pixels.

## Determinism tests

- **Twice:** run a world N ticks two times in one process and compare
  hashes.
- **Scheduling:** run with one thread and with many, and with systems in
  reverse registration order; the hashes must match.
- **Platforms:** CI computes golden hashes on Linux, Windows and WASM
  (under Node) and they must be equal to the committed ones.
- **Round trips:** binary → texture → binary, and snapshot → load →
  snapshot, both give identical bytes.

A golden file names a composition, a tick count and the expected hash.
Updating one is a deliberate change with its reason in the commit body.

## The prototype's behavior

The game tests run the clock composition in the `cli` and read the segment
components at chosen ticks. They check that:

- the digit passes 0 through 7 in order and wraps to 0;
- a change happens every 60 ticks, plus the fixed propagation delay of the
  gate chain;
- every template (NOT, AND, OR, XOR, flip-flop, decoder) has the truth
  table it claims, tested on its own small world.

## Fakes and headless runs

Ports make every adapter replaceable. `test-kit` provides fake adapters
(in-memory storage, a manual clock, a recording renderer, scripted input)
and builders for small worlds. GPU code runs headless: CI uses Mesa's
software Vulkan driver (lavapipe), so compute and drawing code runs, and
is covered, without a real GPU.

## Coverage policy

Every crate has 100% line coverage (D-27), measured with
`cargo llvm-cov` and enforced per crate by `cargo xtask coverage`.
Code that tests cannot reach is removed, not excluded. Code that only
tests use is moved into `test-kit` or removed.

## Static checks

- `cargo fmt --check`.
- `cargo clippy -- -D warnings`, with `clippy::float_arithmetic`,
  `clippy::as_conversions` and `clippy::arithmetic_side_effects` denied in
  state crates (`domain`, `use-cases`, `abi`, and every system crate).
- `cargo xtask check-floats`: parses the state crates and refuses `f32`,
  `f64`, `usize` and `isize` in state types and kernels.
- `cargo xtask check-boundaries`: compares `cargo metadata` with
  `boundaries.ron`.

## Running tests

```sh
cargo test                              # everything
cargo test -p antwika-domain            # one crate
cargo xtask parity                      # CPU/GPU parity, needs a Vulkan or DX12 device
cargo xtask golden                      # golden hashes on this platform
cargo xtask coverage                    # coverage gate
cargo xtask check                       # everything CI runs
```
