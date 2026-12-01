# Boundaries

This page lists the crates, which crate may depend on which, how folders
are laid out, and the contracts that cross a boundary at runtime: the
plugin ABI, the composition file, snapshots and state textures.

## Crates

**Crate list (D-35).** Crate names start with `antwika-`; the
table drops that prefix.

| Crate | Path | Kind | Purpose |
| --- | --- | --- | --- |
| `domain` | `packages/engine/domain` | lib | Entities, sparse sets, fixed point, commands, snapshot model, RNG |
| `ports` | `packages/engine/ports` | lib | Port traits: render, compute, window/input, storage, clock, plugin host |
| `use-cases` | `packages/engine/use-cases` | lib | Wire, tick, snapshot, replay, swap |
| `engine` | `packages/engine/runtime` | cdylib + lib | The core behind a C API (desktop), or linked in (web) |
| `abi` | `packages/plugin/abi` | lib | `repr(C)` types, plugin descriptor, port vtables, version handshake |
| `host-native` | `packages/plugin/host-native` | lib | Loads `.so`/`.dll` plugins (libloading) |
| `host-static` | `packages/plugin/host-static` | lib | Registers statically linked plugins (web) |
| `composition` | `packages/composition` | cdylib + lib | Reads a composition file, loads plugins, wires the instance |
| `schema` | `packages/schema/model` | lib | Schema file model, parsing, hashing |
| `codegen` | `packages/schema/codegen` | lib | Generates Rust types from schemas, used from `build.rs` |
| `render-wgpu` | `packages/adapters/render-wgpu` | lib | Keyed tilemap drawing, mip reduction |
| `compute-wgpu` | `packages/adapters/compute-wgpu` | lib | Runs WGSL kernels on component columns |
| `window-winit` | `packages/adapters/window-winit` | lib | Window, surface and input events |
| `storage-fs` | `packages/adapters/storage-fs` | lib | Snapshots, textures and logs on disk |
| `storage-web` | `packages/adapters/storage-web` | lib | The same in the browser (IndexedDB, downloads) |
| `test-kit` | `packages/test-kit` | lib, dev only | Fake adapters, world builders, hash helpers |
| `logic-gates-*` | `packages/games/logic-gates/...` | cdylib + lib | The prototype's systems, one crate per system |
| `xtask` | `xtask` | bin | Build, check and coverage tasks |

The apps (`apps/desktop`, `apps/web`, `apps/cli`, `apps/inspector`) are
binary crates.

## Allowed dependencies

Arrows point from a crate to what it may use. Anything not listed is
forbidden, and `cargo xtask check-boundaries` fails on it.

```mermaid
flowchart TD
  apps[apps/*] --> engine & composition & adapters[adapters/*] & hosts[host-native / host-static]
  composition --> abi & schema & hosts
  engine --> usecases[use-cases]
  engine --> abi
  usecases --> ports --> domain
  usecases --> domain
  adapters --> ports
  hosts --> abi
  abi --> domain
  games[games/*] --> abi & domain
  codegen --> schema
  schema --> domain
```

Rules that matter most:

- `domain` depends on no other workspace crate, and on no external crate
  with I/O, threads or floats in its public types.
- `use-cases` sees ports, never adapters.
- Games see only `abi` and `domain`. A game never depends on the engine,
  an adapter or another game.
- Nothing depends on an app.
- `test-kit` is allowed only as a dev-dependency.

The rules live in `boundaries.ron` at the repository root, which the check
reads together with `cargo metadata`.

**How adapters cross the C boundary (D-42).** Adapters are
ordinary Rust crates linked into the apps; they are not plugins. The
engine is a `cdylib`, so the app hands it each port as a `repr(C)` vtable
defined in `abi`. `abi` provides both directions: wrapping a Rust port
implementation as a vtable, and wrapping a vtable as a Rust port. Hot
swapping therefore covers systems, the composition and the engine, but not
adapters; changing an adapter means restarting the app.

## Folder layout

**Folder conventions (D-36).** Names say what a folder holds, so
a reader can find things without opening files.

```text
apps/
  desktop/  web/  cli/  inspector/
packages/
  engine/   domain/  ports/  use-cases/  runtime/
  plugin/   abi/  host-native/  host-static/
  adapters/ render-wgpu/  compute-wgpu/  window-winit/  storage-fs/  storage-web/
  schema/   model/  codegen/
  composition/
  test-kit/
  games/
    logic-gates/
      data/
        schemas/        one RON file per component
        templates/      NAND-composed parts: not, and, or, xor, d-flip-flop, counter, decoder
        worlds/         the clock world
        tilesets/       PNG atlas + RON index
      compositions/     logic-clock.ron
      systems/
        nand/  clock-source/  segment-display/
xtask/
docs/
```

Inside a crate:

```text
src/
  lib.rs              re-exports only
  <concept>/          one folder per concept, e.g. sparse_set/, fixed_point/
    mod.rs
    <type>.rs         one public type per file, named after it
kernels/              systems only
  cpu.rs
  gpu.wgsl
tests/                integration tests, named after the requirement or behavior
```

## Contracts

### Plugin ABI

Every plugin exports one symbol, `antwika_plugin_v1`, returning a
`PluginDescriptor`:

- `abi_version`: a `u32`, refused on mismatch.
- `name` and `version`.
- `schema_hashes`: the hash of every component schema it was built
  against, refused on mismatch.
- `systems`: for each system its name, the components it reads, the
  components it writes, its CPU kernel and, optionally, its WGSL source.

A CPU kernel is `extern "C" fn(ctx: *const TickContext, chunk: Range) -> Status`.
The host owns all memory; a kernel only reads the columns of tick N and
writes its own columns of tick N+1 and its command buffer.

### Composition file

A RON file that names the engine and plugins, the data folders, the world,
tick rate, seed, and each system's placement and configuration:

```ron
Composition(
    name: "logic-clock",
    engine: "antwika_engine",
    plugins: ["logic_gates_nand", "logic_gates_clock_source", "logic_gates_segment_display"],
    schemas: "../data/schemas",
    templates: "../data/templates",
    world: "../data/worlds/clock.ron",
    tilesets: ["../data/tilesets/gates.ron"],
    ticks_per_second: 60,
    seed: 1,
    systems: [
        (name: "nand", run_on: Cpu, threads: Auto),
        (name: "clock-source", run_on: Cpu, config: {"period": 60}),
        (name: "segment-display", run_on: Cpu),
    ],
)
```

### Snapshot

**Snapshot binary layout (D-37).** All integers are little-endian; every
section starts with its length so a reader can skip unknown sections.

1. Header: magic `ANTW`, format version `u32`, tick `u64`, seed `u64`.
2. Schema table: each component's name, version, fields and hash.
3. Entity allocator: generation per slot, then the free list in ascending
   order.
4. One section per component: entity count, sorted slots, then the values,
   field by field.
5. Systems configuration and placement.
6. Pending input events for the coming ticks, if any.

The snapshot hash is BLAKE3 over the whole file, so the hash depends only
on state, never on how it was produced.

### State texture

**State texture layout (D-38).** One lossless RGBA8 PNG, 1,024 texels
wide, with each 4-byte value in one texel. Row 0 is the header and a table
of contents: for each section, its kind, first row and length. Every
section of the binary snapshot follows, each starting on a new row, in the
same order and byte layout. Importing a texture produces the same bytes as
the binary file, so it has the same hash.

### Schema migrations

**Schema migrations (D-39).** A changed schema has a new version and a
migration file at `data/migrations/<component>/<from>-to-<to>.ron`, which
renames, adds with a default, or drops fields. On load or hot swap the
engine chains migrations from the saved version to the current one and
refuses a gap. Migrations that need code are out of scope for the
prototype.
