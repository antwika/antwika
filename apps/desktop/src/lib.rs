//! The desktop app (D-29): a window on Linux under WSLg and on Windows.
#![forbid(unsafe_code)]

mod options;
mod window;

pub use options::Options;

use antwika_composition::compose;
use antwika_host_native::NativeHost;
use antwika_host_static::StaticHost;
use antwika_ports::plugin_host::PluginHost;
use antwika_shell::{Framing, Session, load_assets, screenshot};
use antwika_storage_fs::{FsData, FsStorage};

/// How to use the app.
pub const USAGE: &str = "usage:
  antwika-desktop --composition <file> [--plugins <dir>] [--saves <dir>]
  antwika-desktop --composition <file> --screenshot <out.png> [--ticks <n>]
                  [--size <width>x<height>] [--zoom <pixels per tile>]
                  [--center <x>,<y>]

Without --plugins the app uses the plugins built into it; with it, it
loads them from that folder (build them with `cargo xtask plugins`), and
F6 loads them again. --screenshot draws the state after --ticks ticks to
a PNG without opening a window.

keys: drag or arrows to pan, wheel or +/- to zoom, Home to fit,
      Space to pause, . to step, [ and ] for speed,
      F5 to save, Shift+F5 to save a state texture, F9 to load,
      F10 to replay from the save, F6 to reload plugins, Esc to quit";

/// The plugins this app has built in.
#[must_use]
pub fn built_in() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_clock_source",
            logic_gates_clock_source::descriptor,
        )
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

fn host(options: &Options) -> Box<dyn PluginHost> {
    match &options.plugins {
        Some(dir) => Box::new(NativeHost::new(dir)),
        None => Box::new(built_in()),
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
    let mut host = host(&options);
    let instance = compose(&path, &FsData, host.as_mut()).map_err(|error| error.to_string())?;
    let assets = load_assets(&instance, &FsData)?;
    let storage = Box::new(FsStorage::new(&options.saves));
    let mut session = Session::new(instance, storage, host);
    if let Some(out) = &options.screenshot {
        session.run(options.ticks)?;
        let framing = Framing {
            size: options.size,
            zoom: options.zoom,
            center: options.center,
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
