//! The inspector (D-29): a debugging tool for states. It reads binary
//! snapshots and state textures alike.
#![forbid(unsafe_code)]

mod report;

pub use report::{diff, show};

use antwika_composition::{compose, rewire};
use antwika_host_static::StaticHost;
use antwika_storage_fs::{FsData, read_snapshot};
use antwika_use_cases::tick::run_ticks;

/// How to use the tool.
pub const USAGE: &str = "usage:
  antwika-inspector show <snapshot.bin|state.png>
  antwika-inspector diff <a> <b>
  antwika-inspector step <snapshot> --composition <file> [--ticks <n>]

`show` lists the tick, seed, hash, entities, components and systems.
`diff` lists what differs between two states, component by component.
`step` runs the composition's systems on the snapshot for --ticks ticks
(default 1) and lists what changed.";

fn host() -> StaticHost {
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

/// Runs the tool; returns what to print.
///
/// # Errors
///
/// Bad arguments or files that do not load.
pub fn run(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["show", path] => Ok(show(&read_snapshot(path)?)),
        ["diff", a, b] => Ok(diff(&read_snapshot(a)?, &read_snapshot(b)?)),
        ["step", path, rest @ ..] => step(path, rest),
        [] | ["help" | "--help" | "-h"] => Ok(format!("{USAGE}\n")),
        _ => Err(format!("unknown arguments\n\n{USAGE}")),
    }
}

fn step(path: &str, rest: &[&str]) -> Result<String, String> {
    let (mut composition, mut ticks) = (None, 1);
    for pair in rest.chunks(2) {
        match pair {
            ["--composition", value] => composition = Some(*value),
            ["--ticks", value] => {
                ticks = value
                    .parse()
                    .map_err(|_| format!("--ticks: `{value}` is not a number"))?
            }
            _ => return Err(format!("unknown arguments\n\n{USAGE}")),
        }
    }
    let composition = composition.ok_or("--composition is required")?;
    let before = read_snapshot(path)?;
    let instance = compose(composition, &FsData, &mut host()).map_err(|error| error.to_string())?;
    let schedule = rewire(&instance, &before, &mut host()).map_err(|error| error.to_string())?;
    let after =
        run_ticks(before.clone(), &schedule, None, ticks).map_err(|error| format!("{error:?}"))?;
    Ok(diff(&before, &after))
}
