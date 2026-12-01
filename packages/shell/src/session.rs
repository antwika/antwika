//! A running instance: pacing, pausing, speed, saves, replays and hot
//! swaps. No window here, so all of it is tested headless.

use antwika_composition::{Instance, rewire};
use antwika_domain::snapshot::{SnapshotHash, decode, encode, to_texture};
use antwika_domain::world::World;
use antwika_ports::compute::Compute;
use antwika_ports::plugin_host::PluginHost;
use antwika_ports::storage::Storage;
use antwika_use_cases::replay::replay;
use antwika_use_cases::tick::run_tick;
use antwika_use_cases::wiring::Schedule;
use std::time::Duration;

/// Speeds as a fraction of the composition's tick rate.
pub const SPEEDS: [(u64, u64); 9] = [
    (1, 8),
    (1, 4),
    (1, 2),
    (1, 1),
    (2, 1),
    (4, 1),
    (8, 1),
    (16, 1),
    (64, 1),
];
const NORMAL: usize = 3;
/// The most ticks one frame runs, so a slow frame cannot snowball.
const MAX_TICKS_PER_FRAME: u32 = 256;
const SNAPSHOT: &str = "snapshot.bin";
const TEXTURE: &str = "snapshot.png";

/// What the player asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Pause or resume.
    TogglePause,
    /// Run one tick, while paused.
    Step,
    /// The next speed up.
    Faster,
    /// The next speed down.
    Slower,
    /// Save a binary snapshot.
    Save,
    /// Save a state texture.
    SaveTexture,
    /// Load the binary snapshot.
    Load,
    /// Replay from the save to now and compare.
    Replay,
    /// Load the plugins again and swap them in (D-18).
    Reload,
}

/// A running instance.
pub struct Session {
    instance: Instance,
    world: World,
    schedule: Schedule,
    compute: Option<Box<dyn Compute>>,
    storage: Box<dyn Storage>,
    host: Box<dyn PluginHost>,
    saved: Option<World>,
    paused: bool,
    speed: usize,
    backlog: Duration,
}

impl Session {
    /// Starts at the instance's tick 0, running at normal speed.
    #[must_use]
    pub fn new(instance: Instance, storage: Box<dyn Storage>, host: Box<dyn PluginHost>) -> Self {
        Self {
            world: instance.world.clone(),
            schedule: instance.schedule.clone(),
            instance,
            compute: None,
            storage,
            host,
            saved: None,
            paused: false,
            speed: NORMAL,
            backlog: Duration::ZERO,
        }
    }

    /// Gives systems placed on the GPU a GPU.
    pub fn set_compute(&mut self, compute: Box<dyn Compute>) {
        self.compute = Some(compute);
    }

    /// The current state.
    #[must_use]
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The instance, as composed.
    #[must_use]
    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    /// Whether ticking is paused.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// A line for the window title.
    #[must_use]
    pub fn status(&self) -> String {
        let (num, den) = SPEEDS[self.speed];
        let speed = if den == 1 {
            format!("{num}x")
        } else {
            format!("1/{den}x")
        };
        let state = if self.paused { " · paused" } else { "" };
        format!(
            "{} · tick {} · {speed}{state}",
            self.instance.composition.name,
            self.world.tick()
        )
    }

    fn tick(&mut self) -> Result<(), String> {
        let compute = self.compute.as_deref();
        self.world = run_tick(&self.world, &self.schedule, compute)
            .map_err(|error| format!("{error:?}"))?
            .world;
        Ok(())
    }

    /// Runs `count` ticks at once.
    ///
    /// # Errors
    ///
    /// A tick that fails.
    pub fn run(&mut self, count: u64) -> Result<(), String> {
        (0..count).try_for_each(|_| self.tick())
    }

    /// Runs the ticks due after `elapsed` of real time, at most
    /// [`MAX_TICKS_PER_FRAME`]; time beyond that is dropped. Returns how
    /// many ran.
    ///
    /// # Errors
    ///
    /// A tick that fails.
    pub fn advance(&mut self, elapsed: Duration) -> Result<u32, String> {
        if self.paused {
            return Ok(0);
        }
        let (num, den) = SPEEDS[self.speed];
        let per_second = u64::from(self.instance.composition.ticks_per_second.max(1)) * num;
        let interval = Duration::from_nanos(1_000_000_000 * den / per_second);
        self.backlog += elapsed;
        let mut ran = 0;
        while self.backlog >= interval && ran < MAX_TICKS_PER_FRAME {
            self.backlog -= interval;
            self.tick()?;
            ran += 1;
        }
        if ran == MAX_TICKS_PER_FRAME {
            self.backlog = Duration::ZERO;
        }
        Ok(ran)
    }

    fn hash(world: &World) -> SnapshotHash {
        SnapshotHash::of(&encode(world))
    }

    /// Does what the player asked; returns a message to show.
    ///
    /// # Errors
    ///
    /// Something that could not be done, with the reason.
    pub fn act(&mut self, action: Action) -> Result<String, String> {
        match action {
            Action::TogglePause => {
                self.paused = !self.paused;
                Ok(if self.paused { "paused" } else { "running" }.into())
            }
            Action::Step => {
                if !self.paused {
                    return Err("pause first, then step".into());
                }
                self.tick()?;
                Ok(format!("stepped to tick {}", self.world.tick()))
            }
            Action::Faster | Action::Slower => {
                self.speed = match action {
                    Action::Faster => (self.speed + 1).min(SPEEDS.len() - 1),
                    _ => self.speed.saturating_sub(1),
                };
                Ok(self.status())
            }
            Action::Save => {
                self.storage
                    .write(SNAPSHOT, &encode(&self.world))
                    .map_err(|error| error.0)?;
                self.saved = Some(self.world.clone());
                Ok(format!("saved tick {} to {SNAPSHOT}", self.world.tick()))
            }
            Action::SaveTexture => {
                let texture =
                    to_texture(&encode(&self.world)).map_err(|error| format!("{error:?}"))?;
                let png = antwika_storage_fs::encode_png(&texture)?;
                self.storage.write(TEXTURE, &png).map_err(|error| error.0)?;
                Ok(format!("saved tick {} to {TEXTURE}", self.world.tick()))
            }
            Action::Load => {
                let bytes = self.storage.read(SNAPSHOT).map_err(|error| error.0)?;
                let world = decode(&bytes).map_err(|error| format!("{SNAPSHOT}: {error:?}"))?;
                self.schedule = rewire(&self.instance, &world, self.host.as_mut())
                    .map_err(|error| error.to_string())?;
                self.saved = Some(world.clone());
                self.world = world;
                Ok(format!("loaded tick {}", self.world.tick()))
            }
            Action::Replay => {
                let saved = self.saved.clone().ok_or("save first, then replay")?;
                let ticks = self.world.tick().saturating_sub(saved.tick());
                let (schedule, compute) = (&self.schedule, self.compute.as_deref());
                let replayed = replay(saved, vec![], ticks, schedule, compute).map_err(debug)?;
                let same = Self::hash(&replayed) == Self::hash(&self.world);
                Ok(format!("replayed {ticks} ticks: {}", agreement(same)))
            }
            Action::Reload => {
                self.schedule = rewire(&self.instance, &self.world, self.host.as_mut())
                    .map_err(|error| error.to_string())?;
                Ok(format!("reloaded plugins at tick {}", self.world.tick()))
            }
        }
    }
}

fn debug(error: impl std::fmt::Debug) -> String {
    format!("{error:?}")
}

fn agreement(same: bool) -> &'static str {
    if same {
        "same state"
    } else {
        "different state"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_whether_states_agree() {
        assert_eq!(agreement(true), "same state");
        assert_eq!(agreement(false), "different state");
        assert_eq!(debug("x"), "\"x\"");
    }
}
