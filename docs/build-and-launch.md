# Building and launching

This page describes how to build every target and how an instance is
composed and started. None of it exists yet; it is the plan the code
will follow.

## Toolchain

**Toolchain pinning (D-41).** `rust-toolchain.toml` pins an
exact stable Rust version with the targets `wasm32-unknown-unknown` and
`x86_64-pc-windows-gnu`. The pinned version is the minimum supported
version too, and Renovate proposes updates. Host and plugins are always
built by the same toolchain in the same workspace, even though the C ABI
would allow otherwise.

Other tools:

- `cargo-llvm-cov` for coverage;
- `wasm-bindgen-cli` for the web build;
- MinGW-w64 (`gcc-mingw-w64-x86-64`) to build Windows binaries from WSL;
- Mesa Vulkan drivers, for wgpu under WSLg and lavapipe in tests.

**Build tasks (D-44).** Builds that need more than `cargo build`
go through `cargo xtask`, a Rust binary in the workspace, so no other
scripting language is needed.

## What an instance is made of

```mermaid
flowchart LR
  app[app: desktop / web / cli / inspector] -->|loads| engine[engine plugin]
  app -->|loads| comp[composition plugin]
  comp -->|reads| file[compositions/logic-clock.ron]
  comp -->|loads| sys[system plugins]
  comp -->|reads| data[schemas, templates, world, tilesets]
  app -->|hands ports as vtables| engine
  comp -->|wires and checks| engine
```

1. The app starts its adapters: window, renderer, compute, storage.
2. It loads the engine plugin and the composition plugin.
3. The composition plugin reads the composition file and loads the system
   plugins it names, checking each plugin's ABI version and schema hashes.
4. It loads the schemas, templates and world, and registers the systems
   with their placement (CPU or GPU) and configuration.
5. The engine checks the wiring: one writer per component, every read
   component exists, every GPU kernel compiles. Any failure stops the
   launch with an error naming the plugin, system or component.
6. The engine builds tick 0 from the world, or loads a snapshot instead,
   and starts ticking at the composition's rate.

On the web, steps 2 and 3 use the static host: the same plugins are
compiled into the app and found by name.

## Building

```sh
cargo build                                  # all crates for this machine
cargo xtask plugins                          # plugins into target/<profile>/plugins/
cargo xtask plugins --target windows         # Windows .dll plugins from WSL
cargo xtask web                              # WASM app into target/web/
```

`cargo xtask plugins` copies each `cdylib` into one folder, where the
plugin host looks for `lib<name>.so` on Linux and `<name>.dll` on Windows.

## Launching

### Desktop, on Linux under WSLg

```sh
cargo xtask plugins
cargo run -p antwika-desktop -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

wgpu uses Vulkan through Mesa's Direct3D 12 driver under WSLg. If no
Vulkan device is found, `WGPU_BACKEND=gl` falls back to OpenGL.

### Desktop, on Windows

Built from WSL with the GNU target and started through WSL's Windows
interop, or built natively on Windows with the MSVC toolchain:

```sh
cargo xtask plugins --target windows
cargo build -p antwika-desktop --target x86_64-pc-windows-gnu
./target/x86_64-pc-windows-gnu/debug/antwika-desktop.exe \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

### Web

```sh
cargo xtask web
cargo xtask serve        # serves target/web/ on http://localhost:8080
```

The web build needs a browser with WebGPU to run GPU kernels and draws
with WebGL2 otherwise; then every system runs on the CPU.

### Headless

```sh
cargo run -p antwika-cli -- run    --composition <file> --ticks 600 --hash
cargo run -p antwika-cli -- replay --snapshot <file> --inputs <log> --hash
cargo run -p antwika-cli -- parity --composition <file> --ticks 600
```

### Inspector

```sh
cargo run -p antwika-inspector -- <snapshot.bin | state.png> [other]
```

With two files it shows the differences between them.

## Controls in the prototype

| Action | Key or input |
| --- | --- |
| Pan | Drag, or arrow keys |
| Zoom | Mouse wheel, or `+` and `-` |
| Pause and resume | Space |
| Step one tick | `.` while paused |
| Speed down and up | `[` and `]` |
| Save snapshot | `F5` (binary) and `Shift+F5` (texture) |
| Load snapshot | `F9` |
| Replay from last save | `F10` |
