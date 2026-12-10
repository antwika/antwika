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

**Dev container.** `.devcontainer/` holds all of the above for VS Code's
Dev Containers extension or GitHub Codespaces: open the folder and
choose *Reopen in Container*. The first start installs the pinned
toolchain, `cargo-llvm-cov` and the matching `wasm-bindgen-cli`
(`.devcontainer/post-create.sh`); builds and the cargo registry live in
volumes. `.vscode/tasks.json` has the commands below as tasks (Terminal
> Run Task): the checks, tests, the colony's worlds and viewer, the web
build served on a port it asks for, 8080 by default and forwarded, and
the desktop app, which
needs a display. `.vscode/launch.json` debugs the viewer, the scene
tests and the desktop app with CodeLLDB.

**Build tasks (D-44).** Builds that need more than `cargo build` are
`cargo xtask` tasks:

| Task | What it does |
| --- | --- |
| `cargo xtask plugins [--release] [--windows]` | Builds every plugin, the engine and the composition into `target/<profile>/plugins/` |
| `cargo xtask web [--release]` | Builds the web app into `target/web/` |
| `cargo xtask serve [--port N]` | Serves `target/web/` on <http://localhost:8080>, or on port N |
| `cargo xtask wiki` | Makes the colony's wiki from its data into `target/wiki/` (D-272) |
| `cargo xtask pages` | Builds the web app for release and the wiki, as the one site GitHub Pages publishes, into `target/pages/` (D-273) |
| `cargo xtask check-boundaries` | Crates use only what `boundaries.ron` allows |
| `cargo xtask check-floats` | State crates hold no floats |
| `cargo xtask check-art` | The art lints and its tests pass; every atlas is as `scripts/tileset.py` draws it (D-241) |
| `cargo xtask coverage` | Every line is covered, apart from `coverage.ron` |
| `cargo xtask check` | Everything CI checks |

## What an instance is made of

```mermaid
flowchart LR
  app[desktop / web] -->|runtime| comp[composition plugin]
  app -->|runtime| engine[engine plugin]
  comp -->|reads through a data vtable| data[composition file, schemas, templates, world]
  app -->|plugin host| sys[system plugins]
  sys -->|descriptors| engine
  comp -->|tick 0 + manifest| app
  app -->|snapshot| engine
```

1. The app picks a runtime (the engine and composition linked in, or
   loaded with `--engine`), a data source (files on desktop, built-in
   files on the web) and a plugin host (native with `--plugins`,
   otherwise the plugins linked into the app).
2. The composition reads the composition file, schemas, templates and
   world, and returns tick 0's snapshot and a manifest naming the
   plugins, the appearance and the tick rate.
3. The engine creates an instance from that snapshot and adds each
   plugin, refusing one whose ABI version or schema hashes differ
   (D-34).
4. The engine wires the systems the state names: one writer per
   component, every component known, a GPU kernel for every system
   placed on the GPU. A failure stops the launch with an error naming
   the plugin, system, file or component.
5. The app runs ticks at the manifest's rate, reads the state back as
   snapshot bytes, and draws it with the appearance, its tileset and
   atlas.

## Desktop

### On Linux under WSLg

```sh
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron
```

With everything native, the engine, the composition and the systems
loaded from `.so` files, which F6 (systems) and F7 (engine and
composition) load again while the clock runs:

```sh
cargo xtask plugins
cargo run -p antwika-desktop --release -- \
  --composition packages/games/logic-gates/compositions/logic-clock.ron \
  --plugins target/debug/plugins --engine target/debug/plugins
```

wgpu uses Vulkan under WSLg. If no Vulkan device is found,
`WGPU_BACKEND=gl` falls back to OpenGL. Under WSL the window opens
through X11 (XWayland): WSLg's Wayland compositor drops the app's
connection now and then, which shows as `Io error: Broken pipe`. Saves go to the working folder,
or to `--saves <dir>`.

### The other games

Pong, breakout and snake (D-60); sudoku, castle defense, a dungeon
generator and an idle game (D-63); a dwarf colony (D-64); and a
platformer, a race and match three (D-65); and an ant colony (D-72) are
each a package of their own under `packages/games`, built on what
`packages/games/common` holds (D-68):

```sh
cargo run -p antwika-desktop --release -- \
  --composition packages/games/pong/compositions/pong.ron
```

`breakout`, `snake`, `sudoku`, `defense`, `dungeon`, `idle`, `colony`,
`platformer`, `race`, `gems` and `ants` start the others the same way:
`packages/games/<game>/compositions/<game>.ron`. The keys each game
claims (D-58) steer it instead of panning:

| Game | Keys |
| --- | --- |
| Pong | W and S for the left paddle, the up and down arrows for the right |
| Breakout | The left and right arrows, or A and D |
| Snake | The arrows, or W, A, S and D |
| Sudoku | The arrows (or W, A, S and D) move, 1 to 9 write, 0 clears, N makes a new puzzle |
| Castle defense | The arrows (or W, A, S and D) move the cursor, Space builds a tower |
| Dungeon | Space grows a new dungeon at once |
| Idle | Space digs, 1 to 6 buy producers |
| Dwarf colony | None: the dwarves look after themselves |
| Platformer | The left and right arrows (or A and D) run, the up arrow, W or Space jumps |
| Race | The up arrow (or W) speeds up, the down arrow (or S) brakes and backs up, the left and right arrows (or A and D) steer |
| Match three | The arrows (or W, A, S and D) move the cursor, Space picks a gem up, an arrow then swaps it |
| Ant colony | None: the ants run on the GPU |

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
| Show the level below or above | `>` and `<` |
| Show a character's sheet, or close it | Click it; click elsewhere, its `x` or Escape |
| Scroll a sheet | The wheel, or a drag, over it |
| Pause and resume | Space |
| Step one tick | `.` while paused |
| Speed down and up | `[` and `]` |
| Save snapshot | `F5` (binary) and `Shift+F5` (state texture) |
| Load snapshot | `F9` |
| Replay from the save and compare | `F10` |
| Reload the system plugins | `F6` |
| Reload the engine and composition | `F7` |
| Quit | Escape, with no sheet open |

## Web

```sh
cargo xtask web --release
cargo xtask serve        # http://localhost:8080
cargo xtask serve --port 9000   # or another port
```

The page runs the grid of clocks with the plugins linked in and the
game's files built in; `#pong`, `#breakout`, `#snake`, `#sudoku`,
`#defense`, `#dungeon`, `#idle`, `#colony`, `#platformer`, `#race` or
`#gems` or `#ants` after the address starts that game instead; saves last until the page closes. It draws with
WebGPU, or WebGL2 where a browser lacks it. Systems run on the CPU.

### On GitHub Pages

Every push to `main` publishes the web app and the colony's wiki
(`.github/workflows/pages.yml`, D-273):

- the app at <https://antwika.github.io/antwika/>, and a game by its
  hash, <https://antwika.github.io/antwika/#colony>;
- the wiki at <https://antwika.github.io/antwika/wiki/>.

`cargo xtask pages` builds the same site into `target/pages/`. Pages
must be set to publish from GitHub Actions (Settings, Pages, Source),
once.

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

## The colony's wiki

```sh
cargo xtask wiki         # then open target/wiki/index.html
```

A static site of the colony's content, made from its data and nothing
else (D-272): a page for every kind of thing, workshop, role and
creature, and one for the rock's strata, each thing drawn by its sprite
from the colony's atlas. A thing's page opens with what it is for, in
sentences put together from the relations the data holds: how it comes
about, what it does, what it ends up in through recipe after recipe and
what it is made of in the end (D-274). It lists all of its fields; how it
is made, what it is made into, how it is taken apart, and what it is left
from; where it is found in the rock; and what names it. Every name of a
kind, workshop or role links to its page. The index has a search box.

It is made again from scratch each time, so it is always as the data is:
a field added to a kind shows on its page under its own name, the comment
above an entry is its description, and a `// ---- Heading ----` comment
in `kinds.ron` is the section the kinds under it are listed in. Each
entry of `kinds.ron`, `recipes.ron`, `apart.ron`, `workshops.ron` and
`builds.ron` must be on a line of its own, as they all are, so that its
comment can be found.
