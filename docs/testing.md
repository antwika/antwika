# Testing

## Kinds of tests

| Kind | What it proves | Where |
| --- | --- | --- |
| Unit | One function or kernel does what it should | `#[cfg(test)]` beside the code |
| Property | Laws hold for any input: fixed-point math, sparse-set merges, command ordering, snapshot round trips | `tests/` with proptest |
| Determinism | The same input gives the same hash with one thread, many chunks, or systems reversed | `use-cases` tick tests, `antwika-cli check` |
| Golden | Known ticks of known worlds have known hashes | `apps/cli/tests/golden/hashes.ron` |
| Replay | A snapshot, binary or texture, plus an input log reaches the recorded hash | `apps/cli/tests/commands.rs`, `packages/shell/tests/shell.rs` |
| CPU/GPU parity | GPU kernels give the same state as CPU kernels: the fixture's `blink` (R-48, D-430) | `antwika-cli parity`, `apps/cli/tests/commands.rs` |
| Boundary | Crates depend only on what `boundaries.ron` allows; state crates have no floats | `cargo xtask check-boundaries`, `check-floats` |
| Game behavior | The colony plays out whole runs and small scenes made for one case | `apps/cli/tests/games/` |
| Fares | The colony fares well from several seeds: nobody dies, runs dry or lies spent, coins are kept and spent (D-103) | `apps/cli/tests/games/colony.rs` |
| ABI layout | Every type crossing the plugin boundary keeps its size and field offsets (D-104) | `packages/plugin/abi/layout.txt` |
| Art | The sheets use only the palette's colours (with the ramps derived from looks), are whole cells each named once by their indexes, which know their every field, and `palette.gpl` is the palette's (D-244); things read on the ground, every autotile a family needs and every look's shape is drawn, every tile the appearance names is drawn, tiles drawn alike share a cell, and every committed atlas is what `scripts/tileset.py` draws (D-241 to D-243); the loader resolves a shared cell, and the colony's atlas loads within WebGL 2's limits (D-243) | `cargo xtask check-art`: `scripts/art/lint.py --strict`, `scripts/art/test_art.py`, `scripts/tileset.py --check`; `render-wgpu` `tileset` tests; `apps/web` `loads_the_colonys_atlas_within_what_webgl_2_promises` |

Game behavior tests live in the cli app because game crates may not use
the engine (D-50). Render tests against reference images are not
required (D-26); the render tests draw a few tiles on the software GPU
and check chosen pixels, among them a tile showing through the clear
pixels of the layer above it (R-47).

The engine's own tests (composition, runtime, shell, cli, inspector,
golden hashes) run `packages/fixture`: rings of lamps, each lit the tick
after the one it follows is dark, with a CPU and a GPU kernel, a
CPU-only tally a key press raises, and an appearance (D-430). It is
small, fast and fixed, so its hash changes only when the engine does.

## Determinism tests

- **Twice:** run a world N ticks two times in one process and compare
  hashes.
- **Scheduling:** run with one thread and with many, and with systems in
  reverse registration order; the hashes must match. The colony is run
  this way in many small chunks (D-97).
- **Platforms:** CI checks the golden hashes on Linux and Windows.
  Checking them in WASM is not set up yet.
- **Round trips:** binary → texture → binary, and snapshot → load →
  snapshot, both give identical bytes.

A golden file names a composition, a tick count and the expected hash.
Updating one is a deliberate change with its reason in the commit body.

## Fakes and headless runs

Ports make every adapter replaceable. `test-kit` runs one system over
hand-made columns and holds data files in memory. GPU code runs
headless: tests use Mesa's software Vulkan driver (lavapipe), so compute
and drawing code runs, and is covered, without a real GPU. The native
plugin host loads fixture plugins, and engine and composition tables,
that `build.rs` compiles from `fixtures/` without the workspace's
crates. The engine and composition plugins are tested through their C
tables, linked in, by `antwika-runtime`'s and the shell's tests.

The desktop window opens in a test only when `ANTWIKA_DISPLAY_TESTS=1`.
`cargo xtask coverage` sets it whenever a display is available, as in
CI under `xvfb-run`; locally under WSLg the window appears for a
moment. Under heavy parallel load the window test can fail to open
the window; run it again on its own.

## Coverage policy

Every crate has 100% line coverage (D-27), measured with
`cargo llvm-cov` and enforced by `cargo xtask coverage`, which fails on
any uncovered line. Code that tests cannot reach is removed, not
excluded. Code that only tests use is moved into `test-kit` or removed.
The files in `coverage.ron` are the exception, each with its reason
(D-56).

## Static checks

- `cargo fmt --check`.
- `cargo clippy -- -D warnings`, with `clippy::float_arithmetic`,
  `clippy::as_conversions` and `clippy::arithmetic_side_effects` denied in
  state crates (`domain`, `use-cases`, and the game's crates). Test code
  may use `as` and plain arithmetic.
- `cargo xtask check-floats`: reads the state crates' sources, without
  comments and strings, and refuses `f32`, `f64` and float literals, and
  `usize` and `isize` in the structs of crates that define state types
  (D-51).
- `cargo xtask check-boundaries`: compares `cargo metadata` with
  `boundaries.ron`.
- `cargo xtask check-art`: the art's lint, warnings failing too, its
  Python tests, and `scripts/tileset.py --check`, which fails if a
  committed atlas is not what the script draws (D-241). Python 3, its
  standard library only.

## Running tests

```sh
cargo test --workspace                  # everything
cargo test -p antwika-domain            # one crate
cargo xtask coverage                    # the coverage gate
cargo xtask check                       # everything CI runs
```

## Stress

`scripts/stress.py <dwarves>` writes a copy of the colony crowded with
as many dwarves as asked, each with all its parts and things, and a
composition, `compositions/stress.ron`, that runs it; neither is kept in
git. Run it with the cli in release, for as many ticks as you like, to
see how the engine copes as the population grows:

```sh
python3 scripts/stress.py 200
cargo run --release -p antwika-cli -- run \
    --composition packages/games/colony/compositions/stress.ron --ticks 300
```
