# Building and launching

This page describes how to build every target and how an instance is
composed and started.

## Toolchain

**Toolchain pinning (D-41).** `rust-toolchain.toml` pins an exact
stable Rust version with the targets `wasm32-unknown-unknown` and
`x86_64-pc-windows-gnu`; `rustup` installs it on first use. The pinned
version is the minimum supported version too. Host and plugins are
always built by the same toolchain in the same workspace.

Other tools:

- `cargo-llvm-cov` for coverage: `cargo install cargo-llvm-cov --locked`;
- `wasm-bindgen-cli` for the web build, at the same version as the
  `wasm-bindgen` crate in `Cargo.lock`:
  `cargo install wasm-bindgen-cli --version <version> --locked`;
- Mesa's Vulkan drivers, for wgpu under WSLg and for the software GPU
  (lavapipe) in tests;
- MinGW-w64 (`gcc-mingw-w64-x86-64`), only to build Windows binaries
  from WSL.

**Build tasks (D-44).** Builds that need more than `cargo build` are
`cargo xtask` tasks:

| Task | What it does |
| --- | --- |
| `cargo xtask plugins [--release] [--windows]` | Builds every plugin into `target/<profile>/plugins/` |
| `cargo xtask web [--release]` | Builds the web app into `target/web/` |
| `cargo xtask serve` | Serves `target/web/` on <http://localhost:8080> |
| `cargo xtask check-boundaries` | Crates use only what `boundaries.ron` allows |
| `cargo xtask check-floats` | State crates hold no floats |
| `cargo xtask coverage` | Every line is covered, apart from `coverage.ron` |
| `cargo xtask check` | Everything CI checks |

## What an instance is made of

```mermaid
flowchart LR
  app[app: desktop / web / cli / inspector] -->|reads with a data source| comp[composition file]
  app -->|chooses| host[plugin host: native or static]
  comp -->|names| sys[system plugins]
  comp -->|names| data[schemas, templates, world, appearance]
  host -->|loads and checks| sys
  app -->|wires| instance[schedule + tick 0]
```

1. The app picks a data source (files on desktop, built-in files on the
   web) and a plugin host (native with `--plugins`, otherwise the
   plugins linked into the app).
2. `compose` reads the composition and the schema files, and loads each
   plugin, refusing one whose ABI version or schema hashes differ
   (D-34).
3. It reads the templates and the world, and builds tick 0 from them.
4. It wires the systems the composition names: one writer per component,
   every component known, a GPU kernel for every system placed on the
   GPU. A failure stops the launch with an error naming the plugin,
   system, file or component.
5. The app runs ticks at the composition's rate. Apps with a screen also
   load the appearance, its tileset and atlas, and draw every frame.

## Desktop

### On Linux under WSLg

```sh
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

With native plugins, which F6 loads again while the clock runs:

```sh
cargo xtask plugins
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron \
  --plugins target/debug/plugins
```

wgpu uses Vulkan under WSLg. If no Vulkan device is found,
`WGPU_BACKEND=gl` falls back to OpenGL. Saves go to the working folder,
or to `--saves <dir>`.

A screenshot without a window:

```sh
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/single-clock.ron \
  --screenshot clock.png --ticks 461 --size 960x640
```

`--zoom <pixels per tile>` and `--center <x>,<y>` frame it.

### On Windows

Built from WSL with the GNU target and started through WSL's Windows
interop, or built natively on Windows with the MSVC toolchain:

```sh
cargo xtask plugins --windows
cargo build -p antwika-desktop --release --target x86_64-pc-windows-gnu
./target/x86_64-pc-windows-gnu/release/antwika-desktop.exe \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

### Controls

| Action | Key or input |
| --- | --- |
| Pan | Drag, or arrow keys |
| Zoom | Mouse wheel, or `+` and `-` |
| Fit the world on screen | Home |
| Pause and resume | Space |
| Step one tick | `.` while paused |
| Speed down and up | `[` and `]` |
| Save snapshot | `F5` (binary) and `Shift+F5` (state texture) |
| Load snapshot | `F9` |
| Replay from the save and compare | `F10` |
| Reload plugins | `F6` |
| Quit | Escape |

## Web

```sh
cargo xtask web --release
cargo xtask serve        # http://localhost:8080
```

The page runs the grid of clocks with the plugins linked in and the
game's files built in; saves last until the page closes. It draws with
WebGPU, or WebGL2 where a browser lacks it. Systems run on the CPU.

## Headless

```sh
cargo run -p antwika-cli -- run    --composition <file> --ticks 600
cargo run -p antwika-cli -- run    --composition <file> --snapshot <in.bin|in.png> \
                                   --inputs <log> --ticks 600      # a replay
cargo run -p antwika-cli -- check  --composition <file> --ticks 600
cargo run -p antwika-cli -- parity --composition <file> --ticks 600
```

`run` prints the tick and hash it ends at, and saves the final state
with `--save <out.bin>` or `--texture <out.png>`. `check` proves threads
and system order do not change the hash; `parity` proves CPU and GPU
kernels agree.

## Inspector

```sh
cargo run -p antwika-inspector -- show <snapshot.bin|state.png>
cargo run -p antwika-inspector -- diff <a> <b>
cargo run -p antwika-inspector -- step <snapshot> --composition <file> --ticks 3
```
