# antwika

A deterministic, data-driven game engine in Rust, and its first game: a
clock built from 203 NAND gates, its own clock included, that counts 0
to 7 and repeats, changing digit every 60 ticks.

- State is integers only; the same snapshot and input give the same
  hash on Linux, Windows, the web and the GPU.
- Systems are plugins: `.so`/`.dll` files on desktop, linked in on the
  web, swappable between ticks.
- Tilemaps are drawn from keyed textures, one draw call per chunk, from
  single gates out to hundreds of clocks.

## Try it

```sh
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

Drag to pan, scroll to zoom, Space to pause. Run it without arguments
to see every option and key, and see
[docs/build-and-launch.md](docs/build-and-launch.md) for the rest.

## Documentation

Start with [docs/README.md](docs/README.md). Decisions are logged in
[docs/decisions.md](docs/decisions.md).

## Checks

`cargo xtask check` runs what CI runs: formatting, lints, boundaries,
the float ban, tests and the coverage gate.
