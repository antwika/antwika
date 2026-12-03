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

## Open questions

- **The license** (D-33).
- **What a mind forgets** (D-101): a limit to memory needs what a mind
  needs to weigh, so that a dwarf forgets a coin before a meal.
- **The colony's money** (D-103): the trader keeps every coin paid to
  it; what it should spend them on, so that money goes round.
