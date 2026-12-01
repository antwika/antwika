# Architectural principles

## 1. The engine is a hexagon

The engine core has three layers, each in its own crate:

- **Domain:** entities, components, sparse sets, fixed-point numbers,
  commands, ticks, snapshots, and the random-number function. Pure data and
  pure functions, with no I/O.
- **Ports:** the interfaces the core needs from the outside world: drawing,
  GPU compute, windowing and input, storage, time, and plugin loading.
- **Use cases:** what the engine does, written against ports only: wire an
  instance, run a tick, take and load a snapshot, record and replay input,
  and swap a plugin.

Adapters implement ports (wgpu, winit, file system, browser storage,
native and static plugin hosts). Apps put adapters and the engine
together. The game is a set of plugins and data, and the engine knows
nothing about it.

```mermaid
flowchart LR
  subgraph Apps
    desktop & web & cli & inspector
  end
  subgraph Adapters
    wgpu[render-wgpu / compute-wgpu]
    winit[window-winit]
    storage[storage-fs / storage-web]
    hosts[plugin host: native / static]
  end
  subgraph Core[Engine core]
    usecases[use-cases] --> ports
    usecases --> domain
    ports --> domain
  end
  Apps --> Adapters
  Apps --> Core
  Adapters --> ports
  game[Game plugins + data] --> abi[plugin ABI]
  hosts --> abi
```

## 2. One tick, two buffers, one writer

A tick reads the frozen state of tick N and writes tick N+1. Each component
type has exactly one writer system. Because nothing a system reads can
change during the tick, systems can run in any order, in parallel, in
chunks, or on the GPU, and the result is the same. Structural changes
(spawn, despawn, add or remove a component) are commands collected during
the tick and applied after it in canonical order: by kind, then entity,
then component.

Only components that have a writer are double-buffered. A component no
system writes is read-only data and is stored once.

## 3. Linear passes over sorted sparse sets

Each component type is a sparse set whose dense arrays stay sorted by
entity slot. Joining two components is then a linear merge of two sorted
arrays, which is O(n), needs no hashing and visits entities in the same
order every time. Applying a tick's commands merges a sorted batch into
each set, which is also linear.

## 4. No floats in state, and other determinism rules

Bit-identical results across Linux, Windows, WASM and the GPU depend on
these rules. State crates enforce them by lint and by the boundary check
([testing.md](testing.md#static-checks)):

| Rule | Why |
| --- | --- |
| No `f32` or `f64` | Rounding differs between compilers, CPUs and GPUs |
| No `usize` or `isize` in state | WASM is 32-bit, desktops are 64-bit |
| Overflow is explicit (`saturating_*`, `wrapping_*`) | Debug and release builds otherwise behave differently |
| No `HashMap`/`HashSet` iteration | Their order is random per process |
| No clocks, threads or I/O in kernels | Results would depend on timing |
| Byte order is little-endian, written explicitly | Snapshots must be identical everywhere |
| Padding bytes are always zero | Snapshot hashes must not see uninitialized memory |

Floats are allowed in code that cannot change state: drawing, the camera
and the user interface.

## 5. State lives in components only

Systems and plugins hold no state. Anything that spans ticks, such as a
timer, a clock phase or a counter, is a component. This is what makes a
snapshot complete, a replay exact, and a hot swap safe: a swapped plugin
finds everything it needs in storage.

## 6. Extreme composition

Components are small: often one field, sometimes none (a marker). An
entity's behavior comes from the set of components it has, and
templates in data combine them. A NOT gate, for example, is a NAND
template with both inputs reading the same source; a flip-flop is a
template of several NANDs.

## 7. Data first

Component schemas, templates, the world, systems configuration and the
composition of an instance are RON files. Code is generated from schemas,
not the other way round. A mod adds data and, if it needs new behavior,
a plugin.

## 8. Same kernel contract on CPU and GPU

A system's CPU kernel (Rust) and GPU kernel (WGSL) read and write the same
component columns in the same layout. Integer-only math makes
bit-identical results possible, and parity tests prove it per system. A
system without a GPU kernel always runs on the CPU, and on a browser
without WebGPU every system runs on the CPU.

## 9. Swappable at runtime, refused when unsafe

Systems are plugins on desktop. A swap happens between ticks: the
plugins are loaded again and the wiring is checked again (ABI version,
schema hashes, one writer per component) against the running world,
which keeps all its state. A swap that would break a rule is refused,
and the instance keeps the old plugins. Whether the engine and the
composition become plugins too is an open question in
[decisions.md](decisions.md#open-questions).

## 10. Everything is observable

Every state can be saved, loaded, hashed, exported as a texture, replayed
and compared in the inspector. A bug report is a snapshot plus an input
log.
