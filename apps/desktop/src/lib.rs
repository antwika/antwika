//! The desktop app (D-29): a window on Linux under WSLg and on Windows.
#![forbid(unsafe_code)]

mod options;
mod window;

pub use options::Options;

use antwika_abi::runtime::RawPluginHost;
use antwika_host_native::NativeHost;
use antwika_host_static::StaticHost;
use antwika_runtime::Runtime;
use antwika_shell::{Framing, RuntimeLoader, Session, load_assets, screenshot};
use antwika_storage_fs::{FsData, FsStorage};

/// How to use the app.
pub const USAGE: &str = "usage:
  antwika-desktop --composition <file> [--plugins <dir>] [--engine <dir>]
                  [--saves <dir>]
  antwika-desktop --composition <file> --screenshot <out.png> [--ticks <n>]
                  [--size <width>x<height>] [--zoom <pixels per tile>]
                  [--center <x>,<y>] [--level <z>] [--pick <x>,<y>]
                  [--open <board key>] [--hover <px>,<py>]

Without --plugins the app uses the system plugins built into it, and
without --engine its built-in engine and composition; with them, it
loads those libraries from the folder (build them with `cargo xtask
plugins`). F6 loads the plugins again and F7 the engine, keeping the
state. --screenshot draws the state after --ticks ticks to a PNG
without opening a window: with --pick, the sheet of what is on that
tile; with --open, a board, or help with h; with --hover, a glance at
what is under that pixel.

keys: click to look at a thing, again for the next there; names in a
      sheet or board lead to what they name; b back, f follow,
      h help, and a game's boards by their keys;
      drag or arrows to pan, wheel or +/- to zoom, Home to fit,
      < and > for the level, Space to pause, . to step, [ and ] for speed,
      F5 to save, Shift+F5 to save a state texture, F9 to load,
      F10 to replay from the save, F6 to reload plugins,
      F7 to reload the engine, Esc to close a panel, then to quit";

/// The plugins this app has built in.
#[must_use]
pub fn built_in() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
        .with("common_input", common_input::descriptor)
        .with("common_systems", common_systems::descriptor)
        .with("game_pong", game_pong::descriptor)
        .with("game_breakout", game_breakout::descriptor)
        .with("game_snake", game_snake::descriptor)
        .with("game_gems", game_gems::descriptor)
        .with("game_ants", game_ants::descriptor)
        .with("game_race", game_race::descriptor)
        .with("game_platformer", game_platformer::descriptor)
        .with("game_colony", game_colony::descriptor)
        .with("game_idle", game_idle::descriptor)
        .with("game_dungeon", game_dungeon::descriptor)
        .with("game_defense", game_defense::descriptor)
        .with("game_sudoku", game_sudoku::descriptor)
}

fn host(options: &Options) -> Box<dyn RawPluginHost> {
    match &options.plugins {
        Some(dir) => Box::new(NativeHost::new(dir)),
        None => Box::new(built_in()),
    }
}

/// Loads the engine from `--engine`'s folder, or uses the built-in one.
fn loader(options: &Options) -> RuntimeLoader {
    match options.engine.clone() {
        Some(dir) => Box::new(move || NativeHost::new(&dir).runtime()),
        None => Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
    }
}

/// Runs the app with `args`.
///
/// # Errors
///
/// Bad arguments, a composition that does not load, or no GPU.
pub fn run(args: &[String]) -> Result<(), String> {
    let options = Options::parse(args)?;
    let Some(path) = options.composition.clone() else {
        return Err(format!("--composition is required\n\n{USAGE}"));
    };
    let storage = Box::new(FsStorage::new(&options.saves));
    let mut session = Session::new(loader(&options), &path, &FsData, host(&options), storage)?;
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData)?;
    if let Some(out) = &options.screenshot {
        // Without a window, a GPU of its own for systems placed on it.
        let compute = antwika_compute_wgpu::WgpuCompute::new().map_err(|error| error.0)?;
        session.set_compute(std::sync::Arc::new(compute));
        session.run(options.ticks)?;
        let framing = Framing {
            size: options.size,
            zoom: options.zoom,
            center: options.center,
            level: options.level,
            pick: options.pick,
            open: options.open.clone(),
            hover: options.hover,
        };
        let image = screenshot(&assets, session.world(), &framing)?;
        let texture = antwika_domain::snapshot::StateTexture {
            width: image.width,
            height: image.height,
            rgba: image.rgba,
        };
        let png = antwika_storage_fs::encode_png(&texture)?;
        return std::fs::write(out, png).map_err(|error| format!("{out}: {error}"));
    }
    window::run(session, assets, options.frames)
}
