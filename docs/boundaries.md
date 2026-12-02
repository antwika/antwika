# Boundaries

This page lists the crates, which crate may depend on which, how folders
are laid out, and the contracts that cross a boundary at runtime: the
plugin ABI, the composition file, snapshots and state textures.

## Crates

**Crate list (D-35, D-49).** Crate names start with `antwika-`; the
table drops that prefix.

| Crate | Path | Purpose |
| --- | --- | --- |
| `domain` | `packages/engine/domain` | Entities, sparse sets, fixed point, commands, templates, snapshots, RNG |
| `ports` | `packages/engine/ports` | Port traits: system, compute, data source, storage, plugin host |
| `use-cases` | `packages/engine/use-cases` | Wire, tick, build worlds from templates, replay |
| `engine` | `packages/engine/runtime` | The engine as a plugin: instances behind a C table (D-57) |
| `abi` | `packages/plugin/abi` | `repr(C)` descriptor, kernel context and API, command words, host-side adapter |
| `host-native` | `packages/plugin/host-native` | Loads `.so`/`.dll` plugins, copying each first so it can be loaded again |
| `host-static` | `packages/plugin/host-static` | Registers plugins linked into the app |
| `runtime` | `packages/plugin/runtime` | The app's side of the engine and composition tables |
| `schema` | `packages/schema/model` | Reads component schema files |
| `codegen` | `packages/schema/codegen` | Generates Rust component types, from `build.rs` |
| `composition` | `packages/composition` | Builds tick 0 and the manifest from a composition; also a plugin (D-57) |
| `compute-wgpu` | `packages/adapters/compute-wgpu` | Runs WGSL kernels |
| `render-wgpu` | `packages/adapters/render-wgpu` | Scenes, key mips, the camera and the tilemap renderer |
| `storage-fs` | `packages/adapters/storage-fs` | Files, saves and state textures on disk |
| `storage-web` | `packages/adapters/storage-web` | Built-in data and in-memory saves in the browser |
| `gui` | `packages/gui` | Panels laid out to fit any screen, scrolled and closed by input (D-94) |
| `shell` | `packages/shell` | Session, controls and view, shared by the apps with a screen |
| `test-kit` | `packages/test-kit` | Running one system, data in memory; dev only |
| `logic-gates-components` | `packages/games/logic-gates/components` | The game's generated component types and signal reading |
| `logic-gates-*` | `packages/games/logic-gates/systems/*` | The game's systems, one plugin each |
| `common-components` | `packages/games/common/components` | The component types games share, generated from `common/data/schemas`, the rules games share (D-68), and ground and finding a way across it (D-84, D-85, D-87) |
| `common-*` | `packages/games/common/*` | Plugins games share: `common-input`, which keys are held, and `common-systems`: place, walk, physics, camera, paddles, readout, grasp, perceive, energy, water and rest (D-70, D-73, D-87) |
| `game-*` | `packages/games/<game>` | One game each: its plugin and its own component types, generated from its `data/schemas` (D-68) |
| `xtask` | `xtask` | Build and check tasks |

The apps `cli`, `desktop`, `inspector` and `web` are in `apps/`. The
desktop and web apps reach the engine and the composition only through
`runtime`; the headless cli and inspector link them directly (D-57).

## Allowed dependencies

[`boundaries.ron`](../boundaries.ron) at the repository root lists, for
every crate, the workspace crates it may use. `cargo xtask
check-boundaries` compares it with `cargo metadata` and fails on
anything else. In short:

```mermaid
flowchart TD
  apps[apps/*] --> shell & composition & hosts[host-native / host-static] & adapters[adapters/*] & games
  shell --> composition & render[render-wgpu] & storage[storage-fs]
  composition --> usecases[use-cases] & schema
  usecases --> ports --> domain
  hosts --> abi --> ports
  adapters --> ports
  games[games/*] --> abi & domain
  codegen --> schema --> domain
```

Rules that matter most:

- `domain` uses no other workspace crate.
- `use-cases` sees ports, never adapters.
- Games see only `abi`, `domain` and their own components crate; the
  components crate builds with `codegen`.
- Nothing depends on an app.
- `test-kit` is allowed only as a dev-dependency.

**Adapters and the C boundary (D-42).** Adapters are Rust crates linked
into the apps. The engine, the composition and the systems cross the C
boundary as plugins, and the ports they need (data source, compute)
cross as vtables. Hot swapping covers all three and keeps all state;
changing an adapter means restarting the app.

## Folder layout

**Folder conventions (D-36).** Names say what a folder holds.

```text
apps/          cli/  desktop/  inspector/  web/
packages/
  engine/      domain/  ports/  use-cases/
  plugin/      abi/  host-native/  host-static/
  adapters/    compute-wgpu/  render-wgpu/  storage-fs/  storage-web/
  schema/      model/  codegen/
  composition/
  gui/
  shell/
  test-kit/
  games/
    logic-gates/
      data/
        schemas/       one RON file per component
        templates/     NAND-composed parts: not, and, or, xor, xnor, and3,
                       d-latch, d-flip-flop, t-flip-flop, ring, counter3,
                       decoder, display-register, display, clock
        worlds/        single-clock, clock-grid
        tilesets/      gates.png and its index, made by scripts/tileset.py
        appearance.ron how entities are drawn
      compositions/    single-clock.ron, logic-clock.ron
      components/      generated component types
      systems/         nand/  segment-display/
    common/            what the other games share (D-68)
      components/      shared component types and rules
      input/           the input plugin
      systems/         the shared systems: place, walk, physics, camera,
                       readout and the bodies' own
      data/            shared schemas, templates (readout, wall) and
                       input maps
    pong/  breakout/  snake/  sudoku/  defense/  dungeon/  idle/
    colony/  platformer/  race/  gems/
                       one game each: Cargo.toml, build.rs, src/lib.rs,
                       data/ (schemas, templates, world.ron,
                       appearance.ron, tilesets) and compositions/
scripts/       tileset.py, and worlds.py for the worlds drawn as maps
xtask/
docs/
```

Inside a crate, `src/lib.rs` declares modules; each concept is a folder
or file named after it, one public type per file where a concept has
several. Systems keep their GPU kernel in `kernels/gpu.wgsl`. Tests that
span modules are in `tests/`.

## Contracts

### Plugin ABI

Every plugin exports one symbol, `antwika_plugin_v1`, returning a
`PluginDescriptor`:

- `abi_version`: a `u32`, refused on mismatch.
- `name` and `version`.
- `schema_hashes`: the hash of every component schema it was built
  against, refused on mismatch.
- `systems`: for each system its name, the components it reads, the
  components it writes, the components it only gives the entities it
  spawns, its CPU kernel and, optionally, its WGSL source.

A CPU kernel is `unsafe extern "C" fn(context: *const KernelContext) -> u32`,
returning `0` on success. The context holds the tick, the seed, every
slot's generation, the read columns, the written columns (or the chunk
of them this call owns), the settings, the tick's input and a command
sink. The host owns all memory; a kernel reads tick N and writes only
its own columns of tick N+1. Plugin authors implement the safe
`CpuKernel` trait and export with `export_plugin!`.

A command is sent as words and names components by their position in
the system's `writes` (D-46), then in its `spawns`: a spawn may use
either, an insert or a removal only the writes (D-69). Adding `spawns`
made this ABI version 4, and telling a written column how its words
merge (D-71) version 5, and passing each kernel its world's lineage
(D-86) version 6.

### GPU kernel

A WGSL kernel gets four storage buffers: a header of offsets, the read
data, the written values (D-47), and the accumulators of merged
components (D-71). The compute adapter prepends a prelude with
`is_alive`, `read_has`, `read_get`, `read_len`, `read_at`, `write_len`, `write_slot`,
`write_get` and `write_set`, so a kernel reads the same columns its CPU
twin does, and `write_index`, `merge_sum_u`, `merge_sum_i`,
`merge_min_u`, `merge_min_i`, `merge_max_u`, `merge_max_i`, `merge_any`
and `merge_all`, with which any invocation contributes to any entity's
merged value. A sum is kept in 64 bits and limited to the field's range
when the values are read back, so the order of contributions does not
matter. The entry point is `main` with a workgroup size of 64.

### Engine and composition plugins

The engine library exports `antwika_engine_v1`, returning an
`EngineApi`: create an instance from snapshot bytes, add a system
plugin's descriptor, clear plugins, wire, lend a GPU as a
`ComputeVtable`, tick, write the state as snapshot bytes, load a
snapshot, and write a delta: what changed since the last delta. A delta
is the whole snapshot after creating or loading an instance or after a
tick that spawned or removed something, and otherwise only the tick and
the values of the columns systems wrote, which is what an app needs each
frame, and queue an input event for a tick (D-58). Adding the delta
made this ABI version 2, and input version 3. The composition library
exports `antwika_composition_v1`, returning a `CompositionApi` whose
`compose` reads files through a `DataVtable` and writes tick 0's
snapshot and a manifest (name, plugins, appearance file, tick rate, the
keys the game claims) as `key=value` lines. Every function reports
failure with a status and a message written to a byte sink. Both tables
start with the ABI version, which the runtime checks.

### Composition file

A RON file that names the plugins, the data folders, the appearance, the
world, tick rate, seed, and each system's placement and configuration:

```ron
Composition(
    name: "logic-clock",
    plugins: ["logic_gates_nand", "logic_gates_segment_display"],
    schemas: ["../data/schemas"],
    templates: ["../data/templates"],
    appearance: Some("../data/appearance.ron"),
    world: "../data/worlds/clock-grid.ron",
    ticks_per_second: 60,
    seed: 1,
    systems: [
        (name: "nand", run_on: Cpu, threads: Auto),
        (name: "segment-display", run_on: Cpu),
    ],
)
```

A game that takes keys maps their names to input kinds, which its
systems read as input events (D-58):
`inputs: {"ArrowLeft": 0, "ArrowRight": 1, "a": 0, "d": 1}`. Maps that
several games share live in files a composition lists first, its own
`inputs` over them (D-67):
`input_maps: ["../data/inputs/directions.ron"], inputs: {"Space": 4}`.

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

**Schema migrations (D-39), not built yet.** A changed schema has a new version and a
migration file at `data/migrations/<component>/<from>-to-<to>.ron`, which
renames, adds with a default, or drops fields. On load or hot swap the
engine chains migrations from the saved version to the current one and
refuses a gap. Migrations that need code are out of scope for the
prototype.
