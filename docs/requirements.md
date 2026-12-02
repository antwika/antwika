# Requirements

Each requirement has an id (`R-nn`) and names the decisions it comes from.
"Must" is required for the prototype; "should" is designed for but may
come later.

## Simulation

- **R-01** The simulation must advance in discrete ticks. A tick reads only
  the frozen state of tick N and produces tick N+1 (D-06).
- **R-02** The result of a tick must not depend on the order systems run in
  or on how work is split across threads or between CPU and GPU (D-06,
  D-16, D-17).
- **R-03** The same snapshot and the same input log must produce
  bit-identical state on every target platform (D-04, D-12, D-13).
- **R-04** State must contain no floating-point values. Non-whole
  quantities use fixed-point integer types; the default is Q16.16 in an
  `i32` with saturating overflow (D-07, D-28).
- **R-05** Floats may be used only in code that cannot change state, such
  as rendering and the camera (D-14).
- **R-06** Every system must make one linear pass over the component
  arrays it reads, so a tick is O(n) in the number of components touched
  (brief, D-09).
- **R-07** Each component type must have exactly one writer system. The
  wiring step must refuse an instance that breaks this (D-06, D-30).
- **R-08** Spawning, despawning and adding or removing components must be
  deferred to the end of the tick and applied in canonical order (D-10).
- **R-09** Behavior that spans ticks (timers, clocks, counters) must carry
  its state in components, never inside a system (brief, D-18).
- **R-10** Randomness, where used, must come from a counter-based generator
  keyed by seed, tick, entity and stream (D-19).

## Data, composition and modding

- **R-11** Components must be declared in RON schema files with fixed-size
  integer fields. Rust types are generated from them (D-11, D-15).
- **R-12** Entity templates, world data, systems configuration and the
  composition of an instance must be data in RON files (D-15, D-30).
- **R-13** A mod must be able to add components, templates and systems
  without changing or rebuilding the engine (brief, D-05, D-11).
- **R-14** On desktop, systems and the composition must load from `.so` or
  `.dll` files at startup and be swappable between ticks (D-05, D-18).
- **R-15** On the web, the same plugins must be linked statically and wired
  by the same composition data (D-05).
- **R-16** A plugin built against a different ABI version or different
  component schemas must be refused with an error that names the plugin
  and what differs (D-34).

## State, saves and replay

- **R-17** The complete state must export to, and import from, a canonical
  binary snapshot: schemas, entities, components, carried state, systems
  configuration, seed and tick number (D-12).
- **R-18** A snapshot must have a stable hash, so two runs can be compared
  by hash alone (D-12, D-26).
- **R-19** The same state must also export to, and import from, a lossless
  texture, and the round trip must be exact (brief, D-12).
- **R-20** Input must be recorded as integer events stamped with their
  tick. A replay is a snapshot plus an input log and must reach the same
  hash as the original run (D-13).

## Execution

- **R-21** A system must provide a CPU kernel and may provide a WGSL
  compute kernel. The composition chooses where it runs. Both kernels must
  give bit-identical results (D-16).
- **R-22** Systems that write disjoint components must be able to run in
  parallel, and one system's pass must be able to run in chunks across
  threads (D-17).
- **R-23** The design should allow running an instance across processes
  later, using snapshots and input logs. This is not built in the
  prototype (D-17).

## Rendering

- **R-24** A tilemap must be drawn in one draw call, by sampling a key
  texture whose texels select tiles from a tileset (brief, D-20).
- **R-25** Key texels must be RGBA8: R and G form a 16-bit tile index, B a
  variant or palette, A the flags flip X, flip Y, rotate and empty (D-20).
- **R-26** The view must zoom from single-gate detail out to the whole
  world and stay readable: a mip chain of the key texture built by a
  deterministic dominant-tile reduction, and a tile's average color once
  it is smaller than about one pixel (D-21).
- **R-27** Very large maps must be split into chunks, each drawn in one
  call (D-21).

**Tiles and tilesets (D-40).** Tiles are 16 × 16 pixels. A
tileset is a PNG atlas 16 tiles wide plus a RON file that names each tile
and gives its index. The average color of each tile is computed when the
tileset is built and stored beside it, so the shader looks it up instead
of computing it.

## Platforms and apps

- **R-28** The prototype must run on Linux under WSL/WSLg, natively on
  Windows, and in a browser via WASM (D-04).
- **R-29** The monorepo must contain the apps `desktop`, `web`, `cli` and
  `inspector` (D-29).
- **R-30** The `cli` app must run a composition without a window: run N
  ticks, replay an input log, print snapshot hashes and compare CPU with
  GPU runs (D-29).
- **R-31** The `inspector` app must open snapshots and state textures, step
  through ticks and compare two states (D-29).

## The prototype game: a logic-gate clock

- **R-32** NAND must be the only primitive gate. NOT, AND, OR, XOR and
  flip-flops must be templates composed of NANDs, defined in data (D-24).
- **R-33** Each gate must read its inputs from tick N and write its output
  to tick N+1. A wire passes a value with no delay (D-22).
- **R-34** The world must contain a clock made of gates (a ring of NOT
  gates and a flip-flop that halves it), a synchronous 3-bit counter, a
  seven-segment decoder and a display register, all built from NANDs,
  and seven segments showing the digit (D-54, D-55).
- **R-35** The digit must count 0, 1, …, 7 and then start again at 0,
  changing every 60 ticks, with every segment changing on the same tick
  (D-54, D-55).
- **R-36** The player must be able to pan, zoom, pause, step one tick,
  change the speed, save, load and replay (D-25).
- **R-37** Editing circuits is out of scope for the prototype (D-25).

**Signal components (D-43, D-54).** Every signal comes from a NAND
gate's `NandOut`, written only by the NAND system. A gate input is a
component holding the entity it reads from (`InputA`, `InputB`). A
display segment's `SegmentInput` names a source and, optionally, its
inverse (D-55).

## Game prototypes

- **R-42** Pong, breakout and snake must run as compositions of their
  own packages, each played with the keys its composition claims
  (D-58, D-60, D-68).
- **R-43** Their moving entities must be drawn where they are each frame
  (D-59).
- **R-44** Sudoku, castle defense, the dungeon generator and the idle
  game must run as compositions of their own packages; sudoku's puzzles
  and the dungeons must come from the seed (D-63).
- **R-45** In the dwarf colony, every dwarf must in turn mine, drink, eat
  and sleep, and no need may grow far past its limit (D-64).
- **R-46** The platformer's view must follow the hero through a level
  wider than it; a race lap must count only after every waypoint; the
  gems must never wait for a move with a line on the board or without a
  move to make (D-65).
- **R-47** In a dynamic scene, an entity's clear pixels must show the
  entities drawn under it (D-66).
- **R-48** A merged component must combine every system's
  contributions, and every invocation's on the GPU, to the same value in
  any order; the ants must reach the same state on the CPU and the GPU
  (D-71, D-72).

## Quality

- **R-38** Every crate must have 100% line coverage (D-27).
- **R-39** Crates may depend only on the crates [boundaries.md](boundaries.md)
  allows, and this must be checked in CI (D-26).
- **R-40** CI must run formatting, lints (including the float ban), tests,
  the coverage gate, boundary checks, the WASM build and the Windows build
  (D-31).
- **R-41** Commits must follow Conventional Commits, and releases are made
  by semantic-release (D-31).
