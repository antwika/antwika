//! The headless app (D-29): runs a composition without a window.
#![forbid(unsafe_code)]

mod options;
mod plugins;

pub use options::{Command, Options};
pub use plugins::host;

use antwika_composition::{Instance, compose};
use antwika_compute_wgpu::WgpuCompute;
use antwika_domain::input::{decode_log, encode_log};
use antwika_domain::snapshot::{SnapshotHash, encode, to_texture};
use antwika_domain::system_config::Placement;
use antwika_domain::system_config::Threads;
use antwika_domain::world::World;
use antwika_host_static::StaticHost;
use antwika_ports::compute::Compute;
use antwika_storage_fs::{FsData, encode_png};
use antwika_use_cases::tick::run_ticks;
use antwika_use_cases::wiring::Schedule;
use std::fmt;
use std::io::Write;

/// How to use the app.
pub const USAGE: &str = "usage:
  antwika-cli run    --composition <file> [--ticks <n>] [--threads <n>] [--gpu]
                     [--snapshot <in.bin|in.png>] [--inputs <log>]
                     [--save <out.bin>] [--texture <out.png>]
  antwika-cli check  --composition <file> [--ticks <n>]
  antwika-cli parity --composition <file> [--ticks <n>]

`run` prints the tick and snapshot hash it ends at. With --snapshot it
starts from a saved state instead of tick 0, and with --inputs it feeds
a recorded input log: that is a replay. `check` runs the same ticks with
one thread, with many small chunks, and with the systems in reverse
order, and fails unless all three hashes are equal. `parity` runs the
same ticks with every system on the CPU and with every system that has
a GPU kernel on the GPU, and fails unless the hashes are equal. --gpu
opens a GPU for systems the composition places on it.";

/// Why the app stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError(pub String);

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn err(error: impl fmt::Display) -> CliError {
    CliError(error.to_string())
}

/// Runs the app with `args`, writing results to `out`.
///
/// # Errors
///
/// Bad arguments, or a composition, file or tick that fails.
pub fn run(args: &[String], out: &mut dyn Write) -> Result<(), CliError> {
    run_with(&mut host(), args, out)
}

/// As [`run`], with the plugins of `plugins` in place of the built-in
/// ones.
///
/// # Errors
///
/// Bad arguments, or a composition, file or tick that fails.
pub fn run_with(
    plugins: &mut StaticHost,
    args: &[String],
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let options = Options::parse(args)?;
    match options.command {
        Command::Help => writeln!(out, "{USAGE}").map_err(err),
        Command::Run => run_command(&instance(&options, plugins)?, &options, out),
        Command::Check => check_command(&instance(&options, plugins)?, &options, out),
        Command::Parity => parity_command(&instance(&options, plugins)?, &options, out),
    }
}

fn instance(options: &Options, plugins: &mut StaticHost) -> Result<Instance, CliError> {
    let path = options
        .composition
        .as_deref()
        .ok_or_else(|| CliError("--composition is required".into()))?;
    compose(path, &FsData, plugins).map_err(err)
}

fn hash(world: &World) -> SnapshotHash {
    SnapshotHash::of(&encode(world))
}

fn run_command(
    instance: &Instance,
    options: &Options,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let mut schedule = instance.schedule.clone();
    if let Some(threads) = options.threads {
        schedule = schedule.threaded(Threads::Count(threads));
    }
    let mut world = match &options.snapshot {
        None => instance.world.clone(),
        Some(path) => load(path)?,
    };
    if let Some(path) = &options.inputs {
        let bytes = std::fs::read(path).map_err(|error| CliError(format!("{path}: {error}")))?;
        world.push_inputs(
            decode_log(&bytes).map_err(|error| CliError(format!("{path}: {error:?}")))?,
        );
    }
    let compute = if options.gpu {
        Some(WgpuCompute::new().map_err(|error| CliError(error.0))?)
    } else {
        None
    };
    let compute = compute.as_ref().map(|compute| compute as &dyn Compute);
    let world = ticks(world, &schedule, compute, options.ticks)?;
    if let Some(path) = &options.save {
        write(path, &encode(&world))?;
    }
    if let Some(path) = &options.texture {
        let texture =
            to_texture(&encode(&world)).map_err(|error| CliError(format!("{error:?}")))?;
        write(path, &encode_png(&texture).map_err(err)?)?;
    }
    writeln!(out, "tick {} hash {}", world.tick(), hash(&world)).map_err(err)
}

fn check_command(
    instance: &Instance,
    options: &Options,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let schedules = [
        (
            "one thread",
            instance.schedule.clone().threaded(Threads::Count(1)),
        ),
        (
            "many chunks",
            instance
                .schedule
                .clone()
                .threaded(Threads::Count(8))
                .with_min_chunk(16),
        ),
        (
            "reversed",
            instance
                .schedule
                .clone()
                .reversed()
                .threaded(Threads::Count(3)),
        ),
    ];
    let mut hashes = Vec::new();
    for (name, schedule) in &schedules {
        let world = ticks(instance.world.clone(), schedule, None, options.ticks)?;
        writeln!(out, "{name}: {}", hash(&world)).map_err(err)?;
        hashes.push(hash(&world));
    }
    all_equal(&hashes)?;
    writeln!(out, "deterministic after {} ticks", options.ticks).map_err(err)
}

fn parity_command(
    instance: &Instance,
    options: &Options,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let compute = WgpuCompute::new().map_err(|error| CliError(error.0))?;
    writeln!(out, "GPU: {}", compute.adapter()).map_err(err)?;
    let mut hashes = Vec::new();
    for (name, placement) in [("cpu", Placement::Cpu), ("gpu", Placement::Gpu)] {
        let schedule = instance.schedule.clone().placed(placement);
        let world = ticks(
            instance.world.clone(),
            &schedule,
            Some(&compute),
            options.ticks,
        )?;
        writeln!(out, "{name}: {}", hash(&world)).map_err(err)?;
        hashes.push(hash(&world));
    }
    all_equal(&hashes)?;
    writeln!(out, "CPU and GPU agree after {} ticks", options.ticks).map_err(err)
}

fn ticks(
    world: World,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
    count: u64,
) -> Result<World, CliError> {
    run_ticks(world, schedule, compute, count).map_err(|error| CliError(format!("{error:?}")))
}

fn all_equal(hashes: &[SnapshotHash]) -> Result<(), CliError> {
    if hashes.windows(2).any(|pair| pair[0] != pair[1]) {
        return Err(CliError("the runs reached different states".into()));
    }
    Ok(())
}

/// Reads a snapshot: a state texture when the name ends in `.png`, the
/// binary format otherwise.
///
/// # Errors
///
/// A file that cannot be read or is not a snapshot.
pub fn load(path: &str) -> Result<World, CliError> {
    antwika_storage_fs::read_snapshot(path).map_err(CliError)
}

/// Writes an input log, for tests and tools that record input.
///
/// # Errors
///
/// The file could not be written.
pub fn save_inputs(
    path: &str,
    events: &[antwika_domain::input::InputEvent],
) -> Result<(), CliError> {
    write(path, &encode_log(events))
}

fn write(path: &str, bytes: &[u8]) -> Result<(), CliError> {
    std::fs::write(path, bytes).map_err(|error| CliError(format!("{path}: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_hashes_fail_the_check() {
        let (a, b) = (SnapshotHash([0; 32]), SnapshotHash([1; 32]));
        assert!(all_equal(&[a, a]).is_ok());
        assert_eq!(
            all_equal(&[a, b]),
            Err(CliError("the runs reached different states".into()))
        );
    }
}
