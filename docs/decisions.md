# Decisions

This file records the decisions made in the design interview, before any
code is written. Each decision has an id (`D-nn`), a date and its reason.
A decision is changed by superseding it with a new entry, not by
rewriting it.

Status: **design approved (2026-12-01)**. No implementation has started.

## Original brief (2026-12-01, lightly edited for spelling)

- Monorepo. Hexagonal architecture (engine core with domain models, ports
  and use cases). Game implementation decoupled from engine core.
- Data driven.
- Moddable/extendable.
- Tilemaps are rendered using keyed texture sampling, by sampling the pixel
  color components to infer the index of a tile in a tileset to draw. One
  draw call per rendered tilemap.
- ECS operates on a Linear O(n), one pass per tick, pure systems operate on
  component data arrays linearly. Order must not matter in a tick. State is
  immutable within a tick, the outcome must be idempotent. Same input
  deterministically produces the same output.
- The logical and physical operations and state do not have any concept of
  floats/doubles.
- The exact state must both be snapshottable (exportable) and importable.
  This is the basis of save/load and replay, and also debug functionality.
- The concepts of floats/doubles may exist in functions that can't affect
  state.
- Complex/timing-based operations implement and carry state.
- Extremely granular data components and extreme composition of entities.
- Organize project hierarchy as `apps/` and `packages/`. Each app/package
  should have a folder structure that makes it fairly easy for humans to
  grasp at a glance the purpose of folders/files without opening them.
- Consider encoding both entity component state and the systems
  configuration into a save/loadable texture.
- Clear and enforceable boundaries. Perhaps the engine is a compiled
  dll/so, systems are separate dlls/so. Everything is wired using a
  moddable/configurable/extendable dependency injection at startup (the DI,
  and the composition, may be dll/so as well). In general an architecture
  that is swappable at runtime.
- Systems should be scalable horizontally and dispatchable to run on the
  CPU and/or GPU.
- Documentation to cover: a list of requirements, the architectural
  principles, the boundaries, testing methodology, and compiling and wiring
  an instance that can be launched.
- Prototype game: simulates logic gates and an in-game clock that counts
  and renders a digit from 0 to 7, then repeats.
- The player can zoom in to see extreme detail, or out to see vast areas.

## Decisions

### D-01 Repository: `antwika/antwika`, fresh history

- **Date:** 2026-12-01
- **Decision:** The project lives at `~/dev/github/antwika/antwika`, remote
  `github.com/antwika/antwika`, with a fresh git history. The previous C++
  repository there is discarded.
- **Notes:** The old checkout was moved to
  `~/dev/github/antwika/antwika-cpp-old` locally and can be deleted. The
  old history on GitHub stays until the first push of the new `main`.

### D-02 Language: Rust

- **Date:** 2026-12-01
- **Decision:** Engine core, systems, composition and the game are written
  in Rust, as a Cargo workspace.
- **Why:** Crates give boundaries the compiler enforces, and lints can ban
  floats in state crates.

### D-03 GPU API: wgpu (WebGPU)

- **Date:** 2026-12-01
- **Decision:** Rendering and GPU-dispatched systems use wgpu.
- **Why:** One API for render and compute shaders over Vulkan, DX12, Metal
  and WebGPU, so the same code runs on every target platform.

### D-04 Target platforms: Linux (WSL/WSLg), Windows native, Web (WASM)

- **Date:** 2026-12-01
- **Decision:** The prototype must run on Linux under WSL/WSLg, natively
  on Windows, and in the browser via WASM. macOS is not a target.

### D-05 Plugins: native C ABI on desktop, static on web

- **Date:** 2026-12-01
- **Decision:** One plugin-ABI crate defines the boundary. On desktop the
  engine, DI/composition and systems are `cdylib`s with a stable C ABI,
  loaded and swappable at runtime. On the web the same crates are compiled
  in statically and wired by the same composition data.
- **Why:** Rust's own ABI is not stable, so the boundary is C. The web has
  no native libraries, so it gives up hot-swapping but keeps the wiring.

### D-06 Tick model: read tick N, single writer to tick N+1

- **Date:** 2026-12-01
- **Decision:** Every system reads only the frozen state of tick N and
  writes tick N+1. Each component array has exactly one writer system,
  which is checked when the instance is wired.
- **Why:** This makes order irrelevant within a tick, keeps systems
  parallel, and makes each tick deterministic.

### D-07 Numbers: fixed-point integer types

- **Date:** 2026-12-01
- **Decision:** Non-whole quantities in state use fixed-point integer
  newtypes (for example an `i32` with a fixed number of fractional bits),
  with overflow behavior defined per type. Floats are banned by lint in
  crates that hold or change state.

### D-08 Entity identity: generational index

- **Date:** 2026-12-01
- **Decision:** An entity is a `u32` slot index plus a `u32` generation.
  Slots are reused; a reference with a stale generation is detected.

### D-09 Component storage: sparse sets

- **Date:** 2026-12-01
- **Decision:** Each component type is a sparse set: a packed dense array
  of values, a packed array of owning entities, and a sparse index from
  entity slot to dense position.
- **Why:** Compact when most entities lack a component, which fits
  extremely granular components.
- **Consequence:** Joins go through the sparse index; GPU upload sends the
  dense arrays plus the index.
- **Superseded in part by D-45:** the dense arrays stay sorted by entity
  slot, so joins are linear merges instead of sparse-index lookups.

### D-10 Structural changes: deferred commands in canonical order

- **Date:** 2026-12-01
- **Decision:** Spawning, despawning and adding or removing components are
  commands emitted during tick N and applied between ticks N and N+1, in a
  canonical sorted order (by kind, then entity, then component).
- **Why:** The result never depends on system order or thread scheduling.

### D-11 Component definitions: schema files, generated code

- **Date:** 2026-12-01
- **Decision:** Components are declared in data files (name and
  fixed-size integer fields). A build step generates Rust types from them,
  and the runtime registry loads the same schemas, so mods can add
  components and snapshots describe themselves.

### D-12 Snapshots: canonical binary, texture export

- **Date:** 2026-12-01
- **Decision:** A canonical binary format is the source of truth: schemas,
  sparse sets, carried state such as RNG and timers, systems
  configuration, and the tick number. It hashes for determinism checks. An
  exporter and importer map the same state to a lossless texture for
  viewing and for texture-based save/load.

### D-13 Input: integer input log per tick

- **Date:** 2026-12-01
- **Decision:** Platform input becomes integer input events stamped with
  the tick they apply to. A replay is an initial snapshot plus the input
  log.

### D-14 Camera and zoom: outside state

- **Date:** 2026-12-01
- **Decision:** The camera is presentation only. It may use floats and is
  not in snapshots or replays. Zooming never changes simulation results.

### D-15 Data format: RON

- **Date:** 2026-12-01
- **Decision:** Component schemas, entity templates, systems configuration
  and composition are written in RON.

### D-16 CPU/GPU dispatch: two kernels, parity tests

- **Date:** 2026-12-01
- **Decision:** A system declares a Rust CPU kernel and, optionally, a WGSL
  compute kernel over the same component columns. Instance configuration
  picks where each system runs. Parity tests compare snapshot hashes from
  CPU and GPU runs.
- **Why:** Integer-only math makes bit-identical results achievable.

### D-17 Scaling: threads and GPU now, processes later

- **Date:** 2026-12-01
- **Decision:** Systems with disjoint writes run in parallel, and one
  system's linear pass is split into chunks across a thread pool. Running
  across processes or machines is designed for (snapshot plus input log)
  but not built yet.
- **Superseded in part by D-97:** a system is split across threads only
  when its descriptor says it can be.

### D-18 Hot swap: between ticks, state outside plugins

- **Date:** 2026-12-01
- **Decision:** Plugins hold no state; all state lives in component
  storage. A swap happens between ticks: unload, load, check the wiring
  again (single writer, schemas), continue. Schema changes go through
  migration functions.

### D-19 Randomness: counter-based RNG

- **Date:** 2026-12-01
- **Decision:** Random numbers are a stateless hash of (seed, tick, entity,
  stream). The seed is in state. Results are the same on CPU and GPU and
  do not depend on order.

### D-20 Tilemap key texel: RGBA8, RG index, B variant, A flags

- **Date:** 2026-12-01
- **Decision:** Each key texel is RGBA8. R and G form a 16-bit tile index,
  B is the variant or palette, and A holds flags (flip X, flip Y, rotate,
  empty). One draw call per tilemap.
- **Why:** Up to 65,536 tiles, stored losslessly as an ordinary PNG.

### D-21 Zoom and level of detail: key mip chain plus tile colors

- **Date:** 2026-12-01
- **Decision:** The key texture has a mip chain built by a deterministic
  "dominant tile" reduction. When a tile covers less than about one pixel,
  the shader draws the tile's average color. Very large maps are split into
  chunks, each still one draw call.

### D-22 Signals: one gate delay per tick

- **Date:** 2026-12-01
- **Decision:** Each gate reads its inputs from tick N and writes its
  output to tick N+1. A wire is a net whose value is read in the same tick
  it is written, with no delay.
- **Why:** Fits the single-writer tick model and models propagation delay.
- **Superseded in part by D-43:** there are no net entities. A gate input
  refers directly to the entity that drives it; wires are drawn, not
  simulated.

### D-23 Clock: built entirely from gates

- **Date:** 2026-12-01
- **Decision:** The prototype's clock is a clock source that toggles every
  N ticks, a 3-bit counter of flip-flops made of gates, a seven-segment
  decoder made of gates, and seven segment tiles. All of it is visible in
  the world when zoomed in.

### D-24 Gate set: NAND only

- **Date:** 2026-12-01
- **Decision:** NAND is the only primitive gate. NOT, AND, OR, XOR and
  flip-flops are templates composed of NANDs and defined in data.

### D-25 Player interaction in the prototype

- **Date:** 2026-12-01
- **Decision:** The player can pan and zoom; pause, step one tick and
  change the speed; and save, load and replay. Editing circuits is out of
  scope for the prototype.

### D-26 Testing methodology

- **Date:** 2026-12-01
- **Decision:** Required kinds of tests:
  - unit tests per system kernel, and property tests (proptest) for
    fixed-point math, storage and command ordering;
  - determinism: the same input twice gives the same snapshot hash; golden
    snapshot hashes at known ticks; a replay reproduces the hash;
  - CPU/GPU parity, and boundary checks: crates depend only on allowed
    crates, and state crates contain no floats.
- **Not required:** render tests against reference images.

### D-27 Coverage: 100% in every crate

- **Date:** 2026-12-01
- **Decision:** Every crate, including platform adapters, has 100% line
  coverage, measured with cargo-llvm-cov and enforced.
- **Consequence:** Windowing, GPU and file system access sit behind ports
  so adapters can be tested with fakes or headless backends.

### D-28 Fixed-point default: Q16.16 in an `i32`, saturating

- **Date:** 2026-12-01
- **Decision:** The default fixed-point type is Q16.16 stored in an `i32`
  (range ±32,768, precision 1/65,536). Overflow saturates.
- **Why:** Native `i32` in WGSL, and four bytes per value in RGBA8
  textures.

### D-29 Apps: desktop, web, cli, inspector

- **Date:** 2026-12-01
- **Decision:** `apps/` holds:
  - `desktop`: windowed launcher for Linux/WSLg and Windows (winit, wgpu)
    that loads plugins as `.so`/`.dll`;
  - `web`: WASM build with plugins linked statically;
  - `cli`: headless runner for N ticks, replays, snapshot hashes and
    CPU/GPU parity, used by tests and CI;
  - `inspector`: debug tool that opens snapshots and textures, steps
    through ticks and compares states.

### D-30 Composition: RON file plus launcher

- **Date:** 2026-12-01
- **Decision:** A composition file lists the plugins, the systems, where
  each runs (CPU or GPU), their configuration, the world and template data,
  and the initial snapshot. A launcher (for example
  `desktop --composition compositions/logic-clock.ron`) loads the DI
  plugin, which wires everything and checks single writers and schemas
  before tick 0.

### D-31 CI, docs and releases from the start

- **Date:** 2026-12-01
- **Decision:**
  - GitHub Actions CI: fmt, clippy (with the float ban), tests, coverage
    gate, boundary checks, WASM build and Windows build.
  - Docs pages in `docs/`: requirements, architectural principles,
    boundaries, testing methodology, and building and launching.
    `decisions.md` remains the decision log.
  - Conventional Commits checked by commitlint, with releases by
    semantic-release.

### D-32 Tick rate: 60 ticks per second, clock every 60 ticks

- **Date:** 2026-12-01
- **Decision:** The prototype simulates at a fixed 60 ticks per second, and
  the clock source toggles every 60 ticks, so the digit advances about once
  a second at normal speed. Both values are in the composition data.

### D-33 License: decided later

- **Date:** 2026-12-01
- **Decision:** The repository stays unlicensed for now.

### D-34 Plugin ABI: version and schema-hash handshake

- **Date:** 2026-12-01
- **Decision:** Each plugin exports its ABI version and the hashes of the
  component schemas it was built against. The loader refuses a mismatch
  with an error that names the plugin and what differs.

### D-35 to D-44: proposals P-01 to P-10 accepted

- **Date:** 2026-12-01
- **Decision:** All ten proposals written into the docs pages were accepted
  as written. Each now carries its decision number in the page:

| Decision | Was | Topic | Where |
| --- | --- | --- | --- |
| D-35 | P-01 | Crate list | [boundaries.md](boundaries.md#crates) |
| D-36 | P-02 | Folder conventions | [boundaries.md](boundaries.md#folder-layout) |
| D-37 | P-03 | Snapshot binary layout, BLAKE3 hash | [boundaries.md](boundaries.md#snapshot) |
| D-38 | P-04 | State texture layout | [boundaries.md](boundaries.md#state-texture) |
| D-39 | P-05 | Declarative schema migrations | [boundaries.md](boundaries.md#schema-migrations) |
| D-40 | P-06 | 16 × 16 tiles, PNG atlas plus RON index | [requirements.md](requirements.md#rendering) |
| D-41 | P-07 | Exact Rust version pinned, also the minimum | [build-and-launch.md](build-and-launch.md#toolchain) |
| D-42 | P-08 | Adapters linked into apps, ports as C vtables | [boundaries.md](boundaries.md#allowed-dependencies) |
| D-43 | P-09 | One output component per signal-source kind | [requirements.md](requirements.md#the-prototype-game-a-logic-gate-clock) |
| D-44 | P-10 | Build tasks through `cargo xtask` | [build-and-launch.md](build-and-launch.md#toolchain) |

- **Consequence of D-42:** hot swapping covers systems, the composition
  and the engine, but not adapters.
- **Consequence of D-43:** supersedes the "net" wording of D-22.

### D-45 Sparse sets stay sorted by entity slot

- **Date:** 2026-12-01
- **Decision:** The dense arrays of every sparse set stay sorted by entity
  slot. Joins are linear merges, and a tick's commands are merged in as a
  sorted batch ([principles.md](principles.md#3-linear-passes-over-sorted-sparse-sets)).
- **Why:** Linear time, no hashing, and the same visiting order every
  time.
- **Supersedes in part:** the join consequence of D-09.

## Found while building (2026-12-01)

The first implementation settled these. Each follows from the decisions
above; the ones that change a decision say so.

### D-46 Plugin commands name their own written components

- **Decision:** A kernel's structural commands name components by their
  position in the system's `writes`; the host maps them to ids. A
  system changes the structure only of components it writes.
- **Why:** Plugins do not know an instance's component ids.

### D-47 GPU kernels: three bindings and a prelude

- **Decision:** A GPU kernel gets a header, the read data and the
  written values as three storage buffers, and a WGSL prelude with
  lookups (`read_get`, `write_set`, `is_alive`, ...). GPU kernels write
  values only and cannot send commands.
- **Why:** One buffer per column would pass wgpu's default limit of
  eight storage buffers.

### D-48 Latches start asymmetric

- **Decision:** Every NAND starts high, except a latch's `q` gate, which
  starts low (the `nand-low` template).
- **Why:** With one gate delay per tick, a latch whose outputs start
  equal oscillates forever.

### D-49 Shared app code lives in `shell`

- **Decision:** The session, the controls and the view are the `shell`
  package, used by the desktop and web apps. `test-kit`, `storage-web`
  and `xtask` are crates too. `boundaries.ron` is the source of truth
  for which crate may use which; `abi` uses `ports` (its host-side
  adapter implements the system port), and `composition` uses
  `use-cases`, `ports`, `schema` and `domain`.
- **Supersedes in part:** D-35 (crate list) and the dependency diagram
  in boundaries.md.

### D-50 Game behavior tests live in the cli app

- **Decision:** The clock's behavior tests and golden hashes are in
  `apps/cli/tests`, not in the game's folder.
- **Why:** Game crates may use only `abi` and `domain`; running a
  composition needs the engine.

### D-51 Pointer-sized integers: checked in state types only

- **Decision:** `check-floats` refuses floats in every state crate, and
  `usize` or `isize` in structs only in crates that define state types
  (`domain`, the game's components).
- **Why:** Bookkeeping structs in use cases, such as chunk sizes, are
  not state.

### D-52 Placement is state

- **Decision:** A snapshot records each system's placement (D-12), so a
  composition placed on the GPU and one placed on the CPU hash
  differently. Parity compares one composition placed both ways.

### D-53 Mip levels are sized as GPUs size them

- **Decision:** Each key mip level is half the size of the one before,
  rounded down; the last texel of an odd row or column also covers the
  leftover tile.

## Decided 2026-12-02

### D-54 The clock is made of gates

- **Date:** 2026-12-02
- **Decision:** The engine and the game have no clock primitive: the
  clock-source system and the `ClockOut` and `ClockPhase` components are
  gone, and NAND is the only system that computes signals. The clock is
  a ring of 15 NOT gates whose levels start alternating, so it toggles
  every 15 ticks; a toggle flip-flop halves it into a clock with a
  60-tick period, and the digit changes every 60 ticks.
- **Why:** The owner asked for a clock that toggles every tick and a
  digit that changes every 60. A signal that toggles every tick is as
  fast as the gates: every gate copy of it toggles in lockstep with it,
  so no gate circuit can count or divide it. A ring oscillator needs no
  clock at all, only starting levels in the templates.
- **Supersedes:** D-23 (clock source) and D-32 (toggle every 60 ticks).

### D-55 The digit changes in one step

- **Date:** 2026-12-02
- **Decision:** The counter is synchronous: its three flip-flops take
  their next values on the same falling edge. A display register of
  seven flip-flops takes the decoded digit on the rising edge, after the
  counter and decoder have settled. A segment reads both outputs of its
  flip-flop and follows them only while they disagree, so the tick a
  latch's outputs briefly agree never shows, and every segment changes on
  the same tick.
- **Why:** The owner asked for a uniform swap; the ripple counter showed
  wrong digits for up to five ticks.

### D-56 Coverage exceptions are accepted for now

- **Date:** 2026-12-02
- **Decision:** The files in `coverage.ron` may have uncovered lines,
  each for the reason it gives.

### D-57 The engine and the composition are plugins

- **Date:** 2026-12-02
- **Decision:** The engine (`antwika-engine`) and the composition
  (`antwika-composition`) are `cdylib`s with C function tables, like the
  systems (D-05). Apps reach them only through `antwika-runtime`, which
  holds the two tables, linked in on the web and by default, or loaded
  from a folder with `--engine`. The engine takes an instance's state as
  snapshot bytes, takes system plugins as their descriptors, and gives
  the state back as snapshot bytes; the composition builds tick 0 and a
  manifest. The data-source and compute ports cross as vtables (D-42).
  F7 loads the engine and composition again and moves the state into a
  new instance; F6 swaps the system plugins and keeps the old ones if the
  new ones do not wire.
- **Why:** The owner chose to build D-05 and D-42 as decided.
- **Consequence:** The headless cli and inspector still link the engine
  crates; the apps with a screen use the C tables. Plugin schema hashes
  are checked when the engine adds a plugin, not when composing.

### D-58 Games claim keys, and key events reach systems as input

- **Date:** 2026-12-02
- **Decision:** A composition's `inputs` map key names (`ArrowLeft`,
  `Space`, `w`) to input kinds. While a game claims a key, pressing it
  sends an input event with the word 1 and releasing it the word 0,
  stamped with the tick about to run (D-13), instead of the key's camera
  or session action. The events cross the engine table as `push_input`
  (ABI 3). The session keeps the events since the last save or load, and
  a replay pushes them into the replaying instance.
- **Why:** The arcade games need held keys; claiming only the keys a game
  names leaves every other control as it was.
- **Consequence:** A game's keys hide the arrow-key panning while it
  runs; the mouse still pans.

### D-59 Appearances can redraw every entity each frame

- **Date:** 2026-12-02
- **Decision:** An appearance with `dynamic: true` draws every entity that
  has a position and a matching rule where it is now, each frame, inside
  fixed `bounds`. A rule with an empty `field` marks an entity that is
  always drawn with its `on` tile, and `size` lets one entity cover
  several tiles. Wires are not drawn in a dynamic scene.
- **Why:** The logic-gate scene places each entity once and only relights
  tiles; balls, paddles and snakes move, spawn and despawn.

### D-60 Pong, breakout and snake as arcade prototypes

- **Date:** 2026-12-02
- **Decision:** A second game package, `packages/games/arcade`, holds
  three games that are not built from gates. Each game is one system
  plugin that writes everything it moves, so every component keeps one
  writer (D-21); an `input` plugin turns key events into a `Held`
  bitmask; shared rules (paddle movement) live in `arcade-components`.
  Speeds are fixed point (D-08), and randomness comes from the seeded
  RNG (D-10).
- **Why:** The owner asked for prototypes of more games, to try the
  engine beyond circuits.
- **Consequence:** The host turns a plugin's spawn components into the
  world's component order, so a plugin can list them in its own order.

### D-61 Tiles picked by value, and draw order by rule

- **Date:** 2026-12-02
- **Decision:** In a dynamic appearance (D-59), a rule may list `values`:
  the field's value picks the tile, value 0 the first and values past the
  end the last. Rules listed first are drawn on top of the others, then
  later slots over earlier ones. A marker rule (no field) needs only its
  `on` tile.
- **Why:** Sudoku cells, readout digits and dungeon tiles each take one
  of many tiles; a cursor has to show over what it points at.

### D-62 Template instances set field values

- **Date:** 2026-12-02
- **Decision:** A template instance's `set` gives field values, by
  component, that replace the template's in every entity of the instance
  that has the component. Naming a component none of them has is an
  error.
- **Why:** A row of readout digits is one repeated template; each row
  shows a different number, so its entities need a different `source`.

### D-63 Sudoku, castle defense, a dungeon generator and an idle game

- **Date:** 2026-12-02
- **Decision:** Four more prototypes join the arcade package (D-60), each
  one system plugin reading key presses straight from the tick's input
  events:
  - **Sudoku** makes its puzzle from the seed: a solved grid shuffled by
    digits, rows, columns, bands and stacks, then emptied cell by cell
    while a solver still finds one solution only. Clashing digits are
    marked; a solved board turns green.
  - **Castle defense** sends waves of goblins and, from wave 3, orcs at
    a castle; the player builds towers that shoot bolts, paid for by
    kills and time. A fallen castle starts the game over.
  - **The dungeon generator** runs wave function collapse over 25 tiles
    (rock, floor, walls, corners, doors, corridors) whose edges must fit,
    a few cells a tick so it can be watched; a contradiction starts the
    attempt over.
  - **The idle game** counts gold in thousandths in two words, with six
    producers whose prices rise by 15% each.

  Numbers on screen are readout entities, one glyph each, drawn from a
  pixel font in the tileset; a readout's place is its column.
- **Why:** The owner asked for these games, to try the engine on
  puzzles, simulation and generation.
- **Consequence:** Presses in one tick reach a system in order of kind,
  not of pressing (D-13), which a player does not notice at 60 ticks a
  second. Unreachable dungeon corridor loops are left in; the prototype
  does not check that rooms connect.

### D-64 A dwarf colony that looks after itself

- **Date:** 2026-12-02
- **Decision:** A ninth arcade prototype, top down: dwarves in a cave of
  rock grow thirsty, hungry and tired. The worst need past its limit
  sends a dwarf to water, a mushroom or a free bed; otherwise it mines
  the nearest rock it can reach. Dwarves walk the shortest way over open
  ground (breadth-first search), and claim their target so two do not
  pick the same rock, mushroom or bed. Mined rock now and then turns up
  a mushroom. The game takes no keys.
- **Why:** The owner asked for dwarf miners that alternate between
  mining, drinking, eating and sleeping.
- **Consequence:** Needs are plain counters with fixed limits; a dwarf
  with no mushroom in reach keeps mining until one turns up.

### D-65 A platformer, a race and match three

- **Date:** 2026-12-02
- **Decision:** Three more arcade prototypes, each one system plugin:
  - **The platformer** is a side scroller: a hero runs and jumps with
    fixed-point speed and gravity (a jump let go of early ends lower),
    picks up coins, empties crates by hitting them from below, and
    stomps beetles that otherwise hurt it. A hurt hero starts the level
    over; three hurts, the game. The level is wider than the view, and
    the system scrolls it: every entity with a `Level` (its place in the
    level, copied from its Position on the first tick) is drawn where
    the view shows it, and the HUD, without one, stays put. The renderer
    is unchanged.
  - **The race** is top down: four cars steer in 16 directions, slow on
    grass and bounce off barriers. Rivals steer for the next waypoint of
    the racing line, try nearby headings when a barrier is in the way,
    and back off one they hit. A lap counts after every waypoint and the
    finish line; the race starts over once the player finishes.
  - **Match three** swaps a picked gem with a neighbor; lines of three
    clear, gems fall and new ones fall in, and lines made by falling
    carry the chain on, scoring more each step. Four in a line leave a
    star gem, which clears its row and column; a board with no move is
    shuffled.
- **Why:** The owner asked for a side scroller in the vein of the
  classic platformers, a small racing game, and a gem-matching game, all
  with their own original look.
- **Consequence:** A dynamic scene draws one tile a cell (D-59), so what
  is drawn on top hides what is under it: the race draws the tarmac as
  the background and the grass as tiles, trees and barriers are drawn on
  grass, and the gem under the cursor is a framed tile of its own rather
  than a cursor drawn over it. The view scrolls a tile at a time.

### D-66 A dynamic scene draws each rule on a layer of its own

- **Date:** 2026-12-02
- **Decision:** A dynamic scene (D-59) keeps one grid of keys for each
  rule of its appearance, instead of one for the whole scene; the
  renderer draws the grids bottom up in one pass, blending each over the
  ones below, so a sprite's clear pixels show what lies under it. Rules
  listed first are on the layers above, as they were drawn on top before
  (D-61). A static scene keeps its single grid, and `Scene::keys` still
  gives the topmost key of each tile.
- **Why:** With one tile a cell, whatever was on top hid what was under
  it: the race's cars carried a square of background round them, the
  gems needed a framed copy of every gem for the cursor, and castle
  defense one of the tower (D-65).
- **Consequence:** A dynamic scene draws as many chunks as it has rules
  times its own chunks, which for the arcade's small fields is a few
  dozen draw calls. The gems' cursor and defense's cursor over a tower
  are plain frames now. Sudoku keeps its cursor in its cell styles: its
  cells are opaque and it has no cursor entity.

### D-67 Shared tile lists and key maps

- **Date:** 2026-12-02
- **Decision:** A tileset index may hold named `groups` of tiles, which
  `scripts/tileset.py` writes next to the tiles, and an appearance rule
  may take its `values` from a group (`group: "readout"`) instead of
  listing them. A composition may list `input_maps`, RON files of keys
  like its `inputs`, read in order, with its own `inputs` over them. The
  arcade tileset groups the readout glyphs, the gems and the cars, and
  seven arcade games share `data/inputs/directions.ron` for the arrows
  and W, A, S and D.
- **Why:** Six appearances listed the same 17 readout tiles, and seven
  compositions the same eight direction keys; a tile renamed or a key
  added had to be changed in every copy.
- **Consequence:** Breakout and the platformer now also claim the keys
  they do not use from the shared map, so those keys no longer pan the
  view while they play. A group or input map that is missing stops the
  launch with an error naming it.

### D-68 One package per game, and what games share in common

- **Date:** 2026-12-02
- **Decision:** The arcade package (D-60) is split. Each game is a
  package of its own, `packages/games/<game>`, and one crate,
  `game-<game>`: its plugin, and its own component types, generated by
  its `build.rs` from its `data/schemas`, next to its templates, world,
  appearance, tileset and composition. What games share lives in
  `packages/games/common`: `common-components` (Position, Held, Readout,
  Icon, Wall, Food, Cursor, Level, Ball and Paddle, and the shared
  rules), the `common-input` plugin, the readout and wall templates, and
  the direction key map. A composition lists the common folders before
  its game's own (`schemas` and `templates` are lists). `tileset.py`
  draws every game from one list of tiles and gives each game an atlas
  of the tiles its appearance names, by name or by group.
- **Why:** In one package every game loaded every other game's
  components and tiles, a game's system could read another game's
  components, and shared names drifted in meaning (Wall was a bounce in
  pong, death in snake and rock in the colony). Separate packages keep
  each game to its own components, with the common ones chosen on
  purpose.
- **Consequence:** A component moves to `common` once a second game
  needs it. Common components say what they are, and each game says what
  they do in it. The logic gates stay as they are.

### D-69 Systems may spawn entities with components they do not write

- **Date:** 2026-12-02
- **Decision:** A system entry lists, besides its reads and writes, the
  components it `spawns` with: it may give them to the entities it
  creates, but not write their columns, insert or remove them. Commands
  name components by position in the writes, then the spawns. Wiring
  resolves the spawns like the writes; the one-writer rule (D-06) is
  about writing a column during a tick, and a spawn adds a row after it,
  in the commands' canonical order (D-10). The ABI is version 4.
- **Why:** Finer, shared systems (D-70) own components such as Position
  that a game's own system still has to give a new entity: a mushroom
  turned up while mining, a beetle at the start of a level.

### D-70 Fine-grained components and shared systems

- **Date:** 2026-12-02
- **Decision:** A game's state is split into small components, each
  written by one system, and what is not particular to a game is done
  by systems in `common-systems`:
  - **place** writes Position from where a thing is: its Body, its
    Walker or its Tile, less the View for things that Scroll, out of
    sight while Hidden. Position is only for drawing.
  - **walk** moves each Walker a step every period toward its
    Destination, the shortest way round Solid tiles, stopping beside a
    Solid destination.
  - **physics** moves each Body by its Velocity, which its Motor (speed
    to reach, jump, cut, launch) and Gravity change, stops it against
    Solid tiles and notes the Contact.
  - **camera** keeps the View on the Body that is Followed.
  - **readout** shows each Number on the readouts of its source.

  A game keeps only its decisions. The dwarf colony is two systems:
  `needs` raises and lowers a dwarf's Needs, `tasks` picks its task
  (Dwarf) and Destination, mines and eats. The platformer is one, `play`,
  which drives the hero from the keys and the beetles by their rules
  through their Motors, keeps coins, crates and lives, and spawns the
  hero and beetles at their Start marks, again when the level starts
  over. The other nine games follow once this shape is reviewed.
- **Why:** The owner asked for finer components and reusable behavior:
  a dwarf was one component holding its task, target, progress and
  needs, written by one system that also walked it and drew it.
- **Consequence:** Systems see one another's writes a tick later (D-06),
  so a decision takes a tick to become a move and a move a tick to be
  drawn, and readouts show the numbers of the tick before. One writer
  per component still holds, so the parts of a game that all write the
  same components (the platformer's motors) stay in one system. Systems
  spawn with components they do not write (D-69).
- **Superseded in part by D-100:** the colony's mind decides in `tasks`,
  and `dig` and `feel` act on its decisions.

### D-71 Merged components: many writers, combined by rule

- **Date:** 2026-12-02
- **Decision:** A schema field may name a merge rule: `Sum`, `Min` or
  `Max` for numbers, `Any` or `All` for booleans; a component's fields
  all merge or none does, and entity references never do. Any number of
  systems may write a merged component. Each writes its own copy, which
  starts each tick with the values that change nothing (0, the largest
  or smallest value, false or true), so a merged component holds this
  tick's contributions, not last tick's value; after the tick the engine
  combines the copies field by field. A sum is added up in 64 bits and
  limited to the field's range at the end, so the result is the same in
  any order. On the GPU, a kernel contributes through the prelude's
  `merge_*` functions to any entity's value, however many invocations
  hit the same one: atomics into 64-bit accumulators for sums, atomic
  least, most, or and and for the rest, read back into the column. Every
  other component keeps one writer (D-06). The rules ride in the field's
  kind code in snapshots and hashes, so unmerged schemas keep theirs;
  written columns carry their rules to kernels, which made the ABI
  version 5.
- **Why:** Finer systems (D-70) need several sources to steer one thing
  (keys and a stomp the same hero, rules and AI the same beetle)
  without a combining system that knows every source, and the GPU needs
  many-to-one writes (many ants marking one tile) to be safe and
  deterministic.
- **Consequence:** Values that persist stay unmerged and single-writer;
  merged ones are a tick's intents, forces and signals. A CPU kernel
  combines its own contributions to one value by the rule itself; a
  sum it saturates partway can differ from the GPU's exact one only when
  a partial sum leaves the field's range, which merged fields avoid.

### D-72 An ant colony on the GPU, and entities drawn by every rule

- **Date:** 2026-12-02
- **Decision:** A twelfth game, `packages/games/ants`, needs merging on
  the GPU (D-71): a thousand ants look for sugar and carry it home by
  scent. The `ants` system runs on the GPU, with a CPU twin that
  matches it bit for bit: every ant leaves scent on the tile under it,
  thinning the longer it has been away, many ants to a tile, so the
  tile's Scent is a merged sum, added atomically; a delivery adds to a
  merged Haul. The CPU's `lure` adds the nest's and the sugar's scent to
  the same Scent, so CPU and GPU contributions merge. `trail` keeps each
  tile's scent, fading, and `tally` counts the sugar. Tiles are made row
  by row, so a kernel finds the one under an ant by index, with the
  prelude's new `read_at`. `antwika-cli parity` proves the CPU and GPU
  agree. Separately, a dynamic scene draws an entity by every rule that
  matches it, each on its own layer (D-66), so a tile shows its patch
  and its trail; and a screenshot without a window opens a GPU for
  systems placed on it.
- **Why:** The owner asked for a case that needs merging on the GPU:
  many invocations writing one value is exactly what a swarm does.

### D-73 Every game on the shared systems

- **Date:** 2026-12-02
- **Decision:** The nine games left after the pilot (D-70) move onto
  the shared systems, and only `place` writes Position. Things on the
  grid keep their cell in a Tile; things that move freely are Bodies
  that `physics` moves; numbers on screen are Numbers that `readout`
  shows. The shared systems grew to fit:
  - **physics** reads a merged Kick (D-71), speed added this tick (a
    paddle's spin); bounces a Bouncy body off what it hits; lets a Size
    make a Solid tile cover more than one cell; steers a body that does
    not fall both ways through its Motor's `goal_y`; and lets a body
    without a Contact pass through solid tiles. Contact notes which
    column or row it ran into.
  - **paddles**, a sixth shared system, moves each Paddle's Tile while
    its keys are held.

  Pong and breakout serve a ball as a Bouncy body and spin it with
  Kicks off the paddles, which are solid. Castle defense walks its
  enemies to the castle round the towers, which are solid, and flies
  its bolts as bodies without Contacts, steered by their Motors. The
  race drives each car as a body at the speed and heading it asks of
  its Motor and bounces it back off the barriers; a car's Tile is where
  it starts, and the race starts over with new cars there, since only
  physics moves a body. Snake, sudoku, the dungeon and match three keep
  their cells in Tiles; the idle game keeps its numbers in Numbers.
  The helpers a game used to draw itself go, and the Level component
  with them.
- **Why:** The owner asked for the remaining games to follow the pilot,
  so that what one game needs another can reuse.
- **Consequence:** Every game sees its moves drawn a tick late (D-70),
  and a game that puts a body back where it started does so by
  spawning it anew.

### D-74 Smooth movement: sub-tile places, sprites and blending between ticks

- **Date:** 2026-12-02
- **Decision:** Movement is drawn smoothly in two steps.
  - **In the simulation**, Position keeps its tile and gains `dx` and
    `dy`: how far from that tile, in fixed point, the thing is drawn.
    `place` takes them from a body's middle, and from how far a walker
    is through its step, which `walk` notes in the walker's `step_x` and
    `step_y`. Game logic and readouts still read the tile; only a
    renderer reads the offset, so the state stays integer and the same
    on every machine.
  - **In the renderer**, a dynamic scene keeps the grid for things that
    rest on a tile. A thing between tiles, or moved since the tick
    before, is a sprite: an instanced quad drawn from the same atlas
    and in the same way as the grid, on its rule's layer, between that
    layer's grid and the next. A sprite is drawn between where it was
    at the tick before and where it is now, by how far real time is
    into the next tick, which the session reports (1 while paused). A
    jump of more than two tiles in a tick is drawn at once, not slid.
- **Why:** The owner asked for smooth walking: a dwarf jumped a tile
  every four ticks, and a body moved in fixed point was drawn snapped
  to whole tiles.
- **Consequence:** What is drawn trails the state by up to a tick. A
  thing that only ever moves a whole tile at a time (a snake, a
  paddle, a gem) slides across that tile within one tick rather than
  over its whole step. A view that scrolls by whole tiles still moves
  everything it scrolls a tile at a time.

### D-75 An economy in the dwarf colony

- **Date:** 2026-12-02
- **Decision:** The colony's dwarves earn and spend gold.
  - **Gold** lies in veins of ore in the rock. Mining an ore tile pays
    the miner six gold into its own Purse; a miner goes for ore it can
    reach before plain rock. Each dwarf starts with ten.
  - **Goods** are meals from a trader's stall. A hungry dwarf that can
    pay walks to the stall, pays, and eats there; one that cannot eats
    a mushroom if one has turned up, and otherwise keeps mining.
  - **The stall** has at most six meals and brings one in every 600
    ticks. A meal costs three gold with the stall full and two more
    for each meal short of full, so meals grow dear when dwarves eat
    faster than the trader brings food. What the stall takes stays in
    its till.

  The colony's `tasks` pays for meals and notes each purchase in the
  stall's Sale, a merged sum (D-71) of the meals and gold of the tick;
  a new `market` system takes the Sale off the stock and into the till,
  restocks and sets the price. Each stays the one writer of its state:
  `tasks` of the purses, `market` of the stall. The cave, with its
  veins, is now drawn as a map in `scripts/worlds.py`.
- **Why:** The owner asked for an economy: dwarves mine for gold and
  pay with it for goods.
- **Consequence:** `tasks` sees the stall's stock and price a tick
  late, so it counts the meals it sells within a tick itself, and a
  sale reaches the till the tick after. No gold is made or lost: the
  purses, the till and the last tick's sale hold what the dwarves
  started with and all that was mined.

### D-76 Bodies of parts, and things held in hands

- **Date:** 2026-12-02
- **Decision:** A creature is a body made of parts, and what it carries
  are things, each an entity, handled the way bodies handle things.
  - **Parts.** A hand is an entity Attached to its body as a part, with
    a Hand. A body has as many hands as are attached to it: none, two
    or many.
  - **Things** have an Attached: loose on their Tile, held in a hand,
    or inside a Container. A hand holds one thing. `place` draws a held
    thing where its holder is and hides one shut inside a container.
  - **Acts.** A creature's mind asks each hand, through its Grip, to
    take a thing or to put what it holds into a container, into another
    hand, or on the ground. The shared `grasp` system, the only one
    that moves things, does it if the body can, and says in the hand's
    Deed whether it did. A hand takes what lies within reach, or what is
    inside a container it can get at: one within reach that no one
    holds, or one another hand of the same body holds. So a coin comes
    out of a held purse only with two hands, one holding the purse. A
    thing is handed over into an empty hand of a body within reach.
  - **In the colony** each dwarf holds its purse of coins in one hand
    and its pick in the other, and mines only with the pick in hand.
    Mined ore drops coins; the miner puts its pick down, takes the
    coins up one at a time into its purse, and takes the pick again. To
    buy a meal it takes coins from its purse one at a time and puts them
    in the till; the trader, a body with hands too, takes a meal from
    its larder and hands it to the dwarf, which eats it from its hand.
    The till, larder and every coin are things; the gold of D-75 is now
    coins, not a number.
- **Why:** The owner asked for creatures composed of parts, two-handed
  dwarves, and physical handling: a dwarf without hands cannot carry,
  and taking a coin from a purse takes two hands.
- **Consequence:** Every handling takes a tick to ask and a tick to see
  done, so paying for a meal takes several ticks a coin. Spawns that
  are exactly alike are one spawn (D-10), so the coins dug from one
  tile at once carry a `mark` that tells them apart.
- **Superseded in part by D-106:** coins are stacks, not one thing
  each; a dwarf takes up and pays a stack at once, and `mark` is gone.

### D-77 Reach, locks and mouths: handling by what bodies can do

- **Date:** 2026-12-02
- **Decision:** What a hand can get at depends on reach and locks, not
  on whose things they are (amending D-76).
  - **Containers.** Any hand of a body within reach gets into an open
    container, wherever it is: on the ground, in its own body's other
    hand, or in another body's hand, so a dwarf could rob another's
    purse. Only the hand holding a container cannot get into it, so a
    carried purse still takes two hands, though the second may be
    anyone's. A container inside another is got into through it.
  - **Locks.** A container with a Lock opens only to a body carrying
    its key, in a hand or in something it holds. A lock with a slot
    lets anyone put things in, as into a till.
  - **Receiving.** A thing is put into any empty part that holds things,
    a hand or a new Mouth, of a body within reach, its own or another's.
    A dwarf eats by putting food into its own mouth; another dwarf's
    hand could feed one that has no hands.
  - **In the colony** every dwarf has a mouth. A one-handed dwarf keeps
    its purse on the ground by its pick, carries it along when it moves
    on, carries it to the stall, sets it down and pays from it. The
    trader holds the key to its till in its second hand; the till takes
    coins through its slot, and no one else can take them out.
- **Why:** The owner pointed out that handling follows from bodies, not
  from ownership: another dwarf may steal from a purse, a purse on the
  ground opens to one hand, a lock and key keep others out, and a thing
  can be handed to anything that can take it, a mouth as well as a hand.
- **Consequence:** Theft, feeding, smashing or picking locks are now
  things a mind could choose to do; the colony's dwarves do none of
  them yet. A dwarf with no hands goes hungry unless another feeds it.

### D-78 Seeing, remembering, and knowing what is one's own

- **Date:** 2026-12-02
- **Decision:** Minds decide from what their bodies have perceived, not
  from the world.
  - **Perception.** A body sees with its Eye parts: things within its
    sight, six tiles in the colony, that nothing solid stands between,
    lying or held there, and, within its reach, inside containers not
    locked against it. Without eyes it sees nothing. By touch it knows
    what its own parts hold and what is inside what they hold.
  - **Memory.** A new shared `perceive` system keeps a Recall entity for
    each thing a body has seen: where, how it was attached and to what,
    and when. A body that looks where it remembers a thing, and does not
    see it there, marks the memory gone; a gone memory of a thing that
    is not its own is forgotten.
  - **Ownership** is a memory marked `mine`, not a field: the Dwarf no
    longer names its purse and pick. A dwarf starts out knowing where
    its own things are; one that finds its pick or purse gone searches
    round where it last saw it until it sees it again.
  - **In the colony** dwarves know the coins in their purses, the coins
    lying near them and the mushrooms they have seen only by perceiving
    them, and the trader serves meals it has seen in its larder. The
    cave itself (rock, ore, water, beds, the stall) and the price of a
    meal are still known without looking, and a dwarf that has paid
    still tells the trader so.
- **Why:** The owner asked that dwarves keep track of their things as
  bodies would: by seeing and remembering, so that a thing out of sight
  can be lost, looked for and found.
- **Consequence:** A memory trails the world by two ticks: one to see,
  one to decide. A dwarf believes its purse holds the coins it last saw
  there, so a theft from a purse it is not holding goes unnoticed until
  it looks inside. Every body with eyes looks at every thing each tick,
  which costs more as things multiply.

### D-79 Conserved quantities, and energy that bodies live on

- **Date:** 2026-12-02
- **Decision:** The engine holds a law of conservation, and the colony's
  dwarves live by it.
  - **The law.** A schema field may be `conserved: true`: a number
    whose total over every entity the engine checks after each tick,
    spawns and despawns included. A tick that would change the total
    fails, with the world left as it was. So a conserved quantity is
    never made or lost: a new thing starts with none, and a thing is
    used up before it goes. The flag rides above the merge rule in the
    field's kind code; merged fields, which hold a tick's contributions,
    cannot be conserved.
  - **Energy** is conserved. A shared `energy` system, its only writer,
    moves it: a body burns its Upkeep, and the Exertion other systems
    report (a step, a blow of a pick), into the earth as heat; a mouth
    takes a bite a tick of the food it holds into its body, and food
    left with none is eaten up; growing things draw from the earth until
    full, unless picked. A walker low on energy walks at half pace, and
    with none does not walk.
  - **In the colony** hunger is no longer a need but the body below half
    its energy. Mushrooms and the trader's meals hold energy and start
    empty, growing from the earth; a new `sprout` system starts a
    mushroom on open floor now and then, so the heat of the dwarves'
    work comes back as food. A weak dwarf digs at half pace; one with no
    energy left lies where it fell. A hungry dwarf with nothing it can
    eat goes back to work.
- **Why:** The owner asked that eating mean something physical, with a
  fundamental law like conservation of energy behind it.
- **Consequence:** A bug that makes or loses energy fails the tick at
  once: the first run showed a meal growing in the mouth that ate it,
  and its last energy vanishing with it. Every tick of a world with a
  conserved field copies the world beforehand, to restore it should the
  law be broken.
- **Superseded in part by D-90:** a mouth's bites go to a stomach, which
  gives them to the blood, and a heart sends the blood to the parts; and
  by D-91, a body with no stomach eats nothing.

### D-80 Water and rest as the body's own, and feeding the fallen

- **Date:** 2026-12-02
- **Decision:** Thirst and tiredness stop being counters, as hunger did
  (D-79), and a dwarf can feed another.
  - **Water** is conserved like energy. Bodies, pools and the earth's
    groundwater hold it; a shared `water` system, its only writer,
    moves it: a body sweats it into the earth, a body whose mind asks
    it to Drink from a source beside it, with its mouth free, takes a
    sip a tick, and a pool seeps full again from the earth. Energy and
    water move through one shared helper that never makes or loses
    any.
  - **Rest** is a body's state, written only by a shared `rest`
    system: it runs down awake and comes back asleep. A body sleeps
    when its mind asks it to Lie down, or wherever it stands when it
    has none left, and wakes rested. A sleeping body does not walk.
  - **In the colony** the Needs component and system go. A dwarf is
    thirsty below half its water and goes to the fullest pool tile it
    can see, tired below three tenths of its rest and goes to a bed.
    The pool marker is now Pool, as Water names the quantity. A dwarf
    at work that sees another lying spent, nobody yet feeding it, takes
    up a mushroom, carries it over and puts it in the other's mouth;
    the other eats and gets up.
- **Why:** The owner asked for the remaining tasks of D-79: thirst and
  tiredness made physical, and the fallen fed.
- **Consequence:** A pool tile drinks dry if every dwarf uses it; the
  dwarves spread over the tiles by choosing the fullest. A dwarf
  nobody can see, or none can feed, stays where it fell.

### D-81 Dwarves choose by weighing, not by thresholds

- **Date:** 2026-12-02
- **Decision:** Each tick an awake dwarf scores everything it could do
  and does the one it wants most, instead of crossing fixed thresholds
  and keeping at a task until it is done.
  - **The options.** Work, at a steady drive. Drinking at each pool tile
    holding enough water; buying a meal; eating each ripe mushroom it
    remembers that no one else is after; sleeping in each free bed:
    each the urgency of its need, less four for each tile away, and a
    meal six for each coin it costs. Feeding each spent dwarf it sees
    that no one else is feeding, at a drive of care, if it has food or
    knows of a mushroom.
  - **Urgency** is the square of how empty the body is of the need, in
    thousandths of full, so a nearly empty body wants it most; thirst
    and hunger weigh in full, tiredness at seven tenths.
  - **Inertia.** What it is already doing counts a hundred more, so it
    does not flit between equals; it never leaves a meal half eaten or
    half paid for.
- **Why:** The owner asked that dwarves weigh their options: a free
  mushroom close by against a costly meal, a parched dwarf on its way
  to bed turning to drink.
- **Consequence:** A task ends when something else outscores it, not at
  a fixed level: a dwarf drinks until thirst weighs less than its next
  need. Hunger alone sends a dwarf to eat later than before, when its
  body is about four tenths full, and free food wins over food that
  costs coins, so the till fills more slowly.

### D-82 Temper, mood and regard: an inner life for dwarves

- **Date:** 2026-12-02
- **Decision:** Each dwarf has a temperament, a mood and feelings for
  the others, which bend how it weighs its choices (D-81).
  - **Temper** is each dwarf's own: its drive to work, its care for a
    fallen dwarf, what a coin weighs against a meal, and how much its
    tiredness weighs. The five are, in turn, diligent, kind, thrifty,
    lazy and even.
  - **Mood**, from -1000 to 1000, rises when the dwarf eats (a meal more
    than a mushroom), drinks, wakes rested, gathers gold, or is fed by
    another when spent; it falls a little each tick a need is pressing,
    something of its own is lost, or it sees a dwarf lying fallen; and
    it drifts back toward even. Content, a dwarf works and cares up to
    half again as much; miserable, as little as half.
  - **Regard**, an entity per pair, is what one dwarf feels for another:
    warmer each tick they work side by side, and much warmer toward a
    dwarf that fed it when it lay spent. A dwarf cares the more to feed
    one it thinks warmly of.
- **Why:** The owner asked for these three after asking whether dwarves
  have needs, feelings and desires.
- **Consequence:** Dwarves now differ by nature and by what has befallen
  them, not only by where they are. A keen, cheerful worker lets its
  needs run lower before seeing to them. Regard only grows warmer for
  now: no dwarf yet does another harm.

### D-83 Feelings shown: faces and hearts

- **Date:** 2026-12-02
- **Decision:** What a dwarf feels shows over it. Each dwarf has two
  more parts, drawn with it wherever it goes: a Face, whose look follows
  its mood in five steps from miserable to content, and a heart (Fond),
  shown only while a dwarf it thinks warmly of stands beside it. A new
  colony system, `faces`, sets both from Mood and Regard; the shared
  `place` draws them, hiding the heart when it should not show.
- **Why:** The owner asked to see the dwarves' feelings.
- **Consequence:** The faces lag the mood by a tick, as everything drawn
  does. Warmth from working side by side builds slowly, so the heart
  shows from a warmth of a hundred, a tenth of the most.

### D-84 Levels, and ground in chunks

- **Date:** 2026-12-02
- **Decision:** A world can have many levels, and its ground comes in
  chunks.
  - **Levels.** Tiles, walkers, destinations and positions have a `z`,
    the level they are on, 0 by default and deeper below. A dynamic
    scene draws one level at a time, and the shell's `>` and `<` keys
    show the one below or above.
  - **Chunks.** A Chunk is 16 by 16 tiles of one level: a bit a tile,
    set where there is rock, and a version that rises whenever a bit
    changes. Tiles no chunk covers are rock. Stairs join a tile to the
    same tile on the level below, walkable both ways.
  - **Terrain** is the ground as a system sees it in a tick: rock from
    the chunks, the solid things on it, and the steps a body can take,
    eight ways without cutting a corner and up and down stairs. A
    world with no chunks is open ground, within its bounds if given.
  - **Drawing.** An appearance can list terrain rules: the bits of
    every entity shaped like a chunk are drawn with a tile, under
    everything else and on the level shown.
  - **The colony** is the first world of chunks. Its rock and gold ore,
    an entity a tile before, are the bits of six chunks and six lodes,
    which mining clears. Perceive looks through open ground, and only
    at its own level.
- **Why:** The owner expects worlds to grow huge, perhaps with many
  levels, and asked that the world be ready for that. A world of
  millions of tiles cannot keep an entity for each.
- **Consequence:** Rock is no longer a thing systems sort through one
  by one; a system reads the chunks. Mining a tile writes its chunk,
  so whatever was worked out from that chunk is worked out again.
  Games without chunks are as before.
- **Superseded in part by D-89:** a body sees other levels through air.

### D-85 Finding the way: a chart of the ground, and walking straight

- **Date:** 2026-12-02
- **Decision:** Walkers find long ways over a chart of the ground and
  search tile by tile only near themselves.
  - **The chart**, as in hierarchical A* (HPA*), names each chunk's
    gates, the middle of every open stretch of its edge and its stairs,
    and keeps Hops between them with what each costs: from gate to gate
    inside the chunk, and one step across into the next chunk or up or
    down a stair. A new `chart` system keeps them as entities, with a
    Charted entity for each chunk stamping the ground they were worked
    out from. A chunk is charted again only when that ground changes,
    its own or that of the chunks beside, above or below it, and only
    so many chunks a tick, so that a vast new world is charted over
    many ticks.
  - **Planning** is A* over the chart, with an estimate that never
    overestimates: the octile distance, a straight step costing 10 and
    a diagonal one 14, and a step for each level between. Walkers going
    to the same place in a tick share one search back from it over the
    whole chart, a flow field, and each takes the cheapest way it
    shows. Only so many walkers plan a tick, taken in turn, and the
    rest wait.
  - **Walking straight.** A walker heads for its goal in a straight
    line when nothing is in the way, with no plan at all. Otherwise it
    keeps only the next tile of its plan, its Route, choosing the
    farthest of the next few it can walk straight to, and plans again
    when it gets there or its goal changes. A step follows the straight
    line when it is clear and otherwise searches only the ground near
    the walker and its Route's tile. A diagonal step takes longer.
- **Why:** The owner expects hundreds or thousands of walkers in a
  vast world of open halls, narrow passages and mazes, and asked for
  smarter ways than searching every tile: work done ahead, updated
  bit by bit, and open ground crossed without searching. Alpha-beta
  pruning, which the owner also named, is for choosing moves against
  an opponent, so it does not apply.
- **Consequence:** A long way costs a search over gates, not tiles, and
  a walker crossing open ground costs a line, not a search. A test
  sends a thousand walkers across two levels of open ground, narrow
  doors and a maze, and every one arrives. The chart lags the ground by
  a tick, and the first ticks of a new world chart it before anyone can
  plan far; a walker whose Route has gone stale finds no step and plans
  again. A plan over gates in the middle of each opening is close to
  the shortest way but not always the shortest. Walkers do not yet
  stand in each other's way. A world with no chunks has no chart: its
  walkers search all of it, as before.
- **Superseded in part by D-87:** there is no chart system and no Hop or
  Charted entities: walk charts the ground itself, in tiers of regions,
  and keeps it (D-86); the searches back from a goal over the whole
  chart are gone. Gates, hops, the octile estimate, Routes, walking
  straight and the limit on plans a tick stand.

### D-86 A world's lineage, and what kernels keep between ticks

- **Date:** 2026-12-02
- **Decision:** Every world has a lineage, a number no other world in
  the process has: a new world gets a new one, and so does every copy
  of a world, a world restored after a failed tick among them, since it
  is a copy. The lineage is no part of the world's state: worlds equal
  in all else are equal, and snapshots do not hold it. Each kernel call
  is given its world's lineage, which made this ABI version 6.
  - **A memo** lets a kernel keep what it works out from a world under
    the world's lineage, to use again the next tick. It holds the four
    worlds used last and forgets the one used longest ago.
  - **The rule:** what a kernel keeps must never change what it
    computes. It keeps only what it can work out again from the world,
    and checks it against the world before using it. A kernel that
    finds nothing kept, after a restore, a load or in another process,
    computes the same, only more slowly.
- **Why:** A vast world cannot be read whole every tick. Walk needs the
  ground and its chart from one tick to the next, and without a place
  to keep them it rebuilt both from every chunk each tick (D-85).
- **Consequence:** Replays and snapshots stay deterministic, as kernels
  may not depend on what they kept. A forked or restored world starts
  cold and is slower for a tick or so. Tests run each system call as a
  world of its own unless they name a lineage.
- **Superseded in part by D-96:** a world a refused tick was taken back
  on keeps its lineage.

### D-87 Finding the way in tiers of regions

- **Date:** 2026-12-02
- **Decision:** Walk charts the ground itself, in tiers, and keeps the
  chart in its memo (D-86). This replaces the chart system and its Hop
  and Charted entities, and the searches back from a goal over the
  whole chart (D-85).
  - **The ground** walk keeps is brought up to date each tick by
    comparing the chunks' bits and the solid things and stairs on them
    with what it read the tick before. A change makes walk forget what
    it charted of that chunk and those beside, above and below it.
  - **Tiers.** A chunk's gates that its hops join make its regions,
    tier 1. An area of tier 2 is four by four chunks and four levels
    deep, of tier 3 four of those each way, and of tier 4 four of
    those: its regions are the regions below joined by the ways between
    them inside it. Each region has a tile standing for it and its ways
    out of its area.
  - **A plan** climbs the tiers until the walker and its goal share a
    region, or else searches the highest tier for the way to the goal's
    region, and then comes down: at each tier it searches only the
    regions within the first two of the way above it, for the way into
    the second. At the bottom it searches the gates of two regions, and
    the walker heads for the farthest of the next few that it can walk
    straight to. What one plan searches depends on the size of the
    areas, not of the world.
  - **Charting** is done when a plan first needs it, and only what it
    needs, then kept until the ground changes.
- **Why:** The owner asked how this scales to deep worlds, such as 64
  levels, and then for the fixes: keeping the chart between ticks, a
  coarser map of regions above the chunks, and a search that heads for
  the stairs.
- **Consequence:** A test sends walkers down sixty-four levels joined
  by a few stairs each, and every one arrives. Another, following a
  plan from the top of sixty-four levels of 64 by 64 tiles to the
  bottom, charts each chunk once, and no plan searches more than a few
  hundred regions and gates. Ways are good, not shortest: costs between
  regions are reckoned from the tiles standing for them. The first plan
  across a vast new world charts what it crosses then and there, which
  is slow once. A kept chart is lost when the world is copied or
  restored. Solid things are still read whole each tick, as is the
  chunks' column, if only to compare it.
- **Supersedes in part:** D-85 (the chart system, its Hop and Charted
  entities, and searches over the whole chart).

### D-88 Air, wings and falling

- **Date:** 2026-12-02
- **Decision:** Ground can have air, where a tile has no floor, and a
  body moves by a gait: on foot or on wings.
  - **Air** is a layer of bits shaped like a chunk, one entity a chunk
    with any. A tile of air is open to the tile below it: a shaft, a
    chasm, the sky. Ground with no Air has a floor everywhere, as
    before; air just above something solid is no drop.
  - **Wings.** A body with two or more Wing parts flies. It may stop
    over air and fly straight up and down through it, and each step
    flown is twice the exertion of one walked, unless a `flap` setting
    says otherwise. Any other body walks.
  - **Falling.** A walker over air with open ground below falls a level
    a tick, whatever it was doing and however it got there, until it
    lands, waiting a `fall` setting each time, and leaves its way. It
    never steps onto air of its own accord.
  - **Finding the way** is the same for both gaits (D-87), from steps
    that differ: walk keeps an atlas for each gait it sees used. On
    wings a chunk has more gates: the middle of each patch of it from
    which it can fly down, and of each from which it can fly up. A
    flier goes straight up or down a column of air without searching.
- **Why:** The owner asked whether creatures with wings could find
  their way, and asked that walkers stepping or pushed into air fall.
- **Consequence:** A test sends a hundred and fifty fliers across
  sixteen levels of sky with islands of rock in it, and thirty walkers
  along the floor below, and every one arrives; another follows fliers
  across that sky charting each chunk once and searching only a few
  hundred regions and gates a plan. Falling does no harm yet, and
  nothing yet pushes a body. A fall moves a walker a level a tick and
  is drawn as a jump from level to level.

### D-89 Sight across levels

- **Date:** 2026-12-02
- **Decision:** A body sees up and down through the levels as well as
  across them. Sight is a line through the levels, within `sight`
  tiles every way, that neither rock nor anything solid stands on, and
  that goes from one level to the next only through a tile with no
  floor (D-88): a body sees down a shaft or a chasm, and up out of it,
  but not through a floor. A Recall now holds the level the thing was
  seen on, so a body that looks where it remembers a thing on another
  level, and does not find it, knows it is gone. A body reaches into a
  container only on its own level.
- **Why:** The owner asked that sight see across levels, after fliers
  and air came in.
- **Consequence:** Ground with no Air has a floor everywhere, so sight
  there keeps to one level, as before. The colony's minds still read
  only where a thing was across and down, not its level, which is
  enough while the cave has one.
- **Supersedes in part:** D-84 (sight kept to a body's own level).

### D-90 Anatomy: parts with health and energy, digestion and circulation

- **Date:** 2026-12-02
- **Decision:** A body is made of parts that grow from one another, and
  each part has its own health and, in a body that eats, its own
  energy.
  - **Anatomy.** A part may be attached to another part: a hand to a
    forearm, to an arm, to the chest, to the body. A dwarf, and the
    trader, have a chest with a neck, a head, a heart and a belly on
    it, hips under the belly, two arms ending in hands, two legs ending
    in feet, a mouth and two eyes on the head, and a stomach in the
    belly. Parts that do nothing but be there are a Limb of a kind; the
    Heart, Stomach and Foot are marked as what they do.
  - **Health and harm.** Each part has Health. Harm, a merged
    component, is what hurts it in a tick; a fall bruises the feet it
    lands on. A part with energy but none left starves a point every so
    often; one with energy to spare mends a point every so often,
    paying for it in energy. A part with no health is broken, and so is
    every part beyond it: a hand on a broken arm is no use.
  - **What parts do.** A broken hand grips nothing and takes nothing
    handed to it, a broken mouth eats and drinks nothing, a broken eye
    sees nothing. A body with feet walks while one works, limping at
    half pace on one, and not at all on none; one with no feet walks as
    ever. Wings that are broken do not fly.
  - **Digestion and circulation.** A mouth's bites go to the body's
    working stomach, or to the body if it has no stomach at all. A
    working stomach gives a little of what it holds to the blood, the
    body's own energy, each tick, and a working heart sends a little of
    the blood to every part each tick. Each part burns its own upkeep;
    the body's work is burnt from the blood. Energy still only moves,
    never made or lost (D-79). A dwarf's hunger counts what is in its
    stomach as eaten.
- **Why:** The owner asked whether a dwarf had a head, neck, chest,
  stomach and the rest, and how food reaches them, and then asked for
  each part to have health, injuries and energy, for digestion and
  circulation, and for a full anatomy.
- **Consequence:** A dwarf is now some twenty-five entities, its body, its
  parts and what shows its feelings. Through a long colony run every
  part stays whole. A meal now takes a while to reach the blood. Water
  and rest are still the whole body's. Nothing yet hurts a part but a
  fall or hunger, a broken head or heart does not yet end a life, and
  the colony does not yet show injuries.
- **Superseded in part by D-91:** a body with no stomach eats nothing.
- **Supersedes in part:** D-79 (bites straight into the body).

### D-91 No eating without a stomach, and fat

- **Date:** 2026-12-02
- **Decision:** Food is digested only by a stomach, and a body keeps
  what its blood can spare as fat.
  - **No stomach, no eating.** A mouth's bites go only to its body's
    working stomach; a body with none, or with its stomach broken, eats
    nothing. This replaces D-90's way for a body with no stomach to eat
    straight into its blood.
  - **Fat** is a part that holds energy for later. While a body's blood
    is three quarters full or more, a working heart lays down a little
    of it as fat each tick; when it falls below half, the fat gives a
    little back. Fat burns nothing of its own and takes no harm from
    running out. A dwarf has fat on its belly and both thighs.
- **Why:** The owner pointed out that a stomach is needed to digest, and
  asked whether some food could be kept as fat in the body.
- **Consequence:** A dwarf with fat goes longer before it is spent, and
  hunger still counts only its blood and stomach, so it eats before
  its fat is gone. Tests that need a dwarf with nothing to fall back on
  use one with its fat used up.
- **Supersedes in part:** D-90 (eating without a stomach).

### D-92 Talk: speaking, hearing, telling, asking, company and gossip

- **Date:** 2026-12-02
- **Decision:** Bodies speak and hear, and dwarves talk.
  - **Speaking** takes a working mouth with nothing in it. What is said
    is an Utterance: a speaker, a topic, what it is about, a place and a
    feeling. It is drawn in a bubble over the speaker for a little
    while: news, a cry for help, talk or gossip.
  - **Hearing** takes a working ear, two on every body. A new `hear`
    system lets every body with one hear what is said within `hearing`
    tiles of the speaker, every way, where neither rock, nor anything
    solid, nor a floor is in the way, as for sight (D-89). Each who
    hears keeps a Heard for a while; the speaker does not hear itself.
  - **Telling.** A dwarf with another in earshot tells where a mushroom
    or a coin lies that it saw itself, the latest it knows of, once.
    Perceive turns what a body is told into a memory marked with who
    told it, unless it has seen the thing as lately itself; a dwarf
    does not believe what it is told by one it thinks ill of. A told
    memory found wrong is forgotten, as a seen one is.
  - **Asking.** A spent dwarf cries for help, and a dwarf that heard it
    may go to feed it though it cannot see it.
  - **Company.** Each dwarf's want of company runs down alone, and a
    lonely dwarf seeks out the dwarf it thinks most warmly of, a new
    task, and talks with it beside it. Talk said or heard fills the
    want, warms a listener to the speaker and cheers it; loneliness is
    a hardship to the mood.
  - **Gossip.** Talking with a friend, a dwarf now and then says what it
    feels about another dwarf it feels strongly about. A listener who
    thinks well of the speaker moves a tenth of that feeling toward the
    other.
  - The new `talk` system decides what each dwarf says; `tasks` acts on
    what it heard.
- **Why:** The owner asked whether dwarves can talk, and then asked for
  all of it: hearing, telling, asking, chatting, gossip and company,
  and bubbles to show it.
- **Consequence:** In a colony run, dwarves learn where things are by
  hearsay, seek company and are heard. A voice carries farther than a
  dwarf sees, so a cry can bring help from beyond sight. Talk is in
  kinds, not words: there is no log of what was said yet, for want of a
  place to show text.

### D-93 Character sheets: click a character to see what it is

- **Date:** 2026-12-02
- **Decision:** A player clicks a character to open its sheet, a panel
  at the right of the screen, kept up to date as the world runs.
  - **An overlay.** The renderer draws boxes and text over the world in
    screen pixels, in a small five-by-seven font of its own, so every
    game, on the desktop and on the web, can show text.
  - **Picking.** A press and release that hardly moves is a click. A
    click picks the first entity on that tile of the level shown with a
    component the game's sheet names; elsewhere it picks nothing.
    Escape puts a sheet away, and quits only when none is open. A gold
    frame marks what is picked.
  - **The sheet is data.** A game's appearance may list, under
    `inspect`, what can be picked, how things are named, and the sheet's
    sections: lines of the character's own fields; its parts, or only
    those hurt; what its parts hold and what is inside that; and the
    entities that name it in a field, newest first, as feelings for
    others, what it heard and what it said. A field shows its number, a
    word for it, or the name of the entity it names. The shell reads the
    world by those names alone and knows nothing of dwarves.
  - **Names.** Dwarves and the trader have a Name, an index into names
    the colony's appearance lists: Dorna, Brakk, Helvi, Torgun, Masa and
    Odelia.
- **Why:** The owner wants players to be able to look at their
  characters in the game: their vitals, health, relations, what they
  carry, what they are doing, and their talk.
- **Consequence:** Any game can have sheets by writing them into its
  appearance. Sheets are read anew each frame, which is cheap for a
  colony and would want care for one entity among millions. The panel
  covers part of the world, and a sheet longer than the screen is cut
  off. There is no log of past talk beyond what is still heard or
  lingering.
- **Superseded in part by D-94:** the sheet is a gui panel that fits
  the screen, scrolls and closes with its own box.

### D-94 A gui that fits any screen

- **Date:** 2026-12-02
- **Decision:** Panels are laid out by a new crate, `gui`, so that none
  of them is ever out of reach, whatever the size of the screen.
  - **Size.** Text is drawn one step larger for every 360 pixels of the
    screen's shorter side, up to four times, so it reads alike on a
    phone and a large monitor.
  - **Place.** On a screen wider than tall a panel stands at the right,
    at most half the width and no taller than the screen; on one taller
    than wide it lies along the bottom, the full width and at most half
    the height. It is always kept within the screen.
  - **Text** wraps to the panel's width, at spaces where it can and
    within a word where it must, and what is set in stays set in. What
    does not fit scrolls, with a bar to show where; titles too long
    end in an ellipsis. On a screen too small for one character, no
    text is drawn rather than text off the screen.
  - **Input.** The wheel or a drag over a panel scrolls it, as a finger
    would on a touch screen; its `x` box closes it; and whatever is
    over a panel is the panel's, not the world's.
  - **Pure.** The crate depends on nothing: it turns a panel and a
    screen size into boxes and text in pixels, which the shell draws
    with the renderer's overlay (D-93). The character sheet is its
    first panel.
- **Why:** The owner asked for a gui framework that works for various
  screen sizes, so that nothing is out of reach or past the edge of the
  screen.
- **Consequence:** A test lays panels long and short out on screens from
  a phone's to a large monitor's, and one pixel square, and finds
  nothing past the edge. The sheet on a phone covers the lower half of
  the screen. Panels are laid out after they are drawn, so input over a
  panel answers to where it was last drawn.
- **Supersedes in part:** D-93 (a panel at the right, as wide as its
  longest line).

### D-95 Death, water in every part, accidents and shoves; attention

- **Date:** 2026-12-02
- **Decision:** What a body is made of now matters to the end.
  - **Death.** A part may be Vital, as a head and a heart are. A body
    whose vital part is broken is dead, for good: none of it mends
    again, so the energy and health systems agree on that, and it
    neither perceives, hears, speaks, decides, walks nor flies, though
    it falls. Starving parts lose health, so hunger and thirst can kill
    in the end. A dwarf that sees one dead grieves, twice as much for a
    friend, and nobody feeds the dead.
  - **Water in every part.** Each part holds water as it holds energy,
    sweats a little of it now and then, and is sent more from the blood
    by a working heart. A part with no energy or no water left starves.
  - **Rest stays the body's.** Sleep is the head's, and a tired limb is
    not yet anything a game asks about, so rest is not kept part by
    part.
  - **Accidents.** Now and then a digging dwarf's pick slips and cuts
    the hand it digs with; it mends.
  - **Shoves.** A Shove, merged from all that push a body, moves it a
    tile that way in walk, if the tile is open, air too, so a shove can
    send a body falling. A miserable dwarf now and then shoves one
    beside it that is living and no friend of its, which thinks the
    worse of it.
  - **Attention.** Perceive files things by areas as wide as sight, and
    with the setting `every` a body looks round once every so many
    ticks, each in its turn, keeping what it knew between; the colony
    looks every fourth tick.
- **Why:** The owner asked for the half-finished parts of the body
  (death, injuries beyond falls and hunger, pushing, water and rest by
  part) to be finished, and for the engine to cope with a crowd.
- **Consequence:** Tests break a dwarf's heart and watch it lie still,
  silent, and the others grieve; watch a miserable dwarf lash out and
  be thought the worse of; watch a shove send a body into a chasm; and
  over a long run see a hand cut and nothing broken. A crowd that sees
  everything still costs perceive the square of its size: a stress run
  of 200 dwarves in the one cavern is where it shows first.
- **Superseded in part by D-97:** perceive's setting `every` is now
  `turns`.

## Decided 2026-12-03

The owner asked for the improvements an architecture review proposed
for a large, very detailed colony, but not for less detail where the
camera does not look: nothing the camera does may change what is
simulated.

### D-96 A tick keeps only what it changes, to take it back

- **Date:** 2026-12-03
- **Decision:** A world with conserved quantities (D-79) no longer
  copies itself whole each tick in case the tick must be refused. The
  tick keeps the storage it replaces, which it moves rather than copies,
  and before applying commands copies only the entities and the
  components those commands touch. A refused tick puts these back, and
  the world is exactly as it was.
- **Why:** The cost of the copy grew with the world, read-only tiles
  and all, not with what the tick did.
- **Consequence:** A world a refused tick was taken back on keeps its
  lineage (D-86), and with it what kernels kept while the tick ran;
  they check what they keep before using it, as they always had to.
- **Supersedes in part:** D-86, where a refused tick left a world of a
  new lineage.

### D-97 Systems that run every so many ticks, and split only when they can

- **Date:** 2026-12-03
- **Decision:**
  - **Rates.** A system's settings may name `every`, the ticks between
    its runs, and `phase`, the tick of each period it runs at. On other
    ticks the engine neither copies its columns nor runs it: what it
    writes keeps its values, and a merged component none of whose
    writers ran holds the values that change nothing (D-71). Only the
    tick decides, never the camera or anything else about how the world
    is shown. The colony's mushrooms sprout every hundred ticks this way.
  - **Splitting.** A system says in its descriptor whether its CPU
    kernel may be split across threads, each run given part of its
    written columns. Only one whose every value depends on nothing but
    the frozen world and its own entry, and which sends no commands,
    may: the gates and segments, place, and the ants' lure and fade.
    Perceive's own `every`, a body looking round in turn while the
    system runs every tick, is now `turns`.
- **Why:** Most of a colony's slow processes need not run every tick,
  and a system with nothing to do still copied every column it writes.
  The engine split any system whose columns shared their slots once a
  column had thousands of values; a system that reads its own column
  to decide, or moves amounts between entities, then came out
  differently by the number of threads, so a big colony would have
  ended differently on different machines.
- **Consequence:** The ABI is version 8. A test runs every game in many
  small chunks and in one, and they must agree.
- **Supersedes in part:** D-17, where every system could be split, and
  D-95, whose `every` is now `turns`.

### D-98 Systems declare their columns by name

- **Date:** 2026-12-03
- **Decision:** A system declares what it reads and writes once, with
  the `reads!` and `writes!` macros, as structs with a field per
  component. The descriptor's lists, the kernel's columns and the ids
  its commands name components by all come from that one declaration,
  and a name that is not declared fails the build.
- **Why:** Kernels took columns by position, `read(8)` being Air only
  because Air was ninth in a list kept in another file; a slip in
  either order compiled and quietly did the wrong thing, more likely
  the more columns a system has.

### D-99 Frames, and what a plugin's systems share

- **Date:** 2026-12-03
- **Decision:** A kernel knows its frame: a number for this run of the
  tick, the same for every system in it and never for another run, not
  even of the same tick. `Shared` keeps what the first system of a
  plugin to ask builds from the frozen world under that frame, for the
  others. The links between things and what they hang from, the ground
  as the senses take it, and places, every thing filed by area where
  what it hangs from stands, are each built once a frame; perceive asks
  places what is round a body, and hear who stands near a speaker.
- **Why:** A dozen systems built the same links every tick, two the
  same ground, and hear tried every listener against every utterance.
- **Consequence:** What is shared must be a pure function of the
  columns it is built from, so that a system computes the same whether
  it built it or was handed it. The frame crosses the plugin boundary.

### D-100 The colony's mind decides; others do

- **Date:** 2026-12-03
- **Decision:** `tasks` only decides: each dwarf's task and destination,
  and what its hands, mouth and body are asked to do. `dig` digs for a
  dwarf `tasks` left mining at its rock, keeping its count in a Toil of
  its own, turns up coins and mushrooms, and keeps the colony's counts.
  `feel` moves moods and regards by what each dwarf saw, heard, was
  given and did, and has the miserable shove. They act on the decision
  a tick later, and `tasks` decides on the mood and regard `feel` left.
- **Why:** `tasks` was the whole mind in one loop, writing fourteen
  components; every new detail of a dwarf's life had to be woven into
  it.
- **Supersedes in part:** D-70, where the colony's decisions were one
  system.

### D-101 Minds that hold only so much

- **Date:** 2026-12-03
- **Decision:**
  - **Memories.** Perceive holds a body to `memories` memories, if set:
    past that it forgets those it saw longest ago, never what it saw at
    its last look, of its own things nor of what is inside them. The
    colony sets no limit: with forty, or two hundred, its dwarves forgot
    where mushrooms grew among the coins they saw, bought meals instead,
    spent every coin into the till and starved by a full larder in ten
    minutes, from every seed tried.
  - **Regards.** Every `fade` ticks a regard cools or warms a point back
    toward nothing, and is forgotten when it gets there; a dwarf holding
    more than `regards` forgets the weakest.
  - **Hearsay.** Knowing nothing it saw itself, a dwarf passes on the
    latest thing it was told of, a tile off as like as not, so news
    travels and loses its detail on the way.
- **Why:** Memories and regards grew with the world, regards with the
  square of the colony, and news went one dwarf further and stopped.
- **Consequence:** What a mind forgets must depend on what it needs,
  which perceive, shared by every game, does not know; until a game can
  say so, a limit is for worlds too large to remember whole.
- **Superseded in part by D-105:** the limit counts only memories a
  body may forget, and it forgets the least vivid first; the colony
  holds forty.

### D-102 Notes, and a chronicle

- **Date:** 2026-12-03
- **Decision:** A Note records what happened to a body: of what kind,
  with whom or what, when and how much. Health notes harm and death,
  walk a fall, dig a cut hand, a mined tile and gold struck, feel a
  shove and, once while they go on, grief, a loss and being fed. A
  chronicle system forgets notes after `keep` ticks and past the `most`
  newest of each body, and need not run every tick. A dwarf's sheet
  shows its story, newest first. Notes live in the world, so a save
  keeps a character's story; nothing decides from them.
- **Why:** A sheet showed what a character is, never why; in a game of
  consequences, the chain of them is the story.
- **Consequence:** Forgetting notes frees their slots for entities
  spawned later, which changes the course a colony takes.

### D-103 The colony's balance in its composition

- **Date:** 2026-12-03
- **Decision:** What digging is like, how much each event moves a mood
  or a regard, how often the miserable lash out, and what weighs in a
  choice are settings of `dig`, `feel` and `tasks`, each defaulting to
  the constant of its name, and the colony's composition lists them
  all. A test runs five minutes of the colony from four seeds and checks
  how it fares: nobody dies, runs dry or lies spent at two looks
  running, coins are kept and spent, moods are not all at the bottom.
- **Why:** Balancing a game of many interacting details means changing
  numbers often; a rebuild for each was too slow, and one run from one
  seed said little of how the colony fares.
- **Consequence:** Runs of ten minutes from eight seeds found the
  memory limit of D-101 starving the colony, which one run of three
  minutes from one seed had not. They also show the colony's money
  flowing one way: the trader never spends what is paid into its till,
  so the colony lives on mushrooms once its ore is dug.

### D-104 The ABI's layout, frozen

- **Date:** 2026-12-03
- **Decision:** At version 8 the plugin ABI carries what a large game
  needs, and its layout is frozen: a test checks the size, alignment
  and field offsets of every type that crosses the boundary, on 64-bit
  targets, against `packages/plugin/abi/layout.txt`. A field may only
  be added at the end of a type, with `ABI_VERSION` raised and
  `layout.txt` grown to match.
- **Why:** The ABI changed six times in two days, each change breaking
  every plugin built before it.

### D-105 What a mind forgets

- **Date:** 2026-12-03
- **Decision:**
  - **Vivid.** A memory may carry a Vivid, written by the game: how
    vividly it is held, what was felt when it was formed, and when.
    Perceive only reads it: past its most, a body forgets the least
    vivid first, and among equals what it saw longest ago. A memory
    without one weighs nothing, so a game that writes none forgets as
    before.
  - **What counts.** The limit counts only memories a body may forget.
    Its own things, what is inside them and what it saw at its last
    look, it holds besides.
  - **Heed.** The colony's `heed` writes Vivid every four ticks. A
    memory of food weighs `food` always, and as much more as its owner
    is hungry, as `tasks` weighs hunger. A new memory is felt as
    strongly as its owner's mood is far from nothing, in either
    direction, by `stirred`. That feeling fades a point every `fade`
    ticks. Food weighs more than anything can be felt, so what was felt
    orders only the rest: a coin seen gladly is kept longer than one
    seen in an even mood, which weighs nothing and goes first. The
    colony holds forty memories.
- **Why:** The memory limit of D-101 starved the colony from every
  seed: its dwarves forgot where mushrooms grew. What to forget depends
  on what matters, which only a game knows; what is felt strongly and
  what is needed are kept longer. The limit also counted the coins in a
  dwarf's own purse and everything in sight. A dwarf held up to a
  hundred such, so as soon as those reached forty, every other memory
  went, however vivid.
- **Consequence:** Ten minutes of the colony from each of eight seeds,
  with forty memories, fare well: nobody dies, runs dry or lies spent.
  With the limit counting only what may be forgotten but no `heed`,
  every seed went badly and seven saw dwarves die; with `food` below
  what a content dwarf feels, one seed of eight still went dry and
  spent.

### D-106 Stacks of like things

- **Date:** 2026-12-03
- **Decision:**
  - **Stack.** A thing may be a Stack: `count` like things of a `kind`
    a game numbers. One thing alone is a stack of one; merging single
    things into a stack and stacks into a bigger one is the same act,
    and so is splitting. The kind is data, not a component of the
    game's own, so the shared systems handle any game's stacks without
    knowing what they are. Only things with nothing of their own to
    tell one from another stack: coins do; mushrooms and meals, each
    with its energy, do not.
  - **Moving part of one.** A Grip says how many of a stack to move,
    all at 0. `grasp` moves the stack itself when all of it goes; when
    part does, the part is a new stack where it went, and the rest,
    which others may remember, stays. The Deed keeps how many moved and
    of which kind, since the stack moved may be merged away by the time
    a mind reads it: a dwarf's coins paid into the till once went
    uncounted that way, and it paid twice.
  - **Settling.** In the same run `grasp` merges the stacks of a kind
    in one place, a container, a hand, a mouth or a tile, with the parts
    hands moved there this tick, into the one in the lowest slot, and
    forgets the others; parts that went where none of their kind lies
    become one new stack. So a place holds one stack of each kind; two
    hands putting coins on one bare tile make one stack, not two spawns
    alike enough to be taken for one (D-10); and a stack another system
    spawns among others is merged too. A full container still takes a
    stack that joins one of its kind.
  - **In the colony** a purse holds one stack of coins, whose count the
    dwarf knows by touch; mined ore drops one stack of six; a dwarf
    gathers a stack at once and pays what it owes at once. The Coin
    component is gone: a coin is a Stack of the colony's kind 0, which
    its appearance draws and names. A sheet counts a stack as many
    things when the appearance's `count` names where its number is.
- **Why:** A dwarf remembered every coin it saw, one memory each,
  where what matters is where a pile is. The engine applies all of a
  tick's writes, spawns and despawns together (D-10), so a split or a
  merge is never seen half done. Stack has one writer, `grasp`, which
  works out every hand's moves and every merge in one run, so no two
  changes to a stack can overwrite each other.
- **Consequence:** Fewer things and fewer memories: ten coins in a
  purse are one. Paying for a meal takes two acts, not two a coin.
  When stacks merge, memories of the ones forgotten are gone, and a
  dwarf learns of the merged stack when it next looks. A separate
  system to merge stacks was not possible, a component having one
  writer; it is `grasp`'s last step.

### D-107 Weight, grip and carry

- **Date:** 2026-12-03
- **Decision:**
  - **Weight.** A thing may have a Weight: what it weighs, or one of a
    Stack's things weighs, in a unit the game picks; the colony's is the
    gram. What a thing bears is its weight and that of everything inside
    it, however deep. A thing without one weighs nothing.
  - **Grip.** A Hand grips a thing weighing at most its `grip`, with all
    inside it: a purse is held by its strap, so a full one may be too
    heavy for the hand holding it. At 0 a hand grips anything.
  - **Carry.** A body bears at most the Brawn of its parts that work
    (D-90), together, of all its hands and mouths hold. It is worked out
    from the parts each time it is asked, not kept: a broken thigh lends
    nothing until it mends. A body none of whose parts has brawn carries
    anything.
  - **Hard limits.** `grasp` moves a thing only where no hand would
    then grip, nor body bear, more than it can, besides what each bears
    already and what hands before it put there this tick; of a stack, as
    many go as can, and the rest stays where it was. Moving a thing
    within one body, from a hand into a purse it holds, weighs on that
    body no more than before.
  - **In the colony** a coin weighs 10, a mushroom 150, a meal 500, a
    purse 100, a pick 2,500 and the till's key 20; a hand grips 4,000;
    chest and hips lend 4,000 each, a thigh 2,000, a shin, an upper arm
    and a forearm 500 each, so a whole dwarf carries 16,000. A dwarf
    gathers coins only while the hand keeping its purse can grip one
    more and, to take more up, its body can bear one more; full, it
    leaves the rest and mines on.
- **Why:** The owner asked for things too heavy for a hand or a body:
  a hand has a grip of its own, and a body's strength comes from its
  parts.
- **Consequence:** With these numbers nothing changes in a colony until
  a dwarf has about 390 coins in its purse, or is hurt. Load does not
  slow walking yet, nor does hunger or tiredness weaken a body.
- **Superseded in part by D-109:** a thing weighs what its kind does in
  the catalogue; there is no Weight on each thing.

### D-108 Hunger and tiredness weaken

- **Date:** 2026-12-03
- **Decision:** What a body can carry (D-107) falls as it hungers and
  tires. Each part lends its Brawn by how full of energy it is (D-90):
  all of it when full, half when empty. The body's whole carry is then
  scaled by how rested it is (D-80): all of it when fully rested, half
  when it has no rest left. A part both empty and in an exhausted body
  lends a quarter. A part without Energy, or a body without Rest, is as
  strong as can be, so the trader and other games are unchanged. The
  four columns carry reads travel together as `Strength`, which `grasp`
  and the colony's `tasks` both pass to the one shared `carry`.
- **Why:** The owner asked for hunger and tiredness to weaken a body. A
  weak dwarf already digs and walks at half pace (D-79); the same half
  keeps the weakest dwarf from carrying nothing at all.
- **Consequence:** It is a hard limit on moving things, not on holding
  them: a body that weakens while carrying more than it now could keeps
  what it holds, and can take up no more. With the colony's numbers a
  starving, exhausted dwarf carries 4,000 grams, more than its pick and
  a purse of a hundred coins together.
- **Superseded in part by D-115:** hunger and tiredness each take a
  quarter of a part's brawn at most, so the weakest dwarf carries half
  its strength, eight kilograms: its purse, which its grip allows up to
  four kilograms, its pick, pack and skin weigh some seven, and at a
  quarter it could not take up food.

### D-109 A catalogue of things

- **Date:** 2026-12-03
- **Decision:**
  - **Kinds are entities.** Each kind of thing is an entity in the
    world with a Kind: its number, what one weighs and whether they
    stack. What a kind does besides is another component on the same
    entity: in the colony, Edible (the energy a new one holds and how
    fast it grows) and Digs (how fast a pick of it mines). Plugins read
    the catalogue as they read any column; it needs no file of their
    own.
  - **Every thing is a Stack** of its kind, one alone a stack of one.
    Its weight and whether it stacks come from its kind, so the Weight
    on each thing is gone, and `grasp` splits and merges only kinds that
    stack: two purses lying together stay two.
  - **The colony names few kinds.** Its minds ask what a kind does,
    whether it is food or digs, and name a kind by number only where
    they must tell it from others: coins, purses, meals and mushrooms.
    The Coin, Purse, Pick, Meal and Key components are gone. Spawned
    mushrooms and meals take their energy and growth from their kind.
  - **The catalogue's source** is one table in `scripts/worlds.py`,
    which writes the kinds' entities into the world; the appearance
    draws and names things by kind number, and a test checks the two
    agree.
- **Why:** The owner asked for many more things. With a component for
  each, a new thing meant a schema, world entries, appearance rules and
  code wherever it mattered; now it is a row in the table and a tile,
  and code only for what a thing does that nothing did before.
- **Consequence:** A kind's number is fixed once things of it exist in
  a saved world. Food in the shared `energy` system is still whatever a
  mouth holds; the shared Food component remains for the snake.

### D-110 Materials from mining

- **Date:** 2026-12-03
- **Decision:** A mined tile of ore leaves a lump of ore beside its
  coins, and one mined tile of rock in `stone_odds` (4) leaves a stone,
  both kinds in the catalogue that stack: a stone weighs 2,000 grams, a
  lump of ore 2,500. Nothing uses them yet.
- **Why:** The owner asked for materials from mining, as groundwork for
  building and crafting. Ore still turns into coins as before, so the
  colony's money and balance are unchanged.
- **Consequence:** Piles of stone and ore lie about the cave, and the
  dwarves remember them like any other thing, least vividly (D-105).

### D-111 Worn things

- **Date:** 2026-12-03
- **Decision:** A thing may be attached to a body as worn, a fifth way
  of hanging from something: borne by the body itself, on no hand. A
  body bears what it wears, with all inside it (D-107), and knows by
  touch what it wears and what is inside (D-78). A worn container opens
  to any hand within reach, as a held purse does (D-77); nothing yet
  puts a thing on or takes it off. One shared question answers what
  hangs from what: the hand that grips a thing and the body that bears
  it, through any containers between.
- **Why:** The dwarves' two hands hold a purse and a pick; a waterskin
  needed somewhere else to go.
- **Consequence:** Each dwarf wears a backpack with room for six
  things, which holds its waterskin.

### D-112 Waterskins

- **Date:** 2026-12-03
- **Decision:**
  - **In the water system** a source is beside a drinker if what the
    source hangs from is, so a skin a body carries is always beside it;
    and a vessel, a thing with no parts, asked to Drink from a source
    beside it fills by a sip a tick, with no mouth.
  - **In the colony** a dwarf sips from its skin while its own water is
    below three quarters and the skin holds some, wherever it is; at the
    pool, the skin fills while the dwarf drinks. A dwarf's thirst counts
    the water it carries: body and skin together, so with a full skin it
    needs no pool, and with an empty one it goes before it runs low.
- **Why:** The owner asked for drink to carry. Counting only the body,
  a dwarf sipped its skin dry, wandered far, and came back to the pool
  lower than ever.
- **Consequence:** Fixing a stuck dwarf found on the way: a dwarf
  choosing to mine with no destination set took the cave's corner,
  which is rock, for its own, and never looked for rock to mine. It
  went unseen because thirst sent it to the pool first; with a skin, it
  stood still. With the dwarves' days so changed, ten minutes from each
  of eight seeds found two more, both fixed: a coin paid over a meal's
  price was left as credit once the meal was handed over, so the dwarf,
  never done paying, held out its hand for free meals and then stood at
  the empty stall until it died of thirst, where now a sale settles in
  full and the trader keeps the coin, and coins put in the till once
  the price is settled pay for nothing; and a dwarf walked forever toward
  a mushroom it was told of a tile off, off the cave's edge, where now it
  heeds only food on open floor. Water in a skin weighs nothing.

### D-113 Food that rots

- **Date:** 2026-12-03
- **Decision:** A kind may Rot, every so many ticks. The shared
  `energy` system has a picked thing of it, held or put away, give a
  point of its energy back to the earth when due, and is gone when it
  has none left; lying where it grew, it does not rot. Mushrooms rot a
  point every ten ticks, so one carried keeps about two minutes; meals
  keep.
- **Why:** The owner asked for food that keeps, which means nothing
  unless some food does not.
- **Consequence:** Energy stays conserved: rot goes to the earth, where
  growing things draw it back. Nothing makes food keep yet, by drying
  or cooking.

### D-114 Better picks

- **Date:** 2026-12-03
- **Decision:** A kind that Digs has a speed: a plain pick 100, a steel
  pick 150. `dig` counts a tile's digging in hundredths of a tick's
  digging with a plain pick and adds the speed of the pick in the
  miner's hand each tick, halved for a weak dwarf as before; a tile
  takes `dig` ticks with a plain pick. The colony's first, diligent
  dwarf starts with a steel pick.
- **Why:** The owner asked for tools that change what a dwarf can do or
  how well.
- **Consequence:** Nothing makes or sells a steel pick yet; a lantern
  waits on light.

### D-115 Crafting

- **Date:** 2026-12-03
- **Decision:**
  - **Recipes are data**, entities in the world like the catalogue's
    kinds (D-109): each names the workshop it is made at, the kind it
    takes and how many, the kind it makes, the ticks of work, and
    whether the crafter keeps the product or the workshop stores it. Its
    source is a table in `scripts/worlds.py`. The colony has three: at
    the forge 2 ore make a steel bar, at the anvil 2 bars make a steel
    pick, at the mason's bench a stone makes a stone block. Steel bars
    weigh 1,000 grams and stack; stone blocks 1,800 and stack.
  - **Workshops** are solid places on the cave's west wall, each a
    container: its store.
  - **Gathering.** A recipe is worth its work if it makes a pick faster
    than the dwarf's own, a thing its workshop stores fewer than twenty
    of, or what such a recipe takes. What a worthwhile recipe takes a
    mining dwarf gathers from beside it into its pack, as it gathers
    coins into its purse, while the pack has room and its body can bear
    one more.
  - **Crafting** is a seventh task. A dwarf with the makings of a
    worthwhile recipe in its pack would rather craft than mine; at the
    workshop it works, and the `craft` system, after the recipe's ticks,
    takes the makings from the stack in its pack, by forgetting it and
    making what is left anew, since only `grasp` writes a Stack, and
    puts the product in its pack or the workshop's store.
  - **Room to spare.** A dwarf gathers only while it keeps three
    kilograms' room, a pick's worth, and only as many as keep it; one
    weakened (D-108) below that unloads what it gathered from its pack
    onto the ground, a stack at a time, before anything but eating,
    which it can always do, as from its own pack to its hand weighs on
    it no more. Without it, a dwarf that loaded its pack while strong
    could not, weakened, take up its pick or food, and starved beside a
    mushroom. It gathers coins, too, only with that room to spare.
  - **Tools are owned.** A dwarf's tool is on its Dwarf: the pick it
    mines with. It mines with the fastest of its tool, what it owns and
    what it carries, and a better one it carries, one it has made,
    becomes its tool; `heed` holds the memory of its tool as vivid as
    can be, so it never forgets where it put it down.
- **Why:** The owner asked for crafting with stone and ore, in steps:
  steel bars, then tools; and stone blocks, a material for building
  later.
- **Consequence:** Ten minutes of the colony, from the start, sees every
  dwarf with a steel pick, four forged; the plain picks they put down
  lie where they left them. Without the tool, a dwarf that put a pick it
  had made down to gather coins went back to the pick it owned, and the
  colony forged thirteen. `dig` digs nothing with no pick in hand, as
  for a tick after a dwarf puts its pick down to gather, where it dug at
  a plain pick's pace. With steel picks the colony mines its cave out,
  but for the border, in some six minutes, and then has nothing to
  mine. A weakened dwarf could not take up food at all under D-108's
  quarter, so weakness is now half at most. Nothing builds with stone
  blocks yet, and nothing uses a spare pick.

### D-116 Levels: channelling and stairs

- **Date:** 2026-12-03
- **Decision:**
  - **The world** has a level of rock above the cave and one below, each
    with veins of ore, every chunk with an Air layer, all floor to begin
    with (D-84, D-88).
  - **Acts.** A mining dwarf has an act and the tile it works. It digs
    rock on any level; channels a floor, standing beside it, which opens
    the tile to the level below and digs out the rock there; channels a
    roof, standing on a stool on the tile, which digs out the rock above
    and opens its floor; and builds a stair where a tile was opened, of
    two stone blocks from its pack, which floors the tile again and joins
    it to the level below. `dig` does all four; it writes Air, and makes
    Stairs.
  - **Minds plan in levels.** `tasks` keeps each level's ground: where a
    dwarf can stand, its rock, ore and air. A dwarf mines on its own
    level, heeds things lying loose there, fetches its own things from
    any, and goes to the pool, beds, stall and workshops on the first
    level, a climb costing ten tiles' worth a level. A destination says
    its level, and a dwarf has arrived only on it.
  - **Opening the way.** A miner with no rock it can reach takes a stair
    to a level with rock it can reach from the stair's foot. With none,
    the first dwarf that lives opens a way: down first, while there is
    rock below, then up, from the first level. It fetches the stone
    blocks it needs from the mason's store; going up it has a stool made
    of two more at the mason's bench, sets it down where it will stand,
    and stands on it to channel the roof. A stool is a kind in the
    catalogue, as heavy as three kilograms.
  - **Things keep their level.** `grasp` puts a thing down on its body's
    level and reaches only on its own (D-89); `dig` leaves what turns up
    on the level it was dug from.
- **Why:** The owner asked for dwarves that channel floors and roofs and
  build stairs, and cross between levels. Dwarves deciding for
  themselves fits a colony without player orders, and gives them work
  once their level is mined out.
- **Consequence:** From the start the colony mines its cave out in some
  four and a half minutes, opens a stair down and mines the level below,
  coming up for water, food and sleep, and, that level mined out after
  some twenty-three minutes, makes a stool and opens a stair up. Before
  this, `grasp` put a thing down on the first level wherever its body
  was, and a pick a dwarf put down below was lost to it. Talk and feeling
  still judge distance as if on one level; a stool set down to channel
  a roof stays where it was set.

### D-117 The minds' rules and habits as data

- **Decision:** What a dwarf weighs, and what its working hand does,
  are data the colony's world holds, not code in `tasks`:
  - **A vocabulary.** `data/minds/vocabulary.ron` lists the words a mind
    is written in: tasks, sets of places, what a dwarf senses of itself
    and of a place, settings, what a hand holds, acts, objects and the
    operations of expressions. The colony's build turns it into
    constants; `scripts/worlds.py` reads the same file, so the two
    cannot disagree.
  - **Rules.** `data/minds/minds.ron` gives each rule a task, a set of
    places, and expressions for when it holds, what it scores and what
    it pays, as infix text (`hunger - price * thrift - away - climb`).
    `scripts/worlds.py` compiles them into Rule entities and their
    expressions into Op entities, steps for a stack machine, appended
    last in the world. `tasks` senses, and lists the places of each set;
    each rule's task at each place where it holds is a choice, and the
    choosing is as before (D-81): most wanted, inertia for what it does,
    of equals the earlier rule's.
  - **Habits.** The worker hand's chain is a list of habits, each with
    a condition and branches by what the hand holds, an act, an object
    and a count: Habit and Branch entities. The first habit that holds
    is followed; with no branch of it fitting, the hand rests. The other
    hand, the opener's planning, drinking and lying down stay in code.
  - **Why, on the sheet.** Each dwarf has a Thought: the rule it chose
    and the two rules after it that offer most, each by its best score,
    and the habit its hand follows. The sheet shows them under Doing, as
    Chose, Over and Habit, named as `minds.ron` names them.
- **Why:** The owner asked how the rules of the colony are encoded and
  whether there was a policy language; there was none, every rule was
  Rust in `tasks`. Rules as data can be read, changed and balanced
  without touching code, and a mind that can say which rule won, and
  over what, is easier to tune.
- **Consequence:** The colony behaves exactly as before: a trace of
  every dwarf's task, place, act and grips every thirty ticks over ten
  minutes of two seeds is the same, but for the slots of things spawned
  later, shifted by the new entities. What a dwarf can sense, and the
  sets of places, are still fixed by code; a new sensor is a word in the
  vocabulary and a line in `tasks`.

### D-118 Senses and every part's habits as data

- **Decision:** Two of D-117's limits lifted:
  - **Senses.** `tasks` senses only what it must read from the world:
    drives, mood, water, room to carry, what lies where, how far the
    purse is from the pick. What a dwarf makes of it is a list of senses
    in `minds.ron`, each an expression over the sensors and the senses
    before it: a drive bent by mood (`work_drive * mood_scale / 1000`),
    whether it eats or can feed another, is paying, is burdened, is low
    on water, what it still owes. The world holds them as Sense
    entities, numbered after the vocabulary's sensors. They are made
    before a dwarf weighs its rules and again before its habits, when
    it knows where it got to. Expressions work in 64-bit numbers, so a
    square of thousandths fits, and give the nearest 32-bit value.
  - **Every part's habits.** A habit names the part it drives: the
    working hand, the hand that keeps the purse, the mouth, the
    waterskin or the body. Each follows the first of its own habits that
    holds. Keeping the purse, drinking at the pool, sipping from the
    skin, filling it and lying down in bed are habits now, with the acts
    `drink` and `lie`; `mind::bent` is gone, the data's `mood_scale` in
    its place.
- **Why:** The owner asked for D-117's limits to be addressed, these two
  first.
- **Consequence:** The colony behaves exactly as before: a trace of every
  dwarf's task, place, act, grips, drinking and lying down every thirty
  ticks over ten minutes of two seeds is the same, but for the slots of
  things spawned later, shifted by the new entities. Some senses stay
  in code, because other code needs them too: a need's urgency, which
  `feel` turns into mood, and whether a dwarf is one-handed, buying,
  or far from its purse or pick, which `tasks` plans its walks by. The
  opener's planning stays in code (D-117).

### D-119 The colony tested in scenes, each played twice

- **Decision:** A test of what dwarves do plays a scene: a small world of
  its own, made by `scripts/worlds.py` from a spec in `scripts/scenes`
  (a map drawn into solid rock, in the colony's letters, and what it
  says of each dwarf's needs, temper, coins, pick and waterskin) into
  `packages/games/colony/data/scenes`. The real colony's world is made
  by the same code, so a scene's dwarves, things and minds are the
  colony's. Each test plays its scene twice: as it is, and with one
  field of one entity changed, so that what changes between the two is
  what that one thing does (a hungry dwarf with the price in its purse
  buys a meal; a coin short, it eats a mushroom). The colony's unit
  tests each check one behaviour, with only what it needs.
- **Why:** The owner asked for tests reduced to their key parts, each
  scenario with an A/B pair. Tests on the whole colony ran it for
  minutes and checked several things at once, so a failure said little
  about its cause.
- **Consequence:** Scene tests run in a fraction of a second each. The
  tests that are about the whole colony stay on its world: that it fares
  well from several seeds, that what systems keep between ticks changes
  nothing, and that the catalogue and the appearance agree. A small
  scene showed a bug the whole colony hid: a miner that lost its pick
  took the rock it was mining, beside where it lost it, for a spot it was
  searching, and stood by it; now only an open tile is one.
- **Later:** The test that the colony fares well from several seeds
  plays 72,000 ticks, two minutes of a test run that otherwise takes
  seconds. It is ignored by a plain `cargo test`, for a quick loop, and
  `cargo xtask check` runs it with `--include-ignored`, though not under
  coverage, which it adds nothing to; its seeds run side by side, in
  about 35 seconds.

## Decided 2026-12-04

### D-120 Kitchen and brewery: food that keeps, and ale

- **Decision:**
  - **Two workshops** on the cave's west wall: a hearth roasts a
    mushroom into a roast, which keeps; a still brews one into an ale.
    Each stores what it makes, the hearth up to six, the still up to
    four: a recipe now says the most of what it stores worth making
    (the mason's twenty blocks, as before).
  - **Food made keeps its energy.** What `craft` makes of food holds the
    energy of what it took and grows to its own from the earth (a roast
    to 1,200, an ale to 800), so energy is kept (D-79). Since `energy`
    may move a thing's energy in the same tick, a dwarf finishes with
    food only once it is settled: full, or not growing, and not due to
    rot.
  - **Eating from a store** is free: a hungry dwarf weighs each thing of
    food in a workshop's store as it does a mushroom, goes there, takes
    the one it came for, or any food there, and eats it.
  - **Ale cheers.** A kind may Cheer: put in a dwarf's own mouth, it
    lifts the mood by its amount, as a meal does (ale 300, a roast 60).
    A dwarf wants an ale the gloomier it is: `cheer * (500 - mood) /
    1000`, so a content one leaves it.
  - **Foraging** is a ninth task: while a recipe wants mushrooms and its
    pack has room, a dwarf walks to a ripe one it knows of and picks it
    into its pack. Only ripe food is gathered at all.
- **Why:** The owner asked for more items, interactions and
  transformations in the colony; D-113 left food that keeps waiting on
  cooking. Mushrooms sprout where a dwarf mined and ripen after it has
  moved on, so without foraging none were ever gathered and the hearth
  stood cold.
- **Consequence:** From the start the colony keeps its hearth and still
  stocked within two minutes, and picking mushrooms lets more sprout. A
  forager's habit comes before eating, or the mushroom it picked went
  into its mouth, and a full dwarf chewed it for ever.

### D-121 Gems, and selling to the trader

- **Decision:** One mined tile of rock in `gem_odds` (40) leaves a rough
  gem; a jeweller's bench cuts one into a cut gem, which the crafter
  keeps. A kind may have a Worth, the coins the trader pays for one: a
  cut gem eight. A dwarf carrying things of worth goes to the stall,
  puts them in the till, which takes anything through its slot (D-77),
  and holds out an empty hand; the trader, who carries the key, takes
  what it owes from the till, as much as the till holds, and puts it in
  the hand, and the dwarf puts the coins in its purse. Selling is a
  task; so is cutting a gem only while the till has coins to pay with.
  The trader starts with sixty coins in the till.
- **Why:** The owner asked for more content, and coins only ever flowed
  one way, to the trader (D-103).
- **Consequence:** Coins are moved, never made: the colony's coins stay
  those it started with and those dug. Free roasts mean the dwarves
  seldom buy meals now, so the trader's coins run out within minutes and
  rough gems then wait where they lie.

### D-122 Beds the colony makes

- **Decision:** The mason makes a stone bed of three stones while the
  colony has fewer beds, built or made, than living dwarves; the maker
  keeps it, and sets it down on the open tile of the first level
  nearest the colony's first bed with no bed or stair on it. A kind may
  be a Bed: a thing of it lying loose on the first level is a bed like
  those the colony was built with. Of two recipes a dwarf has the
  makings of, it makes the first, so a bed before blocks.
- **Why:** The owner asked for more content; five dwarves shared three
  beds.
- **Consequence:** The colony makes its two missing beds within two
  minutes. A recipe is now offered only if it is itself worth making:
  before, one was offered whenever what it takes was wanted, which with
  beds made of stone would have had the mason make beds without end.

### D-123 Spawns alike are all kept

- **Decision:** The canonical order of commands (D-10) drops duplicate
  despawns, removals and inserts, which ask for one change twice, but
  keeps every spawn: two spawns alike are two things asked for.
- **Why:** Two dwarves finishing the same recipe at the same workshop in
  the same tick spawn two things exactly alike, and one was lost; with
  food holding energy, the colony's conservation check caught it.
- **Consequence:** No game relied on spawns being dropped. Two more
  fixes found on the way, in the colony:
  - **Crafting beats mining.** A dwarf mining counted its inertia (100)
    over crafting's eagerness (50), so it crafted only once a need had
    stopped it; `craft_eager` is now 150, as D-115 meant.
  - **Room for the pick.** A dwarf is burdened when its room, not
    counting its pick, is under three kilograms. Counting the pick in
    hand, a weak miner put its pick down to unload, had room again, took
    it up and was burdened again, by turns, for minutes.

### D-124 Roles

- **Decision:** Each dwarf has a role of the minds' vocabulary: miner,
  architect, mason, smith, cook, brewer or jeweller. Each recipe names
  the role it suits; work that suits a dwarf's role weighs `role_bonus`
  (100) more with it: crafting a recipe of its role, a cook or brewer
  foraging for its workshop, a mason building. Only an architect drafts
  the plan (D-125). The colony starts with an architect (the diligent
  dwarf), a cook, a jeweller, a miner and a mason; a role held only by
  the dead passes to the first living miner. A dwarf's sheet shows its
  role.
- **Why:** The owner asked whether dwarves need a planner, and whether
  they can take roles.
- **Consequence:** Roles bend choices, they do not forbid them: a smith
  still dresses stone, if nothing suits it better.

### D-125 The colony's plan

- **Decision:**
  - **The architect drafts** at a drafting table, a workshop of the
    colony's, while a step would change the plan; each sixty ticks of
    drafting adds one step, as marks in the world: rock to dig, a bed's
    place, a workshop's site.
  - **Steps, in turn:** short of beds, a place by the first bed; lacking
    the hearth, still or jeweller's bench, in that order, and with the
    blocks for it in the mason's store, a site against a wall nearest
    the drafting table, where it cuts off no floor and leaves every
    solid thing beside it reachable; where there is no room for either,
    a room dug there, five by five. With fewer than twelve tiles marked
    to dig, a corridor from floor the colony reaches to the nearest ore
    and its vein. With no ore left on the levels it reaches, a way to
    the nearest level with ore, below before above, once the mason's
    store has the blocks it takes; meanwhile, and once no level has ore,
    rooms by the drafting table.
  - **Miners dig only marked rock**, and take a stair to a level with
    marked rock; the architect opens the way the plan says before it
    mines, with a stool going up.
  - **Building.** A dwarf, a mason sooner, fetches stone blocks from the
    mason's store into its pack and works beside the site: two hundred
    ticks, then three blocks make a workshop, two a bed. Blocks a dwarf
    carries are never ballast it unloads.
  - **Without a plan**, with no living architect or no drafting table,
    dwarves dig the nearest rock and make beds of stone, as before.
- **Why:** The owner asked how dwarves decide where to dig, build and
  open levels, and for an architect role and a plan.
- **Consequence:** The colony starts with the forge, anvil, mason's
  bench and drafting table, and builds the rest: from the start it has
  a bed each within two minutes, its three new workshops within three,
  stairs down and up within five, and digs a little over a thousand
  tiles in twenty minutes where it dug its whole first level in five. A
  forager's mushrooms and the stone it digs keep it fed and building.
  Found on the way: a plan that started a corridor from a lone tile of
  floor no dwarf could reach left the colony idle until it starved, so
  only floor joined to the drafting table or a stair counts; a site
  beside the mason's bench walled it in; and a dwarf whose pack was full
  put the blocks it fetched down on the floor. The whole-colony test now
  takes about a minute, against half that before. A fallen dwarf is fed
  only mushrooms, never food from the stores.

### D-126 Measuring the colony at scale, and the first fixes

- **Decision:**
  - **Timings.** `tick_timed` adds up, outside the world's state, the
    time each system took, and the engine's own steps: applying
    commands and totalling what is conserved. The generator makes the
    colony with 50 and 200 dwarves in a wider cavern (`scale-50`,
    `scale-200`), and an ignored test plays each and prints where the
    time went: `cargo test --release -p antwika-cli --test games scale
    -- --ignored --nocapture`.
  - **Systems side by side.** A system not split across threads ran
    inline, one after another, so D-17's systems with disjoint writes
    never ran at once. A world of at least `parallel_from` (1,024)
    entities now runs each system on a thread of its own; results are
    gathered in schedule order, so the world comes out the same.
  - **Rock looked up, not searched.** A miner looking for rock checked
    every tile of rock on its level at every tile its search reached;
    each level's ground now holds its rock by place, and a tile asks only
    its four sides, taking the first in the old order, so choices are
    the same. Each level's open ground is labelled in regions
    (`Grid::regions`), and a miner in a region with no marked rock beside
    it, or a stair's foot in one, is not searched from at all.
  - **What crowds remember.** With `others_held` 0, `perceive` does not
    remember what another body holds, wears or keeps inside those, which
    no mind uses; and `hear` keeps, with `keep`, each listener's newest
    sayings only (the colony six), and every cry for help.
- **Why:** The owner asked for the colony to scale to many more
  dwarves, roles, items and tasks, measured first.
- **Consequence:** From the start, a tick of the colony with 50 dwarves
  took 94 ms and now takes under 3; with 200, 431 ms and now about 15,
  under the 16.7 a tick of sixty a second allows. A crowd of 200 held
  264,000 entities, nearly all memories and sayings, each dwarf of what
  every other said and carried; it now holds 11,000. Every scene test
  comes out as before. With 200 dwarves the slowest systems are now
  `perceive` and `energy`, each about 10 ms.

### D-127 Content as data, and jobs held by one

- **Decision:**
  - **Content.** The colony's kinds, workshops and recipes are RON files
    in `data/content`, not tables in `scripts/worlds.py`: a kind says
    what it weighs, whether it stacks, and what it does (`digs`,
    `edible`, `rots`, `worth`, `cheer`, `bed`), how it is drawn and
    named; a workshop, the role it suits and, if the colony builds it,
    the blocks it takes; a recipe, its makings and product. The
    generator writes the appearance's lists of kinds and workshops from
    them, so a new kind or workshop is added in one place. A workshop
    the colony builds is a Blueprint in the world, which the plan, the
    minds and building read in place of constants.
  - **Jobs held by one.** The plan's marks are the colony's jobs. A
    builder holds the site it builds: one that held it first keeps it,
    and of two that took it in the same tick the first by slot does, so
    neither gives it up for the other. The mason's store keeps, for each
    builder, the blocks it has still to fetch, so another fetches only
    what is left. A builder never stands on a site or a bed's place of
    the plan, where it would stand in another's way.
- **Why:** The owner asked for content to grow without code, and for
  work to be shared out by one rule.
- **Consequence:** The world and every scene come out as before. Two
  builders took the same site in the same tick and both gave it up;
  two building sites side by side each stood on the other's, and
  neither could build. Entities added to the world go last in it, as
  the plan did: a slot is part of what decides a dwarf's luck, so an
  entity put earlier changes every scene.

### D-128 Logistics: hauling, stockpiles, and crafting from stores

- **Decision:**
  - **Crafting from stores.** A recipe's makings may be in the crafter's
    pack or in its workshop's store; what the crafter keeps goes into its
    pack either way.
  - **Hauling.** Loose materials, the kinds some recipe takes that are
    no food, are hauled, by a dwarf with nothing better to do, to the
    store of the first workshop whose recipe takes them, or else to a
    tile of a stockpile that holds none of another kind. The colony
    knows what lies loose on the floor, as it knows what its stores
    hold; a dwarf weighs the three loads nearest it. Hauling scores
    `work + haul_eager` (50), less than keeping on mining.
  - **Errands in steps.** A haul is an errand on the dwarf: its step,
    fetching or delivering, the load, and where it goes, chosen once
    when it takes the job on. Holding its load, the dwarf is busy until
    it has put it where it goes. Loads are held as sites are (D-127).
  - **Stockpiles.** The plan marks one, the nine free tiles nearest the
    drafting table, once beds and sites need nothing.
  - **Work only with rock to mine.** The work rule holds only while a
    dwarf has rock to mine in its region, a stair to more, or a way to
    open; otherwise mining's inertia held idle dwarves at nothing, away
    from hauling and everything else.
- **Why:** The owner asked for the colony's logistics, for jobs in
  explicit steps, and for one rule to share work out.
- **Consequence:** The stone and ore a colony digs no longer lie where
  they fell: they go to the mason's and the forge's stores, where the
  crafters use them. A hauler that took its load and then chose sleep
  put it down in its bed; it now finishes the errand first.

### D-129 Seeing in a crowd

- **Decision:** `Places` files every thing that walks, lies or hangs
  from something, but no body's parts, which are where the body is and
  which nobody asks for by place; `perceive` keeps, for a run, the lines
  of sight it traced from tile to tile, and asks whether a body would
  see a thing it remembers only of a body that looks this tick.
- **Why:** With 200 dwarves `perceive` took 16 ms a tick, three
  quarters of it sifting what was near each dwarf: in a crowd, thousands
  of things, nearly all the parts of the bodies round it.
- **Consequence:** A tick of 200 dwarves takes 17 ms, `perceive` 11;
  every scene comes out as before.

### D-130 Exact savings before level of detail

- **Decision:** `energy` asks once a run, for each body, whether it
  lives, not once for each of its parts; and `perceive`, not heeding
  what others hold, looks among the things no body holds, wears or
  carries, filed once a run (`Places::only`), and feels its own body's
  things directly, rather than sifting every body's things round it.
- **Why:** The owner asked for level of detail in the slow systems.
  Measured first, both were doing the same work many times over: each
  of a body's thirty parts asked whether the body lived, and each dwarf
  in a crowd was handed every other dwarf's purse, pick and pack.
- **Consequence:** A tick of 200 dwarves takes 13 ms, `energy` 5 and
  `perceive` 4, with every scene as before. Ticking idle bodies less
  often, which would change what happens and must keep energy
  conserved, is not needed yet.

### D-131 Thinking apart from acting

- **Decision:** A dwarf's mind is two systems running the same code.
  `think` weighs each dwarf's choices, on its turn, every `think_every`
  ticks (the colony, 1), and writes an Intent: the task, where, whom or
  what, the price, the rule, its score and the two after it. `tasks`
  carries out what each dwarf chose the tick before, and writes its
  Thought from the Intent and the habit its hand follows. `think` reads
  what each dwarf is doing as a copy it may change and drops, so what it
  writes for a dwarf depends on nothing but the world as it was; it may
  be split across threads. Acting, `tasks` gathers no places to weigh.
- **Why:** The owner asked for the minds to choose apart from acting,
  as the colony grows.
- **Consequence:** A dwarf acts a tick after it chooses, and a few
  scenes' numbers moved with that, as a dwarf that has just taken up a
  task does a tick more of what it did. With 200 dwarves `think` takes
  6 ms beside `tasks`' 7; thinking less often would make `think` cheaper,
  but `tasks` is the longer, so it stays every tick for now.

### D-132 Needs as data

- **Decision:** `tasks` senses what a dwarf's needs come from (the water
  it holds and its skin's, its energy with what it has yet to digest, its
  rest, its company, each with its most, and how lazy it is), and
  `minds.ron` says what each need is: how empty the body is of it, in
  thousandths, squared, by how much it weighs (the settings
  `thirst_urge`, `hunger_urge` and `social_urge`, and sloth).
- **Why:** The owner asked for needs to be data, so that a new one is a
  sense and a few lines of the minds.
- **Consequence:** Every scene comes out as before. `feel` still works
  out hardship from its own copy of the needs.

### D-133 Sharing what the systems work out, and the minds side by side

- **Decision:**
  - **Commands touch only what they change.** Applying a despawn took
    the entity out of every component's column, whether it held it or
    not, so a tick that despawned anything rebuilt nearly every column
    in the world; it now takes it out only of those that hold it.
  - **What is worked out once a frame is shared.** `Living` says which
    bodies live, once a frame for every system that asks (`hear`, `talk`,
    `walk`, `plan`, `roles`, `feel`, `tasks`, `think`), where each asked
    for each body, and `health` asks once a body a run. The minds share
    a View of the frame: the beds, cries for help, what each dwarf
    remembers and feels for each other, and what lies loose. The ground
    of every level and its regions are kept, in a memo, while what they
    are made of is as it was, built outside the memo's lock so worlds run
    side by side do not wait on each other.
  - **Each dwarf's mind worked out apart.** `think` and `tasks` work
    each dwarf out from what every dwarf was the tick before, on as many
    threads as the machine has, and apply what each came to after, in
    order of slot. The tiles a dwarf heads for are those of the tick
    before: of two that chose the same rock, the first by slot keeps it
    and the other chooses again.
  - **A system may name its chunk.** A `chunk` setting says the fewest
    entries worth a thread when the engine splits a system, for one whose
    every entry is dear; the colony's minds split themselves instead.
  - **Timings** now count, besides each system, copying the columns
    systems write (`(copy)`) and running them all (`(run)`).
- **Why:** The owner asked for the architectural changes that would let
  the colony scale.
- **Consequence:** A tick of 200 dwarves takes 8.3 ms, from 15; every
  scene comes out as before. Measured, three of the changes proposed are
  not needed at this size: a miner's search for rock, once the regions
  rule most of it out (D-126), costs 0.02 ms a tick, so distance fields
  would save nothing; copying written columns costs 0.24 ms, and keeping
  what a refused tick would put back next to nothing.

### D-134 Crowds, measured

- **Decision:** `scripts/worlds.py crowd <n> <path>` writes a colony of
  `n` dwarves to a file, in a cave 120 by 90 from a thousand on, too big
  to keep in the repository; the ignored test `a_crowd_from_a_file` plays
  the one `CROWD` names for `TICKS` ticks, printing how long a tick takes,
  each system's share, what the world holds most of, and a checksum of
  the world.
- **Why:** The owner asked how the colony would run with 2000 dwarves.
- **Consequence:** Measured first, a tick of 1000 dwarves took 42 ms and
  of 2000, 115 ms: twice the dwarves cost nearly three times as much, as
  some systems asked each dwarf of every other.

### D-135 Two thousand dwarves

- **Decision:**
  - **Asked round a dwarf, not of every other.** What grew with the
    square of the crowd is looked up instead: the nearest dwarf it thinks
    nothing of by area (`Places::nearest`), whom it is fond of by body in
    `faces`, who works beside it and who feeds it by tile in `feel`, who
    hears an utterance among those near it in `hear`, what others head
    for by tile in `tasks`, and the stools and the levels with rock once
    a run.
  - **Nothing made only to be forgotten.** `hear` spawns no more sayings
    for a listener in a tick than it keeps, but cries for help, and
    `feel` no more first regards for a dwarf than it holds, the strongest
    first: in a crowd, each made hundreds of thousands a tick, gone the
    next.
  - **Arrays by slot where every entry is asked.** `Links` keeps what
    each slot is attached to and what each hand holds in arrays, its
    lists sorted as they are built, and each body's parts the first time
    they are asked for (`parts_of`, without a copy); `Stores` pours
    between amounts in an array; the ground's rock, ore and air are
    looked up in a `TileMap`; a search over the grid keeps its arrays
    from search to search on each thread.
  - **The machine's cores, shared.** `antwika_domain::cores` lends the
    cores no thread works on: the engine runs every system's run and
    chunk on them, the dearest as they last ran first, and a system
    shares its own work with any that come free (`side_by_side`), so work
    is never split onto more threads than there are cores. What comes out
    is in the order of the work given: the world is the same, to the
    checksum, on one core, four or twenty-four.
  - **Systems working out their entries side by side.** `think`, `tasks`,
    `feel`, what each body sees in `perceive`, `health`, what each thing
    burns and each body's blood in `energy` and `water`, and which bodies
    live, each work out their entries on the cores lent them and apply
    what they come to in order of slot.
  - **A crowd thinks less often.** With `think_crowd` set, a dwarf thinks
    again every tick for each so many dwarves there are, at least: every
    four ticks among 2000, with 500.
- **Why:** The owner asked to make every improvement measuring the crowd
  showed was needed.
- **Consequence:** A tick of 2000 dwarves takes 28 ms, from 115, and of
  1000, 12 ms, from 42; on one core, a tick of 2000 costs 78 ms, from
  427. Every scene comes out as before. Not done: working out again only
  the dwarves whose world changed. What is left is spread over every
  system, a dwarf's mind costing 10 µs a tick, and the dwarves a crowd
  leaves idle, asleep or spent already do nothing.

### D-136 Ticks without waits or spikes

- **Decision:**
  - **What a tick waits on, built faster.** `Links` builds its lists of
    what is in, part of or worn by each slot in one flat array by
    counting, not sorting, with those changed since kept apart, and each
    body's parts once, side by side; a part's own parts are worked out
    when asked. `Places` merges its columns' slots, sorted already,
    rather than filing each in a set. The view `think` and `tasks` share
    works out its pieces side by side.
  - **The ground in an array.** `Terrain` keeps, besides its maps, a box
    of every chunk with rock, solid things, air or stairs, a row of bits
    each, when the box is small enough: what walking, sight and hearing
    ask of a tile is an index, not a search of three maps.
  - **The dear part of walking, side by side.** Whether each walker can
    go straight, each step, and the ground round each walker that plans
    and round its goals (`Atlas::near`) are worked out side by side;
    only the search over the atlas, which charts it, is done in turn.
  - **Hearing a crowd.** `hear` asks which listeners are near each saying
    side by side, among the listeners only, and does not ask whether one
    hears a saying once it has heard all it keeps this tick, but cries
    for help.
  - **No list searched for every entry.** `tasks` looks up what each
    hand, mouth and body was asked by slot; `talk` finds one in earshot
    among the dwarves along its column; `perceive` asks only of the
    memories of what it was told, and works out which memories it would
    find gone side by side.
  - **The engine's own steps.** The columns each system writes are
    copied side by side; commands are merged into each column side by
    side, a stretch between changes at a time, and only the slots from
    the first change on are filed again.
- **Why:** The owner asked for the colony to be faster. A tick of 2000
  dwarves spent 4 to 8 ms with every system waiting on what one thread
  built, and some ticks took 100 to 300 ms: when 1500 dwarves spoke at
  once, and when many walkers planned.
- **Consequence:** A tick of 2000 dwarves takes 15 ms, from 28, its
  slowest 28 ms, from 304; of 1000, 9 ms, from 13; on one core, a tick
  of 2000 costs 57 ms, from 78. The world is the same, to the checksum.
  Tried and dropped: a thread waiting on another lending it its core,
  which changed nothing measured. What is left is that the systems
  rebuild what they share from the whole world every tick, and that
  twenty-four threads of this machine are eight fast cores and eight
  slow.

### D-137 A catalogue designed by hand, and what things are for

- **Decision:**
  - **Designed, not generated.** The catalogue grows from 19 kinds to
    457, its recipes from 8 to 412 and its workshops from 7 to 26, each
    written by hand in `data/content`: every kind made by a recipe, dug
    or grown, and each for something: made into something else, worked
    with, eaten, drunk, slept on, set down to be seen, or sold. No kind is
    a material crossed with a shape; each piece has the makings that
    suit it.
  - **Recipes of several makings.** A recipe takes up to three kinds, each
    from the crafter's pack or the workshop's store, and yields one or
    more of what it makes; food keeps the energy of all it was made of.
    Which recipes are worth working is worked out once a run, by a
    worklist from those worth it on their own through what they take and
    what makes that; each dwarf adds only a pick or tool faster than its
    own and a stool it wants. Only a recipe all of whose makings the
    colony can come by counts: what there is, what its rock leaves and its
    crops, and what its workshops make of those. What is made only for
    what wants it is not made again while the crafter carries as many as
    that takes.
  - **Rock of many kinds.** Each level's strata name the stones, ores and
    gems its rock leaves, drawn by the patch a tile lies in, plain stone
    and gold ore most often; with none, a level leaves stone, gold ore and
    quartz, as before.
  - **Crops.** Any kind with odds to sprout is a crop, so many of each
    at most; food that sprouts starts empty and grows.
  - **Tools.** A kind may be a tool for one workshop, at a pace in
    hundredths of bare hands': a dwarf works at the best it carries, and
    wants one faster than its own for a workshop whose work suits its
    role. Crafting counts its progress in hundredths of a tick.
  - **Decor.** A kind may have a beauty: one a dwarf makes it sets down
    where it stands, worth making while fewer than the recipe's most lie
    about, and the most beautiful three a dwarf sees lift its mood.
  - **Thinking weighs against what will be.** `think` weighs its choices
    against what it chose last, which `tasks` carries out this tick, not
    against what the dwarf does now: two choices near even otherwise
    undid each other every tick, a thirsty dwarf stepping between its bed
    and the pool until it ran dry (D-131).
  - **Drawn by hand too.** Each new kind and workshop has a look, one of
    161 shapes drawn as 8 by 8 sprites in its own colours
    (`scripts/items.py`); tile names are checked unique across games.
  - **Scenes keep the first catalogue.** A scene is a small world for one
    behaviour; it has the first 19 kinds, 8 recipes and 7 workshops and
    plain rock, as its test expects, unless it asks for the whole
    catalogue, as the scene of decor does. The colony's world and crowds
    have all of it, and the first kinds and recipes keep their place, so
    the rest move no entity.
- **Why:** The owner asked for far more items, recipes and uses, designed
  by hand rather than made of permutations.
- **Consequence:** In half an hour of play the colony builds 11 of its
  workshops, the carpenter's, the potter's and the sculptor's among
  them, digs copper, tin, iron, lead and silver, dresses granite, spins
  rope, cuts moonstones and grows every crop. A tick of 2000 dwarves
  takes 17 ms, from 15. The catalogue is 24 times the first, not the 100
  times first asked for: more kinds would need uses of their own, not
  more materials for the same ones.

### D-138 A market, and a trader who is a dwarf

- **Decision:**
  - **Prices from stock and coin.** What the trader pays for one thing
    of a kind is its worth, less the more of the kind the till holds
    (half at a `glut` of four, a third at eight), and more the richer the
    till, against the trader's `purse` of sixty coins: half with none,
    its worth at a purse, twice at three purses or more. What it asks for
    one it holds is what it would pay holding one fewer, and a coin, so
    that trading moves coins and never makes them. Gold bars are smelted
    from gold ore, not from coins: the colony's money is what it digs.
  - **Supply drains.** The caravan that brings meals carries off one of
    the kind the till holds most of past a glut, never coins or food, so
    that a glut's price recovers and the trader keeps a few of each.
  - **Demand answers.** A thing is worth making to sell while it fetches
    a coin now; a recipe weighs what its product fetches now, so a
    crafter turns from what is glutted to what is short; a seller is paid
    at the price before its sale; and a dwarf buys from the till what it
    wants and can pay for, which no other is buying: a pick or a tool
    better than its own, or what its work takes. It pays into the till,
    holds out a hand, and puts what it is handed in its pack, and never
    sells what it uses or needs: a tool for work that suits its role, or
    what its work takes; otherwise a dwarf bought a hammer for two coins
    and sold it back for one, again and again.
  - **The trader is a dwarf.** Trading is a role, as any other, and
    keeping the stall a task: the trader, its till's key in its pack,
    goes to the stall and serves with its own hand while nothing presses
    more; away eating, drinking or sleeping, the stall is shut, and
    nobody buys or sells there. A stall a dwarf keeps is a counter, not
    solid: its keeper and customers stand at it, within reach of each
    other. The colony's trader is a sixth dwarf by the stall, with the
    name its old trader had; a scene keeps a trader that is no dwarf,
    unless a dwarf of it is the trader.
  - **Found on the way, and mended:** a trader's pick in hand is set down
    before it serves, lest it sell it, and what a trader keeping the stall
    has in hand never becomes its pick; and the plan never sites a
    workshop at a dead end, nor marks rock beside a site to dig, as a
    corridor dug on past a site was shut, dwarves and all, once the
    workshop was built.
- **Why:** The owner asked for supply and demand, an equilibrium, and a
  trader who is a dwarf doing the work.
- **Consequence:** Coins circulate: in two hours of play meals bought
  fill the till from 60 coins to near 280, and a full till pays more for
  wares, so that it pays some back. Trade stays thin while the colony
  makes few goods: rope, cut quartz and moonstone in that time, and
  nothing yet a dwarf wanted to buy. The trader's death
  leaves its role to another (D-124), but its key where it fell: open.

### D-139 Dwarves trade with one another

- **Decision:**
  - **Said aloud.** Each dwarf keeps what it would trade, a `Barter`: the
    thing it offers, the dearest it carries that its own work does not
    take, of a worth or that it heard wanted, and the coins it asks; and
    the kind it wants, a tool or pick better than its own or what its
    work lacks, and the coins it bids, twice its worth. Every other time
    it speaks, with someone in earshot, it says one: an offer of the
    thing, or a want of the kind, two new topics of speech.
  - **Prices from what is heard.** A seller asks its worth times one
    more than the wants it heard for the kind, over one more than the
    others' offers of it heard, from a coin to three times its worth. A
    buyer that heard an offer of a thing it wants, bidding as much as
    asked, meets the seller half way, if it can pay.
  - **Hand to hand.** The buyer goes where the seller is, pays into the
    purse the seller holds, and waits; the seller, paid, takes the thing
    from its pack and puts it in the buyer's, whatever it was doing. A
    thing no longer carried by its seller calls the deal off.
  - **Demand makes work.** A thing is worth making to sell while any
    dwarf was heard to want it lately.
  - **No stall for now.** The colony's world has no stall, till nor
    trader; their workings stay (D-138), as scenes use them. Without
    meals to buy, the cave grows more: each run of `sprout` is a chance
    for every forty odds its crops have, four for the colony's fifteen
    crops, one for the mushroom alone, as a scene has.
- **Why:** The owner asked for dwarves to barter with one another,
  announcing wants and offers, and for the trader to go for now.
- **Consequence:** In half an hour of play the dwarves make some 120
  offers and 2,000 wants and strike deals for stone, ore and food among
  them; a smith buys a hammer from a miner hand to hand. Coins only
  change hands. Trade is in coins, not goods for goods.

### D-140 Goods for goods

- **Decision:** A buyer pays for a thing in goods where it can: a thing
  it carries and has no use for, of the kind the seller says it wants,
  counted at what the seller bids for one; coins make up the rest of the
  price they met at, if any. Chosen with the deal, the goods are kept
  in its errand; beside the seller it puts them into the pack the seller
  wears, then pays what coins are left into its purse; the seller hands
  its thing over once both are its own. A deal paid wholly in goods
  costs no coins, so it weighs the more for a thrifty dwarf. Both minds
  read what each dwarf would trade, `think` from a copy.
- **Why:** The owner asked for trades settled by swapping things too.
- **Consequence:** A smith pays a miner for a hammer with a spare steel
  pick the miner wanted, and the miner digs with it.

### D-141 What a thing is worth to a dwarf

- **Decision:** Each dwarf values one more of a kind by its own uses
  (`prices::value`), and trades only where both sides gain:
  - **Uses.** Work it would do now takes the thing: three times its
    worth; work its role could take later: half again its worth; a pick
    or a tool for its role's work faster than its own: its worth and a
    tenth of how much faster, in hundredths; food: the more the hungrier
    it is. With no use, half what it fetches. The second of a kind is
    worth two thirds of the first, the third half, and so on.
  - **Coins.** A coin weighs the more the fewer it has: twice for none,
    as much as for a middling purse of ten, half at thirty. What a thing
    is worth to it, in coins, is its value over that weight, so a poor
    dwarf gives fewer coins for a thing, and asks more for one.
  - **Offers.** It offers the spare thing, neither its tool nor its
    purse, that others would pay most above what it is worth to it: its
    worth, or the best bid it heard for the kind. It asks a coin more
    than the thing is worth to it, and a share of the way toward the
    best bid it heard: half with no rival offering, less with more.
  - **Wants.** The pick or tool it can have that it would gain most
    from, or what its role's work lacks; it bids what that is worth to
    it.
  - **Deals.** A buyer deals only for a thing it has a use for, at the
    price half way between the asking and its bid, if its bid meets the
    asking. It pays in goods only with a thing worth less to it than the
    seller bids for one. It weighs a deal as work for its role, the more
    the more the thing is worth to it. Until it has paid, it calls the
    deal off if the seller no longer offers the thing, or the price no
    longer suits it.
- **Why:** The owner asked that dwarves offer only what they have no
  more use for, now or later, and that both sides of a trade gain.
- **Consequence:** A mason with a hammer it has no use for trades it to
  a smith whose anvil work it speeds, for stone the mason's bench
  takes. A deal scored as plain work never beat crafting, so none was
  struck; scored as work for its role, it is. A workshop between two
  dwarves stops them hearing each other, so the scene keeps the bench
  out of the way. Attachment, a thing worth more for being made or
  given, is not yet weighed.

### D-142 Picks and tools wear, and are mended

- **Decision:**
  - **Wear.** Every pick and tool kind says how many ticks of work it
    `lasts`, from 900 for a copper pick to 8,000 for a deepsilver
    hammer: the better the metal, the longer. A new system, `wear`, the
    only writer of a thing's `Wear`, counts a tick each time a dwarf
    digs with a pick in its working hand, or crafts with the best tool it
    carries for the workshop. A thing without a Wear is new.
  - **Worn through.** At its last tick the thing is gone, noted in its
    worker's story, and a metal one leaves scrap of its metal in the
    worker's pack: copper, bronze, iron, steel, brass, silver, gold or
    deepsilver scrap, eight new kinds, each smelted two to a bar with
    coal. Needles, pens, and tools of wood, stone, glass or obsidian
    leave nothing.
  - **Mending.** A kind that can be mended says with what, by hand: a
    bar of its metal for most, leather for the bellows, a gear for the
    vise, a lens for the loupe, wire for the cutting wire. A recipe for
    each, made where the kind is made, by the role that makes it, in a
    third of the work, takes the most worn of the kind the dwarf holds
    or carries, worn half through at least, and gives it back as new:
    43 such recipes, kept apart from the rest, so that a dwarf weighs
    one only for what it carries worn, and wants what mends it if it
    lacks that. Files, needles, pens and the wooden, stone and glass
    tools are not mended but made again.
  - **Wanting another.** A pick or tool worn three quarters through
    counts for nothing: its owner wants another and makes one if it can,
    while it works on with the old one until it wears through. A pick
    is worth making for another who wants one aloud. A want for a pick
    or tool counts as a bid for any other that does the same work, by
    how fast each works, so that a spare plain pick is offered to one
    who wants a steel one. A worn thing is offered, asked for and bid
    on for what is left of it.
  - **No pick.** A dwarf with no pick at all digs with its bare hands,
    at 30 hundredths of a plain pick's pace, and takes up the fastest
    pick it saw lying loose that no dwarf works with.
- **Why:** The owner asked for things to wear out, so that production
  and trade are needed, with mending.
- **Consequence:** In 45 minutes of the colony a dwarf wears through
  its plain pick at minute 7, its iron scrap going into its pack, and
  takes up a steel pick another left lying a minute later; the others'
  steel picks are worn half through by the end, and mining goes on
  longer than before. Picks are made for whoever wants one aloud, by
  every smith that heard it, so the colony ends with 21 picks for five
  dwarves. A dwarf that mines without stopping, as in the scenes,
  wears through a plain pick in its 1,200 ticks of digging and digs on
  by hand, so the mason and jeweller scenes dress and cut one fewer.

### D-143 Leisure and pastimes

- **Decision:**
  - **Leisure.** Each dwarf has a `Leisure`, of 6,000, which a new
    system, `unwind`, keeps: each tick it works at a job, mining,
    crafting, hauling, building, foraging, drafting, selling, feeding,
    it wears down a point; each tick it talks, it builds up two.
    Boredom grows with the square of how worn down it is, by its sloth,
    as weariness does: the lazy want leisure the most. Boredom only
    weighs in its choices; it does not sour its mood.
  - **Pastimes.** Fourteen kinds of the catalogue say how they pass the
    time and the joy they give a tick, by hand: alone, the almanac 4,
    the illuminated codex 7, a scroll 2, the puzzle box 5, the doll and
    the toy cart 2; together, the cards 5 and the chess set 6; played,
    the flute and drum 3, the horn and the songbook 4, the lute 5 and
    the harp 7.
  - **Unwinding.** A new task, `unwind`, by three rules: pass the time
    with a pastime it carries, where it stands; play a game, at its
    friend's side with cards or chess it carries, or joining a game
    played nearby, the warmest first; and admire the most beautiful
    decor on its level, for twice its beauty a tick. A game gives its
    joy only with another beside who is not at work, and as much to
    that one; music gives half its joy to everyone within five tiles.
  - **Feelings.** Unwinding lifts a mood two a tick, music heard one; a
    game warms the players to each other two a tick.
  - **Demand.** A pastime is worth to a dwarf half again its worth, a
    use for later; a dwarf unwound less than half, with nothing to pass
    the time with, wants the pastime it can come by that gives the most
    joy, and asks for it aloud, so that makers make it for it.
  - The colony's jeweller starts with a flute, its mason with cards.
- **Why:** The owner asked for dwarves to have recreation.
- **Consequence:** In half an hour of the colony the jeweller plays its
  flute and the mason its cards from the first minute; the three with
  nothing wear down to no leisure and ask for cards, which want a
  scriptorium the colony has not built, and later a chess set, which
  none makes in that time; once decor is made, at minute 21, all five
  admire it, their leisure settles about half full, and moods rise.

### D-144 The plan builds what the colony wants

- **Decision:** Of the workshops with a blueprint the colony has
  neither built nor sited, the plan sites the one whose work its living
  dwarves ask for most: each want counts its bid twice for a workshop
  with a recipe that makes the thing, once for one that makes something
  a recipe for the thing takes. It waits for the mason's store to hold
  the blocks that workshop takes, building no other meanwhile. Wanting
  nothing of any, it builds the first in their order that it has the
  blocks for, as before (D-125). Roles are left as they are: any dwarf
  works any recipe, its role only weighs with it (D-124), so a workshop
  built for what is wanted is worked by whoever heard the want.
- **Why:** The owner asked how the plan is decided; it built workshops
  in the catalogue's order, whatever was wanted, so the scriptorium the
  dwarves' cards wanted came last.
- **Consequence:** In 45 minutes of the colony the dwarves ask for cards
  from the first minute, and the plan builds the scriptorium at minute
  4, then the millstone and the apothecary, which make what cards take,
  and sites the paper press at minute 43; the cards themselves wait on
  paper, and each workshop on the mason's blocks.

### D-145 Migrants and children

- **Decision:**
  - **Made a layer a tick.** A new system, `arrive`, makes newcomers. A
    system cannot know the entity of a thing it spawns until the tick
    after, and a dwarf is many things linked: so it is made by its body's
    plan, as the colony's first five were made, a layer a tick, each
    piece noting its place in the plan and whose it is, so that the next
    is put on it: its body, then its chest, face and pack, and so on to
    its feet, its purse and pick, and its knowing them its own; whole in
    seven ticks.
  - **Energy and water are never made** (D-79): a newcomer's body and
    parts start with none, and grow and seep from the earth until they
    have their fill, as crops and pools do, when the system takes away
    their growing; its waterskin fills likewise, and its purse comes
    empty, so that no coin is made.
  - **Migrants** come, one at a look, every five minutes as like as not,
    while the colony does well: a bed for each dwarf (the plan builds the
    newcomer's), the energy of a good meal, 1,500, in food no dwarf
    carries for each, half fed and watered on the whole with none spent,
    its dwarves content, on average a mood of a hundred, and its pools
    seeping back what all its bodies sweat and one more's besides. A
    migrant comes at the cave's middle with the trade the colony asks for
    most aloud that none has, else the first it lacks of miner, mason,
    smith, cook, brewer, carpenter and scribe, a temper like one of the
    first five's, and the next of 48 names.
  - **Children.** At a look when the colony does as well, the two grown
    dwarves fondest of each other, each past a regard of 200 for the
    other and neither unhappy, have a child, if none is growing up: it
    comes beside the one, it and its parents fond of each other, twice
    that. A child does no work, mining, crafting, hauling, building,
    selling or trading, but eats, drinks, sleeps, talks and plays; it
    grows up in ten minutes, and works.
  - **Found on the way, and mended:**
    - A setting named `every` is the engine's own, how often a system
      runs (D-136): the system's is `look_every`.
    - Food made into what is no food, as inkcaps into dye, lost its
      energy, failing the tick once the apothecary made ink: it now
      leaves mash, holding the energy, in the store, which rots back to
      the earth a point a tick.
    - Food that stacked could lose its energy merging; food no longer
      stacks, and a recipe takes its makings from as many stacks as make
      up the count, where it took only from one that held it all, so
      that a dwarf could craft forever at what it never finished.
    - A dwarf joined a game another had only joined, and nobody had
      the cards: none unwound, and the joiners played on, hungry. Only
      one who carries the game hosts it, and boredom weighs half what it
      did (D-143), less than hunger.
- **Why:** The owner asked for migrants and births.
- **Consequence:** In ninety minutes of the colony a smith, a scribe and
  a brewer come by minute fifteen, and the colony stops at eight, all
  its pools can water, content and none dead; no two grow fond enough
  for a child before then, so none is born. Before the pools were
  weighed it grew to ten, with two children, and its newest died of
  thirst. Water is now what limits the colony's size: more pools, or
  their seeping faster, would let it grow.

### D-146 Exploring the world as it unfolds

- **Decision:**
  - **Anything can be looked at.** An appearance may list, besides the
    first sheet, `sheets` for other things, each for what it selects. A
    click on a tile picks what is there with a sheet, the first sheet's
    first, and clicked again, the next thing there. The colony has
    sheets for dwarves, parts of a body, things, workshops, pools, beds,
    stairs and the plan's marks.
  - **Every name leads on.** A line of a sheet or a board that names an
    entity is a link, drawn blue: clicked, it shows that entity's sheet.
    A sheet shows the way back to what was looked at before, and `b`
    goes back.
  - **New sections:**
    - `Body`, every part as a tree, each with what of its columns it has.
    - `Inside`, what a thing holds or has in it.
    - `Holder`, what a thing hangs from, and that from, up to what
      holds it all, or that it lies loose.
    - `Refers` may name what refers.
  - **Readable numbers:**
    - A row may read its component from the thing's kind, found by
      `kinds`: a thing's sheet shows its worth, what it is food for, how
      it digs, what tool it is and for what, how long it lasts, what
      pastime it is, how much it weighs.
    - A field may have `bands`, words by how high it is ("friend (412)"),
      or a `clock`, a tick as minutes and seconds.
    - A field naming nothing shows nothing.
  - **Boards**, each opened by a key, list the world, each line leading
    to what it names: the colony's dwarves, `r`, what each does and how
    it feels; its events, `e`, newest first, mining left out; and its
    relations, `w`, strongest first. Help, `h` or `?`, lists the controls
    and the boards. A board keeps to the left, a sheet to the right, on
    a tall screen the top and the bottom.
  - **A bar along the top** shows the session, the level, whether the
    camera follows, and what the appearance's `status` counts, labelled:
    the colony's dwarves, children, coins, food and mood. It replaces
    the colony's unlabelled readouts in the world.
  - **A glance.** The pointer over a thing frames its tile and shows its
    name and a line or two, a sheet's `brief`, and how many more are
    there.
  - **Following.** `f` makes the camera follow what is picked, onto its
    level, a thing carried where what carries it is; a board's link
    takes the camera there once.
  - **Family and events.** A child's parents are each its `Kin`; a
    birth, an arrival and a workshop built are noted, for the events.
  - **Screenshots** show what `--pick`, `--open` and `--hover` ask, on
    the `--level` asked, so that what a player sees is checked as it is
    built.
  - **Found on the way, and mended:** a dwarf told gossip of itself grew
    fond of itself; it is no longer moved by talk of itself.
- **Why:** The owner asked that a player can easily look at dwarves,
  things, what is held, bodies, inventories and relations, and explore
  the world as it unfolds.
- **Consequence:** The sheet reads the world through an index of what
  hangs from what, built once a frame for each sheet, board and glance,
  where it searched the links once a question. A colony's sheet of a
  dwarf runs long with its body; it scrolls. Trades are not yet noted
  as events.

### D-147 The colony at 32 pixels a tile

- **Decision:**
  - **Tiles drawn by their neighbours.** A terrain rule may be
    `autotile`: each set bit is drawn with the tile
    `{tile}-{mask}-{variant}`, its mask which of its four neighbours,
    north 1, east 2, south 4, west 8, are set in the bits of `joins`, or
    its own, past the edge set; its variant its place in a square of
    `period` tiles, so that a pattern wider than a tile joins up from
    tile to tile. An appearance may have a `floor`, drawn under all on
    every tile of the level shown, chosen likewise by the bits beside
    it.
  - **The colony's tileset is 32 pixels a tile**, the others staying at
    16; the renderer took its size from the tileset already. A new
    script, `scripts/colony32.py`, draws anew:
    - its rock, as boulders lit from the top left and bevelled, with a
      face where the floor lies south and a crevice at an open side;
    - its gold ore, the rock with nuggets that catch the light;
    - its floor, worn flagstones shadowed under and beside the rock;
    - its water, still and seamless, so a pool reads as one;
    - its dwarves at each task, a riveted helm, a russet beard, a belted
      tunic, a pick over the shoulder, a waterskin, a meal, a hand
      raised, lying asleep;
    - its beds, its mushroom, its stairs, a hole in the floor, and the
      forge, anvil, mason's bench, drafting table, hearth, still and
      jeweller's bench.
    The rock, ore and floor are each 16 masks by 4 variants, the pattern
    two tiles a side. What is not drawn anew is drawn from its 16-pixel
    art: things as icons in the middle of a tile, all else doubled.
- **Why:** The owner asked for the graphics at 32 by 32 pixels a tile,
  starting with the size and the neighbour-aware terrain.
- **Consequence:** The cave reads as one mass of rock, with the floor
  and the pools within it, where it was a grid of squares. The other
  nineteen workshops, the speech bubbles, the faces and the plan's marks
  are the 16-pixel art doubled, and things the 16-pixel icons, until
  drawn anew.

### D-148 The colony's art drawn anew at 32

- **Decision:** All of the colony's art that was doubled from 16 pixels
  is drawn anew, by hand, except the font:
    - every thing's shape (163 of them, in `scripts/items16.py`) is a
      16-pixel icon in the middle of a tile, in light, middle and dark
      tones of its main and accent colours, a white glint, and an
      outline drawn round it; the first catalogue's things, which have
      no look, are given a shape and colours there too (`FIRST`);
    - the eight shapes a workshop takes (a furnace, a wheel, a
      workbench, a loom, a vat, a stove, a millstone, a press) are drawn
      whole at 32, in the manner of the forge, in the workshop's main
      and accent colours;
    - the speech bubbles, the faces, the fond heart, the trader and its
      stall, and the plan's marks, in a thin line with a dark edge
      inside it, are drawn at 32.
  The 8-pixel shapes of `scripts/items.py` stay for games drawn at 16.
- **Why:** The owner asked that the rest of the art be redrawn after
  D-147, and that design be done by hand, not by permutation.
- **Consequence:** Nothing in the colony's atlas but its font is doubled.
  A thing's icon fills half a tile, so a dwarf, a workshop or a bed
  stands out from the things on the floor round it.

### D-149 No steel of gold ore

- **Decision:** The colony's first recipe, two lumps of gold ore forged
  into a steel bar at the forge, is gone. Steel is smelted from iron
  bars and coal at the smelter, or from steel scrap (D-142); gold ore
  smelts only into gold. The forge keeps its bellows. The recipes after
  the first seven are numbered from the first number free, so the
  smelter's copper now takes number 0.
- **Why:** It was left from before there was a smelter or iron, and made
  steel without iron or coal.
- **Consequence:** A steel pick takes iron from the cave, coal, a
  smelter and an anvil, so the colony digs with plain picks for longer.
  An architect digging to a vein no longer stops to forge the ore it
  gathers.

### D-150 The surface, and the earth 256 levels deep

- **Decision:**
  - **The surface.** The colony starts on level 0, open ground with
    grass drawn on it (a floor rule's `surface` tiles, drawn on level 0
    instead of its own), its pool, beds and workshops in the middle,
    and six outcrops of rock about it, with no ore. It brings eight
    stone blocks in the mason's store, for its first stairs.
  - **The earth.** Under it, levels 1 to 255, all made up front by
    `scripts/worlds.py` (`depths`): rock with caves carved by a cellular
    automaton (a third of the rock open to start, more the deeper, to
    45% by level 64; four passes of the four-five rule, past the edge
    counted as rock), and veins of ore, four on a level and one more
    for every twenty levels down to the hundred and twentieth. A chunk
    with no ore has no Lode. The world is about 2 MB.
  - **Passages.** Stairs worn in the rock join the caves: from the
    surface down to level 5, then from one level in four, each in the
    cave the stair above it reaches, over a cave of the next level or a
    pocket carved for it, so that caves join in systems a few levels
    deep, to be broken into.
  - **Strata by depth.** A stratum runs from its level down to the
    next one's: sediment and copper, zinc and coal from the surface;
    hard rock and tin, iron and lead from level 8; the precious from
    40; deepsilver from 120.
  - **What is looked at.** Only what the colony reaches costs a tick:
    the levels joined to the surface level by level, by a stair or a
    hole on each (`reached_levels`). `dig` finds a tile's chunk and
    lode by where it is, not by listing every rock; `tasks` keeps each
    level's ground and regions apart, built again only when that
    level's chunks, lodes, air or solid things change, and weighs rock
    to mine only on the levels reached; `plan` surveys only those and
    the levels next to them; `feel` reads only the first level's
    chunks.
  - **Going down.** The plan opens the way to ore before siting another
    workshop, once no ore is left to find or marked on the levels
    reached, and keeps a stair's two blocks from workshops while there
    is rock below. Its rooms for stone are dug by the foot of the
    deepest stair. With a plan, its marks come first: a miner, while
    rock is marked, and the opener, while a way is wanted, take mining
    as work that suits them, a role's bonus, and are no keener on
    crafting or hauling than on mining (`mine_suits`); a miner with
    nothing marked on its level
    takes the stair toward the nearest level with marks, however many
    levels down. The opener, the way further than the next level, goes
    there first with a stair's blocks, fetching them first.
- **Why:** The owner asked for dwarves that start on the surface and
  dig down to find ore, through an earth perhaps 256 levels deep with
  caves made by a procedure, all of it made up front, without the game
  growing slow.
- **Consequence:** A tick of the colony takes about as long as before:
  2.4 ms with 50 dwarves (2.0 in the cave), 4.3 ms with 200 (4.0).
  In an hour of play the colony mines some 300 tiles, coming down the
  entrance to dig to the ore of levels 1 and 2; it goes deeper slowly,
  its miner one dwarf in five and the mines a walk and a climb from
  the pool, beds and workshops on the surface. Natural cave floors are
  drawn as the dug floor is, there being nothing to tell them apart.
  The colony's world is about 2 MB, `scale-200` 4.7.

### D-151 Ore first, belts, and the caves' own floor

- **Decision:**
  - **Ore first, down and along.** After beds, the plan marks a
    corridor to the nearest ore on a level the colony reaches, the
    deepest with water to drink first, then the deepest of the rest;
    then opens the way to the nearest level with ore it does not reach
    as soon as the mason's store has the blocks, not waiting for the
    ore above to run out; only then workshops' sites, the stockpile and
    rooms for stone. The colony starts with two miners, and while fewer
    than a third of it mine, a newcomer comes as a miner. A miner opens
    the way, the architect being left to draft; opening it, it goes only
    toward it, and never cuts a hole where a stair above comes down.
  - **Below the surface, fed and watered.** Each passage opens into a
    hall carved at its foot, with a spring, a pool two tiles a side, in
    a corner, and three grown mushrooms by it. Mushrooms sprout on the
    natural floor of the caves of every level the colony reaches. A
    dwarf weighs the surface's pools and those on its own level it can
    walk to, and mushrooms on its own level only where it can walk to
    them, each level's regions saying. Its needs weigh the more the
    farther below it is, by what the climb back costs (`reserve`), so
    that it turns back in time, and the nearer place to eat or drink
    still wins; mining comes first for a miner only while it is at
    least half fed and watered. Below the surface, or starving, it eats
    what it carries in its pack (`food_carried`, `pack_food`).
  - **Belts.** The leather belt joins the first catalogue, the twentieth
    kind (`BELT`), written after all else in a world of the first
    catalogue, so that the others keep their slots. Each of the colony's
    dwarves, and each newcomer, wears one, a container for two things,
    which is no pack. A hand tool, a pick or a tool a workshop is worked
    with (`tool`), that a habit would put down to free the hand hangs
    from the belt instead while it has room (`belt_room`, `belt`), and
    is as near as anything carried, so that the dwarf takes it up again
    from there. Mining keeps the pick in hand.
  - **The caves' floor.** A `Hollow` per chunk, below the surface, has a
    bit set where the earth was open before any dwarf dug. Only the
    drawing and the sprouting read it; nothing changes it. Its rule
    draws `cave` tiles over the floor, rough uneven stone with pebbles
    and cracks, shadowed by the rock round it, so that a cave and a
    tunnel dug into it look apart.
- **Why:** The owner asked that the colony dig down and along to find
  ore before all else, that dwarves wear belts to put their picks on
  rather than the ground, and that floors no dwarf dug look otherwise.
  Digging down first sent dwarves far from water and food; they dropped
  where they dug until water, food and the weighing of the climb went
  with them.
- **Consequence:** Picks no longer lie about the camp. In an hour the
  colony opens the way to level 7 and mines some 270 to 540 tiles, by
  the run; four or so of its dwarves still starve over the hour, some
  deep and some on the surface when the stores run short, which is
  left open.

### D-152 Many roles, taken up and dropped as the colony needs

- **Decision:**
  - **A set of roles.** A dwarf's `Role` holds any of the vocabulary's
    roles at once, a bit each (`held`), three at most. Work that suits
    any of them weighs more with it, as one role did (D-124); a dwarf
    with none mines. The sheet lists them all.
  - **What the colony asks.** One `Calling` entity per role, which
    `tasks` fills each tick: for a miner, the rock the plan marks to dig,
    and one more while a way is to be opened; for a trade, its recipes
    worth working (D-137) with all they take in the workshop's store or
    lying about, or being worked, and the workshops built where it is
    done; for a mason, besides, the sites marked to build. From it the
    roles system wants a miner for each six tiles marked, one at least;
    a hand for each recipe waiting, as many as the trade has workshops;
    and a manager in a colony of six grown dwarves or more.
  - **Looking about.** Once a minute of play each grown dwarf, on its
    turn, takes up the role shortest of hands that it lacks, while it
    holds fewer than three; or else drops the role it holds with the
    most hands to spare, if it has held its roles a minute and the role
    is not its only one. The architect's and the stall keeper's roles
    are left alone, and pass to an heir when their holder dies, as
    before.
  - **The manager.** Every two seconds the manager weighs every grown
    dwarf the same way and picks one change: a role taken up before one
    dropped, the most pressing, by the dwarf with the fewest roles to
    take up, the most to drop. It keeps the order in its own `Role`
    (`whom`, `order`), and a rule offers it the dwarf's place as work
    for its role (`direct`, at `charges`), wherever the dwarf is, a climb
    away on another level. Beside it, the order is carried out if the
    dwarf would still make that change itself; otherwise it is
    forgotten. A change of its own roles it makes where it stands.
- **Why:** The owner asked that a dwarf hold more than one role, take up
  a trade the colony lacks hands for and drop one that is crowded, and
  that a manager see to it diligently. With one fixed role each, the
  colony built a smelter and had ore and coal for it, but no smith.
- **Consequence:** Any dwarf may still do any work; a role only makes it
  keener. In an hour of play the colony's five dwarves took up smithing
  and carpentry, the cook with no hearth dropped cooking, and the
  smelter made its first copper and zinc bars. Mining fell to some 220
  tiles, the deepest dwarf on level 2, and fewer dwarves died (4 vital
  parts broken rather than 8). Bars are made only for what a dwarf asks
  for aloud while the colony has no trader, so they stay few. The
  colony stayed at five, so the manager did not come into it; a scene
  shows it at work.

### D-153 Jobs timed, trees and timber, and the colony's black box

- **Decision:**
  - **Jobs timed.** `craft` and `dig` note, for each dwarf, when its
    work at a job began and, the tick after it is done, how long it took
    from the first work: a recipe, a site built, a tree felled, a tile
    dug (`Crafting`, `Toil`). `tasks` folds each into its role's
    `Calling` (`time`, `jobs`), the first as it is and then an eighth of
    the way at a time.
  - **The manager measures.** Weighed by a manager, a role whose jobs'
    time is known wants as many hands as would see its work waiting done
    within ten seconds of play (`horizon`): the work times the time, over
    the horizon, a trade's no more than its workshops. While the colony
    has a manager, the others leave their roles to it. A dwarf still
    holds three roles at most: a role makes its work weigh more, and one
    holding all would weigh none above another.
  - **Trees.** `Tree` entities on the open surface, solid, a sapling,
    young or grown. The `grove` system grows each a stage every two and
    a half minutes, and now and then a grown one sows a sapling up to
    three tiles off, on open ground with no tree beside it and four
    tiles from any stair, pool, bed, workshop or mark, so that trees
    never wall a way in; with none left, the wind brings one; sixty at
    most. The world starts with fifty or so, none near the camp. They
    are drawn anew (`tree-sapling`, `tree-young`, `tree`).
  - **Felling.** A woodcutter role and a `chop` task: a grown tree among
    the three nearest is work (`fell a tree`), a woodcutter's sooner,
    while the colony's work wants logs and fewer than a felled tree's
    three lie about or in its stores. Beside it, `craft` fells it in 300
    ticks of bare-handed work, faster with an axe carried (felling is a
    workshop no one builds, so that axes are tools as for any other),
    and the tree leaves three logs. The woodcutter's `Calling` is a tree
    or two to fell while logs are short.
  - **Timber, with no metal.** Logs (2.5 kg) to planks, pegs and hafts
    at the carpenter's bench, and pegged furniture where the stalk's
    takes nails: chair, table, bench, chest, a bed, bowls, cups and a
    stool; a stone axe and a stone pick of a haft and stone, a joiner's
    mallet; and charcoal of logs at the kiln. The colony starts with a
    carpenter's bench beside its first workshops. Pegs are drawn anew.
  - **Fixes the trees brought out.** Things made, scrap and goods paid
    go into a dwarf's pack, never its belt. Below the surface a dwarf
    weighs the food it remembers on the surface, a climb away. A crop
    sprouts while fewer than twelve of its kind lie on the surface, not
    in the whole earth, whose caves hold hundreds of mushrooms of their
    own. Food on the surface is weighed only where the dwarf can walk to
    it. A memory of food weighs as food only once the food is ripe, so
    that a mind full of crops still growing keeps room for those ripe.
  - **The black box.** `watch`, a test run on purpose, plays the colony
    from one or more seeds side by side, or from a saved world, keeps
    for each dwarf its last records (task, needs, place and goal, the
    rules it weighed, its habit, the food it knows and what lies ripe,
    what it carries and grips), prints them when it dies, and saves the
    world at the ticks asked for.
- **Why:** The owner asked why a dwarf holds three roles, for a manager
  that measures how long jobs take, for trees on open ground and for
  wood worked into useful things until the colony strikes metal; and
  for troubleshooting that does not take an hour of play a question.
- **Consequence:** Wood is felled and worked: in an hour, by the seed,
  the colony fells three or four trees and makes planks, pegs, hafts,
  mallets, chairs, tables, benches and chests. Dwarves still starve:
  from three seeds, six, three and three of seven or so in the hour.
  The black box shows how: a dwarf a fifth fed hauls or sleeps rather
  than going to the ripe food it knows of, and once spent does not eat
  what it carries, which is left open.

### D-154 Word of the colony, wells, drinks and fruit, and growth by density

- **Decision:**
  - **Growth by density, from an earth that does not run out.** The
    colony's earth holds a thousand million of energy, more than its
    dwarves could draw down. Crops and mushrooms, on the surface and in
    the caves the colony reaches, sprout only where fewer than two grow
    within two tiles; there is no count of each kind, nor of each level,
    and no count of trees: a sapling takes root only with no tree beside
    it.
  - **Word of the colony.** At each look for a newcomer the colony is
    scored, from -1000 to 1000: half its dwarves' mood on average, a
    fifth more or less for whether they are fed and watered, a tenth for
    beds for all and for food in store, less three tenths for each death
    since the last look. What is said of it (`Renown`) goes a quarter of
    the way there each look, the first look all of it, and a migrant
    comes with a chance of its renown in a thousand times the odds;
    spoken ill of, none comes. No count of water, beds or food gates a
    migrant any more; children still come of content, fond pairs in a
    colony that does well.
  - **Wells.** While the pools on the surface hold less than half what
    they could, and none is marked, the plan marks a well on the free
    tile nearest the drafting table that cuts no way off, before all
    else once the mason's store has four blocks. A mason builds it as it
    builds a bed or a workshop: a pool, empty, that the earth seeps into
    as into a spring.
  - **Drinks hold water.** `Fill`, a common component: a thing that draws
    water from the earth once, until full, and never again. A kind's
    `Draught` says what water one holds full: the brewery's and the
    still's drinks, from 150 for spirit to 700 for beer and cider. Made,
    a thing holds the water of what it was made of besides, as it holds
    their energy, and fills the rest from the earth.
  - **Mouths sip.** A working mouth takes a sip of the water in what it
    holds into its body, as it takes a bite of its energy; what it holds
    is eaten up only once it holds neither.
  - **Fruit.** A tree bears fruit or not, as the tree that sowed it did;
    a third of the first do. Grown, now and then it drops a plum beside
    it, where fewer than two lie within two tiles, which ripens with
    energy and water both from the earth. The brewery presses three to
    juice that keeps their water. Plums are drawn anew.
  - **Thirst.** A thirsty dwarf with room to eat, a third of its fill,
    drinks a drink it carries, eats a fruit or juicy food it knows of,
    or has a drink from a store; and of what lies on a tile, it picks up
    the juiciest. Without room it does not: what it could not swallow
    would stay in its mouth, and it could not drink.
  - **Checks that take seconds.** Each of these has a scene of its own:
    a thirsty dwarf drinking the beer it carries and eating a plum; a
    full one going to the pool past a plum; a fruit tree dropping plums
    that fill with water; a well built while the pool is low. The black
    box runs only when asked for, and from a saved world, to look at a
    span that matters.
- **Why:** The owner asked that nothing be capped by a count, that the
  earth hold more than can be used, that growth be bounded by how thick
  it grows, that newcomers come by what is said of the colony, for wells,
  drinks that quench thirst and fruit, and for checks that are quicker
  and to the point.
- **Consequence:** In five minutes from four seeds the colony fares well:
  none dies, runs dry or lies spent twice running. A dwarf at no water
  with a full stomach once chewed food it could not swallow, its mouth
  never free to drink, which the room to eat ends.

### D-155 The colony at half pace, and a tick's clock on the web

- **Decision:**
  - **Half pace.** The colony plays thirty ticks a second, half the
    other games', and its chronicle tells the time at that rate. Ticks
    are as they were, so a "minute of play" in its code, 3,600 ticks,
    takes two minutes to watch; the speed keys play it faster still.
  - **A tick's clock.** The tick times its steps, for the order the
    systems run in across cores, by a clock the web does not have:
    `Instant::now` there panics, on the first tick, in every game. There
    each span is none, and the systems keep their order; on one core
    the order changes nothing.
- **Why:** The owner found the colony too fast to follow, and the web
  page black.
- **Consequence:** The web app runs again. `cargo xtask check` builds
  the web app but does not run it, which is how the panic got by.

### D-156 Names, not numbers; tests about one thing; the mind in parts

- **Decision:**
  - **Content by name.** The colony's build makes a constant for each
    kind of `kinds.ron` and each workshop of `workshops.ron`, by name and
    numbered as the world's generator numbers them, so that code names
    `LOG` or `MASON_BENCH` rather than counting to 467 or 2. What a
    vocabulary list says replaces lists in code: the roles that pass
    only to an heir (`heirs`), the place sets only the grown weigh
    (`grown_places`). Each task has a line of `data/minds/tasks.ron`,
    numbered by its place: the word the sheet says for it, the tile a
    body at it is drawn with, and whether it is `work`; the build and
    `worlds.py` read it, where they kept lists and maps of their own.
    Meanings written twice are written once: ripeness, the map's size,
    earshot, a core's share of jobs, the logs kept ahead.
  - **Tests about one thing.** A scene plays with only the systems a test
    names (`play_with`), or until what it is about comes to pass, at
    most so long (`play_until`), rather than at ticks picked around a
    dwarf's meals. A kernel test names the columns it fills (`Run`, in
    the test kit), each put where the system's descriptor says it reads
    or writes it, the rest empty, so that a column added changes no
    test; a system is found by its name, not its place. Scene tests name
    kinds, tasks, roles and topics, not their numbers.
  - **The mind in parts.** `tasks` is a folder: the ground and its
    levels (`ground`), how a mind chooses (`choice`), what it needs and
    remembers (`memory`), and the kernels and the mind itself.
  - **A world's checksum.** The black box ends with a sum of every word
    of every component; a change meant to change nothing is shown to by
    the same sum, from two seeds over five minutes, before and after.
- **Why:** The owner asked to take a hard look at the code with more
  creatures, things, recipes and features to come: numbers that mean
  content, tests that break for what they are not about, behaviour
  bound up in one function.
- **Consequence:** Adding a kind or a workshop moves no number the code
  depends on; a test that plays a scene runs what it is about and
  breaks only for that. Each place set of the mind is still worked out
  in one function, `mind`, of some 3,000 lines; declaring the simple
  ones in data is the next step (D-157).

### D-157 Creatures in data: bodies, blueprints and a mind for each species

- **Decision:**
  - **Bodies.** A creature's body and belongings are a file of
    `data/creatures`, each piece named and on one named before it: a
    part a limb, lending strength, and an organ; fat; a face; a thing of
    the catalogue, worn, inside or held; what the creature knows of a
    thing of its own. `worlds.py` makes the colony's first dwarves' parts
    of `dwarf.ron`, and writes it into the world as `Anatomy` entities,
    by which `arrive` makes newcomers, where it kept a table of its own;
    a test showed the data made the very newcomer the table did.
  - **Blueprints.** What the plan has built is a Blueprint: by the kind
    of mark it is built at, a workshop's site, a bed's place or a well's,
    the blocks it takes, and a well's water and seep, from
    `content/builds.ron` besides `workshops.ron`.
  - **A mind for each species.** The vocabulary lists the species; each
    has a minds file, `data/minds/<species>.ron`, compiled into rules,
    habits and senses marked with it, numbered after the species'
    before. A body's `Species` picks its mind; a body without one is a
    dwarf. The colony's dwarves, for its standing, its beds, its feelings,
    its roster and its count, are the bodies with no other species.
  - **The cave goat.** The first creature not a dwarf: its body four legs,
    a head with jaws that take what it grazes as a hand would, and a
    mouth; its mind to drink at pools, graze what grows ripe and rest
    where it stands; two on the colony's open ground, drawn anew. It
    needed no code of its own.
- **Why:** The owner asked that creatures and their behaviour be data,
  with more to come.
- **Consequence:** A creature that does what the colony's acts and places
  allow is a body file, a minds file and a sprite. A creature that needs
  a place set or an act no mind has yet still needs Rust; the simple
  place sets, things of a component, nearest, not taken, could be
  declared in data, and things could advertise what may be done at them.
  Five minutes from four seeds, with the goats grazing the colony's
  food, the colony fares as well.

### D-158 Trees and bodies in the catalogue and the creature files

- **Decision:**
  - **Tree kinds.** A tree is of a kind of the catalogue, `tree` or
    `plum-tree`, as its Tree's `kind` says, which its saplings take
    after. A tree kind's entity carries `Timber`, the kind and count of
    logs it is felled for and the ticks of work that takes at bare
    hands' pace, and, if it bears fruit, `Bears`, the kind of fruit.
    Felling and the grove read them, where they named three logs, three
    hundred ticks and the plum in code. Fruit crowds out fruit of its own
    kind. The wind still brings a plain tree, the one tree kind the code
    names.
  - **Physique.** What a body holds is in its creature file, `holds`:
    the body's energy, water and rest, fed and at most, and how often it
    sweats; each part's health, energy and water and how often it burns
    and sweats; the stomach's room; the fat's store. `worlds.py` makes
    the first dwarves and the goats of it, and writes the dwarf's into
    the world as a `Physique`, by which `arrive` makes newcomers, where
    the generator and `arrive` each kept the same numbers. The world it
    makes is as before but for that entity.
  - **Tests.** The scene tests name kinds, link modes, talk topics and
    notes by the colony's own names, not numbers; the test of mash's
    number went with the numbers it guarded.
- **Why:** The owner asked for fewer numbers in code, in favour of data,
  and for creatures in data (D-156, D-157).
- **Consequence:** A new tree is a line of the catalogue; a creature with
  another body chemistry is its file. The logs the colony keeps ahead
  stay a number of the mind's, three, a tree's worth as a rule.

### D-159 The simple sets of places in data

- **Decision:**
  - **Declared.** `data/minds/places.ron` declares the simple sets of
    places a mind weighs, a line each: the set it fills, the source it is
    found from, only the nearest so many if it says, whether the found
    thing is what the mind aims at, and the place sensors it fills, of
    `water`, `ripe`, `juice`, `free` and `suits` with the role it names.
    The pools, the food below and on the surface, the beds and the grown
    trees are declared there. `build.rs` makes the declarations a table
    in the vocabulary's own constants, so that a word it does not know
    fails to build. `tasks` fills every set of the table in one loop,
    where it had a block of code for each.
  - **Sources.** The vocabulary lists the sources `tasks` finds things
    from: the pools a mind can reach, the food it knows of below and on
    the surface, the beds, the grown trees. A new set of one of them, or
    a creature's own selection of one, is a line of data.
  - **When, in the rule.** The trees were found only while the dwarf had
    a hand to work and its work wanted logs that were short. That is now
    the rule's to say, by the sensor `logs_wanted` and `has_worker`, as
    every other rule says when it holds.
- **Why:** The owner asked for behaviour in data rather than code (D-156).
- **Consequence:** The black box gave the same checksum on two seeds over
  ten minutes with the table as with the code it replaced, the world
  being the same. Sets found in ways of their own, the stall, friends,
  the fallen, recipes, wares and deals, are still code; a new source is
  still a line of Rust.

### D-160 The Dwarf component is the Mind

- **Decision:** The component that holds what a body is doing, its task,
  whether it is at it, whom it aids, its tool and its work, is `Mind`,
  where it was `Dwarf`: goats have one too (D-157). Its schema starts
  again at version 1. The appearance, the generator and the tests name
  it so; comments that speak of a dwarf in a test still say dwarf. The
  colony's dwarves are still the minds with no other species.
- **Why:** The plan for creatures in data (D-156) named it so: the
  component was a dwarf's in name only.
- **Consequence:** Ten minutes from two seeds give the same histories
  as before. The black box's checksum moved all the same, since a
  component's id follows its name and the checksum folds the components
  in that order; it is to be compared only between worlds whose
  components have the same names.

### D-161 Things offer what may be done at them

- **Decision:**
  - **Offer.** A thing says what may be done at it by an `Offer`: the
    set of the minds' places it is one of. A pool offers `pools`, a bed
    built `beds`, a tree once grown `trees`. A kind of the catalogue may
    offer too, with `offers` in `kinds.ron`, for every thing of it lying
    loose: the beds a carpenter makes offer `beds` so. The generator
    writes the offers of the colony's first world; `craft` gives a well
    and a bed it builds theirs, and `grove` a tree the turn it grows.
  - **One source.** The minds' `offered` source gathers what offers a
    set, on the surface a climb away or on a mind's own level where it
    can walk to it, as the pools were (D-151). `places.ron` takes the
    pools, the beds and the trees from it, where `tasks` found each in a
    way of its own.
- **Why:** The owner asked for creatures and behaviour in data (D-156);
  a new thing to drink at, sleep in or fell is now its data.
- **Consequence:** Ten minutes from two seeds give the same histories as
  before. Beds below the surface, which the colony does not build, are
  now weighed on their own level, as pools are, where they were taken
  for the surface's. A new kind of thing to do is still a word of the
  vocabulary and a rule of a minds file; a sensor of a place no set has
  yet, still Rust.

### D-162 Each dwarf its own nature

- **Decision:**
  - **Temper drawn.** A newcomer's temper is drawn within its species'
    bounds, each drive as likely as any other between its least and its
    most, as `data/creatures/dwarf.ron` says under `nature`. The
    generator writes the bounds into the world, a `Natures` beside the
    species' Physique. It replaces the five tempers newcomers were dealt
    in turn (D-82). The first five keep theirs.
  - **Nature.** Each dwarf has a `Nature` besides:
    - **Knack.** A role it has a knack for. It works at 150 hundredths
      of its pace there: mining, building as a mason, felling as a
      woodcutter, crafting at a recipe of the role. It takes the role up
      before any other short of hands, and drops it last.
    - **Fumble.** A role it fumbles, at 70 hundredths. It takes the role
      up only when no other is short, and drops it first. It never
      fumbles its knack nor the role it comes for.
    - **Fare and loathing.** A food it relishes and one it loathes.
      Eating either lifts or sinks its mood by 150, besides what the
      food does. Hungry, it picks the one and passes the other over.
    - **Pastime.** A pastime it loves best, which gives it twice the
      joy.
    - **Strength.** Its strength, in hundredths of its species'. Its
      limbs lend that much of what its file says.

    The knack and fumble are drawn from the roles the colony calls for,
    but not the manager's nor those that pass only to an heir. The food
    and pastime come from the catalogue's kinds of each. The generator
    draws natures for the colony's first dwarves. A scene's dwarves have
    none, and are plain, so that only what a test sets apart differs.
  - **Children take after their parents.** A child's temper comes whole
    from one parent; its tastes in food, its pastime and its strength
    each from one or the other. Its knack and fumble are its own.
  - **In data.** Paces, mood and joy are settings of the systems that
    use them: `knack` and `fumble` in `dig` and `craft`, `relished` and
    `loathed` in `feel`, `favourite` in `unwind`. A mind weighs what it
    makes of a place's thing through a new place sensor, `liking`: 1 for
    the food it relishes, the pastime it loves or work at its knack, -1
    for food it loathes or work it fumbles. The minds file has liking
    weigh a third of its hunger more or less, half its boredom, and half
    the role bonus at a recipe. It picks what it likes, but never eats
    or plays for liking alone.
  - **Shown.** The sheet's Nature section names the temper in words
    (tireless to idle, kind-hearted to aloof, thrifty to free-handed,
    hardy to lazy), its build, its knack, fumble, fare, loathing and
    pastime.
- **Why:** The owner asked whether dwarves have preferences, traits,
  strengths and weaknesses, and to let each be unique.
- **Consequence:** No two dwarves are alike, and what one is good at
  bends what it takes up and how fast it works. The colony's histories
  differ from before. A dwarf with no Nature is as plain as before.
  Natures do not change with time yet: practice does not make a knack,
  nor a hardship a dislike.

### D-163 Things taken apart

- **Decision:**
  - **Ways apart, by hand.** `data/content/apart.ron` says, for each
    thing that can be taken apart, what it gives back. Each way is
    written by hand, not worked out from how the thing is made. A thing
    is taken apart where it is made, by the role that makes it, in about
    a third of the work. There are about 200 ways.
  - **Joined or shaped.** What a thing was joined of comes back whole: a
    handle knocked out of a head, a gem prised from its setting, a chest's
    hinges and lock, bricks off their mortar. Parts that stack (nails,
    pegs, straps, wire, beads) come back fewer, some bent or torn past
    use. What a thing was shaped of comes back as leftovers: a quarter to
    a half of the stuff that went in, the rest lost. Metal comes back as
    scrap, two to a bar; wood as offcuts; stone as rubble of its rock;
    glass as cullet, three to a lump; fired clay as sherds; cloth as rags;
    leather as scraps. Ten new kinds hold these leftovers. New recipes
    make stuff of them again:
    - five new metal scraps smelted to bars;
    - cullet melted to smoky glass;
    - offcuts burnt to charcoal;
    - sherds crushed into bricks in place of sand;
    - rags pulped to paper;
    - leather scraps cut into straps.

    A thing with less than a bar of metal and nothing joined to it
    (cups, needles, pens, plain rings) is not worth the work, and has no
    way apart.
  - **Chemistry.** An alloy parts only by chemistry. Electrum is parted
    with salt at the apothecary by a herbalist, its silver lost to the
    salt. Brass is parted in the smelter's fire, its zinc boiled away.
    Bronze, pewter and steel never part. Nor do food, drink, dye, ink,
    medicine, or the paint, gilding and thread worked into a thing.
  - **Parts wear.** The parts worth wearing have a life of 1,000 and no
    longer stack, so that each is worn alone: tool-handle, wooden-haft,
    bronze-gear, brass-spring, iron-hinge, glass-lens, brass-key and
    iron-lock. A part comes back as worn as the thing it came out of,
    plus the way's `wears` hundredths of its life. If that wears it
    through, the part is lost. A thing made of worn parts is made as
    worn as the most worn of them, if its kind wears. A worn part fetches
    less, as a worn tool does (D-142).
  - **When a dwarf takes a thing apart.** The thing must be spare:
    - the colony neither wants it nor makes more of it;
    - if the colony keeps the kind stocked, it holds more than its most;
    - it is not the tool the dwarf would keep: the fastest it carries for
      that workshop, and of those the least worn.

    Something the colony works at must want one of the parts, and the
    thing must be in the dwarf's pack or the workshop's store. A part a
    thing on hand would give counts as obtainable, so work that waits
    only on that part is worth doing. The minds weigh taking apart as
    crafting. The parts and leftovers are set down where the dwarf works,
    and haulers carry them to the stores that take them.
  - **Recipe v6** gains the second and third things a way gives, whether
    it takes `apart`, and how it `wears` its parts.
- **Why:** The owner asked whether things can be torn apart: assembled
  things into their parts, melded ones only by smelting and chemistry.
  Some is to be lost, a half to three quarters, and parts are to come
  back more worn. Each way is to be designed by hand.
- **Consequence:** What the colony no longer uses goes back into what it
  makes, at a loss, and parts wear out over their reuse. Handles, hafts,
  gears, springs, hinges and lenses no longer stack, so a pack holds
  them one to a place. The colony's histories differ from before.
  Stocked goods and decor are taken apart only past their most, which
  is rare.

### D-164 What dwarves own, the treasury and wages

- **Decision:**
  - **Owners all can see.** A thing a dwarf owns carries an `Owner`;
    a thing without one is the colony's. What lies inside an owned
    container, a purse, a pack, a chest, is its owner's too. A dwarf's
    purse, pick, pack, belt and pastime start as its own. A thing passes
    to another when its owner puts it into the other's hand, pack or
    purse, given or sold. The `mine` memory (D-78) stays: a dwarf still
    remembers where its things are, and may lose them.
  - **Gold is the colony's.** Coins struck from ore lie loose and are
    hauled into the colony's coffer, a stone coffer with a slot that
    anyone may pay into, locked to all but the treasurer, who carries
    its key. Dwarves no longer gather loose coins; a dwarf puts coins in
    its hand into its purse.
  - **Accounts.** Each dwarf has an `Account` with the treasury: what the
    colony owes it, or, below nothing, what it owes. The treasurer pays
    what the colony owes: coins taken from the coffer and put into the
    dwarf's purse, itself too. A dwarf that owes pays it into the coffer
    through the slot. Each is a price paid, as at the stall (D-138).
  - **Wages.** Each tick a dwarf works for the colony counts. At each
    payday, a minute apart, the treasury shares out the gold in its
    coffer that it does not already owe, less what it keeps in reserve,
    by the work done since the last. It can never pay out more than it
    holds.
  - **What a dwarf makes for itself** is its own: a thing it keeps that
    is not of a stack nor a bed: a pick, a tool, a ring. That work earns
    no wage, and it owes the colony what the makings were worth.
    Materials, bars and blocks, are the colony's, and smelting is work
    for a wage.
  - **Tax.** Of coins one dwarf pays another, the payee owes the colony
    the tax.
- **Why:** The owner asked that dwarves own things and build wealth,
  from wages and from what they make; dug gold goes to the colony, and
  the digger earns a wage for its work.
- **Consequence:** An architect working alone digs less in a while, as
  a poorer dwarf crafts more to sell. The colony's money moves through
  the coffer, so a colony without a treasurer pays nobody.

### D-165 Votes and offices

- **Decision:**
  - **Rates by vote.** At the start, and each term after (ten minutes),
    each grown dwarf would have a rate as its interest goes, and the
    colony takes the middle, the lower of two, which no majority would
    overturn:
    - the **tax**: a dwarf would tax as much of what one dwarf pays
      another as the share of its living its wages are, but never more
      than half, what it would keep of its own earnings;
    - the **reserve**: as thrifty as it is, within its kind's bounds;
    - the **rent** (D-169): as much as the share of its rent that it is
      paid rather than pays, at most half;
    - the **fine** (D-170): the more it cares for others.
  - **Offices by regard.** Each grown dwarf votes for the dwarf it feels
    warmest to, the most votes win, and of equals the holder keeps it:
    a treasurer, then a judge of the others. An office whose holder has
    died is filled at once.
  - **Keys cut anew.** A key `Opens` the lock it was cut for, and a lock
    opens only to its key. A new treasurer has the coffer's lock changed:
    the old key opens nothing, and a new one is cut into its pack.
- **Why:** The owner asked how the colony manages its funds together,
  by a societal system that is not arbitrary.
- **Consequence:** Tests set a rate through the dwarves' accounts and
  tempers, as the vote at the start would otherwise undo it.

### D-166 Clothes and jewellery worn

- **Decision:** A kind to wear has a `Garb`: where on the body it is worn,
  of twelve places, one thing on each, and its finery. A hand puts a
  thing on its own body to wear it, and takes it off again (grasp). A
  dwarf puts on the finest thing it carries for each place it wears
  nothing on, hanging its tool on its belt or in its pack first. What it
  wears lifts its mood by its finery each tick. A thing it would wear is
  a use, so worth more to it, and with coins to spare it asks aloud for
  the finest it could wear and can pay for, of what there is or could
  be made, so that crafters make it to sell.
- **Why:** The owner asked that dwarves own clothes, jewellery and gems.
- **Consequence:** A worn thing is no longer carried, so a dwarf never
  sells what it wears.

### D-167 Chests of one's own

- **Decision:** A kind that `Holds` things, a chest or a cabinet, is
  made with room in it. A dwarf carrying things of its own it has no use
  for now (keepsakes) puts them away in a chest of its own; with none,
  it buys one of the colony's lying about, at its worth, charged to its
  account, the nearer and cheaper the sooner, and one in its home first
  (D-169). A chest made with a lock has a key cut for whoever owns it,
  and cut anew when it passes to another. Haulers leave owned things
  alone.
- **Why:** Dwarves cannot carry all they own; they need somewhere to
  keep it.
- **Consequence:** A chest bought where it lies stays there.

### D-168 Rooms

- **Decision:** A room is floor walled in all round by rock and by
  doors. The society system finds them from each door each second: a
  side of a door that floods no further, with no hole or stair in it,
  and is not the larger side, is a room, known by its first door. A
  room is worth its floor, a coin a tile, and what lies in it. With
  fewer rooms, and rooms marked, than grown dwarves, the architect plans
  a bedroom on the first level: a doorway in rock beside the colony's
  floor, a room three by three beyond with rock all round it, and a bed
  in its middle; the rock round rooms and rooms marked is never dug. A
  stone door, of two blocks, is built in the doorway once it is dug,
  after the workshops.
- **Why:** The owner asked that the architect plan rooms: spaces walled
  in, with at least one door.
- **Consequence:** A door may be built before its room is all dug; the
  room grows as it is. The plan digs bedrooms between its corridors.

### D-169 Homes: rent, sale and landlords

- **Decision:** Whose a room is, is its door's `Owner`; who rents it,
  its door's `Lease`. At each payday:
  - rent is paid: the tenant owes it, a landlord is paid it less the
    tax, the colony keeps the colony's; a tenant who then has less than
    nothing is put out;
  - a dwarf with no home, the richest first, buys the finest of the
    colony's empty rooms it can pay for, or rents the finest empty room
    whose rent its last wage pays;
  - a tenant of the colony's that can pay for its room buys it;
  - a dwarf with a home of its own and coins enough buys the cheapest
    empty room of the colony's to let, while any has no home.

  The colony asks its voted rent of what a room is worth, each payday;
  a landlord as much, more the more there are without homes than empty
  rooms. A bed in a room another lives in is that one's own.
- **Why:** The owner asked that dwarves own or rent rooms, and that
  dwarves may be landlords.

### D-170 Theft and justice

- **Decision:** A dwarf may take another's thing lying loose, or in a
  chest lying loose that is not locked against it. It weighs what the
  thing is worth to it against the fine, as likely as it is to be
  caught (sure if any sees it, or else as often as the judge convicts,
  even odds before any theft), as dear to it as a price, and against
  its conscience, the more it cares for others. A theft taken from its
  owner is counted; seen by others within sight on its level, it is a
  `Crime`. The judge goes to a thief seen, and beside it tries it: the
  thief pays the victim the thing's worth, and the colony the fine, its
  voted share of the worth; the thing is then the thief's.
- **Why:** The owner asked that thefts may happen, prevented by locks or
  deterred by a justice system.
- **Consequence:** A theft of a stack, coins or gems from a chest, goes
  unnoticed: only things with an owner of their own are known stolen.
  There is no cell; a thief works its debt off through its wages.

### D-171 Heirs

- **Decision:** What a dead dwarf owns passes to its living children,
  eldest first, each thing in turn; with none, to its living parents;
  with no kin living, back to the colony. What the colony owed it is
  shared among its heirs; what it owed dies with it. An heir carrying
  no key to a chest it inherits has one cut.
- **Why:** The owner asked for inheritance, so that wealth passes down.

### D-172 Coins minted, gold deep, rooms walled on open ground

- **Decision:**
  - **Coins are minted, not dug.** Mining ore leaves a lump of it and no
    coins. A smith mints coins at the mint, a workshop of three blocks,
    from bars: three of a copper bar, five of bronze or brass, twelve of
    silver, thirty of gold. Minted coins go straight into the colony's
    coffer, while it holds fewer than sixty. With an empty coffer the
    architect sites the mint first, then what smelts the bars it mints
    of.
  - **Gold is rare and deep.** Gold ore is found only from the fortieth
    level down, one lode in seven or eight; near the surface the common
    ores, copper most.
  - **Coins lying loose** are gathered by a miner into its pack as it
    mines, and brought to the coffer as work of its own, not as dues.
  - **Rooms on open ground.** Where no rock is left to dig a bedroom
    into, the architect marks one on free floor: walls round a room
    three by three, each built of a stone block, solid, a door on the
    side nearest the colony, and a bed in its middle. A built wall walls
    a room as rock does. Walls are built after workshops, doors last.
  - **Wants that can be met.** A dwarf asks aloud for a pick, a tool, a
    pastime or a thing to wear only if there is one, or a built workshop
    could make one now of what there is.
- **Why:** The owner asked that digging not drop coins, that coins be
  minted, of baser metals at first, and that gold ore be rare and deep.
  Watching the colony showed coins struck below never reached the
  coffer, no bedroom fit in the surface's ragged outcrops, and every
  dwarf wanted only a pick none could make.
- **Consequence:** The colony pays no wages until it has a mint and a
  smelter and has smelted copper; in forty minutes of play it minted
  some thirty coins. Building a walled bedroom takes fifteen blocks.

### D-173 Migrants paid, blocks found, loads fetched from below

- **Decision:**
  - **Migrants and children** come with an account with the treasury,
    and their purse, pick, pack, belt and the rest their own, as the
    founders' are.
  - **Blocks lying loose.** A builder short of blocks fetches them from
    the mason's store, or else from blocks lying loose on the first
    level, the nearest with as many as it lacks; and the plan counts
    them with those in the store.
  - **Loads from other levels.** A hauler weighs, besides the nearest
    three loads on its own level, the nearest three on other levels a
    stair or a hole joins to the first, each a climb away by how many
    levels, so that ore and coal dug below come up to the smelter.
- **Why:** Watching the colony showed migrants never paid, stone blocks
  dropped by the bedroom left lying for forty minutes while its door
  waited, and the mint starved of copper while its ore lay where it was
  dug, levels below.
- **Consequence:** A thing on the level below may still be taken up
  through the floor by a dwarf standing over it, as before.

### D-174 Purses are made, and hands are alike

- **Decision:**
  - **No purse at birth.** A dwarf is made, and the founders start, with
    no purse: it keeps its coins in its own pack. A purse is a thing like
    any other, made at the tannery of leather or at the tailor's table of
    cloth, holding things, and its maker's. A dwarf with coins and
    nothing but its pack to keep them in values a purse as a use, and
    asks for one aloud, after any tool, pastime or finery it lacks, once
    it can pay for one that is or could be made now.
  - **Where coins are kept.** A dwarf's coins are those in the purses and
    packs it carries; it pays from them, and what it is paid, a wage, a
    price, coins in its hand, it puts in a purse of its own it carries,
    or else its pack. A seller is paid into its purse or pack; the
    treasurer pays a dwarf into its purse or pack; the treasury counts a
    dwarf's coins in every container it owns.
  - **Hands alike.** No hand keeps a purse. Each hand is as able as
    another: the one that holds something works with it, or else the
    last; the rest rest. A dwarf with one hand left works with that; with
    none, it holds nothing.
  - **Paying through.** A dwarf with a price agreed and coins in hand
    pays them before it turns to aught else.
  - **No coins gathered.** Coins lying loose are hauled to the coffer, as
    any load, not gathered by miners into their packs, where they would
    be mixed with their own.
  - **Reach.** A hand takes nothing lying on another level, however near;
    a test now shows it, as grasp already had it (D-116).
- **Why:** The owner asked that purses be made as other things are, that
  a dwarf may keep its coins in something else, a pack, that dwarves
  not start with purses, that both hands be alike, and that nothing be
  taken through a floor.
- **Consequence:** A dwarf's pack holds its coins in one of its six
  places. The thing taken through a floor, seen watching the colony,
  was fetched by the stair (D-173).

### D-175 What is carried and should not be: blocks, coins, skins, pegs

- **Decision:**
  - **Blocks put back.** A dwarf carrying stone blocks it is not
    building with takes them back to the mason's store, a task of its
    own (`return`), weighed as work by the way there. The blocks are
    then where the next builder looks for them.
  - **Coins kept.** A dwarf too burdened to bear its pick lightens its
    pack of what it gathered, never of its coins.
  - **The skin it drinks from.** It never offers to sell the waterskin it
    drinks from, as it never offers its tool or purse; a second one it
    may.
  - **A batch, then no more.** A thing it keeps and makes for its own
    sake (one the trader buys, or one asked for aloud) it makes no more
    of while it carries a batch, or as many as a recipe worth working
    takes, if that is more. Before, such a thing was made without end.
- **Why:** In the two-hour run, builders kept the blocks they fetched
  after the build was done. Blocks ended scattered two to a pack, the
  store stood empty, and the mint and the doors waited. Burdened miners
  dropped their coins, which were found lying on deep levels. Dwarves
  offered their only waterskin. Two carpenters carried 362 wooden pegs
  between them.
- **Consequence:** Scene tests show each case: blocks back to the store
  (and kept with no mason's bench), coins kept while stones are put
  down, a stair's leftover block returned. A unit test covers the batch
  rule (`tasks::choice::carried_enough`). No scene reproduced the
  waterskin offer, which needs a heard bid; the change is the one
  condition.

### D-176 Sandstone and basalt square to plain blocks

- **Decision:** The mason squares sandstone (upper levels) and basalt
  (deep levels) into plain stone blocks, as it already did granite,
  limestone and gneiss.
- **Why:** Building takes plain blocks only. A colony whose levels yield
  sandstone or basalt besides plain stone had fewer ways to them than
  the strata allow.
- **Consequence:** Data only (`data/content/recipes.ron`).

### D-177 A room is closed before the next is begun

- **Decision:** In the building order, a room's door comes with its
  walls, in the plan's order, after beds and workshops, instead of all
  doors after all walls (D-168).
- **Why:** In the run, two bedrooms had all their walls but no doors:
  the blocks went to the next room's walls first and none were left.
  Neither counted as a room after two hours.
- **Consequence:** A room is whole, and counts, as soon as the blocks for
  it are spent. A scene test with blocks for one wall and one door shows
  the door built, not the next room's wall.

### D-178 A dwarf with a trade and no workshop asks for one

- **Decision:** When the architect picks the next workshop to site
  (D-144), each dwarf whose every recipe is worked at a workshop the
  colony lacks asks for the first thing its trade makes there, at a
  coin, the least it could bid. This counts with the wants dwarves say
  aloud.
- **Why:** In the two-hour run, migrant cooks idled for most of an hour
  with no hearth. A dwarf with no work at hand bids for nothing, since
  it has no work to want things for, so the workshop that would give
  it work never won.
- **Consequence:** `plan::idle_wants`, with a unit test. A coin is the
  weakest want there is, so a workshop whose work other dwarves ask for
  aloud still comes first. Among workshops nobody bids for, those with
  idle hands come before the rest.

### D-179 A ware handed over from the hand that holds it; nothing of another's offered

- **Decision:**
  - **The holding hand.** A seller paid in full hands the thing over
    with the hand that holds it, if one does, else its last hand.
  - **Only its own.** A dwarf offers to sell nothing another owns.
  - **A deal it can finish.** A buyer that has paid is held to the deal
    (D-174) only while its seller is on its own level, where it can come
    to it. With the seller gone to another level, it is free to see to
    its needs, and what it paid is lost, as with a seller who never
    hands over.
- **Why:** In the iteration's second run a miner held a limestone it
  had sold in its first hand. Its last hand reached for it, could never
  take it from the other, and tried again every tick. The buyer, paid
  in full, was held to the deal (D-174) and died of thirst beside it.
  Hands became alike in D-174, but the hand-over still used the last
  hand. The same run showed the treasurer offering the colony's coffer
  key for a coin. A third run showed a buyer, paid up, following its
  seller to a level it could not reach, and dying of thirst there.
- **Consequence:** `tasks::choice::handing_hand`, with a unit test, and a
  scene test with an A/B case for a thing the colony owns. The miner
  that held the ware could not be set up in a scene (a miner holding
  something other than its pick sets it down), so the hand rule is
  tested on its own. A scene, `deal-apart`, shows a paid-up buyer handed
  its ware by a seller beside it, and freed when the seller is on the
  level below. A buyer whose seller stays on its level and never hands
  over would still wait; no such case is known.

### D-180 A pick wanted is one the colony can come by

- **Decision:**
  - **Not another's.** The pick or tool another dwarf works with is not
    there to be had when a dwarf weighs what it may ask for aloud: it is
    never offered (D-175).
  - **Made in turn, of enough.** What a dwarf may ask for is what there
    is, or what the built workshops could make of what there is, in
    turn, and not only in one step (D-172). A recipe counts only if
    there are as many of each making as it takes, or the making could
    itself be made.
  - **Soonest first.** Of the picks and tools it would gain from, it
    asks for the one the fewest makings away, and of those the one it
    would gain most from.
  - **Gain alike.** A tool's gain is how much faster it works than with
    what it carries for that workshop, as a pick's is over its own pick
    and as what it is worth to it already reckoned it; before, a tool
    counted its whole speed.
- **Why:** In the two-hour run every miner whose pick wore through
  asked for a steel pick for two hours. The only one was the architect's
  own, which it would never sell, so the want could not be met, and
  since a smith makes a pick only for one who asks for it (D-142), no
  copper pick was ever made, though the colony had copper, coal and
  handles. Letting the want reach further showed two more faults: one
  steel bar lying about made a steel pick, which takes two, seem at
  hand; and miners asked for a joiner's mallet (125 at the carpenter's
  bench, where they may make stone picks) over a copper pick (110 over
  bare hands).
- **Consequence:** Three scene tests in `scenes::wear`, on the new scene
  `pick-want`: another's steel pick is not asked for, a spare one lying
  loose is; one steel bar is not enough, two are; a pickless miner asks
  for a pick before a mallet. In the run, every pickless miner asks for
  a copper pick.

### D-181 The world ends in rock

- **Decision:** Every tile of a chunk past the edge of a world's map, on
  every level, is solid rock, as tiles no chunk covers already were.
  `scripts/worlds.py` writes it so for the colony and its scenes.
- **Why:** The colony's map is 40 by 30, but chunks are 16 by 16, so its
  chunks ran on to 48 by 32, and the tiles past the map were open
  ground. Walking went by the chunks, while the paths a dwarf weighs, the
  plan and the digging are bounded by the map's width and height. In a
  run a woodcutter walked out to the 41st column, found no way back to
  water and died of thirst there.
- **Consequence:** A test (`colony::the_ground_past_the_colonys_edge_is_rock`)
  checks every chunk tile past the edge. No scene test changed.

### D-182 What work wants is hauled first

- **Decision:** A hauler weighs, of the loads on its own level and of
  those on other levels, the loads of what work worth doing takes (what
  the colony's worthwhile recipes take, in turn, D-137) before the rest;
  of each, the fewest levels away, then the nearest, as before (D-128,
  D-172). It still weighs three of each.
- **Why:** In every run of the iteration, coal lay on levels three to
  five for two hours, while the smelter on the surface held copper ore
  and no coal. A hauler weighed the nearest three loads on other levels,
  and the levels nearer the surface always had loads, stones and stalks
  nobody needed, so the coal was never among them. With no coal, no
  copper was smelted, no coins were minted and no copper pick was made.
- **Consequence:** `tasks::choice::load_order`, with a unit test. A load
  nothing wants waits while there are loads work wants. A miner still
  gathers into its pack what any worthwhile work takes, since any dwarf
  works any worthwhile recipe (D-137): a change to gather only its own
  trade's makings broke six scenes where miners dress stone and was not
  kept.

### D-183 Made for itself, until it has one

- **Decision:** What a dwarf makes for its own sake (D-137), a pick or
  tool faster than its own, a stool to stand on, and what they take, it
  makes no more of once it carries one, or as many as a worthwhile recipe
  takes, if that is more.
- **Why:** Such recipes were left out of the batch rule (D-175), so that
  a pick nothing takes would still be made, and so were made without
  end. In a run a cook made 48 pegs in two minutes at the carpenter's
  bench, one batch after another.
- **Consequence:** `tasks::choice::carried_enough_for_me`, with a unit
  test. It is not the whole cause: in the iteration's final run two
  dwarves still carried over a hundred pegs each. What else makes or
  gathers them is left for the next iteration.

### D-184 Food it can get to, eaten from the hand that holds it

- **Decision:**
  - **Food it can walk to.** A dwarf below weighs the food it remembers
    on the surface only where one coming up a stair can walk: the tile,
    or one beside it, in a region of the surface a stair down is in or
    beside. With no stair on the surface, all of it, as before.
  - **The hand that holds the food.** Eating, a dwarf works with the hand
    that holds food, if one does, so that the food reaches its mouth
    whatever the other hand holds. Otherwise the hand it works with is
    as before (D-174).
- **Why:** In the iteration's last runs three dwarves died. A miner on
  the first level, thirsty, chose a plum it remembered on the surface,
  in a tile shut in by two trees and rock, over the pool fifteen tiles
  off on its own level; it could find no way there, stood still, and
  died of thirst. A smith that had sold a mallet held it in one hand and
  a plum in the other: the hand it worked with was the mallet's, which
  never reached its mouth, and it starved holding both; its buyer, paid
  up and held to the deal while the seller stayed on its level (D-179),
  died of thirst beside it.
- **Consequence:** `tasks::ground::{stair_regions, up_to}` and
  `tasks::choice::working_hand`, each with a unit test. A buyer held to a
  deal its seller does not finish is still held while the seller is on
  its level; with the seller able to eat, the case that showed it is
  gone, but the rule stands open.

### D-185 Another recipe at the same bench is another task

- **Decision:** A dwarf crafting weighs another recipe at the workshop it
  works at as a change of what it does, as it weighs another workshop:
  what it does is the recipe it makes, there, not only the place. On
  choosing it, it makes that recipe from then on.
- **Why:** The pegs piled up in packs (iteration 2's Next #2) because a
  choice to craft counted as what the dwarf was already doing whenever it
  was at the same workshop. A miner wanting a joiner's mallet made the
  twelve pegs the bench's work took, then chose the mallet at the same
  bench; that counted as the same, so the recipe it made stayed pegs, and
  it made pegs of every plank it carried, 96 of them. The batch rules
  (D-175, D-183) were right but never reached.
- **Consequence:** `Choice::same` compares the recipe for crafting, and
  the choice a dwarf weighs against carries the recipe it makes; a unit
  test (`tasks::choice`) and a scene test on `pick-want` (six planks and a
  haft: 12 pegs, not 72). In the run that followed, the largest pile of
  one kind any dwarf carried fell from 139 pegs to 16.

### D-186 The colony counts wages paid and coins traded

- **Decision:** The colony's `Polity` keeps two running counts: the coins
  its treasury has credited as wages at each payday, and the coins one
  dwarf has paid another, a price, rent or a deal. The look viewer's
  `score` shows both.
- **Why:** The scorecard could not tell whether the economy moved at all
  (iteration 2's Next #5): coins in the world and in the coffer say what
  there is, not what changed hands.
- **Consequence:** `Polity` is version 2. Two scene tests in
  `scenes::treasury`.

### D-187 A ware handed over into the pack, or else a free hand

- **Decision:** A seller paid in full hands the ware into the buyer's
  pack if it has room for it (a place free, or a stack of its kind to
  join), or else into a hand of the buyer that holds nothing. A buyer
  that could take the ware in neither way is not held to the deal
  (D-174, D-179).
- **Why:** In the iteration's second run two dwarves died held to deals.
  Each had paid for a ware its seller stood beside it holding, but its
  pack was full (six places: coins, a waterskin, a key cut into it when
  it became treasurer, and odds and ends). The hand-over into the pack
  failed every tick, and the buyer, paid up and held, starved beside
  the seller (iteration 2's Next #4).
- **Consequence:** A scene test in `scenes::trade`: on `deal-apart` with
  the buyer's pack full, the hammer it bought goes into its hand. What it
  does with the ware then is its own; a dwarf at work sets down what it
  holds.

### D-188 A full pack emptied at the store that takes its load

- **Decision:** A dwarf whose pack has no place left takes a load out of
  it to the store of the workshop that takes it, as a haul whose load it
  takes up where it stands: what it gathered or was left with for the
  colony's work, not a thing it owns, its coins, a key nor blocks it
  builds with (D-175); of those, first what its own work would not take.
  With its pack full, mining no longer comes first for it (D-150), as
  when it is hungry (D-151); and emptying its pack is the rest of the
  gathering it was doing, so it counts as keeping on at it (the
  `inertia` setting): the rule `empty its pack`, on the place set
  `unload`, scores `work + keen + inertia`.
- **Why:** In the iteration's runs every dwarf's pack filled in the first
  half hour with odds and ends: pegs, hafts, planks, ores, scrap, bars,
  keys. A full pack gathers nothing more, so the coal and ore that
  miners dig below lay where they fell (no coal reached the surface in
  40 minutes of the third run, and no copper bar was smelted), and a
  ware bought could not be handed over (D-187). Nothing ever took a
  thing out of a pack but crafting, so a dwarf carried what it gathered
  for good.
- **Consequence:** A scene test in `scenes::work` on `pick-want`: with a
  full pack, the miner takes its stone to the carpenter's bench, which
  takes stone; with the pack one place larger, it keeps it. A deep miner
  with a full pack now climbs to the surface with a load, which is how
  what is dug below comes up; the climb is the cost.

### D-189 What it would make its own pick of is kept, and what it put away is counted

- **Decision:**
  - **Not put away.** A dwarf does not put away in its chest (D-167) a
    thing of its own that a recipe worth making for itself (D-183), a
    pick or tool faster than its own or a stool, takes: it has a use for
    it now.
  - **Put away is made.** Whether a dwarf has made enough of a thing
    (D-175, D-183) counts what lies in its own chests with what it
    carries: what is in a chest of its own is its own (D-164).
- **Why:** In the iteration's first run every founder's pick wore through
  in the first fifteen minutes. Each wanted a stone pick, a haft and two
  stones at the carpenter's bench, and made two hafts of a plank; the
  hafts were its own and of no use to it that moment, so it put them away
  in its chest, carried none, and made two more. At two hours Masa's
  chest held six stacks of hafts and Torgun's seven, while neither ever
  had a haft and two stones in hand at once (iteration 3's Next #4).
- **Consequence:** Two scene tests in `scenes::chest`, on `pick-want`: a
  pickless dwarf keeps its haft where one with a pick puts it away; two
  hafts in a dwarf's own chest stop it making more. A dwarf still does
  not fetch from its chest what it put away there.

### D-190 No bar minted that a thing asked for aloud takes

- **Decision:** Coins are worth minting (D-172) only of a bar that no
  thing asked for aloud, made at a workshop the colony has, takes. While
  a dwarf asks for a copper pick, copper bars go to the anvil, not the
  mint; once nobody does, the mint takes them again, while the coffer
  holds fewer than its most.
- **Why:** In the two-hour run no pick was made: every miner asked aloud
  for a copper pick, three copper bars and a handle at the anvil, but
  each bar smelted was minted as soon as a smith carried it, since the
  mint takes one bar and the coffer, paid out in wages, never reached
  sixty (iteration 3's Next #1). A tool asked for is a need of the
  colony's work; coins it mints only of what is spare.
- **Consequence:** `tasks::mind` (`aloud_takes`). A scene test in
  `scenes::treasury` on `pick-want`: a smith with three copper bars by a
  mint mints them while the other miner has a steel pick, and makes a
  copper pick while it asks for one. The coffer fills more slowly while
  picks are wanted. With this iteration's changes the first seed mints
  within five minutes, so the many-seed test
  (`colony::the_colony_fares_well_across_seeds`) now checks that no coin
  is lost, not that none is made, which held only while no mint ran.

### D-191 Doors of every way are built, and a walled room waits for its stone

- **Decision:**
  - **A door's blueprint.** The blocks building a mark takes are its
    kind's blueprint's; only a workshop's site looks its blueprint up by
    what it marks, the workshop. A door's mark says the way into its
    room, and was looked up by that way, so that only a door facing up
    had a blueprint; any other took more blocks than there are.
  - **A door is its room.** The plan counts a door built as a room,
    whole or not, with the rooms and the doors marked, against the
    grown dwarves: a door built before its room is dug or walled no
    longer leaves the colony short of a room it has begun.
  - **Stone first.** The plan marks a bedroom walled on open ground
    (D-172) only once the mason's store has the blocks its walls and
    door take, as it does a workshop (D-144) and a well (D-157), by the
    blueprints of the wall and the door. Without them, it marks rock to
    dig for stone, as it does with nothing else to do (D-150).
- **Why:** No room was ever made in four iterations. In this one's
  second run, mining stopped at ninety minutes: the plan, short of
  rooms, marked a walled bedroom at each spell of drafting, three
  outlines in all, with no blocks to build them, and so never reached the
  step that marks rock to dig. With nothing marked, no miner mined, so
  no stone came to make blocks of. A scene showed a door marked facing
  down never built with blocks to hand (iteration 3's Next #2; D-177's
  guess that the blocks went elsewhere was not the whole cause).
- **Consequence:** `blocks_for` in `lib.rs`; `Survey::wall_blocks` and
  `door_blocks`. A scene test in `scenes::room` builds a door facing
  down; the plan's unit test for a walled bedroom marks none with
  sixteen blocks and marks it with seventeen; the bedroom scene test now
  sees as many doors as grown dwarves, not one.

### D-192 A home before a workshop nobody asks for, walled where the floor stays joined

- **Decision:**
  - **Rooms first.** While the colony has fewer rooms, rooms begun and
    rooms marked than grown dwarves (D-191), the plan sites only a
    workshop whose work a dwarf asks for aloud (`plan::wanted_aloud`), or
    the mint while the coffer is empty (D-172). A workshop only an idle
    trade asks for, at a coin (D-178), or one nobody asks for at all,
    waits until every grown dwarf has a room; its blocks go to the rooms.
  - **Five by five.** A bedroom built on open ground (D-172) needs its
    room and its walls, five by five, free, where the floor round it stays
    joined with it walled in (`Survey::joined_round`), and its door on a
    side with floor outside it. Before, it needed seven by seven free, the
    way round it too.
- **Why:** No room was made in four iterations (iteration 4's Next #2).
  Each block the mason squared went into the next workshop, as those
  nobody works at were sited by D-178's coin or, wanting none, by the
  first the store had blocks for, so the store never held a bedroom's
  seventeen. The surface's outcrops are too small to dig a bedroom into
  (five by five of rock), and trees and things lying about left no seven
  by seven of free floor on the surface, so a walled bedroom was never
  marked even with the blocks for it.
- **Consequence:** Two scene tests in `scenes::plan`: `plan-pair` with
  the mason's bench a forge and three blocks lying loose sites a workshop
  of them with a door each for its two dwarves (`Scene::housed`), and
  none without; the test of a builder fetching loose blocks now houses
  its dwarves first, as does the test of a loose stone hauled, and of a
  stone hauled up a stair, whose dwarves would otherwise dig a bedroom
  whose stones are hauled first. Unit tests: `wanted_aloud`, and
  `joined_round` on a corridor. The unit test of a walled bedroom now
  has its drafting table solid, and the room nearer it, at (4, 3) with
  its door on the left, where before it was at (4, 4): the expected
  place changed with the rule. A bedroom dug into rock on a level below
  the surface was tried and not kept: builders build only on the first
  level, and the doors marked below were never built.

### D-193 Every tile of rock leaves a stone

- **Decision:** A tile of rock dug leaves a stone, every one
  (`stone_odds` 1 in the composition and in `dig`'s default), not one in
  four.
- **Why:** The strata promise that blocks to build with never run short
  (D-150); with one tile in four leaving a stone, and four in ten of
  those plain, the colony squared some twenty blocks an hour, all of
  them spent on workshops and stairs, and none on rooms. A tile of rock
  dug out is rubble: that each leaves a stone is the physical case.
- **Consequence:** More stone to haul and dress: miners and architects
  dig fewer tiles in a scene's time, as they see to the stone. Tried in
  iteration 4 and put back for eleven scene tests; their expectations
  change here, each because more stone is dug, and none weakened:
  - `mined_ore_leaves_a_lump_and_rock_a_stone_but_never_coins` (renamed
    from `..._now_and_then_a_stone_...`): four stones from four tiles,
    not one;
  - `a_dwarf_dresses_stone_into_blocks_while_the_masons_store_has_room`:
    15 blocks dressed, not 5; with its store full, 15 stones hauled in,
    not 7;
  - `with_fewer_beds_than_dwarves_a_dwarf_makes_a_stone_bed...`: 7
    blocks, not 5, and 10 with a bed each, not 7 (three stones still go
    into the bed);
  - `only_an_architect_draws_the_plan...`: the architect digs 5 tiles in
    1,500 ticks, not 11, and a miner 11, not 18;
  - `a_dwarf_with_nothing_to_mine_below_climbs_to_the_cave...`: looked
    for as it goes up within the same 1,200 ticks, not where it is at the
    end, as it comes down now and then to work;
  - four tests checked a thing gone by its slot, and a stone dug took the
    slot once the thing was eaten or drunk: they now check the slot holds
    the thing's kind (the mushroom and the beer in `scenes::needs`, the
    mushroom below in `scenes::work`);
  - `what_a_dwarf_put_away_in_its_chest_counts_as_made`: the hafts made
    count those in the stone picks made of them, now that the other
    dwarf digs the stone for one.

### D-194 The old key is handed in

- **Decision:** When a lock is changed, for a new treasurer (D-165) or a
  chest's new owner (D-167), the key that opened it is handed in and
  cut again for the new holder: it is gone from where it was, and the
  new key is in the new holder's pack.
- **Why:** Each new treasurer and each chest bought had a key cut from
  nothing, and the old one stayed in its holder's pack opening nothing:
  23 keys at the end of iteration 4's run, 22 of them opening nothing
  (iteration 4's Next #3). The key passes from one holder to the other
  at the vote or the sale, which is not walked: a teleport, as the vote
  itself is held without a gathering.
- **Consequence:** The coffer's and a chest's old key are despawned by
  `society`, and the new key may take the old one's slot, so the two
  tests (`scenes::polity`, `scenes::chest`) now check that the only key
  there is is the new one, in the new holder's pack, where they checked
  the lock's key was not the old slot. The brass keys every dwarf makes
  at the anvil, which no lock was cut for, are another matter, left for
  the next iteration; `score` now counts them apart.

### D-195 A pick is sharpened at the forge with coal

- **Decision:** A pick of any metal says what it is heated with to be
  sharpened (`sharpen` in `data/content/kinds.ron`): a lump of coal.
  `scripts/worlds.py` makes a recipe of it for each, at the forge, by a
  smith, in a third of the work of making the pick, mending as the bar
  recipes do (D-142): it takes the pick worn half through and the coal,
  and gives the pick back as new. No metal is added: the point is drawn
  out again. Mending with a bar of its metal stays.
- **Why:** No pick was made in five iterations, and by the end no dwarf
  carried one (iteration 5's Next #1). A plain pick lasts 1,200 ticks of
  work, some twenty-five tiles, and was mended only with an iron bar,
  found from the eighth level down; a copper pick takes three bars, six
  copper ore and three coal, and lasts some twenty tiles. A pick is
  sharpened, not remade, as it blunts; the forge's fire is the cost.
- **Consequence:** Seven new recipes, numbered after the mending ones. A
  scene, `sharpen`, and a test in `scenes::wear`: a miner by a forge with
  a spare pick worn past half through sharpens it with the coal in its
  pack; without coal it stays worn. A dwarf with a worn pick and no coal
  asks for coal aloud, as for any mending (D-142).

### D-196 Company: none missed asleep, a friend sought on another level

- **Decision:**
  - **Asleep.** A dwarf's company runs down only while it is awake
    (`talk` reads `Rest`); asleep, it misses nobody.
  - **Another level.** A lonely dwarf seeks company on its own level
    first, a friend and then one it thinks nothing of, and only then on
    another level, a climb away by how many levels, as a load there is
    (D-172). The rule `seek a friend` no longer asks `same_level` and
    scores `loneliness - away - climb`; a dwarf talking follows its
    friend to its level, and stops beside it there.
- **Why:** Two or three dwarves ended each of the last runs at -500 mood,
  fed, watered and rested (iteration 5's Next #2). Their company had run
  down below a tenth: loneliness past `hard` is hardship, a point a tick,
  and a mood held at a point a tick down settles at -500
  (`mind::moved`). Company ran down a point every four ticks whatever a
  dwarf did, so a sleep of a few thousand ticks woke it lonely, and a
  miner alone below sought nobody: the friend it weighed was the one it
  liked best, wherever it was, and the rule held only on its own level.
- **Consequence:** `talk::tests::asleep_company_holds`; a scene,
  `lonely-levels`, and `scenes::work::a_lonely_dwarf_below_climbs_to_company_above`.
  The unit test of the rule (`lib.rs`) changes what it expects, as the
  rule does: a friend on another level is now offered at its loneliness
  less the way and the climb, where before it was not offered (renamed
  `a_dwarf_would_seek_a_friend_by_its_loneliness_less_the_way_and_the_climb`).
  A lonely miner now climbs to talk, at the cost of its digging.

### D-197 A room shuts nobody in: no pool, no pocket, no doorstep, no dwarf

- **Decision:**
  - **Joined round.** Whether the floor round a bedroom built on open
    ground stays joined (D-192) counts a tile marked, a wall or a door
    to be, as no way through, and asks that each solid thing beside the
    room, a workshop or the pool, keep a side of that joined floor to be
    reached from.
  - **Doorsteps.** A tile beside a door, built or marked, is not free
    for a room, a bed or a site (`Survey::doorways`); and a new
    bedroom's door goes only on a side whose step is floor not marked,
    nor in or round another room: every door opens onto floor that stays
    floor.
  - **Nobody walled in.** A wall, a door, a bed or a workshop is built
    only with nobody on its site and nobody but its builder beside it,
    who might step onto it as it is built.
- **Why:** The iteration's runs, once dwarves sought company and slept
  without growing lonely, lived longer on the surface and met the plan's
  walls there. In two runs every dwarf died of thirst in the same
  minute, at 40 and at 60 minutes: a bedroom's walls were marked beside
  the pool, between two workshops and the walls of another bedroom only
  marked, which counted as floor, so the floor round it seemed joined;
  once built, the pool's sides were in a pocket of three by two nobody
  could reach, and every dwarf walked to the nearest side of the pool
  and got no nearer. In the next run four died: one stood in a wall
  built as it stepped onto the site (the site was clear the tick the
  builder looked, and the walker stepped in the same tick), and three
  were in a bedroom whose door opened onto the wall of another
  bedroom; the run after showed the door marked facing that bedroom's
  marked wall, which counted as floor.
- **Consequence:** `plan::tests::a_room_built_on_open_ground_shuts_no_pool_or_pocket_away`,
  `plan::tests::nothing_is_built_on_the_step_of_a_door`,
  `plan::tests::a_bedrooms_door_opens_onto_floor_that_stays_floor`, and
  `scenes::room::a_wall_is_not_built_beside_another_who_might_step_onto_it`.
  A builder waits while another passes beside its site. A dwarf busy at
  an errand it cannot finish, paying wages to one it cannot reach, did
  not stop to drink beside water; not yet looked at.

### D-198 A mushroom on the surface is a climb away

- **Decision:** The rules `eat a mushroom` and `eat for the thirst`
  subtract `climb`, as every rule whose place may lie on the first level
  does. A mushroom a dwarf below remembers lying on the surface (D-153)
  was already sensed a climb away; the rules left it out.
- **Why:** At the end of iteration 6's run, and again in this
  iteration's first, miners on levels 4 to 6 were "eating (on the way)"
  at six to eight tenths fed, headed for mushrooms on the surface: the
  rule scored `hunger + reserve - away`, and `reserve`, which grows with
  the depth so that a dwarf below turns back in time (D-151), was pure
  gain for a place on the surface with no climb set against it. The
  deeper a miner dug, the sooner it climbed to eat, and mining fell to
  one to seven tiles in five minutes in the last quarter hour (iteration
  6's Next #1).
- **Consequence:** `scenes::work::a_miner_deep_below_climbs_to_a_mushroom_on_the_surface_only_hungry`:
  four levels down, seven tenths fed, a miner digs on rather than climb
  to a mushroom it remembers above; a fifth fed, it heads up. A mushroom
  on its own level, which has no climb, scores as before.

### D-199 Builders go below, and a bedroom is dug there when the surface has no place

- **Decision:**
  - **Sites on any level.** A builder weighs the plan's next site on
    any level a stair joins to the first, as a hauler weighs a load
    (D-172): the site must be open on its own level's ground, it stands
    beside it on that level, and the place is a climb away by how many
    levels. Fetching blocks it still goes to the mason's store on the
    first. Before, a site's tile was looked up on the first level's
    ground whatever its level, and the builder was sent to that tile on
    the first level, where it could never build.
  - **A bedroom below.** While the colony is short of rooms (D-191) and
    the first level has no place for a bedroom, neither rock to dig one
    into nor five by five of free floor to wall one on, the plan digs
    one on a level below, by the foot of a stair down, the level nearest
    the surface first (`Survey::bedroom_below`). With a place on the
    surface and too few blocks, it waits for the blocks, as before: a
    trial run that dug below whenever the surface was short of blocks
    marked five doors below in twenty minutes, each counted as a room
    begun (D-191), so that workshops nobody asked for took every block
    and no door was built.
- **Why:** Rooms fell from 4 to 3 and workshops from 13 to 11 in
  iteration 6. It is not a broken rule: after D-197 every tile beside a
  door and every marked wall is kept, and trees are solid, so by the
  hour no five by five of free floor was left on the surface, and no
  outcrop was five by five of rock. The plan then marked nothing, stayed
  short of rooms for the rest of the run with seven grown dwarves and
  three rooms, and so sited only the workshops asked for aloud (D-192).
  Below, there is rock without end, and a dug bedroom costs only a door
  and a bed, and gives stone; but builders built only on the first
  level (iteration 5's and 6's Next #2), which is why D-192's trial of
  bedrooms below was not kept.
- **Consequence:** `scenes::work::a_builder_goes_down_a_stair_to_build_a_door_the_plan_marks_below`,
  and `plan::tests::short_of_rooms_with_no_place_on_the_surface_the_plan_digs_a_bedroom_below`
  (open ground waits for blocks; ground with a tree every third tile
  digs below). In the iteration's final run two of six rooms were dug
  on level 1, and the colony, no longer short of rooms, built 21
  workshops. A miner who owns a room below sleeps near its work. A
  dwarf on the surface does not yet weigh a bed below (`offered` places
  are on the first level or its own).

### D-200 What the colony's work takes is counted of all who would work it

- **Decision:** Whether a dwarf has made enough of a thing kept for a
  recipe worth working for the colony (one spread from another, D-137,
  not one worth making alone) counts, besides what it keeps itself, what
  every dwarf keeps, in its packs and its own chests, whose roles suit a
  recipe worth working that takes it (`held_for_work`). The most of the
  two is set against what the recipes take.
- **Why:** Each dwarf counted only its own: every dwarf the manager made
  a smith made its own pair of brass keys for an iron lock, and twelve
  brass keys lay in six packs opening nothing (iteration 4's, 5's and
  6's Next). Counting only holders who could work the recipe keeps a
  key held by one who left the trade from stopping the next smith.
- **Consequence:** A scene, `keys`, and
  `scenes::work::a_smith_makes_no_brass_keys_while_another_smith_holds_them`.
  A smith without the keys in its own pack waits for the one who has
  them; handing them over is left to trade.

### D-201 The viewer counts picks sharpened and things mended

- **Decision:** The look viewer runs a `go` in steps of ten ticks, and
  after each counts a job finished, a dwarf's `Crafting.done` moving on,
  while its `Mind` makes a recipe that `mends`: a sharpening if it is
  heated with coal (D-195), else a mending. `score` reports both.
- **Why:** Whether D-195 worked in the colony could not be seen
  (iteration 6's Next #5). Ten ticks is shorter than the quickest
  mending, so no job is missed.
- **Consequence:** The scorecard's `tools` line reports them from
  iteration 7. The viewer is an example, outside the build's coverage.

### D-202 The opener digs a landing in the pocket at a stair's foot

- **Decision:** The opener, wanting a way opened from a level where no
  tile it can reach will do, digs a landing: the first rock, in the
  order rock is dug, beside floor it can reach, marked to dig or not, and
  opens the way from there once it is dug. The foot of a stair dug into
  solid rock is a pocket of one tile, and that tile is never opened from,
  as a way down there would cut the stair above off (D-151).
- **Why:** In iteration 8's first run Dorna, the opener, stood at the
  foot of the stair from level 6 on level 7, (9, 17), "mining (on the
  way)" with no destination, at 45 and again at 65 minutes; iteration
  7's run ended with two miners held so on level 11 (iteration 7's
  Next #1). With the plan, only marked rock is dug, the pocket's rock was
  not marked, and every tile that would do to channel was excluded, so
  the opener's target stayed unset for good.
- **Consequence:** `scenes::work::the_opener_in_the_pocket_at_a_stairs_foot_digs_room_beside_it_to_open_the_way_on`.
  The landing is the only rock dug without a mark. Miners that are not
  the opener and find no rock they can reach still stand at the mine
  task with no destination; with the way opened they follow it.

### D-203 A pick is sharpened on a stone before it wears through

- **Decision:**
  - **On a stone.** A pick is sharpened at the forge by grinding its
    point on a plain stone, which is worn away (`sharpen` in
    `data/content/kinds.ron`), not heated with coal (D-195).
  - **The blunter, the sooner.** A new place sensor, `blunt`, is how far
    the pick a dwarf digs with is worn past half through, in thousandths
    of the rest of its life, at a recipe that would mend it to hand, and
    0 elsewhere. A new rule, `sharpen its pick`, the last, offers that
    recipe at `blunt + reserve - away - climb`: it outscores keeping on at
    mining (work, the miner's bonus and inertia, some 400) at about seven
    tenths worn, and from below it weighs the climb no more than food
    does.
  - **Kept as it comes by it.** What would mend the pick it digs with,
    or anything it carries worn half through, a dwarf gathers as it
    mines, while its pack holds fewer than the recipe takes; it neither
    makes nor takes things apart for it.
  - **Its own pick kept.** Taking a thing apart (D-163) never takes the
    pick a dwarf digs with, the fastest it carries, of those the least
    worn, as it never takes the best tool for a workshop.
- **Why:** No pick was sharpened in iteration 7 or in iteration 8's
  first run (iteration 7's Next #2). Looking closer, each founder's
  plain pick was gone within two minutes, by tick 3000, with some 20
  tiles mined: a pick is no tool, so one hung from a belt, a worn
  container as a pack is, was taken apart at the anvil for its handle
  (recipe 506, pick into a tool handle and iron scrap). The colony then
  dug by hand, at three tenths of a plain pick's pace, for two hours.
  With the picks kept, they still wore through unsharpened: with the
  plan marking rock, mining always outscored a mending, which counted
  only what a sharpened pick would fetch; coal turns up only in lodes,
  and the miner never kept any.
- **Consequence:** `scenes::apart::a_smith_never_takes_apart_the_pick_it_digs_with`;
  in `scenes::wear`, `a_miner_sharpens_the_pick_it_digs_with_before_it_digs_on`
  and `a_miner_keeps_a_stone_it_comes_by_to_sharpen_its_pick`. Two tests
  change what they expect, as the rule does: D-195's
  `a_miner_sharpens_its_pick_at_the_forge_with_coal` is now
  `a_miner_sharpens_its_pick_at_the_forge_on_a_stone`, and since a miner
  digs a stone in every tile, its other case is now a pick worn less
  than half through, left be, where it was a pick left worn for want of
  coal; and `a_smith_mends_a_pick_worn_half_through_with_a_bar_and_wants_one_without`
  belts the smith for its second case, as a smith without a belt now
  puts its worn steel pick down to take up the stone it digs, and so no
  longer carries the pick it would want a bar for. In the final run the
  first five minutes mined 74 tiles, where they mined 36, and picks were
  carried all run; but no pick was sharpened, as the miners' packs were
  full of the pigments and whiting they kept as millers, with no room
  for a stone.

### D-204 A need past hardship breaks an errand

- **Decision:** `tasks` reads `hard`, how strong a need is before it is
  hardship, as `feel` does (400, in both systems' settings). A dwarf
  whose thirst or hunger is past it is no longer held by an errand: a
  load it carries, wages it pays, a deal, a ware it buys, dues it
  settles. Eating it is still held by until it has eaten. What it holds
  stays in its hand while it drinks.
- **Why:** A dwarf busy at an errand it could not finish, paying wages
  to one it could not reach, did not stop to drink beside water
  (D-197; iteration 7's Next #4).
- **Consequence:** A scene, `busy-thirst`, and
  `scenes::treasury::a_treasurer_thirsty_past_hardship_drinks_before_it_pays`.
  `scenes::work::a_dwarf_dresses_stone_into_blocks_while_the_masons_store_has_room`
  changes what it expects in its second case: the mason, thirsty
  mid-haul, now drinks sooner, and by tick 2400 has hauled 16 stones
  into the store, where it had hauled 15. The key handed in at a vote is
  still a teleport (D-194).

### D-205 What the workshops' stores hold counts as held for the work

- **Decision:** Of each kind a recipe worth working for the colony takes,
  what lies in the workshops' stores counts with what the dwarves keep
  (`held_for_work`, D-200), whoever put it there: a making for the
  colony's work is made no more once the stores and those who would use
  it hold as many as it takes.
- **Why:** A dwarf with a full pack puts what it keeps for the colony's
  work in the store of the workshop that takes it (D-188), and from then
  on it was counted no more, so it was made again. In iteration 8's run
  the mason's store held 21 limestone blocks, squared one batch after
  another for the sculptor's and the coffer's recipes, while no stone
  block was left for a stair or a room.
- **Consequence:**
  `scenes::work::a_smith_makes_no_brass_keys_while_the_anvils_store_holds_them`.

### D-206 A miner goes down a stair only to a level with rock it may dig

- **Decision:** A stair on a dwarf's level is reason to mine
  (`can_mine`) only while another level the colony reaches has rock
  beside its floor that the dwarf may dig. The opener's way to open is
  unchanged (D-128).
- **Why:** In iteration 8's run two miners, not the opener, stood
  "mining (on the way)" with no destination for the last twenty minutes
  in the pocket at a stair's foot on level 11, the only rock marked to
  dig on level 12, which no stair reached (iteration 8's Next #1). A
  stair was enough for mining to be offered, and mining, with its
  inertia, outscored everything else.
- **Consequence:** A scene, `work-pocket`, and
  `scenes::work::a_miner_in_a_pocket_with_no_rock_it_may_dig_on_any_level_reached_does_not_mine`.

### D-207 The plan reaches a level below only by the colony's own stairs

- **Decision:** The floor the plan counts as reached on a level other
  than the first starts from the ends of the stairs whose other end lies
  on, or beside, floor reached on the level next nearer the first, in
  turn. A stair of a cave the world was made with, which the colony has
  not dug its way to, reaches nothing.
- **Why:** Any stair on or ending at a level counted, so the plan marked
  rock to dig on level 12 from a cave's passage that no miner could
  reach, and digging stopped for the last half hour of iteration 8's run
  (iteration 8's Next #2).
- **Consequence:**
  `plan::tests::a_cave_below_that_no_stair_of_the_colonys_joins_is_not_dug_from`.

### D-208 A dwarf too full to swallow is not held eating

- **Decision:** A dwarf with food in its mouth is held at eating (busy)
  only while its stomach has room to swallow it. Full, the food stays in
  its mouth until it has digested some, and the dwarf is free to do what
  it chose.
- **Why:** In iteration 8's run Odelia stood at 2% rest for twenty
  minutes in a pocket on level 11, mood −403: her intent was to sleep in
  a bed on the surface, but a mushroom lay in her mouth with her stomach
  at 99%, and eating kept her at the task she had, mining (iteration 8's
  Next #1).
- **Consequence:**
  `scenes::needs::a_dwarf_too_full_to_swallow_what_is_in_its_mouth_is_not_held_eating`.

### D-209 The viewer counts a pick ground on a stone as sharpened

- **Decision:** The look viewer counts a finished job at a recipe that
  mends as a sharpening when its second making is a stone (D-203), and
  as a mending otherwise (a bar, a spring, leather, a block).
- **Why:** The viewer still counted as sharpened only a job heated with
  coal (D-195, D-201), so since D-203 every sharpening was counted as a
  mending: iteration 8's "2 things mended" may have been sharpenings.
  The stopped attempt at this iteration counted all but bars as
  sharpenings, which would count a spring or leather mend so.
- **Consequence:** The scorecard's tools metric now separates the two
  again.

### D-210 A pick known gone ranks below one carried

- **Decision:** Of the picks a dwarf could dig with, one it knows gone
  ranks below any it carries or knows where to find, before speed and
  before being its tool. It looks round for a lost pick only while it
  has no other.
- **Why:** In this iteration's first run the opener, Dorna, stood by the
  mason's bench "mining" from the 25th minute to the 40th and again
  later, and the way down stopped at level 14. She remembered her first
  pick, worn through, as gone, and the steel pick she carried had taken
  its slot. Fetching blocks for a stair, she hung the steel pick on her
  belt to free her hand; with it out of her hand, the gone pick, ranked
  as her tool, outranked it, so she went to look for it. The next tick
  she took the steel pick up again to mine, and went back for the
  blocks. This went on with no block ever fetched. With picks kept since
  D-203, a worn-out pick's memory lasts all run, so it could only happen
  from iteration 8 on.
- **Consequence:**
  `scenes::minds::a_dwarf_that_lost_its_pick_but_carries_another_digs_with_that_one`.

### D-211 The climb's reserve weighs on a need only below half

- **Decision:** What the climb back to the first level costs
  (`reserve`, D-151) is added to a need's score only once the dwarf is
  down to half of it: half its water, half fed, half rested, the line
  below which mining no longer comes first (D-151). Three senses in
  `data/minds/dwarf.ron`, `thirst_reserve`, `hunger_reserve` and
  `weary_reserve`, carry it, and every rule that added `reserve` to a
  need adds its own instead. Sharpening a pick (D-203) keeps the whole
  reserve, as `blunt` is already 0 until the pick is half worn.
- **Why:** A pool, a mushroom or a bed on a dwarf's own level below has
  no climb set against it, so the reserve was pure gain there: on level
  13 it was worth 520, more than mining (some 310), however full the
  dwarf. In iteration 9's final run four miners on level 13 went back
  and forth between the pool by the stair's foot and the rock marked to
  dig 20 tiles east: once a few tiles from the pool, its score less the
  way still beat mining, so they turned back, sipped and set off again.
  Over 5,400 ticks of play from the 90th minute, the dwarves were seen
  at the rock 3 times in 630 looks, and mining was 1 to 7 tiles in five
  minutes for 50 minutes. The stopped attempt at iteration 9 gated the
  reserve on the need being felt at all (`thirst > 0`), which held them
  as well, since a sip lost is a need felt. That attempt was reverted in
  `dwarf.ron`, but the worlds were not regenerated, so iteration 9's
  final run and its tests played the reverted gate (D-212); the test
  that "passed without it" read the stale scene.
- **Consequence:** `scenes::work::a_miner_deep_below_by_a_pool_on_its_level_drinks_there_only_thirsty`:
  on level 13, nine tenths watered, a miner leaves a pool three tiles
  off be; under half, it drinks. Above half, a place on the surface is
  now a climb away for a need, as it is for work; below half, the
  reserve and the climb cancel, as before.

### D-212 A run and a test never play stale worlds

- **Decision:** The skill's `session.sh` regenerates the worlds
  (`scripts/worlds.py`) before it builds the viewer whenever a mind,
  content, creature, schema or scene file, or `worlds.py`, is newer than
  `data/world.ron`; `ab.sh` takes `--scene NAME` or `--worlds` to
  regenerate after each swap when the file it toggles is compiled into
  the worlds, and warns when it is and neither is given.
- **Why:** The minds, content and scenes are compiled into the world
  files that the viewer and the scene tests read. Iteration 9 reverted a
  change to `dwarf.ron` without regenerating, so its final run and every
  test still played the reverted rules, and its A/B of that change,
  toggling `dwarf.ron` alone, showed nothing. Snapshots carry the minds
  too: a `Rule`, `Sense` and `Habit` are entities of the world, so a
  snapshot loaded plays the minds it was saved with, not the files'.
- **Consequence:** A replay after a change to the minds starts from
  tick 0, or from a snapshot saved after the change. The skill says so.

### D-213 Mining waits on a full pack only while it has something to empty

- **Decision:** With its pack full, mining no longer comes first for a
  miner (D-188) only while the pack holds something it could take out to
  a store: a thing it gathered or was left with for the colony's work,
  which a workshop's store takes; not what it owns, its coins, its keys
  nor blocks it builds with (D-175). `tasks` asks the same of a thing in
  both places (`unloadable`), so the two cannot drift apart.
- **Why:** A pack full of what a dwarf owns and its coins has nothing the
  rule `empty its pack` can take out, so it stayed full, and mining never
  came first again: hauling outscored it for good. In this iteration's
  first run Helvi, a miner with no home and so no chest for her
  keepsakes (D-167), hauled on the surface for half an hour with rock
  marked to dig on levels 14 and 16, her six-stack pack holding her pick,
  coins, waterskin, flute, mallet and a key; the colony mined 10 tiles
  from the 30th minute to the 50th.
- **Consequence:**
  `scenes::work::a_miner_whose_pack_is_full_of_its_own_things_still_mines_first`:
  full of its own things, mining scores for it as with a place to spare;
  full with a stone the mason's store takes, it does not. A miner whose
  pack is full of keepsakes leaves what it digs lying, as any full pack
  does, to be hauled.

### D-214 Nothing holding water is taken apart

- **Decision:** Taking a thing apart (D-163) never takes one that holds
  water: a waterskin, a cauldron or a jug with any in it is passed over,
  as the pick a dwarf digs with is (D-203). `craft::to_take_apart`
  reads the `Water` column for it, in `tasks` and in `craft` alike.
- **Why:** A thing taken apart is despawned, and what it gives is made
  anew; the water in it went with it. The engine's count of water broke
  and the run stopped: in this iteration's first run, at tick 180065,
  Ragna, a brewer at the tannery, took apart her own waterskin, 200
  water in it, for two leather scraps, and the viewer panicked on
  `Unconserved { component: "Water", before: 611700, after: 611500 }`.
  Water is conserved (D-79); spilling it would need somewhere to go.
- **Consequence:**
  `scenes::apart::a_smith_never_takes_apart_a_cauldron_with_water_in_it`.
  A waterskin drunk empty may still be taken apart: Ragna's was, a few
  minutes later in the same snapshot, and Dorna and Helvi lost theirs
  earlier in the run. Keeping the skin a dwarf drinks from, as its pick
  is kept, is left to the next iteration; a scene that makes a tanner
  want scraps enough to take a skin apart was not found in time.
- **Replaced** by D-216, the owner's choice: a thing holding water is
  taken apart, and its water spills onto the floor.

### D-215 The viewer names the kinds made and the slots found

- **Decision:** The look viewer's `made` lists the kinds some recipe
  makes that there are now, with how many, and how many of all the
  recipes' kinds that is; `find` gives each thing's slot, for `raw`,
  and the water it holds. The skill's `ask.sh` stops, and says why, when
  the viewer has panicked, and `play.sh` stops with it; `panic.sh`
  finds the tick of a panic from a snapshot and saves the world one
  tick before it; `tally.sh` counts what each dwarf is seen doing over
  a stretch of play.
- **Why:** `score` gave only a count of kinds made, so which kinds a run
  lost against another could not be seen. Finding the water lost at
  tick 180065 (D-214) took a slot that `find` did not give. A viewer
  that panicked left `play.sh` waiting twenty minutes on each question.
  The reserve's livelock (D-211) showed only once the dwarves' tasks
  were counted: 180 looks "mining (on the way)" to 3 "mining".
- **Consequence:** The viewer is an example, outside the build's
  coverage; it passes clippy.

### D-216 A thing holding water is taken apart, and its water spills

- **Decision:** By the owner's choice, a waterskin, a cauldron or a mop
  with water in it may be taken apart again (D-163); this replaces
  D-214. `craft` spawns the water it held as a `Puddle` where the crafter
  stands: a common component, on an entity with a `Tile`, a `Position`
  and the `Water` that lies there. It takes a thing apart only while its
  water is still this tick, with no `Drink` from it or of its own and no
  `Pour`, so that the puddle holds what the despawned thing held and the
  engine's count of water (D-79) holds. The `water` system joins two
  puddles on a tile into the first and takes a dried one away; the
  appearance draws a puddle, a new tile of `scripts/colony32.py`.
- **Why:** D-214 kept water in the world by never taking a full vessel
  apart. The owner wants it physical instead: the water goes somewhere,
  onto the floor, and is cleaned up or dries (D-217, D-219). Spawning the
  puddle in the same tick as the thing is despawned keeps the total, as
  long as no system moves the thing's water that tick, which `craft`
  can see from the same frozen frame `water` reads.
- **Consequence:** D-214's test is now
  `scenes::apart::a_smith_takes_apart_a_cauldron_with_water_in_it_and_spills_the_water`,
  its expectation turned over by the owner's decision; and
  `scenes::spill::a_tanner_taking_apart_a_full_waterskin_spills_its_water_where_it_works`
  (the scene `spill`, a tanner set to the waterskin's recipe, only
  `craft` and `water` running) shows the 1,200 water lying where it
  worked. `craft::to_take_apart` no longer reads `Water`.

### D-217 Puddles dry into the earth, and wet floor slips

- **Decision:** Every `dry_every` ticks each puddle, each film of water
  on bare feet and each pair of boots worn dries `dry` water into the
  earth, as sweat goes (D-80); the colony has 1 every 10 ticks, so a
  spilled waterskin dries in about seven minutes and a wet print in
  seconds. A new colony system, `slip`, rolls for each step a walker
  took the tick before (D-218), by the colony's seed with
  `random_u32`, as `dig` rolls for a cut hand (D-95). Its odds, in
  millionths, are the water lying on the tile times `wet_odds` (40) plus
  the water on the feet times `feet_odds` (20), raised `load_odds` (50)
  thousandths a kilogram carried, and lowered by the grip of the boots
  worn, in thousandths (miners' boots 600). A fall lands on the hips, a
  hand or the head, a third each, and writes `harm` (3) and `harm_load`
  (200) thousandths of a point a kilogram to that part's `Harm`, which
  `health` takes and mends as any harm (D-90); it is noted, a new
  chronicle kind `SLIPPED` (15), with the part and the harm.
- **Why:** The owner's choices: water evaporates, and walking on soaked
  floor may slip and injure, the more with weight, less in boots.
  Evaporation into the earth keeps water conserved. Harm is merged by
  sum (D-90), so `slip` writes it beside `walk` and `dig`. The head can
  be hurt, a vital part; three points a fall against fifty of health
  mend long before another.
- **Consequence:** `a_puddle_dries_into_the_earth_and_is_gone_once_dry`,
  `slip::tests` (the odds on wetness, wet feet, load and boots, and the
  harm with load) and
  `a_slip_lands_on_the_hips_a_hand_or_the_head_and_hurts_it_the_more_it_carries`.
  A fall costs no time yet: the dwarf walks on.

### D-218 Wet feet: boots soak, bare feet hold a film, and wet steps leave prints

- **Decision:** `walk` notes on each `Walker` whether it `moved` this
  tick (Walker version 4). The tick after, `water` soaks up to `soak`
  (40) of the water lying on the tile stepped onto into what the walker
  wears on its feet: a thing with a `Sole`, boots, holding water up to
  what their kind soaks (miners' boots 300); bare, into a `Film`, a new
  common component on an entity of its own that names the body it is
  `on` and holds at most `film` (100) water, made as it first steps in
  water and taken away once dry. It has no `Attached`, so that no system
  takes it for a thing the body carries, sees, weighs or could lose. A step onto a dry
  tile with wet feet leaves `track` (5) of their water there, a puddle
  made if none lies there. While its feet are wet, a dwarf's mood falls
  `wet_feet` (1) a tick (`feel`), and each step may slip (D-217). A
  dwarf wipes its feet, a task of its own (`wipe`), the water onto the
  floor where it stands: the rule `wipe its feet` scores the water on
  its feet by how much it cares, and the habit `wiping its feet`, of a
  new part, `feet`, asks them to `pour` onto the `floor`. Kinds that
  soak say so in `kinds.ron`, `soaks: (water, grip, mops)`, a `Soaks`
  on the kind's entity; `craft` makes boots with a `Sole`.
- **Why:** The owner's four effects of wet feet. A film of its own keeps
  the water on bare feet out of the feet's tissue water, which the heart
  keeps topped up (D-95), and out of the body's drink; water is one
  conserved `Water`, so it has to be held by some entity. The step is
  read the tick after because `water` and `slip` read the frame `walk`
  wrote.
- **Consequence:**
  `boots_soak_up_a_puddle_stepped_in_and_bare_feet_do_without`,
  `wet_boots_leave_a_wet_print_on_each_dry_tile_stepped_on` and
  `a_dwarf_wipes_its_wet_boots_and_the_water_is_left_on_the_floor`. A
  wiped puddle lies where it was wiped, for another to step in or mop.

### D-219 A mop soaks up puddles, and is wrung out into a pool or the earth

- **Decision:** A new kind, the `mop` (900 grams, worth 2, soaks 600),
  made at the tailor's table of a cloth and a tool handle, and taken
  apart into the handle and rags. `craft` makes it with an empty
  `Water`, a `Drink` and a `Pour`. A new common component, `Pour`, asks
  a thing to pour its water out a sip a tick: into what it names beside
  it while that has room, into the earth from anywhere, or onto the
  floor under it; `tasks` writes it, `water` does it. The minds gain the
  tasks `mop` and `wring` (work), a place set `puddles` of a new source
  (water on the floor on its level, or on the surface a climb away), the
  part `mop`, the act `pour`, the objects `puddle_target`, `floor` and
  `earth`, the place sensor `room` and the sensors `mop_water`,
  `mop_room` and `outside`. `mop up` scores the water its mop would take
  by its care, twice a thousandth; `wring the mop` at a pool with room,
  or `outside`, on the surface, where it stands, by its care and the
  water in the mop, three hundred more once it is full. The habit
  `mopping` has the mop drink from the puddle; `wringing the mop` pours
  it into the earth on the surface, or below into the pool it came to.
  A dwarf that cares at least `tidy` (500) wants a mop while any water
  lies on the floor.
- **Why:** The owner's choices: a hand-designed mop from what the colony
  has, wrung into a pool or the earth outside, mopping chosen by those
  who mind mess. Care is the temper that minds mess; a careless dwarf
  leaves a puddle to dry. A wet print is worth nothing to mop against
  the walk to it. A pool seeps itself full from the earth, so it takes
  a wrung mop only while it has room; the surface is where the earth
  takes it. The colony has no drain to build yet.
- **Consequence:**
  `a_mop_soaks_up_a_puddle_and_is_wrung_out_into_the_earth` and
  `a_caring_dwarf_mops_and_a_careless_one_leaves_the_puddle`. A mop works
  from the pack it is carried in, as a waterskin fills there (D-112).

### D-220 A careful dwarf steps round wet floor

- **Decision:** A new common component, `Wary`, the water on a tile
  past which a walker steps round it. `walk`, where the step it would
  take goes onto a tile wetter than that, not its goal, takes a drier
  one that brings it nearer its next tile instead, if there is one. The
  mind sets it: a new sense, `nerve`, is `max(700 - care_drive, 0) * 20`,
  less the more it carries, `load` (half as much with twenty kilograms),
  and the body's habit `minding its step` acts `shun` with it as its
  count; `tasks` gives a dwarf its `Wary` the first time.
- **Why:** The owner wants a dwarf to weigh the slip risk by its temper
  when choosing a path. A careful dwarf, caring 700, steps round any
  wet; a reckless one, 250, crosses up to some 7,500 water. Going round
  a step at a time keeps one search serving all walkers (D-85): only
  the step changes, and only when a drier one gains as much ground, so
  a walker never turns back nor goes in circles.
- **Consequence:**
  `a_careful_dwarf_steps_round_a_puddle_and_a_reckless_one_crosses_it`.
  A narrow way all wet is still crossed.

### D-221 The viewer shows puddles, wet feet and slips

- **Decision:** The look viewer's `map` draws a puddle as `,`; `tile`
  names the water lying there; `dwarf` says whether its feet are bare
  or in boots, wet or dry, how often it slipped this session and its
  hurt parts; `go` says how many slipped; and `score` begins with a
  `spills` line: the puddles lying and their water, the living with
  wet feet, the slips and their harm. The slips are counted from the
  chronicle's notes every ten ticks of a `go`, and saved with a
  snapshot's counts.
- **Why:** To see in a run what the feature does.
- **Consequence:** The scorecard defines the `spills` metrics. A
  snapshot saved before keeps loading, with no slips counted.

### D-222 A bedroom is dug where the miners work below

- **Decision:** While the colony is short of rooms (D-191), and the first
  level has no rock to dig a bedroom into, the plan digs one on the
  level below the first with the most rock marked to dig, the nearer
  the surface of two alike, by the foot of a stair down to it, or else
  by the rock marked there (`Survey::bedroom_at_face`); before it walls
  one in on open ground. It comes after a bedroom dug on the first
  level, as before. The survey keeps where the rock marked to dig lies
  (`digging`).
- **Why:** In iteration 10's run and the spills feature's run the
  colony had two rooms for eight dwarves for the last hour and more.
  The surface had open ground to wall a bedroom on but no outcrop five
  by five to dig one into, so the plan waited for the seventeen blocks
  a walled bedroom takes (D-191), while the stairs and the workshops
  asked for aloud took every block; D-199's bedroom below came only
  with no place at all on the surface. Meanwhile the miners dug on
  level 13 and slept on the surface: in a tally from the spills run's
  162000th tick, 160 of 630 looks at the dwarves were "sleeping (on the
  way)", 15 "sleeping". A dug bedroom takes the four blocks of its door
  and bed, and gives ten stones; by the miners' work, their sleep is no
  climb.
- **Consequence:**
  `plan::tests::short_of_rooms_the_plan_digs_a_bedroom_where_the_miners_work_below`
  (A: nothing marked below, it waits on the surface; B: rock marked
  below, its door is marked there). D-199's test keeps its expectations:
  with nothing marked below, open ground still waits for blocks. In the
  iteration's runs the rooms were all below (3 and 2 of them), but most
  doors marked below stood unbuilt: builders fetch blocks on the surface
  and then weigh the climb down (the scorecard's Next #1).

### D-223 The blocks a room's marks take are kept from the workshops

- **Decision:** The blocks the plan may spend on a workshop are those
  in the mason's store and lying on the surface, less a stair's while
  there is rock below (D-150), and now less those the room's marks not
  yet built take: each door, bed and wall marked, by its blueprint
  (`promised`).
- **Why:** A door marked counts as a room begun (D-191), so once the
  bedrooms were marked the colony was no longer short of rooms, and a
  workshop nobody asked for took the blocks the doors waited for: that
  is how D-199's trial of bedrooms below marked five doors and built
  none. With D-222 marking bedrooms below sooner, it would again.
- **Consequence:**
  `scenes::plan::the_blocks_a_door_marked_takes_are_kept_from_a_workshop_nobody_asks_for`,
  and `plan::tests::the_blocks_a_rooms_marks_take_are_kept_from_a_workshop`.
  **An expectation changed:** in
  `the_plan_sites_the_workshops_the_colony_lacks_and_they_are_built_of_blocks`
  and `two_builders_never_hold_one_site_and_share_the_blocks_in_store`
  the architect marks a bedroom of its own, and its door and bed now
  keep four of the blocks from the hearth and the still. Both tests are
  about building workshops, so their dwarves are now housed (`housed`),
  as the other workshop scenes' are, and they assert what they did.

### D-224 A bed on any level the stairs join is weighed

- **Decision:** A simple set of places (`places.ron`) may say it
  `climbs`: what offers to be of it is found on every level the
  colony's stairs join (as loads are, D-172), not only on the surface
  and the mind's own level, each a climb away by how many levels lie
  between. `beds` climbs.
- **Why:** A dwarf weighed only the beds on the surface, a climb away
  from wherever it was, and those on its own level. A bed in a bedroom
  dug on level 12 was nothing to a miner on level 13, nor to a dwarf on
  the surface (D-199's consequence, open since iteration 6). With D-222
  digging bedrooms below, the nearest bed is often on another level.
- **Consequence:**
  `scenes::work::a_tired_dwarf_sleeps_in_a_bed_a_level_below_nearer_than_the_one_above`,
  on a new scene, `bed-levels`. In the scored run the miners'
  "mining (on the way)" against "mining" went from 170 against 20 to 94 against
  51 in a tally, while "sleeping (on the way)" stayed high, the beds
  below being few. Pools and food do not climb: a dwarf
  below carries a waterskin and remembers food (D-198), and a pool on
  another level would want its own test of the climb's reserve
  (D-211).

### D-225 The A/B script says what it found, and a quit session is not waited on

- **Decision:** `ab.sh` ends with a verdict: `AB OK` (fails without the
  change, passes with it), `AB BAD` (passes without it, or fails with
  it), or `AB VOID` (did not compile without it). It no longer warns
  that `places.ron` needs `--scene`, as `build.rs` compiles it with the
  code. `ask.sh` gives up when the session's `session.sh` is gone,
  rather than waiting twenty minutes for an answer. The viewer's
  `marks Z` lists each mark on level `Z` and where it is, and `score`
  counts the rooms below the surface.
- **Why:** In this iteration a toggle that took a call away left the
  function unused, a warning the build denies, and the "failure" was a
  compile error that read like the test failing. A replay stopped
  midway (its viewer quit) would have left `play.sh` waiting twenty
  minutes per question.
- **Consequence:** The skill's notes on A/B say to read the verdict.

### D-226 A dwarf too laden to take its food puts its blocks down

- **Decision:** While a dwarf would eat, the stone blocks in its pack
  are ballast like anything else it gathered: too laden to bear its
  food (`burdened`), it puts them down, a stack at a time, and eats.
  Otherwise it keeps the blocks it fetched to build with (D-125).
- **Why:** In this iteration's first run Masa, a mason, fetched five
  stone blocks, nine kilograms, which with her pick, coins and skin
  was all her body could bear. Thirsty, she chose to eat a plum for its
  juice, stood on it, and reached for it every tick: the grasp refused
  even ninety grams more, and blocks were never ballast, so she never
  unloaded. She died of thirst on the surface at the 25th minute, beside
  a pool's worth of plums.
- **Consequence:**
  `scenes::needs::a_dwarf_too_laden_to_take_its_food_puts_down_its_blocks`,
  on a new scene, `laden-meal` (six blocks: it eats; eight: it eats
  once the blocks are down, where before it starved). The blocks lie
  where it ate, for a builder to fetch again.

### D-227 The waterskin a dwarf drinks from is kept

- **Decision:** Of the things a dwarf may take apart, it keeps the
  waterskin it drinks from, the first in what it wears, as `tasks` finds
  it, as it keeps its best tool and its pick (D-203). A spare skin may
  still be taken apart, and spills its water (D-216).
- **Why:** Iteration 10's Next #3. Since D-216 a skin holding water may
  be taken apart, and a tanner wanting leather scraps took apart its own
  and others' they had sold or left: in this iteration's first run the
  skins carried fell from nine at the 90th minute to two at the end, and
  the living without one drink only at pools, a climb away below.
- **Consequence:**
  `scenes::spill::a_tanner_keeps_the_waterskin_it_drinks_from`. **An
  expectation changed:**
  `a_tanner_taking_apart_a_full_waterskin_spills_its_water_where_it_works`
  took apart the tanner's only skin; it now gives the tanner an empty
  spare to drink from, and the full one is taken apart and spills as
  before, with the same assertions.

### D-228 Each builder chooses its own site, and weighs the whole errand

- **Decision:**
  - **Its own site.** A builder weighs every site of the plan open to it,
    not only the next: on its own level or one the stairs join, open on
    its level's ground, and not held by another (D-125's rule, kept: one
    it held first, or of two that took it at once, the first). Each is a
    place of the `sites` set, sensed by its `turn` in the plan, beds
    first, then workshops by number, then walls and doors (D-168),
    weighed as `turn` tiles of walk (a setting, 10) for each later turn;
    and by the walk and the climb to it. The `build` rule takes `turn`
    off its score as it takes `away` and `climb`.
  - **The whole errand.** Without the blocks, the place is the mason's
    store, weighed by the walk and climb to the store and on from it to
    the site, with the site's climb. With them, a tile beside the site,
    weighed by the walk and climb from where it stands.
  - **A room is closed before the next is begun (D-177)**, kept for
    rooms walled on open ground: their walls, and each door with a wall
    still marked within two of its room's middle, are built one at a
    time in the plan's order, the first another does not hold, as
    before. A door with no wall marked round its room, a bedroom dug
    (D-222), is a room closed in one build, so any of them may be chosen.
  - **The blocks' reservations stay** (D-223, and the store keeping for
    other builders what they still lack, D-127), and with a plan and
    rock below the deepest level reached the store keeps a stair's
    blocks from every builder too, as the plan keeps them from the
    workshops it sites (D-150).
  - **Building, the same choice** is the same site, not only the same
    place: two sites fetched for at one store are two choices, and
    inertia holds the one it chose.
- **Why:** Iteration 11's Next #1. At the end of its scored run six
  doors of bedrooms dug below were marked and unbuilt while every one of
  the nine dwarves carried two blocks it had fetched, and 58 plain stones
  lay about. Every builder was given the same next site, the first in
  the plan's turn no other held; it fetched for it weighing the walk to
  the store alone, and then, holding the blocks, weighed the climb to a
  door five or thirteen levels down and chose other work. A trial that
  weighed the climb when fetching built nothing after the fifth minute,
  as the one site every builder saw was a bed below. Each choosing among
  all sites, by turn and by way, and weighing the fetch as the errand it
  is, gives each builder the site its own way favours, and leaves blocks
  in the store for a site it would not go on to.
- **Consequence:**
  `scenes::work::a_builder_below_with_its_blocks_builds_the_door_beside_it_before_one_on_the_surface`
  (A/B: given only the first site, it builds the one on the surface)
  and
  `scenes::work::a_builder_fetches_no_blocks_for_a_site_it_would_not_climb_down_to`
  (A/B: weighed by the walk to the store alone, it fetches the blocks
  and goes to bed with them), and
  `a_builder_leaves_a_stairs_blocks_in_the_store_while_rock_lies_below`
  (two blocks kept, four: the door built of the two beyond; A/B: the
  door is built of the stair's). The first run without that keeping
  built 18 workshops by the 45th minute, where iteration 11's built 5
  by the 72nd, as each builder now took the workshop site its way
  favoured; every block went into them as it was squared, the plan
  never had a stair's two blocks to open a way, and the miners stayed
  on level 7, with 188 tiles mined at the 40th minute against 345.
  Iteration 11's colony had kept its blocks only because every builder
  was given a bed or a door below first and went nowhere. D-177's scene
  test keeps its expectation.
  `choice::TURN`, the `turn` setting of `tasks` and `think`, and the
  `turn` place sensor.
  **On the stone lying unused:** stone is squared into blocks only by a
  mason, at the mason's bench, of stone in the bench's store or its own
  pack, while the store holds fewer than the recipe's twenty; the plan's
  marks add nothing to that, and need not: in iteration 11's scored run
  the store held under three blocks from the 81000th tick on, so
  squaring and the stone it takes were wanted, and hauls of stone came
  first among loads on other levels (D-182). No stone lay on the
  surface. It lay on levels 1 to 29, a climb away, and hauling, keen
  50, is weighed below crafting, eager 150, and below the fungus stalks
  on the surface the carpenter's bench takes; the miners, who gather
  what work wants as they dig, carried two fetched blocks each, the
  weight they would have gathered stone with. It is no fault of demand,
  and is left as it is (the scorecard's Next).

### D-229 A new bedroom is dug by the miners at work now

- **Decision:** The plan's bedroom where the miners work below (D-222)
  is sited by where the miners are now: of the living dwarves at work
  mining, below the first level, on the level where most of them are,
  the nearer the surface of two alike, by the first of them there
  (`Survey::miners`). With none at work, it goes by the rock marked to
  dig, as before. The plan reads each dwarf's `Walker`. Bedrooms built
  stay where they are; their owners own them (D-167).
- **Why:** Iteration 11's Next #2. Its bedrooms were dug on levels 4
  and 5 while the miners dug on 24 to 29: the bedroom went by the level
  with the most rock marked when it was sited, the foot of a stair down
  to it, early, and the miners moved on.
- **Consequence:**
  `plan::tests::short_of_rooms_the_plan_digs_a_bedroom_by_the_miners_at_work_now`
  (a miner at work on level 2, rock marked on level 1: the door on 2;
  without the miner, on 1, as D-222's test still shows).

### D-230 A tired dwarf may sleep rough where it is

- **Decision:** A new task, `rough`, "sleeping rough": the dwarf lies
  down on the floor where it is. A rule offers it once the dwarf is
  below half its rest, scored as a bed's sleep is, its weariness and
  the climb back (`weary_reserve`), less what a bed is worth to it,
  `bed_worth`, a sense: the mind setting `comfort` (300, some seven
  levels' climb) by its sloth, in thousandths, as its tiredness weighs
  with it. A bed wins while the walk and climb to it are less than that;
  further, the floor. Asleep there it rests as it would in a bed (the
  body's `rest` knows no beds, D-80); woken rested in the task, it feels
  `slept_rough` (a setting of `feel`, −100), where in a bed it feels
  `woke_rested` (+100). Falling asleep spent, with no rest left, is as
  it was (D-80).
- **Why:** The owner asked for it. Miners dug on levels 24 to 29 and
  slept on 4 and 5 or the surface: a climb of twenty levels and more to
  bed and back.
- **Consequence:**
  `scenes::work::a_tired_dwarf_far_from_a_bed_sleeps_rough_by_its_temper_and_a_near_bed_wins`
  (on `bed-levels`: of sloth 200, a bed a climb and 23 tiles off, it
  sleeps on the floor; of sloth 1000 it goes up to the bed; with a bed
  beside it, there; A/B: without the rule it walks to the bed) and
  `a_dwarf_waking_on_the_floor_where_it_chose_to_sleep_rough_is_the_gloomier`.
  `mind::SLEPT_ROUGH`, `choice::COMFORT`.

### D-231 The viewer tells a sleeper in a bed from one on the floor

- **Decision:** The look viewer's `dwarves` says of a dwarf asleep
  "asleep in a bed", on a bed's tile, or else "asleep, floor (TASK)",
  with the task it was at: sleeping rough by choice (D-230), or fallen
  asleep spent on its way to bed or at its work.
- **Why:** A body asleep does nothing, and `tasks` leaves it not
  `working`, so every sleeper read "sleeping (on the way)". Iteration
  11's tally of 147 "sleeping (on the way)" against 10 "sleeping" was
  mostly dwarves asleep in their beds: a tally from the same snapshot,
  read anew, saw 203 asleep in a bed, 79 on the way to one, 5 at it
  before sleep and 4 asleep on the floor, of 1350 looks.
- **Consequence:** The skill's note on the tally says so.

### D-232 A new thing in an old one's slot is seen, and a dwarf's own seen thing is its own

- **Decision:**
  - **Seeing.** A body's memory of a thing takes a sighting of its slot
    only while the thing it remembers lives. A new thing in a dead
    one's slot (a pick sharpened at the forge is made anew, D-203) is
    remembered as itself.
  - **Its own.** Of the picks a dwarf weighs as its own, besides those
    it remembers as its own or digs with, is any it owns (`Owner`, D-164)
    that it remembers seeing, not gone.
- **Why:** In this iteration's second run mining stopped at the 20th
  minute and never began again: three miners walked round the
  workshops "mining (on the way)" for an hour and a half, each looking
  for its own pick. Each pick had been sharpened, so the thing each
  remembered as its own was dead; the new pick in the same slot lay a
  tile away, but perceive gave its sighting to the dead memory, which
  took nothing from it, and the new pick was never remembered. Had it
  been, it was not the dwarf's own to the mind, and a pick known gone
  is searched for before one lying loose (D-210). Iteration 11's run
  may show it too: at its end four dwarves remembered a pick of their
  own gone, and four of nine carried one.
- **Consequence:**
  `perceive::tests::a_new_thing_in_the_slot_of_one_remembered_gone_is_seen_as_itself`
  and
  `scenes::minds::a_dwarf_that_lost_its_pick_takes_up_another_of_its_own_it_sees`,
  each failing without its half. The dead memory of its own stays, as
  any gone memory of its own does (D-78), ranked below the one seen.

### D-233 A bedroom marked below that the miners have left behind is withdrawn

- **Decision:** D-229 reworked, as the owner asked. The plan withdraws
  the marks of a bedroom dug below the first level, nothing of it built
  yet (its door, its bed's place and its rock still to dig), once every
  miner at work below is farther from it, in levels, than the climb a
  bed is worth to a dwarf at most: `comfort` (D-230) in the walk of
  `distance` a tile and the climb a level, seven levels (`plan`'s
  settings `comfort` and `distance`, as `tasks` has them). It keeps one
  a builder is on its errand for, one walled on open ground, and one
  whose bed is built. With no miner at work below, nothing is known of
  where they go, and it keeps them all. Withdrawn, the room no longer
  counts as begun (D-191) nor keeps its blocks from the workshops
  (D-223), so a colony short of rooms marks a new bedroom by the miners
  where they are now (D-229). The miners at work are now also those on
  their way to their rock, where they head (their Destination): at any
  moment few are at the rock itself (13 looks of 1,200 in run3's last
  half hour), so the miners at work alone came and went with every
  drink.
- **Why:** Iteration 12's Next #1. In its scored run five bedrooms were
  marked on level 5, where the miners were at the 15th minute, and
  never built: no builder would carry blocks five levels down and then
  twenty. Their door marks held the colony's blocks (D-223) and its
  count of rooms begun (D-191) for an hour, so the workshops waited
  until the 80th minute and no bedroom was marked where the miners went.
  Of the two ways the owner offered, keeping a mark's blocks only once
  a builder is on its errand for it would have freed the blocks but
  left the five doors counting as rooms, so no bedroom would be marked
  by the miners either; and it would undo D-223, whose reason (a
  workshop nobody asks for taking a door's blocks) still holds for a
  room the builders will reach. Withdrawing a room the miners have left
  frees both, and follows from the dwarves: none would walk to a bed
  that far rather than sleep on the floor (D-230).
- **Consequence:**
  `plan::tests::a_bedroom_marked_below_is_withdrawn_once_every_miner_is_farther_than_a_bed_is_worth`
  (A/B: with the withdrawal toggled off it keeps every mark). Bedrooms
  withdrawn may have been partly dug; their rock dug stays floor. D-229's
  test keeps its assertions; a supply marked on the miners' level is
  added to its setup, as the plan now marks one first (D-235).

### D-234 Sleeping rough is left to its settings: beds and supplies near the work make it rarer

- **Decision:** Sleeping rough (D-230) keeps its rule and its settings
  (`comfort` 300, `slept_rough` −100). The owner asked that a reachable
  bed win far more often than in iteration 12's scored run, and that it
  be tuned through its settings or weighing if it did not fall once
  beds and supplies came nearer the work. Measured in this iteration's
  scored run, it fell without tuning.
- **Why:** In iteration 12's last half hour (from the 162000th tick, 150
  looks a dwarf) the dwarves were seen asleep on the floor by choice 95
  times against 70 in a bed: the bedrooms marked for the miners lay
  five to thirty-five levels above them, unbuilt. In this iteration's
  scored run, over the same half hour, 145 asleep in a bed against 33
  asleep on the floor by choice (and 7 fallen asleep spent), with 21
  looks walking to a bed against 17. A bed within the climb it is worth
  wins, as D-230 meant; raising `comfort` would have sent the easy-going
  up twenty levels to bed again.
- **Consequence:** None in code. D-230's test keeps its expectations.

### D-235 Supplies of water, drink and food by the miners at work below

- **Decision:** As the owner asked:
  - **The place.** The plan marks a supply (a mark of kind 7) where
    the miners work below, on the level where most of them are at work
    now, as D-229 finds it, on the free floor nearest the first of
    them, while none is marked on that level. It takes no blocks, so it
    comes before the ore and the workshops, after the beds. A supply
    that is no miner's nearest, another being as near each of them, is
    withdrawn, unless a dwarf is carrying something down to it (D-233's
    `left_behind`); what lies there stays, for the next to take down.
  - **The cask.** Two new kinds that hold water for a supply: a
    `stone-jar`, hollowed of two stones at the mason's bench, and a
    `water-cask`, of four stalk planks at the carpenter's bench, each
    kept in its bench's store one at a time (`most: 1`). Each holds 6,000
    water (`soaks`, as a mop's water is held, D-219), and lying loose
    offers to be drunk from (`offers: "pools"`, D-161). A dwarf weighs
    making one by what a new cask would spare the miners at a supply
    with fewer casks than workers, while none lies spare (`want` on the
    `craft` rule, `+ want * care / 1000`, as on the stocking rule): so a
    mason that cares hollows a jar before it squares a block, the
    bench's first recipe, and only while one is wanted.
    Made, a cask is asked to drink, as a mop is: so it fills at a pool
    by the shared `water` system's Drink, a sip a tick, and a dwarf
    drinks from it, or fills its skin, by the same Drink. Water is
    conserved: it only moves.
  - **Stocking, a dwarf's choice.** A new task, `stock`, "stocking a
    supply", and a rule, `stock a supply`, at the places `provisions`:
    `work + keen + want * care / 1000 - away - climb`. Its `want`, a
    place sensor, is what the thing would spare the dwarves at work on
    the supply's level: how many they are, by how short the supply is of
    it in thousandths, by the climb each would make otherwise, to the
    nearest pool for water and to the surface for food. A supply wants a
    cask's worth of water and a dish for each of them, less what lies
    there and what is being carried down to it. So the carriers are
    those who care for others, the more the deeper the supply and the
    more who work there, weighed against the whole errand's walk and
    climb, as a builder weighs its blocks' (D-228): to the thing, to the
    nearest pool for a cask not full, and down to the supply. The things:
    a cask from the store or lying where no supply is, while the supply
    has fewer casks than workers; an empty cask at the supply, to go up
    and be filled; and a dish or a drink a recipe made, in a workshop's
    store. Each thing goes to the supply where it is wanted most for its
    way there. With the thing in hand the dwarf is busy at it, as a
    hauler with its load (D-128); a cask not full it takes to the pool
    nearest, the fewest levels away, where the cask fills (a new part of
    the body's habits, `vessel`); then down, and sets it at the supply.
  - **Ownership.** What is stocked is the colony's: the casks are made
    for the bench's store, not kept, and the food comes from the
    workshops' stores, where food is free to any dwarf (D-120). Food
    that costs coins, the stall's meals, is the trader's (D-138), and is
    never stocked. A cook or a brewer is paid wages for its work from the
    colony's coffer (D-164), so a dish at a supply is paid for by the
    colony, as one in the hearth's store is.
- **Why:** The owner asked for stockpiles of basic needs near remote
  work. In iteration 12's last half hour the miners on levels 24 to 41
  were seen 223 times "drinking (on the way)" and 119 drinking, and 285
  "mining (on the way)" against 13 mining: a drink at the pool on the
  surface or on level 24 was a climb of up to forty levels each way.
- **Consequence:** `tasks::supply`, with
  `a_supply_wants_a_cask_and_a_dish_a_worker_by_the_climb_each_spares`
,
  `a_supply_takes_a_cask_from_elsewhere_only_while_it_has_fewer_than_its_workers`
,
  `a_new_cask_is_wanted_while_a_supply_lacks_one_and_none_lies_spare`
  and `a_thing_goes_to_the_supply_it_spares_most_for_its_way_and_a_cask_only_by_a_pool`;
  `plan::tests::the_plan_marks_a_supply_by_the_miners_at_work_below_where_none_is`
  and `a_supply_is_withdrawn_once_another_is_as_near_every_miner`; and,
  on a new scene, `supply`, `scenes::supply::a_dwarf_fills_a_cask_from_the_store_at_a_pool_and_sets_it_down_at_the_supply_below`
  (A/B: without the cask asked to drink it never fills, and never goes
  down), `a_miner_below_drinks_from_a_cask_at_its_supply_rather_than_climb`
  (A/B: a cask is no pool to drink from, and it stays thirsty) and
  `a_dish_in_a_store_is_carried_down_to_the_supply` (A/B: no dish
  offered, none goes down) and
  `a_mason_that_cares_hollows_a_jar_for_a_supply_that_lacks_one_before_blocks`
  (A/B: without the want it squares blocks) and
  `a_dwarf_stocking_a_supply_no_longer_marked_gives_its_errand_up`
  (A/B: it stays at the errand). For the check's coverage,
  `trades::tests::the_roles_system_leaves_a_dwarf_on_its_turn_as_it_is_with_nothing_to_change`:
  the changed scenes no longer had a dwarf look about and keep its
  roles. The stone jar came after
  the iteration's first run: no cask of staves was ever made there, as
  47 fungus stalks lay unhauled on the surface for want of a hauler
  (iteration 12's Next #4), and no plank was made. The water a carried cask holds weighs
  nothing, as a waterskin's never did: the catalogue weighs a thing by
  its kind (an open question). In the iteration's two runs only dishes
  went down (27 and 29 set down, 26 and 28 eaten): the miners worked
  within two levels of a pool for most of each run, where a cask spares
  nothing, and no cask was ever carried down.

### D-236 A dwarf trusts water and food near it and keeps back no climb for them

- **Decision:** A dwarf below half its water no longer adds the climb
  back (`reserve`, D-151, D-211) to its thirst while water it can walk
  to on its own level, a pool or a cask, holds what it would drink; nor
  to its hunger while it knows of food lying on its own level. Two new
  sensors, `water_near` (the most water such a pool or cask holds) and
  `food_near` (the ripe food it remembers lying there).
- **Why:** The owner asked that a dwarf trust a supply it knows is
  stocked. The reserve makes a need below half weigh the climb to the
  surface, so that a dwarf far below turns back in time; with water
  three tiles off there is nothing to turn back for, and the reserve
  sent a miner at 45% to drink at once, a break for each few tiles.
  Without it, a miner by a stocked supply mines on until its thirst
  alone outweighs its work, and drinks its fill then: longer work,
  fewer breaks.
- **Consequence:**
  `scenes::supply::a_miner_deep_below_by_a_cask_that_holds_what_it_would_drink_mines_on`
  (A/B: with the reserve kept, it drinks at once). A pool on its own
  level is water near as a cask is; D-211's test keeps its assertions.

### D-237 The viewer shows the supplies and how far the living below are from water and food

- **Decision:** The look viewer's `map` draws a supply as `S`; `tile`
  says a supply's mark, and the water any thing there holds of its most;
  and `score` prints a line `supplies`: the supplies marked and their
  levels, the water in the casks there and the dishes, what was set down
  and taken this session, and the mean levels the living below are
  from water and from food. The counts are kept beside a snapshot, after
  the slips; a snapshot saved before has none.
- **Why:** The owner asked for the stockpiles in the viewer and the
  scorecard, how stocked they are and the walk to drink and eat.
- **Consequence:** The scorecard's metrics gain `supplies`.

### D-238 The check runs each test once

- **Date:** 2026-12-08
- **Decision:** `cargo xtask check` no longer runs the workspace's tests
  plainly and then again under coverage. Coverage (`cargo llvm-cov`)
  runs every test but the ignored ones, and fails the check on any that
  fails; then `cargo test --workspace -- --ignored` runs only the ignored
  ones, plainly, as before. The look viewer gains `profile N`: it plays N
  ticks timing each system (`tick_timed`) and lists where the time went.
- **Why:** The owner wants a colony iteration to take twenty to thirty
  minutes at most, and the check took ten to eleven, run once or more an
  iteration; the games suite alone, 166 seconds of it plainly, ran twice.
  The ignored tests stay out of coverage, as D-119 left them: the
  seeds' test adds nothing to it and would run slower instrumented.
- **Consequence:** Every test still runs once and a failing one still
  fails the check; the ignored ones now run after coverage instead of
  before it. A profile of the colony at the 162,000th tick: about 5.7 ms
  a tick, of which `think` takes 4.9 and `tasks` 3.6 on its critical
  path; every other system runs beside them.

### D-239 A small colony's minds, each on a core

- **Date:** 2026-12-08
- **Decision:**
  - **Runs as long as share the jobs out.** Work split side by side in
    the colony (`think`, `tasks`, `feel`) goes to each core in runs as
    long as share it over every core, at most `SIDE_BY_SIDE` (16): a
    colony of nine dwarves thought on one thread, nine minds of 200 to
    400 µs each in a row, as nine is fewer than a run of 16.
  - **The ground unchanged, not sorted to compare.** The minds kept each
    level's ground while what it is made of is the same (D-133), but
    sorted every chunk, lode and air by level every tick to see so. The
    columns they are made of are now kept whole beside the levels last
    worked out, and while they are the same, to the word, so is every
    level; only when they differ are they sorted by level as before.
  - **The view's pieces in turn.** The six pieces of the view `think` and
    `tasks` share are worked out on one thread: starting five threads
    took longer than the pieces.
  - **What every builder asks, once.** The tiles of the plan's sites and
    beds, and which walls and doors are walled, are worked out once a
    run, not by each builder for each site against every mark; where a
    builder fetches blocks, once for each number of blocks it lacks.
  - **The nearest loads without sorting every load.** A hauler weighs
    the three first loads on its level and on others; they are picked
    out (`first_few`) rather than every loose load sorted. Their keys
    end in the load's slot, so they are never equal and the three are
    those sorting gave.
  - **A recipe's makings in place** (`Makings`), not a list of their own.
- **Why:** The owner wants a colony iteration to take twenty to thirty
  minutes, and a two-hour replay took sixteen to nineteen. Measured with
  `profile` and timers round the phases of a mind: `think` was the tick's
  critical path, 3.9 ms a tick at the 162,000th, half of it working out
  what every dwarf shares (the ground 0.3 ms, the view 0.3, the recipes
  worth working 0.5) and half the nine minds in a row (2 ms), of which a
  third was the haul (every loose load sorted for each dwarf).
- **Consequence:** The world is the same to the byte: snapshots played
  9,000 ticks from the 162,000th and 18,000 from the start match those
  before every change. At the 162,000th tick the colony plays 344 ticks
  a second, from 213; at the 54,000th, 416, from 273. `think` takes 2.0
  ms a tick, from 3.9, and `tasks` 2.0, from 3.0. Tried and dropped:
  building the viewer with fat LTO and one codegen unit (no gain), and a
  pool of threads for `cores::side_by_side` (rayon), which was slower.
  What is left: `think` and `tasks` each work out the same shared setup,
  about 1.3 ms, apart and on one thread (the recipes worth working, the
  chests and rooms, the hauls), each piece 0.05 to 0.13 ms; the minds'
  crafting choice, about 60 µs a dwarf; and starting threads, which on
  this machine costs 20 to 30 µs each, for every system's split work.

### D-240 What the minds share worked out once, and each side's share

- **Date:** 2026-12-08
- **Decision:**
  - **Each piece the minds share, once a frame.** `think` and `tasks`
    read the same frozen world, so what both work out alike of it before
    any dwarf's mind is kept for the frame (`Common`, by the settings it
    reads: the ground's size and the trader's prices; a system with
    other settings works out its own): the view (D-133), the minds of
    each species, the chests and rooms, what is offered, the ground, what
    the recipes take and the loads to haul, the recipes worth working,
    the decor on each level and the levels reached. Each is worked out by
    the first system to ask; `think` asks first for the recipes worth
    working, and `tasks` for the view, the ground, the loads, the minds
    and the rest, so that they work out their shares side by side.
  - **The recipes kept while they are the same** (`Book`): parsed, those
    making each kind, what each role takes, what is kept stocked, and
    each recipe's kinds numbered, kept while the Recipe column is the
    same to the word. What can be come by and how many makings away each
    kind is are worked out over those numbers, the recipes already done
    with set aside, and come to what asking every recipe again at each
    step did (a test compares them). Which recipes are of a built
    workshop and within reach, and kept for what wants it, are worked out
    once, not asked again for each recipe a mind weighs.
  - **A mind asks only of what is worth working.** The recipes a dwarf
    could craft, and what its work takes, are sought among those worth
    working, for any or for it, not among all 700; what the colony
    needs and makes of them, its spare things to take apart, and the
    kinds it can come by now are worked out once a frame, and each mind
    adds its own.
  - **A kind's makings looked up in place** (`does` lends the words, as
    `ColumnRef::get` does, rather than copying them).
  - **The ground as the senses take it kept** while its chunks, its air
    and its solid things' tiles and sizes are the same to the word:
    `perceive` and `hear` built it anew every tick, 0.4 ms.
  - **An old frame let go of on a thread of its own:** freeing a frame's
    shared pieces took the system first to ask for a new frame 60 µs.
  - **Written columns copied side by side only when the words pay for a
    thread** (`COPY_WORDS_A_THREAD`, 500,000): the colony's 700,000 words
    took 0.19 ms a system to a thread, 0.15 on two threads, and 0.14 on
    one.
- **Why:** The owner wants a colony iteration to take twenty to thirty
  minutes, and the two-hour replay, its longest step, took 563 seconds.
  Measured with `profile 900` and timers round the phases of a mind, the
  tick's critical path was `think`: 1.47 ms of setup that `tasks` worked
  out again beside it, then nine minds of about 260 µs each, started on
  threads 200 µs late on average.
- **Consequence:** The world is the same to the byte: 9,000 ticks from the
  162,000th and 27,000 from the start match the snapshots before, after
  each change, and the whole two hours matches the last scored run's.
  The two-hour replay takes 413 seconds, from 563. In ticks a second
  at the 54,000th and the 162,000th (`profile 900`; two runs differ by
  up to 4%): before, 422 and 342; the shared pieces, 461 and 370; the
  recipe book, 508 and 412; old frames freed apart and the copy on one
  thread, 551 and 434; the minds asking only what is worth working, 575
  and 459; the sensed ground kept, 590 and 467 (`perceive` 0.58 ms a
  tick from 0.92, `hear` 0.26 from 0.66). `think` takes 1.2 ms a tick,
  from 2.0. Tried and dropped: a pool of kept threads for
  `cores::side_by_side`, woken by a condvar or spinning first, made the
  colony 6 to 7% faster, but lending a caller's borrowed work to a kept
  thread takes `unsafe` code, which the domain forbids; threads started
  as a tree, two by each, gained nothing for the minds and tripled the
  copying's time, starting threads for cheap work; spinning longer
  before sleeping was slower. What is left: `think` is still the
  critical path, 1.2 ms; of it, its nine minds take some 600 µs, each
  started 200 µs late on average, as starting a thread here costs 20 to
  30 µs (the pool above, should the owner allow `unsafe` in one place);
  the minds' long tail, no one part over 25 µs a dwarf; and the frame's
  shared links and places (0.06 and 0.18 ms), asked for by many systems
  at once.

### D-241 Tiles drawn as pixel grids in data, in one oblique style

- **Date:** 2026-12-08
- **Decision:**
  - **The art is data.** A tile is a grid of characters in a sprite file
    under `packages/games/{game}/data/art/`. A key maps each character to
    a step of a named ramp in the game's `palette.txt`. Each ramp has 3
    to 5 steps from shadow to highlight, with a slight hue shift, and the
    light falls from the top left. A family of tiles is one or more
    shared grids with layers (`from:`) and ramp swaps (`swap:`), not
    copies. `scripts/art/sprites.py` compiles the files; `lint.py` fails
    a sprite with a colour outside the palette or a character outside its
    key, and reports silhouettes lost on the floor or the rock and tiles
    lit from the wrong side; `preview.py` draws contact sheets,
    before/after sheets and a mock scene, drawn as the renderer draws it.
    Only Python's standard library is used.
  - **One oblique style.** Everything is seen from three-quarters above
    and fits its tile of at most 32 by 32 pixels. Rock is a grey-violet
    cap; where open floor lies south, it shows a lit face of 14 pixels at
    the bottom of its own tile, so the walls read as ledges. The floor is
    brown irregular flagstones, softly shadowed by rock to its north and
    west, as are the caves' own floor and the grass. Water shows its banks
    at a pool's edges. Ore is the rock with seams of gold. Things show
    their top and front, and a short translucent shadow to the bottom
    right. The environment is brighter than D-147's.
  - **Ground by its neighbours, by name.** A sprite's `sides:` makes its
    tile for each set of open sides, `{name}-{sides}` in "nesw" order,
    by layering each side's part over it. `autotiles.txt` maps each of
    the renderer's masked families, `{family}-{mask}-{variant}` (D-147),
    onto them: which neighbours give a side (`open`: those not set, as
    rock's face; `set`: those set, as the floor's shadow), the sides its
    sprites draw, and the sprite of each variant. Rock, ore, the floor,
    the caves' floor and grass have four patterns cut from one block of
    two tiles a side, as the renderer's period of 2 lays them, so they
    join without a seam.
  - **A marker can be drawn by its neighbours.** A tile rule of the
    appearance may be `autotile`, with a `period`, as a terrain rule is:
    its entity is drawn with `{on}-{mask}-{variant}`, the mask set by the
    neighbours another entity of the rule covers on the level shown. The
    colony's pools are, so that a pool of four tiles shows one bank.
  - **The pipeline.** `scripts/tileset.py` compiles the game's art and
    draws every tile of the atlas that a sprite draws from it, and every
    tile of the families; the rest is drawn by the old code until it is
    brought over (things next, then the workshops, furniture, dwarves,
    faces, bubbles, marks and font). The RON index's format is the same.
    `colony32.py` no longer draws the ground.
  - **The check.** `cargo xtask check-art`, part of `cargo xtask check`
    and CI, runs the lint with `--strict`, the art's Python tests, and
    `scripts/tileset.py --check`, which fails if a committed atlas is not
    what the script draws.
- **Why:** The owner approved the style and the tooling. Code that places
  rectangles and discs hides the picture: a tile in `colony32.py` cannot
  be seen without running it, and changing a pixel means changing
  arithmetic. A grid is the picture: it can be read, diffed and edited a
  pixel at a time. `items16.py` already drew things this way, as grids in
  Python strings with colours derived by lightening and darkening; this
  takes the data out of the code (data over code), and chosen ramps
  replace derived shades, so shadows lean cool and highlights warm. One
  palette and one light make the tiles agree with each other; the lint
  keeps them agreeing and catches things that would vanish on the
  ground. A preview in a scene shows what a single tile hides: a floor
  busy enough to swallow the things on it, or rock that repeats as a grid.
  A table of families keeps the mapping from the renderer's masks to the
  art in data, not in code. Nothing checked that the committed atlases
  were what the script draws.
- **Consequence:** The art is text: some 2,700 lines for the ground, the
  first dwarves, furniture and things, more than the code it replaces,
  but each line is a picture. Noise-based textures (rock slabs,
  flagstones, the caves' floor, grass, veins) were laid out with
  throwaway scripts and are then the source; running such a script again
  would overwrite edits made by hand. A new colour is a palette change,
  which the lint enforces. `tileset.py` depends on `scripts/art`, and
  draws the atlases in 0.6 seconds, from 4.5, without the old ground
  code. The colony's atlas draws 336 tiles of six families and 34 single
  tiles from the art (seven of the ground's, among them a hole, stairs
  and a puddle; five dwarves; the forge, anvil, mason's bench, hearth
  and bed; a barrel; and 16 things); its other 547 are the old code's. The first dwarves, furniture and things are in the new
  style among the old, until they are brought over. The pools gained 16
  tiles, one for each mask.

### D-242 Things drawn by their looks, from shapes in data; ground in blocks of four

- **Date:** 2026-12-08
- **Decision:**
  - **A thing is drawn by its look.** A kind's `look` in the content,
    `("SHAPE", main, accent)`, is drawn by the sprite `look-SHAPE` of the
    art's `things.sprites`, a 16-pixel grid in two stand-in ramps, `main`
    and `accent`, swapped for ramps derived from the look's two colours.
    The art's `looks.txt` names the content files read; a sprite drawn
    by the kind's own name wins over its look. There are 174 shapes for
    the 499 things. Each shows its top, lit from the top left, a front a
    step or two darker, an ink outline and a short contact shadow to the
    bottom right, and sits in the middle of its 32-pixel tile.
  - **Ramps derived from one colour.** A swap may name a colour,
    `main=#c87846`, for the ramp the palette's `derive:` line makes of
    it: for each step, how far the lightness moves toward black or white,
    how many degrees the hue turns toward a cool blue (shadows) or a warm
    yellow (light), never past it, and how much saturation changes; the
    colour itself is the step that moves none. A grey takes the hue it
    turns toward. A swap to a ramp swapped in turn follows on, so a
    shape can be layered from parts (`olump[stone=main]`).
  - **Things of a shape differ by more than colour.** Ores by their
    fleck (`ore-nugget`, `-vein`, `-crystal`, `-glint`), cut gems by
    their cut (`gem-cut`, `-step`, `-cabochon`), rough ones by their
    habit (`gem-rough`, `-nodule`, `-cube`), stone by its lump (`lump`,
    `lump-angular`, mottled in its accent), metals by the sheen of their
    accent. Thirty-three kinds' looks name these new shapes, and the
    tapestry's two colours are swapped, so that its rod is the lit one.
  - **A barrel is a thing's size.** It is a stack a dwarf carries and
    stands in front of, as a chest, a table or a bed of the catalogue
    is; drawn at 32 it would hide the dwarf carrying it and dwarf the
    other things. Its look draws it at 16. The 32-pixel barrel is kept
    as `barrel-standing`, for when things placed as furniture are drawn
    whole.
  - **Ground in blocks of four.** Rock, ore, the floor, the caves' floor
    and grass have sixteen patterns each, cut from one block of four
    tiles a side, laid by the appearance's `period: 4`. The rock's slabs
    are of uneven size, some grainy, some cracked; grass and the caves'
    floor have smaller, softer patches. Patterns are named `-b` to `-r`,
    skipping the letters of the sides.
  - **Ore set in the rock.** Each ore pattern has a cluster or two of
    gold nuggets in a patch of pale quartz, each nugget lit at its top
    left and sunk in a socket shadowed at its bottom right, inside its
    own tile.
  - **The pipeline.** `scripts/items16.py` is removed, and `tileset.py`
    no longer draws the first catalogue's things; a tile the art draws
    is added to the atlas if a tile rule lists it among its `values`, as
    the things' rule does. The lint checks a thing's contrast on the
    caves' floor and on grass as well as on the floor and rock.
- **Why:** The owner approved the style for the ground, the first
  dwarves and some things; the other 480 things were still the old flat
  icons. A look is already data, a shape and two colours, so the art
  draws the shape once and the content keeps choosing colours: a new
  kind needs only a look, as before (D-137), and a new shape one grid.
  Ramps derived by one rule shade every material as the palette's
  chosen ramps do, cool in the shadow and warm in the light, and keep
  each thing's colours those its content gives; adding some 340
  colours' ramps to the palette by hand would have named each colour
  twice. Telling ores, gems and metals apart by shape as well as colour
  keeps them apart for a player who sees colour poorly. The block of
  two tiles repeated every 64 pixels and read as a grid across a level
  of rock; a block of four repeats every 128, and uneven slabs hide even
  that. Thin gold veins read as squiggles laid on the rock; nuggets in
  quartz, shadowed into it, read as ore at the game's zoom. A pool's
  seam in the middle (seen in a screenshot of D-241) was gone once
  pools were drawn by their neighbours; it does not show at zooms of 31
  to 128 pixels a tile.
- **Consequence:** The colony's atlas has 1,877 tiles, 1,296 of them the
  ground's families (up from 336), 3,776 pixels tall; 1,811 are drawn
  from the art and 66 by the old code (the workshops, trader, goat,
  trees, faces, bubbles, marks and font). `tileset.py` takes 1.6
  seconds. The floor-like families store each pattern 16 times, once a
  mask, though only four differ; an atlas index that let names share a
  tile would save 768. The shapes were laid out by a throwaway script
  from the old 16-pixel grids, then the ores and gems redrawn; some
  shapes (vessels, tools) are still drawn from the side rather than
  from above. A thing's colours are checked against the palette with
  its derived ramps, not against a list of named ramps.

### D-243 Every colony tile drawn from the art; tiles drawn alike share a cell

- **Date:** 2026-12-08
- **Decision:**
  - **The rest drawn as data.** The workshops, the trader and its stall,
    the goat, the trees and saplings, the faces, speech bubbles, the
    heart, the plan's marks and the font are sprites in the art, in the
    oblique style but for the interface. A workshop is drawn by its look
    as a thing is (D-242): a line `from ../content/workshops.ron as
    workshop-{shape}` of `looks.txt` draws each by the 32-pixel sprite
    `workshop-{shape}` of `workshops.sprites`, in the stand-in ramps
    swapped for its look's colours; eight shapes draw the twenty
    workshops with a look, and the still, the jeweller's bench and the
    drafting table, the only ones of their kind, are sprites of their
    own. The interface is flat, for reading at a glance, in the palette's
    colours and outlined in ink. A mark of the plan is a bracket in each
    corner over a faint tint of its colour, not a dashed frame. The font
    is a sprite a glyph, laid out once from `tileset.py`'s glyph table,
    which the other games keep.
  - **One way to draw a colony tile.** `scripts/tileset.py` draws a game
    with art from it alone: "empty", the tiles its appearance's tile
    rules name (by `on`, `off`, a terrain's `tile`, `over`, `facing`, or
    among `values`) and its groups' members, and its families. A tile
    named that no sprite draws fails it. Names quoted by the inspector's
    labels (`food`, `pick`, `heart`) are no longer tiles. `colony32.py`
    and `items.py` are removed, and with them the colony's part of
    `tileset.py`'s list of tiles, its doubling and centring; the ants'
    stone stays. The other games' atlases are unchanged, byte for byte.
  - **Tiles drawn alike share a cell.** In a game with art, a tile whose
    pixels an earlier one has is stored once: it comes after every tile
    with a cell of its own, and its entry in the RON index names the
    index of the one it shares, `cell: Some(N)`. The loader takes a
    tile's index as its cell's, so the renderer, its key textures and
    its average colours need nothing else; it fails an index whose
    shared cell is not one with a cell of its own. The atlas of a game
    with art is 32 tiles across.
  - **What a rule draws, refined.** A tile rule may name components
    whose entities it does not draw (`without`), tiles drawn in place of
    its own where its entity lies on one another rule draws (`over`),
    and tiles drawn while its entity walks north, east or west
    (`facing`), worked out from where its sprite was the tick before and
    where it is now. A dwarf's rule draws no goat; a dwarf asleep on a
    bed is drawn in it (`bed-sleeping`); a walking dwarf shows its back
    or its side (`dwarf-walk-n`, `-e`, `-w`), a goat its other side
    (`goat-e`).
  - **Shapes drawn again.** Vessels show their mouths from above, tools
    that stood upright lie on the ground, rock salt is two cubes, a ring
    lies flat, the beds of the catalogue are seen from their foot, and
    the flecks of lead, zinc and nickel ore sit in sockets of the ore's
    darkest step, so that they read.
- **Why:** Sixty-six tiles were still drawn by code in another style,
  three of them only because the inspector quotes their names; a second
  way to draw a tile is a second place to change it. The colony's atlas
  was 3,776 pixels tall, past the 2,048 a side WebGL 2 promises a
  texture, and 589 of its tiles copied others (the floor-like families
  draw the same tile for every mask with the same north and west): a
  name pointing at a shared cell keeps the format and the renderer as
  they are. A goat was drawn as a dwarf as well, under itself, because
  it has a mind; a dwarf asleep in a bed was drawn on its mat over the
  bed. A dashed frame on every tile of a stockpile read as a grid over
  the grass.
- **Consequence:** The colony's atlas names 1,880 tiles, all drawn from
  the art, in 1,289 cells, 1,024 by 1,312 pixels; `tileset.py` is 337
  lines shorter, and `colony32.py` (900) and `items.py` (236) are gone.
  The `barrel-standing`, `chest` and `table` sprites are drawn by no rule,
  as the colony places no furniture but beds and workshops: they wait
  for placed things to be drawn whole. A dwarf's facing is that of its
  last move: still, or walking south, it shows its task. The marks of
  neighbouring tiles are drawn each on its own, not as one region.

### D-244 Art stored as PNG family sheets with text indexes

- **Date:** 2026-12-08
- **Decision:**
  - **A sheet a family.** The colony's art is fifteen PNG sheets, one for
    each family: `ground` (rock and flagstones, each a block of four
    by four patterns, with their faces, edges and shades, and water),
    `veins`, `cave`, `grass`, `pits`, `dwarf`, `folk`, `trees`,
    `furniture`, `workshops`, `interface` (32-pixel cells), and `font`,
    `items`, `ores`, `things` (16-pixel cells). A pixel is a colour of
    the palette at any opacity: alpha 0 is clear, and a shadow is `ink`
    at 40% stored as alpha 102.
  - **An index beside each.** `NAME.txt` gives the cells' `size:`, then a
    line for each sprite, `NAME COLUMN ROW` or `NAME` alone for a sprite
    of layers, with its fields indented under it: `tags`, `from`, `swap`,
    `sides` and `old`, as the grids had them. What nothing used went:
    keys, `outline: auto` and `size:` on a sprite. A comment is a line of
    its own, as `#` also starts a colour in a swap.
  - **Recolouring by colour.** As no colour is in the palette twice (the
    palette fails if one is), a pixel's colour names its ramp and step,
    and a swap recolours it as it recoloured a key's reference: the look
    shapes in `main` and `accent`, the ores' parts in `stone` and `gold`,
    the gems in `ruby`, by swaps and by `derive:` from a kind's look.
    The ground is still composed from its parts by `sides:` and
    `autotiles.txt`.
  - **Converted, not redrawn.** Each sheet was written from the sprites
    as they compiled, a cell for each grid, with no swap applied; layers,
    swaps and sides stayed metadata. Every compiled tile was the same,
    `tileset.py --check` passed against the committed atlases, and every
    game's atlas stayed byte for byte the same. The `.sprites` files and
    the grid parser went: there is one source format.
  - **The palette for editors.** `sprites.py --palette` writes
    `palette.gpl`, a GIMP palette (which Aseprite loads) with every
    colour named as the art names it; the lint fails one that is not
    what `palette.txt` makes.
  - **Checks.** The loader fails a sheet that is not whole cells, a cell
    named outside its sheet or twice, a drawn cell no name points at, a
    sprite with neither a cell nor layers, and a field it does not know.
    The lint fails a sheet's pixel whose colour is not the palette's,
    naming its sprite, cell and place, and keeps its checks of contrast
    and light. `preview.py sheets` draws each sheet enlarged with its
    cells named.
- **Why:** The owner wants to edit the art in a pixel editor, and seeing
  a family side by side keeps its shading and proportions alike: a grid
  of characters shows one sprite at a time, in symbols, not colours. A
  ground block of sixteen patterns laid out as the renderer lays it can
  be drawn as one picture, its seams in view.
- **Consequence:** The art is 35 KB of PNG and 1,149 lines of index in
  place of 248 KB and 10,163 lines of grids. What the text format gave
  that is lost is a diff a pixel at a time: a change to a sheet is a
  binary change in review. The lint makes up for it in kind, as every
  pixel must still be the palette's and every tile is checked for
  contrast and light, and `tileset.py --check` in extent, as any change
  to the art that reaches the game shows as a changed atlas; and
  `preview.py compare` and `scene` show it side by side with the live
  atlas. An editor that blends or anti-aliases makes colours the lint
  fails, so a sheet is drawn with a hard pencil in the palette's colours.

### D-245 The colony's maps: distance fields, traffic and needs

- **Date:** 2026-12-08
- **Decision:** The colony keeps maps over its tiles (`maps.rs`):
  - **Distance fields.** The walk from each tile to the nearest water,
    food, bed, workshop, stockpile tile and stair end: a step a tile, a
    level `CLIMB` (10) tiles, up or down a stair. One search from all the
    places of a kind at once, over the floor the plan surveys; a solid
    place is reached from beside it. Steps go four ways, as the plan's
    other searches do, so a field is a little longer than a dwarf's walk
    on a slant. Derived, never saved: kept between ticks and worked out
    again only when one is asked for and the ground or the places differ.
    `Field::toward` gives the next step down a field, for a mind to walk
    by later; walking is unchanged.
  - **The traffic map.** A `Footfall` entity on each tile stepped on:
    `steps` rises by one with each living dwarf's step onto it.
  - **The need map.** On the same entity, for thirst, hunger and
    tiredness: a thousand each time a dwarf standing there turns to
    drinking, eating or a bed somewhere else, and the walk to where it
    chose to. `Doing`, on each dwarf, is the task it was last seen at.
  - **Fading.** The `maps` system halves every count every `fade_every`
    ticks (a setting; 5,400, three minutes of play), and lets a tile's
    entity go once nothing is left. Both maps are history, so they are
    the world's state, integers, and in its snapshots.
  - **The walk a need cost is the dwarf's own,** to the relief it chose,
    reckoned as a mind reckons a way, not read off a distance field. The
    request was for the field. But a dwarf drinks and eats only on its
    own level or the first (D-151): the field would say a pool one level
    up is eleven tiles off where the dwarf climbs ten levels to the
    surface, and no supply would be wanted.
  - **Knowledge.** The maps are what the colony knows: where dwarves were
    seen to walk, and what they went off to see to. A need met at hand,
    from a waterskin or a pack, and sleeping rough leave no mark. The
    plan's ground is what it already surveyed, as before.
- **Why:** The owner asked whether the systems keep heatmaps of tiles,
  and that the architect plan from such maps rather than by a script.
- **Consequence:** Unit tests in `maps::tests`, and
  `scenes::maps::a_dwarf_walking_to_the_well_marks_its_steps_and_its_thirst_where_it_struck`
  (A/B: steps or needs not counted, it fails). The viewer gains `heat
  [Z]`, a level's traffic and each level's needs, and `score` counts the
  supplies marked in all. The water, food, bed, stockpile and stair
  fields have no reader yet. Two new components: snapshots saved before
  carry no maps.

### D-246 The architect places supplies and workshops by the walk they spare

- **Date:** 2026-12-08
- **Decision:** The plan's list still says what comes next. Where, for
  two kinds of place, is now the candidate that spares the most walk:
  - **A supply** goes on the free floor nearest a thirst or hunger
    remembered below. It spares each need on its level the walk the need
    cost, less the walk to the supply. From the sum comes off one trip
    to stock it, the walk from the nearest workshop. It is marked only
    if it spares more than that trip, where at least one whole need is
    remembered, and one to a level: each is stocked for all at work on
    its level (D-235), so a second doubles what is carried down (a first
    run marked three on level 4). It takes no blocks and no digging.
  - **A supply is withdrawn** once less than one whole need is remembered
    on its level and no miner is at work there; never while a dwarf is
    carrying something to it, nor while nothing is remembered below.
    Before, a supply was marked as soon as most miners were on a level
    without one, and went once another was as near every miner.
  - **A workshop's site**, among the places allowed before (D-138): each
    tile's steps, by how much nearer the site is than the nearest
    workshop now, averaged over all steps, times `trips` (a setting, 10),
    less the walk to fetch its blocks from the mason's bench. Of two
    alike, the nearer the drafting table, as before. Its blocks are the
    same wherever it goes, and it takes no digging, so neither tells two
    places apart.
  - **When.** Every place is weighed only when a drafted step is marked.
    Looking whether to draft, every twenty ticks, the first place that
    will do is enough.
- **Why:** The owner's request (D-245), where it matters most. Supplies
  moved with the mining face (iteration 13's Next #4), and workshops
  went by the drafting table wherever the dwarves walked.
- **Consequence:**
  `plan::tests::a_supply_is_marked_where_it_spares_needs_more_walk_than_stocking_it_takes`,
  `a_supply_goes_where_it_spares_the_needs_remembered_the_most_walk`,
  `a_supply_stays_while_a_need_is_remembered_or_a_miner_works_on_its_level`
  and `a_site_goes_where_it_spares_the_traffic_the_most_walk`, each
  failing without its rule. The first and third replace D-235's two tests
  of the rules they replace. D-229's test no longer marks a supply first.
  `two_builders_never_hold_one_site_and_share_the_blocks_in_store` is
  played 700 ticks, not 1,000, with the same expectations: the hearth now
  stands elsewhere in its small hall, and by the 1,000th tick stone dug
  meanwhile had made blocks for a second workshop. A first supply now
  waits for a need to strike. Bedrooms and the stockpile are placed as
  before. `scenes::supply::a_supply_where_only_children_are_is_not_stocked`
  covers a line the changed runs no longer reached. Supplies marked in
  two hours fell from 67 to 17. Played two hours with the sites weighed
  and not, from seeds 1 to 3, the colony mined 600, 491 and 955 tiles
  against 459, 753 and 704: no difference one can tell from chance. At
  `profile 900` the colony plays 548 ticks a second at the 54,000th tick,
  from 573, and 465 at the 162,000th, from 468 (means of three).

### D-247 A thirsty dwarf too full to swallow takes the food out of its mouth

- **Date:** 2026-12-08
- **Decision:** A dwarf going to drink, at least two thirds fed, with
  food in its mouth or hand, takes it out and sets it down (the habit
  `emptying its mouth`, the object `mouthful`). A hand may take what its
  own body's mouth holds (`grasp`).
- **Why:** The check's four-seed test failed with D-246 in: a dwarf of
  seed 2 went dry standing at a pool. It was 99% fed with a mushroom in
  its mouth, and a full mouth cannot drink. The fault is older (D-208
  left the food in the mouth); the changed run only met it.
- **Consequence:**
  `scenes::needs::a_thirsty_dwarf_too_full_to_swallow_what_is_in_its_mouth_takes_it_out_and_drinks`
  (A/B: it keeps the food in its mouth). A related fault is left: a
  dwarf chewing is held at its old task while its stomach has room for
  a bite, however thirsty. In a run from seed 2 a miner, 99% fed, stood
  chewing on level 12 with drinking as its choice, and died.

### D-248 Hard thirst frees a dwarf from a mouthful its stomach has no room for

- **Date:** 2026-12-08
- **Decision:** A dwarf eating is held at its task until it has eaten, as
  before (D-208). Thirsty past hardship, it is held only while its
  stomach has room for all that is in its mouth, or in its hand.
- **Why:** In a run from seed 2 the miner Ragna, 99% fed, stood at its
  face with food in its mouth. A working body burns a little every tick,
  so its full stomach always had room for a crumb, which counted as
  eating. Its mind chose to drink from about the 129,150th tick; its task
  stayed mining, and it died before the 134,100th.
- **Considered:** letting hard thirst break any meal. It cut short the
  real meals of hungry, thirsty dwarves, which end soon by themselves:
  a scene's bedroom was not done in time, and fewer stones were hauled.
- **Consequence:**
  `scenes::needs::a_thirsty_dwarf_whose_full_stomach_takes_a_crumb_a_tick_stops_chewing_and_drinks`
  (A/B: it chews on and does not drink). Played on from the 126,000th
  tick of the same run, Ragna drinks, and lives at the 135,000th. At the
  water, D-247 has it take the food out of its mouth.

### D-249 Water on any level the stairs lead to is weighed

- **Date:** 2026-12-08
- **Decision:** `pools` climbs, as `beds` does (D-224): a dwarf weighs a
  pool, or a cask lying at a supply, on any level, a climb away by how
  many levels lie between. What a set that climbs finds on another level
  must be where the stairs lead, from where the dwarf is: each level's
  regions joined to the surface stair by stair (`joined_regions`), not
  only on a level a stair reaches. Beds are held to the same.
- **Why:** A dwarf below drank only on its own level or the surface, so
  one on level 18 climbed past a pool on level 14, and a supply's cask
  served one level. A cave can lie on a level the stairs reach and be
  walled off from them; a dwarf sent to a pool there would never arrive.
- **Consequence:**
  `scenes::supply::a_thirsty_miner_below_drinks_at_water_a_level_away_where_the_stairs_lead`
  (A/B: without pools climbing, it goes to the surface; judged by the
  level alone, it goes to a cask walled off) and
  `tasks::ground::joined_tests::a_cave_walled_off_from_the_stairs_is_not_joined_to_the_surface`.
  Played on from iteration 15's snapshots, miners on levels 17 and 18
  drink at level 14. The looks "drinking (on the way)" over 5,400 ticks
  fell from 43 to 33 from the 81,000th tick, and from 80 to 78 from the
  162,000th: a small gain. Food lying on other levels is still not
  weighed. The climb kept back (`reserve`, D-236) is still the climb to
  the surface, unless the water is on the dwarf's own level.

### D-250 A full dwarf's food keeps no hand from its work

- **Date:** 2026-12-08
- **Decision:** Food in a dwarf's hand goes into its mouth, and food in
  its mouth keeps its hand still, only while its task is to eat or it has
  room to eat (under two thirds fed). Otherwise its hand goes on with its
  work, with the food still in its mouth, and food in the hand is stowed
  or put down as anything else. And a miner takes up a thing of a kind
  that does not stack, as food, only with a place free in its pack.
- **Why:** In iteration 16's run mining stood still for 63,000 ticks. The
  miner Odelia, 99% fed, its pack full, hung its pick from its belt on
  the way to its rock and took up a mushroom, as four in its pack passed
  for a stack to join. The habit `eating` comes before those that stow
  and that take the pick, and claimed the hand for as long as the mouth
  was full; the mouth waited on a full stomach.
- **Consequence:**
  `scenes::work::a_full_miner_with_food_in_its_hand_and_mouth_puts_it_down_and_takes_its_pick`
  (A/B: fails with either habit as before) and
  `scenes::work::a_miner_gathers_a_mushroom_only_with_a_place_free_in_its_pack`
  (A/B: taken into a full pack). Between two thirds fed and full, a miner
  now stows a mushroom it comes by where it used to eat it. With that, in
  `two_builders_never_hold_one_site_and_share_the_blocks_in_store` the
  second workshop is done just after the 700th tick, not just before; the
  test plays 800. `grasp` still lets a thing that does not stack into a
  full container that holds one of its kind.

### D-251 A walker drops a waypoint that was built on

- **Date:** 2026-12-08
- **Decision:** `walk` keeps a planned route only while its next waypoint
  can still be stood on; else the walker goes straight or plans again.
- **Why:** The check's four-seed test failed with D-250 in: a dwarf of
  seed 3 went dry. Its waypoint to the hearth was (7, 21); a workshop was
  finished there while it walked, nobody near, as D-197 asks. A step
  towards a waypoint never asked whether the waypoint itself was open, so
  it stepped into the workshop, and could plan no way out. The fault is
  older; the changed run only met it.
- **Consequence:**
  `walk::tests::a_walker_whose_next_waypoint_was_built_on_goes_round_it`
  (A/B: it steps onto it). The four seeds fare well again.

### D-252 A dwarf goes only for what it can lift

- **Date:** 2026-12-08
- **Decision:** A dwarf weighs a load to haul, a thing to carry down to a
  supply, or one to steal, only if its hand can grip it and its body bear
  it (D-107), counting what it would first put down. A miner takes up
  what it comes by only if its hand can grip it; what its body can bear
  it weighed already. One of a stack is enough; a thing that does not
  stack counts with all inside it, as `grasp` weighs it.
- **Why:** A fungus-stalk weighs 6,000 grams and a hand grips 4,000.
  Workshops take stalks, so haulers went for them, and `grasp` refused
  every tick: from the 162,000th tick of iteration 17's run, 100 of 378
  looks over 5,400 ticks were dwarves at a load, not moving; the three
  looked at stood over a stalk with empty hands. A miner beside a
  stalk its work wanted hung up its pick, reached for it and dug nothing.
- **Consequence:** `scenes::work::nobody_goes_to_haul_a_load_too_heavy_for_its_hand`
  and `scenes::work::a_miner_beside_a_thing_too_heavy_for_its_hand_digs_on`
  (A/B: each fails without its half). Played on from iteration 17's
  snapshots, looks at a hauler standing still fell from 100 to 1, and
  from 50 to 0 from the 81,000th tick. Stalks, some 40 of them, still lie
  where they grew: no dwarf can lift one, so planks, pulp and charcoal of
  stalks cannot be made of them. Carrying with two hands, or a lighter
  stalk, is open.

### D-253 A dwarf steals only with a place free in its pack

- **Date:** 2026-12-09
- **Decision:** A dwarf weighs taking another's thing (D-170) only while
  its pack has a place free. One of the thing's kind in a full pack is
  not enough, though `grasp` would let it in (D-250).
- **Why:** In iteration 18's run 67 thefts were counted between the
  189,000th and 198,000th ticks. Helvi, its pack full, took Dorna's
  unfired vase, could not stow it, put it down for its next task and
  took it again, a theft and a crime each time.
- **Consequence:** `scenes::theft::a_dwarf_with_a_full_pack_steals_nothing`
  (A/B: fails without the rule). Played on from that run's snapshot at
  the 189,000th tick, the 67 thefts are 0. The things stolen were worth
  0 coins, so their fine is 0 and only conscience keeps a dwarf from
  them: still so.

### D-254 What a thing asked for is made of is hauled to where it is made

- **Date:** 2026-12-09
- **Decision:** A load goes to the workshop that makes a thing asked for
  aloud of it, while that workshop's store holds fewer than the recipe
  takes. Otherwise it goes to the first workshop that takes it (D-128).
- **Why:** In iteration 19's run one or two picks were carried from the
  27,000th tick on. At the 135,000th all six dwarves asked aloud for a
  stone pick, and hafts lay in the carpenter's bench, but never a stone:
  every stone hauled went to the mason's bench, the first that takes
  stone, and was squared into blocks. The dwarves' packs were full, so
  none brought two stones itself.
- **Consequence:**
  `scenes::work::stone_for_a_pick_asked_for_aloud_is_hauled_to_the_bench_that_makes_it`
  (A/B: no pick without the rule). Played on from iteration 19's
  135,000th tick, a stone pick is made within 15,000 ticks, the first of
  that run. That is slow: the stone lies many levels below, and bringing
  it up seldom outweighs other work.

### D-255 No hole shuts a dwarf in, and no load lures one into it

- **Date:** 2026-12-09
- **Decision:**
  - **Where a way down is dug.** The opener channels a floor only where
    the tile, gone, does not part the floor beside it (its open sides are
    joined round it), and where no other dwarf stands. In a corridor that
    leaves its end; with none, it digs a landing (D-202).
  - **Which loads are hauled.** A dwarf weighs a load on its own level
    only if it can walk to it, and one on another level only where the
    stairs lead from where it is (as water, D-249). A hole with no stair
    yet, or a level merely reached, is not enough.
- **Why:** In iteration 20's run the opener dug through (3, 1) on level
  29, the one tile between the stair's foot and (2, 1), where Torgun lay
  asleep, then left to drink before building the stair. Torgun died of
  thirst there. Haulers went for what lay at (2, 1), stood at the hole's
  edge until their mood was -1000, and one fell in, to a level with no
  way back. Mining stopped for the last 15,000 ticks.
- **Consequence:**
  `tasks::ground::parts_tests::a_tile_between_two_floors_parts_them_and_one_at_an_end_or_in_the_open_does_not`,
  `scenes::work::the_opener_opens_no_way_down_that_parts_the_floor` and
  `scenes::work::nobody_goes_down_for_a_load_where_no_stair_leads` (A/B:
  each fails without its rule; that no one stands on the tile has no test
  of its own). Played on from the 199,800th tick of that run, all 8 live
  and mining goes on. A loop of floor further off does not count as
  joined, so some tiles that would do are passed over.

### D-256 The opener takes blocks lying about, and waits for none

- **Date:** 2026-12-09
- **Decision:**
  - **Blocks lying about.** Short of a stair's blocks, the opener fetches
    the nearest: in the mason's store, or unowned and lying where it can
    walk, on its level or by the stairs, a level as far as a climb.
  - **No waiting.** The way the plan wants opened is work for the opener
    only while there is a stone block for it somewhere: in its packs or
    hands, the mason's store, or lying where it can walk.
- **Why:** In iteration 21's run Brakk, the opener, stood on level 24
  from about the 111,600th tick to the 126,000th, "mining" with no
  destination, until it had no company and its mood was -500. The
  mason's store had no stone block. Fourteen lay down the shaft, put down
  by openers on their way, two of them a tile from Brakk.
- **Consequence:**
  `scenes::work::the_opener_takes_the_blocks_lying_about_for_its_stair`
  (A/B: it builds no stair). That it does not wait has no test of its
  own. Played on from that run's 108,000th tick, Brakk keeps moving, and
  the way reaches level 29 by the 126,000th; at the end it is lonely
  again, at work far below the others.

### D-257 The way down is opened by a dwarf with room for its blocks

- **Date:** 2026-12-09
- **Decision:** The opener is the first miner, or else architect, whose
  pack has a place free or holds stone blocks already. A dwarf stows
  stone blocks from its hand only with such room; with none, its other
  habits put them down.
- **Why:** In iteration 22's run no tile was dug for most of the last
  90,000 ticks. Helvi, the opener, stood below with a stair's blocks in
  its hand and its pack full of its own pots and keys. The habit that
  stows blocks claimed the hand every tick, so it never dug, and no rock
  is marked while no way leads down. A stair is built of blocks in the
  pack. D-256, which sends an opener to blocks wherever they lie, made
  this likelier.
- **Consequence:**
  `scenes::work::a_miner_with_no_room_in_its_pack_for_blocks_leaves_the_way_to_one_with_room`
  (A/B: no stair is built). Played on from that run's 135,000th tick, 144
  tiles are dug in 27,000 ticks. With every miner's and architect's pack
  full, nobody opens the way until one has put something away.

### D-258 A thing already taken is not stolen again

- **Date:** 2026-12-09
- **Decision:** A hand's `Deed` says, of a thing taken, what it was taken
  out of. Taking another's thing is a theft (D-170) unless it came off
  the taker's own body, its belt, pack or other hand, or the taker is yet
  to be tried for stealing that very thing.
- **Why:** In iteration 22's run 454 thefts were counted. Masa had
  Ragna's pick on its belt, and each time it took the pick in hand it was
  counted a theft, and a crime. Masa was the judge, whom nobody tries, so
  the pick never became its own.
- **Consequence:**
  `scenes::theft::a_thing_it_carries_already_or_is_yet_to_be_tried_for_is_not_stolen_again`
  (A/B: fails without either half), and an assertion in `grasp`'s tests.
  Played on from that run's 189,000th tick, no theft is counted in 9,000
  ticks, against 54. The judge is still tried by nobody: open.

### D-259 Chests are made while few are for sale, not while few exist

- **Date:** 2026-12-09
- **Decision:** Of a kind that holds things, a chest or a cabinet, the
  colony makes more while fewer than its `most` lie about that nobody
  owns. Other decor is counted as before, owned or not.
- **Why:** At the end of iteration 24's run nine dwarves had two wooden
  chests between them, both owned, and none was for sale. The recipe's
  `most` is two and counted owned chests too, so no more were ever made.
  Packs filled with springs, gears, keys and hafts. With every pack full,
  nobody has room for a stair's blocks and the way down stops (D-257), as
  in a replay from iteration 22's 189,000th tick.
- **Consequence:**
  `scenes::chest::chests_are_made_while_the_colony_has_few_to_sell_however_many_are_owned`
  (A/B: none made). Played on from that tick, seven of nine chests are
  owned 18,000 ticks later, and digging starts again. Tools a dwarf does
  not use, and gears it might mend with, are still carried.

### D-260 A key that opens something is never ballast

- **Date:** 2026-12-09
- **Decision:** A dwarf too laden for its food or its work puts down
  nothing that opens a lock. And the treasurer weighs paying wages only
  while it carries the key to the coffer, or the coffer has no lock.
- **Why:** In iteration 25's run Masa, the treasurer, hungry and laden on
  level 16 at the 89,090th tick, put down the coffer's key with its other
  ballast. From then on it stood at the coffer, "paying wages", in 65 of
  90 looks over 5,400 ticks, and the colony's debts went unpaid.
- **Consequence:** `scenes::needs::a_laden_dwarf_puts_down_no_key_that_opens_a_lock`
  and `scenes::treasury::the_treasurer_pays_a_dwarf_what_the_colony_owes_it_out_of_the_coffer`
  (A/B: each fails without its half). A coffer key lost some other way
  is still lost until a new treasurer is chosen, when it is cut anew
  (D-194).

### D-261 Miners go toward marked rock there is floor beside

- **Date:** 2026-12-09
- **Decision:** A miner with no rock to dig on its level goes toward the
  nearest level with rock marked to dig beside floor a dwarf can stand on
  (`rock_on`, D-206), not merely with rock marked.
- **Why:** In iteration 25's run 5 tiles were dug in the last 18,000
  ticks, with 331 looks "mining (on the way)" to 3 "mining" over 5,400.
  The rock marked on level 24 lay behind (23, 4), a hole dug to level 25
  and never given its stair, so nobody could dig it. More was marked on
  level 27. Miners on level 24 went down toward 27; on level 25, level 24
  was the nearer, and they went back up, without end.
- **Consequence:**
  `scenes::work::a_miner_between_rock_shut_in_and_rock_to_dig_goes_to_the_one_it_can_dig`
  (A/B: it goes up). The hole stays without a stair, and the rock behind
  it marked and undug: open.

### D-262 A lost pick is mourned only while no other is carried

- **Date:** 2026-12-09
- **Decision:** A dwarf feels the loss of its pick, a point of mood a
  tick, only while it carries no pick at all. It looks for a lost pick
  by the same rule (D-210).
- **Why:** A dwarf remembers the first pick it worked with as its own for
  good, and a pick worn through as gone. At the 135,000th tick of
  iteration 26's run six of the seven dwarves looked at remembered their
  own pick as gone, and felt it every tick, unless it was in their hand.
  In iteration 27's run Torgun's mood fell to about -500 on the first
  level, again and again, with a new pick on its belt and no need past
  hardship.
- **Consequence:**
  `scenes::minds::a_dwarf_mourns_its_lost_pick_only_while_it_carries_no_other`
  (A/B: it mourns with a pick in its pack). One with no pick still
  mourns, also one whose trade needs none: open.

### D-263 A stack of a kind that does not stack moves whole

- **Date:** 2026-12-09
- **Decision:** A hand moves a stack of a kind that does not stack, made
  more than one at once (a hearth's two dried caps), whole, whatever
  count it is asked for. Only kinds that stack are split, as `grasp`'s
  docs always said.
- **Why:** In iteration 28's run Ragna and Odelia died with dried caps in
  their mouths that held no energy. Taking one of a pair split it: the
  part was spawned with no `Energy` and the rest kept all of it. Food
  with none is never digested, and held its eater busy eating for good
  (D-248).
- **Consequence:**
  `grasp::tests::a_stack_of_a_kind_that_does_not_stack_moves_whole`
  (A/B: one is split off). A dwarf takes both caps where it wanted one;
  eaten, they are one bite.

### D-264 A judge seen stealing is voted out, and tried by the next

- **Date:** 2026-12-09
- **Decision:** While the judge stands accused of a theft that was seen,
  the other grown dwarves vote on removing it: each votes to remove it
  if it cares for others more than it is fond of the judge. With a
  majority, the judge loses its office, the rest choose a new one as
  ever (D-165), and the new judge tries the old as any thief (D-170).
  Fond enough of it, they keep it, and it is never tried.
- **Why:** The owner's choice (2026-12-09): nobody tried a judge, so in
  iteration 22's run Masa, judge, stole without consequence.
- **Consequence:**
  `scenes::theft::a_judge_seen_stealing_is_voted_out_and_tried_by_the_next`,
  on a scene of three, `impeach` (A/B: the judge is never tried). Once
  tried, the old judge may be chosen again at the next term.

### D-265 Dwarves carry together what one hand cannot grip

- **Date:** 2026-12-09
- **Decision:**
  - **Bearing.** A hand may bear a thing: from within two tiles of it on
    its level, its grip is lent to the hand that takes or holds it, so
    two carry what neither could alone. What a hand holds that it and its
    bearers can no longer grip, its bearers gone, it sets down where it
    stands (`grasp`, a Grip act 3).
  - **Hauling.** A hauler weighs a load too heavy for its hand if the
    colony's hands together could grip it and its body bear it (D-252
    still holds alone).
  - **Helping.** A dwarf weighs helping a hauler whose load needs more
    hands than help it already, where it can walk to it, as hauling is
    weighed and the more the more it cares for others. It follows the
    hauler, and beside it bears the load; once the hauler hauls no more,
    it stops. It never helps with a load it hauls itself.
- **Why:** The owner's choice (2026-12-09), for the fungus-stalks nobody
  could lift (six kilograms, a hand grips four), rather than a lighter
  stalk or two-handed carrying.
- **Consequence:**
  `grasp::tests::two_hands_carry_together_what_neither_grips_alone` and
  `scenes::work::two_dwarves_carry_together_a_load_too_heavy_for_one`
  (A/B: it is never stored), on a scene `carry-pair`. Bearers share the
  grip, not the body's burden: the hauler's body bears it all. The hauler
  does not wait for its helper on the way; with them over two tiles
  apart, it sets the load down and takes it up again once they are
  close.

### D-266 What a thing asked for is made of is fetched out of other stores

- **Date:** 2026-12-09
- **Decision:**
  - **What is asked for** is what a dwarf was heard asking for lately,
    or what its `Barter` says it would trade for now, which it says only
    now and then. Before, the hauling rules of D-254 read only the first,
    which is empty between sayings.
  - **Loads out of stores.** A thing such a want is made of, lying in a
    workshop's store other than the one making it, is a load to haul
    there, fetched out of that store.
  - **First.** Loads a thing asked for is made of rank first, and while
    any waits, a hauler weighs only such loads: ranked first, a nearer
    load still scored higher.
- **Why:** In iteration 29's run every pickless miner asked for a copper
  pick from about the 54,000th tick: three bars and a handle at the
  anvil. Two bars lay in the anvil's store, the third in the smelter's,
  where it was made, and nothing moves a thing from one store to
  another. No pick was made, and the miners dug bare-handed.
- **Consequence:**
  `scenes::work::bars_for_a_pick_asked_for_aloud_are_hauled_out_of_another_store`
  (A/B: no pick). Played on from that run's 54,000th tick, 417 tiles by
  the 108,000th against 320.

### D-267 A dwarf keeps its waterskin out of its chest

- **Date:** 2026-12-09
- **Decision:** Nothing that holds water for a dwarf, its waterskin, is a
  keepsake to put away in its chest (D-167).
- **Why:** At the 189,000th tick of iteration 31's run three of eight
  dwarves carried no waterskin: their own lay in their chests on the
  surface, one nearly full. Each newcomer arrives with a skin it owns,
  and with chests now for all (D-259) it put the skin away as a thing of
  no use. Over 4,500 ticks the dwarves on level 24 were "drinking (on the
  way)" in 160 of 600 looks, and mining in 25.
- **Consequence:**
  `scenes::chest::a_dwarf_keeps_its_own_waterskin_out_of_its_chest`
  (A/B: the skin goes into the chest). A skin already put away stays
  there: a dwarf does not fetch from its chest what it put away (D-189).

### D-268 A miner goes to marked rock the stairs lead to, or not at all

- **Date:** 2026-12-09
- **Decision:** A miner with no rock to dig on its level goes straight
  to the nearest rock marked to dig on another level that has a tile of
  floor beside it that the stairs join to where the miner is, the walk
  finding the way; claimed rock is left to its claimer. Mining is open to
  it (`can_mine`) only while there is such rock, on its level or
  another. It replaces going toward the nearest level with marked rock
  anywhere on it (D-150, D-206, D-261).
- **Why:** In iteration 32's run 149 of 600 looks from the 189,000th tick
  were "mining (on the way)". Bjarki went up and down the stair at
  (2, 6) between levels 18 and 19 for 3,000 ticks: the rock marked on
  level 19 lay beside floor, but floor walled off from the stair's
  corridor, so level 19 counted as having rock to dig, and from the
  corridor none could be reached.
- **Consequence:**
  `scenes::work::a_miner_goes_below_only_to_rock_the_stairs_lead_to`
  (A/B: with rock beside any floor, it stands above mining rock it cannot
  reach). Played on from that tick, "mining (on the way)" fell from 149
  looks to 69, and mean mood at the end was 848 against 613. Rock no
  stair leads to is left alone; whether the plan ever opens a way to it
  is not known.

### D-269 No way down is dug beside rock marked to dig

- **Date:** 2026-12-09
- **Decision:** The opener channels a floor for a way down only where no
  rock marked to dig lies beside it: that tile is the way in to the rock
  (as D-255 keeps it from parting the floor).
- **Why:** In iteration 33's run mining stopped from the 171,000th tick
  with 18 tiles marked on level 24, in a corridor from (10, 10). At the
  162,000th tick (10, 11) beside it was rock; at the 189,000th it was a
  hole to level 25 with no stair, the way down's stair built beside it at
  (10, 12), and the corridor's only way in. That the corridor was marked
  from (10, 11) as floor and the hole dug after is inferred, not seen.
  The plan counts rock it marked as reached, so it kept the marks; the
  miners judged them out of reach (D-268), and unwound.
- **Consequence:**
  `scenes::work::the_opener_opens_no_way_down_beside_rock_marked_to_dig`
  (A/B: it digs down beside the rock). A corridor already cut off so is
  not mended: a hole never given its stair stays (iteration 34's notes).

### D-270 Doors, walls and supplies have marks of their own

- **Date:** 2026-12-09
- **Decision:** The plan's door, wall and supply marks each have a name
  and a tile of their own (`mark-door`, `mark-wall`, `mark-supply` in
  `interface.png`: wood, iron and emerald brackets), as the five before
  them do, in the order of the code's numbers.
- **Why:** The owner saw "a well's place" in many bedrooms' doorways.
  The appearance named only the first five kinds of mark; for kinds 5 to
  7 the sheet falls back to the last name, the well's, and so did the
  tile. The marks were doors all along.
- **Consequence:** Nothing the dwarves do changes. A kind of mark added
  later needs its name and tile here too.

### D-271 The colony plays at twenty ticks a second

- **Decision:** The colony composition plays 20 ticks a second, a third
  of the other games' 60, down from 30 (D-155). The viewer `look` tells
  the time of play at the composition's rate.
- **Why:** The owner, watching the dwarves, found it too fast to take in
  what happened before it had passed, and chose a lower tick rate over
  slower tasks and needs, which would change the colony's balance.
- **Consequence:** Only the pace of watching changes: the simulation, its
  settings and every test count ticks, as before. The scored run is
  still 216,000 ticks, now three hours of play to watch; the speed keys
  still play it faster.

### D-272 The colony's wiki is made from its data

- **Date:** 2026-12-10
- **Decision:** `cargo xtask wiki` makes a static site of the colony's
  content into `target/wiki/`: a page for every kind of thing, workshop,
  role and creature, and one for the strata, each drawn by its tile of
  the atlas. It reads `data/content`, `data/creatures`,
  `appearance.ron` and the tileset, and writes nothing by hand. Every
  field of an entry shows, in words where the wiki knows it, by its own
  name where it does not. A name of a kind, workshop or role links to its
  page. The comment above an entry is its description, and a
  `// ---- Heading ----` its section. A sprite is the atlas itself, cut by
  CSS at the cell the appearance gives the thing (a tile drawn alike
  with another at that one's cell, D-243), so no image is drawn twice.
- **Why:** The owner wanted a wiki of the items, recipes and creatures,
  generated automatically from the data and showing each thing's sprite.
  Made from the data the game is made from, it cannot fall out of step
  with the data.
- **Consequence:** Each entry of a list of content stays on a line of its
  own, as all are: the wiki finds an entry's comment by its line, and
  fails if the count of entries and of lines differ. Its tests run on the
  colony's real data, so a kind without a tile, or a link to no page,
  fails them.

### D-273 The web app and the wiki are published on GitHub Pages

- **Date:** 2026-12-10
- **Decision:** A workflow builds the web app for release and the
  colony's wiki (D-272) on every push to `main`, and publishes them as one
  site on GitHub Pages: the app at its root, the wiki under `wiki/`.
  `cargo xtask pages` builds the same site into `target/pages/`. Its
  `wasm-bindgen-cli` is the version of the crate in `Cargo.lock`, as the
  dev container's is.
- **Why:** The owner wanted the apps and the wiki on GitHub Pages. Of the
  apps, only the web app runs in a browser; the desktop app, the CLI and
  the inspector are programs to download and run, not pages.
- **Consequence:** Pages is set to publish from GitHub Actions, once, in
  the repository's settings. The app fetches its files relative to its
  page, so it runs under the site's path; the wiki's links are relative
  too. The site is rebuilt whole each time, so it is always as `main` is.

### D-274 A wiki page says what its thing is for, from what names it

- **Date:** 2026-12-10
- **Decision:** A kind's page in the wiki (D-272) opens with what the
  thing is for, in three paragraphs of sentences the wiki puts together
  from the relations the data holds, said the same way for every kind:
  how it comes about (the workshops, roles and makings of the recipes
  that make it, the strata it is found in as one run of levels, what it
  is felled from, grows on, is left by wearing through or by taking
  apart); what it does, of its own fields (eaten, drunk, cheering, a
  pick, a tool and how many recipes of which roles it speeds, worn, a
  pastime, decor, a bed, a container, a crop, timber, fruit) and of what
  names it (what it mends or sharpens, what is built of stone blocks);
  and where it goes (the recipes it goes into, where and by whom, what
  it ends up in through recipe after recipe, the dearest three named by
  what the trader pays, what it comes from in the end, and what the
  trader pays for it). Two short clauses share a sentence, one with
  commas of its own stands alone, and the rest begin `It also`. After
  them, the whole of what it ends up in and comes from, by the fewest
  steps away, each step a fold. On a narrow screen a page's recipes are
  cards of labelled lines.
- **Why:** The owner asked for each thing's purposes as text that reads
  well, made from the data and its relations, not a description written
  for each by hand.
- **Consequence:** A new field of a kind shows among its facts, but says
  what the thing is for only once the wiki words it. The chains follow
  recipes that make things, not taking apart. A use the game's code
  gives a kind, as stone blocks for stairs, shows only where the data
  says it: in `builds.ron` and the workshops' `blocks`.
### D-275 A full stockpile is given nine tiles more

- **Date:** 2026-12-09
- **Decision:** The plan marks another stockpile, the nine free tiles
  nearest the drafting table (D-128), not only while there is none but
  while the stockpile is full: a load lies loose, of a kind a recipe
  takes and no built workshop's store does, no food, owned by nobody, on
  no stockpile tile, and no stockpile tile is free for it, as each holds
  one kind (`plan::piles_full`).
- **Why:** The owner asked that a stockpile that fills be expanded, or a
  new one marked. Before, the plan marked one stockpile and never more.
- **Consequence:** `plan::tests::a_stockpile_is_full_when_a_load_it_takes_has_no_tile_free`
  and `scenes::plan::a_full_stockpile_is_given_nine_tiles_more` (A/B: no
  more tiles), on `carry-pair`, which gained a drafting table. In
  iteration 35's run the stockpile was never full: two of its nine tiles
  held stalks. Furniture made at the carpenter's bench piles up on the
  stockpile tiles beside it, 20 to 30 things on a tile, set down where
  its maker stands: open.

### D-276 Another stair where the traffic needs one

- **Date:** 2026-12-09
- **Decision:**
  - **Where.** The plan marks a stair's place (a new mark, `mark-stair`)
    between a level and the one below when another stair would spare
    the dwarves more walk than the fetch of its blocks from the mason's
    bench takes, weighed as a workshop's site is (D-246): the crossings,
    the steps on the ends of the stairs between the two levels now, each
    spared the walk the new stair would save the traffic on those two
    levels on the average. Its place is free floor the colony reaches on
    both levels, one over the other, where opening it would part no
    floor (D-255). One at a time, while the mason's store has a stair's
    blocks; before the next workshop's site.
  - **Built.** The opener, with nothing else of the plan's to open,
    goes to its level, opens the floor there and builds the stair in it,
    as it opens a way down; that is its work the while, before putting
    its blocks back, but only while there are blocks for it to be had
    (D-256). The mark is done once a stair stands there.
  - **Weighed always.** The plan weighs the places whether it only looks
    whether a step is wanted or takes it.
- **Why:** The owner asked that dwarves dig more than one stair between
  levels as their traffic needs.
- **Consequence:** `plan::tests::heavy_traffic_far_from_the_only_stair_down_gets_another`
  and `scenes::work::the_opener_builds_another_stair_where_the_plan_marks_one`
  (A/B: each fails without its half). The first run without the two
  last points lost Dorna and dug 477 tiles: a stair marked on level 3
  held the opener from mining while no blocks could be had, and the plan,
  only looking, wanted drafting for any place at all. With them: 8 alive,
  730 tiles against 686, more stairs from the surface, but 3 rooms
  against 7, the stair's blocks taken from the mason's store the rooms
  wait on. Only where two levels' floors lie one over the other: a stair
  needing a new passage dug to it is not weighed. The colony's first
  minute goes otherwise, and the shell test of it now counts six dwarves.

### D-277 A tool in a full pack is hung from the belt

- **Date:** 2026-12-09
- **Decision:** A dwarf with a hand free, its pack full, a tool in the
  pack and room on its belt takes the tool out and hangs it from the
  belt. It does so before the mining habit, whose hand waits empty for a
  pick out of reach. A tool in hand that is not its pick goes to the belt
  by the same habit. The sense `tool_to_belt` and the object `pack_tool`
  say when, and which.
- **Why:** In iteration 37's run, from the 27,000th tick on, two doors on
  level 5 waited past the 162,000th while the mason's store held their
  blocks. Masa, the only mason, also a weaver and a miller, had its pack
  full: its waterskin, a joiner's mallet, tool handles, a dye paddle, a
  stalk shuttle and a drop spindle. A builder fetches blocks only with
  room for them in its pack (D-257), so no door was offered it, and it
  hauled and helped carry. Its belt, which holds two, was empty: tools
  went to the belt only from a hand (D-151). Putting away a tool of
  another's trade would not have helped: a weaver and a miner each make
  something at the carpenter's bench, so the mallet serves its trades.
- **Consequence:**
  `scenes::work::a_tool_in_a_full_pack_is_hung_from_the_belt` (A/B: the
  mallet stays in the pack). A pack of tools has two places more before
  it is full.

### D-278 No work at a workshop shut in where none can stand

- **Date:** 2026-12-10
- **Decision:** A recipe is offered at a workshop only where a dwarf
  coming up the stairs can walk to the workshop or a tile beside it on
  the surface (`up_to`, D-184). One shut in on its four sides by other
  workshops and rock is not worked at. While there is no stair, the
  surface is taken to be one, as before.
- **Why:** In iteration 38's run the plan said to open a way down from
  the 55,500th tick, and none was dug until the 114,000th. The opener
  then, Helvi, the only miner with room in its pack (D-257), was seen 45
  looks in 60 "crafting (on the way)", standing still by the stockpile.
  It was set for the jeweller's bench at (6, 23), which had the potter's
  wheel to the north, the hearth to the west and rock to the east and
  south. The walk system found no tile beside it to stop at and kept the
  walker where it was, while `tasks` took every workshop on the surface
  to be in reach.
- **Consequence:**
  `scenes::work::a_dwarf_crafts_at_no_workshop_shut_in_where_it_cannot_stand`
  (A/B: the miner sets out to make its pick there), in a new scene,
  `craft-shut`. Played on from that run's 81,000th tick, the way is dug
  down from level 5 to 11 within 6,000 ticks. The shut-in workshop
  stays, unworked; the plan still places workshops where one can shut in
  another.

### D-279 A thing that does not stack overfills no container

- **Date:** 2026-12-10
- **Decision:** What a dwarf makes and keeps goes into its pack only
  with a place free there, or a stack of its kind to join, of a kind
  that stacks. Otherwise, if it holds no energy nor water, it is set
  down where the dwarf stands, its own still; else it goes to the
  workshop's store, as before. And `grasp` lets a thing into a full
  container only to join a stack of a kind that stacks.
- **Why:** In iteration 40's run, at the 108,000th tick, Dorna's pack,
  with room for six, held eight: hafts, a pan, shuttles and paddles it
  had made went into its pack whether it was full or not. With its pack
  over full, Dorna, a miner with no pick and two hafts to make one of,
  had no room for the stones, and mined by hand. The `grasp` check was
  tried first: alone it changed nothing in the run, which scored as
  iteration 40 to the last figure, since the craft system puts what is
  made in the pack itself. D-250 left the `grasp` case open.
- **Consequence:**
  `craft::tests::a_dwarf_with_its_pack_full_sets_down_what_it_keeps_where_it_stands`
  (A/B: the thing goes into the full pack) and
  `grasp::tests::a_thing_that_does_not_stack_goes_into_no_full_container_of_its_kind`
  (A/B: the second thing goes in). Packs already over full stay so until
  their owners take things out. Kept food and drink into a full pack
  still go to the workshop's store.

### D-280 How deep the colony went is looked at every ten ticks

- **Date:** 2026-12-10
- **Decision:** The viewer's score takes the deepest level any dwarf has
  stood on from looks every ten ticks, as it already looks for mending
  and slips, not once at the end of each `go`.
- **Why:** In iteration 42, iteration 41's run played on from its
  27,000th tick to the 54,000th read deepest level 5 in one step and 10
  in steps of 3,000, with the same 302 tiles mined: a dwarf that went
  down and came back between two looks was not counted. The scored runs
  look every 9,000 ticks, so their depth was low by chance, and
  iterations 38 to 41 read stalls in it that were partly not there.
- **Consequence:** The scored depth no longer hangs on the steps a run
  is played in. Runs before iteration 42 are not comparable with it on
  depth. A snapshot keeps the deepest level seen, as before.

### D-281 The opener keeps the tile it chose across a corner

- **Date:** 2026-12-10
- **Decision:** The tile the opener opens a way at, once chosen, is kept
  while it stands on any of the eight tiles round it, as it was chosen
  from. Before, a kept tile had to be beside it on one of four sides.
- **Why:** In iteration 42's run the deepest level stayed 15 from the
  81,000th tick to the end, the plan asking for a way to 16. Helvi, the
  opener, stood in a pocket at (6, 9) on level 15 whose four sides were
  rock, and chose to channel (5, 8), across a corner. The next tick the
  tile was kept only if beside it, so it was dropped, and Helvi dug a
  landing in the rock at (6, 8) instead (D-202); the tick after, it chose
  (5, 8) again. Each change of tile began the digging anew (`dig` keeps
  progress per tile), so its toil never passed one tick's 30.
- **Consequence:**
  `scenes::work::the_opener_keeps_to_a_way_down_across_a_corner` (A/B:
  no stair is built). Played on from that run's 108,000th tick, the way
  reaches level 18 by the 126,000th.

### D-282 What a dwarf set down of its own counts as made

- **Date:** 2026-12-10
- **Decision:** Whether a dwarf has made enough of what it keeps counts,
  besides what it carries and has put away in its own chests (D-189),
  what of its own lies loose: what it set down, its pack full (D-279).
- **Why:** In iteration 43's run 30 brass key blanks were made and
  opened nothing. Helvi, a smith, with its pack full, made two keys,
  which were set down by the anvil (D-279); not carried, they did not
  count, and it made two more, six times in one spell of crafting. D-279
  brought this on; before it, the same keys went into the full pack.
- **Consequence:**
  `scenes::chest::what_a_dwarf_set_down_of_its_own_counts_as_made`
  (A/B: four hafts and picks made where two were had). A dwarf takes up
  what it set down of its own when a recipe wants it, as before.

### D-283 A tool of another's trade is put away

- **Date:** 2026-12-10
- **Decision:** A tool counts among the things of its own a dwarf has no
  use for now, and puts away in a chest (D-167), when it is a tool of a
  workshop whose trade is not a role the dwarf holds. A workshop's trade
  is the role most of its recipes are; the carpenter's bench's is the
  carpenter's, though a weaver and a miner each make something there.
  A tool of a trade it holds is kept, as before.
- **Why:** In iteration 45's run, at the 108,000th tick, three miners had
  no pick, and each carried wooden hafts to make a stone pick of, and no
  room in its pack for the two stones it takes. Their packs were full
  of other trades' tools: drop spindles, stalk paddles, joiners'
  mallets, potters' ribs, which were never put away, as no tool was.
  Iteration 38 tried putting away a tool of no workshop where the dwarf
  makes anything, and found it did not reach a weaver's mallet.
- **Consequence:**
  `scenes::chest::a_dwarf_puts_away_the_tool_of_a_trade_not_its_own`
  (A/B: the miner keeps the mallet). A dwarf that takes up a trade later
  makes or fetches its tools again.

### D-284 One stack of what its own pick is made of is kept

- **Date:** 2026-12-10
- **Decision:** Of what a dwarf would make its own pick or stool of
  (D-189), it keeps the first stack of each kind in its packs; another
  of that kind, a thing of its own as the kind does not stack, it puts
  away like anything it has no use for now.
- **Why:** In iteration 46's run, at the 135,000th tick, Dorna, a miner
  with no pick, carried three stacks of three tool handles and two hafts,
  with its coins and waterskin: a full pack, with no room for the two
  stones a stone pick takes besides its haft. Every stack of a pick's
  makings was kept, however many there were.
- **Consequence:**
  `scenes::chest::a_pickless_dwarf_keeps_one_haft_and_puts_away_another`
  (A/B: both are kept).

### D-285 Every thing is worth a coin at least

- **Date:** 2026-12-10
- **Decision:** Every kind but the coin is worth one coin at least:
  `scripts/worlds.py` gives a kind with no `worth` in its content a
  worth of one. A dwarf sells none of what it keeps by it, as it never
  puts it away (D-167): its pick, its waterskin, a pack or purse, food, a
  key that opens something, a pastime, what it would wear; not from its
  pack, nor from its hand at the stall.
- **Why:** The owner's ask, after iteration 44 found the colony's thefts
  nearly all of things worth 0 coins, whose fine, a share of their
  worth, was 0. 239 of the 500 kinds had no worth. With the floor, a
  miner at the stall sold its own pick and waterskin, worth a coin now,
  as nothing it used in its work kept them from sale.
- **Consequence:**
  `scenes::trade::a_miner_by_the_stall_sells_not_its_own_pick` (A/B:
  the pick goes into the till). A theft of anything is fined. The trader
  buys and sells every kind; what it asks for a kind with no worth given
  is two coins, not one. What a dwarf makes for itself costs it a coin
  for each making with no worth given, and a room's worth counts a coin
  for each such thing lying in it.

### D-286 The plan asks for the stone blocks its marks wait on

- **Date:** 2026-12-11
- **Decision:** While a place the plan marks to build at (a workshop's
  site, a bed, a well, a door, a wall) takes more stone blocks than the
  mason's store holds, stone blocks count among what is asked for, as if
  a dwarf had asked for them aloud. So what they are made of, stone
  lying loose, is a load hauled to the mason's bench first (D-254).
- **Why:** In iteration 48's run there was one room from the 9,000th
  tick to the 198,000th, four doors waiting on level 5, and 0 to 4 stone
  blocks in the mason's store all run, with no stone in it to cut. The
  stone mined lay where it was dug, on levels 13 and 16, among nearer
  loads that were hauled first.
- **Consequence:**
  `scenes::work::stone_for_the_blocks_a_mark_waits_on_is_hauled_first`
  (A/B: the nearer plank goes first). While any such load waits,
  haulers weigh only such loads (D-254). Played on from that run's
  54,000th tick, 19 workshops by the 76,500th against the 90,000th; the
  doors still wait, as the blocks go to workshops' sites first, and the
  store keeps blocks back for the way down (iteration 49's notes).

### D-287 A child is never the opener

- **Date:** 2026-12-11
- **Decision:** The colony's opener (D-257) is the first grown miner, or
  architect, with room for a stair's blocks: never a child, who may not
  mine.
- **Why:** In iteration 50's run no tile was dug from the 63,000th tick
  to the 99,000th, the plan asking for a way to level 17. Of its two
  miners, Odelia was a child; had it held a lower slot than Dorna, as a
  child born into the slot of a dwarf that died can, it would have been
  the opener, and no way would have been opened.
- **Consequence:**
  `scenes::work::a_child_first_of_the_miners_leaves_the_way_to_a_grown_one`
  (A/B: no way is opened). In that run the opener was Dorna, the only
  grown miner, an architect and mason as well, who built on level 14
  while the way waited; that is not changed (iterations 51 and 52's
  notes). A goat, whose mind holds no role and so counts as a miner's,
  can be the opener too when it comes first: not yet mended.

### D-288 Work on a site is kept while its builder is away

- **Date:** 2026-12-11
- **Decision:** A builder's `Crafting` names the site it builds, `on`.
  The work done there is kept while the builder is away from it, at its
  needs or on the way back, as long as the site's mark is there; it
  starts over when the builder takes up other work (felling, a recipe)
  or builds at another site.
- **Why:** Before, any tick a builder was not beside its site set its
  progress back to nothing. In iteration 51's run Dorna, the only grown
  miner and also the architect, was called away to drink or sleep about
  every 80 ticks, while a bed takes 133 ticks of its work: it never
  finished, and Dorna stayed at it while the way down waited (iteration
  52's Next). A building half built stays half built; only work begun
  on something else is lost, as a dwarf's hands are then elsewhere.
- **Consequence:** The `Crafting` schema is at version 3, and snapshots
  from before do not load. `scenes::work::a_builder_away_from_its_site_keeps_the_work_done_on_it`
  (A/B: the work starts over).

### D-289 A followed thing is followed where it is drawn

- **Date:** 2026-12-11
- **Decision:** A camera that follows what is picked looks, each frame,
  where the scene draws it between the tick before and now (D-74), not
  at its place at the last tick. `Scene::drawn_at` gives that place as
  the entity's sprites have it; `locate` names what has the place, the
  picked thing or what holds it.
- **Why:** The owner saw the view shake when following a dwarf. The
  camera stepped once a tick to the dwarf's place while the dwarf slid
  between ticks: on screen it fell behind and jumped back each tick, and
  the ground stepped under it.
- **Consequence:** What is followed stays still at the centre while the
  world slides past. `scene::tests::things_between_tiles_or_moving_are_sprites_drawn_between`
  covers `drawn_at`.

### D-290 The colony plays at fifteen ticks a second

- **Date:** 2026-12-11
- **Decision:** The colony composition plays 15 ticks a second, down
  from 20 (D-271).
- **Why:** The owner still found it too quick to follow, and chose 15
  when told it already played at 20, not 30.
- **Consequence:** Only the pace of watching changes; the simulation,
  its settings and its tests count ticks. The scored run of 216,000
  ticks is four hours of watching at the normal speed.

### D-291 A sheet in tabs, needs as bars, and what is meant shown on the map

- **Date:** 2026-12-11
- **Decision:** A sheet's sections each name a `tab`; the sheet shows the
  tabs that have anything in them along its top and one tab at a time,
  the one chosen kept from sheet to sheet. A section that lists nothing
  is left out, and so is a labelled row that says nothing. A row with a
  `gauge` is a bar, filled as far as one field is of another and
  coloured by how full, its fields after it. A band says its word, and
  its number only where it is `exact`. On the map, dots lead from what
  is picked to a frame where it is headed (the appearance's `aim`), and
  a name in a panel under the pointer has what it names framed, dots
  leading to it, before it is clicked. The dwarf's sheet is now:
  Now (its task, with whom, its mood, its needs as bars, any hurt),
  Self (its nature and roles), Things, People, Story (with the time of
  each), Body, and Mind (why it chose what it does, with the scores).
- **Why:** The owner found the sheet crowded: one long list of raw
  numbers (1248/3000), empty sections shown as "-", and nothing on the
  map to say what a line meant. A player should see at a glance what a
  dwarf is doing and how it fares, and look deeper by choice.
- **Consequence:** `antwika_gui` has `Item::Tabs`, `Item::Gauge`,
  `Response::Tab` and `link_at`. The Events board's clock and the
  story's read 15 ticks a second (it still read 30). Covered by
  `sheet::tests`, the gui's
  `tabs_wrap_and_answer_a_click_and_gauges_fill_as_far_as_they_say` and
  the shell's two colony tests.

### D-292 Workshops three by three, walked through

- **Date:** 2026-12-11
- **Decision:** A workshop is a bay of three by three tiles about its
  middle, its place, where its worker stands and its store is. It is not
  solid: all nine tiles are floor to walk through, its machine and its
  things drawn on them. The art draws each as one picture of 96 pixels
  (a sprite spanning cells, `span: 3 3`), cut into the tiles `N.0` …
  `N.8`; an appearance rule with `pieces` draws them about its entity's
  tile. A sheet's `span` lets a click on any of its tiles pick it, and
  the frame round what is picked covers it all. The plan keeps every
  workshop's bay, built or a site, free of all else (beds, stairs,
  stockpiles, marks); a site is the middle of a bay of free floor, the
  one that spares the most walk (D-245); with none, a room is dug for
  one, but only while no other rock is marked to dig. The colony starts
  with its five workshops in a row of bays south of the camp. Rock
  beside a site is dug as any other: a workshop walked through shuts no
  one away (D-138's rule goes).
- **Why:** The owner asked for workshops of three by three, the art
  redrawn rather than scaled, and chose them walked through over solid
  ones, which would need ways kept round nine solid tiles everywhere.
  Marked at each look, rooms for a bay were heaped on rooms while no
  miner dug the first, and the architect drafted for ever.
- **Consequence:** The plan's scenes are halls of thirteen by five, with
  room for bays. Some scenes' numbers moved by a step, as dwarves now
  stand on a workshop rather than beside it; each such test says so.
  Covered by `scene::tests::a_picture_in_pieces_is_drawn_round_its_tile`,
  the plan's unit test of a site in a hall, and the shell's colony
  test of picking the forge by its corner.

### D-293 Fog over what the colony has not seen

- **Date:** 2026-12-11
- **Decision:** The colony knows only what its dwarves have seen: a
  `Known` per chunk (as `Air`), bit by bit, set by the system `discover`
  every `every` ticks for each tile within `sight` of a dwarf, round,
  that it sees (nothing solid between, as sight goes, D-89), and so the
  rock faces at the edge of what it sees; and a stair it sees, it sees
  down or up, the other level round the stair's other end, as if it
  stood there. Traders and other species add nothing. The renderer draws the appearance's `fog` over all else where
  nothing is known, drawn by its neighbours like terrain, fading toward
  what is known; a level with none of its chunks known is all fog. A
  dwarf weighs no place under fog. The plan builds only on floor it
  knows and seeks only ore it knows; with none known to dig toward, it
  prospects, a corridor to the nearest rock it has not seen; and with
  no level with ore it knows to go to, it opens a way down to one below
  that no dwarf has seen. A scene's colony knows its ground from the
  start unless it says `known: false`; the colony itself starts knowing
  nothing.
- **Why:** The owner asked for fog of war: the player sees only what the
  dwarves have found, and the dwarves know nothing of the rest, and
  should set out to find it.
- **Consequence:** Ore is found by digging, not known from the start;
  ways down are opened to see. A first run without the sight down a
  stair never went below the surface: no dwarf weighs a place under fog,
  so none went down a stair to a level none had seen, and the plan
  opened some twenty ways down and prospected every outcrop away. The look viewer and the boards still show
  everything; a click under fog still finds what is there. Covered by
  `scenes::fog`, the plan's
  `the_plan_seeks_only_ore_it_knows_and_goes_to_see_what_it_does_not`,
  and the renderer's
  `fog_lies_over_what_is_not_known_drawn_by_its_neighbours`.

### D-294 A dwarf with no room for a role trades one for a shorter one; prospects start from dug floor

- **Date:** 2026-12-11
- **Decision:** A dwarf holding the most roles, when a role it lacks is
  shorter of hands than one it holds would be once let go, lets that one
  go (its fumble first, its knack last, held long enough), and takes up
  the other at its next look. The plan prospects (D-293) only from floor
  it has dug and knows, through rock it knows, so a corridor is never
  marked on from another not yet dug.
- **Why:** In iteration 55's run nothing was dug from the 90,000th tick.
  Every dwarf held three roles, none with hands to spare, so none took
  up mining though two miners were wanted; and the plan had chained its
  prospects from mark to mark into rock no dwarf had seen, thirteen
  marks under fog that no miner weighs.
- **Consequence:** `trades::tests::a_dwarf_with_no_room_lets_a_role_go_for_one_shorter_of_hands`;
  the plan's
  `the_plan_seeks_only_ore_it_knows_and_goes_to_see_what_it_does_not`
  (A/B: the corridor on from the mark). A brewer holding two picks, one
  the architect's lost steel pick, is not changed.

### D-295 A miner with no pick asks for a pick first

- **Date:** 2026-12-11
- **Decision:** A miner whose pick is gone or worn through wants, of the
  tools it could come by, only a pick; and of what its trades' recipes
  lack, what makes a pick first. Its other trades' tools wait.
- **Why:** In iteration 56's run the architect, a miner and a potter,
  lost its pick and asked aloud for a potter's rib, the tool it could
  come by soonest; only one pick was carried in the colony, and digging
  crawled. Without a pick a miner digs nothing at all, while a potter
  works its wheel with bare hands, if slower.
- **Consequence:**
  `scenes::chest::a_miner_with_no_pick_asks_for_a_pick_before_its_other_trades_tools`
  (A/B: it asks for the rib), on the scene `pick-potter`. Played on from
  that run's 108,000th tick, the architect asks for a stone pick.

### D-296 Workshops follow the dwarves down: more of a kind, the unwanted taken apart

- **Date:** 2026-12-11
- **Decision:** There may be two or more workshops of a number; each
  dwarf works, fetches and eats at the nearest of each (its level
  first, then the fewest tiles off), and a load goes to the nearest of
  the number that takes it. The plan weighs where the dwarves walk from
  the traffic map (D-245), and a dwarf lives below the surface: on the
  level below it where they walk most, it sites another workshop of a
  number in use (its bay walked on) where none of the number stands, the
  most used first, once the mason's store has its blocks to spare; new
  workshops the colony lacks are sited there too, once the dwarves walk
  there. Of a number standing twice or more, one on the surface, once
  another stands below, or one nobody walks to while another is used,
  is marked to be taken apart (a mark of kind 9): never the last of a
  number, nor the drafting table the plan is drawn from, and one at a
  time. A workshop so marked is used no more; the haulers carry out
  what its store holds, to the workshops that take it, the stockpile,
  or else down beside it, and dwarves may eat what food it holds; then a
  builder takes it apart, its blocks laid down where it stood.
- **Why:** The owner asked that the colony move underground as its
  dwarves do, and chose that the dwarves build second workshops as they
  go deeper, taking apart those proven unused or badly placed, such as
  on the surface. Moving one workshop at a time, taken apart before it
  was built anew, left the colony without it, and a move stood still
  while its store held food nobody hauled. Every workshop was taken to
  stand on the first level before; the plan's traffic showed the
  dwarves walking mostly on the surface, among their beds and stores,
  so the move is down by the dwarves' nature, not by traffic alone.
- **Consequence:** `plan::tests::a_workshop_follows_the_dwarves_down_and_the_old_one_is_taken_apart`,
  `scenes::plan::a_workshop_marked_to_take_apart_is_its_store_emptied_first`
  (A/B: taken apart with things in it),
  `scenes::work::a_dwarf_roasts_at_a_hearth_below_the_surface` (A/B:
  the hearth taken to be on the first level) and
  `scenes::work::of_two_hearths_a_dwarf_roasts_at_the_nearer` (A/B: at
  the far one). Stockpiles, supplies, beds and the coffer do not yet
  move; the drafting table stays on the surface.

### D-297 The whole colony may go down: founders rebuilt, the plan drawn from below

- **Date:** 2026-12-11
- **Decision:** The forge, the anvil, the mason's bench and the drafting
  table, which the colony starts with, have blueprints like the rest
  (4, 3, 3 and 3 blocks), so that they are built again below and those
  on the surface taken apart (D-296); the drafting table too. The plan
  is drawn from the level the drafting table stands on, the first level
  till it moves: what the colony reaches is found from it, up as well
  as down, by the stairs; its wells, its stockpile and its beds' places
  are by it; and a stockpile's tiles on another level are rubbed out
  once it has one on its own, what lies on them a load to haul. Below
  the surface, a room is dug for a workshop's bay wherever the dwarves
  walk most while little rock is marked to dig; on the surface still
  only with nothing else to dig. A builder fetches blocks lying loose on
  any level, its own first.
- **Why:** The owner asked why the founders had no blueprints, and that
  nothing keep the dwarves from moving wholly into the mines. Without
  blueprints the founders could not be built again below; the plan,
  anchored on a table it could not move, kept the colony's wells,
  stockpile and new workshops on the surface; and rooms for bays below
  were dug only with nothing else to dig, so the first of a kind waited.
- **Consequence:** A colony lacking a founder now builds it: in the
  plan's scenes, which start with the mason's bench and the table only,
  the forge and the anvil are built first (their tests say so). The
  plan's unit test of D-296 covers the table moving and the plan drawn
  from below. The coffer, the market stall and the trader stay on the
  surface.

### D-298 A dwarf gives up what it cannot get at, for a while

- **Date:** 2026-12-11
- **Decision:** A dwarf that makes no headway, neither at work nor
  stepping toward where it goes, for `patience` ticks (300, twenty
  seconds) gives up where it goes: it stops, and sets that place aside
  for `set_aside` ticks (1,800, two minutes), weighing no place there
  meanwhile, so that it chooses again, elsewhere: another workshop,
  stockpile or thing of the kind, or other work. Its mind keeps the
  tick it last made headway and the place it set aside, and till when.
  Besides: a dwarf weighs a workshop, its store's food and the drafting
  table only where it can walk to them, on its level or by the stairs;
  and one come to eat what lies loose on a workshop's floor takes it
  from the floor, not the store.
- **Why:** The owner asked that no dwarf be stuck for good wanting what
  it cannot do, but set it aside and try another place or thing. In the
  four seeds' test, seed 1's architect stood a minute on the mint's
  floor, come to eat a mushroom lying there that it reached for in the
  mint's store, and ran dry: walked through since D-292, a workshop's
  tile can hold things loose.
- **Consequence:** `scenes::fog::a_dwarf_that_makes_no_headway_gives_up_where_it_goes_for_a_while`
  (A/B: it waits for ever) and
  `scenes::fog::a_place_set_aside_is_not_chosen_while_it_is` (A/B: it
  goes all the same). The `Mind` schema is at version 2: snapshots from
  before do not load. The timing shift left
  `scenes::work::a_dwarf_with_nothing_to_mine_below_climbs_to_the_cave_to_open_the_way_up`'s
  B variant's dwarf at the mason's in the cave at its last tick, dressing
  a stone it dug below; that variant now asks that it never goes up and
  no stair up is built, not where it stands at the end.

### D-299 A miner gathers nothing of another's in passing

- **Date:** 2026-12-11
- **Decision:** A miner at work gathers what lies loose by it only when
  no one owns it or it owns it itself. Another's thing, a dwarf's or
  the colony's, it leaves lying: it takes it only by choosing to steal
  it, weighing its worth against the fine and its conscience (D-170).
- **Why:** Thefts rose to 54 in iteration 60. Miners gathered, as stone
  and food to carry back, the hafts and mallets a carpenter had set down
  by its bench, each a theft taken from its owner and, when seen, a
  crime, with no weighing of fine or conscience at all.
- **Consequence:** `scenes::work::a_miner_gathers_its_own_or_no_ones_but_never_anothers_in_passing`
  (A/B: the miner gathers the colony's stone). What another owns lies
  till its owner, or a hauler for it, takes it up.

### D-300 A thief steals only for a gain; what it has counts wherever it keeps it

- **Date:** 2026-12-11
- **Decision:** A dwarf weighs a theft by what it would pay if caught:
  the thing's worth to its owner and the fine on it, together, as
  likely as it is to be caught. It steals only when the thing is worth
  more to it than that, in coins; the gain is what the theft adds to its
  score, less its conscience. Weighing the gain by its `thrift` too made
  a rich dwarf's every theft outscore all else, and was left out. Besides:
  how many of a kind a dwarf has counts what it owns kept elsewhere, in
  its chest or set down, as well as what it carries, when it values one
  more, to keep, buy, sell or take.
- **Why:** In iteration 61, Bjarki, a newcomer scribe with no work,
  made 13 of the 14 thefts between the 162,000th and the 171,000th
  tick, mostly joiner's mallets, worth a coin each, with four others
  watching. The fine on a thing worth a coin, a ninth of it, came to
  nothing in whole coins (`price * fine / 1000`), and what a thief pays
  back its victim was not weighed at all; with no cost, a theft scored
  as work. And each mallet it stowed in its chest left it holding none,
  as it counted only what it carried.
- **Consequence:** `scenes::theft::a_dwarf_seen_leaves_what_it_would_pay_more_for_caught`
  (A/B: it takes the goblet). A thing of no use to the thief is worth
  half its price to it, to sell, so it is stolen only where thieves
  are seldom convicted: the two theft scenes that steal now start with
  one theft in ten convicted. While the judge convicts most thieves,
  hardly any dwarf steals; once thefts go unpunished, they pay again.

### D-301 The freeing thread holds a few frames; past that, a frame is freed where it is let go of

- **Date:** 2026-12-11
- **Decision:** What an old frame of a `Shared` kept is sent to the
  freeing thread (D-240) over a channel that holds as many frames as a
  `Shared` keeps (`FRAMES`, 4). When it is full, the frame is freed at
  once by the system that let go of it, as on the web.
- **Why:** The games test binary, run on all 24 threads, passed 15 GB
  and was killed, every time since iteration 62 and once before. The
  scene tests alone peaked at 3.2 GB and the colony tests alone at
  0.9 GB; together, with whole colonies running beside the scenes, old
  frames, each a colony's views and levels, came faster than the one
  freeing thread, sharing the cores with 24 tests, freed them, and the
  channel, unbounded, grew without end.
- **Consequence:** The games tests on 24 threads peak at 2.8 GB.
  `kernel::shared::tests::a_frame_is_freed_where_it_is_let_go_of_while_the_freeing_thread_is_behind`
  (A/B: with room for a million, none is freed here). The tests that use
  the freeing thread take turns. What a system computes is unchanged:
  only where and when memory is freed.

### D-302 The wiki says how the colony works, from its minds, roles and settings

- **Date:** 2026-12-11
- **Decision:** The wiki (D-272) also reads the minds, the vocabulary
  and the composition, and still writes nothing by hand:
  - **How a species decides**, a page for each species with a mind:
    its rules grouped by the task each offers (its needs, its work,
    trade, the colony and the others, keeping dry), each with the
    comment above it, what it does and where, and, folded away, when it
    holds and how it scores; its senses with their expressions; and its
    habits.
  - **The colony's settings**: the pace and seed, then each system in
    the order it runs, with the comment above it, and its settings,
    each line's with the comment above that line.
  - **Every role** of the vocabulary has a page, with what it does from
    the comment above it in `roles`, one role a line; the miner,
    trader and manager, with no workshop of their own, have pages too.
  - **A creature's page** opens with the comment at the head of its
    file, links to its mind, and shows what its body holds as so much
    of the most, and its nature as the bounds it is drawn within, each
    with the comment above it.
  - The comments the pages lacked were written: the mash and the key,
    and the forge, anvil, mason bench, hearth, still, jeweller bench
    and drafting table.
- **Why:** The owner asked how complete the wiki is. It catalogued
  every thing, workshop and recipe, but said nothing of how a dwarf
  chooses what to do, what a role is for, or what the colony's settings
  are, though the data's comments already say so. The owner chose pages
  drawn from the data over hand-written overviews, which would fall
  behind the game.
- **Consequence:** A rule's, sense's or setting's comment is now read
  by players: write it as a description. The vocabulary's role comments
  must hold no `"` and no `]`, as `scripts/worlds.py` reads the list by
  a pattern. Society, the economy and the world (levels, fog, spills)
  have no page of their own; they show only through the rules and
  settings that make them.

### D-303 The wiki's overviews, assembled from what each topic names

- **Date:** 2026-12-11
- **Decision:** `data/wiki/topics.ron` lists the wiki's overviews of how
  the colony works, each by name and title and what it is about: the
  systems that run it, the components it keeps, the tasks of the
  dwarf's rules, and the roles. It holds no prose. Each topic's page
  says what those say of themselves: each system's comment above it in
  the composition, linked to its settings; each component's first
  paragraph of the comment its schema opens with; each role's; and each
  rule's, linked to its place on the dwarf's mind page. A topic naming
  what is not there fails the wiki; every system of the composition
  and every component of `data/schemas` belongs to a topic, or the
  wiki's test fails; and every system has a comment. Eleven topics:
  bodies, needs and mood; how minds work; friends, families and
  newcomers; digging, levels and the plan; workshops, crafting and
  hauling; society and government; homes and belongings; trade and
  money; growing things; water and spills; moving, handling and
  showing.
- **Why:** The owner asked for overviews sourced from data and
  configuration rather than written by hand (D-302 left them out),
  which would fall behind the game.
- **Consequence:** A component's comment now opens with a plain first
  paragraph for players, its detail for developers below an empty
  comment line; 22 of the most technical were given one. The fourteen
  systems with no comment in the composition were given one. A new
  system or component must be placed in a topic.

### D-304 (not taken) A hauler of a load too heavy for it helps no other

- **Date:** 2026-12-11
- **Decision:** Tried in iteration 64 and reverted: a dwarf hauling a
  load too heavy for its own hand offered no help to another hauler.
- **Why:** Haulers left their own loads to help each other and gave
  both up, over and over (D-305).
- **Consequence:** Two such haulers with no one else about each waited
  for ever for the other: `scenes::work::two_haulers_of_loads_too_heavy_for_one_carry_both_in`
  fails with it, and guards against it since.

### D-305 Of those come to help one hauler, the nearer stays; of two heavy haulers, the younger helps

- **Date:** 2026-12-11
- **Decision:** A hauler's help is free to a dwarf while fewer than its
  load needs help it ahead of that dwarf: nearer the hauler, a level
  counting before any tiles, or as near and come first, the lower slot.
  Of two hauling loads too heavy for one hand, only the younger, come
  later, is offered to help the elder: the elder waits for help with
  its own.
- **Why:** In iteration 62's run, from the 189,000th tick, the dwarves
  were seen walking to mine 125 times in 6,000 ticks and mining 5,
  hauling 4, helping none. Traced, two haulers chose at once to help a
  third, each then saw the other there, one more than the load needed,
  and both went back to their own; and haulers of heavy loads left each
  its own to help another at once, so that none hauled and every help
  was dropped (`tasks` sets the task to mining when the one helped hauls
  no more), every two to four ticks.
- **Consequence:** `scenes::work::of_two_come_to_help_one_hauler_the_nearer_stays_and_the_load_is_carried`
  (A/B: both come and go, and the mason gives up), in a new scene,
  `carry-three`. On the same stretch: helping carry seen 45 times,
  walking to mine 106. The rule of the elder has no scene of its own
  yet; the guard of D-304 shows it waits for nothing.

### D-306 A room for a workshop's bay is dug before another corridor to ore

- **Date:** 2026-12-11
- **Decision:** While fewer than `DIG_LOW` tiles are marked to dig, a
  workshop waiting for a bay, one the colony lacks or one following the
  dwarves down (D-296), has the room for its bay marked before the plan
  marks another corridor to ore. A free bay is still sited where it was,
  later.
- **Why:** In iteration 62's run and since, the founders and the
  carpenter's bench stayed on the surface for two hours: the plan wanted
  them on level 1, where the dwarves walk most, found no bay free, and
  would dig a room only while fewer than twelve tiles were marked; but
  each time so few were, the ore corridor, an earlier step, marked more,
  and the room never came.
- **Consequence:** `plan::tests::a_room_for_a_workshops_bay_below_is_dug_before_another_corridor_to_ore`
  (A/B: the corridor first). Iteration 66 found that most of what the
  tally calls walking to mine is miners walking from the surface, where
  the stockpile and the founders are, to rock on level 1, with needs,
  hauls and helps between: the colony's centre moving down is what
  would shorten it.

### D-307 The pick a dwarf digs with, taken up again, is no new theft

- **Date:** 2026-12-12
- **Decision:** A dwarf taking up the thing that is its tool, the pick
  it digs with, commits no theft, though another owns it: it stole it
  once, which was counted, and has it still, set down a while.
- **Why:** In iteration 67's run thefts rose to 32. Traced from the
  135,000th tick, Masa made six of eleven, two stone picks of Odelia's,
  one four times: stolen unseen, the pick became the tool it mined
  with, it set it down to eat, as eating takes a hand, and took it up
  again to mine, each time a theft, and each, unseen, lowering how often
  thieves seem convicted, which makes stealing seem the safer.
- **Consequence:** `scenes::theft::the_pick_a_dwarf_digs_with_taken_up_again_is_not_stolen_again`
  (A/B: a theft). A pick stolen unseen stays its owner's, and its owner
  without it; who keeps a pick it does not mine with is still open.

### D-308 A pick another dwarf now owns is no longer one's own

- **Date:** 2026-12-12
- **Decision:** A dwarf weighing which pick is its own leaves out any
  that another dwarf now owns, though it was its tool, or its own when
  it saw it.
- **Why:** In iteration 68's run, one of eight carried a pick at two
  hours, while eleven lay about, each owned. Ragna, the one miner, had
  for its tool the steel pick #69, Bjarki's since and in his pack: it
  aimed at it, out of its reach, and made do with none, its own stone
  pick lying forgotten by its chest at 11,2 on level 1.
- **Consequence:** `scenes::theft::a_pick_another_now_owns_is_no_longer_a_dwarfs_tool`
  (A/B: it keeps the other's). Picks set down and forgotten, owned and
  lying, are not yet taken up again by their owners.

### D-309 A door counts as a room only while its room is being made

- **Date:** 2026-12-12
- **Decision:** The plan counts, against the grown dwarves, the rooms
  there are, the doors marked, and the doors built that are no room's
  door only while their room is being made (D-191): on a side of the
  door, a room three by three of floor or rock marked to dig, closed
  round by rock, walls or walls marked, but for the door. A door whose
  room was dug through since counts for none. (Iteration 72 counted a
  door with any mark within three tiles: corridor marks by Odelia's
  door kept it counting, and the run did not change.)
- **Why:** In iteration 69's run, three of eight had no home at two
  hours, yet the plan marked no bedroom: seven doors, six rooms and
  seven grown dwarves, and the plan counted the doors. Odelia's door at
  28,20 on level 1 stood in open floor, its room's walls dug away by the
  corridors and bays since; it counted as a room for ever.
- **Consequence:** `scenes::room::a_door_whose_room_is_no_room_and_not_begun_counts_for_none`
  (A/B: no bedroom marked). The scenes' `housed` doors, which stood for
  rooms begun, are now rooms begun: a door in the rock north of the
  hall, out of reach, the room beyond it marked to dig; with it,
  `two_builders_never_hold_one_site_and_share_the_blocks_in_store` gives
  its builders seven blocks, the forge's and the anvil's, where a room
  the plan dug for stone had once given the seventh. The coffer down was
  tried twice (iterations 70, 71) and not taken: in a scene, no hauler
  took it up.

### D-310 The rent is voted by those it touches; the homeless would have what their wage pays

- **Date:** 2026-12-12
- **Decision:** At each vote the rent is the middle of what the grown
  dwarves it touches would have: one that lets or rents, half its share
  of what it lives on, as before (D-165); one with no home, as one who
  would rent, what its last wage pays of the cheapest empty room, in
  thousandths of the room's worth, never more than half; one with a home
  that neither lets nor rents says nothing. With no room empty, or none
  yet known, the homeless would have nothing.
- **Why:** In iteration 73's run two rooms of the colony's stood empty,
  each with a bed, and two dwarves had no home. With nobody letting or
  renting, every dwarf said half of half, so the rent stayed a quarter
  of a room's worth each payday: three or four coins, against wages of
  one to three a term. No homeless dwarf's wage paid it (D-169), and
  with nobody renting the rent could never come down.
- **Consequence:** `scenes::polity::the_rent_is_voted_by_those_it_touches_and_the_homeless_would_have_it_cheap`
  and `scenes::home::the_homeless_would_have_the_rent_what_their_wage_pays_of_the_cheapest_empty_room`
  (A/B: half of half). The first vote, before any room is found, sets
  the rent at nothing for a term: `scenes::home`'s tenant now rents for
  that, and a homeless dwarf with no wage takes a room let at nothing.

### D-311 A tenant votes the rent cheap; one in its own as the tax

- **Date:** 2026-12-12
- **Decision:** At the vote on the rent (D-310) a tenant, paying or
  not, would have it nothing, as one who rents; and a dwarf living in its
  own room that neither lets nor rents would have it as the tax (D-165):
  as much as the share of its living its wages are, never more than
  half, as the colony's rents pay its wages. The choice is
  `vote::rent_wanted`, by `vote::Lodging`.
- **Why:** In iteration 74's run the rent, voted nothing at the start,
  stayed at nothing all run: a tenant paying nothing counted as neither
  letting nor renting and said nothing, and with every dwarf housed
  nobody voted at all. The owner wants rents, and the colony's take of
  them, to matter.
- **Consequence:** `society::vote::tests::the_rent_each_would_have_by_what_it_lives_on_and_where`.
  The colony's tenants pay what the owners living on wages and the
  homeless together would have.

### D-313 A tenant of the colony's pays what the colony asks now

- **Date:** 2026-12-12
- **Decision:** At each payday a room of the colony's let to a tenant
  is let at what the colony asks now, its voted rent of the room's worth
  (D-169), not what it asked when the room was let. A landlord's lease
  stands as agreed.
- **Why:** In iteration 75's run the colony's rooms were let at nothing,
  as voted at the start before any room was known, and stayed let at
  nothing whatever the colony voted since: D-169 has the colony ask its
  rent each payday, but each lease kept the rent it was signed at.
- **Consequence:** `society::housing::tests::a_tenant_of_the_colonys_pays_what_the_colony_asks_now`
  (A/B: it pays nothing). `scenes::home`'s tenant let at two and with
  nothing now pays what the colony asks, nothing at the start, and stays.

### D-314 A body carries with both hands

- **Date:** 2026-12-12
- **Decision:** Each hand of a body that works and holds, takes and
  bears nothing lends its grip to what another hand of that body holds,
  takes or bears (`grasp`), as a helper's bearing hand does (D-265): two
  hands of four kilograms grip eight. A dwarf weighs a load by its
  working hand's grip and that of each other hand holding nothing
  (D-252); whether a hauler needs help, and how many, by what its own
  hands lack: those holding nothing, the load, or a tool it would hang
  from its belt first. Carrying together stays for what one body's hands
  cannot grip; the hauler's body still bears it all.
- **Why:** The owner chose (2026-12-12) that dwarves use both hands to
  carry and move things, replacing in part its choice of 2026-12-09
  that a load one hand cannot grip is carried only together.
- **Consequence:** `grasp::tests::a_body_carries_with_both_hands_what_one_cannot_grip`
  (A/B: one hand). A fungus-stalk, six kilograms, is carried alone by a
  dwarf with a hand free; the carry-together scenes give the hauler's
  other hand a stone to hold. A hand now takes more of a stack at once:
  a dwarf lightening its pack puts down four stones, not two, a mason's
  blocks come sooner, and a hauler moves more stones a trip. Things
  that need two hands to hold, and the two-handed pick, are the next
  step.

### D-315 Every page of the wiki has a picture, and a home page

- **Date:** 2026-12-12
- **Decision:**
  - **Pictures.** A workshop's picture of three by three cells,
    `forge.0` to `forge.8` (D-292), is drawn as one, its cells in a grid
    the size of a sprite; felling, the trees themselves, by its first
    tool, the axe. A role is drawn by its first workshop, and one that
    works at none, the miner, the trader and the manager, by what
    `data/wiki/topics.ron` names for it; each topic and the settings by
    the thing or workshop the topics name. A test fails on any page or
    card of the wiki without a picture.
  - **No telling twice.** A workshop's tables of what is made and taken
    apart there leave out where and by whom, which its head says; a
    role's leave out by whom.
  - **A home page.** `index.html` is a home page: where to start (how a
    dwarf decides, the rock, the settings, the catalogue), the topics,
    and things picked from the data by rules: the finest things by what
    they fetch, the longest in the making by steps of work, what the
    deepest rock leaves, the workshops with the most recipes, and the
    creatures. The catalogue, with its search, is `catalogue.html`.
- **Why:** The owner asked that every thing in the wiki have a picture,
  as the workshops, roles, topics and settings had none since the
  workshops were drawn three by three, and for a home page of links to
  what is interesting in the wiki.
- **Consequence:** `wiki::tests::every_page_and_card_has_a_picture` and
  `wiki::tests::the_home_page_links_to_where_to_start_and_things_picked_by_rules`.
  The home page's picks follow the data: a new dearest thing, a deeper
  stratum or a busier workshop shows there by itself.

### D-316 The scene tests, recorded, played back in the web app and listed in the wiki

- **Date:** 2026-12-12
- **Decision:**
  - **Recorded.** With `SCENE_RECORD` naming a folder, each scene a
    scene test plays is written there, `scenes.MODULE.TEST.N.ron`, N
    counting the test's plays: the scene of `data/scenes` it was made
    from (by its first line), the lines its world and the colony's
    composition differ from theirs by, as a Myers diff (`Keep`, `Drop`,
    `Put`), and the ticks it ran. 420 plays, 2.4 MB.
  - **Played back.** The web app, at `#scene=NAME`, fetches
    `scenes/NAME.ron` beside it, puts its world and composition back
    together over the built-in files, and plays the colony from it,
    titled by the test; deterministic, it plays as the test did.
  - **Listed.** The wiki's `scenes.html` lists each scene test by its
    file, with the comment it opens with, and links to watch each of its
    plays; `cargo xtask pages` records the scenes, builds the wiki
    knowing them, and puts them in the site's `scenes/`.
- **Why:** The owner asked that the scene tests be viewable, and linked
  from the wiki, with free tools. The web app already draws the colony,
  so a scene is a world it can be given; recording the scenes whole,
  some with the whole catalogue, would have been near a hundred
  megabytes.
- **Consequence:** `scenes::record::tests::a_patch_is_the_fewest_lines_lost_and_gained`,
  `scene::tests` in the web app (a recording plays its scene over the
  built-in files), and `wiki::tests::the_scene_tests_are_listed_each_linked_to_its_plays`.
  The player plays on past the test's ticks, at the colony's pace; it
  does not stop at them. Previews, a picture or a short video of each,
  are not made.

### D-317 The wiki reads files checked out with carriage returns as any

- **Date:** 2026-12-12
- **Decision:** The wiki reads each file with its lines ending in a
  newline alone (`wiki::lf`), as a Windows checkout ends them in a
  carriage return too; the web app's scene test compares a scene played
  back with its lines so ended.
- **Why:** The Windows test job failed: the wiki finds a list of a file
  by its lines (`list_slice`, `"\n    roles: [\n"`), which a carriage
  return before each newline hid, so the vocabulary had "no list
  `roles`" and nine of its tests failed; and a scene played back, its
  lines joined by newlines, differed from the checked out scene.
- **Consequence:** `wiki::tests::files_checked_out_with_carriage_returns_read_as_any`
  (A/B: no roles found), on Linux too.

### D-318 The colony's food and drink are charged to the eater's account

- **Date:** 2026-12-12
- **Decision:** Food and drink taken out of a workshop's store by a
  dwarf at eating, nobody's but the colony's, are charged to its account
  (D-164) at what the colony asks, by supply and demand
  (`prices::colony_price`): the kind's worth, times the mouths there are
  to feed, over the mouths and the stock of the kind in the stores, a
  coin at least; short of it, near its worth, with plenty, less. A
  child's is charged to its living parents, shared; with none living, to
  itself. A dwarf eats or drinks from a store only with coins to pay it,
  the price as dear to it as a meal's (`price * thrift`); to a child
  whose parent lives the price is nothing.
- **Why:** The owner decided (2026-12-12) that nothing is free: the
  colony sells its food and drink, charged to accounts, at prices of
  supply and demand; parents pay for their children till they are grown;
  a dwarf that cannot pay eats what nature gives, drinks uncleaned
  water, or steals. Food from a store had been free (D-120), so the
  colony's money did not go round.
- **Consequence:** `scenes::needs::food_taken_from_a_store_to_eat_is_charged_to_the_eater_or_a_childs_parent`
  (A/B: nothing charged; the mason charged for the child) and
  `a_hungry_dwarf_eats_a_roast_from_the_hearths_store_and_keeps_its_coins`
  (A/B: eaten without coins). Wages, a coin or three a term, are likely
  too small to feed a dwarf at these prices, and will need tuning.
  Supplies, clean water, nature's cost to mood and health, and the
  stall's caravan meals are later steps.

### D-319 A payday pays out the whole wage pool; the viewer counts meals by rule

- **Date:** 2026-12-12
- **Decision:** Each worker's wage is still its share of the pool by the
  ticks it worked, rounded down; the coins the rounding leaves over now
  go one each to the largest remainders, the earlier in the books
  first, so that the whole pool is paid to those who worked
  (`treasury::wages`). The viewer's `meals` command counts how often
  each rule to eat or drink was chosen in the session, from the dwarves'
  intents (a dwarf's rule as it turns to one of them).
- **Why:** With food charged (D-318), a dwarf needs coins to eat from a
  store, and the coffer holds only the few coins that dues bring back
  between paydays. Split by work among eight dwarves and rounded down, a
  pool of three coins paid every one of them nothing: the coins stayed
  in the coffer, and several dwarves carried none and left the stores'
  food for the wild. Paid out whole, over thirty minutes from the
  iteration 81 run's midpoint every dwarf carried 2 to 9 coins, where
  two had none.
- **Consequence:** `society::treasury::tests::a_wage_is_a_share_of_the_pool_by_the_work_done`
  (the rest to the largest remainders, none to who did not work); the
  four seeds' test passes. The scored run stalled at 7 workshops from
  the 27,000th tick, and the change was first undone for it; but played
  on from that tick with the old wages it stays at 7 too. The stall is
  the plan's, not the wages': twenty sites marked, eighteen of them five
  levels below the mason's store on the first, each weighed by its
  builder at some 300 of climb and walk over mining, so none is ever
  built (iteration 83). Over thirty minutes the dwarves chose the pools
  302 times, a store's drink 65, a store's food 13 and a mushroom 7:
  water is the larger thing still free.

### D-320 Blocks a site on another level asks for are carried to it

- **Date:** 2026-12-12
- **Decision:** A place the plan marks to build at on another level than
  the mason's store asks for the blocks it takes: the first in the
  plan's turn with fewer blocks lying beside it (within two tiles) than
  it takes. While one asks, the stone blocks in the mason's store are a
  load to haul, and a hauler, the mason among them, carries as many as
  its hands lift down (or up) the stairs and sets them on a tile two
  from the site, open ground the stairs lead to that no other site
  stands on. Blocks lying beside a site are no load to haul back, and a
  builder takes the blocks beside its site before the store's. Two
  faults this brought to light are mended with it: a hauler that takes
  part of a stack out of a store holds that part as its load, in
  whichever hand took it, and works with that hand (before, the errand
  still named the rest in the store, and the part, in the hand beside
  its pick, was set down where it was taken); and a hauler's blocks in
  hand are not stowed in its pack, where they counted as blocks to
  return to the mason's store.
- **Why:** In iteration 82's run the colony stalled at 7 workshops from
  the 27,000th tick: the plan held twenty sites, eighteen on level 5,
  and the blocks were in the mason's store on level 0. A builder weighs
  a site by the walk to the store, on to the site, and the climb: some
  300 more than mining, so none was ever built. The owner decided
  (2026-12-12) that haulers, or the maker itself, carry materials
  closer to the workshop or site, at the maker's asking.
- **Consequence:** `scenes::supply::blocks_a_site_below_asks_for_are_carried_down_and_set_beside_it`
  (A/B: no request; the part not held as the load; the blocks stowed).
  Played on from `iter82/t27000.snap`, 18 workshops by the 54,000th tick
  where it stayed at 7. A builder still climbs to the site, but no
  longer weighs the walk to the store and back.

### D-321 What nature gives, raw, is poor fare

- **Date:** 2026-12-12
- **Decision:** A mushroom eaten raw lowers the eater's mood by 80
  (`ate_mushroom`, in `feel`'s settings, was +80). And a dwarf would
  rather not eat what nature gives: the rules to eat a mushroom, for its
  food or its juice, weigh `wild` less (a setting of `tasks` and
  `think`, 80, some twenty tiles' walk), so food made by the dwarves
  and sold from a store wins while it is within reach and the dwarf has
  the coins. A dwarf with no coins, or none within reach, still eats
  what nature gives.
- **Why:** The owner decided (2026-12-12) that nature's food and water
  are free but undesirable, lowering the mood. Over thirty minutes from
  the iteration 84 run's midpoint the dwarves chose a mushroom 129
  times and a store's food 17, most of them with coins: money no longer
  kept them from the stores, but nature's food was as good to them and
  cheered them more than a roast.
- **Consequence:** `scenes::needs::a_hungry_dwarf_with_coins_eats_the_hearths_roast_before_a_mushroom_beside_it`
  (A/B: `wild` 0, the mushroom outweighs the roast);
  `lib::tests::a_dwarf_would_eat_a_ripe_free_mushroom_by_its_hunger_less_the_way_and_its_distaste`.
  Three scenes moved: a mason with only sprouting mushrooms to eat
  hauls 5 stones, not 18, its mood and its drive lower; a miner digs 11
  tiles, not 10; two dwarves with no food drink their pool low, rather
  than eat mushrooms for the thirst, so the well scene's full pool is
  made deeper. The side effect the owner asked for (an upset stomach)
  and uncleaned water are later steps.

### D-322 Water as nature has it is poor drink; a well's is clean

- **Date:** 2026-12-12
- **Decision:** A `Pool` is `clean` or not: a well the dwarves built is,
  its water drawn clean; a pool as nature has it is not (a field of the
  pool, 0 in the world as made). Drinking at a pool that is not clean
  lowers the mood each tick (`drinking_wild`, -2, in `feel`'s settings,
  where a clean one's lifts it by `drinking`, 1), read from the pool the
  mouth drinks from (`Drink`). The rule to drink weighs a pool's
  cleanness, a place sensor `clean` (1 a well's or a cask's, 0 nature's):
  `- wild + clean * wild`, as nature's food (D-321). A dwarf still
  drinks at nature's pools when they are all it has; it waits a little
  longer to.
- **Why:** The owner decided (2026-12-12) that nature's food and water
  are free but undesirable, and that this holds for water too. Over
  thirty minutes of iteration 85's run the dwarves chose a pool 293
  times and a store's drink 14.
- **Consequence:** `scenes::needs::water_drunk_at_a_pool_as_nature_has_it_lowers_the_mood_and_a_wells_does_not`
  (A/B: no difference by the pool; -85 against 26 over sixty ticks);
  `lib::tests::a_dwarf_would_drink_at_a_pool_wet_enough_by_its_thirst_less_the_way_and_its_distaste`.
  Four scenes about other things than nature's water have their pools
  made a well's (`Scene::clean_pools`). Water from a well is not yet
  charged; a cask is taken as clean wherever it was filled. Both are
  later steps, with an upset stomach.

### D-323 The plan builds a well for clean water

- **Date:** 2026-12-12
- **Decision:** The plan marks a well (D-153) while the clean water on
  the level it is drawn on runs low: the wells' water under half what
  they hold, or no well at all. Nature's pools no longer count, their
  water poor drink (D-322). One well is marked at a time, and the next
  only while the wells run low again.
- **Why:** With nature's water poor drink, the colony's dwarves drank
  it all the same, there being one well in iteration 86's run against
  268 tiles of nature's pools: the plan built a well only while the
  pools ran low, and the pools were deep.
- **Consequence:** `scenes::plan::with_its_pool_low_the_plan_has_a_well_dug_of_blocks_from_the_masons_store`
  (A/B: nature's deep pool, full, and no well built). A colony with no
  well builds one before the workshops it lacks; the two plan scenes
  about siting workshops are given a well (`Scene::well_at`). A well's
  water is not yet charged.

### D-324 Water drawn from a well is charged by the draught

- **Date:** 2026-12-12
- **Decision:** A dwarf's account keeps the water it has `drawn` from
  the colony's wells, a `sip` (25, as `water` has it) each tick its
  mouth drinks from a clean pool (D-322). Each full `draught` (600, an
  ale's worth) is charged to it, or a child's to its living parents,
  at what the colony asks (`prices::colony_price`): `water_worth` (1)
  by the mouths against the draughts the wells hold, a coin at least.
  Nature's pools stay free. The rule to drink does not yet weigh the
  price, nor ask for coins: one without them owes the colony, as rent
  may be owed.
- **Why:** The owner decided (2026-12-12) that nothing is free, clean
  water included, and that dwarves who cannot pay drink nature's
  uncleaned water. With wells built for clean water (D-323), drawing
  it cost nothing.
- **Consequence:** `scenes::needs::water_drawn_from_a_well_is_charged_by_the_draught_and_natures_is_free`
  (A/B: nothing charged). The account's schema gains `drawn`. Iteration
  88 found, besides, that the food stores do hold food (the hearth
  kept six roasts, its most, over fifteen minutes of iteration 87's
  run), so the starving architect at the run's end was a dwarf caught
  short, not a colony that cooks too little.

### D-325 A well's water is drawn only with coins for a draught

- **Date:** 2026-12-12
- **Decision:** The pools a dwarf weighs carry a `price`: a well's, what
  the colony asks for a draught (D-324), by the mouths against the
  draughts its wells hold, nothing to a child a living parent provides
  for; nature's and a cask's, nothing. The rule to drink holds only with
  `coins >= price`, and weighs the price as a meal's, `price * thrift`.
  A dwarf without the coins drinks nature's water, or goes without.
- **Why:** The owner decided (2026-12-12) that coins are required, as
  for a store's food (D-318), rather than water run up as debt; too
  much debt is to cost interest, and debt not paid off to be punished
  (later steps).
- **Consequence:** `scenes::needs::a_dwarf_draws_from_a_well_only_with_the_coins_for_a_draught`
  (A/B: it drinks with none). `DRAUGHT` and `WATER_WORTH` move to
  `prices`, read by `tasks` and `society` alike, and are settings of
  both.

### D-326 A well has a price tag and a coin box, paid into by hand

- **Date:** 2026-12-12
- **Decision:** A well (a clean `Pool`) carries a `price` tag, the coins
  a draught costs, at first `WATER_WORTH` (1), and is built with a box
  for the coins (a `Container`). The rule to drink pays the price on the
  tag (`pays: "price"`): at the well, the hand takes the coins from its
  wallet and puts them into the box, as at the stall's till, and only
  then do the mouth drink and the waterskin fill (`paid >= agreed`).
  Coins put into a well's box count as paid. A child a living parent
  provides for pays nothing. This replaces D-324's charge to the
  account by the draught, and the account's `drawn`.
- **Why:** The owner suggested (2026-12-12) a role that updates the
  price tags on the wells and collects their coins to the coffer:
  water paid for physically, coins in a box, as the ground rules ask
  (physical, not magic), rather than a sum on the books.
- **Consequence:** `scenes::needs::a_drinker_pays_the_price_on_a_wells_tag_into_its_box`
  (A/B: nothing paid). The tests' wells are `Scene::clean_pools` (free)
  or `priced_wells` (a coin a draught). The coins stay in the boxes
  until the role that retags the wells and carries their coins to the
  coffer comes (next), and the tag keeps its first price till then.

### D-327 The hungrier or thirstier, the less a dwarf minds nature's fare

- **Date:** 2026-12-12
- **Decision:** What a dwarf would rather not eat or drink of nature's
  (D-321, D-322) weighs `wild` less a quarter of the need: `max(0, wild
  - hunger / 4)` in the rules to eat a mushroom, `thirst / 4` in those
  to drink at nature's pools and to eat a mushroom for its juice.
  Hungry, it still walks to the stores; starving, or parched, it takes
  what is nearest.
- **Why:** In the four seeds' test, seed 3's run had a dwarf at water 0
  on its long walk to a pool it had chosen late, its thirst weighing
  `wild` less to the last. One parched does not mind muddy water.
- **Consequence:** `lib::tests::a_dwarf_would_eat_a_ripe_free_mushroom_by_its_hunger_less_the_way_and_its_distaste`
  (starving, the mushroom scores its whole hunger; A/B: the distaste
  stays). The roast-before-a-mushroom scene's dwarf is half fed, and the
  hearth three tiles off; a miner digs 5 tiles, not 4, and a mason with
  only mushrooms to eat hauls 8 stones, not 5.

### D-328 The keeper of the wells

- **Date:** 2026-12-12
- **Decision:** A role, `keeper`, keeps the colony's wells. A well wants
  keeping while coins lie in its box (D-326) or its tag is behind what a
  draught of its water fetches now (`prices::well_price`: what water is
  worth, by the living mouths against the draughts the wells hold). The
  colony wants a keeper for each well that wants keeping, as many as it
  has wells, as a trade wants hands. The keeper's rule, `keep a well`,
  weighs each such well where the stairs lead, a climb away. At the
  well, while it stands beside it, `society` puts on the tag the price
  now, and the hand takes the coins out of the box; with the coins in
  hand, whichever hand took them, it goes to the coffer and puts them
  in, and is done when the coins are in and the well wants nothing.
- **Why:** The owner suggested (2026-12-12) a role that updates the
  price tags on the wells and collects their coins to the coffer. In
  iteration 90's run, with nobody to empty the boxes, the coins sank
  into the wells: the coffer held 0 at two hours and 71 coins were paid
  in wages all run.
- **Consequence:** `scenes::treasury::the_keeper_carries_the_coins_in_a_wells_box_to_the_coffer_and_retags_it`
  (A/B: no well weighed; a miner leaves it be). A new task, `keep`, a
  place set, `wells`, and an object, `well_coins`. The coins a keeper
  carries are not pocketed. A tag lags between the keeper's visits.

### D-329 The colony votes a debt limit and the interest beyond it

- **Date:** 2026-12-12
- **Decision:** Each term the colony votes, besides its tax, rent,
  reserve and fine, the debt it lets a dwarf run up, its `limit` in
  coins, and the `interest` on what is owed beyond it, in thousandths a
  payday; each the middle of what the grown would each have. Each would
  let run up what its own wages this term would pay back; a dwarf in
  debt would have no interest, the rest by their thrift
  (`vote::thrifty`), at most `interest_most` (100, a tenth a payday).
  At each payday the interest on debt beyond the limit is added to what
  the dwarf owes (`treasury::interest_due`, rounded up). The viewer's
  `colony` shows both.
- **Why:** The owner decided (2026-12-12) that running up too much debt
  costs interest, the limit and rate voted, as the colony votes its
  other rates.
- **Consequence:** `society::treasury::tests::debt_beyond_the_limit_costs_the_interest_rounded_up`,
  `society::vote::tests::a_debtor_would_have_no_interest_and_the_rest_by_their_thrift`.
  The colony votes at the first tick too, so a scene cannot set the two
  rates beforehand; with two voters, a debtor's none is the middle. A
  debt that stays over the limit is to be tried (next).

### D-330 A debt over the limit a term is tried; the judge dismisses it or has it worked off

- **Date:** 2026-12-12
- **Decision:** An account keeps the tick its debt went `over` the limit
  the colony voted (D-329), at a payday, and 0 once it is within it.
  At a payday a dwarf that has owed past the limit a whole term, and is
  under no sentence, is accused: a `Crime` with no victim but the
  colony, worth what it owes. The judge goes to it and tries it, as a
  thief. It rules by its mercy: how much it cares for others, in
  thousandths of its species' bounds, and how warm it is to the debtor
  (`vote::debt_ruling`). Two thirds or more dismiss it, to be tried
  again a term on if it still owes past the limit; less, it is to work
  the debt off (`sentence` 1): it seeks no friend and takes no leisure
  (rules `pass the time`, `play a game`, `admire` and `seek a friend`,
  `!sentenced`), its wages paying what it owes, until it owes nothing,
  when the sentence ends. A ruling to work counts as a conviction.
- **Why:** The owner decided (2026-12-12) that failing to pay off debt
  is punished: one over the limit a term is tried, and the judge rules
  a cell, work to pay it off, or dismissal.
- **Consequence:** `scenes::theft::the_judge_tries_a_debtor_and_rules_it_work_the_debt_off`
  (A/B: dismissed), `scenes::treasury::a_debt_over_the_limit_a_whole_term_is_accused`,
  `scenes::leisure::a_dwarf_sentenced_to_work_off_its_debt_takes_no_leisure`
  (A/B: it plays its flute), `society::vote::tests::a_merciful_judge_dismisses_a_debtor_and_the_rest_have_it_work`.
  The cell, the judge's third ruling, for the least merciful, waits on
  the plan building one (next).

### D-331 The cell: an inmate chained in it for a time by its debt

- **Date:** 2026-12-12
- **Decision:** The colony keeps a cell (`Polity.cell`): a room nobody
  owns or rents, the one it had while it still is, else the first such.
  While no iron chain lies in it, one in a workshop's store is a load to
  carry there and set down in its middle; a chain lying in the cell is
  no load to carry away. The iron chain is now kept in the anvil's
  store, one at most, the colony's, where its maker's pack had it. The
  judge's third ruling on a debtor (D-330): a judge with mercy under a
  third rules the cell, while a chain lies in it; else it is to work the
  debt off. An inmate (`sentence` 2) is chained in the cell `until` the
  ticks it owes times `jail_per_coin` (600) on from its trial: wherever
  it would go outside the cell it is held back in, while the chain lies
  there, but for a need past hardship, so that none starves or runs dry
  there. At the payday after its time is served it is let out, still
  owing what it did.
- **Why:** The owner decided (2026-12-12) that a judge may rule a cell,
  work, or dismissal, a jail term by the debt, and that the inmate is
  chained to the cell.
- **Consequence:** `scenes::room::a_dwarf_sentenced_to_the_cell_is_held_in_it_by_its_chain`
  (A/B: not held; with no chain there, not held),
  `scenes::room::an_iron_chain_in_the_anvils_store_is_a_load_for_the_colonys_cell`,
  `scenes::treasury::an_inmate_is_let_out_of_the_cell_once_its_time_is_served_still_owing`,
  `society::vote::tests::a_merciful_judge_dismisses_a_debtor_and_the_rest_have_it_work`
  (the cell under a third, with a chain). A new scene, `cell`. Food is
  not yet brought to an inmate: it goes out for it only once its hunger
  or thirst is past hardship.
### D-332 The architect weighs its options, laid out by wave function collapse

- **Date:** 2026-12-12
- **Decision:** With the plan's setting `weigh` at 1, the architect no
  longer walks the ladder of `Survey::next` (a well, else a bed, else a
  supply, and so on, the first rung with work winning). Each spell of
  drafting it lists its options, prices each, and marks the one worth
  the most for its price that the colony can afford; it rests when none
  is worth its price (`plan/architect.rs`).
  - **Layouts by wave function collapse** (`layout.rs`): rooms and
    workshops' bays are patterns of tiles (`data/content/layout.ron`),
    each tile with a socket on each side and the ground it may stand on;
    two tiles fit side by side when their sockets are a pair of `fits`.
    A pattern is laid at the places nearest an anchor that would take
    it, the cheapest its tiles could be first; its cells cut down by the
    ground (rock, floor, things), rock round it dug only beside floor the
    colony reaches, floor it does not reach as good as a thing; then
    solved, the most decided cell first, a tile drawn by its weight
    (doors where the dwarves walk), every neighbour cut down, a choice
    that leaves a cell nothing taken back. `one` keeps exactly one door
    to a bedroom, in the middle of a side: the plan finds a room from its
    door as two tiles in (D-168), and a door drawn off the middle of its
    side left a room half dug uncounted, and a second marked. A solution that shuts floor away or opens onto a dead
    end is let go. The search is whole (it gives none only when none
    fits) and integer only, its draws by the counter generator seeded by
    the world's seed, the tick and the place (not its lineage, which
    differs between copies of a world: a scene played to different
    lengths drew different rooms at the same tick).
  - **Worth and price in ticks of a dwarf's work.** What the dwarves ask
    for is worth its bids at the wage (the ticks worked for each coin of
    wages at the last payday); walk spared, the walk, the trips the plan
    weighs; a home and clean water, the work a better mood brings: a
    dwarf's drive to work is half as strong again at the best mood and
    half as strong at the worst (`mood_scale`), so a lift of `m` over
    `h` ticks is worth `m × h / 2000`. What a layout brings again and
    again (a home's mood, walk spared) counts over `horizon` ticks, a
    term between two votes, as a room or a workshop lasts; ore counts
    once. A layout costs the work to dig it, make its blocks (their
    recipe's work), fetch them and build.
  - **The budget**: the blocks the store has to spare (a layout's own
    rock dug leaves stones, one a tile, D-193, each a block it does not
    lack: without, a dug bedroom waited for blocks the ladder never
    waited for, and the first came after half an hour), and the share of
    the coffer's free gold the dwarves voted for building (D-334), at the
    wage, less the work the marks not yet done will take. **Must-haves**
    (a bed's place for a dwarf short of one, a stockpile, the mint while
    the coffer is empty) come first, the cheapest, whatever they are
    worth, while the blocks last.
  - The ladder's places (supplies, wells, corridors to ore, ways down,
    second stairs, workshops following the dwarves, rock for its stone)
    are options too, each with its worth.
  - The architect looks whether it wants drafting every `look_every`
    ticks (600 while weighing): its plan grows over the colony's life.
- **Why:** The owner asked (2026-12-12) for an architect that weighs
  options rather than following a script, laid out by wave function
  collapse from the maps, the colony's needs, how tiles fit together and
  a budget for materials and wages; the plan growing and adapting.
- **Consequence:** `weigh` is 0 in `compositions/colony.ron`: the ladder
  stays the colony's architect until a scored run shows the weighing one
  doing as well. `layout::tests` (a bedroom has one door opening onto
  floor, is walled on open ground and dug in rock, a choice is taken
  back); `plan::architect::tests` (a bedroom dug short of rooms, walled
  on open ground only when worth it, a bay for the work wanted most and
  the mint first while broke, must-haves first, work over budget waits,
  every option priced); `scenes::plan::the_weighing_architect_lays_out_a_bedroom_and_digs_to_ore`
  (with no blocks, rock dug for its stone instead). Over two paydays a
  home was worth less than a corridor to ore at every spell, and the
  first room came after half an hour of play: hence the term. The first
  runs showed the plan's look, every 20
  ticks, taking a quarter of a tick's time: the level's ground is worked
  out once a look, and a look that only asks whether to draft stops at
  the first option worth its price.

### D-333 Walls and floors of stone are finer than rock as dug

- **Date:** 2026-12-12
- **Decision:** A floor of stone is built like a wall: a `floor` build
  (`builds.ron`, a block), its mark kind 10, laid by the builders as a
  slab, a `stone-floor` lying where it was laid (too heavy to lift, as a
  wall is). A `stone-wall` and a `stone-floor` are decor (1) and worth a
  coin: seen, they lift a dwarf's mood as any decor does (D-137), and a
  room's worth counts what lies in it. The layouts may build a wall on
  rock (dug, then built) and lay a room's floor with stone; the
  architect weighs what they are worth as decor (`finish_mood`, as many
  as a dwarf takes in, `seen`), so a room gets as many as are worth
  their block and work.
- **Why:** The owner said (2026-12-12) that constructing walls and
  floors is an option too, and that built walls and floors may be more
  desirable than rock walls as dug.
- **Consequence:** `layout::tests`; `plan::architect::tests::short_of_rooms_the_architect_lays_out_a_bedroom_with_one_door_and_a_bed`
  (with finish worth nothing, none). Walls the ladder builds round rooms
  on open ground are now decor too.

### D-334 The dwarves vote the share of their gold for building

- **Date:** 2026-12-12
- **Decision:** `Polity.build` (version 3), in thousandths, the share of
  the coffer's free gold the work the plan marks may come to (D-332). At
  each term, as the reserve, each grown dwarf would have the share the
  less thrifty it is (`vote::build_wanted`), and with no home of its own
  halfway again to the whole; the middle is taken. The founders start
  at half. Without a polity, the plan's `build_share` setting.
- **Why:** The owner chose (2026-12-12) that the building share be voted
  by the dwarves, like the reserve.
- **Consequence:** `society::vote::tests::the_less_thrifty_and_the_homeless_would_build_more`.
  The share bounds what the plan commits; the treasury still pays every
  wage from all its free gold. Buying blocks from the trader with the
  colony's coins, which the owner also wanted, needs an errand nobody
  has yet; till then the plan prices blocks at the mason's work.

### D-335 The architect takes apart rooms nobody uses

- **Date:** 2026-12-12
- **Decision:** A mark of kind 11 marks a thing built to take apart, its
  `what` the mark it was built at: a wall, a door, a bed or a floor. A
  builder takes it apart as a workshop is (D-296), in the work of
  building, and lays its blocks down where it stood; the mark is done
  once the thing is gone. The weighing architect (D-332) offers to take
  apart each room nobody owns or rents and nobody has walked in while
  the maps remember (its door, walls, beds and floors), worth the blocks
  it gives back: each the work of making one, or, while an option worth
  its price lacks only blocks, what that option would gain for each.
  Rooms owned or rented are never taken apart.
- **Why:** The owner chose (2026-12-12) that the architect may take
  apart walls, doors, beds and rooms, not only workshops. Paying an
  owner its room's worth, which the plan proposed, needs coins moved by
  hand from the coffer, which nothing does yet; till then the architect
  leaves property alone.
- **Consequence:** `scenes::room::a_wall_marked_to_take_apart_is_taken_apart_and_its_block_laid_down`;
  `plan::architect::tests::an_idle_room_is_taken_apart_while_blocks_are_short_for_something_worth_more`.
  At a block's work, the blocks back are never worth the work of taking
  a room apart; only a colony short of blocks for something it wants
  more takes one apart.

### D-336 The plan digs a room for the cell while a debtor waits

- **Date:** 2026-12-13
- **Decision:** The plan counts itself short of rooms while it has fewer
  than its grown dwarves, and one more while a dwarf owes the colony
  past the limit (its account `over`, under no sentence) and the colony
  has no cell (`Polity.cell`). The room it digs, a home nobody takes,
  becomes the cell (D-331).
- **Why:** In iteration 94's run every room was a home, so the colony
  never had a cell, and no judge could rule one.
- **Consequence:** `scenes::plan::with_a_debtor_owing_past_the_limit_and_no_cell_the_plan_marks_a_room_more`
  (A/B: no door more). A cell still needs an iron chain in it before a
  judge may rule it.

### D-337 The treasury asks for the colony's coins lying loose

- **Date:** 2026-12-13
- **Decision:** The colony's coins lying loose, nobody's, count among
  the loads asked for (D-266, D-286), while it has a coffer: so a
  hauler carries them to the coffer even while another load asked for
  waits, when haulers weigh only such loads.
- **Why:** At the end of iteration 95's run 47 of the colony's 50 coins
  lay loose, nobody's, the coffer held 1, and the dwarves carried 2
  between them: they had nothing to buy food and water with, drank and
  ate nature's, and their mood fell (the lowest -461). A load asked for
  was nearly always waiting, so the coins were never hauled. Played on
  two minutes from that snapshot, 30 reached the coffer, where none had.
- **Consequence:** `scenes::treasury::the_colonys_coins_lying_loose_are_carried_to_the_coffer_while_blocks_are_asked_for`
  (A/B: not till the stones are in). Why so many coins came to lie loose
  is not yet known.

### D-338 A seller hands a thing over with a free hand

- **Date:** 2026-12-13
- **Decision:** The hand a seller hands a thing over with is the one
  that holds it; else one that holds nothing; and only else its last,
  whose hold it puts down first (`choice::handing_hand`).
- **Why:** In iteration 95's run the colony's coins came to lie loose
  between the 108,000th and the 135,000th tick, 11 to 27. Traced: the
  well's keeper, carrying two of the coins from a well's box to the
  coffer, was a seller in another dwarf's deal; its last hand, which
  held the coins, was the one to hand the sold thing over, and it put
  the coins down on the floor to free it, its other hand empty.
- **Consequence:** `tasks::choice::tests::a_seller_hands_a_thing_over_with_the_hand_that_holds_it`
  (its last hand full and the other free; A/B: the last);
  `tasks::choice::tests::a_seller_hands_its_ware_over_and_sets_down_another_hold_first`
  (what the hand does: `choice::handing`, made a function of its own in
  iteration 102, that every case be tested).

### D-339 No caravan brings meals; the colony sells what its dwarves make

- **Date:** 2026-12-13
- **Decision:** The caravan no longer brings a meal to the stall's
  larder when its time comes round (D-75); it still carries off a ware
  of a glut (D-138). The larder's meals are those the world began with;
  the price is still the larder's. Food is sold from the workshops'
  stores, at what the colony asks (D-318), of what the cooks make.
- **Why:** The owner decided (2026-12-12) that the caravan's meals go:
  only real meals and drinks the dwarves make are sold. A meal brought
  from nowhere was free food made by nobody, against the ground rules
  (physical, not magic) and against nothing being free.
- **Consequence:** `scenes::needs::the_trader_brings_no_meal_from_nowhere_into_a_larder_short_of_full`,
  `lib::tests::the_trader_brings_no_meal_from_nowhere_when_it_is_time_to`.
  The `meal` kind is left to what the world began with; the rule to buy
  a meal at the stall holds only while the larder has one.

### D-340 Nature's food and water upset the stomach

- **Date:** 2026-12-13
- **Decision:** A mushroom eaten raw does its eater's stomach
  `upset_food` (10) harm, and water drunk at a pool as nature has it
  `upset_water` (3) every `upset_every` (60) ticks of drinking, both
  settings of `feel`, which writes the harm to the stomach (`Harm`,
  summed with any other, D-90) and the health system takes and mends,
  as a slip's (D-217). A stomach has 50 of health.
- **Why:** The owner decided (2026-12-12) that nature's food and water
  are free but undesirable: they lower the mood (D-321, D-322) and have
  bad side effects.
- **Consequence:** `scenes::needs::a_mushroom_eaten_raw_upsets_the_stomach_and_a_bought_meal_does_not`
  (A/B: no harm). At 2 a raw mushroom, the first value tried, the harm
  mended within sixty ticks.

### D-341 The keeper goes to a well for its coins, and retags it there

- **Date:** 2026-12-13
- **Decision:** A well wants keeping while coins lie in its box, or it
  carries no price (a tag of 0); no longer whenever its tag is behind
  what a draught fetches now. Its tag is still put right while its
  keeper stands beside it (D-328), as it takes the coins out.
- **Why:** Over ten minutes of iteration 99's run its keeper was seen
  37 times walking to a well and never at one: the price moves with the
  water the wells hold, a coin either way as they fill and are drunk
  from, and each move sent the keeper to every well again.
- **Consequence:** `scenes::treasury::the_keeper_carries_the_coins_in_a_wells_box_to_the_coffer_and_retags_it`
  (a well tagged 5 with an empty box left be; A/B: the keeper goes). A
  tag lags while nobody pays into its box. Iteration 100's run scored as
  iteration 99's: there each walk was for coins in a box, the wells
  being drunk from often, so the keeper's walking is its work, not
  stale tags.

### D-342 Some things are held in both hands

- **Date:** 2026-12-13
- **Decision:** A kind's `hands` (a field of `Kind`, from `kinds.ron`,
  1 if not given) is 2 for a thing held in both hands: furniture (beds,
  tables, chairs, benches, chests, the cabinet, the crate, the stone
  door), the barrel and the water cask, the stone coffer, the log and
  the fungus stalk. A hand takes such a thing only while its body's
  other hands hold nothing; and while a body holds one, its other hands
  take nothing (`grasp`). The two-handed pick is the next step.
- **Why:** The owner chose (2026-12-12) that some items need two hands
  to hold, the two-handed kinds Claude's choice (furniture, casks, the
  coffer, logs and stalks, large tools), and the pick two-handed.
- **Consequence:** `grasp::tests::a_thing_held_in_both_hands_is_taken_only_with_the_other_hand_free`
  (A/B: taken with the purse in the other hand). Every scene test
  passes unchanged; whether a dwarf with something in its other hand
  waits on a two-handed load is for the run to show.

### D-343 The pick is held in both hands

- **Date:** 2026-12-13
- **Decision:** Every pick that digs (the pick, the stone, copper,
  bronze, iron, steel, bright steel and deepsilver picks) is held in
  both hands (`hands: 2`, D-342): a miner digs with no other thing in
  hand, and puts its pick on its belt or in its pack for other work, as
  it did. The millstone's pick, a tool worked with at the millstone, is
  not.
- **Why:** The owner chose (2026-12-12) that the pick is two-handed.
- **Consequence:** `scenes::work::a_pick_is_held_in_both_hands` (A/B:
  the stone pick one-handed). In the colony's own test of a child born
  to two fond dwarves the birth comes at the 170th look, not within the
  120th: the window is four minutes now.

### D-344 A dwarf asks for what mends its tool only if it can be come by

- **Date:** 2026-12-13
- **Decision:** What mends a worn tool a dwarf carries, and that it
  lacks (D-142), is asked for only if there is one or it could be made
  (`at_hand`), as a better tool, a pastime and finery already are.
- **Why:** At the end of iteration 102's run the architect, the
  unhappiest dwarf (mood -158, leisure 2%, company 18%), asked aloud for
  a steel bar to mend its worn steel pick, in a colony with no iron: it
  asked for it for good, and so never for a pastime, which comes after
  in what a dwarf asks for.
- **Consequence:** `scenes::wear::a_smith_mends_a_pick_worn_half_through_with_a_bar_and_wants_one_without`
  (a bar lying in the hall, it asks for one; none anywhere, it does not;
  A/B: it asks for one all the same).

### D-345 Worn down, a dwarf asks for a pastime before a better tool

- **Date:** 2026-12-13
- **Decision:** A dwarf less than half unwound, with nothing to pass the
  time with, asks aloud for the pastime it can come by before a better
  tool for its work (D-143, D-180); a miner with no pick still asks for
  a pick first (D-295). What mends its tools comes after both.
- **Why:** In iteration 103's run the architect's leisure stayed under a
  seventh all run, at 0 by its end, its mood down to -500 at the
  162,000th tick. It carried no pastime and asked for a joiner's mallet:
  a tool still to come by always came first, and so a pastime never.
- **Consequence:** `scenes::leisure::a_worn_down_dwarf_asks_for_a_pastime_before_a_better_tool`
  (a flute and a joiner's mallet lying; A/B: the mallet).

### D-346 Built walls are drawn by the walls beside them

- **Date:** 2026-12-13
- **Decision:** A built wall is drawn as the autotiled family `wall`
  (`data/art/walls.png`, `autotiles.txt`), by which of its four
  neighbours are walls too, as rock is (D-147): a capstone seen from
  above, smooth, with a coursed face of dressed stone to the south and
  rims to the north, east and west only where no wall stands. Its
  stone-wall item look is no longer drawn on it (`without: ["Wall"]` on
  the Stack rule). `worlds.py` reads a rule's `without` after its list.
- **Why:** The owner: walls stood as separate stones, not one wall; and
  the top of a wall is no place for bricks.
- **Consequence:** A run of walls reads as one; the renderer's own
  autotiling, no code. The bricks are on the face only.

### D-347 Bedrooms of many shapes, the finer as the richest can pay

- **Date:** 2026-12-13
- **Decision:** Every pattern in `layout.ron` named `bedroom...` is a
  bedroom the weighing architect (D-332) draws and prices: two by two,
  three by two either way, three by three, four by three and an L of
  eleven tiles, a door anywhere along a side. Each is worth a home's
  mood and its finish (D-333), and its floor: as many tiles as it has, at
  what a tile is worth (`floor`, as the housing market's, D-169), as far
  as the richest grown dwarf's means go (the coins in all it owns and
  its balance), at the work a coin pays for. The plan's checks of a room
  begun and the rock kept round a marked room follow the floor a door
  opens onto, by a fill no larger than the largest bedroom, not a square
  three by three about a point two in.
- **Why:** The owner: rooms other than three by three, common bedrooms
  two by two or three by two, finer ones larger. A larger room is worth
  more only to a dwarf who can pay for it (D-169), so the small are
  common and the large come with wealth.
- **Consequence:** `plan::architect::tests::a_richer_colony_draws_finer_rooms`;
  the bedroom tests draw the two by two. The architect is still off in
  the colony (`weigh` 0); the ladder's rooms are three by three.

### D-348 Nothing lies under a wall, nor sprouts under a tree

- **Date:** 2026-12-13
- **Decision:** A builder beside the site of what it builds takes up a
  thing lying on it and sets it down where it stands, off the site
  (habit "clearing a site", sensor and object `site_litter`); `craft`
  raises no wall, well or door, nor makes a bed, over a thing lying
  there. Sprouts take no tile a tree stands on.
- **Why:** The owner saw a mushroom and a leaf on walls, a thing in a
  bed, and mushrooms on trees. Sprouts already kept off solid tiles; the things on walls
  had lain on the grass before the wall was built over them, and a tree
  is no solid.
- **Consequence:** `scenes::room::a_mason_clears_a_walls_site_of_what_lies_on_it_before_it_builds`
  (A/B: both the habit and the wait; either alone clears it);
  `scenes::work::nothing_sprouts_under_a_tree_nor_in_a_bed` (A/B).

### D-349 The weighing architect plans the colony

- **Date:** 2026-12-13
- **Decision:** The colony's plan weighs its options (D-332): `weigh` is
  1 in `colony.ron`. The ladder stays, as the plan's own code when
  `weigh` is 0, and the scene tests about its rungs play under it
  (`Scene::ladder`). The test that what systems keep between ticks never
  changes what happens plays till the first tile is dug, as the
  architect drafts only every so often.
- **Why:** The owner's asks are of the architect: room shapes, order,
  workshops apart. Scored with D-346 to D-348, the architect's run had a
  mean mood of 881 and a lowest of 702, against the ladder's 718 and
  409, with no deaths; it built 16 workshops to the ladder's 27, and dug
  to the 32nd level to its 11th.
- **Consequence:** Fewer workshops; deeper. The next iterations: the
  architect's order (aligned, symmetric), and workshops of a kind
  together, of different kinds apart.

### D-350 A built door is a whole tile in its wall

- **Date:** 2026-12-13
- **Decision:** A built door is drawn as the tile `door`
  (`data/art/walls.png`): a plain door of planks, with iron bands
  and a ring, covering the whole tile, not its item's small look. The
  walls beside it run into it as into another wall: a sprite rule may
  name the components of other rules it `joins`, whose entities count
  as its neighbours when it is drawn by them (`render-wgpu`'s
  `TileRule::joins`, as a terrain rule's `joins`). The stone door's
  item look stays for the door as a thing carried or in a store.
- **Why:** The owner: the door looked strange so small; a door
  constructed should be a full tile, a smaller look for other uses; and
  a plain door, no wall drawn in its tile.
- **Consequence:** `scene::tests::a_marker_drawn_by_its_neighbours_joins_the_others_of_its_rule`
  (a gate joined by the water beside it). The door faces south whatever
  its wall's run.

### D-351 A door is drawn by the walls it joins

- **Date:** 2026-12-13
- **Decision:** A built door is the autotiled family `door`, joining
  the walls beside it (`joins: ["Wall"]`), seen as the walls are: in a
  run north and south, `door-upright`, "I", its leaf edge on through the
  tile; otherwise, in a run east and west or alone, `door-across`, "ㅡ",
  the thin top of its leaf at the wall's height and its face of planks
  below, set back halfway into the wall's depth, the floor before it.
  It replaces D-350's whole-tile door.
- **Why:** The owner: draw the door in the walls' perspective, its way
  by the walls it is set in; the across door not flush with the walls'
  faces.
- **Consequence:** Art and appearance only (`walls.png`, `walls.txt`,
  `autotiles.txt`); the renderer's joins (D-350) serve it.

### D-352 Workshops of a kind together, of other kinds a tile apart

- **Date:** 2026-12-13
- **Decision:** The weighing architect lays out a workshop's bay also
  in line with each workshop on its level, along its row or its column:
  beside one of a kind wanted, three tiles from its middle, bay to bay;
  a tile from one of another kind, four. A bay is worth `kin_bay` (2,000
  ticks of work) more for each built workshop of its own kind whose bay
  is a tile from it at most, and `crowd_bay` (2,000) less for each of
  another kind whose bay it touches. A layout's anchors each have their
  own nearest places: a place is passed over for the next anchor only
  once a layout was drawn at it, not once looked at, which had left every
  anchor after the first none.
- **Why:** The owner: different kinds of workshops apart a little,
  similar ones in clusters. Bays are walked through (D-292): another
  kind's traffic walks through a bay's work, while a like one's hands
  and loads are shared. In line, they make rows and columns: some order.
- **Consequence:** `plan::architect::tests::a_workshop_goes_beside_its_own_kind_and_a_tile_from_another`
  (A/B: each term). The bedrooms' later anchors, the miners' face and
  the stairs' feet, now find places of their own.

### D-353 A room leans on the walls beside it

- **Date:** 2026-12-13
- **Decision:** A wall built or marked is ground of its own to the
  architect's layouts, `wall`, on which the tile `standing` keeps it: a
  room's wall, a door's side or its margin may be it, so that a room
  laid out beside a wall shares it, marking no wall there. Bedrooms are
  laid out by the doors of the rooms there are too.
- **Why:** The owner: order, aligned rooms. A wall was a thing taken,
  which no room's wall could stand on: every room walled itself apart,
  a gap between. Shared, a wall costs nothing, so rooms in a row, side by
  side, are the cheapest.
- **Consequence:** `plan::architect::tests::a_bedroom_beside_a_wall_shares_it`
  (A/B).

### D-354 The building budget counts the wages the treasury pays out

- **Date:** 2026-12-13
- **Decision:** The work the architect may mark (D-334) is the voted
  share of what the treasury handles over the plan's horizon: the gold
  in the coffer and the wages it pays out, the sum of the last payday's
  each payday of the horizon (`plan::allowance`), at the work a coin
  pays for.
- **Why:** In iteration 108's run the colony stopped at 15 workshops by
  the 54,000th tick: the coffer held 6 coins, its dwarves carried 53. The
  coins circulate, paid out as wages and paid back for food, drink, tax
  and rent; a budget of the coins lying in the coffer at one moment was
  near nothing, though the treasury pays out many times that a term.
- **Consequence:** `plan::tests::the_budget_is_a_share_of_the_gold_held_and_the_wages_paid_out`.

### D-355 The architect leans to rooms in line

- **Date:** 2026-12-13
- **Decision:** A bedroom the architect lays out is worth `order` (500
  ticks of work) more for each edge of its floor in line with a room's
  a wall from it: beside it, its top or its bottom row the other's;
  above or below it, its first or its last column. Layouts carry the
  middle their pattern was laid about (`placed`), and a pattern knows the
  box round its inside (`Pattern::inside_box`); the survey, the rooms
  there are.
- **Why:** The owner: lean to an even, aligned layout, some order. Unlike
  sharing a wall (D-353) it is a taste of the architect's, no saving of
  work, and so a lean: half a coin against a room's home.
- **Consequence:** `plan::architect::tests::a_rooms_edges_in_line_with_the_room_beside_it_are_counted` (renamed by D-362).
  Iteration 110 looked first at the lowest mood of iteration 109's run,
  a keeper's, 343: a hand cut by its pick, half fed and rested; nothing
  amiss.

### D-356 A bedroom's options include places in line with each room

- **Date:** 2026-12-13
- **Decision:** Bedrooms are laid out also by four places round each
  room there is, past a wall from its floor, east, west, south and
  north, at the middle of its side: so that a room in line with it is
  among the options the order lean (D-355) weighs.
- **Why:** Iteration 110's lean changed no choice: the places drawn were
  the cheapest few round the anchors, none in line with a room.
- **Consequence:** `plan::architect::tests::the_next_room_is_dug_in_line_with_the_room_beside_it`
  (A/B: the lean; in its small hall the place in line is among the
  nearest even so).

### D-357 The places a layout fits are worked out once a level

- **Date:** 2026-12-13
- **Decision:** In laying out a pattern, every place on a level that it
  fits, its cells and the least its tiles could cost, is worked out once
  for all the anchors on that level, and ordered for each anchor, the
  cheapest first, then the nearest: as before, without working each
  place out again for every anchor.
- **Why:** Since D-352 every anchor looks at every place, and the
  bedrooms have six patterns and an anchor for each door and four round
  each room. The plan took a fifth of the colony's time early in a run.
- **Consequence:** The same choices: iteration 114's run scored line
  for line as 111's. The plan's time from the 27,000th tick of that run
  7.9 seconds in 3,600 ticks to 7.1; the whole run 709 seconds beside
  the check, 991 before.

### D-358 What layouts see of a level is worked out once a draft

- **Date:** 2026-12-13
- **Decision:** A level as layouts see it (its grounds, and what the
  colony reaches there, a flood) is kept on the survey for all the
  patterns laid out in one draft; the tiles each ground takes are a
  table worked out once; a pattern's letters, once a layout's search.
- **Why:** Timed inside a draft at the 27,000th tick (iteration 115):
  of a draft's 0.63 seconds, the bedrooms took 0.56, and of those 0.41
  went on working out every place on every level the 92 anchors are on,
  for each of six patterns, each pattern working out every level again.
- **Consequence:** The same choices. From that tick the plan took 4.0
  seconds of 3,600 ticks, 7.1 before; the colony played 371 ticks a
  second, 282 before.

### D-359 The flood round a footprint stops once all is found

- **Date:** 2026-12-13
- **Decision:** Whether the floor round a footprint stays joined
  (D-192) is flooded from one side of it only till every side, and a
  side of every solid thing beside it, is reached, not over all the
  floor joined to it.
- **Why:** It is asked of every layout the architect draws, and flooded
  the whole level each time: 0.14 seconds of a draft at the 27,000th
  tick (iteration 115).
- **Consequence:** The same answers. From that tick the plan took 3.2
  seconds of 3,600 ticks, 4.0 before; the colony played 401 ticks a
  second, 371 before.

### D-361 A workshop nobody asks for, on what it would make of the stock

- **Date:** 2026-12-13
- **Decision:** Where no dwarf asks for a workshop's work (D-144, D-178),
  the architect weighs it by an educated guess from the colony's books:
  what it would add of the colony's own stock lying unused, nobody's,
  the recipe there that adds the most, each making worth what it yields
  less what it takes, by the kinds' worth, as many times as the stock
  allows (`plan::stock_worth`). A workshop asked for weighs by its asks
  alone, as before.
- **Why:** The owner: build workshops nobody asks for, but on educated
  guesses or conclusions from the colony's facts, not without reason.
  The ladder built the first missing for breadth; the architect built
  none (46 kinds made to the ladder's 82).
- **Consequence:** `plan::tests::a_workshop_nobody_asks_for_is_worth_what_it_would_make_of_the_stock`.
  The plan reads `Worth`.

### D-362 The order lean, a share of a room's worth

- **Date:** 2026-12-13
- **Decision:** A bedroom is worth `order` (250) thousandths of its
  worth more for each edge of its floor in line with a room's a wall
  from it (D-355), not half a coin's work: two edges in line, half again.
- **Why:** The owner asked for the lean stronger: half a coin tipped no
  choice, as the architect weighs gain by price, and the cheapest
  options' prices differ by twice.
- **Consequence:** `plan::architect::tests::a_rooms_edges_in_line_with_the_room_beside_it_are_counted`
  and `the_next_room_is_dug_in_line_with_the_room_beside_it`.

### D-363 An ore vein is dug out as a chamber, by a straight passage

- **Date:** 2026-12-13
- **Decision:** The weighing architect's way to ore is a chamber: the
  vein nearest the floor reached, all of it, with every tile of rock
  beside it that has three sides in it or two opposite, a notch or a
  sliver, dug too till none is left, so that its outline is even; and a
  passage to it two wide, straight or with one turn, from the floor and
  the chamber's tile nearest each other, its second row south of a run
  across and east of one down. Where no straight way runs through rock
  alone, the shortest way, one wide, as before. The ladder digs as
  before.
- **Why:** The owner: the levels looked like mazes, tunnels one wide to
  each vein, staircase-shaped, thin walls of rock left between; veins
  should become chambers reached from hallways, the layout something to
  admire. Not all rock need be dug.
- **Consequence:** `plan::architect::tests::a_vein_is_dug_out_as_a_chamber_reached_by_a_straight_passage`
  (A/B: the outline) and `with_no_straight_way_a_vein_is_reached_the_shortest_way`.
  Main halls from the stairs, and prospecting, are the next steps.

### D-364 A sliver between a chamber and the floor is dug with it

- **Date:** 2026-12-13
- **Decision:** In evening a chamber's outline (D-363), a tile of rock
  between it and floor the colony reaches, opposite sides, is dug with
  it, as one between two of its own tiles is.
- **Why:** The ore lies in thin veins across a level; dug each as its
  own chamber, they left a row of rock between each and the last,
  stripes, a maze still (iteration 119's level 1).
- **Consequence:** `plan::architect::tests::a_vein_a_sliver_from_the_floor_opens_onto_it`
  (A/B). Veins side by side open into one hall.

### D-365 Rock not seen is reached by a main hall, three wide

- **Date:** 2026-12-13
- **Decision:** With no vein to dig out (D-363), the weighing architect
  reaches rock not yet seen by a main hall: straight, three wide, from
  floor the colony reaches and knows, till its middle row comes to a
  tile not seen, through rock not marked alone, and two rows of rock
  kept from any floor along its sides past its first two tiles. Of all
  such, the shortest, then the one starting nearest a stair. A tunnel
  one wide to the nearest tile not seen (D-293) only where no hall
  runs.
- **Why:** The owner: levels like mazes; main halls three wide from
  the stairs. A tunnel one wide to the nearest tile not seen sees a row
  or two either side, and the next runs beside it: stripes, iteration
  120's level 1.
- **Consequence:** `plan::architect::tests::rock_not_seen_is_reached_by_a_main_hall_three_wide`.
  A hall's end is floor, and the next shortest hall goes on from it:
  halls run on straight.

### D-367 A wall laid on rock is the rock, left standing

- **Date:** 2026-12-13
- **Decision:** Where the architect's layout puts a wall of stone on rock
  (D-333), it marks nothing there: the rock is the wall.
- **Why:** A wall marked on rock was never dug, as only open tiles were,
  and no mason builds on rock: it waited for ever, counted as work
  promised (iteration 122's frozen colony, four on level 1). Tried
  first: dig the rock under it. That opened a room's ring before its
  walls stood: in iteration 124's run the dwarves walked into the pocket
  dug, a wall went up at its mouth, and all six died of thirst there.
- **Consequence:** `plan::architect::tests::a_wall_laid_on_rock_is_the_rock_left_standing`
  (A/B). A wall of stone stands only on floor; a room dug in rock has
  the rock for walls. `scenes::room::short_of_rooms_the_architect_plans_a_bedroom_and_it_is_dug_its_door_and_bed_built`
  asks a room of two by two, the smallest bedroom (D-347).

### D-368 Digging into rock not seen is worth the ore it would likely find

- **Date:** 2026-12-13
- **Decision:** A hall or tunnel into rock not yet seen (D-293, D-365)
  is worth the ore it would likely uncover, the tiles not seen beside
  it times the share of ore in the rock seen on its level, at what a
  tile of ore is worth; and, while the colony wants blocks, short of
  rooms or with none to spare, the stone it digs. No longer a tile of
  ore's worth whatever it finds.
- **Why:** The owner: not all rock need be dug; rock left unseen about a
  level is well; the dwarves do not mean to clear the fog. At a tile of
  ore's worth against thirty ticks a tile dug, seeing more always paid:
  iteration 121's level 1 was dug out nearly whole. Tried in iteration
  122, the colony froze; the walls marked on rock that froze it are now
  the rock (D-367).
- **Consequence:** `plan::architect::tests::a_hall_into_rock_not_seen_is_worth_the_ore_it_would_likely_find`.
  Iteration 124's run dug 362 tiles, not 967: rock stands about each
  level.

### D-369 Nothing built twice where it stands; a door counted once

- **Date:** 2026-12-13
- **Decision:** `craft` builds no wall, door or bed where one already
  stands. The plan counts the doors begun each once by its tile, and
  none on a tile where a room's door stands.
- **Why:** Iteration 124's run ended with three doors on one tile of
  level 1, and before it iteration 116's with three tiles of two doors
  and two rooms of two beds (iteration 117). Each door begun counted as
  a room, so a door built twice could leave a dwarf without a home.
  How they came to be built twice was not reproduced: neither one mason
  with the mark lingering, nor two masons, built a second (iterations
  117 and 125). The guards hold whatever the way.
- **Consequence:** No test shows either (both scenes passed without
  them). The homeless at iteration 124's end were newcomers: at the
  162,000th tick, 7 grown and 7 rooms.

### D-370 A passage walked most is widened, a row at a time

- **Date:** 2026-12-13
- **Decision:** The weighing architect may widen a passage one wide:
  of the floor walked (the maps' steps, D-245) with rock on both sides
  across the way, the run with the most steps, by a row of the rock
  along one side, the side with rock beyond it, so that no sliver is
  left; worth `widen` (2) ticks of work a step on the run. A run widened
  and walked again is widened again.
- **Why:** The owner: hallways grown by use, big and small, not halls
  scripted at each stair; the architect to weigh its inputs, when and
  what to plan. Walking is not slowed in a narrow way, so the worth is
  the architect's taste, weighed by the traffic, as its lean to order
  (D-362).
- **Consequence:** `plan::architect::tests::a_passage_walked_most_is_widened_by_a_row_of_rock`.

### D-371 What `work` and `reach` are worked out of, kept between ticks

- **Date:** 2026-12-13
- **Decision:** `think` and `tasks` keep their shared `work` (the
  recipes worth working, D-137) and `reach` (the levels reached and the
  regions beside rock, D-126) from tick to tick, for each world, with a
  hash of what each is worked out of: for `work`, the stacks and links,
  owners, roles, workshops, marks, plan, trees and containers, the
  things in use and being made, the dwarves and who lives, the things
  lying loose, what is asked for aloud, the beds, the chests, the coffer
  and the till; for `reach`, the rock, ore, air and solid things, the
  stairs and the rock marked. While the hash is last tick's, last tick's
  is used. One pass over the stacks counts both what there is and what
  is not in use.
- **Why:** The owner asked for the colony to run faster. Timed, `think`
  and `tasks` each spent about three seconds of 3,600 ticks working out
  pieces shared by both, `work` the dearest; the stacks change on one
  tick in twenty or thirty, the links on one in ten.
- **Consequence:** Replays score line for line as before. From the
  162,000th tick of iteration 127's run: 529 ticks a second, 502 before;
  a whole run 424 seconds, 453 before. A thread pool would not help:
  the colony plays as fast on 8 cores as on 24.

### D-372 Each dwarf looks only at the things to take apart it could want

- **Date:** 2026-12-13
- **Decision:** `work` keeps, of the recipes taking apart what the
  colony has spare, those giving a kind its work wants, and those giving
  each kind; each dwarf looks at those and the ones giving what it wants
  for itself, not at all of them, with the same checks, in the same
  order.
- **Why:** Timed per dwarf, looking through every spare thing to take
  apart was a quarter of a dwarf's turn.
- **Consequence:** The same choices. 537 ticks a second from the
  162,000th tick; a whole run 420 seconds.

### D-373 A bubble shows the thing said of

- **Date:** 2026-12-13
- **Decision:** A bubble of news, an offer or a want shows the thing it
  is of: the thing's own picture, by its stack's kind, or the kind
  wanted, by its number, in an empty bubble, with a badge in the corner
  of what is said of it: "!" news, a coin an offer, "?" a want. Talk of
  no thing keeps its bubble as before. A tile rule may read its field
  through an entity field of its component, in the entity that names
  (`through`, in `render-wgpu`); `tileset.py` composes `bubble-{thing}`
  of the empty bubble and the thing's picture, half size if it fills
  more than half a tile, for every such name the appearance has, and
  `worlds.py` lists one for each kind.
- **Why:** The owner: speech bubbles showing the item talked of, wanted
  or offered, as the Sims did. What was said of was known (`about`), and
  drawn as a mark of the topic only.
- **Consequence:** `scene::tests::a_rule_through_another_entity_draws_by_that_ones_field`.
  The things' bubbles, one composed for each kind, filled the atlas past
  what WebGL 2 promises; since D-375 a thing's own picture is fitted
  into an empty bubble instead.

### D-374 A bubble follows its speaker, a sign over it; gossip and help shown

- **Date:** 2026-12-13
- **Decision:** Every bubble is drawn just above its speaker's head as it
  walks, not where it was said: drawn, not moved, so who hears what is
  as before. What is said of it is a sign over the bubble, stacked as
  signs on a post, larger than a badge would be: "!" news, "?" a want, a
  coin an offer, a red heart warm gossip, a grey cloud cold. Gossip
  shows the dwarf gossiped of, as it looks at its task; a cry for help
  what the one crying lacks by its task: a waterskin drinking, a meal
  eating, a bed sleeping, else the bubble of help. Talk for its own sake
  keeps its bubble. A tile rule may be drawn where another entity is,
  thirty-seconds of a tile above it, between rows as need be (`follow`),
  only for some values of a field of its own (`only`), and read a value
  by its sign (`sign`), in `render-wgpu`; `worlds.py` lists the bubbles
  by task.
- **Why:** The owner: bubbles following the speaker, close over its
  head; the sign apart from the thing, above it, larger, room for other
  signs; and gossip and help shown as offers and wants are (D-373). A
  bubble left where it was said while its speaker walked on read as said
  by nobody, and a row above it left a gap over the head.
- **Consequence:** `scene::tests::a_rule_follows_another_entity_and_draws_only_for_some_values_by_sign`.
  The bubble is lifted 23 thirty-seconds, its sign 54.

### D-375 A sign of the price; what is said, the newest, fitted in its bubble

- **Date:** 2026-12-13
- **Decision:** An offer's sign is a small stack of coins with the price
  asked beside it, in small digits outlined in ink, to 30 (more shows
  30); a want's, the stack with a small "?"; `tileset.py` composes
  `sign-coin-{n}` and `sign-coin-q` of the coins and a font three pixels
  by five. Of all a speaker has said that lingers, only the latest is
  drawn (`follow`'s `newest`, by `said`). A thing in its bubble is the
  thing's own picture fitted into it (`fit`: the most size, and the
  box's middle, in thirty-seconds of a tile), small pictures as they
  are, large ones smaller: a sprite has a `scale`, in its instance and
  `sprites.wgsl`, and a tileset says where each tile's picture is in its
  square (`bounds`), written by `tileset.py` for art.
- **Why:** The owner: a coin smaller, a stack of coins, with the amount
  offered, and the want a coin and a question mark. Following its
  speaker (D-374), what a dwarf said last and what it says now stood on
  one another, a "!" over a coin. A bubble composed for each kind (D-373)
  took a cell of the atlas each, 500 of them, past the 2,048 WebGL 2
  promises once the prices came.
- **Consequence:** `scene::tests::of_what_is_said_over_one_only_the_newest_is_drawn_fitted_into_its_box`.
  The atlas 1,574 cells, from 2,063; a kind added takes none for its
  bubble.

### D-376 Each recipe watched made, from the wiki; a thing asked for made first

- **Date:** 2026-12-13
- **Decision:** A scene test plays each of the colony's recipes, but the
  ways apart and the mending, in a scene of its own (`scenes/recipe.ron`,
  `catalogue: "all"`): the recipe's workshop, its makings in the
  workshop's store, a dwarf of its trade beside it, and what it makes
  wanted aloud for ten coins; the test passes once the thing is made. Its
  plays, recorded with `SCENE_RECORD`, are one a recipe in the recipes'
  order, and the wiki links each recipe's row, on the pages of its
  workshop, its role and the kinds it takes and makes, to its play
  ("watch it made"); the scenes page lists the first three plays of a
  test of more than twenty. Two changes to what a dwarf makes came of
  it. A craft's worth is what the trader pays for the thing or the most
  bid for it aloud, whichever is more: `wanted_aloud` keeps the most bid
  heard for each kind. And a thing kept by its maker that is asked for
  aloud is worth making, decor too.
- **Why:** The owner asked for the recipes' test scenes to be played from
  the wiki. The first run of the test found 39 recipes never made when
  asked for. Of two recipes at a bench with makings in common, a dwarf
  made the one the trader paid more for, so a glazier asked for a vial
  made bottles, a cook asked for dried caps made roasts. And an
  instrument, decor kept by its maker with no most to lie about, was made
  only for its maker's own pastime. The asker's bid was said aloud
  (D-139) but never weighed.
- **Consequence:** `scenes::recipes::every_recipe_is_made_by_a_dwarf_of_its_trade`,
  all 457 recipes in under a minute, and without either change 39 or 7
  unmade; `wiki::tests::each_recipe_links_to_its_play_watched_made`. A
  dwarf asked for its joiner's mallet makes it first, and works faster
  with it (`a_dwarf_turning_to_another_recipe_at_its_bench_makes_that_one`
  counts the pegs gone into chairs). A recipe's play is found by its
  place in `recipes.ron`: a recipe added or moved moves the plays after
  it, as the recordings are made anew by `cargo xtask pages`.

### D-377 What follows a speaker kept between ticks where it stands

- **Date:** 2026-12-14
- **Decision:** The point the renderer keeps of each entity drawn, to move
  its sprites from at the next tick, is where it stands, not lifted; each
  rule following another entity lifts both ends of its move by its own
  `up`.
- **Why:** The owner: the bubbles jittered up and down over the dwarves. A
  bubble, its sign and its thing are rules drawn over one entity, each
  lifted its own way (D-374, D-375), and the point kept was the last
  one's: each tick the others moved from its height to theirs.
- **Consequence:** `scene::tests::what_follows_a_speaker_at_two_heights_moves_with_it_steadily`.
  A camera following an entity looks at where it stands, as before for
  all but what follows.

### D-378 Recipes watched fetched from a stockpile, paused when made; what is asked for kept for it

- **Date:** 2026-12-14
- **Decision:** In each recipe's demonstration (D-376) the makings lie
  on a stockpile, a tile of it each kind, four tiles east of the
  workshop's bay, the dwarf beside it; a thing worn or a bed goes in the
  store, as on a stockpile it would be worn or slept in. The scene is
  walled round and its plan active, so its one dwarf opens no way down
  and has no rock to mine before it fetches. The web app pauses a
  recorded scene at the tick its test stopped, the thing made
  (`Session::halt_at`); the pause toggled, it plays on. Four changes to
  the colony came of it:
  - **Off a stockpile.** What lies on a stockpile, of what a thing asked
    for aloud is made of and its workshop's store holds too few, is a
    load to haul there. Before, nothing set on a stockpile was ever
    taken off it.
  - **Kept for what is asked.** At the workshop of a thing asked for,
    nothing else is made, not itself asked for, of what the store holds
    toward it while it would leave too few (`choice::spends_asked`),
    but what that thing takes while there are too few of it
    (`choice::short_of`); a dwarf's own wants likewise. Coins are minted
    of nothing such a thing takes, as before (D-189).
  - **Work begun is seen through.** A kept thing a dwarf worked at
    since before last tick stays worth its work until it is done.
- **Why:** The owner asked for more walking in the demonstrations,
  from a stockpile a few tiles off to the workshop, and for a
  demonstration to stop when its thing is made. With the makings on a
  stockpile 439 of 457 recipes were never made: stockpiles were never
  emptied, the lone dwarf mined first, a load brought in part was made
  into something else (bottles of the clear glass for smoky glass, a
  bust of the marble for a pillar), and a harp 520 ticks in the making
  was dropped when its asking lapsed, after 600.
- **Consequence:** `scenes::recipes::every_recipe_is_made_by_a_dwarf_of_its_trade`,
  all 457 in two minutes; `choice::tests` for the two checks;
  `shell::halts_once_at_the_tick_asked_then_plays_on`. A chest begun as
  the colony's second for sale was done is finished, one more than
  before (`chests_are_made_while_the_colony_has_few_to_sell_however_many_are_owned`).

### D-379 A dwarf of any trade with no pick asks for one first

- **Date:** 2026-12-14
- **Decision:** A dwarf with no pick, whatever its trade, asks aloud for
  a pick, or what makes one, before a pastime or another tool (D-295,
  D-345); before, only a miner did.
- **Why:** In iteration 131's run Brakk, a carpenter and miller, wore
  through both its stone picks mining deep, from the 120,000th tick.
  Every dwarf mines first (D-150) and misses a pick it lost (D-262), but
  not being a miner, worn down, it asked for playing cards first; its
  mood fell to -339 by the 144,000th tick, the run's worst. A hold-back
  of makings (D-378) was suspected first: played on without it, the run
  went another way, and with picks spared from it, the same way.
- **Consequence:** `scenes::leisure::a_worn_down_dwarf_of_any_trade_with_no_pick_asks_for_one_first`
  (A/B: the miner's role).

### D-380 What the rock leaves counts as had in the steps to a thing

- **Date:** 2026-12-14
- **Decision:** How many makings away a kind is (D-180) counts what the
  colony's rock leaves, its strata's stones, ores and gems, and plain
  stone, ore and rough gems, as had, however many lie about now.
- **Why:** In iteration 132's run Brakk, its picks worn through, asked
  for a copper pick from the 189,000th tick on, two makings away of the
  copper ore lying in stock, though no one made it. A stone pick was
  out of reach: the plain stone was all squared into blocks, and stone
  counted only once dug, though every dwarf digs it. Its two hafts lay
  ready.
- **Consequence:** `scenes::leisure::a_dwarf_with_no_pick_asks_for_one_of_stone_it_could_dig_with_no_stone_lying`
  (A/B: the rock's yield left out).

### D-381 A pick gone from where its owner last saw it counts for none

- **Date:** 2026-12-14
- **Decision:** The pick a dwarf digs with, for what it asks for and
  makes, is none while its memory of it is gone (not where it last saw
  it), as one soon worn through is (D-142): it asks for another, of
  stone if it can make one (D-379, D-380), while it still searches.
- **Why:** In iteration 133's run Torgun, a miner, searched for its pick
  round where it last saw it, on the seventeenth level, from the
  138,000th tick, while another held it on the surface. Counting the
  pick it remembered, it asked for an iron chisel, and missed its pick
  every tick (D-262): mood -639 at the 153,000th, the run's worst.
- **Consequence:** `scenes::leisure::a_dwarf_whose_pick_is_gone_asks_for_another`.

### D-382 A spare pick is put away, the pick in hand stowed to free the hands

- **Date:** 2026-12-14
- **Decision:** A pick a dwarf carries besides the one it digs with,
  while it carries that one and it is not soon worn through, is a
  keepsake, put away in its chest (D-167). At its chest, the storing
  habit puts the pick in hand onto its belt or into its pack, as tending
  the stall does (D-138), before it sets down whatever else it holds.
- **Why:** The owner chose (2026-12-14) that a spare pick be put away.
  In iteration 134's run thefts rose to 55, mostly of stone picks:
  owners held two or three, the spares lying loose by the mines, taken
  by those with none. Storing a spare of two hands, a dwarf set its own
  pick down to free its hands; mining then took it up, storing set it
  down again, and it walked off to haul, its pick left lying.
- **Consequence:** `scenes::chest::a_dwarf_puts_a_spare_pick_away_and_keeps_the_one_it_digs_with`
  (A/B: the spare as keepsake; the pick stowed).

### D-383 (not taken) A dwarf wants company as much as it is lonely

- **Date:** 2026-12-14
- **Decision:** Not taken: the urge for company stays loneliness
  squared.
- **Why:** Loneliness past the `hard` setting is a hardship from four
  tenths lonely (D-92), while the squared urge beats mining only near
  none of a dwarf's company left: in iteration 136's run Brakk mined
  alone at a third of its company, its mood down to 47. A linear urge
  (`lonely_empty * social_urge / 1000`) was tried: the dwarves talked
  more and dug less, 278 tiles to the 412 before, the deepest level 5,
  and two, Helvi and Masa, shut in together on the fifth level, talked
  on and starved by the 99,000th tick. Two variants of D-378 played
  whole were worse too: the hold-back off, lowest on average 679 (701);
  work begun not seen through, 551.
- **Consequence:** The gap between the hardship and the urge stands; a
  smaller step, or the hardship's own threshold, is left open.

### D-384 Where a stair comes up or down no layout builds

- **Date:** 2026-12-14
- **Decision:** A tile straight above or below a stair is, to the
  architect's layouts, floor walked on and not theirs (D-332, D-353):
  no wall, door or place of a room is laid there.
- **Why:** In iteration 137's run Helvi and Masa, on the fifth level,
  were shut in a room whose walls stood where the two stairs from the
  fourth came down: "on the way" to eat and to mine for 27,000 ticks,
  they starved. A layout saw a stair's foot as free floor.
- **Consequence:** `plan::architect::tests::where_a_stair_comes_up_or_down_no_layout_builds`
  (A/B: the stair below).

### D-385 A dwarf shut in from water has its way out marked, rock dug and walls taken apart

- **Date:** 2026-12-14
- **Decision:** Before all else, the plan looks at where each living
  dwarf stands: one that cannot walk on its level to water or to a
  stair is shut in, and the plan marks the cheapest way out to the
  nearest of them, a step on floor one, rock the ticks to dig it, a
  wall built the work to take it apart: its rock to dig, its walls to
  take apart (D-335), what is not marked so yet. The dwarves dig and
  take apart as for any mark, the one shut in first, mining coming first
  to it (D-150).
- **Why:** The owner: dwarves walled in, with no food or drink, should
  dig or take apart what is built to reach what they need, before they
  die. In iteration 137's run two dwarves walled in on the fifth level
  starved (D-384 keeps a stair's foot from being walled; a dwarf may
  still be shut in otherwise).
- **Consequence:** `plan::architect::tests::a_dwarf_shut_in_from_water_has_its_way_out_marked`;
  `scenes::room::a_dwarf_walled_in_from_water_breaks_out` (A/B: no way
  out marked), in a new scene, `shut-in`.

### D-386 A dwarf shut in from water puts down what weighs it, but its pick

- **Date:** 2026-12-14
- **Decision:** A dwarf shut in on its level from water and the stairs
  (a sense, `shut_in`) is burdened while it carries what it would put
  down (D-226): it puts it down, a stack at a time, to last the longer
  as it breaks out (D-385). Its pick it keeps, put on its belt or in its
  pack while its hands are busy, as its waterskin, food, coins and keys.
  What it has taken out to put down counts as carried: before, it stood
  holding it.
- **Why:** The owner: dwarves walled in should drop all that weighs them
  down to last the longer, and keep their pick, to dig the faster.
- **Consequence:** `scenes::room::a_dwarf_shut_in_from_water_puts_down_what_weighs_it_and_keeps_its_pick`
  (A/B: the sense in `burdened`; what it holds uncounted).

### D-387 No unwinding with nothing to unwind

- **Date:** 2026-12-14
- **Decision:** A dwarf passes the time, plays a game or admires only
  while it is less than wholly unwound (`bored_empty > 0`).
- **Why:** In the run that scored D-385 and D-386, four friends on the
  thirteenth level, wholly unwound, played cards on from the 180,000th
  tick: a game's joy and warmth scored 150 at no boredom, more than the
  long climb to food up thirteen levels, and three starved by the
  207,000th. The plan's way out found nothing to open: they had water
  and the stairs.
- **Consequence:** `tests::a_dwarf_wholly_unwound_would_play_no_game`
  (A/B: the game's gate).

### D-388 (not taken) The climb to food or drink weighs the less the emptier a dwarf is

- **Date:** 2026-12-14
- **Decision:** Not taken: the climb to food or drink weighs whole.
- **Why:** With D-387, the run still lost two on the thirteenth level,
  its pool dry: drinking at the pools above scored 32, the climb nearly
  all the thirst there was, and they talked on (rule 7, -4, held by its
  inertia) until they died. Weighing the climb at half wholly empty
  (`climb * (2000 - thirst_empty) / 2000`, and for hunger) lost all
  seven by the 72,000th tick: four on the first level chose a well on
  their level they could not walk to, "drinking (on the way)" to rock at
  (16, 13), for 5,000 ticks, and died of thirst. Two faults to mend
  first: a well offered as reachable that is not, and a dwarf that
  dies holding to talk when it could drink.
- **Consequence:** None.

### D-389 (not taken) What a dwarf is doing counts more only while it is worth anything

- **Date:** 2026-12-14
- **Decision:** Not taken: `inertia` counts whatever the score.
- **Why:** Two died talking on at no water, the talk at -4 held by its
  inertia over a drink at 32. Added only while a choice scored above
  nothing, the run fared far worse: mean mood 491, lowest on average
  -57, two dead (`r142`).
- **Consequence:** None.

### D-390 The colony's tuning is data: no setting has a default in code

- **Date:** 2026-12-14
- **Decision:** Every weight, rate, threshold and odds a colony system
  reads comes from the composition: a composition's `settings` files,
  given to every system, `data/tuning.ron` for the colony, and each
  system's own settings over them. Code reads a setting with
  `tuning::tuned`, which has no default: a setting the composition does
  not give stops the system that reads it, with `UNTUNED` (2). The
  constants that were defaults are gone; what was written twice (`hard`,
  `thirst`, `width` in three systems) is written once. Unit tests read
  the same files (`tuning::given`). Identifiers (tasks, marks, tiles),
  units (hundredths, thousandths, kilograms) and sentinels stay named
  constants. The viewer's `set KEY VALUE` changes a setting on a colony
  at play, in the composition or the tuning, without a rebuild.
- **Why:** The owner: no magic numbers in code; every constant and
  weight injected and configurable, so that tweaks are tried without
  recompiling, many side by side.
- **Consequence:** `settings_files_are_given_to_every_system_under_its_own_config`
  (composition); `tuning::given::tests`. Behaviour unchanged: the same
  colony, score for score, from three snapshots and from tick 0. Values
  the code used as defaults that the composition never gave are written
  in it now: the plan's economy, the roles', the grove's growth, `feel`'s
  `beauty`, `tasks`' eagerness and the trader's `glut` and `purse`.
  The plan's look is two settings, `look_every` for the ladder and
  `look_slowly` for the weighing architect. Helpers deep in a system
  take what they weigh by as arguments (`rock_of`'s patches, `crowded`'s
  spacing, `learned`'s memory, `Places::fields`' climb, which it keeps
  its fields by too, the plan's `Economy`, `prices::Valuing`, `Worn`'s
  thresholds, `arrive::Standing`). The weights written inline in
  formulas are settings too: thresholds in hundredths (`ripe_at`,
  `fit_to_mine`, `worn_at`, `weak_below`) and counts (`fell_at_once`,
  `loads_weighed`). The minds' rules read their weights by name, each a
  setting in the vocabulary and the tuning (`liked_food_share`,
  `snack_parts`, `mood_sway`), written as `fed * snack_parts < fed_most`
  where it was `fed * 4 < fed_most` so that each rule compiles to as many
  operations as before: the minds' operations are entities, and one
  more would move every later slot and with it the slot-keyed random
  draws. `tasks` fills its minds' settings by their vocabulary names.
  What numbers stay: identifiers (tasks, marks, tiles, body parts, the
  stages of a tree), units and scales (hundredths, thousandths, a
  kilogram, a mood's bounds), sentinels, random streams' salts, the
  places of words in a component, halves that find a middle, and how
  work is shared among cores. `cargo xtask check-numbers`, a step of
  `check`, keeps it so: a constant of a whole number written out in the
  colony's code, outside its tests, says why it is no setting on a line
  `/// Not tuning: …`, and a mind's expression writes out only 0, 1,
  1000 and 1000000.

### D-391 The full check runs coverage beside the rest; a quick check between

- **Date:** 2026-12-14
- **Decision:** `xtask check` runs coverage, which builds in its own
  target folder, beside clippy, the slow tests and the web build, and
  says how each step went and how long it took (`[check] PASS clippy
  (1s)`). `xtask check --quick` runs all but coverage, the slow tests
  and the web build. The test playing every recipe (D-376) is a slow
  test, run in the check's slow step and recorded by `xtask pages`, out
  of the everyday tests and coverage; the wiki finds a scene test past
  its other attributes.
- **Why:** The owner: the check took some fifteen minutes; iterations
  need to be fast.
- **Consequence:** The full check takes about eight and a half minutes
  (509 seconds), the quick one about two (126). A test for what only
  the recipes' test covered, an owned making on the stockpile
  (`scenes::recipes::a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`),
  which watches every tick of 300 beside a control not owned (A/B: owned
  things taken off the stockpile, it is hauled in).

### D-392 A store's food is paid for from the account, as it is charged to it

- **Date:** 2026-12-14
- **Decision:** A dwarf eats or drinks from a workshop's store, or a
  supply's, when the coins it carries and what its account holds in its
  favour together pay the price: `coins + credit >= price`, the new sense
  `credit` the account's balance when above none. The food is charged to
  the account as before (D-318); a dwarf in debt pays only with coins in
  hand, and the account is never run into debt by eating. A well's water
  still asks for coins in hand: its price goes into the well's box.
- **Why:** In `r140` two dwarves on the thirteenth level starved beside a
  supply's dish: their wages stood to their credit (Bjarki 4, Brakk 2),
  but the treasurer, who carries wages as coins, seldom climbed down to
  pay them, and "eat from a store" asked for coins in hand, so the dish
  was never weighed. The owner's rule is that food is charged to the
  account and that a dwarf who cannot pay goes to nature or steals; one
  whose account holds the price can pay.
- **Consequence:** `scenes::needs::a_hungry_dwarf_eats_a_roast_from_the_hearths_store_and_keeps_its_coins`,
  case D (no coins, the account at 5: it eats; A/B: with coins only, it
  leaves the roast).

### D-393 A dwarf works with a pick that lasts before one worn out

- **Date:** 2026-12-15
- **Decision:** Of the picks a dwarf has, it counts as its own first one
  not known gone, then one not worn out (worn past `spent_at`, D-142),
  then the fastest, then the one it works with already. Before, a worn
  out pick ranked by its speed like any other, and `best`, which counts a
  worn out pick for none (D-381), made the dwarf pickless though it
  carried others.
- **Why:** In `n1` Masa, his own pick worn to 651 of 700, carried five
  stone-picks and counted none: he valued every pick for the whole of its
  speed, bought each one offered and bid for more, while Helvi, a weaver
  with truly none, found none for sale and took Ragna's again and again.
  Thefts rose from 28 to 62 between the 135,000th tick and the 171,000th.
- **Consequence:** `scenes::leisure::a_dwarf_works_with_a_pick_that_lasts_before_one_worn_out`
  (A/B: ranked by speed alone, it counts none and asks for what makes a
  pick). From the 135,000th tick of `n1`: 48 thefts at two hours, not 65.

### D-394 A thief convicted gives the thing back and pays the fine

- **Date:** 2026-12-15
- **Decision:** The judge's ruling on a theft (D-170) changes: the thief
  pays the colony the fine, its voted share of the thing's worth, and
  gives the thing back. The thing stays its owner's; the thief sets it
  down where it stands, by the habit "giving back", which holds while
  the sense `giving_back` does: a thing it carries that a tried crime
  names. The crime, tried, is kept with `seen` none until the thing is out
  of the thief's hands and pack, or gone. A thief weighs a theft by its
  gain as likely as it is not to be caught, against the fine as likely as
  it is: one sure to be seen is never worth it.
- **Why:** The owner chose it (2026-12-15). A conviction had been a sale:
  the thief paid the victim the thing's worth in the colony's books and
  kept it, so a thing worth more to a dwarf than its worth was cheaper to
  steal than to buy, seen or not. On seed 3 (`p3`) the one iron-plane, a
  coin's worth, worth two to eight to the six trades that work at the
  carpenter's bench, was stolen 21 times in 1,500 ticks, each its owner's
  thief in turn. The owner's word: the risk of punishment should deter.
- **Consequence:** `scenes::theft::the_judge_tries_a_thief_seen_who_gives_the_thing_back_and_pays_the_fine`
  (A/B: without the habit, the goblet stays in the thief's pack and the
  crime is never done with). The thing is set down where the thief stands,
  not carried to its owner, who takes it up as any of its own lying loose.

### D-395 Rock not yet seen is worth the ore the rock found so far held

- **Date:** 2026-12-15
- **Decision:** The architect learns what the earth holds from all the
  rock it knows of: the ore and rock it sees now, on every level, and what
  it has mined, its `Colony`'s `mined`, and of that the ore, `gold`, which
  `dig` now counts. Rock not yet seen is worth as much ore as that rock
  held: the tiles beside a corridor into the unknown (D-368), and a level
  never seen, at its cave's width and height less the edge. Before, unseen
  rock was worth as much ore as the rock seen on its own level held, and a
  way to a level never seen only the ore known there: none.
- **Why:** Mining stopped in the second half of most runs: on every run of
  seed 3 from the 117,000th tick, `q2` from 99,000, `p1` from 108,000. At
  `q3`'s 135,000th tick the architect's only options were stone not worth
  its digging and a stair; with the known ore dug out, rock unseen beside
  it and the levels below were worth nothing, so it marked nothing, and
  nobody mined for the rest of the run.
- **Consequence:** `plan::architect::tests::a_level_never_seen_is_worth_the_ore_the_rock_found_so_far_held`
  (A/B: worth only the ore known there, it is never opened). Snapshots
  saved before count no ore dug.
- **Not taken:** offering a level below while any of it is unseen, not
  only one never seen, worth its unseen tiles. Mining went on deeper on
  every seed (`s2` from the 135,000th tick: 295 tiles to 381, level 11
  to 28), but the dwarves who went down grew miserable, and on seed 1 one
  died of thirst on the sixteenth level, talking (-4) rather than climbing
  to water (-63): a need, at most a thousand, cannot outweigh sixteen
  levels' climb. Deep work wants that fixed first. Tried again on D-397
  and D-399 (`g1`): on seed 1 a dwarf died on the sixteenth level by the
  108,000th tick again. Undone again.

### D-396 A dish of the hearth worth more than what it is cooked of (not taken)

- **Date:** 2026-12-15
- **Decision:** Not taken: the hearth's simple dishes cooked of one raw
  thing (a roast, roasted roots, a toasted puffball) worth two coins, a
  coin more than what each is cooked of, so that a hearth adds what it
  would cook of what lies unused (D-361) and is wanted where no dwarf
  asks for a roast.
- **Why:** Every food is worth a coin, so a hearth adds nothing of the
  colony's stock, and is built only where a dwarf's want names a roast;
  on seed 1 none ever did, no hearth was built, nothing was cooked, and
  the dwarves lived on wild mushrooms, eaten raw, few deep down.
- **Consequence:** Tried on three seeds (`u1` to `u3`): seed 1 built its
  hearth by the 18,000th tick and stocked 291 dishes in its supplies (5
  before), and mined deeper; but the mood over the run fell on seeds 1
  and 2 (828 and 682, from 899 and 831), the dishes costing twice as much
  at wages of a coin or two a term, and on seed 3 three dwarves died
  walled in a room whose door opened onto rock. Undone. A hearth wanted
  without dearer food is still wanted.

### D-397 A place on the surface is a climb away only for one who can climb

- **Date:** 2026-12-15
- **Decision:** A dwarf below weighs a place on the surface, water, food
  or a puddle there, or food it remembers there, as a climb away only
  while the stairs are reached from where it stands: its region joined to
  them (D-150). Walled in below, what is above is no place to go, and it
  weighs what is left: the way out, dug.
- **Why:** At `u3`'s 54,000th tick three dwarves, two with picks, were
  walled in a room on the first level whose door opened onto rock the
  plan marked as the way out (D-385); they set out again and again for
  water and mushrooms on the surface, weighed at their thirst, over
  digging at their drive to work, and died there. From that tick with
  this, Masa digs at the door; but they were too far gone to live.
- **Consequence:** `scenes::work::a_dwarf_walled_in_below_sets_out_for_no_water_above`
  (A/B: any place on the surface a climb away, it sets out to drink).
  `a_miner_deep_below_climbs_to_a_mushroom_on_the_surface_only_hungry`
  put its miner in a pocket with no way up; it stands at the foot of
  stairs now. Whole runs on three seeds are as before, line for line: no
  dwarf in them is walled in.

### D-398 A workshop that cooks worth cooked food's mood (not taken)

- **Date:** 2026-12-15
- **Decision:** Not taken: a workshop the colony lacks that cooks wanted,
  besides what its dwarves ask for or its stock, for the mood cooked food
  lifts every dwarf by over raw (`cooked_mood`), as a well is worth clean
  water's (D-322), so that a hearth is built where no dwarf's want names a
  roast.
- **Why:** On seed 1 no hearth is ever built (D-396, not taken, has why).
- **Consequence:** Tried in three rounds on three seeds: for every
  workshop that makes food of food (`w1` to `w3`), the colony built its
  kitchen, still and millstone too, and the mood fell on two seeds;
  only while none cooks, flour of barley counted as cooking and seed 1
  built none (`x1` to `x3`); only while none has a recipe of the cook's
  (`y1` to `y3`), seed 1 built its hearth and stocked 327 dishes, every
  seed mined deeper, and the mood over the run fell on all three (706,
  703 and 845, from 899, 831 and 891). Cooking and digging deeper went
  together with gloomier dwarves; why is the question first. Tried again
  on D-399 (`h1` to `h3`): the mood fell on all three again (875, 805 and
  835, from 932, 846 and 896), on seeds 2 and 3 too, which build a hearth
  early anyway: the hearth wanted from the first tick put off what the
  colony built first.

### D-399 Bad water harms only one who drinks it

- **Date:** 2026-12-15
- **Decision:** At a pool as nature has it, uncleaned, a dwarf's mood
  falls by `drinking_wild` a tick, and its stomach is upset now and then,
  only while it drinks: while its body has room for water. Full, it takes
  none, and none harms it.
- **Why:** At `y2`'s 135,000th tick Torgun, fed and watered, a hundred in
  a hundred, lonely, with nothing better to do, chose to drink (-84, the
  best of what he could) at a natural pool on the thirteenth level, and
  stood there at -1000, his mood falling by the tick for water he could
  not drink. The colony's mood fell to 280 on the average. Deep levels
  have only nature's pools, so the more the colony dug, the more of its
  idle stood so.
- **Consequence:** `scenes::needs::a_dwarf_full_of_water_at_a_pool_as_nature_has_it_takes_no_harm_of_it`
  (A/B: harmed full). From `y2`'s 108,000th tick to the 162,000th, the
  mood on the average about 695, not 532, the lowest about -90, not -400.

### D-400 A dwarf drinks only thirsty (not taken)

- **Date:** 2026-12-15
- **Decision:** Not taken: the rule "drink" held only while the dwarf
  thirsts at all (`thirst > 0`), so that full it is not offered drinking.
- **Why:** Full, drinking still scored, less than nothing, and was taken
  when nothing scored more: `y2`'s Torgun walked to a pool to stand there
  full (D-399 took the harm away, not the errand).
- **Consequence:** On three seeds (`k1` to `k3`) thefts fell (2, 2 and 1,
  from 4, 13 and 12), but the mood over the run fell on two (858 and 828,
  from 932 and 846) and held on the third: what the idle took instead was
  no better, and a rule's new operation moves every later slot, so the
  runs part from the start. Undone; an idle with nothing to do wants a
  rest of its own.

### D-401 Needs run down at a third of the pace

- **Date:** 2026-12-15
- **Decision:** A dwarf's needs run down at a third of the pace they did:
  a body sweats, burns its upkeep and the work it does every third time
  its kind says (`water`'s `sweat_slow`, `energy`'s `burn_slow`), tires
  every third tick (`rest`'s `wear_every`), is worn down by work every
  third tick (`unwind`'s `toil_every`), and grows lonely every twelfth
  (`talk`'s `lonely_every`, four before). Each a setting, the first four
  new, at 1 for the old pace; what fills a need, a meal, a draught, sleep,
  a pastime, talk, as it was, so that a dwarf goes three times as long
  between its needs, and takes as long to meet them.
- **Why:** The owner (2026-12-15): dwarves tire and run out of food and
  drink too fast, with time to mine a block or two before they run off to
  eat, drink or sleep; the colony was hurried. A body's water lasted
  2,400 ticks, under three minutes of play. Of half and a third the pace,
  tried side by side, the owner chose a third.
- **Consequence:** Tallied from `z1`'s 54,000th tick, 60 looks at each
  dwarf: sleeping, eating and drinking 33 looks of 360 (98 before, 50 at
  half the pace), work 271 (178, 234). On three seeds, whole runs
  (`p3s1` to `p3s3`): no deaths, 437, 395 and 447 tiles mined (337, 363
  and 428 before); the mood over the run 791, 922 and 817 (932, 846 and
  896), seed 1 digging to the 31st level. Scene tests that counted what a
  dwarf did in a time do more in it: `a_lazy_dwarf_goes_to_bed_sooner`
  waits 360 ticks to be as tired as 120 made it; the mason dresses 18
  blocks, not 15, and hauls stones later; the jeweller cuts three gems.
  No scene reached the plan's look after a payday any more:
  `scenes::plan::wages_paid_bound_the_work_the_architect_marks` covers the
  wages bounding its budget (D-354; A/B: wages ignored, it marks freely).

### D-402 A scene played back tells what it shows

- **Date:** 2026-12-15
- **Decision:** The web app, playing back a scene test (D-316), tells
  what is happening:
  - in a panel at the foot, out of the way of the game's own panels at
    the top: the test's title, as the wiki names it, and, folded away on a
    phone, its comment, what it shows, with the keys to pause, step and
    change pace by;
  - the Dwarves board opened, and the view framed round the dwarves, six
    tiles beyond them, on their level;
  - under the title, a log: each dwarf's line on the Dwarves board, its
    task and mood, at its time of play, once it has held a second, so a
    miner picking up what it dug does not crowd it;
  - when it stops where the test did (D-378), a card: this is the moment
    the test checks, with its comment again, to watch again, to look
    around, or to go back to all the scenes.
  The wiki writes each test's title and comment to `scene-notes.ron`,
  which the app fetches beside it; without it, the test's name. The
  shell's view reads a board's lines (`View::board_lines`) and frames a
  set of entities (`View::frame_on`).
- **Why:** The owner (2026-12-15): it is hard to see what is happening in
  the scenes watched from the wiki. A play was the whole cave, with
  nothing saying what to look at, who does what, or when it is over.
- **Consequence:** On a phone the first layout, the caption at the top,
  covered the game's status and board, and the end card's lines, made of
  `p`, which the page pins to the screen's foot, fell on one another
  (the owner's screenshot); the card is of `div`s now.
  `wiki::tests::each_scene_tests_title_and_comment_are_written_for_the_web_app`;
  `shell::a_played_back_scene_reads_its_dwarves_board_and_frames_them`.
  Next: a test naming the things to watch, ringed and named in the play;
  each dwarf's task over it; a tap on a thing for what it is.

### D-403 Watches: what to look out for in a running world, and what then

- **Date:** 2026-12-15
- **Decision:** The shell watches a running world for what a list of
  watches names, and does what each says when it fires. A watch is
  data, in RON, and knows no game: its trigger, `Appears`, names a
  component and the values some of its fields must hold, `also` other
  components the entity must have so, and `via` a field naming another
  entity and what that one must have (a dwarf's errand, through its
  `item`, to a stack of a kind); it fires for an entity that comes to
  match it, one that did not at the tick before
  or did not exist; what matches when the watching begins does not fire
  it. It fires once, or with `every` at each entity. What it then does:
  `Say`, text shown over the entity for some seconds of real time
  (`lasting`, for as long as the entity matches too, and the seconds
  from when it no longer does; a `\n` begins a new line), and
  `Pause`, the world held still for some seconds. Watched, the session
  runs a tick at a time and looks after each, so that a hold begins at
  the tick the thing happened. A scene test names the watches its
  recordings carry (`record::watching`); the web app plays them back,
  and the desktop app shows what is said too, each frame over where its
  speaker is drawn between the ticks, as the camera follows it: drawn
  at the tick's place, it stepped a tile a tick and was hard to read. The recipes' demonstrations
  each watch for the dwarf setting out for each making ("Going to fetch /
  floor tile", over the dwarf, the slash a line's end), its picking it up
  ("Picked up / floor tile (8 needed)", over the stack in its hands), the crafting begun
  ("Crafting / tile mosaic", for as long as it crafts) and the thing
  made ("Tile mosaic
  made!" over it, the scene held three seconds). Each making lies on a
  stockpile of its own, a tile or more from the others, so that each
  fetch is a walk of its own: the first on the bay's row, (23, 14), the
  others north-east and south-east. A mint's smith fetched its bar from
  there, but never from (23, 12) or (26, 14), where every other recipe's
  dwarf did; and even from there only after about 600 ticks. Why is not
  yet known.
- **Why:** The owner (2026-12-15): watching recipes, the moment a thing
  is made should be marked, a pause and a bubble from where it happened;
  in a general way, so that anything can be watched for. Then: say too
  when the makings are picked up, when the crafting begins, and what the
  dwarf walks to pick up; and the makings on stockpiles of their own, so
  that the steps are plain. Then: what is said to follow the dwarf
  smoothly, at the frame rate, not the tick rate; shorter lines; and the
  crafting said while it goes on.
- **Consequence:** `shell::a_watch_fires_as_what_it_watches_for_appears_says_it_and_holds_the_world`,
  `shell::a_watch_follows_a_field_to_the_entity_it_names_and_fires_at_each`
  (and that what lasts is said past its seconds);
  `scene::tests::a_recording_plays_its_scene_over_the_built_in_files` reads
  a recording's watches. Triggers to come as they are wanted: a field
  changing, a count passing a value, an entity gone.

### D-404 What walks steps: drawn rising and falling as it moves

- **Date:** 2026-12-15
- **Decision:** A sprite moving between the ticks is drawn a little
  above where it is, rising and falling twice for each tile it crosses
  (`BOB`, 0.06 of a tile; `STEPS_PER_TILE`, 2): by the distance walked
  along its way, a row, a column or a diagonal, not by the time, so a
  slow walker steps slowly and one standing does not step. Only where
  it is drawn: where the camera and what a watch says follow it
  (`Scene::drawn_at`) does not bob, so neither shakes.
- **Why:** The owner (2026-12-15): the dwarves slid as they walked;
  they should bob slightly up and down.
- **Consequence:** `scene::tests::things_between_tiles_or_moving_are_sprites_drawn_between`
  checks the step's height at its middle and end in each direction.
  Whatever moves steps, a thing carried with its carrier.

### D-405 Space: one thing a tile, claimed before it is built

- **Date:** 2026-12-15
- **Decision:** What stands where is one shared map, `space` in the
  colony: each tile of each level taken by at most one thing. A
  workshop takes its bay, three by three about its middle (D-292); a
  stair, its tile on its own level and on the one below; a bed, a wall,
  a door, the coffer and a pool, a tile each. The plan's marks for what
  is to be built hold theirs before it is: a workshop's site its bay, a
  stair's place both ends, a bed's, a well's, a door's, a wall's, a
  stockpile's and a supply's a tile; rock to dig, a floor's slab and
  what is to be taken apart hold none. Each system that puts something
  in the world reads it from the world each tick and asks it first:
  `craft` builds a thing only where it fits, but for its own mark, and
  claims its tiles at once, so that a second builder finishing that tick
  is refused; `dig` builds a stair only where both its ends are free,
  but for its own marked place; a dwarf opening a way down or up chooses
  a tile only where nothing stands on its level or the one it leads to;
  the plan marks only free tiles, and keeps every workshop's bay free,
  not one of each number. Dwarves, creatures and things lying loose
  take no space. The viewer's `overlaps` command lists what stands where
  another does, a workshop's bay on rock and two crafters at one
  workshop; the four-seed test fails on any of it.
- **Why:** The owner saw a stair dug under a workshop and asked whether
  the world could be kept from such states at its root. An audit of a
  two-hour run found three potter's wheels on one tile from tick 45,000
  (a site built again each time a builder finished it, while the mark
  stood: `craft` checked walls, doors and beds there (D-369) but not
  workshops), and the code let a way down be dug in a bay (the opener's
  own list of where not to dig missed bays) and the plan keep only one
  bay of each number free. Each system kept its own list of where not
  to build, and each missed something; one map read by all of them
  cannot drift so.
- **Consequence:** A thing can still be written to the world without
  asking: the audit in `the_colony_fares_well_across_seeds` catches it.
  Scenes whose walls and doors were marked in a workshop's bay moved
  them out (`room.rs`); in `work-levels`, whose cave lies all in its
  three workshops' bays, the stair is built beyond them and the test
  checks it is in no bay. `space::tests` covers the claims, and
  `a_stair_is_not_built_where_a_workshops_bay_lies` the stair `dig`
  refuses (fails without it). In `swap` the smith, finding the mason's
  bench free, dressed its own stones there before it dealt (D-406);
  with limestone in the store for the mason to dress, the mason holds
  the bench and the smith pays for the hammer in stone, as
  `a_smith_pays_for_a_hammer_with_stone_the_mason_wants` says, and now
  checks.

### D-406 A workshop worked by one dwarf at a time

- **Date:** 2026-12-15
- **Decision:** A crafter chooses, of each workshop's number, the
  nearest workshop no other dwarf holds. The one at work there holds it;
  with none at work, of those going there to craft, the one first by
  slot. With every workshop of its number held, it does something else
  meanwhile. Hauls, fetches and stores still go to the nearest workshop
  of a number, held or not.
- **Why:** The owner saw many dwarves at one workshop at once: one
  should work it at a time, and more work should mean more workshops
  (D-407).
- **Consequence:** `two_smiths_wanting_a_mug_made_at_one_anvil_take_turns`
  (fails without the hold: two at work at once); the four-seed test's
  audit counts two at work at one workshop. Two scenes of two crafters
  at one bench make one thing fewer in their time
  (`chests_are_made_while_the_colony_has_few_to_sell_however_many_are_owned`,
  `with_fewer_beds_than_dwarves_a_dwarf_makes_a_stone_bed_and_sets_it_down`).

### D-407 Another workshop where one is always busy

- **Date:** 2026-12-15
- **Decision:** The colony's maps count, on each tile, the ticks a dwarf
  is at work crafting there (`worked` on a Footfall), fading with the
  rest every `fade_every` ticks (now in the tuning, as the plan reads it
  too). A workshop is busy when its middle holds `busy_share`
  thousandths of `fade_every` ticks or more (1200: worked all the time
  it holds one to two thousand). A number all of whose workshops are
  busy counts as missing to the plan, as one never built does, and its
  work is wanted: the weighing architect values another at the ticks
  worked at them, or more if it is asked for aloud; the ladder builds
  it before any workshop nobody asks for. A workshop of a number with
  one busy is not taken apart for standing idle (D-296): it was built
  for that work. And the blocks a workshop's site waiting to be built
  takes are no longer spare: before, the ladder drew another site on
  the same blocks, and the first waited while the second took them.
- **Why:** The owner: if more throughput is needed, the architect should
  plan more workshops of that kind, rather than dwarves crowding one.
- **Consequence:** A second workshop splits the work, so neither is busy
  and no third is sited till the work grows again: the limit is the
  work itself. In three two-hour runs no workshop was busy: the busiest,
  the hearth and the carpenter's bench, were worked a twentieth to a
  tenth of the time; the crowding the owner saw was dwarves arriving at
  once, which D-406 ends. Covered by
  `a_workshop_busy_all_the_time_gets_another_of_its_kind` (with the
  bench remembered busy, a second mason's bench before the anvil; without,
  the anvil) and the plan's
  `a_workshop_follows_the_dwarves_down_and_the_old_one_is_taken_apart`.

### D-408 Dwarves say what is news to those who hear it

- **Date:** 2026-12-15
- **Decision:** A dwarf says its offer, its want, its news of a thing
  lying loose, or its cry for help only if one in earshot does not
  remember hearing that from it (a Heard of the same speaker, topic and
  thing); news, too, only to one that does not remember the thing
  itself, seen or told of. The same offer or want it says again once
  `remind_every` ticks (600, as long as those who heard it remember) have
  passed, kept on its Chatter (`bargain`, `bargained`). Spent, with
  nobody in earshot, it still cries: hearing reaches farther than
  earshot. Talking with a friend beside it, it speaks every `chat_every`
  turns (3), not every turn (D-409 replaces this, and the pace of turns,
  with an utterance's length and an urge), and what a word from a friend gives three
  times what it gave: `cheer` 240 of company, `chatted` 60 and
  `warm_chat` 15 of feeling and warmth, and gossip moves the hearer a
  third of the way, `hearsay` 3; so that friends fare as they did.
- **Why:** The owner: every dwarf talked, called out, asked and offered
  all the time, and the bubbles were noise; the visual feedback should be
  useful. A dwarf could speak every two seconds and a bubble lingers
  four, and it said its offer, its want or its news again to those who
  had just heard it: from a snapshot at an hour, 13 bubbles were up on
  average among ten dwarves, most of them news, wants and offers.
- **Consequence:** Bubbles up at once, sampled every 90 ticks over 3,600:
  0.4 to 3.4 on average in whole runs on seeds 1 and 2 at an hour and at
  three, where 5.7 and 13.2 were up on seed 1 before. Whole runs `su1` to
  `su3`: none dead; the mood over the run 889/896/869 (895/884/908
  before). With only the talk itself thinned, before friends' words were
  made worth three times as much, the mood fell to 696/628/853: a word
  from a friend lifts the hearer, warms it, and fills its company.
  `talk::tests::a_dwarf_tells_none_what_it_heard_from_it_or_knows_already`,
  `a_dwarf_says_its_offer_to_one_that_has_not_heard_it_once_every_so_often`;
  the test kit gains `run_system_at`, to run a system at a tick. A deal
  is struck later, its offer said once: the swap test watches 1,800 ticks
  where it watched 600; the lonely dwarf's word with its friend, 150
  where 60; the stone pick asked for aloud is made sooner, and the test
  waits for it rather than counting at the end. The viewer's `talk`
  counts the bubbles up, by topic.

### D-409 One thing at a time, said when the urge to say it comes

- **Date:** 2026-12-15
- **Decision:** An utterance takes as long to say as it lingers to be
  seen (`linger`, 60 ticks, now in the tuning, as `hear` and `talk` both
  read it): till then the mouth says nothing else, so no dwarf has two
  bubbles up at once. Whether it says what it could, it weighs: the urge
  of what it is, in thousandths (a cry for help `urge_help` 5000, an
  offer or a want `urge_bargain` 500, news `urge_tell` 300, a word with a
  friend `urge_chat` 500), `urge_silence` (1) more for each tick it has
  been silent, less `hush_at_work` (300) while it works at anything but
  talking, times how talkative it is, must come to `speak_at` (600). How
  talkative is a new trait of a dwarf's Temper, `talk`, in thousandths
  of an even dwarf's, drawn for newcomers from 300 to 1,700
  (`data/creatures/dwarf.ron`), the founders' set in `worlds.py`
  (1,300, 600, 900, 400, 1,100), a scene's dwarf even (1,000), and shown
  on its sheet as quiet, sociable or chatty. An even dwarf idle says news
  after 300 ticks of silence, a bargain after 100, and beside a friend
  speaks about every 100 ticks; at work, 300 ticks later; a quiet one
  (300) waits more than five times as long; a chatty one (1,700) speaks
  as soon as its last word is said. A dwarf that has never spoken has
  been silent long (`spoke` none; one speaking at the first tick notes
  it as the next). The fixed `speak_every` and `chat_every` go, and so
  does saying a bargain only every other turn: the same bargain waits
  `remind_every`, which lets news through. And as talkative as a dwarf
  is, it misses company: its company runs down every `lonely_every`
  ticks times an even dwarf's talk over its own, a quiet one the slower.
- **Why:** The owner: one mouth cannot say two things at once, and
  utterances take time; a dwarf should not talk every time it can, as no
  real being does; with a new trait for how talkative it is. Before, a
  dwarf spoke whenever its turn came and it had anything new, every two
  seconds, a bubble lingering four, so one dwarf could have two up.
- **Consequence:** Whole runs `sw1` to `sw3`: none dead; the mood over
  the run 884/939/890 (895/884/908 before D-408); bubbles up at once
  0.7 to 1.8 on average. Before company ran down by talkativeness, the
  mood fell to 830/701/869, a quiet dwarf talking a fifth as often
  beside its friends while missing them as much, and an architect alone
  on level 16 down to -863. Trade slows: 103/94/190 traded at two hours.
  `talk::tests::a_dwarf_says_one_thing_at_a_time_and_notes_when`,
  `a_quiet_dwarf_misses_company_the_slower`,
  `a_dwarf_speaks_when_its_urge_outweighs_its_silence_as_talkative_as_it_is`
  (an even dwarf, a quiet one, one at work). Scenes start their dwarves
  long silent, so that what they have to say is said at once: deals in
  them come sooner, and two tests look for the moment it happens rather
  than at their end (`a_dwarf_never_offers_what_another_owns`, the swap);
  `stone_for_the_blocks_a_mark_waits_on_is_hauled_first` silences its
  dwarves, who at once asked aloud for what its plank is hauled for.
  Snapshots before this do not load: Temper and Natures have a field
  more.

### D-410 A task says what it is of

- **Date:** 2026-12-16
- **Decision:** A sheet's field may be read from another component than
  its row's (`component`), only while fields say (`when`: a component,
  a field and the values it must have, all of them), on the entity a
  field names (`through`), by a number looked up among the entities of
  a component (`via`: the component, its field with the number, the
  field shown), and named as the things of a component are (`named`).
  A field that shows nothing shows nothing after it. The colony's Task
  line, under Now, says with them what a dwarf's task is of: the rock it
  mines (or the floor, roof or stair it cuts), what it crafts, by its
  recipe's product ("crafting plank"), the thing it hauls or stocks a
  supply with ("hauling log"), and what it builds, read on the mark it
  works ("building a bed", "building a forge", a workshop by its
  number).
- **Why:** The owner, following a dwarf, saw "crafting", "building" and
  "hauling" and not what: the panel should say doing and what.

### D-411 The architect weighs without stutter

- **Date:** 2026-12-16
- **Decision:** The architect's weighing (D-332), when a spell of
  drafting ends, took 150 milliseconds early in a run and over 400 late
  in it, in one tick, where a tick otherwise takes under 2: the stutter
  the owner felt every few seconds. Without changing what it chooses:
  the floor it reaches on each level is worked out once a survey and
  level by level from the home level, stopping at the first that
  reaches nothing (before, each level asked again for every level
  between it and home); a layout is not tried on a level it reaches
  nothing of, as a stair of a cave far below puts an anchor on each,
  where no door's step nor bay could be reached; the floor round a
  room is flooded over a grid of the level's open floor, kept with the
  level, not looked up in the sets of rock, air, things, marks and what
  is known; and each option is priced once. The slowest tick of the
  first 3,000 went from 159 to 25 milliseconds, of the next 6,000 from
  175 to 33, of the next 9,000 from 419 to 74. Every scene and test
  plays as before. The viewer's `spikes N` times each tick and names
  what took the time in the slowest.
- **Why:** The owner wants the simulation smooth, not jittery.

### D-412 The architect weighs a piece a tick

- **Date:** 2026-12-16
- **Decision:** The weighing architect (D-332) no longer weighs all its
  options in one tick when a spell of drafting ends, nor looks every
  `look_slowly` ticks whether anything is worth drafting: every tick,
  architect or none, it surveys the colony and weighs one piece of its
  options, a kind of them, or of a bedroom one pattern laid out from a
  dozen of its places, or of a workshop a dozen of its places, against
  the best so far, as before: a must-have first, the cheapest, else the
  most worth for its work, the most a block is worth to an option short
  only of blocks (D-335) as found so far. The best so far is kept in the
  world, its marks Drafts (a component of their own) of set 0 and its
  measure in the Plan, so that a game saved mid-sweep plays on as it
  would have. A sweep ended, its best is the step chosen, Drafts of set
  1; it wants drafting while it has one. A spell done, the step chosen
  is set down, if its marks may still be (none stands on their tiles
  since, nor anything solid, and rock is still where it digs), and the
  sweep starts over; a spell done before a sweep ends waits for it, and
  drafted nothing if the sweep finds nothing worth its price. A dwarf
  shut in is let out at once, as before (D-385). The plan's ticks cost
  between 1 and 10 milliseconds, never 25 to 400 at once: the slowest
  tick of 18,000 played is 15 milliseconds (it was 74 after D-411, 419
  before it), the median 2.7 (it was 1.7). The colony grows as before
  (five rooms and nine levels deep in 36,000 ticks; it was five and
  eight). Scenes of the plan play long enough for a sweep: the full
  stockpile's 90 ticks of the plan, the loose stone's 2,500; the laden
  dwarf's mushroom may be eaten up and gone. Snapshots before this do
  not load: the Plan has fields more.
- **Why:** The owner asked that the planning be continuous, in small and
  even steps, its cost predictable, not done in large chunks.

### D-413 A workshop's store: inputs and outputs, each its space

- **Date:** 2026-12-16
- **Decision:** A workshop's store holds things counted each as many as
  its stack (a Container that counts by `items`, the shared `grasp`
  putting in as many as fit, and no more, the parts put in a tick
  counted too), in two spaces: what the workshop makes, even what it
  works too, its outputs, at most `store_out` (10); and the rest, its
  inputs, at most `store_in` (25), room for the largest batch a recipe
  takes (18). The craft system keeps every store as the settings say.
  - A workshop is worked while its outputs have room, its inputs full
    or not; its outputs full, its work waits, and no dwarf is sent to
    craft there. The fuller its store, the slower it works, at
    `full_pace` hundredths (50) with both spaces full.
  - What it makes is carried out: to another workshop that works it, or
    a stockpile, food and drink as much as anything; with its outputs
    full and nowhere for it, laid down beside it. What it makes and
    works too, as the carpenter's planks and pegs, is carried out only
    once its outputs are full, and may be carried in while they have
    room, never to fill them: else it went back and forth.
  - Inputs are carried in while its inputs have room, a load in part if
    that is all there is room for; a hauler whose store filled on the
    way takes its load to a stockpile, or sets it down where it is. A
    load with nowhere to go is no load: before, the corner of the cave
    was where it went, and its hauler stood there.
  - Each thing in a store remembers since when it lies there (Kept, a
    component of its own); what is left of a stack drawn from is a new
    thing. An input lain unused `stale_after` ticks (3,600, four
    minutes) is carried to a stockpile or another workshop that works
    it, never laid beside the store, whence it would be carried back.
  - The viewer's `workshops` says each store's inputs and outputs.
  - In 36,000 ticks no store passed its spaces but by a thing at once;
    the colony grew as before (216 to 319 tiles mined, two to four
    rooms), its meals as before, its slowest tick 15 milliseconds.
  - Scenes: the jeweller cuts two gems by 3,000 ticks, not three; the
    manager scene's stone is 25, within its inputs, and with none told,
    the last but one takes up managing and tells one to be a mason; the
    mason's blocks stop at its outputs, seven by 2,400 ticks, and twenty
    stored are carried out; the chests scene gives the carpenter logs in
    its store and pegs in its pack, and asks whether it sets out to make
    a chest while two lie for sale (no) or are owned (yes), the chests
    in a store being outputs far past their space now.
- **Why:** The owner wants storage to matter: far less room, an input
  jam not to stop a workshop that has room for what it makes, products
  carried on, inputs left unused not to fill a store, and a full
  workshop slower than an emptier one.

### D-414 A workshop is built of its parts

- **Date:** 2026-12-16
- **Decision:** Each workshop's blueprint names, besides the stone blocks
  its builder fetches, up to three kinds of parts and how many
  (`workshops.ron`, a Blueprint's `part`, `part2`, `part3`): a brewery
  two barrels, a kitchen a copper pot, the anvil four iron bars, the
  smelter four clay. The first three are built rough of what the cave
  gives (the drafting table two logs, the mason's bench three stone, the
  carpenter's bench two logs and two stone); each later one of what those
  before it make, in five tiers, checked to reach every workshop with no
  part made only where it is needed.
  - The plan sites a workshop only once the colony can come by its
    parts: each there is of now, or made at a workshop built of what it
    can come by, three steps deep. Before that, a kiln was sited for
    clay none had dug and waited for ever, its work held in the plan's
    budget, and no room was drawn.
  - A part a site lacks, lying beside it, is wanted as a thing asked
    for aloud is, while the sites lack more of it than lies in stores
    or about, so that it is made; one made goes into its workshop's
    store, not its maker's pack, though its recipe keeps; and the things
    of that kind in stores, lying about or on a stockpile are loads,
    carried to a tile beside the first site that lacks it, as blocks for
    a site below are (D-320). Parts lying beside a site are no loads.
  - A site is built at once its parts lie beside it, its builder using
    them up; none is chosen to build at before. A workshop taken apart
    gives its parts back where it stood.
  - A scene with the first catalogue keeps the first blueprints, of
    blocks alone: most parts are of kinds it has not.
  - D-413 put right: what taking a thing apart or mending it gives is
    no workshop's output: the mason's stone, which a stool broken up
    gives back, was, and its store filled past its space. And a put
    into a store with no room for it sets the thing down beside it:
    before, one more at a time went in.
  - The viewer's `marks LEVEL` says of a workshop's site which it is,
    its parts, and what lies beside it.
  - In 36,000 ticks, with the colony's first five workshops still given
    (D-415 takes them away):
    nine workshops (sixteen before, every one of blocks alone), six
    rooms, sixteen levels deep, its slowest tick under 16 milliseconds.
- **Why:** The owner wants a workshop built of what its work needs, an
  anvil of iron, a brewery of barrels, and the colony to climb to its
  workshops step by step.

### D-415 The colony starts with no workshop

- **Date:** 2026-12-16
- **Decision:** The colony's world has no workshop and no blocks in a
  store: its founders mark where their drafting table goes, where it
  stood, a site of the plan (`founding-site`). While there is no table
  and one is marked, the plan is in force for its builders, who build it
  of two logs, felled as a site lacks them as when work wants them; then
  the plan, drawn there, sites the rest as the colony can come by their
  parts (D-414). Scenes are as they were, their workshops given.
  - The kiln, the smelter and the hearth are built of blocks and plain
    stone, not clay: in 40 minutes the colony dug one clay, and the
    smelter, the way to metal, waited for four.
  - In 36,000 ticks from nothing: the table, the mason's bench and the
    carpenter's bench in the first five minutes, seven workshops in
    all, five rooms, eleven levels deep. With no iron ore found, nothing
    asks for a smelter, and the anvil, the forge and all after wait on
    ore found.
  - The shell's test picks the founders' site, not the forge; that a
    workshop is picked from any of its tiles (D-292) is the sheet's own
    test now.
- **Why:** The owner asked that the colony start with no prebuilt
  workshop, and climb to its workshops by steps.

### D-416 A dwarf walks till it is there, facing the viewer; what is picked is framed where it is drawn

- **Date:** 2026-12-16
- **Decision:** A tile rule's `facing` names a `south` tile too, and a
  `pose`, a field of its component set once its entity is where it is
  going: until then it is drawn walking, even standing, and its rule's
  own tile shows only once the field is set. A dwarf is drawn by its
  `working`: walking (`dwarf-walk`) on its way, its task's pose once
  there, always facing the viewer; its north, east and west walking
  tiles are drawn no more. What walks bobs higher, a tenth of a tile
  (`BOB`, from 0.06). The frame round what is picked, and the dots from
  it to where it is headed, are drawn where it is drawn between the
  ticks (`Ui::picked_at`, from `Scene::drawn_at`), as the camera that
  follows it is (D-289).
  - Eight ways, with drawn diagonals, were tried and taken out the same
    day: the owner wants the dwarf facing the viewer only.
  - `tileset.py` reads `south` among a rule's tile names.
- **Why:** The owner saw a dwarf on its way to bed already drawn asleep
  (its task's tile, walking south showed it), and the picked frame and
  its dots shake while the camera followed: they stood at the tick's
  place, the camera between ticks.
- **Consequence:** What a dwarf does shows where it does it. A rule
  without `pose` is drawn as before.

### D-417 What a dwarf takes up it keeps: loads in part, blocks fetched, logs carried

- **Date:** 2026-12-16
- **Decision:** Three loops by which a dwarf took a thing up and set it
  down by turns are closed.
  - **A load taken in part.** A hauler (or one stocking a supply) whose
    hand was asked to take its load, and who holds a stack of its kind
    that is not the load, holds the part its hands could take of it, a
    new stack (grasp splits so): that part is its load now. Before, the
    part was no load of its own, so the habit set it down, it joined the
    rest, and was taken up again, for ever: two logs at 4,18 for 148
    ticks. What the hand was asked last tick is read from the `Grip`
    column the tasks write; a stone it held before is not taken for the
    load.
  - **Blocks fetched while burdened.** The `carry_room` sense counts
    the blocks a builder is about to fetch as held, as it counts its
    pick: a builder that would be burdened with them puts its ballast
    down first. Before, it took them, was burdened, set them down where
    it stood (on the mason's store's tile) and fetched them again, the
    store draining to the floor.
  - **Logs carried.** The colony has the logs in hands, carried from
    where they lay, as well as those lying and stored. Before, each log
    taken up was had no more till it was set down, and the woodcutter's
    work (`logs_wanted`) came and went with it: an architect turned to
    felling and from it to drinking every other tick.
- **Why:** The owner saw dwarves flip between tasks and targets, and
  pick a log up and drop it over and over.
- **Consequence:** The mason's outputs are carried out as D-413 meant:
  the work-mason scene stores six blocks at 2,400 ticks, none in hand
  (seven and one before, the part set down by turns). In a trace of 400
  ticks from 18,000 on seed 1, no dwarf switches task more often than
  its work asks.

### D-418 A workshop's store holds any number of what it makes, the slower the fuller

- **Date:** 2026-12-16
- **Decision:** A workshop's outputs have no limit: its store holds any
  number of what it makes, and it is worked on however many lie there,
  dwarves sent to craft at it as at any. The fuller the store, the
  slower: down a straight line to `full_pace` hundredths (50) with its
  inputs full and `store_out` (10) of its outputs there, as before
  (D-413); past that, slower again, by that pace times the share those
  are of what lies there (a quarter at twice as many), never stopped,
  at least a point of work a tick (`craft::paced_by_store`). The store's
  Container bounds nothing of its own; its inputs are kept to
  `store_in` by what is carried in.
  - `store_out` is now how many of its outputs crowd it: past them they
    are carried out first, to another workshop or a stockpile, or laid
    beside it.
  - What it makes and works too (the carpenter's planks and pegs, the
    mason's blocks for its beds) is carried in up to the largest batch
    of it a recipe there takes, and carried out, crowded, only so much
    as leaves that batch. Before, only as many as left its outputs
    short of ten were carried in: a timber table takes four planks and
    ten pegs, and the table, the bench, the chest and the bed were never
    begun (`every_recipe_is_made_by_a_dwarf_of_its_trade`, failing since
    D-413). A store keeps one stack of a kind, so such a kind leaves by
    use: builders take blocks from the mason's store, sites their parts.
  - A curve slower from the first item (the pace times the crowd's
    share of a store holding as much again) was tried: the carpenter
    with eighteen logs in its store never came to a chest in 3,000
    ticks, so the line up to crowded stays as it was.
  - Scenes: the mason dresses sixteen blocks by 2,400 ticks (six), and
    twenty stored stay, kept for builders and its beds, the bench
    worked on (before, worked no more and carried out).
- **Why:** The owner asked that a workshop's outputs not be limited, a
  workshop with too many things in it only the slower.

### D-419 What the owner saw: faces, coins, arrivals, bubbles, growth, clutter on what is built, stairs up, looks, short ways

- **Date:** 2026-12-16
- **Decision:** A list of the owner's, each small:
  - **No face over a dwarf**, nor "(at it)" after what it does on its
    sheet: its mood is on its sheet.
  - **Coins are never a ware**: no dwarf offers coins, nor asks for them,
    in barter (a recipe that takes them, the mint's, asked for them).
  - **A pose once drawn there**: a dwarf still sliding between tiles is
    drawn walking, so its task's pose (asleep in a bed) shows only once
    it is drawn on the tile (D-416 counted its tile, which changes as it
    sets out across).
  - **Bubbles step with their speaker**: what is drawn over a walker
    (a bubble, the thing in it, a piece of a picture) bobs by where the
    walker stands, so in time with it (`Sprite::offset`).
  - **Nothing grows on what is built**: trees and sprouts take root only
    where the space map (D-405) holds nothing, a workshop's whole bay,
    walls, doors, the coffer, and the plan's marks; before, only a
    workshop's middle was kept clear.
  - **Nothing is set down on what is built**: the spots beside a site
    its blocks and parts are carried to, and where a store's leftovers
    or a load with nowhere to go are laid, are off any workshop's bay
    or other thing built, the nearest free tile (`craft::aside`, as far
    as the level reaches); a builder clears what lies on any tile of
    its site, a workshop's whole bay, before it builds there. Clearing
    what lies on a bay already, by haulers, was tried and taken out: in
    scenes it fought taking apart, building below and the parts given
    back, and a cave all bays has nowhere beside.
  - **Stairs up**: a tile rule may name a `below` tile, drawn where its
    entity reaches down, on the level beneath; a stair is drawn going up
    there (`stairs-up`, in `pits.png`).
  - **Five looks**: a tile rule's `variety` draws its entities each with
    its tiles' names and a suffix its field picks; a dwarf by its name,
    in five looks of beard, tunic and helmet (`dwarf-*-v1` to `-v4`,
    ramps swapped). The viewer reads names from the rule that lists them.
  - **Short ways near (not taken)**: a walker planning for a goal within
    two chunks' sides walking to it by the ground's own search, not the
    chart's regions. In 1,500 ticks of seed 1 no walk went far round (each
    trip about its distance and a stair), and it changed four scenes'
    timing (a dwarf asleep in time, a roast, blocks below): taken out
    till a walk that goes round is caught.
- **Why:** The owner listed them, having watched the colony.
- **Consequence:** Scenes: the mason dresses seventeen blocks by 2,400
  ticks; the razed wall's block, on a bay, is laid beside it.

### D-420 Maps over the ground, the bar's figures as graphs, boards summed

- **Date:** 2026-12-16
- **Decision:** The shell shows what the appearance declares, the game's
  own data:
  - **Maps** (`heats`): a key each, every entity of a component tinted
    on its tile on the level shown by a field (or by being there), its
    share of the most there; its tile from its own `x`, `y`, `z` or
    another component's (`place`). The bar names the map shown; help
    lists the maps. The colony's: traffic, thirst, hunger, tiredness and
    work from its Footfall maps (D-245), and what stands in the way,
    every solid thing (t, y, u, i, o, p).
  - **Graphs** (`graphs`, a key): the bar's figures, sampled a minute of
    play apart while the game is watched, the last two hours of them, a
    row of bars each with its newest value and its least and most.
  - **Boards summed** (`group`): a board may sum its entities by a field,
    a line a value, named by the appearance's naming of it or the
    group's own `values`, the most first. The colony's: Inventory, all
    it has by kind (n); Tasks, what its dwarves are at (j); Work, the
    marks of the plan by kind (k). The bar counts the plan's marks too.
  - `--open KEY` opens a map, the graphs or a board alike.
- **Why:** The owner asked for tooling to see the colony's maps, and for
  views of the colony as a whole.

### D-421 Zones, stockpiles down, rooms floored

- **Date:** 2026-12-16
- **Decision:**
  - **Zones.** Each workshop has a zone in `workshops.ron` (fire, stone,
    food, fine, wood, cloth) and may be loud; `build.rs` makes
    `content::zones`. A bay is worth `kin_bay` for each workshop of its
    zone a tile from it (before, of its number only); costs `crowd_bay`
    for each of another zone touching it, and up to `zone_bay` for one
    nearer than `zone_apart` tiles, the less the farther; and, loud, up
    to `loud_bed` for each bed nearer than `loud_apart`. A full cost
    for any of another zone within six was tried: in a small hall no
    workshop was worth siting.
  - **Stockpiles down.** With one, the architect offers another down
    where most workshops are, once that is below every stockpile: nine
    free tiles nearest their middle, worth the climb spared each trip.
    Haulers fill the deepest first. What lies on a stockpile above stays
    there till it is used: carrying it down was tried, but haulers take
    only loads asked for while any waits, and no scene showed it carried.
  - **Rooms floored.** Each room built is offered a floor of stone on its
    free tiles not yet paved, worth the finer look as a room laid out
    with one is (D-333).
  - Not taken yet: walls smoothed (a new mark, its work and its look),
    and rooms of a purpose, a dining hall or a hospital, which want the
    architect to lay out furniture besides beds.
- **Why:** The owner asked for workshops kept apart by kind, the noisy
  from the beds, stockpiles that follow the colony down, and finished
  rooms.
- **Consequence:** The architect weighs a kind of option more each round:
  the blocks a site below asks for reach it by 4,800 ticks in the supply
  scene, 3,600 before.

### D-422 Clutter

- **Date:** 2026-12-16
- **Decision:** Each thing made (anything a recipe makes) lying loose
  that a dwarf sees on its level sinks its mood `clutter` a tick, of as
  many as `clutter_seen`, by its care (of a thousand); one on a
  stockpile weighs one in `piled_share`. Not food, which grows where it
  lies, nor stone, ore or logs, which lie where they are dug and felled,
  as rubble in a mine; nor decor, a floor's slab, a bed, a door or a
  wall.
- **Why:** The owner asked that dwarves dislike clutter and prefer it
  stockpiled. Counting all that lies about soured every miner, the stone
  it digs lying round it, and every dwarf on the surface, its mushrooms.

### D-423 The unhappy act out

- **Date:** 2026-12-16
- **Decision:** On the miserable's turn to shove (D-95), every
  `lash_every` ticks:
  - a glum dwarf argues with one beside it it dislikes: it sinks
    `argued`, each cools `argue_cold` to the other, noted ("argued
    with");
  - a miserable one caring less than `callous` strikes the one it
    shoves, harming a part of it by `blow`;
  - a miserable, callous one with nobody beside it breaks a thing made
    lying by it, nobody's, holding nothing: gone, noted ("broke").
- **Why:** The owner asked that a very unhappy dwarf argue, fight and
  break things, by its needs and temper.

### D-424 What the owner saw at tick 100,000: talk, sheets, keys, the ground, migrants, haulers, the story

- **Date:** 2026-12-16
- **Decision:**
  - **Asleep, silent**: a sleeping dwarf says nothing, not even what it
    would trade.
  - **The sheet says whom**: no "With" line; the dwarf a task is done
    with is in the task's words ("talking with Brakk", "feeding Helvi"),
    and a thing lying loose says so, not "in #0" (its link names the
    colony's first entity, which is no holder).
  - **Progress**: Crafting keeps `needs`, the work the job worked at this
    tick takes, and the sheet a gauge of `progress` of it; a gauge of
    nothing is no gauge.
  - **A workshop's store**: `Stored`, kept by craft, its inputs of their
    room and its outputs of what crowds it, on its sheet.
  - **How full a pack is**: `Load`, kept by craft for every container no
    workshop's store, its weight in hundredths of what it holds, said
    after it where it is carried (`fill`).
  - **The ground under the pointer**: `Vein`, laid out by dig a chunk a
    tick, the stone of each patch; the shell names a bare tile by the
    appearance's `ground`: unknown under fog, rock, ore or floor, and of
    what stone.
  - **Keys that repeat**: those that move the view, levels, zoom, pan.
  - **Migrants**: a look every 9,000 ticks (18,000), and a group, one
    more for each `group_renown` (300) of word, never past `most`; each
    of its own name and nature (they came as one dwarf thrice).
  - **Haulers**: a load is free to a dwarf if it is its own, or it is the
    first to the load's tile and no hauler before it has it (six chose
    one load at once, found its tile claimed by more than one, all
    dropped it and chose it again, by turns, hauling and talking every
    few ticks); its own load it weighs whatever its rank and whatever is
    asked for; and a load asked for that another hauls still waits, so
    the rest haul no other meanwhile (D-286).
  - **Sleepers rise rested**: lying down in bed only while not rested.
  - **The story**: friends made (past `fond`), hatreds (past `hated`),
    thefts seen and fines noted.
  - Not taken: a hauler counting the load it is about to take as held
    (D-417's fetch) when its pack burdens it: it stopped blocks reaching
    a site below for good. A potter juggling a tool between belt and hand
    round a haul still loops.
- **Why:** The owner played to tick 100,000 and listed them.

### D-425 Clashing tempers

- **Date:** 2026-12-16
- **Decision:** Two dwarves clash when a trait of their tempers lies
  farther apart than `clash_apart` (750) thousandths of how far it runs
  among dwarves (the world's Natures): working beside each other cools
  each to the other `clashed` a tick, and a word from the other cools by
  `clash_chat`, where others warm. Drawn evenly, about a quarter of all
  pairs clash.
- **Why:** The owner saw everybody like everybody, and asked for some
  animosity, clashing personalities.

### D-426 What the owner saw in a long run: crowds, water, stockpiles, the move down, the view

- **Date:** 2026-12-17
- **Decision:** The wheel's button held pans the view, and the view eases
  a quarter of the way toward where it should look each frame, in its
  zoom and its follow. Migrants are looked for every 4,500 ticks at even
  odds, one more at once for each 100 of renown, up to 120 dwarves; no
  look at the very start. The colony's earth holds 1,000,000 water, not
  50,000: every body, skin, cask and pool holds a share, and with fifty
  dwarves its pools ran dry. A stockpile's tile takes one stack, or one
  thing of a kind that does not stack; no tile of one is marked where
  anything lies, and what grows where it sprouted is no matter (moss on
  every tile had the stockpile marked nine more tiles at every look).
  Once the colony reaches a level as far down as `home_depth` (3), or the
  deepest above it, its drafting table is built there, a must-have of the
  `moved` option, and the one above taken apart; the plan is drawn from
  the deepest table, so beds, stockpiles and wells follow. With nothing
  to dig, the stone option tunnels into rock the colony has not seen,
  not a room round the deepest stair's foot. The architect paves with
  stone the nine busiest tiles of bare floor walked on more than the
  floor is on the whole, worth what a room's floor is. A builder finishes
  though another stands beside the site, if that one is settled at what
  it does: two masons side by side, or one stood talking, waited on each
  other for ever at full progress. A dwarf drinks only while not full,
  and sleeps only while not rested, so it never stands at a pool or in
  a bed with nothing to do there. A walker is drawn walking, facing the
  viewer, whichever way it heads before it is where it goes: heading
  east, west or north it showed its task's own tile, asleep while walking
  to bed. A mood's sheet tells `shown`, which follows the level only
  once it is `mood_steady` (60) from it, so a mood on the line between
  glad and content is not told as each by turns. Asleep on the surface,
  a dwarf is sunk `open_sky` every `open_sky_every` ticks. Once the
  colony lives below, its workshops are built again and laid out by the
  drafting table, and a table left above is taken apart as a must. Two
  fell trees at a time (`fell_at_once`), the first by slot; a crop lying
  wild on the surface goes only to a workshop that takes it, never to
  the stockpile, where it had grown without end. A supply is its tile and
  the eight round it, each thing set down on a bare one. The architect
  holds no other role: every mark waits on its drafting. Rock is marked
  while less than one tile a dwarf is (`dig_low` at least), the dig a
  must-have while less than half that is.
- **Why:** The owner, watching a long run, saw dwarves asleep on their
  way to bed, flickering between glad and content, stuck at a full
  wall, at a pool while full and in bed while rested; asked for paths
  paved, a smoother view, panning with the wheel, the colony down below
  by 70,000 ticks, stockpiles one thing a tile and underground, sixty
  to a hundred dwarves and more, and the stair's surroundings left as
  they were.
- **Not yet:** houses of wood and stone on the surface, roofs, a dining
  hall and a hospital; a supply drawn as its nine tiles.

### D-427 Round six: clicks on movers, an inventory of boxes, wounds and healers, the crowd, the dark

- **Date:** 2026-12-17
- **Decision:** A pack's fill is its places taken of its places, not its
  grams against them (it read 3,333%). A click hits what moves where it
  is drawn between ticks, through the camera as shown. A miner sets out
  only for rock nobody else is headed for, on its level or by a stair:
  before, a crowd went for the one tile marked and stood about. The
  architect drafts one tick's work more for each `draft_crowd` (25)
  dwarves, and weighs a bay where the dwarves throng (`throng_bay` a
  time busier than the level's floor) or things lie about (`litter_bay`
  each, within two tiles) against it. F3 graphs ticks and frames a
  second, a tick's milliseconds and the busiest systems', from timings
  the engine now gives across its API (ABI version 9). A dwarf's sheet
  has beside it its hands and what it wears drawn as boxes, a place for
  each its capacity says, each thing drawn as its tile in the world,
  counted; the overlay draws tiles of the atlas for it. With `crowd`
  set (4 in the colony) walkers take up room: a step onto a tile an awake
  walker stands on goes round it by a free tile that gains ground, or
  waits, squeezing past on every fourth tick by its turn. Harm leaves a
  Wound on the part: a bruise, a cut (8), a deep cut (15) or a broken
  bone (25); a bruise and a cut heal of themselves, a deep cut and a
  broken bone once a healer, a new role, tends them where the wounded
  is, twice as fast abed; a cut or deep cut not tended bleeds Blood on
  the floor every 90 ticks; an open cut or worse lowers the mood. Below
  the surface it is dark but within reach of a Light: each dwarf carries
  a lamp (2), and the plan sets torches (5) built of a block where the
  colony walks most out of any torch's light, `torch_apart` (6) from the
  next; a dwarf below out of torchlight is uneasy, and the dark is drawn
  over each tile the less the nearer a light.
- **Why:** The owner, watching: moving dwarves hard to click; asked for
  an inventory to look at, not a list; a fill of 3333%; wounds that
  heal fast or slowly, bleeding, a hospital and healers; dwarves that
  bump into each other; lamps and torches and a fear of the dark;
  miners in a crowd; a graph of the engine's load; crowding weighed by
  the architect; and an architect that keeps up with a hundred dwarves.
- **Not yet:** a hospital room with hospital beds and stocked supplies,
  and the healer's trades apart (suturer, bone setter, diagnostician);
  a broken bone that limps.

### D-428 Round seven: the hospital and its trades, fuel, tastes and practice

- **Date:** 2026-12-17
- **Decision:** A broken foot is Lame (a common component the walk
  reads) till its bone heals: the dwarf limps on the other, at half
  pace. A torch built takes its tile in space. The healer is three
  trades: a diagnostician looks at a wound that will not heal of itself
  (`known`), then a suturer sews a deep cut or a bone setter sets a broken
  bone; each is called for by the wounds waiting for it. The badly
  wounded lie in a hospital bed (a new mark, a bed with a Hospital, built
  of two blocks; the architect wants one while the badly wounded outnumber
  them, a must-have), drawn with a red cross; a hospital bed holds four
  stacks of stock, bandages (from cloth at the tailor's table) and splints
  (from planks at the carpenter's bench), which the haulers bring; a
  wound tended by a hospital bed is dressed with its kind's supply, a
  stack used up, and heals a step faster, as abed does. A light burns a
  tick of `fuel` a tick and gives none without: a torch holds
  `torch_fuel` (9,000), and when burnt down by `fuel_given` (4,500) eats
  a log or a lump of charcoal the haulers carry into it (room for two); a
  dwarf's lamp holds `lamp_fuel` (6,000), and below a quarter it is
  refilled at a lit torch from the torch's fuel. Each dwarf likes two
  kinds of work and dislikes one besides its knack and fumble (Nature
  `likes`, `dislikes`, a bit a role): at work it likes it is gladder, at
  work it dislikes sourer (`work_taste`), and it takes up roles it likes
  or is practised at (`practised_at`, 20 jobs) first and those it
  dislikes last; the manager assigns roles by the colony's needs, as
  before, three at most a dwarf. Each job finished counts in its Skill at
  that role (`practice` system), quickening it by `skill_step` (1)
  hundredth a job, `skill_most` (60) at most; scenes have no Skill, so
  their timings stand.
- **Why:** The owner asked for what D-427 left undone, for lamps and
  torches that run out and are refilled, and for dwarves who like and
  dislike kinds of work, grow skilled with practice, and hold a few roles
  the manager assigns by need.
- **Not yet:** a supply used a whole stack at a time; production of
  bandages and splints only as the workshops' demand has them made.

### D-429 CI runs the tests in parts side by side

- **Date:** 2026-12-17
- **Decision:** CI runs the tests under coverage in six parts at once,
  each a share of them by cargo-nextest's partition, each part's coverage
  an lcov file; `cargo xtask coverage-merge` merges them, a line covered
  if any part ran it, and checks them against `coverage.ron` as `cargo
  xtask coverage` checks one run. Windows runs its tests in three parts
  with nextest, the doc tests once. Lint is a job of its own, now with
  the numbers check, and a run of a pull request a newer push replaces is
  cancelled. Locally, `cargo xtask check` is as before.
- **Why:** The owner found CI slow: the one job testing under coverage
  took a quarter of an hour, nearly all of it running the tests on four
  cores; spread over six runners it takes a share of that.

### D-430 The colony is the one game; the engine tests a fixture

- **Date:** 2026-12-17
- **Decision:** The other games are gone: pong, breakout, snake, sudoku,
  castle defense, the dungeon, the idle game, the platformer, the race,
  match three, the ants and the logic gates, with the input plugin, the
  shared `paddles`, `physics` and `camera` systems and the schemas only
  they used. The apps build in the colony alone, and the web app, and
  so the published site's root, runs it. The engine's own tests, which
  ran the logic-gate clock, run `packages/fixture` instead: rings of
  lamps, each lit the tick after the lamp it follows is dark (`blink`,
  with a CPU and a GPU kernel), a tally of the ticks each was lit
  (`tally`, CPU only) that a key press raises, and an appearance. It is
  a dev-only crate, as `test-kit` is; the cli and the inspector take it
  through `run_with`, their built-in plugins and it, so neither ships
  it. The renderer's own tests keep the gates' tiles as test data.
- **Why:** The owner wants the colony to be the one game, and its own
  crates smaller. The NAND was the only system with a GPU kernel, so
  without a fixture the GPU path, `parity` and `--gpu` would go
  untested; the owner chose a tiny fixture over dropping them.

### D-431 The colony in crates that build side by side

- **Date:** 2026-12-17
- **Decision:** The colony is eight crates under
  `packages/games/colony/crates` and the plugin that joins them.
  `colony-core` holds what every system shares: the generated component
  types, words, content and layout rules, the catalogue, tuning, policy
  and minds, and every helper a system calls, its column lists
  (`reads!`, `writes!`) among them. Each other crate holds only kernels:
  `colony-tasks` (think and tasks, and the mind they run), `colony-plan`
  (the plan and its architect, all but the few helpers others use),
  `colony-craft`, `colony-society` (society, roles, practice),
  `colony-mood` (feel, talk, faces, heed, unwind, discover), `colony-body`
  (arrive, injury, slip, wear, burn) and `colony-land` (dig, grove,
  sprout, maps, market). Each exports a `SystemEntry` per system;
  `game-colony` lists them all and is still the one plugin, so the
  compositions and the apps are as before. A crate's tests load its own
  systems through a test descriptor; core's test helpers (its policy,
  its tuning) are under a `testing` feature for the others' tests.
- **Why:** The owner wanted the colony split so that it builds in
  parallel. The seven kernel crates build side by side once core is
  built: a clean build of the colony took 17.5 s and now 11.7 s, its
  tests 20.7 s and now 15.2 s, and a change to one system's kernel
  builds only its crate and the plugin. `think` and `tasks` are one
  function of 7,600 lines, which stays the longest single crate.

### D-432 A seed in the address, and panels a finger can press

- **Date:** 2026-12-17
- **Decision:** The web page starts the colony from `seed=N` in its
  address's query or `#` part, the composition's `seed:` line put in its
  place over the built-in files; without one, as before. The panels'
  scale is reckoned in the screen's points, not its pixels: the web app
  gives the gui the device pixel ratio, and on a dense screen (more than
  1.5 pixels a point, a phone's or a tablet's) text, tabs and links are
  never under two points a font pixel.
- **Why:** The owner wants to start another colony from the address,
  and on a phone the sheet's tabs ("Now", "Mind") were too small to
  press: the canvas is in physical pixels, three to a point, so the
  scale reckoned from them left a tab eight points tall.

### D-433 Blood pools, is scrubbed up, and is unpleasant to see

- **Date:** 2026-12-17
- **Decision:** Blood is drawn by its neighbours: a tile of blood
  reaches an arm to each side with blood beside it, full across at the
  edge, so blood side by side, two by two or three by three, is one
  pool. A bleeding wound leaves a drop where no blood lies, which dries
  in `drop_lasts`; bleeding again where blood lies adds `blood_lasts` to
  it, up to `pool_lasts`, so a body that stays bleeds a pool and a walk
  leaves drops that soon go. Dwarves scrub blood up (`scrub`, a place set
  of the blood on their level), by their care weighed a `blood_care`th
  of a thousand, less the walk; the blood a dwarf at it scrubs is gone.
  Each blood a dwarf sees, of as many as `blood_seen`, lowers its mood
  `saw_blood` a tick.
- **Why:** The owner saw lines of blood everywhere, single tiles that did
  not join, and asked that blood pool, be cleaned up and be disliked.

### D-434 A walker leaves its region from where it stands

- **Date:** 2026-12-17
- **Decision:** The atlas's search over regions weighs the way out of
  the walker's own region from the walker's tile, not from the region's
  tile; out of every other region, from its tile, as before.
- **Why:** The owner saw dwarves early in a run walk all the way round
  the rock east of the hall when they could go straight. The hall's
  region's tile was its east gate, the nearest to the chunk's middle:
  from there the way out north and west looked long and the way east
  free, and the architect went out east to the edge of the map and
  back. Weighing every region from where the way came in instead set
  walkers in a maze turning back and forth between two ways as they
  stepped; the walker's own region alone does not.

### D-435 Blood seen sinks the mood now and then, of two at most

- **Date:** 2026-12-18
- **Decision:** Blood a dwarf sees sinks its mood `saw_blood` every
  `blood_every` ticks (4) for each of as many as `blood_seen` (2), not
  every tick for each of four.
- **Why:** Iteration 165's baseline, the colony as D-433 left it, fell
  to a mean mood of -346/156/-545 over the run on seeds 1 to 3 (895/884/
  908 at iteration 162), the lowest at -1,000 from the first quarter
  hour. A sweep from seed 3's 27,000th tick with each of the mood's
  drains off showed blood the largest: some 28 blood lay about, and each
  in sight took a point a tick, so that a dwarf who saw four sank by four
  a tick, settling far below -500. The mood ebbs back a point every
  `ebb_every` (8) ticks and by a `mood_fade`th of itself: a drain slower
  than the ebb, a point every ten ticks as the dark's, is lost in it and
  never shows; a point every four ticks for each of two settles a dwarf
  who keeps seeing blood near -190.
- **Consequence:** Blood is still disliked, and the more of it the more,
  up to two; scrubbing it up still lifts the mood. The dark
  (`dark_every` 10) is as slow as the ebb, and is felt only by a mood
  already low: a question for a later iteration.

### D-436 A miserable dwarf breaks no thing with water in it

- **Date:** 2026-12-18
- **Decision:** A miserable dwarf that cares little breaks a thing made
  lying by it only if it holds no water, as well as no things.
- **Why:** Seed 1 panicked at the 42,357th tick, water not conserved:
  4,066 gone in a tick. A dwarf lashing out broke a cask on level 6 with
  4,080 water in it (D-423 asked only that the thing hold no things), and
  the water went with the cask, made nothing. The baseline panicked the
  same way at the 171,000th tick.
- **Consequence:** Casks and waterskins with water in them are safe from
  the miserable; empty, they are broken as any other made thing.

### D-437 Clutter seen sinks the mood now and then, of three at most

- **Date:** 2026-12-18
- **Decision:** What a dwarf sees lying about out of place (D-422) sinks
  its mood every `clutter_every` ticks (4), of as many as `clutter_seen`
  (3), by its care, as blood seen does (D-435).
- **Why:** With D-435 and D-436 the mood over the first quarter hour was
  still below nothing (-205 and -323 at the 9,000th and 18,000th ticks on
  seed 1). A sweep from the 4,500th tick with each drain off showed
  clutter far the largest early on (+450 to +900 to the 13,500th): the
  stone a young colony digs lies everywhere before it has stockpiles, and
  each of six things in sight took up to a point a tick from a caring
  dwarf, settling it far below -500.
- **Consequence:** A caring dwarf still minds a strewn hall, a little
  more the more it cares, and a stockpile still a third as much; it no
  longer sinks it to the floor while the colony is young.

### D-438 A mood drifts back by its share of a point, not by none

- **Date:** 2026-12-18
- **Decision:** A mood drifts back toward nothing by a `mood_fade`th of
  itself on the whole: where that is less than a point, it drifts by one
  on so many of each `mood_fade` ticks as its share of a point is, spread
  evenly over them. Before, a mood below `mood_fade` (500) did not drift
  at all, but for the ebb's point every eighth tick.
- **Why:** Iterations 165 to 167 found dwarves held at -499: Torgun, a
  miner below with no lamp, sat at -499 awake for hundreds of ticks.
  `mood / mood_fade` in whole numbers is nothing below 500, so any drain
  past the ebb's eighth of a point a tick sank a dwarf to -500, where the
  drift first began; the moods were near nothing or near five hundred,
  little between. Now a dwarf held down settles where the drain meets the
  drift: half a point a tick holds it near -190, not -500.
- **Consequence:** Moods lie between, as what befalls a dwarf weighs:
  less deep from a small drain, nearer nothing between joys too. The
  dark's point every ten ticks still sinks a lampless miner a little.

### D-439 A mood drifts back by a thousandth of itself

- **Date:** 2026-12-18
- **Decision:** `mood_fade` is 1,000: a mood drifts back toward nothing
  by a thousandth of itself a tick, not a five hundredth.
- **Why:** Once a mood below 500 drifts by its share of a point (D-438),
  the five hundredth weighed when it did not drifts moods between joys
  back too fast: whole runs to the hour fell to a mean of 583/583 on
  seeds 2 and 3 (661/640 before D-438). A sweep from seed 2's 27,000th
  tick of 750 to 2,000 found a thousandth the best throughout to the
  45,000th: mean 899/860/959 (572/479/621 at 500), the lowest
  170/156/264 (-89/17/45).
- **Consequence:** A joy lasts about twice as long, and a drain held
  against a dwarf settles twice as deep for the same pull: blood seen,
  clutter and the dark weigh as D-435 and D-437 left them, a question for
  a later iteration if a run shows them too heavy.

### D-440 The sheet's text the size of the rest; a phone's tabs two rows tall

- **Date:** 2026-12-18
- **Decision:** The panels' scale is the screen's points in steps, times
  its density, with no least scale on a dense screen. On a dense screen
  (more than 1.5 pixels a point) each row of a panel's tabs is laid twice,
  the second blank: a tab is a button two rows tall, either row pressing
  it.
- **Why:** D-432 drew a phone's panels at two points a font pixel at
  least, so the dwarf's sheet stood twice as large as the rest of the
  text on the screen, and the owner asked for it to match. What a finger
  needed was a taller tab, not larger text.
- **Consequence:** On a phone the sheet reads as the other text does;
  its tabs are as easy to press as under D-432, the text in them as small
  as the rest.

### D-441 A phone shows a dwarf's inventory over its sheet

- **Date:** 2026-12-18
- **Decision:** What a picked dwarf carries is drawn left of its sheet
  where there is room, and otherwise over the sheet at its right; its
  boxes, labels and counts are as large as the panels' text, by the gui's
  scale.
- **Why:** On a phone the sheet lies along the bottom the whole width,
  and the inventory, drawn left of it at a size fixed in pixels, fell off
  the screen; the owner saw no inventory there.
- **Consequence:** A desktop's inventory is where and as large as
  before; a phone's sits over the sheet, its text the size of the
  sheet's.

### D-442 What a crafter makes, beside its sheet

- **Date:** 2026-12-18
- **Decision:** While a picked dwarf crafts, a strip under its inventory
  shows its recipe: a box for each thing that goes in, an arrow, a box
  for each that comes out, each with how many if more than one, and a bar
  of how far along the work is. The appearance's `making` says what to
  read (the task that is crafting, the recipe the mind names, the
  recipe's fields of what it takes and makes); a kind with no thing of it
  is drawn by the tile its Stack rule gives that kind (`Scene::icon_of`).
- **Why:** The owner asked to see the inputs and output of a recipe
  while a dwarf works on it.
- **Consequence:** Three in and three out, the most a recipe has, fill
  the strip's seven boxes, as wide as the inventory; on a phone it sits
  with the inventory over the sheet (D-441).

### D-443 Only pooled blood is scrubbed, as a chore below work

- **Date:** 2026-12-18
- **Decision:** A dwarf is offered blood to scrub only where it lies
  longer than `scrub_left` (1,200 ticks, a drop's while): a pool, not a
  drop that dries of itself soon. Blood weighs its care a `blood_care`th
  of a thousand, 200, not 400: a chore below work.
- **Why:** The owner saw dwarves in large clusters scrubbing blood and
  getting little done. A tally of 6,000 ticks from the 27,000th found 784
  looks of "scrubbing up blood (on the way)" and 67 at it: sixteen
  dwarves set out for nine bloods, most of them fresh drops of a wounded
  dwarf walking, scrubbed by another or dried before they came, and the
  scrubbing outweighed a miner's work.
- **Consequence:** 252 looks on the way, 27 at it, from the same
  snapshot. The rest of what they did instead was mostly talking, with
  nothing to do: the weighing architect marks only a few tiles to dig at
  a time (3 for some 30 dwarves, 29 to 48 tiles mined in 4,500 ticks),
  the next question.

### D-444 The architect drafts with its role's bonus

- **Date:** 2026-12-18
- **Decision:** The drafting rule scores an architect's drafting with
  `role_bonus`, as building and felling do a dwarf of their trade.
- **Why:** With dwarves standing about in crowds, the plan marked three
  tiles to dig for some thirty dwarves, 29 to 48 tiles mined in 4,500
  ticks, no room built by the 36,000th tick. The plan wanted drafting the
  whole time, but its progress stood still for 1,800 ticks: the one
  architect felled trees (467) and built (447) rather than draft (343 to
  457), as only drafting lacked the role's bonus. Money was not the
  bound: the budget's settings, swept, changed nothing.
- **Consequence:** The architect drafts while the plan wants it, and the
  miners have rock to dig; it fells and builds between.

### D-445 Blood and clutter seen every eighth tick

- **Date:** 2026-12-18
- **Decision:** Blood seen (`blood_every`) and clutter seen
  (`clutter_every`) sink the mood every eighth tick, not every fourth.
- **Why:** With the colony at work (D-444) the mood fell to 601/593 on
  seeds 1 and 3 (827/774). From seed 1's 54,000th tick, blood off lifted
  the mean by 150 to 240, clutter next. A mood ebbs a point every eighth
  tick and drifts by a thousandth of itself (D-439): a drain settles
  where the two meet, at its pull past the ebb times a thousand, twice as
  deep since D-439 as when D-435 and D-437 were weighed. Every eighth
  tick, two bloods in sight settle a dwarf near -125, a caring one by a
  strewn hall near -60.
- **Consequence:** Blood and clutter are still minded, the more of them
  the more, up to two and three; a drain of a point an eighth tick or
  less is lost in the ebb, so neither may be paced slower.

### D-446 The architect wants to draft more than other work

- **Date:** 2026-12-18
- **Decision:** Drafting scores `draft_eager` (200) more than the
  architect's other work.
- **Why:** With D-444 and D-445, a tally of 6,000 ticks from seed 1's
  54,000th tick still found 1,684 looks talking of some 5,700, every one
  of them a dwarf with nothing better (chat at -4). The plan wanted
  drafting, the architect went to its table now and then, and no spell
  was ever done: its progress stood at 6 of 60 while it felled trees on
  the surface (440) rather than climb three levels down to draft (388).
  Every miner's work waits on that plan.
- **Consequence:** The architect drafts while the plan wants a step,
  climb and all; its other work comes between spells.

### D-447 Lamps that hold three times the fuel (not taken)

- **Date:** 2026-12-18
- **Decision:** Not taken: `lamp_fuel` stays 6,000.
- **Why:** With the colony at work (D-446), a young colony's mood dipped
  (seed 2: 401, 149 at the 9,000th and 18,000th ticks). From seed 2's
  27,000th tick the dark off lifted the mean most steadily (728/719/693
  against 713/534/486), and dwarves walked often to refill their lamps.
  Lamps of 18,000 gave whole runs to the 54,000th tick a mean of 609/568/
  542 (643/509/555) and tiles 720/932/675 (979/698/876): no better than
  the noise between runs.
- **Consequence:** The dark of a young colony at work is still a drain;
  a lamp's fuel is not what holds it.

### D-448 An upset stomach is no cut

- **Date:** 2026-12-18
- **Decision:** A mushroom eaten raw harms the stomach by 7
  (`upset_food`), below `injury`'s `cut_at` (8), not by 10. A test holds
  both upsets below a cut.
- **Why:** A young colony at work was gloomy (iterations 172 and 173),
  some 100 blood on the floor of seed 2 at the 27,000th tick. Of its 19
  wounds, 15 were cuts on stomachs: D-340's harm of 10 for a raw mushroom
  passed `cut_at`, and D-427 made it a cut, which bleeds on the floor
  every `bleed_every` ticks till it heals. A colony living on wild
  mushrooms bled from its stomachs, sank seeing it, and walked to scrub
  it. Neither mining accidents nor the miserable's blows (both swept)
  were the cause.
- **Consequence:** A raw mushroom still harms the stomach, a bruise; from
  the same tick, blood fell from some 100 to some 20, and the mean mood
  at the 36,000th tick rose from 486 to 793.

### D-449 A tile several are headed for is the first's

- **Date:** 2026-12-18
- **Decision:** Of the dwarves headed for one tile, the first by slot
  has it (`choice::claimed_by_another`), as D-133 had it for rock; the
  claims by tile keep only that first slot, not how many.
- **Why:** D-427 let a miner set out only for rock nobody else is
  headed for, and read a tile two were headed for as neither's. Both
  turned from it, the claims were gone the next tick, and both chose it
  again. In seed 1 at the 108,000th tick each dwarf changed its task
  some 12 times a minute, mining to hauling and back, to stocking a
  supply and back, and 3,542 looks of 6,000 ticks were "stocking a
  supply (on the way)" against 210 at it.
- **Consequence:** The changes of task halved, to some 6 a minute. In
  whole runs to the 108,000th tick (base iteration 174's) the mean mood
  over the run was 857, 789 and 798 (base 825, 798, 774), the lowest on
  average 452, −81 and 183 (220, 101, 75); seed 2 lost a dwarf at the
  99,000th tick, frozen a step from a pool with a cask in its hand (not
  yet understood), and seed 3 had one at −1,000 at the end.

### D-450 Which loads are asked for, once a tick

- **Date:** 2026-12-18
- **Decision:** `tasks` works out once a tick which loads a workshop or
  the treasury asks for, which kinds a store asks for, and which haulers
  carry an asked load, before the dwarves think, not by each dwarf of
  every load.
- **Why:** With some 500 stones lying about and 120 dwarves, each
  looked up every load's asking store, its recipes and its fullness,
  twice: thinking took a tenth of a second a tick, and a colony at work
  played at 4 ticks a second.
- **Consequence:** Nothing the dwarves do changes. That colony plays at
  59 ticks a second, and three runs side by side to the 108,000th tick
  took 1,139 to 1,445 seconds (base 1,501 to 1,823).

### D-451 Rock marked to keep miners busy, and an architect weighing less often (not taken)

- **Date:** 2026-12-18
- **Decision:** Not taken: (1) `weigh_every`, the weighing architect
  weighing a piece of its options every fourth tick, as its survey was
  a fifth of a tick's time; (2) `keep_busy`, rock marked to dig beside
  the step weighed, a corridor, a prospect or the hall widened, while
  less is marked than the colony has dwarves.
- **Why:** (1) To the 36,000th tick of seed 1 it built no room (base
  6): each sweep took four times as long, and the rooms waited. (2)
  Marked at every piece weighed, the colony dug 2,604 tiles to the
  36,000th tick (base 485), built no room, and its mood fell to −31
  (base 562); marked once a sweep, late in the run it dug 5% more and
  its lowest mood fell from 52 to −129. The idle crowd it was for was
  mostly the crowd's churn (D-449); what is left of a late colony's
  idle time is the walk to work far below.
- **Consequence:** The architect weighs a piece every tick, and marks
  as before.

### D-452 A thousand dwarves: what every dwarf asked of all, asked once

- **Date:** 2026-12-18
- **Decision:** What does not depend on the dwarf asking is worked out
  once a tick, or kept while what it is made of is the same:
  - **The plan:** a dwarf shut in (D-385) is found by flooding each
    level once from its water and stairs (`Survey::shut_in`); only a
    dwarf the flood misses walks its own way out. The rock near the
    colony is kept from tick to tick while its chunks are the same
    (`ROCKS`, as D-371 keeps the reach).
  - **Roles:** the manager weighs every hand against the colony's balance
    worked out once (`trades::change_by`), not a balance a hand.
  - **Thinking and tasks:** the owned things lying loose, by level; each
    dwarf's things by owner; the living by level, for who sees a thief;
    the living counted, for eaters and for hands to carry together.
- **Why:** The owner asked for a stress test of 1,000 dwarves
  (`scripts/worlds.py crowd 1000 FILE`, then the measurement
  `a_crowd_from_a_file` with `CROWD=FILE`). Over 1,800 ticks a tick took
  38.5 ms: the plan 35 ms, as each of its sweeps walked a way out from
  every dwarf; tasks 22 and thinking 15, as each dwarf looked through
  every owned thing and every other dwarf; roles 13, the manager
  counting each role's holders once for each hand, a million counts a
  tick. Timed by hand (no profiler is to be had): each system in parts,
  and each dwarf's turn in parts, one dwarf in fifty.
- **Consequence:** 11.3 ms a tick over the same 1,800 ticks (tasks 8,
  thinking 7, plan 5, roles under 2), the world the same to the word
  (its checksum unchanged). What is left is spread: talk, perceive and
  feel some 5 ms each, reading thousands of memories, regards and bodies
  into maps every tick. A test holds that the flood finds the dwarf shut
  in that each dwarf's own walk found.

### D-453 Tile sets as bit grids, rows grouped by counting, keys hashed quickly

- **Date:** 2026-12-18
- **Decision:** Three lookup structures for what a tick reads in bulk:
  - **`TileSet`** (common components): tiles as a bit a tile, a row of
    words for each `y` on each level. The survey's rock is one, kept from
    tick to tick (D-452), copied as words, not as a tree of nodes; the
    flood for dwarves shut in (D-452) marks the tiles it reached in one.
    It iterates level by level, row by row, not in a sorted set's order:
    the rock is iterated only where order does not matter.
  - **`Grouped`** (common components): the rows of a column by the slot
    they name, built by counting, each group in column order. Talk and
    feel group what each dwarf heard, remembers and feels by it, where
    each built maps of lists; talk asks whether a listener heard a thing
    from the speaker of the listener's own few sayings, not of a set of
    every saying heard.
  - **`KeyHasher`** (colony core): a quick, deterministic hash for the
    keys of what is kept from tick to tick (D-371): the work, the reach
    and the rock.
- **Why:** The owner asked for the three redesigns D-452 left: the
  survey's rock and its flood without sorted sets, the rows by owner
  read without rebuilding maps, and the survey worked out less often.
  The survey's dear part, the rock, is kept while its chunks are the
  same; the rest of it is under a millisecond and its pieces depend on
  what changes every tick (where the dwarves stand, the marks).
- **Consequence:** Over 1,800 ticks of 1,000 dwarves, the world the same
  to its checksum: the plan 5.2 to 3.9 ms a tick, talk 5.3 to 3.9; the
  tick 11.3 to 11.1 ms. The tick hardly moves, as `tasks` and `think`
  (8 and 7 ms) set it: of those, the dwarves' own turns are some 2 ms;
  the rest is what they share, the links of every thing and which bodies
  live, worked out once a frame and waited on by every system (some
  1.3 ms), and the view, the ground and the work (some 3 ms). Making
  those follow the changes of a tick, not be worked out again, is the
  next step.

### D-454 Lamp oil in barrels, carried to the torches in cans

- **Date:** 2026-12-18
- **Decision:** The owner's: lamp fuel is made and carried, as water
  is. Lamp oil is a liquid (`Oil`: an amount and the most, each a tick
  of burning) in vessels whose kind says what they hold (`Oils`, and
  whether made full):
  - **Pressed:** the miller presses three lampnuts into a jar of lamp
    oil (4,500), worth pressing while a barrel has room for it. Lamp oil
    is no food, as nut oil is, which the miller still presses for lit
    lamps: the lampnuts' energy is left in mash (D-145), and the water
    they held stays in the jar.
  - **Kept:** a barrel (45,000, a place for two things) lies on a
    stockpile, the colony's, never bought for a chest. A jar carried into
    it is poured in and gone once empty, its water spilt by the barrel,
    as the water is kept (D-79): the first runs, which poured out nut
    oil, lost a jar's water and energy and stopped. The carpenter makes barrels of
    planks, or banded with iron, two in the colony.
  - **Carried:** an oil can (9,000), of planks at the carpenter's, two
    in the colony; one of copper sheet at the anvil took the bars the
    smith would mint. Empty, a hauler carries
    it into a barrel with oil, where it is filled; full, out of the
    barrel to a torch burnt half down, where it is poured in; empty
    again, back to a barrel.
  - **Lamps:** a dwarf whose lamp is low refills it at a barrel of oil
    (`refill its lamp`, places `oil`, the barrel's oil its `fuel`), or at
    a lit torch as before, the nearer: weighed at half at a torch, a dark
    lamp lost to mining where no barrel held oil.
  - **Asked for:** a dwarf whose lamp is low, with no barrel holding oil,
    asks aloud for lamp oil first of all it wants, though nothing presses
    it yet, and the architect builds what does; the apothecary presses it
    too, where a millstone's granite is not to be had. Lampnuts to press
    are carried to it, food though they are.
  - **Groves:** the owner's, wild lampnuts being too few and eaten. A
    lampnut lying on the surface is sown where it lies (`sow`, places
    `seeds`, a woodcutter's work sooner) while a barrel has room for lamp
    oil and the colony has fewer lampnut bushes, sown or grown, than a
    `grove_share`th (10) of its dwarves. A seed sown (`Sown`) gives its
    energy and water back to the earth, `sow_rot` a tick, in `energy`
    and `water`, as both are kept (D-79); empty, it takes root a few
    tiles off where a sapling could be sown, a sapling of the tree its
    kind plants (`Plants`): a lampnut bush, which grows as trees do,
    bears lampnuts and sows more bushes. A seed sown is nobody's food or
    load, grows no more from the earth, and taken up from where it lay
    is sown no more.
  - **Not kept from the table** (tried, not taken): lampnuts no food
    while a barrel had room for oil. Seed 1 went hungry, its mean mood
    to 526 (774 without); the dwarves eat what the bushes bear, and the
    press gets what is left, more as the groves grow.
  - Torches still burn a log or a lump of charcoal hauled into them, the
    owner's choice: both fuels.
- **Why:** The owner asked for fuel the dwarves produce and keep in
  barrels, lamps refilled from them, and torches refuelled with a can
  carried from them. A liquid kept as water is, poured from vessel to
  vessel, is physical where countable measures would not be, and the
  hauling of loads into containers carries the jars and the cans, as it
  carries logs into torches.
- **Consequence:** Three seeds to the 108,000th tick (base D-453's):
  mean mood over the run 774, 907 and 884 (857, 789, 798), the lowest on
  average 8, 402 and 300 (452, −81, 183), none dead (base one). Every
  colony makes its two barrels and two cans and builds a millstone or an
  apothecary on its dwarves' asking; lampnut bushes stand by the end (19,
  2 and 6 on the three seeds), and the press gets what the dwarves do not
  eat of them: a jar pressed is poured into a barrel and drawn off at
  once by the many lamps low, so a barrel seldom holds oil for long, and
  the torches mostly burn logs. Scene tests pour a jar into a barrel,
  spilling its water, fill a can at it, pour a full can into a torch,
  refill a lamp at the barrel, and sow a lampnut that takes root a
  lampnut bush.

### D-455 Ten thousand dwarves, a map nine times as wide, and a view that keeps up

- **Date:** 2026-12-19
- **Decision:** The engine, the colony and the view reworked so that a
  crowd of ten thousand plays, on a wider map, and is drawn without the
  drawing being what it waits for.
  - **The map is the world's own.** A world file may give settings
    (`settings: {...}`), over the composition's settings files and under
    a system's own: what is true of that world and not of the game. Every
    world `scripts/worlds.py` makes says how wide and high it is. The
    colony's map is 120 by 90 (`width`, `height` in the tuning, the
    owner's choice of 80 by 60, 120 by 90 and 240 by 180), its camp, laid
    out as before on 40 by 30, in the middle, with the first way down on
    the camp's ground and outcrops over the rest; a scene's cavern and a
    small crowd's stay 40 by 30, a crowd of a thousand 120 by 90, of five
    thousand 240 by 180. `scenes/camp.ron` is the colony on its camp's
    ground alone. A row of a chunk with no bit set is left out of the
    colony's and the crowds' files.
  - **The view.** The appearance names the settings that size the tiles
    drawn (`sized`) and what the view starts on (`start`: the named
    dwarves and fifteen tiles each way). A scene is drawn anew once a
    tick, not once a frame, rule by rule over each rule's own column. The
    bar's figures are read from their columns at once, and a world's
    links are sorted once and kept while the column is the same, word
    for word, by readers that ask for them only when they need them.
  - **Following the engine.** A tick that spawns or takes away sends its
    commands (`Delta::Changes`), which the app plays on its copy, where
    it sent the whole state; values are written straight from the
    world's columns and read straight into the copy's, in room kept from
    call to call. With more commands waiting than the world has
    entities, the whole state is sent.
  - **The engine.** A thread waiting on what another works out lends its
    core to it (`cores::Once`, in a world of 65,536 entities and more);
    what a tick may undo is copied side by side.
  - **A crowd's tick.** Links kept packed and read in runs side by side,
    a body's parts by a climb from each part; places filed in runs;
    stacks settled only for kinds that stack; the rock a miner may dig by
    region, and whether any is free, worked out once; who stands near
    whom from summed tables and areas; bonds by who holds them. A first
    regard is made only if it would be among the strongest a dwarf keeps
    (those held win ties): before, a crowd made and dropped thousands a
    tick.
  - **What a wide map cost each tick, whoever lives on it.** The groves
    counted by the kinds of tree that are groves, found once; the ground
    worked out again only on the levels a row or a solid thing differs
    on, and the reach kept level by level while its ground and marks are
    the very same; the walkers' terrain brought up to date chunk by
    chunk; the flood for dwarves shut in stopped once it has reached
    them all; the chunks' places and the patches laid out kept between
    ticks; a level's tiles nearest first listed as they are asked for,
    and rooms tried only by the floor the colony reaches.
- **Why:** The owner asked for an engine and a colony that carry ten
  thousand dwarves on a larger area, and a view that is no bottleneck.
  Measured with ten thousand in a cave 240 by 180: the tick took 178 ms,
  most of it in what every dwarf asked of all the others and in tables
  built anew each tick; the app then took 137 ms more to follow each
  tick that spawned anything, and 160 ms a frame for the bar's figures,
  each reader sorting every link of the world. On a wide map with only
  the five founders the tick went from 2 to 27 ms: counting groves
  looked at every recipe for every tree, the walkers put every chunk in
  its cell twice a tick, and the ground and the dig sorted every chunk
  of 256 levels to find the one that had changed. The size is a setting
  of the world, not of the game, because scenes, played by the tests and
  on the web, are caverns of their own size.
- **Consequence:** Ten thousand dwarves in a cave 240 by 180, after 400
  ticks: 178 ms a tick before, 76 ms now, 13 ticks a second (the game
  asks 15): the systems side by side take 53 ms, `tasks` the longest (52,
  the dwarves' own turns some 35 microseconds each), then `feel` 45,
  `think` 37, `perceive` 35, `hear` 30 and the plan 30; the commands 13.
  A thousand, 10 ms. The app follows such a tick in some 22 ms where it
  took 137; the bar's figures take under a millisecond a frame where
  they took 160, 12 ms with a dwarf's sheet open; the scene is drawn
  anew in 11 ms once a tick, where it took 22 to 33 every frame. The
  founders on the wide map: 3.8 ms a tick while the colony is young
  (1.9 on the camp's ground), and 13 ms by the 9,000th tick (3.1), 11 of
  them the architect; on 240 by 180, 11 ms where it was 27. The colony's
  world file is 11 MB (3 MB before) and loads in 0.4 s. Four seeds fare
  as before on the camp's ground and the first on the whole map (the
  slow test), which plays the whole map only fifty seconds: what systems
  keep between ticks is kept for four worlds at once, and the whole
  map's ticks are several times as long. Three seeds to 36,000 ticks on
  the whole map and, with the same code, on the camp's ground (the
  viewer's `WORLD=FILE` plays a world file in place of the colony's):
  none dead on either; mean mood 615/686/479 against 773/619/743; a run
  13 minutes against 3. The wide map is slower than was told the owner
  when the size was chosen (twice, measured on a young colony): four
  times and more once the colony has dug in, nearly all of it the
  architect.
  The 1,000-dwarf crowd's world is the same to its checksum through all
  of it but the regard rule; the colony on the camp's ground is the same
  to its checksum after 18,000 ticks. What kept state does is put at
  once: a first cut of the ground's kept levels took what they were made
  of before the levels were built, and a second system asking in the
  same tick was given last tick's ground; the test that plays a world
  kept and anew side by side found it under load. Scene tests edit scene
  files as text, so a scene's rows are all written. The architect is now
  most of a small colony's tick on the wide map (its survey, its room
  placing and its pricing each look at the known ground): the next step
  there.

### D-456 The architect on a wide map: what it worked out anew each tick, kept

- **Date:** 2026-12-19
- **Decision:** Three things the architect's survey worked out each
  tick, or for each option, are kept from tick to tick while what they
  are worked out of is the very same:
  - the walk blocks are fetched over from the mason's bench, a field
    over all the known ground, now one of the fields the plan keeps
    (D-245): it was worked out anew for every option priced;
  - the floor the colony reaches on each level (`reached_kept`), kept
    with the rock, air, solid things, known ground, marks, stairs and
    table it was flooded from;
  - the ways the fields are worked out over, kept with the rock, air,
    solid things and stairs.
  Two tile sets with the same rows are told equal at once.
- **Why:** The owner kept the 120 by 90 map and asked for the architect
  next: with the founders at the 9,000th tick it took 11 of the tick's
  13 ms there (D-455). A quarter of that was the mason's field, worked
  out for each option; a tenth the flood of the reached floor; as much
  again the ways.
- **Consequence:** At the 9,000th tick on the wide map the plan takes
  5.6 ms where it took 10.8, the tick 7.7 where it took 12.9; on the
  camp's ground 1.8 where it took 2.2. The colony's world is the same
  to its checksum on both, and the 1,000-dwarf crowd's. Three seeds to
  36,000 ticks on the wide map took 382 to 514 seconds where they took
  784 to 838. What is left is spread: the survey itself (1.5 ms), the
  places a room fits (1.3), the flood for dwarves shut in (1), the
  level's ground as layouts see it (0.6); each is worked out of more
  than the three kept here, and wants its own look.

### D-457 A lamp is refilled at a barrel, never at a torch, and burns only in the dark

- **Date:** 2026-12-19
- **Decision:** No dwarf refills its lamp at a lit torch: the rule, the
  place and the torch's offer of itself are gone, and a lamp is refilled
  at a barrel of lamp oil (D-454), which stands on a stockpile. A
  dwarf's lamp burns only while it lights the dark for it: awake, below
  the surface, out of every lit torch's light; a torch burns always.
- **Why:** The owner asked that dwarves not refill their lamps from lit
  torches but find fuel elsewhere, as on a stockpile. With that alone,
  at the 32,000th tick of seed 1, 33 of 49 lamps were empty and both
  barrels dry: every lamp burnt a tick of fuel every tick, above ground
  and asleep too, 49 a tick, where a jar of oil, three lampnuts' worth,
  holds 4,500. The torches had been the lamps' fuel, logs by way of the
  torch. A lamp that burns only where it is needed takes a tenth of
  that.
- **Consequence:** At the 54,000th tick of seeds 1 and 2, with 56 to
  63 dwarves, no lamp is empty and none low, where 33 of 49 were empty
  at the 32,000th before lamps burnt only in the dark. Scene tests: a
  torch burnt low is fed a log and a dwarf with a low lamp takes nothing
  from a full one; a lamp burns nothing on the surface, a tick's fuel a
  tick in the dark a level down, and nothing by a lit torch there. An
  empty lamp costs its dwarf nothing
  yet: the dark sinks one out of every torch's light whether its lamp
  is lit or not (D-427, "its own lamp lights its feet, not the way").
  Whether a lit lamp should spare its bearer the dark is the owner's to
  say.

### D-458 Pay is fetched at the coffer, and a dwarf left unpaid grows bitter

- **Date:** 2026-12-19
- **Decision:** A dwarf the colony owes fetches its pay itself
  (`collect`): it walks to the coffer and waits there, while the colony
  has a paymaster, its treasurer alive and awake, with the coffer's key,
  and coins in it; the more it is owed, and the more paydays it has
  waited (`pay_want`, 300 each; 300 once, since D-459), the sooner. The
  treasurer pays those
  come to the coffer, and itself, before its other work (its rule
  weighs `pay_want` more); it carries no pay out to a dwarf at its
  work. An account counts the paydays its pay has been in
  `arrears`: at each payday, one more while the colony still owes it
  pay of a payday before; none once it is owed nothing. A dwarf in
  arrears sinks `unpaid` (4) every `unpaid_every` (10) ticks for each
  payday it has waited, four times the dark's drain at the first, so
  that one left unpaid is miserable within a payday or two, and shoves,
  strikes and breaks things as the miserable do (D-423). A dwarf's
  sheet shows what it is owed, its last wage and its arrears, and the
  viewer's `colony` how many are in arrears.
- **Why:** The owner asked how the treasurer pays wages, thinking it
  falls behind so that many dwarves seldom get theirs; that a dwarf not
  paid be strongly embittered, to the point of fights and breakage; and
  for ways the treasurer could keep up. Measured from the 27,000th tick
  of seed 1 and the 54,000th of seed 2, 26 to 63 dwarves: the treasurer
  spent 47 and 79 in a hundred of its looks "paying wages", on its way
  to one dwarf at a time with a coin or two, wherever that dwarf was.
  It mostly kept up, at that price; a first cut, in which only those in
  arrears came to the coffer, had three of them stand there some 450
  ticks each while the treasurer was off with another's pay. One
  treasurer walking to each dwarf does not scale; each dwarf walking
  its own way to the coffer does, and the treasurer's part is a coin
  taken out and put in a purse. Most dwarves are owed nothing at all:
  food and drink are charged to the account (D-392) and a wage of one
  to three coins a payday goes to that; the colony owed its dwarves 0
  to 8 coins and they owed it 34 to 102.
- **Consequence:** Three seeds to 54,000 ticks on the wide map (`r1` to
  `r3`, against `p1` to `p3`, the same but for the treasurer carrying
  pay out): none dead on either, mean mood 733/651/677 (712/651/743),
  lowest on average 189/179/155 (61/-21/75), 50 to 71 dwarves. At the
  end nobody was in arrears on two seeds, one dwarf a payday on the
  third; over three paydays from there the treasurer was at paying in
  17 of 180 looks, where one carrying pay out was in 142, and the
  dwarves at fetching theirs in 91, a third of that waiting by the
  coffer. Scene tests: pay owed a payday on is in
  arrears, two paydays on two, and none once paid; a dwarf in arrears
  sinks well below one owed nothing, and as far again two paydays in; a
  dwarf owed fetches its pay at the coffer and is paid there, the
  treasurer never leaving the coffer's side, and stays at its work when
  nobody holds the coffer's key. The four-seed test found what
  bitterness does to a colony whose paymaster does not pay: on seed 3
  the treasurer was also the architect, drafted on (`draft_eager`
  outweighed a coin or two of pay), and by the 18,000th tick eight
  dwarves were up to five paydays in arrears, the treasurer among them,
  all at the bottom of their mood, one run dry at four looks. With
  paying before its other work, nobody is in arrears there at the
  9,000th, 18,000th or 27,000th tick, and the mean mood is 770. A new
  treasurer voted in has no key till the old one's is handed on: no
  paymaster meanwhile, and pay waits. A dwarf deep below weighs the climb
  against its pay, and comes up for it when it is owed enough or has
  waited long: till then it is in arrears, and sours. Not done, for the
  owner to weigh: a second paymaster with a key of its own, or a
  coffer on a deep level.

### D-459 More coffers, each with a paymaster, where dwarves wait for their pay

- **Date:** 2026-12-19
- **Decision:** The colony may have several coffers. Its first, the
  treasury's own, is the treasurer's, as before; each other is a
  **branch** (`Coffer.branch`), built at a mark of a new kind
  (`COFFER_MARK`, the build `stone-coffer`, two blocks), of stone, with
  a slot and a lock.
  - **Where one is built.** The architect marks one on a level with no
    coffer, built or marked, where dwarves stand whose pay is in arrears
    (D-458), worth a home's mood to each who waits there; or, with none
    in arrears, where dwarves have their beds, worth the climb to the
    nearest coffer and back it spares each: on free floor nearest the
    first of them. A level nobody lives or waits on gets none.
  - **Who pays out of it.** Whoever carries its key. With nobody grown
    and living carrying it, as when it is newly built, the colony
    appoints the dwarf the others think most of who is not the
    treasurer and carries no coffer's key, and cuts it a key into its
    pack, as it does the treasurer's (D-194). A paymaster pays those
    who come to its own coffer, and itself, as the treasurer does at the
    first (D-458), and fetches its own pay at another like anyone. The
    colony's coins in a paymaster's hand are never pocketed: with nobody
    left to pay them to, they go back into its coffer.
  - **What is in it.** Dues paid in through its slot, by those nearer it
    than another; and what the treasurer carries to it from the first
    coffer: what it lacks of the pay owed the dwarves on its level, one
    walk with the coins of all who would fetch theirs there.
  - **The rest.** A dwarf fetches its pay, and pays its dues, at the
    nearest coffer of any level, the climb weighed, and pay only where
    it is to be had (`pays`: coins in it, and its paymaster alive and
    awake). The treasury is what all the coffers hold: wages are shared
    out of it, the architect's budget counts it, and the mint is asked
    for while none holds a coin. Coins minted and coins found lying go
    to the first coffer.
  - **The wait.** Pay in arrears weighs `pay_want` more with the dwarf
    who fetches it, once, however many paydays it has waited (D-458
    weighed it for each): thirst and hunger come before it.
- **Why:** The owner asked for coffers spread through the colony and
  more paymasters where the colony's need calls for them, told that with
  pay fetched at one coffer on the surface (D-458) a dwarf deep below
  climbs for it or sours, and that a new treasurer has no key for a
  while. A coffer where the unpaid stand, and a paymaster of its own,
  is both: the pay comes to their level in one walk of the treasurer's,
  and whoever holds that coffer's key pays it out whatever becomes of
  the treasurer. Keyed by arrears, not laid out ahead, as the owner
  asked: by need. Keyed by arrears alone, none was built in three runs
  to the 54,000th tick: the dwarves, a level or two down, climbed for
  their pay before a payday passed. So a level where dwarves have their
  beds counts as need too, by the climb a coffer there spares them.
- **Consequence:** Three seeds to the 54,000th tick on the wide map
  (`x1` to `x3`): two to four more coffers built, on the first level
  down and the third to fifth, each with a paymaster; none dead; nobody
  in arrears at any look but one dwarf, one payday, on seed 2. Mean
  mood over the run 596/743/697, lowest on average 23/224/49, against
  733/651/677 and 189/179/155 with the one coffer (`r1` to `r3`): no
  better, the dwarves having been paid in time there too; the lowest at
  the end are newcomers without a home, none of them owed. With each
  payday waited weighed anew (`v1`), seed 1 lost one, six in arrears up
  to seven paydays and the worst mood -840: a keeper seven paydays
  unpaid stood at the first coffer, no water left in it, while five
  waited at the coffer it had the key of. Scene and unit tests: a
  dwarf seven paydays unpaid with no water drinks before it goes for
  its pay; a second coffer
  with no key gets a paymaster, the key in its pack and the lock set to
  it, who pays itself out of that coffer while the first is not touched;
  wages are shared out of a second coffer's gold when the first is
  empty; the treasurer carries five coins from the first coffer to a
  second, empty, that owes five on its level, its own account as it
  was; a mason builds a coffer at its mark, a branch with a slot, and a
  key is cut for it into a dwarf's pack; the architect wants a coffer a
  level away where two wait unpaid, worth a home's mood to each, and
  none on a level that has one. Not done: a paymaster chosen among
  those who live by its coffer, or a second for one that is seldom
  at it; a coffer taken apart when nobody is left near it; the first
  coffer's key handed on at once when the treasurer changes.

### D-460 The architect draws on a frame of squares, and a floor of stone is drawn the tile wide

- **Date:** 2026-12-19
- **Decision:** The architect lays the colony out on a **frame**: squared
  paper laid over the map from its middle, the heart, the squares `frame`
  tiles a side with their lines (four: a square three by three between
  lines one wide), the same on every level.
  - **A bay** stands in a square, the lines the lanes round it.
  - **A room** has a wall of its two across on a line, and one of its two
    down: rooms three wide stand wall to wall, sharing the wall on the
    line; smaller ones in pairs, a lane between pairs.
  - **The avenues**, the two lines through the heart, nothing is laid
    out on.
  - **Beds** set down loose stand in rows, a row to walk on either side;
    **a stockpile** takes a square whole.
  - **A main hall** runs along a row of squares, their whole width,
    before any that cuts across the lines.
  - **Paths of stone** are laid along the lines: the stretch from one
    crossing to the next that is walked most, all of it that is bare.
    Only with no line walked, the tiles walked most, as before (D-426).
  - **Near and even.** A room costs `home_far` for each tile it lies
    from the nearest stair of its level, its dwarf's walks home, both in
    where it is laid out and in what it is worth; and is worth `order`
    more twice over for each room it mirrors across an avenue. A bay is
    worth `balance` for each workshop it mirrors.
  - **Blocks saved up.** An option that takes blocks waits while each
    is worth more to another that lacks only blocks: no more of them
    than the mason's store keeps, and only while a mason's bench stands
    to make them.
  - **Stepping off.** A walker whose own tile has grown solid under it
    steps off it: the first step of a way is a tile it steps to, not one
    that steps to it.
  - **A floor laid of stone** is drawn as flagstones the whole tile
    wide, under everything on it, by the floors laid round it, with a
    rim at the edges (the family `paved`).
- **Why:** The owner asked that the architect lay the colony out "in an
  organized and beautiful manner", and that floor sprites be a full tile
  wide. Until now each layout went wherever it was cheapest among the
  nearest places, tile by tile: bays a tile or two out of line with each
  other, rooms against whatever outcrop of rock spared them walls,
  fifteen tiles from the camp, beds in a clump, paving in patches. An
  order worth a quarter of a room's worth for an edge in line (D-355,
  D-362) tipped few choices. A frame makes the order the paper it draws
  on, not one weight among many: what is built lines up because there is
  nowhere out of line to build it, and the lines left free are streets.
  The weighing stays: which square, which room, when, is still the worth
  for the price. A laid floor was drawn as a thing is, a block sixteen
  pixels wide in the middle of its tile, its neighbours' edges apart.
- **Consequence:** At the 54,000th tick the surface is a town on a
  grid: bays in squares, beds in rows of three, straight streets of
  flagstones from crossing to crossing; the level below, halls three
  wide in a cross with rooms off them. Three seeds to the 54,000th
  tick (`j1` to `j3`): none dead, nobody in arrears; mean mood over the
  run 751/595/691, lowest on average 159/-26/-63, rooms 15/15/19,
  against 596/743/697, 23/224/49 and 25/25/36 before (`x1` to `x3`):
  the mood the same on the whole, and fewer rooms, the blocks shared
  with the streets and a room dearer far from the stairs. Without the
  blocks saved up (`f1` to `f3`), rooms 7/6/12: a stretch of street,
  four blocks, was laid whenever four were to spare. A dwarf died on
  seed 3 with them saved (`h3`), a tree come up on the tile it stood
  mining on, frozen there nine thousand ticks: stepping off, it lives.
  `worlds.py` writes the laid floor's kind into its rule and out of the
  list of things. Unit tests: the frame's lines, squares, avenues and
  rows; a bay in a square; a room near the stairs with its walls on the
  lines, where one far off leaned on a wall; a mirror counted; beds in
  rows and a stockpile a square; a street paved whole along the line
  walked most; a hall along a row of squares; blocks saved up for what
  gains more of each, not past what the store keeps; a walker stepping
  off a tile grown solid. Three scenes of a hall with one square free
  count paving with the workshops built of their blocks.
  Not done: wells, coffers, torches and stairs set by the frame; a
  square kept open at the heart; veins' chambers and widened passages
  on the frame; rooms of one street facing it with their doors.

### D-461 A well looks like a well, and what a dwarf carries is drawn larger and told of under the pointer

- **Date:** 2026-12-20
- **Decision:** A pool whose water is drawn clean, a well the colony
  built, is drawn as a well: a ring of stone round its water, two posts
  and a beam with a bucket over it. A pool of nature's is drawn by the
  pools round it as before. In the inventory beside a sheet, a thing
  whose picture is smaller than its tile is drawn larger, as large as
  fits its box, twice at most, by halves, about the same middle. The
  pointer held over a thing there shows a box by it: the thing's name,
  then every line its sheet has of its own, how many, how worn, what it
  holds, weighs and is worth. Under the inventory no tile is glanced at.
- **Why:** The owner asked for all three. A well was a square of water,
  told from a pond by its size alone. Most things are drawn in a quarter
  of a tile, and in a box a tile wide they were sixteen pixels of
  thirty-two. The inventory showed pictures and counts and nothing
  more; what a thing was took a click through the sheet's rows.
- **Consequence:** `Scene::picture` says where in its tile a tile's
  picture is, from the tileset's bounds; `ui::inventory_boxes` lays the
  boxes out once for drawing and for the pointer; `sheet::details`
  gives a thing's lines. Unit tests: a picture a quarter of its tile is
  drawn twice as large about the same middle, one a little smaller than
  its tile once and a half; the pointer over the hand's box, the pack's
  own and a place in it finds each thing, and over an empty box or
  beside them nothing; a box by the pointer tells of it.

### D-462 A tick worked out in pieces between the frames of a page

- **Date:** 2026-12-20
- **Decision:** A tick has two halves: its systems run on the world as
  it is, each writing its own copy of its columns (`computed`), and
  what they came to is put into the world with their commands
  (`applied`). The first half can be worked out a piece at a time,
  `Slices`: one system's run each time it is stepped, from a world it
  shares and nothing changes meanwhile; the result is the same as the
  tick at once. The engine has `slice`, in its table too (ABI 10): a
  piece of the next tick, and whether that was the last. An input
  pushed while one is under way begins it again; a load forgets it; one
  under way is the first of ticks run whole. The session has
  `advance_within`: a tick due is worked out in pieces for as long as
  the host says the frame has time to spare, one at least a frame, and
  what is drawn moves from when the tick is done, not from when it was
  due. One under way when the next is due, the next waits. Only at a
  pace where a tick spans two frames or more; faster, or several due
  at once, they are run whole. The page gives each frame a share: what
  the last tick cost, spread over the frames between two ticks, and a
  quarter more, between 4 and 40 ms.
- **Why:** The owner saw forty frames a second in the browser, in
  jerks, and asked whether the work could be done without them. A page
  has one thread: the whole tick ran inside the frame it was due in,
  and with forty-five dwarves that frame took 33 to 67 ms, every fourth
  one. Measured in a headless browser at the 33,000th tick: 92 frames
  over 33 ms in 90 ticks. Threads are not to be had on a page without
  headers its host does not send; a worker would need the session's
  every call made to wait for an answer. A tick's systems already read
  a frozen world and are independent of each other: between two of
  them is a place to stop, and nothing is seen half done.
- **Consequence:** With a fixed 8 ms a frame, at the 39,000th tick and
  the normal pace: 75 frames over 33 ms in 207 ticks, from one a tick.
  A tick then cost more than four frames' 8 ms, and was caught up
  whole; so the share follows the tick's cost, and a tick late lets the
  next wait. That, as it ended, was not measured clean: the machine was
  busy with colony runs, and a busy machine's frames are long of
  themselves (`scripts/web-frames.js` in the colony skill measures it).
  Fast-forward, which ran up to 256 ticks in a frame, seconds long once
  the page fell behind, runs as many whole ticks as fit 40 ms, and
  forgets the rest. A system's run is the smallest piece: one
  that takes longer than a frame still holds it up. The desktop runs
  ticks whole, on its cores, as before. Unit tests: a tick in pieces
  comes out as one at once, the world as it was until its last piece,
  its commands and timings with it; through the plugin runtime, with an
  input pushed and a load midway; a session with a piece a frame, time
  to spare, a pause, a step by hand and a stall, the same world as one
  played whole. The page exports `tick()`, the tick shown, to be
  measured by.

### D-463 Dwarves dislike the open sky, and the colony lives two levels down

- **Date:** 2026-12-20
- **Decision:** A world says whether its top level is the surface,
  under the open sky (`sky`, in its settings: the colony's is, a
  scene's cavern is not). There, awake, a dwarf sinks a point every
  `outdoors_every` ticks (7), a little faster than a mood ebbs back;
  asleep, every six as before (D-426). A bed on the surface weighs
  `sky_shy` (300) less with a dwarf while a bed below is free for it
  (the sense `bed_below`, the place sense `open`). And `home_depth` is
  2, from 3: the drafting table, and with it the beds, stockpiles,
  wells and workshops laid out from it, move down once the colony
  reaches the second level.
- **Why:** The owner saw the colony live on the ground level too long,
  and suggested they dislike being outdoors. At the 54,000th tick 21 of
  49 dwarves were on the surface, the table not yet moved. Tried and
  let go: a drain of a point every five ticks awake and three asleep
  halved the migrants, the founders sour with nowhere else to be; any
  bed on the surface weighed 300 less had them put off sleep, every bed
  being there, and wore them out; the home at the first level moved the
  table while five dwarves had three workshops, and they built no
  more. A drain slower than the ebb, a point in eight ticks, sinks
  nobody at all.
- **Consequence:** Once the colony lives below, the beds left on the
  surface are counted no more: a bed is marked below for each dwarf
  short of one there, a must-have, and with it a bed above nobody lies
  in is taken apart, its blocks for the next. Before that last step,
  three seeds to the 54,000th tick (`r1` to `r3`): none dead, alive
  55/67/38, and 36, 37 and 17 of them still on the surface, more than
  before the change (17 of 49): the table had moved, the old beds had
  not. Seed 1 had nine dwarves in arrears up to seven paydays, ten
  waiting at the coffer two levels down for a paymaster elsewhere
  (D-459's open end). With the beds moving, seed 1 (`s1`): none dead,
  63 alive, nobody in arrears, mean mood over the run 685; 31 of 46
  were two levels down at the 36,000th tick, and 49 of 61 on the
  surface again at the 54,000th, 34 of them at mining with no rock to
  go to: where the dwarves are follows where their work is more than
  where their beds are.
  Scene tests: a dwarf on the top level is
  as glad in a cavern, sinks under the sky and faster asleep; a lazy
  dwarf below walks to a far bed in the rock where, in a cavern, it
  climbs to the nearer one above, and sleeps above all the same with
  none below.

### D-464 Rock is dug for its stone while something lacks only blocks

- **Date:** 2026-12-20
- **Decision:** What a block is worth to an option that lacks only
  blocks (D-335, D-460) is what each stone a step's digging leaves is
  worth too, as each block a room taken apart gives back is: no more
  stones than the mason's store has room for the blocks of. Rock to
  dig is weighed after the workshops and rooms that may lack blocks.
- **Why:** The owner saw the dwarves move about in clumps, talking, and
  asked that each be kept busy and that they spread through the colony.
  Over 3,000 ticks from the 54,000th, 14% of looks found a dwarf at
  work, 60% on its way somewhere and 12% talking. Nine tiles of rock
  were marked for forty-nine dwarves; twenty-five stood where the last
  rock had been, their task mining and no rock to go to, cooks and
  brewers among the miners, while rooms waited for blocks. A tile of
  rock was worth its stone at what a block takes to make, a third over
  its digging: nearly every other option came first.
- **Consequence:** On seed 1 with the home two levels down, before the
  store's room was counted: 948 tiles mined by the 45,000th tick for
  708, forty-five dwarves for forty, and three rooms for nine, the work
  the budget allows gone to digging for blocks the full store had no
  room for; so only as many stones count as it has room for. A dwarf
  with no rock nobody else heads
  for still stands at mining; hands idle with nothing marked and no
  block lacking are idle still. Unit tests: a hall worth less than its
  digging is dug once a workshop lacks a block, each stone a block to
  it; with room in the store for four, four count; full, none.

### D-465 Masons smooth the rock of a room's walls

- **Date:** 2026-12-20
- **Decision:** The architect offers, for each room there is, the rock
  standing round it as its walls, not smoothed yet nor marked, to be
  smoothed (`SMOOTH_MARK`, the build `smoothed-wall`, no blocks): worth
  the finer look to the dwarf who sees it, as a wall built is, for a
  build's work on each tile. A builder, a mason sooner, works at it
  from beside it; done, a `smoothed-wall` lies on the rock, and is
  drawn as a built wall is, by the smoothed rock, walls and doors round
  it, in the cave's own stone (the family `smooth`).
- **Why:** The owner asked that masons smooth the rock walls of rooms.
  A room dug had rock as dug round it, whatever the colony's wealth,
  where one built on open ground had walls of dressed stone; and a
  mason with no block to lay had nothing to do.
- **Consequence:** Unit and scene tests: the rock round a room dug,
  but for its doorway, is offered to smooth, for its work and no block,
  less what is smoothed or marked; a mason smooths a tile marked, once.
  Not done: the walls of halls and workshops' bays; rock smoothed that
  is dug away later, which a room's ring is not.

### D-466 The followed view dragged aside, its aim on what moves, wells apart, and sprites paced by the ticks that come

- **Date:** 2026-12-20
- **Decision:**
  - **Aside.** Dragged while it follows, the view stays as far off what
    it follows as it was dragged (`Ui::aside`), and follows on from
    there; following let go or taken up again, it looks at the middle.
  - **The aim.** An appearance's aim may name the entity a thing is
    headed for (`toward`, the colony's `Mind.aid`). While that one is
    alive, on the level headed for and within a tile of the tile headed
    for, the frame and the dots to it are drawn where it is drawn
    between the ticks.
  - **Wells.** A well is built `well_apart` tiles (8) or more from
    every well the colony built on its level.
  - **Making.** The pointer over a thing that goes into or comes out of
    what a workshop makes shows its kind's name, how many, and the
    lines the things' sheet has of the kind itself.
  - **The pace of what is drawn.** With ticks worked out in pieces
    (D-462), what moves is drawn over as long as the last tick took to
    come since the one before, if that was longer than a tick's
    interval, four intervals at most.
- **Why:** The owner asked for the first four, and saw the dwarves on
  the surface walk in lockstep about the 39,900th tick. Dragging did
  nothing while following: the view was put back on its dwarf each
  frame. The aim was the tile its dwarf was headed for when it chose,
  which one walked up to had left. Each new well went on the free tile
  nearest the drafting table, beside the last. What a workshop made
  showed pictures and counts alone. And the lockstep: in the colony's
  own ticks the walkers' steps are not in time with each other (at the
  39,800th tick, thirteen walking on the surface, their waits spread
  over every value); but a colony too large for the page to keep its
  pace has ticks come later than their interval, and each sprite ran to
  the end of its step in the interval and stood till the next tick
  came, all of them at once.
- **Consequence:** Unit tests: a drag while following moves the view
  off its dwarf and it stays so; an aim names one a tile off and is
  drawn there, not one two tiles off, gone, or with no name; a well
  goes two tiles from one counted, not beside it, in the ladder's plan
  and the architect's; the pointer over what goes in and what comes out
  is told of each, over the arrow of nothing; a kind's lines by its
  number; a tick come late is drawn over as long. Not seen in a
  browser by me: the owner's own run is the test of the lockstep.

### D-467 No bed shared, a deal handed over and shown, the colony dug down first and spread through the cave

- **Date:** 2026-12-20
- **Decision:**
  - **A bed is one dwarf's.** A body asleep claims the tile it lies on,
    before any dwarf headed there (`choice::claims`); and a dwarf does
    not lie down in a bed that is another's, one headed for it before
    it or asleep in it.
  - **Beds apart.** A bed set down loose stands `bed_apart` tiles (2)
    or more from every bed on its level, floor between them; on the
    frame, at every other tile of every other row. A bedroom's beds
    are its pattern's, side by side where it has two.
  - **A deal handed over.** While a seller hands a ware over, the hand
    that holds a thing held in both hands puts it down first, and its
    hands that hold nothing take nothing up but the ware
    (`choice::handing_hands`).
  - **A deal shown.** An appearance may tie two entities (`ties`): a
    dotted line from each entity whose field has one of the values
    named to who carries the thing another field names, and that
    thing drawn sliding along the line, once every twenty ticks. The
    colony ties a dealing dwarf to its seller in gold, the ware
    sliding from seller to buyer. `worlds.py` keeps the number of the
    dealing task in it.
  - **Making named.** The panel of what a workshop makes is headed
    "making" and the name of what it makes, as much as fits.
  - **Down first.** Under the open sky, till the colony has dug down
    to the level it is to live on (`home_depth`), the way down is a
    must-have as soon as the store has a stair's blocks. Once stairs
    whose feet the colony has seen lead down to that level, the plan
    is drawn from the foot of the one nearest the drafting table
    (`plan::seat`), though the table still stands above: the first
    stockpile, beds and workshops below are laid out there, and the
    table follows as before (D-426).
  - **Through the cave.** Living below, the architect takes ground
    down there it has not seen for the rock it is, and lays rooms and
    bays out into it; and it lays workshops out at the foot of every
    stair the colony reaches and in line with the workshops of every
    level below, not on the table's level alone.
- **Why:** The owner asked for all seven. Two dwarves were found in one
  bed at the 18,000th tick: one had lain down and, the tick before it
  fell asleep, thought of a haul; it slept on with its destination at
  the haul, so the bed read as free, and the next to tire lay down in
  it. A buyer stood "dealing" for 1,500 ticks: its seller held its pick
  in both hands, and reached for the ware in its pack with its other
  hand, which takes nothing while the pick is held (D-342); both
  stood. The colony lived on the surface for half an hour of play (no
  level below reached at the 27,000th tick), then moved; and below,
  everything stood on the table's level and the two beside it. A
  first try at laying rooms out into unseen rock from the start sent
  the five founders down every passage the world was made with, to
  rooms four levels apart, and their mood fell to -297 by the 4,500th
  tick: so only once the colony lives below. A first try at keeping
  every block for the stairs is not kept: a stair's blocks are aside
  as it is (D-150).
- **Consequence:** The default colony reaches the third level by the
  6,000th tick and lives on the second from then (before, the surface
  till the 30,000th). Unit tests: the claims of two headed for a tile
  and of one asleep on it; a seller's hands with a pick held, both
  free, and the ware in hand; a kind held in both hands; the seat by
  stairs seen, not by a cave's, nor with a level between unjoined; the
  way down a must-have while settling, once it has its blocks; unseen
  rock taken for rock only living below; workshop places at the feet
  of stairs reached and by workshops below; beds two tiles apart, in
  the ladder's plan and the architect's; ties found and drawn, and a
  panel's long heading cut to its width. A scene of two tired dwarves
  by one bed holds that only one lies in it; it passes without the
  change too, the fault having shown only in the colony. A shell test
  draws ties through the view. Open: a site that waits for raw stone
  while the mason has dressed every stone holds the plan up (a kiln's
  four stones, for twenty minutes of play in one run), and most of a
  grown colony still stands talking between the architect's steps.

- **D-468: every name in a mind's formulas leads to what it is.** The
  owner asked that a name such as `thirst_empty`, in how a task is
  weighed, be pressed to see what it is and its formula.
  - The wiki's page of a mind links each name in a formula to its row
    on the same page: what the mind makes of what it senses, with its
    own formula, itself linked; what it senses of itself and of a place;
    a setting, with the value it is set to; and a task's name to the
    first rule that offers it. Only the words a mind reads are listed.
  - Each sensor, place's sensor and setting in `vocabulary.ron` has a
    comment of its own, and so has each sense of the minds: the page says
    what they say. A test follows every link, and fails on a row that
    tells of nothing.
- **D-469: dwarves are female or male.** The owner asked that they look
  different, and that only a female and a male have a child.
  - A component of its own, `Sex`, on every dwarf, drawn as it comes by a
    roll after its nature's, so that natures draw as they did; the
    founders' take turns, three females and two males. A child's is one
    or the other as likely.
  - A child is born to a female and a male fond of each other; before,
    to any two. The female is its mother, and it is born where she is.
  - The names the appearance lists take turns, a female's and a male's,
    and a newcomer has the first unused that fits it.
  - A female has her hair in braids under a band, no beard and a skirt,
    in every pose, asleep and in bed, in the same five looks. A rule's
    `variety` may have another after it, `then`.
- **D-470: a recipe is watched in a world no larger than it needs.** The
  owner asked that the wiki's demonstrations lose the rock round them.
  - A scene may say it is `tight`: its world is as wide and high as its
    map, 14 by 7 for a recipe where it was 40 by 30, on one level, as it
    had been. The view frames all of a world when what it would frame is
    most of it, and never past a world's edge.
  - The card at a scene's end stands in the corner, not over the scene.
  - The other scenes, whose tests name places by their tiles, keep the
    cavern of 40 by 30.
- **D-471: a phone held upright.** The owner asked that the page work
  nicely on a phone, nothing over another, and all of it within a
  finger's reach.
  - Under the canvas, one row of seven buttons where there were three
    rows: pause, a level up or down, the menu, and, by whether anything
    is looked at, slower, faster and fit, or back, follow and close. The
    menu has a button for every board, map and graph, for the time, the
    zoom, saving, loading, replaying and help: before, a finger could
    open no board or map at all. A test holds that each has its button.
  - Text pressed with a finger is larger (1.4 points to a pixel of the
    font, in whole pixels), and tabs, links and a panel's close box are
    two rows tall. Whether a screen is pressed with a finger is asked of
    the browser, no longer guessed from its density.
  - On a tall screen one panel at a time, at the foot; the inventory in
    a strip over the sheet; the bar on as many lines as it needs. What
    is picked is brought out from under its sheet, and what is followed
    is kept in the middle of what is left.
  - A press on a thing carried tells of it, as pointing does. A finger
    may slip eight points and still tap (it was four pixels, a point and
    a third on a phone), and finds the nearest thing within 22 points.
- **D-472: the colony's map is 60 by 45.** The owner asked for half the
  size: half as wide and half as high, a quarter of the ground of D-455's
  120 by 90. The
  camp stays in its middle, and it is one setting still. Three seeds to
  the 54,000th tick: nobody dead, 66, 71 and 45 alive, mean mood 773, 747
  and 663, rooms 0, 9 and 33 (on the wide map, iteration 177: 50 to 71
  alive, 733, 651 and 677, rooms 34, 21 and 29); a run of three side by
  side takes some 11 minutes where it took 15.
- **D-473: what is said stands in the world, and text is smaller.** The
  owner asked that a scene's words over a dwarf (going to fetch, picked
  up, crafting) be smaller, hover just over it without hiding it, and
  grow with the world as the view zooms; and that text in general be
  three quarters of its size.
  - What a watch says is drawn by the camera, a letter an eighth of a
    tile high, its middle over its thing's tile and its foot just clear
    of it, under the panels; what would lie over another stands on it.
    On a phone showing a whole scene it is small until zoomed in.
  - Text is drawn at 0.75 (`antwika_gui::FONT`) of what it was, never
    less than a pixel to one of the font's. An inventory's boxes and what
    a finger presses are as large as before: tabs and links are three of
    the smaller rows.
  - A glyph covers as much of each pixel as it lies over, so that its
    strokes are even at a scale that is no whole number; at a whole one
    it is as sharp as it was.
- **D-474: a dwarf hops as it sets out for something new.** The owner
  asked for a very slight jump in place before it walks to its next
  target, when it changes task.
  - Drawn only (`hop` of a rule's `facing`): the colony plays as it did.
    It is drawn where it was for four ticks, a quarter of a second,
    rising a sixth of a tile and landing; then along the way it went
    since, half as fast again, till it is where it is, eight ticks on.
    What it carries, and the bubble over it, go with it.
  - None when it is already where the new task is done, none within three
    seconds of its last, so that one of two minds does not bounce, and
    none while ticks are passed over, fast-forwarding.
- **D-475: a dwarf hops as it picks a thing up.** The owner asked for
  the hop of D-474 then too.
  - Told by the hand's `Deed` (`takes` of a rule's `facing`): a thing
    taken off the floor, or out of a store or a chest; not one out of
    its own pack or its other hand, as when it takes out its pick or
    coins to pay with.
  - Whatever it is at, and however lately it hopped; picking up more
    while it hops, it hops once more when it is done. Drawn only.
- **D-476: a dwarf stands a moment with a new thing in mind.** The owner
  asked that it pause after the hop of D-474 before it goes on, as if it
  got a new idea; that it not move as it hops; and that it hop slightly
  higher.
  - The pause is the colony's own, no longer drawn over a dwarf that had
    set out: a `Destination` says till what tick (`hold`) its walker
    takes no step. `tasks` sets it, `muse` ticks as a dwarf turns to a
    new task elsewhere, `take_pause` as it picks a thing up (D-475); the
    view hops a dwarf told a new `hold`, once it stands still. The
    catching up of D-474 is gone, and hops show while fast-forwarding.
  - It hops a quarter of a tile high (it was a sixth), a third of a
    second.
  - None while a need presses, and a new thought no sooner than six
    seconds after it set out for the last. A first try, 16 ticks and two
    seconds between, cost the colony its mood: 559, 489 and 509 on
    average over three seeds to the 54,000th tick, where they had 773,
    747 and 663 before; now 549, 719 and 746, with 56, 63 and 50 alive
    where there were 66, 71 and 45, none dead in any.
- **D-477: digging, building and felling show how far along they are.** The
  owner asked for the bar crafting has. A dwarf's digging says what its
  tile takes in all (`Toil`'s `needs`), and its sheet shows it; and the
  panel beside the sheet that shows what is made shows, of work with no
  recipe, its name and the bar (`jobs` of the inspection's `making`).
- **D-478: a layer of few tiles is drawn a tile at a time.** The owner
  asked for the drawing to be profiled, and for its worst cost to go.
  - Every rule of the appearance is a layer, 38 of them, and each was a
    pass over every pixel of the screen, whatever was on it: half of
    them had nothing on them, and all but a few less than a tile in
    twenty. What the processor does for a frame, the panels and the dark
    among it, was a millisecond or so.
  - Now a layer with a tile in four or fewer is drawn as sprites, one a
    tile, and one with none not at all (`Renderer`'s `loose`, told again
    as tiles change). Zoomed out past two pixels a tile it is drawn whole
    as before, by its mips; so is one whose tiles are turned by flags.
  - A grown colony underground at 1920 by 1080: 54 ms a frame to 10 in
    software, 1.6 to 0.4 on an RTX 3050. A new one in a browser with no
    GPU, 1280 by 720: 5 frames a second to 37. The picture is the same to
    the pixel: a test holds it at ten views, and five screenshots of the
    colony, before and after, were alike.
  - Left as it is: a sheet and a board open are laid out anew each frame,
    0.4 ms.
- **D-479: a grown colony's tick takes a page a quarter less.** The owner
  asked to go on from the drawing (D-478) to the simulation. A page has
  one thread: a colony of seventy, an hour on, took 50 ms of the 67 a
  tick has, on a fast machine.
  - Told once for all the minds instead of by each: which regions a
    thing offered or a load lies beside and whether the stairs lead there
    (`Way`), what a load weighs, what lies on each tile of the stockpile.
    Asked first of a load whether it can be come to at all. A thing
    another owns is priced only if it is one of the few weighed.
  - A kind is looked up in a list by its number, not in a tree; an
    expression is worked without a list made for it; what a workshop's
    work is wanted for, what tiles fit side by side and a room's own
    tiles are not looked for again and again by the plan.
  - Now 37 ms, 27 % less. Nothing plays otherwise: four colonies played
    1,500 to 3,000 ticks on, and a new one 6,000, are the same to the
    byte before and after.
  - A tick that came due while another was under way was forgotten, so
    that a page with time to spare ran below its pace. It waits now, two
    at the most.
  - On a page slowed to half its speed the colony plays at 13 ticks a
    second for 10.5, drawn 21 times a second for 10.6; to a third, 9.5
    for 7.
  - To measure again: a profile of the page itself, by function, tells
    more than the systems' times of the viewer, which shares its work
    among the machine's cores. Most left: `think` 10 ms, `tasks` 7, the
    plan 7, `perceive` 2.5.
- **D-480: the page's engine runs in a worker, on several threads.** The
  owner asked whether the web app can use more than one thread, and for
  both ways at once: the simulation off the thread the page draws on, and
  each tick shared among threads.
  - The page starts as before, the engine beside the drawing. Meanwhile a
    worker of the page (`engine.js`, `apps/worker`) loads the engine; once
    that says it is there it is sent the state, and the page asks it for
    ticks and follows by the same deltas as before
    (`antwika_runtime::distant`). At most two messages asking for ticks
    wait at it, some 40 ms of work each, so that a pause is soon heeded.
  - If it fails, says nothing for ten seconds or was built from other
    sources (a browser may keep an old file), the page goes on with the
    engine it has, from the state it shows. A scene test played back stays
    on the page: it is small, and looked at after every tick.
  - Threads need memory shared between workers, which a browser allows
    only on a page sent with two headers. GitHub Pages cannot send them:
    a service worker (`sw.js`) puts them on, and the page loads itself
    again once, on the first visit. Where that does not work the worker
    has one thread.
  - A worker cannot start a thread and wait for it. `engine.js` starts up
    to five helpers, leaving a core to the page; they wait for work, and
    `cores::side_by_side` offers it to them through `cores::Machine`
    (`crew.rs`).
  - The allocator Rust has for the web has one lock: with it, eight
    threads were slower than one. `hoard.rs` keeps each thread's freed
    pieces with the thread.
  - The module with threads needs the standard library built with them,
    which a stable toolchain does only with `RUSTC_BOOTSTRAP=1`
    (`xtask`). The compiler warns that a later version will refuse the
    `atomics` flag as it is given now: to look at when the pinned version
    is raised.
  - The colony of seventy, an hour on, in a headless browser on a machine
    of 24 cores: 29 ms a tick on one thread, 15 on two, 11 on three, 9.5
    on four, 8.3 on six, no less on eight. At the fastest speed the page
    ran 83 ticks a second for 30, drawn 36 times a second for 16. Not
    measured on a phone.
  - Nothing plays otherwise: the last tick's changes were the same with
    each number of threads, and a test plays the colony on a crew and on
    one thread, to the same bytes.
- **D-481: bars side by side, and short.** The owner found that a dwarf's
  needs took too much of the screen: a row each, the bar as long as the
  sheet is wide.
  - A bar is eight characters long, and bars that follow one another stand
    in as many columns as there is room for: the six needs take three rows
    beside the map and two on a phone held upright, for six.
  - A bar with a note after it, as a workshop's inputs and outputs have,
    takes as many columns as the note needs. Rest says no more "asleep":
    the task above it says that it sleeps.
- **D-482: a dwarf keeps to the task it took up.** The owner asked that
  dwarves commit to a task once they have decided on it, and do it unless
  they cannot or something needs them at once. A dwarf weighed everything
  anew each tick and turned to whatever weighed `inertia` more: 73 of them
  took up 11,356 tasks in 3,000 ticks, and dropped 8,761 on the way there
  or half done.
  - It keeps to a task till it is done (a rock dug out, a job of work
    finished, a load delivered) or can be done no more: the thing gone,
    the place taken. Then it has `muse` ticks to think of something else.
    Company and play have no end: it goes there, and leaves as before.
  - An emergency gets it away: thirst, hunger or tiredness past
    `pressing`, 300, some way before it is a hardship; one lying spent to
    be fed, a wound to be looked at or tended, its own bad wounds
    (`urgent` in `tasks.ron`). What it eats or drinks it finishes, and
    tired past `pressing` only thirst and hunger get it out of bed.
  - The plan is urgent to the architect. Every miner waits on it: with the
    architect finishing its tree or its wall first, the colony dug half as
    much.
  - A job for one (`alone`) is taken up by one of those who choose it on
    the same tick. Before, every idle dwarf set out for a load just laid
    down, and all but one turned round.
  - To eat, drink or lie down it goes only for what is worth the walk:
    those with nothing to do made for a bed though they were not tired.
  - On the same colony the 73 now take up some 1,800 tasks and drop some
    800, many of those a thing another had finished. The viewer's
    `dropped N` counts them, and says where the time goes.
  - Seven seeds to the 54,000th tick, against the same with `commit` 0:
    none dead either way; 1,165 tiles dug for 963, 18 rooms for 22, 38
    alive for 49, mean mood over the run 550 for 652, at its end 866 for
    903. It was put down to the dark where the miners dig, wrongly:
    counted (D-483), it is that they loiter less by what is beautiful and
    talk less. Neither an earlier meal nor company weighed as a meal is
    changed it.
- **D-483: torches where the dwarves live, walk and work, kept
  burning.** The owner asked for torches where the miners dig, and in
  general where dwarves are living, walking and working. The plan had set
  them where most steps fell, and a miner at its rock, a smith at its
  bench or friends talking take none. Colonies had none or a few by the
  27,000th tick, and their dwarves were in the dark three quarters of
  their time; later most torches were burnt out.
  - The maps count each tick a dwarf is on a tile below, out of every
    burning torch's light, whatever it does there (`dark` in Footfall).
    A torch goes where it lights the most of that time.
  - Where as much as one dwarf's whole time is dark, torches are drawn in
    with whatever the architect sets down next. As drawings of their own
    they took the turns in which walls are smoothed, and half the joy of
    seeing them was lost. Elsewhere one is weighed by its worth, with a
    block to spare for it.
  - Fuel goes to the torch with the least left, off a stockpile too, and
    weighs up to `light_want` more than another load. It is carried though
    something else is asked for aloud: that had stopped it for half an
    hour on end. Each torch burnt low is a log more kept ahead.
  - Seven seeds: in the dark 28 % of the time at the 27,000th tick and
    10 % at the 54,000th, for some 75 % and 35 %; every torch lit. 1,271
    tiles dug for 1,165, 26 rooms for 18. The mean mood over the run, 466
    for 550, is no better, and within what chance moves it.
  - What moves a mood, in points for 10,000 ticks of a dwarf's time:
    beauty some 10,000, blood seen 1,800, the dark 470, 260 with torches.
    The viewer's `dark N` tells the time spent in the dark, and at what.
- **D-484: cuts clot, picks slip less, blood is worth scrubbing, and the
  dark is seven times as bad.** The owner saw blood over the first level,
  asked where it came from and why it lay, and asked for a dark seven
  times scarier, as bad as blood.
  - Over nineteen cuts of twenty were a miner's pick slipping: one tick of
    digging in 500, a cut every eleven tiles, and a cut bled till it
    healed, 3,600 ticks. A miner at work was cut again before that, and
    never stopped bleeding. One tick in 1,500 now (`accident`), and a cut
    clots in 900 (`clots`); a deep cut bleeds till it is tended, as before.
  - Blood weighed below all other work since dwarves crowded about each
    drop (D-443). One takes up a job for one now (D-482), so it weighs
    twice that again (`blood_care` 400); still only pools.
  - The dark sinks a mood 7 points every ten ticks, for one, and the plan
    values light by as much (`light_mood` 700). A place is due a torch
    with the architect's next step once 500 ticks of the dwarves' time
    were dark there (`torch_due`), not a dwarf's whole time: before the
    first torches the founders fell near the bottom.
  - Seven seeds, the same before and after: patches of blood 114 and 66 at
    the 27,000th and the 54,000th tick, now 6 and 5; in the dark 28 % and
    10 % of the time, now 9 % and 7 %; none dead; mean mood over the run
    466, now 350.
  - A mood's points for 10,000 ticks: blood 1,800, now 550; the dark some
    600, 1,400 with few torches. What tells one colony from another is
    beauty, from 4,000 to 17,000, most of it walls smoothed by masons.
- **D-485: a room's walls are smoothed with whatever the architect draws
  next.** Beauty decides a colony's mood (D-484), most of it walls masons
  smooth (D-465), and a room's walls had a drawing of their own only when
  nothing was worth more: in some colonies never. The owner agreed that
  masons should get round to it in every colony.
  - With each step it sets down the architect draws in the rough walls of
    one room, the one the dwarves walk most in, as it does torches
    (D-483). It takes no block, but a mason's work on each tile.
  - Seven seeds, the same before and after: mean mood over the run 350,
    now 522; at its end 565, now 796, the lowest colony at 684 for 238;
    beautiful things lying 156 at the end, now 338. 1,550 tiles dug for
    1,324, 37 alive for 33, 21 rooms for 24. The masons have less time to
    build: 7 workshops for 9, 33 kinds of things made for 36.
- **D-486: no more ticks of a tenth of a second for the plan.** The owner
  wants no lag. In a grown colony the piece of the architect's sweep
  (D-412) that weighs another stair took up to 150 ms in one tick: a
  search over two levels from each place a stair could go.
  - What a stair could spare at the most is reckoned for each place first,
    as if nothing stood in the way; the most promising are searched from,
    till none left could beat the best.
  - Whether a room drawn at a place leaves the floor joined is asked once
    a tick for each place, not for each anchor and draw; and a room's fit
    looks its tiles up in grids, not in sorted sets.
  - Three grown colonies, 3,000 ticks: the longest tick 153, 146 and
    72 ms, now some 32; one in ten took 18, 20 and 12 ms or more, now 12,
    11 and 12; the plan's time down 43, 38 and 7 %. In a browser with four
    threads the longest was 203 ms, now 39.
  - Nothing plays otherwise: seven colonies played on are the same to the
    byte.
  - Left: the plan is still most of a tick where there are threads, as it
    is worked on one. Keeping the ground the colony knows from tick to
    tick made no difference, and was taken out.
- **D-487: as many masons as there is to build for.** The masons were
  short of time (D-485), and the owner agreed the colony should train more
  when there is much to build.
  - Every colony had one mason, always. The marks to build were counted
    as a mason's work, and the hands wanted for it then held to the number
    of mason benches, one, as a trade's are (D-152). What is built is not
    built at a bench: masons are wanted by the share of the work waiting,
    as miners are, and by the time it takes when the manager weighs it.
  - Seven seeds, the same before and after: 4 to 17 masons at the end;
    mean mood over the run 522, now 626, at its end 796, now 832; 43
    dwarves for 37, 25 rooms for 21, 8 workshops for 7, 34 kinds of things
    made for 33; none dead. 1,242 tiles dug for 1,550: those who build do
    not dig.
- **D-488: every trade's hands follow its work.** The owner asked whether
  other workshops and roles were held back as the masons were (D-487), and
  had all five of these made.
  - A trade's hands are held to its workshops, one crafter to each, but
    each *kind* of workshop counted once: two carpenter's benches had one
    carpenter. Every one built counts now.
  - A trade's work is how many times its recipes are to be made, as far as
    there are makings for: before, each recipe once, twenty beds one job.
  - As many trees are felled at once as leave the logs the colony is short
    of, `fell_at_once`, two, the fewest: before, the most.
  - Those who come together bring each the role wanted with the others
    there, by the same weighing as the manager's: before, all the one that
    none had, eight cooks to a colony with no kitchen. `dig_share`,
    `managed_from` and `horizon` are in the tuning, as both weigh by them.
  - A dwarf none of whose trades has work takes up that with the most
    waiting beyond its hands, and lets go first of a trade with no work. It
    could before, but only for a role short of hands, and next to none was:
    the time the work takes says few are enough.
  - What a mason dresses at its bench is held to its benches, one hand to
    each, besides what it builds: counted by the piece, twenty blocks at
    one bench asked for five masons.
  - Seven seeds to 54,000, with D-489: those with no trade that has work
    are 25 of 283, before 111 of 298; none dead. Mean mood over the run
    568, before 626, and at the end 815, before 832; 26 rooms for 25, 7
    workshops for 8, 1,415 tiles dug for 1,242, 36 kinds of things for 34.
    None of it is past what chance gives: hands are not what holds a
    colony back.
  - Played to 36,000 with and without the dwarves changing trades, what
    moves the moods is the same, and with it mood was 781 for 679 and rooms
    15 for 13: it is not what costs mood.
- **D-489: pay goes to who has room for it.** On seed 2 a dwarf died of
  thirst paying wages.
  - The one it paid had a full pack and not a coin in it, so the coins had
    nowhere to go: it stood by with them in hand for 15,000 ticks, the
    treasurer too, and five others waited for pay that never came, as
    gloomy as can be.
  - One come for its pay with no room for it puts down what it can spare,
    its pick first if its belt has no place, till there is
    (`pay_wont_fit`). Who can make none is passed over, the coins put back.
  - Thirst or hunger past hardship outweighs what a dwarf is at with no
    more counted for keeping on at it (`inertia`): the drink weighed 744,
    the paying 658 and that hundred.
- **D-490: dwarves on their way get there.** The owner saw many dwarves
  walking to mine block one another and seem to work out their way anew all
  the time. `walks N` in the viewer counts, by task, the ticks held up, the
  steps straight back and the turns elsewhere of those on their way.
  - **One rock, one miner** (`share_rock`). Every miner with none chose the
    nearest free rock at once; the first by slot had it and all the others
    turned to the next, together, by turns. Of more miners than rock each
    rock goes to the miner nearest it, and the rest do something else.
  - **Rock on another level is claimed.** One bound for it headed for the
    floor beside it, so that nobody saw it taken; it heads for the rock.
  - **A way round, not a corner** (`step_round`). One stood on the way was
    gone round by whichever tile lay nearer as the crow flies, rock behind
    it or not, and the next step led back, for ever; every fourth tick's
    squeezing past never came, a step taking four. One standing still now
    weighs as `past` tiles more, so that the way itself leads round, or
    past it at half pace; two who meet change places; and one going the
    same way is stepped round only with a straight way on.
  - **Nowhere it cannot walk.** What lay by a wall counted as reached from
    its far side: builders stood 300 ticks before a site behind rock, gave
    up and chose the tile beside it. So too things to admire, casks and
    pools.
  - One carrying a cask keeps to the pool it set out for while there is
    water in it, and a load it was sent for is not set down as a burden.
  - Two minutes in seven colonies an hour old (`ja1` to `ja7`): steps
    straight back on the same way 990, now 47; ticks held up 9,390, now
    956; turned elsewhere 2,242, now 924, of the miners 328, now 40. In
    seven others (`ka1` to `ka7`), miners' turns 1,018, now 29, ticks held
    up 9,553, now 1,781.
  - Seven seeds to 54,000, played before the last two fixes (pools shut in
    by rock, and a miner's share before the tile it just dug): none dead,
    mood over the run 614 for 568, at its end 850 for 815, 46 dwarves for
    40, 23 rooms for 26, 9 workshops for 7; most of it within what chance
    gives.
- **D-491: a sleeper lies in its bed, and no bubble is empty.** What the
  owner saw in late colonies.
  - A dwarf asleep is at no task: its `working` is cleared each tick, and
    one not at its task is drawn walking (D-416). It stood in its bed, and
    lay there a tick now and then. A drawing rule says now what it draws
    while a field is set, whatever its pose (`while_set`): asleep, it lies.
  - Word of a thing since eaten, or put with another of its kind, was a
    frame with no picture in it. A rule says what it draws once what it is
    about is gone (`gone`): a bubble of talk.
- **D-492: down, a level every so often, and a mint of copper.** Colonies
  lived on some five levels and on the fifty coins they came with: four
  played to 110,000 ticks had 50 coins still, and 9, 8, 13 and 6 levels.
  - The way down waited for blocks to spare, which are always promised, and
    for its worth, the ore the next level likely holds, little where little
    was found; and a level seen down a stair with no ore about its foot was
    never gone down to. The colony is due a level more every `deeper_every`
    ticks: then the way down is a must-have. Veins, halls and prospects are
    sought first on the levels whose stratum holds the most ores of which
    there are fewer than `ore_kept` lumps.
  - The mint took iron bars and an iron hammer, and iron lies eight levels
    down: none was ever built. It takes copper bars and planks, and it, and
    the smelter before it, come first while there are fewer than
    `coins_each` coins a dwarf, not only while every coffer is empty, and
    whatever the blocks are promised to. A copper bar strikes six coins, not
    three. Charcoal and copper bars are kept in the store of the workshop
    that makes them, for whoever works them: kept by their maker, three lumps
    of charcoal lay in each of fifteen packs, and no smelter was lit. The
    treasury asks for coins while the coffer wants more, so that bars are
    carried to the mint, and the mint is built with the beds, not last.
  - Seven seeds to 54,000: 13 to 16 levels, before some 6; a mint in six of
    seven, 56 to 104 coins there; 44 dwarves, 22 rooms, 10 workshops and 44
    kinds of things made, before 46, 23, 9 and 39; mean mood 618 over the
    run and 825 at its end, before 614 and 850. At 110,000 ticks three of
    four had 74 to 92 coins, and 12 to 24 levels.
  - One tile in a hundred of the rock was ore, in veins of seven: of a
    thousand tiles dug eight were ore. There are twice as many veins a level,
    three times as long, so that one found is worth the finding, and its
    ore is worth `ore_lacked` times more for each kind the colony lacks
    there. One vein is marked at a time, and no way down is drawn before it
    is due but to ore known: with more ore about, another level promised
    more than all else each time, and one colony dug to its twenty-fourth
    and drew no bedroom.
- **D-493: storerooms, each for a sort, with bins and barrels.** The owner
  asked for stockpiles in rooms of their own, each for one sort of thing,
  and for bins and barrels to pack them in.
  - One colony's 106 tiles held 103 things, twelve of them heaps of rock
    salt, and 700 loads lay about: a load went to the first tile free, a
    heap of its like beside it or not. It joins its like first now, then
    goes into a bin with room, then onto a bare tile (`core/src/stock.rs`,
    which the haulers and the plan both ask).
  - Every kind is of a sort (`data/content/sorts.ron`): oils, drinks, food,
    vessels, furniture, tools, jewels, cloth, wood, metal, stone, goods. Below
    the surface, `pile_from` things of a sort with nowhere to go have a
    storeroom dug for it: a square of the frame, all rock, off the hall,
    with a way in from each side there is floor beyond, two at the most.
    Another for the same sort waits till each tile of the first has its bin,
    and there is one storeroom for every `store_each` dwarves at the most:
    with neither, nine were dug before the bedrooms, each leaving more stone
    to store, and the colony grew half as fast.
  - The carpenter makes a bin, or a barrel for drinks, for each tile in use
    without one. Set on a tile it makes room there for eight things, or
    twelve; they lie loose on the tile as ever, so all that finds, fetches
    and eats what lies loose does so still, and are drawn under it. Packed,
    they are no clutter.
  - What is eaten off a stockpile is charged as out of a store (D-318).
- **D-494: another way through.** The owner asked for halls with more than
  one way, so that dwarves are not crammed through the same doors.
  - From the floor walked most, a passage two wide is dug straight through
    the rock, `short_most` tiles long at the most, where it spares those who
    pass a walk `short_walk` times as long, of `short_least` tiles at least;
    or else the passage walked most is widened by a row (D-370). Either is
    drawn in with whatever the architect draws, as torches are: weighed with
    the rest alone, a room was always worth more. A storeroom has two ways
    in where it can.
- **D-495: parts reach their site, and water is never lost.** Found on the
  way.
  - A workshop's parts lay in the stores for an hour: few haul at once, and
    logs for the torches and coal always lay nearer. A part a site waits on
    is wanted as much as fuel for a torch gone dark (`light_want`).
  - A water cask built into an apothecary took its water with it, and the
    world, which counts its water, stood still at the loss. It spills.
  - A workshop is built with a dwarf standing on its site: one lay dead on a
    mint's, and it was never built.
- **D-496: nobody stands or hops at a job that cannot go on.** The owner
  asked why some dwarves kept standing or jumping in place, and others were
  stuck building at the last percent. Each cause was found in a colony at
  tick 54,000 or later.
  - Building. The smooth face of rock (D-465) stayed when the rock was dug
    out, drawn as a wall in the way, and a door there never hung: it goes
    with the rock. A wall smoothed, a bed or a torch waited for everybody
    near to leave, who waited for the builder: only a wall, a well and a door
    wait now, as they alone shut someone in, and not for one who is busy,
    asleep or dead. A mark in the bay of a workshop built since could never
    be built: the plan withdraws it. A builder too laden to lift what lay on
    its site stood there: it lightens its pack first. And work done but not
    finished is no headway: after its patience (D-298) the builder sets the
    place aside for a while.
  - Standing. One hauling any load kept all others from the load it had in
    mind next: only the one at that very job keeps it. Miners chose to mine
    marked rock they could not walk to, or that others had. And a paymaster
    whose dwarf was owed another coin while being paid, or whose other coffer
    was short of more, stood by it for good, and nobody was paid: it pays
    that too. And a laden miner whose pack had no place left stood with its
    pick held to it: it puts the pick down, and unloads.
    Coins in a paymaster's hand with nobody left to pay go back into its
    coffer, and a load that can be brought nowhere is laid down once the
    hauler's patience is over: both were held for good.
  - Hopping (D-476). The opener set down each block it fetched for a stone
    lying there, and the stone for a block. The treasurer paused at each
    coin it took. And of two mason's benches, stone taken out of the one was
    put back in it, over and over. Nor does a dwarf gather off a stockpile
    what it has just put there out of its full pack; and a thing long unused
    in a store, carried back into it, lies there anew, where it was carried
    out again at once.
  - A dwarf that wants for nothing, with no work for it, still stands and
    waits for some.
- **D-497: water runs.** The owner asked for water that flows from tile to
  tile and evens out, over several levels, so that dwarves can drain a pool
  into a lower level, and for air pressure, so that a closed space cannot
  fill from below.
  - What lies on the floor is still puddles, each on its tile (D-216), and
    only the `water` system moves it, making and losing none. More than
    `cling` runs on (`common/systems/src/currents.rs`): it falls through
    holes and down stairs while there is room below, and a fifth of the
    difference runs to each lower side a tick. A tile holds `full`, as much
    as a pool; past that, water standing over a body of it presses it out
    at the lowest tile with room, down a passage or up another shaft, till
    both stand level.
  - **Air** is not squeezed. Water pushes in from below, or out of a body of
    it full to the roof, only where the air can get away to the top level:
    along the roof, up holes and stairs, bubbling through water, and down only
    through tiles not full. So a chamber whose only way in is from a flooded
    passage below it stays dry. What falls in from above changes places
    with the air. Nothing is kept for it: where air can go is asked of the
    ground and the water each time.
  - **Pools** of nature's are `Basin`s, sunk under the floor: those side by
    side stand level, water on the floor runs in, none runs out. A well
    has a wall round it.
  - **Draining.** On a level the colony reaches with no water, where thirst
    strikes, the architect weighs a **cistern** cut under a pool of the
    level above, with the way dug to it, and a **drain** bored through the
    pool's bed, by the walk to water it spares, as a supply's (D-235). A
    float shuts the drain while the cistern is full: without it the spring
    above, which never stops, would have flooded the level for good.
  - A cistern is solid. Four were cut on one level, their marks not counted
    as water there, and one walled in the dwarf who had dug beyond it: with
    water beside it none came to dig it out, and it starved. There is one a
    level now, nothing is dug past it, and none is cut where it would part
    the floor round it (`leaves_joined`).
  - `cling` is 300, half what a mop takes up. At 100 a waterskin's spill
    broke into a dozen films, none worth a mopper's walk.
  - Not modelled: air that gives under pressure, bodies that swim or drown,
    and doors, which hold no water back.
- **D-498: the architect furnishes.** The owner asked for furniture put
  where it is of use: a place to sit and eat, chests and cabinets in the
  rooms for what dwarves own, and decoration on walls and floors.
  - What a kind furnishes a place as is data (`data/content/fittings.ron`):
    a table, a seat, a chest, a hanging, a mat or an ornament. The plan marks
    a place for a kind: one lying about unused, the most beautiful first,
    or one a workshop there can make. It is made and hauled there as a
    workshop's part is (D-414), and set down or hung for good: no load,
    no stock, and nothing else built on its tile.
  - **A dining hall**, a table with seats round it, is an option of its own,
    a seat for every `seat_each` dwarves, below in a square of rock dug for
    it by where they eat. A dwarf not pressed by hunger or thirst carries
    its food to a free seat within `seat_walk` tiles, and is the gladder for
    eating there (`ate_seated`).
  - **A chest** goes in the corner of each room somebody lives in, who buys
    it of the colony there, as before (D-169); **a hanging** on its north
    wall, whose face is seen, and **a mat** on its floor. **Along the halls**,
    where the dwarves pass most, hangings and ornaments `decor_apart` tiles
    apart. These are drawn in with whatever step the architect sets down, as
    torches are (D-483), of each use one waiting for every `fit_each`
    dwarves and one more: weighed with the rest, each so cheap for its
    worth, they would have taken the rooms' turns. Only what is there, or
    can be made at once of what is, is marked for, and not another of a kind
    still waited for: three places waiting for a coffer of limestone that
    nobody had dug left a colony with nothing on its walls. Places nobody
    has furnished are thought of anew every `refit_every` ticks.
  - A thing put to use is drawn a tile large by the shape of its look
    (`data/art/placed.png`), twice what it is lying about, a mat under all
    that stands on it. At the size of a thing a table did not tell from the
    stones round it.
  - A chest on its way to a room is not for sale (`promised`): bought where
    it was made, it stayed there, and seven stood in a heap by the
    carpenter's bench. A dwarf puts its things in its own chest at home
    first, then in the one set out for it there.
  - What hung on rock dug out, or on a wall taken apart, falls, a thing like
    any other.
  - The colony's own coffer is a stone one like any, and was carried off to
    furnish a room: no coffer of the colony's is a part, a load or a ware.
  - Three kinds furnish a young colony, made when a place wants one: a mat
    of a log's bark, a plaque carved of planks and an urn hollowed of stone.
    Before, the first thing to hang wanted a sculptor or a tailor.
- **D-499: a map of desirability.** The owner asked to see which places are
  thought the most and the least desirable.
  - The map (key v, or the menu) tints each known tile of floor green for
    the better and red for the worse, by what being there does to a dwarf's
    mood a tick: the beauty it sees, blood, things strewn, the dark, the open
    sky and wet feet. The `appeal` system works a chunk a tick, by turns, from
    the very settings `feel` works by, which moved to the tuning, so that
    the map says what the dwarves feel and no more. Better and worse are
    tinted by one scale: each by its own most, a trifle bad looked as much
    as the best was good.
  - **Sight below was wrong.** `feel` had only the first level's rock and
    every level's solid things between a dwarf and what it saw, so that one
    in a room below saw what was beautiful, bloody or strewn through its
    walls, and grieved for the dead of another level. It sees its own level
    now, as `discover` does.

- **D-500: a stockpile by the workshops stays.** Two colonies of seven
  stopped building rooms for good at the 27,000th tick, as one had before
  D-497. The architect marks a stockpile down where most workshops are
  (D-421), and the plan rubbed out each stockpile not on the level it is
  drawn on (D-297): marked, rubbed out and marked again, it took every turn
  of drafting. Only those left above that level are rubbed out now.
- **D-501: every level is laid out for areas.** The owner asked the
  architect for a bigger picture: a map of each level with blotches saying
  what each part is for, which should weigh strongly on where things go.
  - The areas are data (`data/content/areas.ron`): living, works, crafts,
    food and stores, each with its share of a level by how deep it lies
    under home, how far from the stairs it likes to be, how loud it is, and
    the workshop zones that belong in it. The `districts` system draws each
    level reached (`core/src/district.rs`): the squares of the frame (D-460)
    round the stairs' foot are dealt to the areas, each grown out from a
    first square of its own, quiet ones away from loud, till it has its
    share. What stands already pulls the area it belongs in to it, so that a
    level built before keeps its sense. It is drawn anew every
    `redraw_every` ticks.
  - A workshop, a bedroom, a storeroom, a dining hall or a bed laid out
    outside its area costs the architect `district` ticks of work, half that
    in a hall nobody has a plan for: a strong pull, but no ban, or a level
    whose rock would not do had been left without.
  - Shown over the map, each area in its colour, with a key.
- **D-502: beds stand where it is calm.** The owner saw beds in halls and
  open spaces, and asked that dwarves dislike them there and sleep badly, and
  that the architect move them.
  - **Din** at a place is the steps taken beside it, as the maps remember
    (D-245), and the loud workshops worked within `loud_apart`
    (`core/src/calm.rs`). Above `din_most`, or with a stranger asleep within
    `bed_near`, a dwarf's sleep is fitful: it regains 3 a tick for 5, and after
    more than `broken_most` such ticks of a night it wakes sour
    (`slept_badly`), not rested. A bed beside one it is fond of
    draws it instead; so does a quiet one.
  - A loose bed goes in a **nook**, one tile dug into the rock where few
    pass, or on floor with rock on two sides, in the living area if it can,
    anywhere calm if not, and only then in a hall. A bed built where it is
    loud, or out of its area, is taken apart and another built in a nook,
    one at a time, while nobody sleeps in it; with more beds than dwarves it
    is only taken apart. That is drawn in with whatever step the architect
    sets down, as furniture is: as an option of its own it lost to bedrooms
    every time, and seven beds stood by the stairs at tick 30,000.
- **D-503: a well gives what is led to it.** The owner asked for wells over
  shafts, into which water has to be led, by pipes, valves and pumps the
  architect plans. Until now the earth seeped into a well as into a spring.
  - Building a well sinks a **shaft** into the rock under it, a basin on the
    level below, walled in by rock that the architect then keeps. The well
    raises water out of it (`Lift`). Neither has any of its own.
  - **Pipes**, channels cut in the floor and walked over, join those beside
    them. A **valve** beside a spring lets water into them, and its float
    shuts it with a quarter of the spring left, so that none is drunk dry,
    and while the shafts are full, so that nothing floods. Water never
    leaves the pipes on the way (`run_pipes` in `common/systems/src/water.rs`).
  - A **pump** stands over a spring of the level below. A dwarf works it by
    hand: its barrel drinks of the spring, as a cask does (D-235), and gives
    that to the pipes. Any dwarf may, a well's keeper sooner. It is built of
    planks and blocks: with a tool's handle in it, five colonies of seven
    waited for good, every handle being somebody's own.
  - The architect plans a well with all that leads to it as one step
    (`plan/src/plan/architect/waterworks.rs`): the site nearest the table
    over sound rock, and the fewest pipes to it from a spring of its level
    over half full; those spent, from a pump, with the way dug to it; none
    below either, a cistern (D-497) first. A well nothing reaches, a pipe
    lost, is joined again. There is one for every
    `well_each` dwarves. The first where the colony lives, and one gone dry,
    are must-haves: with its pipes a well is four times the work it was, and
    weighed with the rest no colony of seven had built one by tick 27,000.
- **D-504: dwarves have ideas of their own.** The owner asked that they may
  depart from the architect's plan, by its methods on a smaller scale.
  - Each dwarf grown up has a turn every `whim_every` ticks
    (`plan/src/plan/architect/whim.rs`). Being content weighs
    `whim_content`; against it, with no room of its own a **nook** to sleep
    in, with one a **thing** for it; by its drive, a **workshop** of its
    trade that the colony lacks; by its care, a **plot** of two tiles a side
    of the crop it relishes; and a miner, by its love of coins, a **way to
    ore** it knows of. It looks `whim_reach` tiles about its home, or where
    it stands, weighs what it finds against the work as the architect does,
    and draws it.
  - What it draws is marked its own (`Owner`): no other dwarf builds or digs
    it, it draws its owner more than the colony's work does, and the
    architect plans round it but does not count its work. One idea at a time;
    one not done after `whim_lasts` ticks is given up and rubbed out. The
    sheet tells the idea it has and how many it has seen done (`Venture`).
  - What is built is the colony's like any other. Blocks are the colony's
    too, and it takes them only when there are some to spare.
- **D-505: what stands by something faces it, and dues go in at the slot.**
  The owner asked for chairs that point at their table, doors that turn with
  the walls beside them, and no queue at the coffer to pay dues.
  - A tile rule may say what it is drawn `toward`: the nearest side with a
    thing of a component (`Toward` in `render-wgpu/src/appearance.rs`), one
    drawing for each way. A door's walls may be rock too (`ground`).
  - Dues drop through the coffer's slot, as they always could; but a dwarf
    that had paid stood on till its next look. It now looks again at once,
    and no more than `pay_queue` wait at a coffer for their pay.
  - A well's keeper takes its coins to the nearest coffer, and empties a well
    that stands beside one without a walk.
- **D-506: hospital beds stand in a ward.** The owner saw them all over the
  place. The architect set one down wherever a wounded dwarf lacked one. Now
  the first is laid out in a room of its own, those after it beside it, and
  there is at most one, and one more for every `ward_each` dwarves. They are
  drawn apart from other beds: an iron frame with a red cross at its head,
  white linen and a green blanket.
- **D-507: what hangs needs something to hang from.** A door with a wall on
  no more than one side comes loose and lies there; a wall the plan has yet
  to build counts. A plaque on a wall shows its face to the south, and is
  looked at from there alone.
- **D-508: everything built is built of something.** Pipes, valves, pumps and
  drains took nothing, or did not say so. A mason bores `stone-pipe` of a
  block, and pipes and valves take it. The wiki tells what each building is
  built of, parts and blocks both.
- **D-509: each dwarf's ledger, and the colony's trade.** An Account keeps for
  good the wages a dwarf made and drew, the dues it paid, what it spent and
  what it sold for; its sheet shows them. A Polity counts every coin's worth
  that changes hands, and its `turnover` is that of a day: "trade a day" in
  the bar.
- **D-510: pipes stand in the way, and rise and fall.** Pipes, valves and
  pumps are solid, and laid through no workshop, bed, stair or door, nor
  where they would cut a way off. A pipe may meet one straight above or below
  it: water falls down it by itself, and only a pump raises it.
- **D-511: crops grow below only on fertile soil.** Nothing sprouts on bare
  rock floor below the surface. The architect lays out plots (`farm.rs`), one
  for every `farm_each` dwarves, and each takes a measure of `fertile-soil`.
- **D-512: waste, soil and smells.** A meal, and food that rots, may leave
  `food-scraps`. They are hauled to a heap, a stockpile of a sort of its own
  dug `waste_apart` tiles off or more, where they turn to fertile soil; under
  the open sky they are gone in time.
  - Things, workshops at work, blood and the dead smell, good or bad, as
    `data/content/smells.ron` says. The air carries it round corners and
    through no wall or door. A dwarf's mood moves by what it smells where it
    is, and the smell map (key `x`) shows it.
- **D-513: talk takes two.** A dwarf that wants company stops within earshot
  and calls. One with time for it answers, and the two walk up to each other;
  one at work is not chased. Unanswered for `call_patience` ticks, it lets
  that one be for `call_rest`. A first try left dwarves lonely, company down
  from 98% to 60% and mood by a hundred: whoever has less than `call_ready`
  of the company it wants now has time, and a talk cheers twice as much.
- **D-514: a load in each hand.** A hauler with one load in hand, and the
  other hand free, takes up another lying within `both_reach` tiles, if its
  hands can grip and its back bear both, and carries each where it goes.
- **D-515: a dwarf knows what it has seen or been told.** Loads lying about,
  puddles, blood and things to look at are known to a dwarf that has them in
  its memory, or is within `aware` tiles. Food was so already. What the
  colony has built, its stores and its stockpiles all know of.
- **D-516: dwarves come with nothing.** The owner asked that they make and put
  on their tools, bags and belts. Founders and newcomers bring none; the
  founders' coins lie in the coffer, each one's its own.
  - The carpenter's bench keeps ready, of a log each, a crude **stone pick**
    (with two stones), a **bark pack**, a **bark belt** and a **wooden
    flask**. Once the bench stands, what somebody lacks is made before
    anything else, and the logs and stones for it hauled as a building's
    parts are. Hands dig till then, slowly, and no pick slips in them.
  - A dwarf that lacks one of them fetches it and puts it on (`outfit`). It
    is its own from then, at the colony's price, on its account. With no
    belt, a tool goes in its pack: set down for each load, the first picks
    lay about while their owners dug on with bare hands.
  - With nothing to carry coins in, a dwarf leaves its pay with the colony,
    and is in no arrears for it.
  - A pack nobody owned, put on by the treasurer that was hauling it, took
    the whole treasury: pay put into it was nobody's, and never booked. Pay
    is now that of whoever wears the pack, and whoever puts on what nobody
    owns, owns it.
  - A colony starts slower for it: seven seeds had a mood of 394 on average
    at tick 18,000, where it was 612, and caught up by 36,000.
- **D-517: stockpiles trip those who walk over them.** A step onto a tile of a
  stockpile with something lying there may slip, by `pile_odds`. So a
  storeroom has one way in, and nobody walks through it to elsewhere; and a
  stockpile on open floor goes, of the few squares nearest, on the one
  walked over least.
- **D-518: roofs bear so much and no more.** The owner asked for pressure,
  load bearing and collapses, and for walls the architect plans where they
  fit.
  - The roof of each tile dug presses the harder (`strain`) the farther the
    nearest rock, wall or pillar is, and the more lies on it: a workshop, the
    weight of things, another level's floor in place of rock, and depth. A
    cave the earth made bears itself. The strain map (key `l`) shows it.
  - Past what it bears, it may come down, the likelier the farther past.
    Where nothing stands and nobody is, the tile is rock again, whatever lay
    there under it, and holds up those round it. Elsewhere stones fall, and
    strike whoever is there on the head.
  - The architect stands a **wall** by the tile strained most on each level,
    past `prop_from`, off the avenues, where it cuts no way off. Pillars of
    fine stone, till now to be looked at, hold a roof up too.
- **D-519: small things put right.** Five of the owner's asks.
  - The sheet said a dwarf was building a hospital bed whatever it built of
    the later kinds: the names of the plan's marks were too few, and one past
    the last read as the last. Every kind has its name.
  - A sapling takes root only where nothing lies: a crop grew on in the crown
    of the tree that rooted on it.
  - A thing that lies where there is no floor falls to the first there is, as
    a body does. A stone hung over a pit cut under it.
  - A dwarf that would deal with another calls it first, as one that would
    talk (D-513), and deals once it has turned to it; unheeded it gives up.
  - A cask being filled shows how far along it is, the cask's water of what
    it holds: a job's bar may be read of the thing worked on (`through`), and
    only at a step of the work (`when`).
- **D-520: work begun is kept.** The owner asked that a task left half done
  go on from where it was. What a dwarf made of a recipe at a bench, of a site
  or of a tree stays there as **Begun** when it turns to something else, and
  of rock half dug as a **Dent**; whoever takes it up next goes on with it. A
  dwarf choosing its work is drawn to what is begun (`begun_want`), lest half
  made things pile up. It is gone with what it was done on.
- **D-521: a colony starts with no coins, no coffer and no beds.** The owner
  asked for it.
  - The architect marks the **first coffer** once dwarves live below with a
    bed each. It is the colony's, no branch, and its key is cut for the
    treasurer. The mint is built as before (D-492).
  - Till there is money, a coffer or a coin, nothing is charged to anybody's
    account: there were debts and convictions with nothing to pay in.
- **D-522: grudges are let go.** Without beds or coins the first days are
  hard, and founders who argued and shoved in them hated each other for good:
  none talked, and none had children. An ill regard fades ten times as fast as
  a warm one (`forgive`), quarrels and clashes cool less, and a dwarf that
  misses company puts up with one it merely dislikes (`put_up_with`).
- **D-523: a colony lives on in its children, and dwarves grow old.** The owner
  asked for very rare migrants, and that old dwarves may die of old age.
  - Every dwarf has an **Age**. A `year` is 3,000 ticks, some three minutes; a
    child is grown at twelve, and a dwarf lives from `life_least` to
    `life_most` years, 65 to 95, its own drawn at its birth. Its years up, its
    heart gives out, and it is told of as death of old age.
  - One look in `migrant_odds` may bring a migrant, one at a time, an hour and
    more of play apart. A mother bears another child once her last is
    `nursing` ticks old, one pair at a time each look, never of near kin.
- **D-524: the dead are laid to rest.** Now that dwarves die in the ordinary
  course, they lay where they fell. The architect marks a **grave** on the
  level, apart from beds and workshops if it can. A dwarf draws the dead to it,
  a tile every `drag_every` ticks, and a **cairn** of two blocks is raised
  over it. Buried, it is neither grieved at nor smelt.
- **D-525: packs of one to eight places, belts of one to four.** The owner
  asked for kinds with different room, that wear with use.
  - Bark pack 1, wicker 2, frame 3, cloth 4, leather satchel 5, backpack 6,
    buckled 7, expedition 8; bark belt 1, rope 2, leather 3, tool belt 4. Each
    better one takes a further trade, and one of each is kept ready.
  - A dwarf puts on one with more room than its own (`room_want` a place),
    off a bench or a stockpile, or lying about if nobody's; moves over what the
    old one held, and lays the old one down, nobody's.
  - They wear a step at a time as it walks with something in them. Past
    `spent_at` nothing new goes in, and emptied, it is gone.
  - With less room, makers lay down what they make: what lies about counts as
    held for the work, or it was made without end. A dwarf with no room for a
    coin is not in arrears, and does not stand waiting for its pay.
  - A thief giving a thing back lays down what it holds if its pack is full.
    One held its pick to a full pack till it died of thirst.
- **D-526: trousers with pockets.** Patched trousers have one pocket and work
  trousers two, for things of `pocket_most` grams at the most, coins first.
  They wear as packs do.
- **D-527: dwarves have thoughts.** The owner asked for thoughts of their own
  and a panel in the sheet to follow them.
  - Each has a **thought** every `muse_every` ticks, of what weighs on it most:
    a need, a wound, the dark, a smell, the place it is in, what it wants, who
    is near or far, its children, its age, its work and whether it likes it,
    and what just befell it. What it thought of lately weighs less, so that it
    does not dwell on one thing.
  - The thoughts, how much each weighs and three ways to put each are data
    (`data/content/thoughts.ron`), told in the first person. The last forty
    are kept, and the sheet's **Thoughts** tab shows them, the latest first.
    Nothing decides from them.
- **D-528: dwarves court.** Over long runs one pair alone had children, all kin
  to one another, and the colony died with them. A grown dwarf seeks out one
  of the other sex it might have a child with, of no near kin and neither with
  a child by another who lives, before its friends and sooner than most work
  (`court_want`), until each is as fond of the other as it takes (`bond`).
  Only the content court, and only while there is a bed for everyone. While no
  two in the colony could have a child, a migrant is likelier: one look in
  `widow_odds`.
- **D-529: talk warms both who talk.** A dwarf gossiped every other turn of one
  clock, so one whose words fell in with it only ever gossiped, and the other,
  told nothing of its own, never warmed to it: fond at a thousand one way and
  at eighty the other after hours of talk. It is by lot now.
- **D-530: tools to see a change in a minute.** The owner asked for good ways
  to iterate fast. The last round's time went to four things.
  - Regenerating the worlds after a change of data took 100 seconds, nearly
    all of it the same 255 levels of caves carved again for each of 76 worlds.
    Each is carved once: six seconds.
  - A snapshot holds the minds it was saved with, and could not be played on
    once a system or a schema was added, so that a change to the late game
    was seen only by playing from the start, an hour. The viewer's `graft`
    plays an old snapshot on under the schemas, minds and content of today.
  - What one dwarf did was found by throwaway tests. `follow` tells it change
    by change, `poke` sets any field by hand, and `DUMP=FILE` writes a scene
    test's world to be watched.
  - A line no test runs was told of at the end of the full check. `cover.sh`
    lists the changed lines nothing ran, and `t.sh` runs the scene tests told
    in short, `t.sh again` only what failed.
- **D-531: the dead look dead and do nothing.** The owner saw one dead stand,
  doze and show hearts.
  - Nothing said a body was dead but its broken heart: its task, its sleep and
    its heart over a friend went on as they were. It is **Dead** now, from the
    tick it dies: at nothing, neither tiring nor feeling, and lies on its back,
    grey, drawn before any task. Its sheet shows no needs, and it is not
    counted among the dwarves.
- **D-532: a death is known, told and grieved.** Dwarves walked past one dead of
  old age on a deep level.
  - Whoever sees a body knows, and bears a **Loss**: where it lies, who told
    of it, and how much it weighs, by how fond it was, `kin_grief` more for
    family, `stranger` at the least, and nothing for one it could not stand.
    It tells whoever is in earshot, before all else but its own cry, and goes
    to the nearest who has not heard (`news_want`). The architect marks a grave
    only for a death known of, and only those who know lay the dead to rest.
  - A death learned of is a blow of half its weight on the mood, and goes on
    sinking it every `mourn_every` ticks. That does not wear off before the
    burial; after it, slowly.
  - One that never came back is **missed** after `missed_after` ticks by those
    it weighs on, as much as if they knew. They look for it where it was last
    seen.
- **D-533: a funeral.** Once the dead lies in its grave its funeral goes on for
  `wake_lasts` ticks, and only then is the cairn raised. Those it weighs
  `attend_from` on come, stand by the grave and say farewell, before most
  else (`mourn_want`): strangers and those who disliked it stay away. The
  grief of one who said farewell wears off four times as fast.
- **D-534: what the dead had goes to the family.** The heirs of D-171 are its
  children, or else whoever it had one with, its parents, or its brothers
  and sisters. Whoever lays it to rest takes off it all it wore and held,
  thing by thing, and lays it down; the heirs come for what they have room
  for, and what lies there once the cairn stands is the colony's.
- **D-535: nobody lifts what it cannot.** A dwarf fitting itself out stood by a
  cast off pack with four stones in it for good.
- **D-536: old age wears a dwarf down.** The owner asked for its ill effects.
  Past `frail_from`, fifty years:
  - each year takes 1.2 hundredths of its strength and of its pace at work,
    and makes each step two hundredths longer; and it may stumble over
    nothing at all;
  - each birthday may shift its temper a little, and now and then much;
  - it may come down with **ailments**: a joint that aches, which lames a foot,
    or an organ that fails and wastes away till it dies of it. They hurt till a
    diagnostician has looked and a herbalist eased them, and come back in ten
    minutes. An organ failing wants a hospital bed, and a **remedy** from the
    apothecary, kept ready, dresses either.

- **D-537: caverns many levels high, and water where the earth has it.** The
  owner asked for no pool where a level is first breached, and for caves that
  span levels.
  - A natural passage opens into a small hollow, dry. Water below lies in the
    caverns' **lakes**, and here and there on a level of caves in five.
  - A **grand cavern** is one hollow three to six levels high, wide low down
    and narrow at its roof (`caverns` in `scripts/worlds.py`): ledges round an
    open middle, a stair from each ledge to the next, a lake on the floor of
    two in three. One lies every few levels, wider the deeper; the first
    beside the way down from the camp, so that a colony that digs down comes
    to it, the rest anywhere.
- **D-538: what lives in a cavern.** The owner asked for creatures, trees and
  plants in them. A cavern costs nothing till a dwarf sees into it: `delve`
  then finds it, by name, and what grows there blooms: `Flora`, in
  `content/caverns.ron`, crops and **glowcap trees** that light it. A tick
  after, what lives there comes out of the dark, away from who found it, of
  each `Breed` whose levels it is on, by its odds: a creature with an anatomy,
  a physique and a mind of its own, as a goat has. It prowls its cavern, drinks,
  grazes and sleeps. **Moss tortoises** are gentle, and gladden who sees them;
  **gloom stalkers** and, deep down, **cave trolls** are fierce.
- **D-539: hunted, a dwarf fights or runs.** A fierce creature goes for a dwarf
  in its cavern that it sees, or, in some spells, by its scent, up and down the
  stairs; never out of its cavern. `fray` lands the blows, on this part or that,
  now and then where it tells. A dwarf with a pick, whole enough, and either
  bold or not alone, fights, its pick's hardness in its blow; another runs for
  the nearest stair. Before anything else, either way. What it kills lies two
  minutes, gives what it held back to the earth, as a sown seed does, and
  leaves its hides.
- **D-540: alerts.** What is out of the ordinary, a death, a birth, a stranger, a
  cave-in, a cavern found, a creature's attack, is told in a box under the bar
  for fourteen seconds, with a ring on the map where it is or an arrowhead at
  the edge it is past. `a`, or a press on the box, goes there; `a` again, to
  the one before. More of a kind at once count up on the one box.
- **D-541: the colony as live television.** `c`, or the phone's `watch`, gives
  the camera to a director (`shell/src/broadcast.rs`); a drag, a click or an
  arrow takes it back, from where it is.
  - It tells of what happened (**stories**, one for each kind of note) and,
    between, of what goes on (**scenes**). Each weighs so much; what was shown
    lately weighs less, and what has to do with those shown weighs more. What
    weighs much more than what is on cuts in, though not on a sentence.
  - The **red thread**: it says how it comes to a thing (still with one, back
    to one, meanwhile on another level); recalls, once, what the one it shows
    has been through; gives its own last thought; names those on screen; tells
    the story so far when it is quiet; and runs what has been along the foot.
  - The camera glides from one thing to the next, drawn back a little on a long
    way, through the dark to another level; creeps closer while it looks; holds
    two in view who have to do with each other; and shakes at a cave-in.
  - All it says, each kind of note and scene, its weight, its tone and its
    lines, is data: `broadcast` in the game's appearance. The shell knows no
    game.
  - `antwika-desktop --load DIR --screenshot out.png --show 120,10` plays two
    minutes of it from a save with no window, a picture each ten seconds, and
    prints the script: to read what it says of a colony.

- **D-542: no hanging in the air, no freezing over the dead.** Two old faults the
  caverns brought out.
  - A stair was built with its foot in a cavern's air, a tree under that: who
    came down it could neither fall nor walk, and starved, one after another.
    A stair is built only where its foot stands on a floor, and one who falls
    lands beside what is in the way.
  - One dead on a level nobody was on: each who would lay it to rest set out and
    stopped, every tick, and the colony stood still for good. They go down to it.

- **D-543: a run stops itself, and can be gone back into.** The owner asked for
  faster iterations. Most of a round went on waiting to learn whether a change
  worked. In the viewer (`apps/cli/examples/look/`):
  - `guard` stops a run at the first plain sign of trouble (`watch.rs`), and the
    whole runs are played so.
  - `tape` keeps a run, a frame a minute of play written as what differs from
    the one before, some 100 KB (`tape.rs`): the simulation being the same each
    time, `at` is at any tick in seconds. `versus` plays on against it.
  - `branch` plays a moment as it is and changed, side by side, each with other
    luck too (`branch.rs`), since one small change moves all later chance.
  - Colonies at moments worth having are made by `situations.sh`; `check.sh`
    checks what a branch changes. `CLAUDE.md` says how to work with them.

- **D-544: a breath between tasks, a larger desk screen, and a view one can
  follow.** The owner's asks.
  - One done with something stands `done_pause` ticks, near a second, and only
    then chooses what next: chosen before, what it chose was often gone by the
    end of the pause. What is urgent never waits. Played both ways with four
    lucks (`branch`), no cost in mood or digging shows beyond luck; two
    builders in a scene are done some 50 ticks later.
  - A talk ends at `chat_fill` of the company one wants: the last of it came
    so slowly that talks went on without end.
  - On a screen wider than high all is drawn 1.3 times as large; the alerts
    stand between the open panels. The tiles are drawn a little brighter
    (`brighten`), and the dark below is less deep.
  - On the channel the way to another level goes closer, not farther, takes two
    seconds, and shows which it leaves and comes to in large, how many up or
    down, and a scale of the levels at the side. The world goes at a third of
    its pace meanwhile, and slower too while the view goes far, or at a blow.
  - The view looks ahead of one that walks, by its own pace. The pointer tells of
    what it is over, and the channel goes on.
- **D-545: the channel knows why.** `insight.rs` counts the world each ten
  seconds of play and works out what follows, from data in the appearance:
  - **Reasons** (`sorrows`, `joys`): signs seen on one now, a parching thirst, one
    it cannot stand, a child. Why somebody is glad or grim, or what may have moved
    it to steal or smash, is told by them; never made up.
  - **Turns**: a measure that rose or fell, with the sorrows more of them have
    than before, and the gravest thing that happened since. What runs out, and
    when. Feuds, by both sides, and what the two have been through. Families, the
    court's book, and how trades, ages, wealth and mood are spread.
  - Each comes with its picture (`card.rs`): a graph, bars, a family tree, a web
    of who feels what for whom, a list, or one's own card.
- **D-546: a news channel, with the manners of a variety show.** Strips along the
  foot with the face of whom it is about, names in colour, `BREAKING` when
  something cuts in; large words popping up over heads, lines rushing in at
  danger, bands sweeping by, a sudden jump closer. Nothing at stake is left
  for a graph, and the same of the same one is no news for five minutes.
- **D-547: air over a lake is no floor.** The channel showed the same dwarf fall
  again and again: air with something solid under it could be walked on. A
  dwarf that falls again and again is a sign the watch stops at.
- **D-548: the view looks ahead only slightly.** The lead of
  D-544, up to three tiles and turning with each step, made the owner sick. It
  is now some 0.2 s of the way once its own lag is taken off, 1.4 tiles at the
  most, and takes up a new way over a second or two. After one that paces three
  tiles to and fro the view sways 2.8 tiles, where it swayed 6.3.
- **D-549: the channel looks at the tick it draws.** It asked where all is
  before the scene had been drawn for a new tick, so at each tick, for a frame,
  the names stood where theirs had been before, and the camera was pulled back
  with them. The scene is drawn first now. At a blow the names shake with the
  world, not against it.
- **D-550: the channel is on a delay.** The owner's ask, as a live broadcast
  is. While it is on, the engine gets 45 seconds ahead of what is shown, a tick
  a frame, and the session keeps what each tick changes till it is shown
  (`Session::foresee`, `ahead.rs`). Turned off, those are shown first, and
  nothing jumps. Saving saves what is shown; an input, or plugins loaded anew,
  have the engine go back to it. Kept as the engine tells of them, whole
  columns, the ticks took 577 MB; kept as the numbers that are others, 4 MB.
- **D-551: the show goes on in parts.** It went from thing to thing each ten
  seconds, and left a fight for a goat. Now it stays with one dwarf for half a
  minute or more (`broadcast/plan.rs`): who that is, what it is at, what
  befalls it, its family, quarrels and court cases; then goes on to one that
  has to do with it or is close by, if there is one. Knowing what comes, it
  is there some seconds before a death or a fight, stays till after what it
  waits for, and hints at it. Only what is grave cuts in. With nothing to say
  it watches in silence, for a while. All of a part is as close by.
- **D-552: what is felt has a history.** The owner's ask: more layers to
  grudges and friendships. A `Regard` was one number; it keeps since when, the
  warmest and coldest it was, the good and ill turns done (`bond.rs`), the last
  of them, and the friend for whose sake. Whoever stands by as a friend is
  shoved, shouted at or stolen from takes its side (`sides`), and warms to
  whoever feeds it. What was done `deep` times is let go of half as fast.
- **D-553: a thought has a past and a hope.** After what it thinks a dwarf says
  what lies behind it (`pasts.ron`), if anything does: a row, a friend lost, a
  fall, that they were friends once; and what it means to do (`hopes.ron`), as
  kindly or hard as it is. Only what is so of it is said.
- **D-554: the channel reports in detail.** `report.rs` works out, and
  `card/goods.rs` draws: the stores by sort, where it all lies, what there is
  more and fewer of and what for; what one carries, how worn; its needs and
  hurts; all that came between two. Lines name facts (`{making}`, `{takes}`,
  `{done}`, `{pack}`, `{foe}`), and are said only if all they name is so. The
  long ones are told away from the colony: a wall slides in, the world stands
  still, one picture follows another.
- **D-555: many ways of saying it.** A text may leave choices open,
  `[digs|hacks] at it`; and of the lines that fit, the one used the longest ago
  is used next. Before, three lines took turns.
- **D-556: votes are news.** A new treasurer or judge, and a judge voted out,
  are in the chronicle. The report of the colony's government has its laws and
  what changed in them, who holds the offices, and who would win were it voted
  today, and by whose votes, counted as the vote itself does.
- **D-557: one step of the way at a time.** All 27 trades in one tree were too
  much to read (the owner). The picture has one new thing or trade in the
  middle, what it takes to its left and what comes of it to its right; and then
  the next within reach, and what it lacks.
- **D-558: a breath is a breath.** In the pause of D-544 a dwarf was at work
  with no place yet, and so was given the nearest rock at once: it hardly
  stood, and a child was seen to dig. It looks for none meanwhile, nor does
  any child.

The owner asked for creatures made of pieces, each moving and joined with the
others, so that what a dwarf carries is seen, looking eight ways; and, of the
trial, that what is before and what is behind be right.

- **D-559: a creature is drawn of its pieces.** `data/figures.ron` has each
  creature as solid forms, balls, rods and blocks, on places that movements
  set: a head, a beard, a hat, arms, what is in them. The renderer draws each
  piece from one of eight sides, with how near the viewer each of its pixels
  is, and at each pixel of the whole shows the nearest. Sorting whole pieces,
  as the trial first did, cannot be right: a haft is before the belly and
  behind the hand at once. The finished picture is kept in a cell of a texture
  of its own, 512 of them; no more than five new ones are made a frame, one in
  about 0.3 milliseconds, and the rest wait a frame as they were. This takes
  the place of D-416's facing the viewer only.
- **D-560: it shows what it has.** What is in its hands, worn, or on its back is
  read from the world and drawn on it, and no longer lying under it: a tool by
  its metal, a log in both arms, a pack fuller as it fills; a thing with no
  shape of its own as its tile. It turns a step a tick to where it walks, to
  whom it talks with, or to the rock it digs, and idle to the viewer. Its legs
  go by the pixels it has walked, so its feet do not slide.
- **D-561: who is nearer stands before.** Creatures share one layer in the
  order of where they stand, those lying first. In a bed one is still the bed's
  own picture, its covers over it. In a workshop, walked through (D-292), one
  is behind what is solid on its tile and reaches down past its feet, from the
  waist down: behind the bench, not on it.

The owner asked for the channel to go deeper, to be gruesome, to promote the
game, and for time to be skipped.

- **D-562: brawls.** A quarrel with one it hates, a shove or a theft may come to
  blows: a `Brawl` entity of its own holds both where they stand (`tasks` keeps
  them from anything else), lands a blow each less than a second, one in nine
  where it tells, and ends in some ten seconds, or as soon as either is badly
  hurt. It is kept ten minutes, so that it can be told of and neither begins
  another. Deaths are part of the game, the owner says. On screen the two roll
  head over heels about each other; blood, teeth and beard fly and are left
  lying, and whoever has an open wound shows it. What flies is worked out from
  when a thing happened, each frame anew: the world knows nothing of it.
- **D-563: deeper.** One thing of a graph is taken out and explained; what one
  has made is held up; what one owns is counted and set against the others; a
  fight is told blow by blow once it is over; why one does what it does is read
  from what it weighed; what a new thing is good for is said by what its kind
  has. The channel lays the game's maps over a level, tells facts nobody asked
  for, boasts of the game's own works in figures counted there and then, and
  says a word for the game now and then. A sign of warning hops over whom an
  alert is about, and its box has the face.
- **D-564: walks.** Now and then it walks from sight to sight, or from district
  to district, only on levels somebody lives or works on; and through a cavern
  just found, from its roof to its floor.
- **D-565: since last time.** Each picture remembers its figures, and shown
  again, a minute later or more, says what changed, along its foot and in words.
- **D-566: skipping ahead.** `3` and `6`, and the phone's menu, skip half an hour
  or an hour of play: as many ticks a frame as there is time for, a bar over the
  picture, and a pause stops it where it is.

Watching an hour of it, the owner found pictures mostly empty, a workshop cut
off, too short a memory, spikes passed over, and laws that never changed.

- **D-567: votes follow what one has lived through.** The laws are the middle of
  what each would have, and most of that came of temper alone, which never
  changes: thrift is six or twelve, and the middle of them always six. Now a
  dwarf that waits for its pay would have nothing kept back and less built, one
  in debt is half as thrifty as it was, and else what it has put by counts as
  much as its temper; one stolen from would have the highest fine, a thief
  none. They vote each ten minutes, not twenty; how long one
  may owe too much before it is accused is a setting of its own now, `grace`,
  twenty minutes as before.
- **D-568: it remembers.** The channel reads all of the colony's book as it comes
  on and keeps twelve hundred of its stories, says how manieth a thing is for
  the same dwarf or for the colony and what the one before was, and tells how
  one has fared since it was last with it.
- **D-569: leaps.** Of each figure it knows the usual step; one five times that
  within half a minute is told of, marked in the graph and shown closer, with
  the gravest that happened just before. One that stands three times as high as
  the middle of a graph is pointed out.
- **D-570: pictures fit.** Each is as high as what is in it asks for, and a
  workshop is drawn whole. How the colony is governed is told again only once
  that is another.

- **D-571: wounds that bleed can kill.** Each takes a point of the heart (of
  the part itself, if that is a vital one) every so many ticks, on its own, so
  that they add up (the owner's word): a deep cut every 47 in a vital
  part and every 80 in a limb, till it is sewn; a lesser cut every 200, till it
  clots. What bleeds does not mend meanwhile. It did at first, against a drain
  three to five times as fast: a cut alone killed as slowly, but several within
  seconds of a brawl, before anybody could come. The dead bleed no more.
  Deaths of it are told as such ("Bled out", note 36), and the report of a body
  says it needs a stitch. So that they can be sewn in time: a wound that nobody
  living can see to makes a diagnostician and a suturer of whoever fits best, at
  once (each looked for a new role but every four minutes); healers go to the
  wounded on any level, before most else, and see to their own wounds: a
  colony's only suturer was never sewn. A miner faces the tile it digs, not
  where it is headed; who works at a bench faces north and does not hop.
- **D-572: looks tell what is worn.** Heads and feet are bare till something is
  on them. Straw hats, cloth caps, and helmets of copper, bronze and iron are
  made and worn, each with a look of its own.
- **D-573: blood stays where it fell.** What flies at a blow lands on the floor,
  or on the face of a wall in its way, and runs down it. It lies there a
  while, under whoever stands on it: the renderer has a layer for marks,
  beneath the creatures. When nothing goes on, the channel looks deeper into
  the colony before it repeats the story so far.

- **D-574: a wound comes before a bed and a burial.** Seeing to a wound
  outweighs all but fighting and fleeing (`wound_want`), for the healer's own
  wounds too: the only one who could look at them lay down with its own, and died
  of them. What the dead wear that is too heavy to lift is emptied first, thing by
  thing, and what cannot be lifted at all is buried with them: one stood for good
  over a full pack.

- **D-575: the channel shows what it speaks of.** A trade has a picture of who
  gives what to whom (note 37, and while the two are at it); what is being built
  has its name and how far it is over its place; a place built is called by its
  name; what one owns has whose it is over it; how much of a thing there is, and
  how far along it is, is told in words, not in hundredths. A walk round the
  districts, and through a cave, looks only at what is known: `known` names the
  component whose bits say so.
- **D-576: drawn as it is.** One on its way to bed walks there, and lies down once
  it is there; the tool one works with is in the hand that swings; a bruise, or a
  stomach upset by bad food, draws no blood (`draws`). A site is cleared before the
  blocks lying by it are taken up, and what is cleared off it is carried off it:
  each habit undid the other's work, for good.
- **D-577: the tool for the work.** Whoever is about to fell takes an axe that
  lies ready first, and so any craftsman a tool of its trade better than it has;
  one axe is kept ready at the carpenter's bench. The axe is in the hand while it
  fells. One with an axe is sooner sent.
- **D-578: some have more than others.** Every so often each dwarf holds what it
  has against what the richest has: it sinks the more it lacks, and the less it
  cares for others, and cools to that one, unless a friend; seeing it, it is told
  of (note 38). It sinks nobody below `envy_till`: without that, two colonies in
  seven went down for good, the miserable having ever less. And fine things in sight make one content, no more, and slowly:
  before, three chairs lifted whoever saw them by six a tick, so that everybody
  was in bliss within minutes and nothing else told.
- **D-579: a workshop is built of what stands in it.** A tailor's is a table and
  cloth to cut on it, an apothecary's a table and jars, a forge has a tub to
  quench in, a still a kettle, a pipe and a barrel.
- **D-580: a child is drawn as one,** small and beardless, its head large on it:
  the figure `young` names, while one has a `Youth`.
- **D-581: a replay, now and then.** What is graver than `replays` says is kept
  as it is shown, and shown again slowly and close once it is told; seven minutes
  apart at the least. The session keeps the ticks (`film`), and the channel says
  when (`replay`).
- **D-582: every workshop can be reached.** A test builds them on paper, from
  what the rock holds, what sprouts and what is felled, by the recipes of those
  that stand: one that needs what only it makes, or what nothing makes, fails it.
- **D-583: a workshop's bill is all that is in it.** Up to six kinds of parts, for
  three: a loom is its frame, its pegs, two beams, the warp, a shuttle and the
  stones that weigh the threads; a smelter its hearth's stones, the pipes it is
  blown through, the boards of its bellows, a rake and wood for the first fire.
  The first three are still built of logs and stones as they are found.
- **D-584: fights in the world.** One system, `melee`, plays out every fight, in
  place of two that struck by the clock and a picture of two rolling about. Each
  who fights has a `Fighter`: which fight, on which side, whom it is at and the
  move it makes. The moves are data (`content/moves.ron`), each made with a part
  of the body, so that whatever has that part fights so: punches, kicks, lunges,
  bites, blows with what is in the hand, a thing taken up off the floor and
  thrown, a step aside, a stagger. A blow lands where the two are then, on
  whoever is not out of its way, and may push that a tile back. A fight has any
  number on a side; friends near one that brawls take its side; it ends with
  time, with a bad wound, or when a side is gone. Who goes for whom in the wild
  is still up to `tasks`. The hands of one who brawls do as its fight asks and no
  more, and a hand can `THROW`: what it holds comes down where another stands.
  On screen each move is a few pictures, turned to the foe, and what flies does
  so at a blow that landed. It draws one new picture a frame and looks once for
  the walls about a splash: that, not the fight, held up a phone.
- **D-585: Deep TV is cut as a film is.** It spoke of a thing once that had
  happened, up to forty seconds late, or read of a meal long eaten (the owner:
  jokes and events are to fall together with what is seen). What is shown is a
  tape now (`ahead.rs`): the 45 seconds the engine is ahead, a minute of what was
  shown, and the world whole every ten seconds, to go to any tick from
  (`Session::seek`). The channel knows all that happens on it, and how long
  whatever goes on does (`broadcast/cut.rs`). A thing is told of from a second
  before it does, seen a second and a half before that: it waits there if it is
  soon, else it cuts to it, there or back, behind a wipe, and says so. What goes
  on is told of only while it does, a little slowed if need be; other words fit
  in before the next thing, or are left off; what is small and missed is not
  told. A replay goes back on the same tape. `--show` ends with how well the two
  fell together (`sync:`).
- **D-586: what is solid is read once.** A brawl still held up a phone (the
  owner). In the web app, a processor slowed four times, 95 of 100 parts of each
  frame went to asking which tiles about a splash are walls: for each of 49
  tiles, each chunk was looked up by name, field by field, for each kind of
  splash. Read once a level, from the columns, a frame of a brawl of four has 7
  ms of work and not 310, and comes every 17 ms, as with nobody fighting. What
  D-584 says held up a phone was a small part of it: measured on a desktop, in
  pieces, this was a rare spike. Speed is measured in the web app, slowed.
- **D-587: a Korean variety show.** The owner's ask: quicker, with intense
  reactions, drawings that move over things and people, highlights repeated,
  large words that emphasize, and cute art. Words burst out a letter at a time, in
  English; little drawings (`variety.rs`:
  hearts, sweat, an angry vein, a cloud that rains) move over whom a thing is
  about, by its tone or as its story says (`feels`); one who saw it is cut in,
  large, with a word to say; a mole in a helmet takes part. What is told is shown
  three times in a row, closer and slower each, but for what is sad, once. What is
  shouted is written larger. Words are written and read a fifth or so faster, and
  parts are shorter. Which words and drawings go with what is in `appearance.ron`
  (`stamps`, `variety`).
- **D-588: letters of their own for large words.** The font is made to be read
  small: blown up, in a thick white rim, it was ugly (the owner). Large words are
  written in heavy, round letters drawn for that (`variety/letters.rs`), made twice
  as fine with their corners smoothed, in one glow from top to foot, a dark edge
  and a shadow.
- **D-589: a fight is opened as a bout.** The owner's ask, after a draft of it: the
  picture stops, a white blade cuts it, the halves slide apart, each side is seen
  close up with its names on a colour of its own, blue against orange, `VS` comes
  down, and it snaps shut as the first blow lands. Only the bigger fights: with a
  creature of the wild, of more than two, or between two who hate each other or have
  fought before; ninety seconds apart (`variety.versus`). Any number are on either
  side, abreast along the cut, four at the most and the rest by number (`versus.rs`).
  The channel knows who will be in it from the world to come (`broadcast/bouts.rs`).
  Creatures are drawn close up from the same solid forms, four times as large
  (`figure/large.rs`), a piece a frame beforehand, so that nothing halts for it. The
  frame is drawn aside and cut by a shader (`slice.wgsl`).

The owner chose a look by a row of drafts, from paper cut-outs in 3D to "the typical
rpg 32x32 style", with a big head on a small body, and asked for it in the game and
for the rest of the artwork to follow.

- **D-590: creatures are cut of paper and painted small.** In place of the solid
  forms of D-559, each piece is a few flat sheets with one sharp fold at the most:
  leaves, rings of them, ovals and what has corners (`figure/sheet.rs`). All of a
  creature is laid on one grid, four places across a pixel, and then painted
  (`figure/paint.rs`): a pixel is of the colour most of it is, in one of four tones
  made of that colour, its shadows violet and its light warm; none is left alone
  among others; and the line about it all is the deep tone of what it is about, ink
  only below. Eyes two pixels wide cannot be left to how a grid falls, so a face is
  put on last, pixel by pixel (`figure/face.rs`), and shows what one feels by its
  mood (`bands`). A dwarf's hair, beard and eyes are its own, by its name: six cuts
  of hair and five of beard. What is nearer casts a shadow two pixels down on what it
  is before; long hair, a tail and a cloak swing with each step (a clip's `tips`);
  and one that stands blinks (`blinks`), a frame more of its clip. The
  places, movements, tools and clothes are as they were (D-560). A picture takes
  about half a millisecond, as it did; one close up (D-589) some three, one a frame.
- **D-591: the artwork is in the same few tones.** The palette's ramps are made as a
  creature's tones are, their first step the line about a thing, which so takes after
  it when a look swaps its ramp. Rock, flagstones, the caves' floor, grass and walls
  are drawn anew as flat slabs, some folded once, violet against the dwarves' warm
  colours. Trees, the barrel, the chest, tables, seats, cabinets, vases, the torch
  and the well are drawn of sheets, by the code that draws the creatures, and so are
  the dwarf and the beasts as tiles. Workshops, things and the interface keep their
  shapes in the new colours and lines. The lint tells where the light falls by the
  steps of the ramps and not by how light a pixel is, and lets a small thing differ
  less from rock, which is nearly as dark as its line.

- **D-592: light falls smoothly and is warm.** The dark of D-427 was one box a tile,
  and fell in squares. Each tile now tells how near a light its four corners are, and
  the overlay's shader runs from one to the next in fourteen steps of a pixel of the
  art, each run into the next by a pattern; within half a light's reach it is warm.
  The dark is violet, as the shadows are. With it the stairs, the soil, a pool's
  depths and a vase are drawn anew, a mark's corners are thin, and the grass has
  nothing in it that is known again: its sixteen tiles come back every four, and the
  atlas is too near the 2,048 pixels a browser is sure to have for more of them.

The owner asked that a 3D artist be able to work on the art one day.

- **D-593: a creature's pieces are models in glTF.** They were written as leaves and
  rings in `figures.ron`, which nobody can open and see. Now each creature is a
  `.glb` file under `data/art/models/`, the source, which Blender and other programs
  open and write; `scripts/art/models.py` compiles them into `data/models.ron`, which
  the game reads beside `figures.ron`, and the check fails if that is behind, as with
  the sheets and the atlas. A piece is a mesh under the empty of its joint; what is
  the game's own, when it is there, how it swings, how it is shaded, is in glTF's
  custom properties, and a material's name is the colour it takes, so that one helmet
  is in any metal. Flat triangles side by side are made one face again, as a face is
  shaded whole. `scripts/art/blender.py` shows a model dressed in one set of looks at
  a time and saves it. Movements, limbs and garments' looks stay in `figures.ron`.
  Not glTF read by the game itself: it would parse far more than it draws, on a phone,
  and an artist's mistake is better said as it is saved.
- **D-594: dwarves are stout.** With the big head of D-591 on a small body they were
  children with beards. The body is now half as wide again, and deeper, with a belly
  over the belt, thick arms held out from it, short legs well apart and a broad
  shadow; men have a round nose and mostly long beards. Head and face are the same
  size, so that looks still read at 32 by 32. A child is a little broader, not stout.
- **D-595: eyes are of the model, moved by shape keys.** The game put a face on each
  creature pixel by pixel, which no artist could change. Eyes, brows, cheeks and mouth
  are now pieces of the head in the `.glb`, and what moves them is shape keys: `shut`,
  `glad`, `tired`, `angry`, `worried`, `smile`, and the four ways to look. `poses` in
  `figures.ron` says which a look puts on, and a movement's keys may ease any in and
  out (`shapes`), as an idle dwarf's glance. A piece that is `drawn` is fitted to whole
  pixels where it is seen, so that an eye two pixels wide is never one or three, and
  painted over hair. The face is folded at the nose, so that the eyes lie on it from
  every side. Any piece may have shape keys.
- **D-596: everything in the world is modelled.** Things, furniture, workshops, trees,
  pipes, walls, ores and the ground itself were pictures, drawn by scripts since gone;
  only creatures were 3D. Each sheet but the interface, the fog and the font now has
  its models, `data/art/models/SHEET.glb`, a sprite each, in the palette's ramps by
  their names; `cargo xtask art` paints the sheets with the creatures' own painter, and
  the check fails if one is not what its models make. What stands is seen as creatures
  are; what lies, and the ground, from straight above. The painting is done as the art
  is made, not as the game runs: the game loads the same atlas as before, no slower.
  The interface stays drawn, being no thing in the world.
- **D-597: no isometric view.** The colony could for a while be seen isometric by a
  key, the ground slanting, walls as blocks and shadows from the torches. The owner
  would have the normal view only, so it was taken out again, all of it. It is in the
  history, in v1.55.0, if it is ever wanted.
- **D-598: a step is drawn evenly, however long it takes.** A diagonal step takes 1.4
  times a straight one, and one limping, tired, stiff or squeezing past twice or more,
  but where a walker is drawn was told by its period alone: it stood still for the rest
  and then slid a whole tile, stop and go, which the channel's camera showed most.
  The walker now keeps the `pace` of its last step, and is drawn by that. The `Walker`
  schema is at version 5: snapshots from before do not load.
- **D-599: shadows, and blood that joins.** What stands, a creature or a thing, throws
  a shadow over the floor: from the two lights nearest it, away from each, or from the
  sun on the surface. It is the thing's own picture taken as solid, a slice at each
  height moved the farther the higher it is, lighter with distance; laid down flat as
  a picture it looked cut out. No light goes through rock or walls: behind them there
  is but what is thrown back. A pool of blood joins the blood beside it at its corners
  too (`nesw+` in `autotiles.txt`), and its edge is made for the whole shape, so that
  there is none where two tiles meet. Drops thrown in a fight are to the same pixel
  and of the same reds, and those that touch make one. Walking, a body rises and falls
  three pixels at two steps a tile; it was one pixel at four, and seemed to slide.
- **D-600: a brawl is everybody's business.** Whoever sees one within 8 tiles lets its
  work be (`Witness`), but for a need that cannot wait or somebody to help. Most stand
  about it, out of its way, and look; some get away, children, the hurt and animals
  always, the bold seldom; one that cannot stand one of them cheers, and may go for
  that one. A friend takes a side only if it is clearly fonder of it than of the other:
  before, founders all alike fond of each other joined whoever was nearest. It sinks
  the mood of those who watch, twice as much of those who leave.
- **D-601: brawls use the room there is.** Those who fight go round each other and back,
  lunge in, and slam each other: thrown back against what it cannot pass, one is hurt
  half as much again and staggers. What lies light where they stand is knocked about
  (`Knock`, done by `grasp`, as only one system may move things). Blows are quicker,
  and go farther toward the other. Two no longer fight on one tile.
- **D-602: blood by how much there is.** A wound that bleeds drips every 12 ticks,
  wherever its owner is, so that even one lightly cut leaves a trail. What lies on a
  tile is a drop, spots, a splash or a pool by how much has fallen there; a lesser cut
  makes no more than spots. Drops dry in a minute, and nobody minds
  them or mops them up: of a splash and a pool they do.
- **D-603: sweet, and then BAM.** The owner would have a strong contrast between what
  is calm and what is extreme, as in Happy Tree Friends. What Deep TV and the dwarves
  say is short, a beat a line, cute till it is not; a report has four lines at the
  most, and a line stays on for less long. What is sweet has lace about it. What draws
  much blood (`bursts`, 30 drops and more) has a white flash, blood on the glass of the
  camera that runs down, words of its own (`gory`), and pieces (`Gibs`) among the more
  blood there is.

- **D-604: walking, running, skipping.** A dwarf runs, nearly twice as fast, when what it
  is at cannot wait, and a very happy one skips along for a spell of twenty seconds now
  and then, a fifth faster; a glad child does so more often than not (`Stride`). The
  faster it goes, the more a step tires it, and one weak or limping walks. What one has
  in a hand it bears before it, and no longer out to its side. Now and then one with
  nothing at hand sits on the ground for a breather, oftener if it is weary; one that
  slips or is pushed over sits where it fell a moment, and so does one thrown against a
  wall in a brawl.

- **D-605: letters of a font.** The app's text is drawn of fonts (`ttf`, free ones kept with
  their licences) instead of a small sheet of letters, each letter put in a texture when
  first needed: Latin, Greek and Cyrillic letters, kana, kanji and symbols, those of the
  east twice as wide. The text is a little larger.
- **D-606: seldom shown again.** Only what is plainly seen is replayed, a fall, a cave-in, a
  creature's attack or kill, most once, and no two within four minutes of each other. A
  brawl is not: its first blow is the least of it, and the replay hid the rest.
- **D-607: nothing that is not known.** The channel neither shows nor tells of what lies under
  the fog, the colony's own dwarves aside; a tour stops only where it can be seen.
- **D-608: short in the studio.** Away from the colony one piece of a report is told, another
  the next time; and a picture is as high as what is in it.
- **D-609: stained.** What a dwarf does and gets into shows on it: blood, dirt and the dust
  of rock (`Grime`), ragged blots in three strengths, worn off in time and washed off by water.
- **D-610: quieter edges.** The light along the edges of the view is still and faint. What is
  made is held close over the head of its maker, on a seven-pointed star that turns.
- **D-611: closing in.** While there is a brawl in view its edges darken.
- **D-612: hurt, it is fit for nothing a while.** After a blow that hurts, and after a fight,
  the longer the worse its wounds, a dwarf sits down and nurses them before it goes back to
  work; only what is pressing, or for its life, gets it up.
- **D-613: blood flies the way of the blow.** What a wound throws goes away from whoever struck,
  drawn out along its way, on the floor and across a wall, and runs down none. One that
  bleeds as it walks leaves streaks along its way; standing still, round drips.
- **D-614: from one movement to the next.** A creature goes over from one pose to another in
  three steps in between, and does a thing now one way, now another: it laughs, nods or
  shows how large it was as it talks; stretches, scratches its head, taps its foot. By a
  brawl one cheers, another stares, another cowers.
- **D-615: a fight is stayed with.** From twelve seconds before a fight till nine after it the
  channel tells nothing away from the colony, takes no tour and has no word for the game.
  It cuts from no fight to what comes later, and goes to one that is on and not shown.
- **D-616: what is counted is what is seen.** On a tour the number told was that of all levels,
  with things carried and put away, though one corner was shown. It is now of what is in
  view there, one a tile.
- **D-617: what a place is for.** Now and then, when nothing else is going on, a part of the
  place in view is tinted faintly for three seconds with its name in it: living quarters,
  workshops, craft halls, kitchens, stores, hospital.
- **D-618: pictures of rock and wood.** The channel's pictures are slabs of the colony's rock
  under a beam of its wood, faces in brass frames; bars have eyes, hearts go along the lines
  between friends and bolts between foes, and somebody small looks over the edge.
  (They were on light paper for a day: too bright beside the caves.)
- **D-619: blood by the wound.** A blow throws sparks and dust; blood only if it wounds, by how
  badly. Brawls are harder in return: fists by a third, fewer blows miss, more of them tell.
- **D-620: lost for good.** A deep cut or a broken bone may take an eye, a hand or a foot for
  good (`Maimed`), or leave a scar: a patch, a hook, a wooden foot. With one eye it misses
  more, with one hand it works and hits at three quarters, on one foot it limps.
- **D-621: the dead want nothing.** Nothing is told of what a dead dwarf is at, thinks or feels.
- **D-705: sound, by slots and cues.** The owner would have sound that is dulled by rock
  and doors, comes round corners, and rings as the room it is in; and a slot for every
  sound of the game, what goes in each to be chosen after. A new adapter,
  `antwika-audio`, reads the world as the renderer does and changes nothing in it.
  - **Where it is heard.** A flood from the listener over the tiles (`Flood`) tells how
    far each sound has come, through what, and from which side; rays from a tile
    (`Probe`), kept till the ground changes, tell its room: how far the walls are and how
    open it is, for two shared reverbs and the first echoes. The listener is the middle
    of the screen, on the open tile nearest it.
  - **What is heard.** A game's sounds file (`data/sounds.ron`, named by the composition
    as its appearance is) lists its slots and its cues. A slot is one sound: a name, what
    it is for, the sound made for it till it has recorded ones (`files`, WAV), how loud
    and how high. A cue is a change in the world that sounds a slot: an entity moved, a
    field risen, fallen, changed, set or cleared, a component come or gone, or, for a
    sound that lasts, a component had, a field set or a field rising; with whom it is
    about (`at`), what picks the slot among several (`by`, `names`), and what must be so
    (`with`, `without`, `only`, `when`, `onto`). The colony has 291 slots: feet by gait
    and creature, the pick by what it digs, each workshop's beat and its running, each
    task kept at, each move and blow of a fight, speech by topic, wounds and their
    tending, water, fire, what comes to stand, each note of the chronicle, beds by where
    the listener is, and the player's own doings (`ui.NAME`: pause, boards, levels, the
    channel, alerts by tone, the BAM of D-603).
  - **Checked as it loads.** A cue for a slot there is none of, a slot that lasts sounded
    by what ends, and a component or a field the world has not, are errors; a test holds
    the file's tables to the game's own (workshops, tasks, species, moves, topics, notes).
  - **Where it plays.** `antwika-shell`'s `Sound` is the desktop's and the web's alike.
    The desktop plays on the machine's own device on Windows and macOS (`cpal`), and
    elsewhere through `paplay`, as the ALSA headers `cpal` needs on Linux are not there
    to build with; `--sound off`, or the program to play through. The web hands the
    browser what is mixed a tenth of a second ahead. Sound is on in a window that stays
    open.
  - **To choose sounds by.** The viewer's `sounds N [X Y Z]` plays N ticks and counts how
    often each slot sounded, and lists those that never did; `listen FILE SECONDS X Y Z
    [X2 Y2]` writes what is heard to a WAV file.
  - **Not yet:** Ogg files, music that follows what happens, doors open or shut (a door
    has no such state), what a thing is made of in the sound of handling it, and the
    Windows and macOS device unheard by anyone.

- **D-622: a bubble is still over its speaker.** What is said over a creature of pieces
  neither steps nor hops, as that steps in its own way, and it comes from where its speaker
  comes from, not from where it was itself. Before, it bounced alone, and each new word
  stood a tick ahead of its speaker.
- **D-623: the surface is laid out for nothing.** The channel names no district on level 0,
  does not walk round any there, and does not show the plan of it. A player's own map still
  does.
- **D-624: a district is told of as a plan.** Over its name stands `Architect's plan:`,
  small and faint, as the place may not be that yet.
- **D-625: a gear on the channel.** It sets brightness, contrast, UI scale and volume, by
  bars or - and +, for a mouse and a finger. The picture is graded in one pass when
  finished, and only if asked for. The slab keeps its own size whatever the UI scale. The
  volume is that of all sound (D-705). All is kept in
  `settings.txt` where the saves go, and in the browser's local storage on the web. A press
  on the gear that moves hardly at all is no drag, which would turn the channel off: a
  browser tells of every press as of one.
- **D-626: the level is told higher.** LEVEL N stands a quarter down the picture, not in its
  middle, where what it comes to is seen first.
- **D-627: the vein is on the brow.** It is over the eyes, within the outline of the head
  whichever way it faces, a child's too, and smaller.
- **D-628: a pointer that left points at nothing.** As it leaves the window or the canvas,
  there is no tooltip.
- **D-630: paused, nothing goes by over the world either.** While the player has paused, no
  time passes for Deep TV, its cuts, replays, travel and versus openings, for alerts,
  stains, the tunnel and what is said in bubbles; what moves is drawn where it was between
  the ticks (the blend stays, where D-74 had it go to 1, but for a scene that stops by
  itself). The Director is not stepped at all then, as it also picks by the frame. A tick
  stepped on by hand is a tick's time for the channel. The wheel, panels and the player's
  own camera work as ever. A test plays the channel with and without pauses and compares
  every frame.
- **D-631: the channel shows how the game works, now and then.** After some six parts, never
  near a fight, one piece of the game itself is shown, the one shown the longest ago first.
  The first is a dwarf finding its way, over the map: the walkers' own search (A* back from
  the goal, 10 a step and 14 a corner, by the chunk gate it has planned for), worked out
  once in the shell as that may not depend on the games' crates. The game searches again at
  each step and from gate to gate; the channel shows all of the way at once. The world waits
  till the way is lit, and then the dwarf walks it. What nobody has found is not drawn, nor
  is a way that doubles back.
- **D-632: a mind is shown as it is wired.** A row for each rule of a dwarf's mind and a
  column for each sense, a light where the rule reads it, read from `Rule` and `Op` in the
  world; then the three it weighed the most, with their scores. Not of one that holds to
  what it does while it would sooner do another thing.
- **D-633: a tick is shown as a ring.** Every system of the world, those that run on that
  tick lit, reading the world in the middle and writing the next. They light one after
  another to be seen; the words say that they run in any order.
- **D-634: ports and adapters are shown as plugs.** The core with its five ports (systems,
  plugins, data, saves, compute) and the crates that fill them, as listed in
  `appearance.ron`. The list is kept by hand: a new adapter must be added there.
- **D-637: the stairs of the pixel art are rounded as it is drawn.** The art stays as
  painted; the shaders cut the corners of its pixels where an edge runs aslant, in the
  manner of xBR, for tiles, things and creatures alike. Flat colour, straight edges, a pixel
  alone and a dither are left as they are. A screen pixel across an edge is of both sides,
  so nothing leaps as the view moves. It is done in the shader and not by larger textures,
  as the atlas is nearly as large as WebGL 2 promises and creatures are painted while
  playing. `SMOOTH` in `smooth.wgsl` is how much.
- **D-638: a stockpile is painted on the floor.** Worn paint, hatched, with one band round
  all of it, is drawn under what lies there, filled or not, in place of a box on each tile.
- **D-639: no two splashes are alike.** What a blow throws goes its way in four uneven jets,
  with a clump by the wound and some astray; most drops are specks and a few large, their
  streaks bend and break, and each is round and a little uneven.
- **D-640: flung blood on the floor is ragged.** Its twelve tiles are each a clump, a broken
  bend of smaller drops and some astray, in place of straight fingers.
- **D-644: dwarves wash.** One stained by `wash_from` (350 of a thousand; blood whole, dirt
  and dust by half) washes at the nearest pool or well till it is clean, at `wash_want` of
  450: below a trade's own work, before much else for one covered in blood. It uses no water
  and pays none. Drinking hardly cleans any more.
- **D-645: a cut of the heart or the head kills unless another sees to it.** It never clots:
  a deep one kills in some forty seconds (`drains_heart` 20), a lesser in some three minutes
  (`drains_nick` 65), and neither heals till tended. Before, a lesser one clotted and healed
  by itself. Anybody tends it, unexamined, before other work (`grave_want`), the nearest
  first; nobody can do it for itself. What would break a bone cuts a heart or head deep.
- **D-646: dwarves brawl to hurt, not to kill.** Between dwarves one blow in 24 lands on the
  heart or head (`tells`), and the others never; before, one in five did. Creatures' blows
  are as they were. One slain is told of once, however many were after it.
- **D-647: the founders are drawn of the world's seed.** The world has places for five
  (architect, two miners, mason, any trade); `arrive` draws a dwarf for each on the first
  tick, as it does newcomers, females and males by turns. The camp's ground and the scenes
  keep theirs, for the tests.
- **D-648: those who come grown have a past.** Practised at their trade by their years, now
  and then scarred; those who come together have regards for each other, mostly warm, one
  pair in twelve sour.
- **D-649: a name is given once.** Drawn of those nobody, living or dead, has (`names`, as
  many as the appearance lists); only when all are taken does it go on past them.
- **D-651: each stands on a tile of its own.** Of those who stand on one tile, one keeps it:
  one at its work or come where it was going first, then the first by slot. Each other one,
  with nowhere to go or come to whom it talks with, steps to a free tile beside it, each to
  another, no farther from whom it is with (`Destination.aside`). Not one at blows, asleep,
  or with a body or a load to share. Never a block: with no free tile they stand together
  and squeeze past as before (D-427). Before, two came together to talk on one tile and
  stood there till they were done: in a grown colony two stood on one tile in 37 to 40 ticks
  of a hundred, now in 6 to 9.
- **D-652: a side that is free.** One come for a thing it stops beside, with another
  standing on the side it heads for, takes a free one it sees a way to, if that is no longer
  than past the other.
- **D-653: a place for the hurt is for the hurt.** The ground `ward_reach` tiles about a
  hospital bed, and the floor of a bedroom, hold no stockpile, workshop nor plot of soil.
  None is laid out there, by the architect or by a dwarf of its own idea, and what stands
  there is planned away, a must-have, one at a time and the worst first: plots by the hurt,
  plots in bedrooms, workshops by the hurt. A plot dug up gives its soil back. A stockpile's
  mark is rubbed out at once. What the colony then lacks is laid out where it belongs, as
  anything is. A bed for the hurt goes where nothing of this is near, if it can. The
  drafting table stays.
- **D-654: nothing is left to rot or grow by the hurt.** Food lying about a hospital bed,
  and what grows there on no plot, is a load that goes before the others, and counts for a
  new storeroom if it has nowhere to go. Nothing sprouts within `ward_reach` tiles of any
  bed on the surface.

- **D-655: fights are meant.** Who brawls means to tease, to hurt or to kill, by what it is
  over, how it feels for the other and its mood: that sets its moves, how hard it strikes,
  how long it goes on and how much it bears. Only one that would kill strikes where a dwarf
  cannot live without it. One that means it less takes that in after a moment, and comes to
  mean it as much, gives in or runs. There are rare special moves, and a thief found out is
  punished with a few blows, by what the thing was worth to its owner. Who was in a fight is
  shaken by it (`Shaken`) for a good while: it keeps away from the place and from whom it
  fought, and a friend may comfort it.
- **D-669: straight before its work.** One who builds stands on one of the four sides of its
  site, and across a corner from it only if no side is free and can be walked to; the opener
  of a way down, only if it reaches no tile straight beside. Before, the first open tile of
  the nine was taken, which was a corner. The order of the sides is fixed, so that nobody
  changes sides on its way.
- **D-670: straight over open ground.** Of a way that slants, the steps across a corner are
  spread evenly among the straight ones, at the same cost; before, they all came first. One
  that walks is drawn on the straight line to where its Route leads, at most 0.7 of a tile
  off its real one, and by its tiles where rock, a hole, a wall, a door, furniture, a
  workshop or a stair is within a tile and a half ahead. All that goes with it follows. The
  simulation stays on its tiles. What is in the way is named in `figures.ron`, `strolls`.
- **D-671: a walk always walks.** Each walker wants eight pictures for each way it faces;
  there was room for 512 in all, and one new one a frame went to whoever came first, so with
  thirty about nearly half the steps were wrong. Now there is room for 1024; whoever would
  stand stiff is drawn first, then who has waited longest; till then it is in the right step
  in an older coat; an idle frame draws the next step ahead; and with more than sixteen
  walking each uses every other frame.
- **D-672: close to its rock.** One that digs or fells is drawn a quarter of a tile nearer
  to what it works at, going there and back a little a tick. Drawn only: it stands where it
  stood. Which movements, and how near, is in `figures.ron`, `leans`.
- **D-675: marks are told by their shape.** What is to be built has a dashed frame in its
  kind's colour and a plus, on the faint blue of a plan; what is to be taken down is crossed
  out in a striped frame, drawn over whatever it is; rock to dig keeps its corners and has
  strokes aslant. A floor's place was drawn as a thing to take apart; it has a mark of its
  own.
- **D-676: fond is a cord, hate is lightning.** What one feels for another is drawn by the
  overlay's shader, one quad a tie: a woven cord that sways, with a light going along it to
  whom it is for; or a forked bolt that strikes, sinks and strikes elsewhere, with a flash
  now and then. The stronger, the thicker and the brighter. The row of hearts is gone.
- **D-677: another pattern behind each thing told.** The studio's wall has bands, a board of
  squares, a tilted one, dots or bent bands, in turn, each going by slowly in the tone's
  colour. Each is one quad and a branch of the shader.
- **D-678: large letters are painted large.** Text over six times its cell is painted into
  squares of 168 texels, 72 of them, under the small ones in the same texture; and any
  letter drawn larger than it was painted has its edge drawn a pixel of the screen wide.
- **D-679: a very little like a tube of glass.** The last pass has faint lines a whole
  number of pixels apart, so that none beats against another, corners a little darker, and
  red and blue parted by less than a pixel by the sides alone. No curvature: it would blur
  what is written. A switch, `CRT look`, is among the settings of the gear, on from the
  start.
- **D-680: the dead of a family have a stone.** A small gravestone stands over the frame of
  each in a family tree who is dead, and its face is in the dark.
- **D-681: blood is finer.** The drops a blow throws are little more than half as large at
  most, with thinner rims and smaller pools; as many are thrown.
- **D-682: ground is not drawn of quarters.** Tried in a picture: grass gains next to
  nothing, and the stones of cave and flagstones, larger than a quarter, break up. It would
  need models made to meet at every cut. The repeat every four tiles is better met by a
  pattern of eight.
- **D-709: what cannot be finished is let be.** Work on a site goes on till it is set up,
  and if something is in the way it went on for good at all but done. A dwarf with no pack
  held its blocks out to a pack it has not got, and its hand did nothing else: now it clears
  what lies on the site first. One standing in the way of what would shut it in steps aside.
  And a site whose work is done, and that could not be finished for three seconds, is left by
  all and tried again for a while of each minute, whatever it is. Giving up (D-298) no longer
  worked for sites since D-669, as another side of the same one was taken.
- **D-656: a few moves are seldom.** A headbutt, a pull at the beard, a flying tackle, a
  suplex and a spin round are made now and then in a fight, each with a movement of its own.
  Thrown over, one comes down somewhere else beside the other.
- **D-657: a thief found out is punished.** One that finds out who stole from it goes after
  that one and gives it a few blows, the more and the harder by what the thing was worth
  against all it owns. The other takes it, or now and then strikes back, and then they
  brawl.
- **D-658: a fight stays on the mind.** Who was in a fight or saw a bad one is shaken by it
  (`Shaken`), out of a thousand, by what was meant, more if it lost, and most if a part of
  it is gone for good. Meanwhile its mood is low, it rests badly and does little work; it
  wears off, and sooner with a word of a friend.
- **D-660: away from where it was.** A fight over, one goes well away from there before it
  rests and nurses its wounds; what there is to do near the place, or near whom it fought,
  weighs less for a while.
- **D-662: seasons.** Spring, summer, autumn and winter, each some minutes long, told of the
  tick alone, over the land above. Trees stand still in winter and bear the most in autumn,
  crops grow by the season, pools under the sky freeze, and one with little on feels the
  cold. The ground and the trees take the season's colours. Below there are none.
- **D-663: hares, foxes, bears, moths and crabs.** Three live on the land above and two in
  the caves, each with its own manners; those above wander in over the edge by the season,
  and bears sleep the winter.
- **D-664: crops keep their distance.** A plot is laid out well away from beds, kitchens,
  halls and the ways many walk, as crops smell. One that has come to lie too near is moved,
  one at a time.
- **D-665: a larger colony minds more where things are.** Workshops and plots in the living
  quarters are moved elsewhere, the more so the larger and older the colony is.
- **D-683: the channel keeps one pace.** What is said is timed for who watches, not by how
  much happens: a line is on for 1.3 s and 0.055 s a letter, 2.4 s at the least; a second's
  breath follows the last; a thing is on for 5.5 s at the least with three lines at the
  most, and a part for 34 s. Something grave of another takes it away from one only after 22
  s with that one; of what came meanwhile the weightiest is told and the rest runs along the
  foot. `--show` prints how many shots, turns, levels and words there were a minute.
- **D-684: one thing leads to the next.** Whom it goes on to is weighed by what that one has
  to do with the last: in what just happened, kin, a foe, a friend, close by; far off counts
  against it unless it is grave. The link's words say which. Once a death is told (`ends` on
  a story), nothing from before it is told of the same one.
- **D-685: the colony in a few figures.** Right after the opening, and then every three
  minutes or so between two parts, a card tells how many dwarves there are, how old the
  colony is, and its fights, deaths, arrivals, things known and levels. What is counted is
  `tally` in the report's settings; a death noted down twice is one.
- **D-686: no bare scores.** How one feels, fares and wishes is said in words, by `scales`
  in `appearance.ron`; the mood of the colony, the harm in a fight and what is on the cards
  is in hundredths. Real things are still counted.
- **D-687: a fight told in full.** Fights are noted down as they go on (`brawl.rs`), as the
  world keeps neither when each came in nor what was wrong with them before. After it: who
  was in it by sides, who began it, why and how it was meant, who jumped in and when, the
  blows, the worst new wounds, who was lost, maimed, gave in or ran, and who stood by. One
  of two is skipped if another was counted within 100 s.
- **D-688: blows are called out.** Beside whoever is struck, for a second and a half: the
  move, and where it landed and how bad; or that it missed or was dodged. One for each who
  is struck and four in all, three on a phone. Moves are read by name from
  `content/moves.ron`. This takes the place of the sounds of blows once written there.
- **D-689: down many levels in one go.** The channel knows from the world ahead to which
  levels each will come. One that takes several right after one another is gone with once,
  to where it stops.
- **D-690: leaping into a fight.** Who joins a fight on screen after its first three seconds
  leaps in over a band of its side's colour, with its name and a cry, for 1.9 s while the
  world waits. Those who come within a second are shown together, and there are 14 s at the
  least between two.
- **D-693: a plot to kill.** One that has hated another by `plot_hate` (-400) for ten
  minutes, over three ill turns, and cares little for others looks at it every two minutes,
  and one time in ten makes up its mind to kill. It waits till the other is asleep or at
  work with nobody awake within seven tiles, creeps up (`creep`), and strikes three times as
  hard as its fists, half the time at the heart or the head. One awake may notice it three
  tiles off; a sleeper hurt wakes; if somebody comes it lets it be for a while. Seen, or if
  the other lives, it is told of: whoever was fond of that one hates it, and the judge has
  it pay `blood_price` and work that off, or sit in the cell. Unseen, whoever held the dead
  dearest suspects the one that hated it most, right or wrong.
- **D-694: a fall breaks bones.** How far one falls is counted till it lands
  (`Walker.fallen`), told of once, and hurts by the levels: its shins and feet first, so
  that one level breaks a bone as often as not, then its hips, and from three its head and a
  thigh. Whoever it lands on is hurt half as much. A broken shin lames the foot under it.
- **D-695: a graveyard.** At the first death known of, the architect lays out a place for
  the dead: on the ground above, ten tiles from where anybody lives, works, draws water or
  comes up the stairs, or six if there is none such, else on a quiet floor below. Graves lie
  at every other tile of every other row, and nothing else is laid out within three tiles of
  one. Graves from before stay where they are. Shut in with no such place, one is laid in a
  corner.
- **D-696: the dead are drawn up and down stairs.** Whoever draws one goes ahead by the
  stair, waits at its other end, and draws it to the stair and over it (`Shove.dz`). Each of
  the dead has a grave of its own, on whatever level.
- **D-697: clean as they look.** What one is stained with counts as it is seen, by the worst
  of it; from 280 of a thousand it washes between jobs, and covered in it before most work.
  Far from water, or not able to walk there, it wipes itself where it is, four times as
  slowly.
- **D-698: no two alike.** Names are given in an order of the seed. Each trait of one born
  lies between its parents', up to a fifth of the whole more or less, and one in eight is
  like neither; its knack and fumble are its own. How a dwarf looks is drawn and no longer
  follows from its name (`Looks`), hair and eyes mostly a parent's.
- **D-706: ground repeats every eight tiles, and what is beside it is laid over.** The
  cave's floor, the flagstones and the grass are each a block of eight by eight tiles that
  joins itself. Each pattern was kept in the atlas once for every way rock can lie beside
  it, which left no room; now two families are laid over the ground: `shade`, what rock
  casts on it, and `rim`, the faces and edges of open rock. The atlas went from 2037 cells
  to 1823 of 2048. Rock and ore keep their pattern of four.

## Open questions

- **The license** (D-33).
- **Bulk** (D-107): a container holds things by count, however big. A
  bulk for each thing and a container's room in bulk would limit how
  many of a stack go in, as weight does for hands and bodies.
- **Load** (D-107): what a body bears could slow it past a share of
  what it carries; a body weakened past what it holds (D-108) could
  drop something.
- **Gold from the rock** (D-106): a stack's count could be conserved
  (D-79) if the gold dug came out of stacks in the ore, not from
  nowhere.
- **Surprise** (D-105): what a dwarf did not expect, a thing not where
  it remembered or a kind it never saw, is not yet felt more strongly
  than anything else seen in the same mood.
- **Minds beyond the colony's** (D-117): the vocabulary, the compiler
  and the stack machine are the colony's own; another game with minds
  would want them shared, and the sensors and place sets declared by
  the game rather than fixed in `tasks`.
- **The colony's money** (D-103, D-121): settled (D-318 to D-341):
  food and drink sold by supply and demand, wells by tag and box kept
  by a keeper, wages paid whole, debt voted, tried and jailed, nature's
  food and water poor fare that upsets the stomach, and no caravan
  meals.
- **Water's weight** (D-235): the catalogue weighs a thing by its kind,
  so a cask or a waterskin weighs the same full or empty. A cask of
  6,000 water carried down weighs what an empty one does; weighing the
  water held would limit how much a dwarf carries down at once. Tried
  in iteration 105, a gram a drop in `grasp` and in `tasks`: every
  dwarf's full waterskin, 1.2 kilograms in its pack, then tipped its
  choices of what to carry (blocks not taken back to the mason, fewer
  stones put down, a stair's blocks), five scenes moved, and it was
  undone; it wants those choices recalibrated with it.
- **D-710: other languages.** What is written is English, in `appearance.ron` and here and there
  in the code. A file for each other language in the game's `data/lang` has what each of those
  texts is in it, whole, templates and choices too; what it has nothing for stays English. Text
  fields are translated as the appearance is read, for the thread that draws; another language
  reads it again and begins the channel anew. The gear chooses one; till then the browser's or
  the system's is spoken. Korean is the first.
- **D-711: words put together by language.** One, several, "a", "and", how long ago and the how
  manieth are texts of the file too. `ones` and `manies` have a thing's own counting word, and
  `{rest}` is where what comes after goes, for a language with its verbs last. Text is cut,
  padded and run by in cells, not in letters.
- **D-712: endings by how a word ends.** A file lists marks such as a subject's, each with what
  it is after a consonant and after a vowel, and whether an `l` counts as a vowel. They are
  settled once a text is filled, for Hangul, figures and Latin letters.
- **D-713: a font of what is used.** `scripts/letters.py` cuts Noto Sans KR to the letters the
  language files have and the other fonts lack; a test says when it is to be run again. A full
  glyph texture gives up the letter not asked for the longest, not all of them.
- **D-714: large words in other writing.** A stamp's letter that is not drawn by hand is made of
  the font's, in dots twice as fine, with the same edge, shadow and colours.
- **D-717: a brawl leaves what is built standing.** What lies about is knocked aside and may
  be snatched up to throw, but not a door, a torch, a bed, a pipe or what else is built where
  it stands, nor a mat or what hangs on a wall. A built door was pushed off its place, and the
  room it closed was none any more.
- **D-718: quick enough for a phone again.** Measured in a browser, a frame took twice what it
  had a day before. Ground hidden by a tile over it is no longer painted, and from far off,
  where no corner is rounded (D-637), a shorter shader is used. Sound is made at 32,000
  samples a second in a page, its sines and its fading are nearly right and not exact, what
  fades away ends at nothing, and the ground is looked at for it each third tick. Turned all
  the way down, it takes no time. The tube of glass (D-679) costs about a tenth of a frame.
  While the studio's wall is all the way in, the world behind it is not painted. A browser that
  draws without a graphics card runs all of a shader for each pixel, so that its figures say
  little of a phone's.
- **D-719: animals are no citizens.** Who votes, holds an office, is paid and counts as a mouth
  when prices are set is a dwarf. A goat was voted treasurer, as it has a mind as well.
- **D-720: a new colony looks and is told of as new.** The first spring follows no winter, so
  it is green from the start. In its first minute the colony is said to be new, and not none
  old. In a page the hint about the keys gives way to the channel.
- **D-721: one shaken by what it saw has nobody to get away from.** It was taken to have
  fought the first thing in the world, and went off from that.
