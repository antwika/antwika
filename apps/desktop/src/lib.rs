//! The desktop app (D-29): a window on Linux under WSLg and on Windows.
#![forbid(unsafe_code)]

mod options;
mod window;

pub use options::Options;

use antwika_abi::runtime::RawPluginHost;
use antwika_host_native::NativeHost;
use antwika_host_static::StaticHost;
use antwika_runtime::Runtime;
use antwika_shell::{Action, Framing, RuntimeLoader, Session, load_assets, screenshot, televised};
use antwika_storage_fs::{FsData, FsStorage};

/// How to use the app.
pub const USAGE: &str = "usage:
  antwika-desktop --composition <file> [--plugins <dir>] [--engine <dir>]
                  [--saves <dir>] [--sound on|off|<player with its options>]
  antwika-desktop --composition <file> --screenshot <out.png> [--ticks <n>]
                  [--size <width>x<height>] [--zoom <pixels per tile>]
                  [--center <x>,<y>] [--level <z>] [--pick <x>,<y>]
                  [--open <board key>] [--hover <px>,<py>]
                  [--density <pixels a point>]
                  [--load <dir with a save>] [--show <seconds>,<every>]
                  [--language <code>]

Without --plugins the app uses the system plugins built into it, and
without --engine its built-in engine and composition; with them, it
loads those libraries from the folder (build them with `cargo xtask
plugins`). F6 loads the plugins again and F7 the engine, keeping the
state. --screenshot draws the state after --ticks ticks to a PNG
without opening a window: with --pick, the sheet of what is on that
tile; with --open, a board, or help with h; with --hover, a glance at
what is under that pixel; with --density, as a screen of that many
pixels a point draws its panels, a phone's 3. --load goes on from a
save. --show plays the channel for so many seconds instead, a picture
every so many, and prints what it said. The game's sound (D-705) is
heard from the middle of the screen: on the machine's own device on
Windows and macOS, elsewhere through `paplay`; --sound off for none,
or the program to play it through, which is given samples of sixteen
bits, two channels, 48,000 a second, on its input. --language ko has
all written in Korean till another language is chosen in the channel's
settings; without it a window speaks as the system does (D-710).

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
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor)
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
    let saves = options.load.as_ref().unwrap_or(&options.saves);
    let storage = Box::new(FsStorage::new(saves));
    let mut session = Session::new(loader(&options), &path, &FsData, host(&options), storage)?;
    let mut assets = load_assets(session.manifest().appearance.as_deref(), &FsData)?;
    assets.words.locale = options.locale(sys_locale::get_locale);
    if options.load.is_some() {
        session.act(Action::Load)?;
    }
    if let Some(out) = &options.screenshot {
        // Without a window, a GPU of its own for systems placed on it.
        let compute = antwika_compute_wgpu::WgpuCompute::new().map_err(|error| error.0)?;
        session.set_compute(std::sync::Arc::new(compute));
        session.run(options.ticks)?;
        antwika_gui::set_density(options.density);
        // The channel, a picture every so often, numbered, and what it said
        // (D-541).
        if let Some(show) = options.show {
            let stem = out.trim_end_matches(".png");
            let told = televised(
                &assets,
                &mut session,
                options.size,
                show,
                |number, image| written(&format!("{stem}-{number:02}.png"), image),
            )?;
            println!("{}", told.join("\n"));
            return Ok(());
        }
        let framing = Framing {
            size: options.size,
            zoom: options.zoom,
            center: options.center,
            level: options.level,
            pick: options.pick,
            open: options.open.clone(),
            hover: options.hover,
        };
        return written(out, &screenshot(&assets, session.world(), &framing)?);
    }
    let sound = sound(&options, &session)?;
    window::run(session, assets, options.frames, sound)
}

/// The game's sound and what plays it, if it is to be heard and the game
/// has any.
fn sound(
    options: &Options,
    session: &Session,
) -> Result<Option<(antwika_shell::Sound, antwika_audio::Output)>, String> {
    let Some(player) = options.player() else {
        return Ok(None);
    };
    // A program is given what it is told of; a device plays at its own rate.
    let usual = antwika_shell::RATE;
    let rate = player.map_or_else(|| antwika_audio::rate(usual), |_| usual);
    let path = session.manifest().sounds.as_deref();
    let sound = antwika_shell::Sound::load(path, &FsData, session.world(), rate)?;
    let played = sound.map(|sound| -> Result<_, String> {
        let output = antwika_audio::Output::start(sound.mixer(), player);
        Ok(started(output, options.sound.is_some())?.map(|output| (sound, output)))
    });
    Ok(played.transpose()?.flatten())
}

/// What plays the sound, if it started; one that did not is an error
/// where sound was `asked` for, and else told of and done without.
fn started<T>(output: Result<T, String>, asked: bool) -> Result<Option<T>, String> {
    match output {
        Ok(output) => Ok(Some(output)),
        Err(error) if asked => Err(error),
        Err(error) => {
            eprintln!("no sound: {error}");
            Ok(None)
        }
    }
}

/// `image` written to `out`, as a PNG.
fn written(out: &str, image: &antwika_shell::Image) -> Result<(), String> {
    let texture = antwika_domain::snapshot::StateTexture {
        width: image.width,
        height: image.height,
        rgba: image.rgba.clone(),
    };
    let png = antwika_storage_fs::encode_png(&texture)?;
    std::fs::write(out, png).map_err(|error| format!("{out}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_that_does_not_start_is_an_error_only_if_asked_for() {
        assert_eq!(started(Ok(1), false), Ok(Some(1)));
        assert_eq!(started::<u8>(Err("none".into()), true), Err("none".into()));
        assert_eq!(started::<u8>(Err("none".into()), false), Ok(None));
    }
}
