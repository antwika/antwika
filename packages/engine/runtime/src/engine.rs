//! One running instance.

use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_abi::runtime::{Delta, write_ticks};
use antwika_domain::command::Command;
use antwika_domain::input::InputEvent;
use antwika_domain::schema::SchemaHash;
use antwika_domain::snapshot::{ByteWriter, decode, encode};
use antwika_domain::world::ApplyReport;
use antwika_domain::world::World;
use antwika_ports::compute::Compute;
use antwika_ports::system::System;
use antwika_use_cases::tick::{Slices, Timings, tick_applied, tick_recorded};
use antwika_use_cases::wiring::{Schedule, wire};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// A world, the systems it may use, and how they are wired.
pub struct Engine {
    /// Shared with a tick worked out in pieces, which reads it as it was
    /// when it began (D-462); its own alone the rest of the time, and
    /// changed in place.
    world: Arc<World>,
    systems: Vec<Arc<dyn System>>,
    schedule: Option<Arc<Schedule>>,
    /// What changed since the last [`Engine::delta`].
    changed: Changed,
    /// The last delta's bytes: their room is used for the next (D-455).
    sent: Vec<u8>,
    compute: Option<Arc<dyn Compute>>,
    /// The time each system and step took since [`Engine::timings`]
    /// was last asked (D-427).
    timings: Arc<Mutex<Timings>>,
    /// The tick being worked out a piece at a time, if one is (D-462).
    slices: Option<Slices>,
}

impl Engine {
    /// An instance at a snapshot's state, without systems.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot.
    pub fn new(snapshot: &[u8]) -> Result<Self, String> {
        let world = decode(snapshot).map_err(|error| format!("snapshot: {error:?}"))?;
        Ok(Self {
            world: Arc::new(world),
            systems: Vec::new(),
            schedule: None,
            compute: None,
            changed: Changed::Everything,
            sent: Vec::new(),
            timings: Arc::default(),
            slices: None,
        })
    }

    /// Adds a plugin's systems, refusing it when its ABI version or
    /// schemas differ (D-34). Wire again afterwards.
    ///
    /// # Errors
    ///
    /// The plugin's refusal.
    ///
    /// # Safety
    ///
    /// The descriptor must stay valid until the systems are cleared.
    pub unsafe fn add_plugin(&mut self, descriptor: &PluginDescriptor) -> Result<(), String> {
        let hashes: BTreeMap<String, SchemaHash> = self
            .world
            .schemas()
            .iter()
            .map(|schema| (schema.name.clone(), schema.hash()))
            .collect();
        // SAFETY: the caller keeps the descriptor valid.
        let plugin = unsafe { load_descriptor(descriptor, &hashes, None) }
            .map_err(|error| format!("plugin: {error:?}"))?;
        self.systems.extend(plugin.systems);
        (self.schedule, self.slices) = (None, None);
        Ok(())
    }

    /// Removes every system.
    pub fn clear_plugins(&mut self) {
        self.systems.clear();
        (self.schedule, self.slices) = (None, None);
    }

    /// Wires the systems the state configures.
    ///
    /// # Errors
    ///
    /// A broken wiring rule.
    pub fn wire(&mut self) -> Result<(), String> {
        let schedule =
            wire(&self.world, &self.systems).map_err(|error| format!("wiring: {error:?}"))?;
        (self.schedule, self.slices) = (Some(Arc::new(schedule)), None);
        Ok(())
    }

    /// Gives systems placed on the GPU a GPU.
    pub fn set_compute(&mut self, compute: Box<dyn Compute>) {
        (self.compute, self.slices) = (Some(Arc::from(compute)), None);
    }

    /// Runs `count` ticks. One being worked out in pieces is finished
    /// first, and is one of them.
    ///
    /// # Errors
    ///
    /// Not wired, or a tick that fails; the state stays at the last
    /// good tick.
    pub fn tick(&mut self, count: u64) -> Result<(), String> {
        let schedule = self.schedule.clone().ok_or("wire the systems first")?;
        let mut left = count;
        while self.slices.is_some() && left > 0 {
            left = left.saturating_sub(u64::from(self.slice()?));
        }
        for _ in 0..left {
            let mut commands = Vec::new();
            let mut timings = self.timings.lock().map_err(|_| "tick: timings lost")?;
            let report = tick_recorded(
                Arc::make_mut(&mut self.world),
                &schedule,
                self.compute.as_deref(),
                &mut timings,
                &mut commands,
            )
            .map_err(failed)?;
            drop(timings);
            self.ticked(&schedule, commands, report);
        }
        Ok(())
    }

    /// Works out a piece of the next tick, one system's run, from the
    /// state as it is, which stays so until the last piece (D-462).
    /// Whether that was the last, and the tick is done: the state is the
    /// next tick's. A host that draws on the thread it ticks on calls it
    /// a few times a frame, where [`Engine::tick`] held a frame up for
    /// the whole tick.
    ///
    /// # Errors
    ///
    /// Not wired, or a tick that fails; the state stays at the last good
    /// tick, and the next call begins the tick again.
    pub fn slice(&mut self) -> Result<bool, String> {
        let schedule = self.schedule.clone().ok_or("wire the systems first")?;
        let slices = self.slices.get_or_insert_with(|| {
            Slices::begin(
                self.world.clone(),
                schedule.clone(),
                self.compute.clone(),
                Some(self.timings.clone()),
            )
        });
        let Some(worked) = slices.step() else {
            return Ok(false);
        };
        // Done with the world as it was: it is the engine's alone again.
        self.slices = None;
        let worked = worked.map_err(failed)?;
        let mut commands = Vec::new();
        let report = tick_applied(
            Arc::make_mut(&mut self.world),
            &schedule,
            worked,
            Some(&self.timings),
            &mut commands,
        )
        .map_err(failed)?;
        self.ticked(&schedule, commands, report);
        Ok(true)
    }

    /// Counts a tick done by `schedule` toward the next delta: the
    /// columns it wrote and the `commands` it applied.
    fn ticked(&mut self, schedule: &Schedule, commands: Vec<Command>, report: ApplyReport) {
        let wrote = schedule
            .systems()
            .iter()
            .flat_map(|system| system.writes.iter().copied());
        let alive = self.world.entities().alive_count();
        self.changed
            .tick(wrote, commands, report.applied > 0, alive);
    }

    /// The time each system and step took since the last call, a line
    /// each: its name, a tab, its nanoseconds, a tab, its runs; and counts
    /// again from now (D-427).
    pub fn timings(&mut self) -> String {
        let spent = self
            .timings
            .lock()
            .map(|mut timings| std::mem::take(&mut *timings))
            .unwrap_or_default();
        spent
            .spent
            .into_iter()
            .map(|(name, (took, runs))| format!("{name}\t{}\t{runs}\n", took.as_nanos()))
            .collect()
    }

    /// The state, as snapshot bytes.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        encode(&self.world)
    }

    /// Replaces the state with a snapshot's and wires the systems to it;
    /// keeps the old state if either fails.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot, or wiring that fails for it.
    pub fn load(&mut self, snapshot: &[u8]) -> Result<(), String> {
        let world = decode(snapshot).map_err(|error| format!("snapshot: {error:?}"))?;
        let schedule = wire(&world, &self.systems).map_err(|error| format!("wiring: {error:?}"))?;
        self.world = Arc::new(world);
        (self.schedule, self.slices) = (Some(Arc::new(schedule)), None);
        self.changed = Changed::Everything;
        Ok(())
    }

    /// Queues an input event for the tick it names. A tick being worked
    /// out in pieces is begun again, so that it sees the event (D-462).
    pub fn push_input(&mut self, event: InputEvent) {
        self.slices = None;
        Arc::make_mut(&mut self.world).push_inputs([event]);
    }

    /// What changed since the last call: the values of the columns ticks
    /// wrote, with the commands of ticks that changed which entities
    /// have which components (D-455), or everything after a load: a
    /// [`Delta`]'s bytes.
    pub fn delta(&mut self) -> &[u8] {
        let room = std::mem::take(&mut self.sent);
        self.sent = std::mem::take(&mut self.changed).delta(&self.world, room);
        &self.sent
    }
}

/// What a tick that failed is told as.
fn failed(error: antwika_use_cases::tick::TickError) -> String {
    format!("tick: {error:?}")
}

/// Changes waiting for the next delta.
#[derive(Debug, PartialEq, Eq)]
enum Changed {
    /// Everything: after a load, or more commands than the world has
    /// entities.
    Everything,
    /// The columns ticks wrote, each tick's commands that changed which
    /// entities have which components (D-455), and how many those are.
    Ticks {
        columns: BTreeSet<u32>,
        commands: Vec<Vec<Command>>,
        kept: usize,
    },
}

impl Default for Changed {
    /// Nothing changed.
    fn default() -> Self {
        Self::Ticks {
            columns: BTreeSet::new(),
            commands: Vec::new(),
            kept: 0,
        }
    }
}

impl Changed {
    /// A tick more: the columns its systems `wrote`, and its commands,
    /// if any `applied`. Once more commands wait than the world has
    /// entities `alive`, nobody asking, the whole state is no more to
    /// send than they are, and they are let go (D-455).
    fn tick(
        &mut self,
        wrote: impl Iterator<Item = u32>,
        of_tick: Vec<Command>,
        applied: bool,
        alive: usize,
    ) {
        if let Self::Ticks {
            columns,
            commands,
            kept,
        } = self
        {
            columns.extend(wrote);
            if applied {
                *kept = kept.saturating_add(of_tick.len());
                commands.push(of_tick);
            }
            if *kept > alive {
                *self = Self::Everything;
            }
        }
    }

    /// The bytes of the delta that brings a copy of `world` as it was up
    /// to date, written over `room`: the values straight from the
    /// world's columns (D-455).
    fn delta(self, world: &World, room: Vec<u8>) -> Vec<u8> {
        match self {
            Self::Everything => Delta::Everything(encode(world)).encode(),
            Self::Ticks {
                columns, commands, ..
            } => {
                let mut out = ByteWriter::over(room);
                let columns: Vec<(u32, &[u32])> = columns
                    .into_iter()
                    .filter_map(|id| world.set(id).map(|set| (id, set.values())))
                    .collect();
                write_ticks(&mut out, world.tick(), &commands, &columns);
                out.into_bytes()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};

    fn world() -> World {
        let schema = |name: &str| ComponentSchema {
            name: name.into(),
            version: 1,
            fields: vec![FieldSchema {
                name: "v".into(),
                kind: FieldKind::U32,
                merge: None,
                conserved: false,
            }],
        };
        let mut world = World::new(vec![schema("A"), schema("B")], 0).unwrap();
        world.spawn(vec![(0, vec![1])]).unwrap();
        world.spawn(vec![(0, vec![2]), (1, vec![3])]).unwrap();
        world
    }

    /// Plays `commands` as a tick that wrote column 0, on `world` and in
    /// `changed`.
    fn played(world: &mut World, changed: &mut Changed, commands: Vec<Command>) {
        let applied = world.apply(commands.clone()).applied > 0;
        world.sets_mut()[0].values_mut()[0] += 10;
        world.set_tick(world.tick() + 1);
        changed.tick([0].into_iter(), commands, applied, 3);
    }

    #[test]
    fn ticks_that_spawn_and_take_away_send_their_commands_not_the_whole_state() {
        let mut world = world();
        let mut copy = world.clone();
        let mut changed = Changed::default();
        // A tick without commands sends values alone.
        played(&mut world, &mut changed, Vec::new());
        let delta = std::mem::take(&mut changed).delta(&world, vec![7; 9]);
        assert!(matches!(
            Delta::decode(&delta),
            Ok(Delta::Values { tick: 1, columns }) if columns.len() == 1
        ));
        Delta::follow(&delta, &mut copy).unwrap();
        assert_eq!(copy, world);
        // Two ticks with commands send them, a tick's together.
        let second = antwika_domain::entity::Entity::new(1, 0);
        played(
            &mut world,
            &mut changed,
            vec![Command::Spawn(vec![(1, vec![7])])],
        );
        played(
            &mut world,
            &mut changed,
            vec![
                Command::Remove {
                    entity: second,
                    component: 1,
                },
                Command::Insert {
                    entity: second,
                    component: 0,
                    value: vec![9],
                },
            ],
        );
        let delta = std::mem::take(&mut changed).delta(&world, delta);
        assert!(matches!(
            Delta::decode(&delta),
            Ok(Delta::Changes { tick: 3, commands, .. }) if commands.len() == 2
        ));
        Delta::follow(&delta, &mut copy).unwrap();
        assert_eq!(copy, world);
        assert_eq!(changed, Changed::default());
    }

    #[test]
    fn more_commands_than_entities_send_the_whole_state() {
        let mut world = world();
        let mut copy = world.clone();
        let mut changed = Changed::default();
        // A command that does nothing is not kept.
        let nobody = antwika_domain::entity::Entity::new(8, 0);
        played(&mut world, &mut changed, vec![Command::Despawn(nobody)]);
        assert!(matches!(&changed, Changed::Ticks { kept: 0, .. }));
        let spawn = || Command::Spawn(vec![(0, vec![4])]);
        played(&mut world, &mut changed, vec![spawn(), spawn(), spawn()]);
        assert!(matches!(&changed, Changed::Ticks { kept: 3, .. }));
        played(&mut world, &mut changed, vec![spawn()]);
        assert_eq!(changed, Changed::Everything);
        // And stays so, whatever the ticks after do.
        played(&mut world, &mut changed, Vec::new());
        assert_eq!(changed, Changed::Everything);
        Delta::follow(&changed.delta(&world, Vec::new()), &mut copy).unwrap();
        assert_eq!(copy, world);
    }
}
