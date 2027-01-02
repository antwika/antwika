//! `listen` and `sounds`: the colony's sound (D-705), played on and
//! written to a WAV file, or counted slot by slot.

use antwika_audio::{Bank, Listener, Soundscape, Told, wav};
use antwika_domain::world::World;
use antwika_use_cases::tick::{Timings, tick_timed};
use antwika_use_cases::wiring::Schedule;
use std::path::Path;
use std::time::{Duration, Instant};

/// The samples a second, and the pixels a tile the listener looks from.
const RATE: u32 = 48_000;
const ZOOM: f32 = 48.0;

/// The colony's sounds, from `games`, the folder of the games.
fn scape(games: &Path, world: &World) -> Result<Soundscape, String> {
    let data = games.join("colony/data");
    let text =
        std::fs::read_to_string(data.join("sounds.ron")).map_err(|error| error.to_string())?;
    let read =
        |path: &str| std::fs::read(data.join(path)).map_err(|error| format!("{path}: {error}"));
    let bank = Bank::load(&text, &read)?;
    match bank.misfits(world).as_slice() {
        [] => Ok(Soundscape::new(RATE, bank)),
        misfits => Err(format!(
            "sounds.ron does not fit the world:\n  {}",
            misfits.join("\n  ")
        )),
    }
}

/// `listen FILE SECONDS X Y Z [X2 Y2]`: plays SECONDS on, the listener
/// over the tile X Y of level Z, or going from it to X2 Y2 the while;
/// writes what it heard to FILE, and tells of it.
pub fn listen(
    games: &Path,
    world: &mut World,
    schedule: &Schedule,
    per_second: u64,
    args: &[&str],
) -> String {
    let number = |at: usize| args.get(at).and_then(|value| value.parse::<f32>().ok());
    let (Some(file), Some(seconds), Some(x), Some(y), Some(z)) =
        (args.first(), number(1), number(2), number(3), number(4))
    else {
        return "listen FILE SECONDS X Y Z [X2 Y2]\n".to_string();
    };
    let mut scape = match scape(games, world) {
        Ok(scape) => scape,
        Err(error) => return format!("{error}\n"),
    };
    let to = (number(5).unwrap_or(x), number(6).unwrap_or(y));
    let ticks = (seconds * per_second as f32) as u64;
    let mut samples = Vec::new();
    let mut block = vec![0.0; (RATE as usize / per_second as usize) * 2];
    let (mut looked, mut mixed) = (Duration::ZERO, Duration::ZERO);
    let mut sum = Told::default();
    let mut rooms = Vec::new();
    for tick in 0..=ticks {
        let along = tick as f32 / ticks.max(1) as f32;
        let listener = Listener {
            at: (x + (to.0 - x) * along + 0.5, y + (to.1 - y) * along + 0.5),
            level: z as i32,
            zoom: ZOOM,
        };
        let began = Instant::now();
        let told = scape.hear(world, listener);
        looked += began.elapsed();
        let began = Instant::now();
        scape.render(&mut block);
        mixed += began.elapsed();
        samples.extend_from_slice(&block);
        sum.played += told.played;
        sum.unheard += told.unheard;
        if tick % (ticks / 4).max(1) == 0 {
            rooms.push(format!(
                "  at {:?}: walls {:.1} tiles off, {:.0}% open, {} tiles in reach, {} lasting sounds\n",
                told.ear,
                told.room.free,
                told.room.open * 100.0,
                told.reached,
                told.held
            ));
        }
        tick_timed(world, schedule, None, &mut Timings::default()).expect("the colony runs");
    }
    let peak = samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if let Err(error) = std::fs::write(file, wav(&samples, RATE)) {
        return format!("{file}: {error}\n");
    }
    let each = |spent: Duration| spent.as_secs_f64() * 1e6 / (ticks + 1) as f64;
    format!(
        "heard {seconds} s to {file}: {} sounds, {} too far\n{}{}  \
         loudest {peak:.2}; a look {:.0} µs, a tick's sound mixed in {:.0} µs\n",
        sum.played,
        sum.unheard,
        rooms.concat(),
        counted(&scape, false),
        each(looked),
        each(mixed),
    )
}

/// The slots that sounded, most first; with `all`, those that never did
/// too.
fn counted(scape: &Soundscape, all: bool) -> String {
    let mut counts = scape.counts();
    counts.sort_by_key(|&(name, heard, far)| (std::cmp::Reverse(heard + far), name));
    let (sounded, silent): (Vec<_>, Vec<_>) = counts
        .into_iter()
        .partition(|&(_, heard, far)| heard + far > 0);
    let mut out: String = sounded
        .iter()
        .map(|(name, heard, far)| format!("  {name:<24} {heard:>6} heard {far:>6} too far\n"))
        .collect();
    if all {
        let names: Vec<&str> = silent.iter().map(|&(name, ..)| name).collect();
        out.push_str(&format!("never ({}): {}\n", names.len(), names.join(" ")));
    }
    out
}

/// `sounds N [X Y Z]`: plays N ticks on and counts how often each slot
/// sounded, listened to from X Y Z, or from the first tile of level 0:
/// which sounds matter, and which cues never come.
pub fn sounds(games: &Path, world: &mut World, schedule: &Schedule, args: &[&str]) -> String {
    let number = |at: usize| args.get(at).and_then(|value| value.parse::<f32>().ok());
    let Some(ticks) = args.first().and_then(|value| value.parse::<u64>().ok()) else {
        return "sounds N [X Y Z]\n".to_string();
    };
    let mut scape = match scape(games, world) {
        Ok(scape) => scape,
        Err(error) => return format!("{error}\n"),
    };
    let listener = Listener {
        at: (number(1).unwrap_or(0.0), number(2).unwrap_or(0.0)),
        level: number(3).unwrap_or(0.0) as i32,
        zoom: ZOOM,
    };
    for _ in 0..=ticks {
        scape.hear(world, listener);
        tick_timed(world, schedule, None, &mut Timings::default()).expect("the colony runs");
    }
    format!("over {ticks} ticks:\n{}", counted(&scape, true))
}
