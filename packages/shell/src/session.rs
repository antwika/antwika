//! A running instance: pacing, pausing, speed, saves, replays and hot
//! swaps of plugins and of the engine itself. The session talks to the
//! engine only through its C table (D-42), and holds no state of its own
//! besides a decoded copy of the world for drawing.

use crate::ahead::Change;
use antwika_abi::runtime::{Delta, Manifest, RawPlugin, RawPluginHost};
use antwika_domain::entity::Entity;
use antwika_domain::input::InputEvent;
use antwika_domain::snapshot::{SnapshotHash, decode, encode, to_texture};
use antwika_domain::world::World;
use antwika_ports::compute::Compute;
use antwika_ports::data_source::DataSource;
use antwika_ports::storage::Storage;
use antwika_runtime::distant::{Ask, Distant, Told};
use antwika_runtime::{EngineInstance, Runtime};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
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
/// How long a frame works at what is skipped, in a window (D-566).
const SKIPS_A_FRAME: Duration = Duration::from_millis(45);
const SNAPSHOT: &str = "snapshot.bin";
const TEXTURE: &str = "snapshot.png";

/// Makes a runtime: once at the start, and again for each engine reload.
pub type RuntimeLoader = Box<dyn FnMut() -> Result<Runtime, String>>;

/// What the player asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Pause or resume.
    TogglePause,
    /// Run one tick, while paused.
    Step,
    /// Go on so many minutes of play as fast as can be (D-566); again, as
    /// many more.
    Skip(u32),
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
    /// Load the engine and composition libraries again and move the state
    /// into a new engine instance (D-18).
    ReloadEngine,
}

/// A running instance.
pub struct Session {
    // The engine instance must be dropped before its runtime.
    engine: EngineInstance,
    runtime: Runtime,
    loader: RuntimeLoader,
    manifest: Manifest,
    world: World,
    host: Box<dyn RawPluginHost>,
    storage: Box<dyn Storage>,
    compute: Option<Arc<dyn Compute>>,
    saved: Option<Vec<u8>>,
    /// Input since the save, for replays (D-13).
    log: Vec<InputEvent>,
    paused: bool,
    speed: usize,
    backlog: Duration,
    /// The tick to pause at, once, if any: where a recorded scene ended
    /// (D-378).
    halt: Option<u64>,
    /// The ticks it skips from and to, while it skips (D-566).
    skip: Option<(u64, u64)>,
    /// What it watches for, and what a watch does when it fires (D-403):
    /// what is said over what, for how much longer, and how much longer
    /// the world is held still.
    watcher: crate::Watcher,
    said: Vec<Said>,
    hold: Duration,
    /// The engine's pace and load, a sample a second of real time, and
    /// what is counted toward the next (D-427).
    pace: Vec<Pace>,
    counted: (u32, Option<u64>, Duration),
    /// Whether ticks are worked out a piece at a time between frames
    /// (D-462), whether one is under way, and the real time since the
    /// last was done, which what is drawn is blended by then.
    pieces: bool,
    under_way: bool,
    shown: Duration,
    /// The real time from the tick before the last done in pieces to the
    /// last (D-466): what is drawn moves at that pace when ticks come
    /// later than their interval.
    between: Duration,
    /// The engine that runs somewhere else in place of `engine`, if one
    /// is to (D-480); `engine` is then kept for when it is gone.
    away: Option<Away>,
    /// What is shown while the engine is ahead of it (D-550); `world` is
    /// the engine's then.
    behind: Option<Behind>,
    /// What was shown some while ago, kept to be shown again (D-581).
    film: Option<Film>,
}

/// Some ticks of what is shown while the engine is ahead (D-581): the world as
/// it was at the first, what changed after it, and how many more are to be kept;
/// and whether they are being shown again.
struct Film {
    world: World,
    ticks: VecDeque<Change>,
    room: usize,
    on: bool,
}

/// The world as it is shown while the engine is ahead of it (D-550), as a
/// live broadcast is some seconds behind what it films: what changed in the
/// ticks between, one after another, and how many of them there should be.
struct Behind {
    world: World,
    ticks: VecDeque<Change>,
    wants: usize,
}

/// The engine's pace and load over a second of real time (D-427): ticks
/// and frames a second, a tick's time in milliseconds, and the systems
/// that took the most of it, each its milliseconds a tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pace {
    pub tps: f32,
    pub fps: f32,
    pub tick_ms: f32,
    pub systems: Vec<(String, f32)>,
}

/// How many samples of the pace are kept: a minute's.
pub const PACES: usize = 60;

/// How many systems a sample of the pace names, the busiest.
const PACE_SYSTEMS: usize = 6;

/// `seconds` of real time, none if it is not a time.
fn seconds_of(seconds: f32) -> Duration {
    Duration::try_from_secs_f32(seconds).unwrap_or(Duration::ZERO)
}

fn decoded(snapshot: &[u8]) -> Result<World, String> {
    decode(snapshot).map_err(|error| format!("snapshot: {error:?}"))
}

fn hash(snapshot: &[u8]) -> SnapshotHash {
    SnapshotHash::of(snapshot)
}

fn agreement(same: bool) -> &'static str {
    if same {
        "same state"
    } else {
        "different state"
    }
}

impl Session {
    /// Loads a runtime, composes the instance at `path`, and starts it at
    /// tick 0 with the plugins its manifest names, at normal speed.
    ///
    /// # Errors
    ///
    /// A runtime, composition or plugin that does not load, or wiring that
    /// fails.
    pub fn new(
        mut loader: RuntimeLoader,
        path: &str,
        data: &dyn DataSource,
        mut host: Box<dyn RawPluginHost>,
        storage: Box<dyn Storage>,
    ) -> Result<Self, String> {
        let runtime = loader()?;
        let (snapshot, manifest) = runtime.compose(path, data)?;
        let engine = start(&runtime, &snapshot, host.as_mut(), &manifest, None)?;
        Ok(Self {
            engine,
            runtime,
            loader,
            world: decoded(&snapshot)?,
            manifest,
            host,
            storage,
            compute: None,
            saved: None,
            log: Vec::new(),
            paused: false,
            speed: NORMAL,
            backlog: Duration::ZERO,
            halt: None,
            skip: None,
            watcher: crate::Watcher::default(),
            said: Vec::new(),
            hold: Duration::ZERO,
            pace: Vec::new(),
            counted: (0, None, Duration::ZERO),
            pieces: false,
            under_way: false,
            shown: Duration::ZERO,
            between: Duration::ZERO,
            away: None,
            behind: None,
            film: None,
        })
    }

    /// Gives systems placed on the GPU a GPU, now and after engine reloads.
    pub fn set_compute(&mut self, compute: Arc<dyn Compute>) {
        self.engine.set_compute(Arc::clone(&compute));
        self.compute = Some(compute);
    }

    /// The current state, as it is shown.
    #[must_use]
    pub fn world(&self) -> &World {
        let film = self.film.as_ref().filter(|film| film.on);
        let behind = self.behind.as_ref();
        let live = behind.map_or(&self.world, |behind| &behind.world);
        film.map_or(live, |film| &film.world)
    }

    /// Keeps the next `ticks` that are shown, to show them again (D-581); only
    /// while the engine is ahead of what is shown.
    pub fn film(&mut self, ticks: usize) {
        let kept = self.behind.as_ref().map(|behind| Film {
            world: behind.world.clone(),
            ticks: VecDeque::new(),
            room: ticks,
            on: false,
        });
        self.film = kept;
    }

    /// Shows what was kept again, and then goes on where it was: whether there
    /// was anything kept, all of it.
    pub fn replay(&mut self) -> bool {
        let whole = self.film.as_mut().filter(|film| film.room == 0);
        whole.map(|film| film.on = true).is_some()
    }

    /// Has the engine run `ticks` ahead of what is shown (D-550), so that
    /// whoever films it knows what comes. It gets there little by little; with
    /// none, what it is ahead is shown first, and nothing jumps.
    pub fn foresee(&mut self, ticks: usize) {
        // Nothing is ahead of a time that is skipped.
        if self.skip.is_some() {
            return;
        }
        if ticks > 0 && self.behind.is_none() {
            self.behind = Some(Behind {
                world: self.world.clone(),
                ticks: VecDeque::new(),
                wants: 0,
            });
        }
        self.behind.iter_mut().for_each(|it| it.wants = ticks);
    }

    /// The state the engine is at, if that is ahead of what is shown.
    #[must_use]
    pub fn ahead(&self) -> Option<&World> {
        let film = self.film.as_ref().is_some_and(|film| film.on);
        let behind = self.behind.as_ref().filter(|_| !film);
        behind.map(|_| &self.world)
    }

    /// The engine goes back to what is shown: what was to come is not to be,
    /// something being about to change it.
    fn rewind(&mut self) -> Result<(), String> {
        self.film = None;
        let Some(behind) = self.behind.take() else {
            return Ok(());
        };
        let snapshot = encode(&behind.world);
        self.engine.load(&snapshot)?;
        self.send_off(&snapshot);
        self.under_way = false;
        self.refresh()
    }

    /// Shows the next of the ticks the engine is ahead: whether there was one.
    fn show_next(&mut self) -> bool {
        if let Some(film) = self.film.as_mut().filter(|film| film.on) {
            match film.ticks.pop_front() {
                Some(change) => change.play(&mut film.world),
                None => self.film = None,
            }
            return true;
        }
        let next = self.behind.as_mut().and_then(|behind| {
            let change = behind.ticks.pop_front()?;
            Some((change, &mut behind.world))
        });
        let film = self.film.as_mut().filter(|film| film.room > 0);
        if let Some((film, (change, _))) = film.zip(next.as_ref()) {
            film.ticks.push_back(change.clone());
            film.room -= 1;
        }
        next.map(|(change, world)| change.play(world)).is_some()
    }

    /// How many ticks the engine is short of being as far ahead as it should.
    fn short(&self) -> usize {
        let asked = self.away.as_ref().map_or(0, |away| away.asked.len());
        self.behind.as_ref().map_or(0, |behind| {
            behind.wants.saturating_sub(behind.ticks.len() + asked)
        })
    }

    /// Lets the engine get ahead, a tick or a piece of one, or more while
    /// `spare` says there is time; and shows the `due` ticks of those it is
    /// ahead. How many were shown.
    fn play_behind(
        &mut self,
        due: u32,
        spare: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<u32, String> {
        let short = self.short();
        if let Some(away) = self.working_away() {
            let room = ASKED.saturating_sub(away.asked.len()).min(short);
            (0..room).for_each(|_| away.ask(1));
        } else if short > 0 {
            match spare {
                Some(spare) => loop {
                    self.under_way = !self.engine.slice()?;
                    if !self.under_way {
                        self.refresh()?;
                    }
                    if self.short() == 0 || !spare() {
                        break;
                    }
                },
                None => self.work(1)?,
            }
        }
        let mut done = 0;
        while done < due && self.hold.is_zero() {
            if !self.show_next() {
                break;
            }
            done = done.saturating_add(1);
            if !self.watcher.is_empty() {
                let fired = self
                    .watcher
                    .look(self.behind.as_ref().map_or(&self.world, |it| &it.world));
                self.fire(fired);
            }
        }
        let interval = self.interval();
        // What is not there yet waits, two ticks at the most.
        let waits = interval.saturating_mul(due.saturating_sub(done));
        let most = interval.saturating_mul(2);
        if !waits.is_zero() {
            self.backlog = self.backlog.saturating_add(waits).min(most);
        }
        // Caught up with, the engine is shown as it goes again.
        let caught = self
            .behind
            .as_ref()
            .is_some_and(|it| it.wants == 0 && it.ticks.is_empty());
        let asked = self.away.as_ref().is_some_and(|it| !it.asked.is_empty());
        if caught && !asked {
            self.behind = None;
            (self.shown, self.between) = (self.backlog, Duration::ZERO);
        }
        self.halted();
        Ok(done)
    }

    /// Runs the engine `count` ticks on, whole.
    fn work(&mut self, count: u64) -> Result<(), String> {
        self.engine.tick(count)?;
        self.under_way = false;
        self.refresh()
    }

    /// What the composition said.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The input kind a key sends, if the game claims it.
    #[must_use]
    pub fn input_kind(&self, key: &str) -> Option<u32> {
        self.manifest
            .inputs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, kind)| *kind)
    }

    /// Sends a key's press or release to the game, for the tick about to
    /// run, and records it for replays.
    pub fn input(&mut self, kind: u32, pressed: bool) {
        // It is of what is shown: what the engine is ahead is not to be. A
        // state of its own is one it can go back to.
        self.rewind().ok();
        let event = InputEvent {
            tick: self.next_tick(),
            kind,
            words: vec![u32::from(pressed)],
        };
        self.push(event);
    }

    /// Pauses once the world reaches `tick`, if it is given: playing on
    /// after needs only the pause toggled (D-378).
    pub fn halt_at(&mut self, tick: Option<u64>) {
        self.halt = tick;
    }

    /// Watches the world for `watches` from now on (D-403): what matches
    /// them now does not fire them.
    pub fn watch(&mut self, watches: Vec<crate::Watch>) {
        self.watcher = crate::Watcher::new(watches);
        self.watcher
            .look(self.behind.as_ref().map_or(&self.world, |it| &it.world));
    }

    /// What is said over what now, as watches had it said (D-403).
    #[must_use]
    pub fn sayings(&self) -> Vec<(Entity, String)> {
        self.said
            .iter()
            .map(|said| (said.entity, said.text.clone()))
            .collect()
    }

    /// Whether ticking is paused.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// How far real time is into the next tick, from 0 to 1, for drawing
    /// things between where they were and where they are (D-74); 1 while
    /// paused, which shows the state as it is.
    #[must_use]
    pub fn blend(&self) -> f32 {
        if self.paused {
            return 1.0;
        }
        // Worked out in pieces, a tick is done some frames after it was
        // due: what it moved is drawn moving from when it was done, not
        // from when it was due, or it would jump most of its way at once
        // (D-462).
        // And over as long as the last tick took to come, if that was
        // longer than a tick's interval (D-466): a colony too large for
        // the page to keep its pace ran every sprite to the end of its
        // step in the interval, then held them all still till the next
        // tick came, and they walked in lockstep, stop and go.
        let interval = self.interval();
        let (into, over) = match self.pieces && self.behind.is_none() {
            true => (self.shown, self.between.max(interval)),
            false => (self.backlog, interval),
        };
        (into.as_secs_f32() / over.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// Real time between two ticks at the current speed.
    fn interval(&self) -> Duration {
        let (num, den) = SPEEDS[self.speed];
        let per_second = u64::from(self.manifest.ticks_per_second.max(1)) * num;
        Duration::from_nanos(1_000_000_000 * den / per_second)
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
            self.manifest.name,
            self.world().tick()
        )
    }

    /// Brings the copy of the world up to date with what changed in the
    /// engine: the values systems wrote, and the commands of ticks that
    /// spawned or took away (D-455).
    fn refresh(&mut self) -> Result<(), String> {
        let Some(behind) = &mut self.behind else {
            return self.engine.follow(&mut self.world);
        };
        let change = Change::follow(&self.engine.changes(), &mut self.world)?;
        behind.ticks.push_back(change);
        Ok(())
    }

    /// Runs `count` ticks at once.
    ///
    /// # Errors
    ///
    /// A tick that fails.
    pub fn run(&mut self, count: u64) -> Result<(), String> {
        if self.behind.is_some() {
            for _ in 0..count {
                // As far ahead as it should be, and one to show.
                while self.short() > 0 || self.behind.as_ref().is_some_and(|it| it.ticks.is_empty())
                {
                    self.work(1)?;
                }
                self.show_next();
            }
            return Ok(());
        }
        // One under way in pieces is finished as the first of them.
        self.engine.tick(count)?;
        (self.under_way, self.shown) = (false, Duration::ZERO);
        self.between = Duration::ZERO;
        self.refresh()
    }

    /// Lets the engine run somewhere else, `there`, from when it says it
    /// is ready (D-480): until then, and again should it be gone, the one
    /// here goes on from the same state. `build` names the sources this
    /// side was built from; one built from others is not used, since the
    /// two may not have the same rules. Nor is one in a world watched
    /// ([`Self::watch`]), which is looked at after every tick.
    pub fn run_at(&mut self, there: Box<dyn Distant>, build: &str) {
        self.away = Some(Away {
            there,
            build: build.to_string(),
            ready: false,
            run: 0,
            asked: VecDeque::new(),
            cost: Duration::ZERO,
            timings: BTreeMap::new(),
            silent: Duration::ZERO,
        });
    }

    /// Whether the engine runs somewhere else now.
    #[must_use]
    pub fn runs_away(&self) -> bool {
        self.away.as_ref().is_some_and(|away| away.ready)
    }

    /// The engine somewhere else, if it runs there.
    fn working_away(&mut self) -> Option<&mut Away> {
        self.away.as_mut().filter(|away| away.ready)
    }

    /// The state shown, as snapshot bytes: the engine's, or, if that is
    /// somewhere else, the copy that follows it, with the input for ticks
    /// it has not told of yet.
    fn snapshot(&self) -> Vec<u8> {
        if !self.runs_away() && self.behind.is_none() {
            return self.engine.snapshot();
        }
        let mut world = self.world().clone();
        let now = world.tick();
        let ahead = self.log.iter().filter(|event| event.tick >= now);
        world.push_inputs(ahead.cloned());
        encode(&world)
    }

    /// The time each system took since the last call, wherever they ran.
    fn timings(&mut self) -> Vec<(String, Duration, u64)> {
        match self.working_away() {
            Some(away) => std::mem::take(&mut away.timings)
                .into_iter()
                .map(|(name, (took, runs))| (name, took, runs))
                .collect(),
            None => self.engine.timings(),
        }
    }

    /// The tick after those done and asked for.
    fn next_tick(&self) -> u64 {
        let asked = self.away.iter().flat_map(|away| &away.asked);
        let asked = asked.map(|&ticks| u64::from(ticks)).sum::<u64>();
        self.world.tick().saturating_add(asked)
    }

    /// Queues an input event with the engine, wherever it runs, and
    /// records it.
    fn push(&mut self, event: InputEvent) {
        match self.working_away() {
            Some(away) => away.there.send(Ask::Input(event.clone()).encode()),
            None => self.engine.push_input(&event),
        }
        self.log.push(event);
    }

    /// Has the engine somewhere else, if it runs there, go on from
    /// `snapshot`; what it still tells of before is not listened to.
    fn send_off(&mut self, snapshot: &[u8]) {
        let plugins = self.manifest.plugins.clone();
        if let Some(away) = self.working_away() {
            away.run = away.run.wrapping_add(1);
            away.asked.clear();
            away.there.send(
                Ask::Load {
                    run: away.run,
                    plugins,
                    snapshot: snapshot.to_vec(),
                }
                .encode(),
            );
        }
    }

    /// Listens to the engine somewhere else, if there is one, and brings
    /// the world up to date with what it told: how many ticks came. Gone,
    /// or failing, it is left, and the engine here goes on (D-480); and
    /// so it is once it was silent for too long, `elapsed` since it was
    /// last listened to.
    fn hear(&mut self, elapsed: Duration) -> Result<u32, String> {
        let mut came: u32 = 0;
        if let Some(away) = &mut self.away {
            away.silent = match away.asked.is_empty() {
                true => Duration::ZERO,
                false => away.silent.saturating_add(elapsed.min(SILENT_A_FRAME)),
            };
        }
        while let Some(away) = &mut self.away {
            let told = match away.there.told() {
                Ok(None) if away.silent < SILENT => break,
                Ok(None) => Err("nothing comes from it".into()),
                Ok(Some(told)) => Told::decode(&told),
                Err(gone) => Err(gone),
            };
            match told.and_then(|told| self.heard(told)) {
                Ok(ticks) => came = came.saturating_add(ticks),
                Err(reason) => {
                    self.come_back()?;
                    return Err(format!("the engine elsewhere is left: {reason}"));
                }
            }
        }
        Ok(came)
    }

    /// Takes in what the engine somewhere else `told`: how many ticks.
    fn heard(&mut self, told: Told) -> Result<u32, String> {
        let away = self.away.as_mut().ok_or("it was left")?;
        match told {
            Told::Ready { build } => {
                if build != away.build {
                    return Err("it was built from other sources".into());
                }
                if !self.watcher.is_empty() {
                    self.away = None;
                    return Ok(0);
                }
                // The state as it is here, a tick under way let go: it is
                // begun again there.
                let snapshot = self.engine.snapshot();
                away.ready = true;
                self.under_way = false;
                self.pieces = true;
                self.send_off(&snapshot);
                Ok(0)
            }
            // Of what it did before a load.
            Told::Ticked { run, .. } | Told::Failed { run, .. } if run != away.run => Ok(0),
            Told::Failed { reason, .. } => Err(reason),
            Told::Ticked {
                ticks,
                took,
                timings,
                delta,
                ..
            } => {
                away.asked.pop_front();
                away.cost = took / ticks.max(1);
                away.silent = Duration::ZERO;
                for (name, took, runs) in timings {
                    let sum = away.timings.entry(name).or_default();
                    sum.0 = sum.0.saturating_add(took);
                    sum.1 = sum.1.saturating_add(runs);
                }
                if let Some(behind) = &mut self.behind {
                    let change = Change::follow(&delta, &mut self.world)?;
                    behind.ticks.push_back(change);
                    return Ok(0);
                }
                Delta::follow(&delta, &mut self.world)?;
                // Drawn moving over the time it took to come, as one
                // worked out in pieces is; of several at once only the
                // last shows.
                self.between = match ticks {
                    1 => self.shown.min(self.interval().saturating_mul(4)),
                    _ => Duration::ZERO,
                };
                self.shown = Duration::ZERO;
                Ok(ticks)
            }
        }
    }

    /// Goes on with the engine here, from the state as it is shown.
    fn come_back(&mut self) -> Result<(), String> {
        if self.runs_away() {
            let snapshot = self.snapshot();
            self.behind = None;
            self.engine.load(&snapshot)?;
            self.refresh()?;
        }
        self.away = None;
        Ok(())
    }

    /// The engine's pace and load, a sample a second, the newest last
    /// (D-427).
    #[must_use]
    pub fn pace(&self) -> &[Pace] {
        &self.pace
    }

    /// Counts a frame `elapsed` after the last, and, a second on, takes
    /// a sample of the pace (D-427).
    fn pace_frame(&mut self, elapsed: Duration) {
        let now = self.world.tick();
        let (frames, from, time) = &mut self.counted;
        let Some(from) = *from else {
            self.counted = (0, Some(now), Duration::ZERO);
            self.timings();
            return;
        };
        *frames = frames.saturating_add(1);
        *time = time.saturating_add(elapsed);
        if *time < Duration::from_secs(1) {
            return;
        }
        let seconds = time.as_secs_f32();
        let ticks = now.saturating_sub(from);
        let fps = *frames as f32 / seconds;
        self.counted = (0, Some(now), Duration::ZERO);
        // The tick's steps, in brackets, hold the systems' runs: the tick
        // is their time, and the systems are named apart.
        let (steps, mut spent): (Vec<_>, Vec<_>) = self
            .timings()
            .into_iter()
            .partition(|(name, ..)| name.starts_with('('));
        let per_tick = |took: Duration| took.as_secs_f32() * 1000.0 / ticks.max(1) as f32;
        let tick_ms = per_tick(steps.iter().map(|(_, took, _)| *took).sum());
        spent.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        self.pace.push(Pace {
            tps: ticks as f32 / seconds,
            fps,
            tick_ms,
            systems: spent
                .into_iter()
                .take(PACE_SYSTEMS)
                .map(|(name, took, _)| (name, per_tick(took)))
                .collect(),
        });
        let over = self.pace.len().saturating_sub(PACES);
        self.pace.drain(..over);
    }

    /// Runs the ticks due after `elapsed` of real time, at most
    /// [`MAX_TICKS_PER_FRAME`]; time beyond that is dropped. Returns how
    /// many ran.
    ///
    /// # Errors
    ///
    /// A tick that fails.
    pub fn advance(&mut self, elapsed: Duration) -> Result<u32, String> {
        let due = self.advance_ticks(elapsed, None);
        self.pace_frame(elapsed);
        due
    }

    /// [`Self::advance`] for a host that draws on the thread it ticks
    /// on, a page in a browser (D-462): a tick due is worked out a piece
    /// at a time, a system's run each, for as long as `spare` says the
    /// frame has time to spare, and the rest of it in the frames after,
    /// so that no frame waits for a whole tick; a piece at least each
    /// frame, whatever `spare` says. What is drawn moves from when each
    /// tick is done. One still under way when the next is due, the next
    /// waits, and the game runs the slower for it, not in jerks. More
    /// than one due at once and none under way, as at a faster speed or
    /// after a stall, they are run whole, one after another while `spare`
    /// says there is time, one at least, and the rest forgotten.
    /// Returns how many were done.
    ///
    /// # Errors
    ///
    /// A tick that fails.
    pub fn advance_within(
        &mut self,
        elapsed: Duration,
        spare: &mut dyn FnMut() -> bool,
    ) -> Result<u32, String> {
        self.pieces = true;
        let due = self.advance_ticks(elapsed, Some(spare));
        self.pace_frame(elapsed);
        due
    }

    /// The time from one tick to the next at the speed it runs at: what
    /// a host shares a tick's work over (D-462).
    #[must_use]
    pub fn tick_interval(&self) -> Duration {
        self.interval()
    }

    /// Of `due` ticks, run whole one after another, as many as `spare`
    /// says the frame has time for, one at least if any is due; the time
    /// of the rest is forgotten. How many were run.
    fn whole_while(&mut self, due: u32, spare: &mut dyn FnMut() -> bool) -> Result<u32, String> {
        let mut done = 0;
        while done < due {
            self.run(1)?;
            done = done.saturating_add(1);
            if !spare() {
                self.backlog = Duration::ZERO;
                break;
            }
        }
        Ok(done)
    }

    /// Whether a tick is under way, worked out in pieces and not yet
    /// done (D-462).
    #[must_use]
    pub fn tick_under_way(&self) -> bool {
        self.under_way
    }

    /// The tick under way worked out a piece at a time, one at least and
    /// more while `spare` says there is time: whether it was done.
    fn piece_by_piece(&mut self, spare: &mut dyn FnMut() -> bool) -> Result<bool, String> {
        self.under_way = !self.engine.slice()?;
        while self.under_way && spare() {
            self.under_way = !self.engine.slice()?;
        }
        if self.under_way {
            return Ok(false);
        }
        // How long it took to come, since the one before: no more than
        // four intervals, a stall being no pace.
        self.between = self.shown.min(self.interval().saturating_mul(4));
        self.shown = Duration::ZERO;
        self.refresh().map(|()| true)
    }

    /// [`Self::advance`], but for the pace; a tick in pieces while
    /// `spare`, if given, says the frame has time for more.
    fn advance_ticks(
        &mut self,
        elapsed: Duration,
        spare: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<u32, String> {
        // What watches had said fades with real time, held or paused;
        // what lasts, not while its entity matches the watch still.
        for said in &mut self.said {
            let lasts = said
                .lasting
                .is_some_and(|watch| self.watcher.matches(watch, said.entity));
            if !lasts {
                said.left = said.left.saturating_sub(elapsed);
            }
        }
        self.said.retain(|said| !said.left.is_zero());
        if !self.paused && self.hold.is_zero() {
            self.shown = self.shown.saturating_add(elapsed);
        }
        let came = self.hear(elapsed)?;
        if self.paused {
            return Ok(came);
        }
        if let Some((_, until)) = self.skip {
            return self.skips(until, came, spare);
        }
        // A watch's hold, the world still while it lasts (D-403).
        if !self.hold.is_zero() {
            self.hold = self.hold.saturating_sub(elapsed);
            self.backlog = Duration::ZERO;
            return Ok(0);
        }
        let interval = self.interval();
        self.backlog += elapsed;
        let mut due = 0;
        while self.backlog >= interval && due < MAX_TICKS_PER_FRAME {
            self.backlog -= interval;
            due += 1;
        }
        if due == MAX_TICKS_PER_FRAME {
            self.backlog = Duration::ZERO;
        }
        if let Some(halt) = self.halt {
            let now = self.behind.as_ref().map(|it| it.world.tick());
            let left = halt.saturating_sub(now.unwrap_or_else(|| self.next_tick()));
            due = due.min(u32::try_from(left).unwrap_or(u32::MAX));
        }
        if self.behind.is_some() {
            return self.play_behind(due, spare);
        }
        if let Some(away) = self.working_away() {
            // What it has no room for waits, two ticks at the most, as
            // below.
            let waits = away.ask_for(due);
            let waits = interval.saturating_mul(waits);
            let most = interval.saturating_mul(2);
            self.backlog = self.backlog.saturating_add(waits).min(most);
            self.halted();
            return Ok(came);
        }
        // In pieces: the one under way, whatever else is due by now, or
        // the one due; several due and none under way are run whole, and
        // so is every tick at a speed where one comes each frame or two:
        // there is no frame to spread it over, and in pieces the game
        // would run the slower for being asked to run faster.
        let slow = interval >= elapsed.saturating_mul(2);
        let spread = self.watcher.is_empty() && slow && spare.is_some();
        if spread {
            // One is begun at a time, and none while another is under way:
            // the rest wait, two at the most (D-479). Before, one due while
            // another was under way was forgotten, and a page with half its
            // time to spare ran at thirteen ticks a second for fifteen.
            let begun = due.min(u32::from(!self.under_way));
            let waits = interval.saturating_mul(due.saturating_sub(begun));
            let most = interval.saturating_mul(2);
            self.backlog = self.backlog.saturating_add(waits).min(most);
            due = begun;
        }
        let pieces = spread && (self.under_way || due == 1);
        if self.watcher.is_empty() {
            // One under way, run whole, is the first.
            let whole = due.saturating_add(u32::from(self.under_way));
            due = match spare {
                Some(spare) if pieces => u32::from(self.piece_by_piece(spare)?),
                // As many of them as the frame has time for, one at
                // least, and the rest forgotten (D-462): a page asked for
                // more ticks than it can work out ran 256 in a frame, and
                // its frames took seconds.
                Some(spare) => self.whole_while(whole, spare)?,
                None => {
                    self.run(u64::from(whole))?;
                    whole
                }
            };
        } else {
            // Watched, a tick at a time, each looked at, and no more ticks
            // once one holds the world still.
            let wanted = due;
            due = 0;
            while due < wanted && self.hold.is_zero() {
                self.run(1)?;
                due += 1;
                let fired = self.watcher.look(&self.world);
                self.fire(fired);
            }
            if !self.hold.is_zero() {
                self.backlog = Duration::ZERO;
            }
        }
        self.halted();
        Ok(due)
    }

    /// How far it has skipped, of all it is to, and how many seconds of play are
    /// left of it, while it skips (D-566).
    #[must_use]
    pub fn skipping(&self) -> Option<(f32, u64)> {
        let (from, until) = self.skip?;
        let now = self.world().tick().clamp(from, until);
        let share = (now - from) as f32 / (until - from).max(1) as f32;
        let clock = u64::from(self.manifest.ticks_per_second.max(1));
        Some((share, (until - now) / clock))
    }

    /// Runs on toward the tick `until`, as much of it as a frame has time for;
    /// `came` those that came from an engine elsewhere. How many were done.
    fn skips(
        &mut self,
        until: u64,
        came: u32,
        spare: Option<&mut dyn FnMut() -> bool>,
    ) -> Result<u32, String> {
        self.backlog = Duration::ZERO;
        let left = until.saturating_sub(self.next_tick());
        let left = u32::try_from(left).unwrap_or(u32::MAX);
        let due = left.min(MAX_TICKS_PER_FRAME);
        let done = if let Some(away) = self.working_away() {
            away.ask_for(due);
            came
        } else {
            match spare {
                Some(spare) => self.whole_while(due, spare)?,
                None => {
                    let began = std::time::Instant::now();
                    self.whole_while(due, &mut || began.elapsed() < SKIPS_A_FRAME)?
                }
            }
        };
        if self.world().tick() >= until {
            self.skip = None;
        }
        self.halted();
        Ok(done)
    }

    /// Pauses at the tick it was to, if it is there.
    fn halted(&mut self) {
        if self.halt.is_some_and(|halt| self.world().tick() >= halt) {
            (self.paused, self.halt, self.backlog) = (true, None, Duration::ZERO);
        }
    }

    /// Does what watches that `fired` do (D-403).
    fn fire(&mut self, fired: Vec<crate::Fired>) {
        for crate::Fired {
            watch,
            entity,
            then,
        } in fired
        {
            for effect in then {
                match effect {
                    crate::Effect::Say {
                        text,
                        seconds,
                        lasting,
                    } => {
                        self.said.push(Said {
                            entity,
                            text,
                            left: seconds_of(seconds),
                            lasting: lasting.then_some(watch),
                        });
                    }
                    crate::Effect::Pause { seconds } => {
                        self.hold = self.hold.max(seconds_of(seconds));
                    }
                }
            }
        }
    }

    /// Does what the player asked; returns a message to show.
    ///
    /// # Errors
    ///
    /// Something that could not be done, with the reason.
    pub fn act(&mut self, action: Action) -> Result<String, String> {
        match action {
            // Which stops a skip, wherever it has got to.
            Action::TogglePause if self.skip.take().is_some() => Ok("stopped skipping".into()),
            Action::Skip(minutes) => {
                // From what is shown: what the engine was ahead is worked out
                // again.
                self.rewind()?;
                let now = self.world().tick();
                let clock = u64::from(self.manifest.ticks_per_second.max(1));
                let (from, until) = self.skip.unwrap_or((now, now));
                let until = until.saturating_add(u64::from(minutes) * 60 * clock);
                (self.skip, self.paused) = (Some((from, until)), false);
                self.hold = Duration::ZERO;
                Ok(format!("skipping {} minutes", (until - now) / clock / 60))
            }
            Action::TogglePause => {
                self.paused = !self.paused;
                Ok(if self.paused { "paused" } else { "running" }.into())
            }
            Action::Step => {
                if !self.paused {
                    return Err("pause first, then step".into());
                }
                if self.show_next() {
                    return Ok(format!("stepped to tick {}", self.world().tick()));
                }
                if let Some(away) = self.working_away() {
                    away.ask(1);
                    return Ok("stepping".into());
                }
                self.run(1)?;
                Ok(format!("stepped to tick {}", self.world().tick()))
            }
            Action::Faster | Action::Slower => {
                self.speed = match action {
                    Action::Faster => (self.speed + 1).min(SPEEDS.len() - 1),
                    _ => self.speed.saturating_sub(1),
                };
                Ok(self.status())
            }
            Action::Save => {
                let snapshot = self.snapshot();
                self.storage
                    .write(SNAPSHOT, &snapshot)
                    .map_err(|error| error.0)?;
                self.saved = Some(snapshot);
                self.log.clear();
                Ok(format!("saved tick {} to {SNAPSHOT}", self.world().tick()))
            }
            Action::SaveTexture => {
                let texture = to_texture(&self.snapshot()).map_err(|error| format!("{error:?}"))?;
                let png = antwika_storage_fs::encode_png(&texture)?;
                self.storage.write(TEXTURE, &png).map_err(|error| error.0)?;
                Ok(format!("saved tick {} to {TEXTURE}", self.world().tick()))
            }
            Action::Load => {
                let snapshot = self.storage.read(SNAPSHOT).map_err(|error| error.0)?;
                self.engine
                    .load(&snapshot)
                    .map_err(|error| format!("{SNAPSHOT}: {error}"))?;
                (self.behind, self.skip) = (None, None);
                self.send_off(&snapshot);
                self.saved = Some(snapshot);
                self.log.clear();
                self.under_way = false;
                self.refresh()?;
                Ok(format!("loaded tick {}", self.world.tick()))
            }
            Action::Replay => {
                let saved = self.saved.clone().ok_or("save first, then replay")?;
                let ticks = self.world().tick().saturating_sub(decoded(&saved)?.tick());
                let compute = self.compute.as_ref();
                let mut replayed = start(
                    &self.runtime,
                    &saved,
                    self.host.as_mut(),
                    &self.manifest,
                    compute,
                )?;
                self.log.iter().for_each(|event| replayed.push_input(event));
                replayed.tick(ticks)?;
                let same = hash(&replayed.snapshot()) == hash(&self.snapshot());
                Ok(format!("replayed {ticks} ticks: {}", agreement(same)))
            }
            Action::Reload | Action::ReloadEngine if self.working_away().is_some() => {
                Err("the engine runs elsewhere: nothing to load again".into())
            }
            Action::Reload => {
                self.rewind()?;
                self.engine
                    .replace_plugins(raw_plugins(self.host.as_mut(), &self.manifest)?)?;
                Ok(format!("reloaded plugins at tick {}", self.world.tick()))
            }
            Action::ReloadEngine => {
                self.rewind()?;
                let runtime = (self.loader)()?;
                let snapshot = self.engine.snapshot();
                let compute = self.compute.as_ref();
                let engine = start(
                    &runtime,
                    &snapshot,
                    self.host.as_mut(),
                    &self.manifest,
                    compute,
                )?;
                self.engine = engine;
                self.under_way = false;
                self.runtime = runtime;
                Ok(format!("reloaded the engine at tick {}", self.world.tick()))
            }
        }
    }
}

fn raw_plugins(
    host: &mut dyn RawPluginHost,
    manifest: &Manifest,
) -> Result<Vec<RawPlugin>, String> {
    manifest
        .plugins
        .iter()
        .map(|name| host.raw(name).map_err(|error| format!("plugin: {error:?}")))
        .collect()
}

/// A new engine instance at `snapshot`, with the manifest's plugins wired
/// and the GPU lent, if any.
fn start(
    runtime: &Runtime,
    snapshot: &[u8],
    host: &mut dyn RawPluginHost,
    manifest: &Manifest,
    compute: Option<&Arc<dyn Compute>>,
) -> Result<EngineInstance, String> {
    let mut engine = runtime.engine(snapshot)?;
    engine.replace_plugins(raw_plugins(host, manifest)?)?;
    if let Some(compute) = compute {
        engine.set_compute(Arc::clone(compute));
    }
    Ok(engine)
}

/// An engine somewhere else (D-480).
struct Away {
    there: Box<dyn Distant>,
    build: String,
    /// Whether it runs in place of the one here.
    ready: bool,
    /// Which state it was last sent off from.
    run: u32,
    /// The ticks asked of it and not yet told of, message by message.
    asked: VecDeque<u32>,
    /// What a tick took it last.
    cost: Duration,
    /// What its systems took since last asked, and in how many runs.
    timings: BTreeMap<String, (Duration, u64)>,
    /// How long it has had something to tell and told nothing.
    silent: Duration,
}

/// How many messages asking for ticks may wait at an engine somewhere
/// else: one it works on, and one that it need not wait for.
const ASKED: usize = 2;

/// How long it may work on the ticks of one message, about: as long as a
/// few frames, so that at a fast speed the picture still moves and a pause
/// is soon heeded.
const AT_ONCE: Duration = Duration::from_millis(40);

/// How long it may tell nothing of ticks asked for before it is taken for
/// gone, and the most a frame counts toward that, since a page not looked
/// at has no frames for as long as that lasts.
const SILENT: Duration = Duration::from_secs(10);
const SILENT_A_FRAME: Duration = Duration::from_millis(250);

impl Away {
    /// Asks for `ticks` more.
    fn ask(&mut self, ticks: u32) {
        self.there.send(Ask::Ticks(ticks).encode());
        self.asked.push_back(ticks);
    }

    /// Asks for the `due` ticks, or as many as it has room for: how many
    /// it has not.
    fn ask_for(&mut self, due: u32) -> u32 {
        if due == 0 || self.asked.len() >= ASKED {
            return due;
        }
        // One at a time until it is known what one takes.
        let most = AT_ONCE.as_nanos().checked_div(self.cost.as_nanos());
        let most = most.map_or(1, |most| u32::try_from(most).unwrap_or(u32::MAX).max(1));
        let ticks = due.min(most);
        self.ask(ticks);
        due.saturating_sub(ticks)
    }
}

/// What a watch has said over an entity (D-403), for how much longer, and
/// the watch it lasts while the entity matches, if it does.
struct Said {
    entity: Entity,
    text: String,
    left: Duration,
    lasting: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_whether_states_agree() {
        assert_eq!(agreement(true), "same state");
        assert_eq!(agreement(false), "different state");
    }
}
