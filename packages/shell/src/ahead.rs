//! What one tick after another changes, kept until it is shown (D-550). The
//! engine tells of whole columns, most of a megabyte a tick, though few of the
//! numbers in them are others than before: only those are kept.

use antwika_abi::runtime::Delta;
use antwika_domain::command::Command;
use antwika_domain::world::World;
use std::collections::VecDeque;

/// What changed from one state to the next.
#[derive(Clone)]
pub(crate) enum Change {
    /// All of it.
    Everything(Box<World>),
    /// What was spawned and taken away, and the values that are others.
    Some {
        tick: u64,
        commands: Vec<Vec<Command>>,
        columns: Vec<Column>,
    },
}

/// What changed in a component's values: the numbers that are others, by
/// their places.
#[derive(Clone)]
pub(crate) struct Column {
    component: u32,
    values: Vec<(u32, u32)>,
}

/// The values of `component` in `world`.
fn values(world: &mut World, component: u32) -> Option<&mut [u32]> {
    let at = usize::try_from(component).ok()?;
    world.sets_mut().get_mut(at).map(|set| set.values_mut())
}

impl Change {
    /// Brings `world` up to date with the `changes` an engine tells of, and
    /// gives what is needed to do the same to a copy of it.
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta, or that do not fit the world.
    pub(crate) fn follow(changes: &[u8], world: &mut World) -> Result<Self, String> {
        let (tick, commands, columns) = match Delta::decode(changes)? {
            Delta::Everything(_) => {
                Delta::follow(changes, world)?;
                return Ok(Self::Everything(Box::new(world.clone())));
            }
            Delta::Values { tick, columns } => (tick, Vec::new(), columns),
            Delta::Changes {
                tick,
                commands,
                columns,
            } => (tick, commands, columns),
        };
        for of_tick in &commands {
            world.apply(of_tick.clone());
        }
        let columns = columns.into_iter().map(|(component, next)| {
            let had = values(world, component).filter(|had| had.len() == next.len());
            let had = had.ok_or_else(|| format!("column {component} does not fit"))?;
            let mut others = Vec::new();
            for ((at, had), next) in (0..).zip(had).zip(next) {
                if *had != next {
                    others.push((at, next));
                    *had = next;
                }
            }
            others.shrink_to_fit();
            Ok(Column {
                component,
                values: others,
            })
        });
        let columns = columns.collect::<Result<_, String>>()?;
        world.set_tick(tick);
        Ok(Self::Some {
            tick,
            commands,
            columns,
        })
    }

    /// The tick it brings a world to.
    pub(crate) fn tick(&self) -> u64 {
        match self {
            Self::Everything(all) => all.tick(),
            Self::Some { tick, .. } => *tick,
        }
    }

    /// Does to `world`, a copy as it was before, what was done.
    pub(crate) fn play(&self, world: &mut World) {
        let (tick, commands, columns) = match self {
            Self::Everything(all) => return *world = (**all).clone(),
            Self::Some {
                tick,
                commands,
                columns,
            } => (*tick, commands, columns),
        };
        for of_tick in commands {
            world.apply(of_tick.clone());
        }
        for column in columns {
            let into = values(world, column.component).unwrap_or_default();
            for &(at, value) in &column.values {
                into[at as usize] = value;
            }
        }
        world.set_tick(tick);
    }
}

/// What is kept of the past, in ticks, at the least; and how many ticks there
/// are between two worlds kept whole.
pub(crate) const KEEPS: u64 = 900;
const KEYS: u64 = 150;

/// The world as it is shown while the engine is ahead of it (D-550), as a
/// broadcast is some seconds behind what it films: a tape (D-585) of what each
/// tick changed, those shown and those not yet; and, as in a film's file, the
/// world whole every so often, to go back to any tick from.
pub(crate) struct Tape {
    pub(crate) world: World,
    ticks: VecDeque<Change>,
    /// How many of them have been shown.
    at: usize,
    keys: VecDeque<World>,
    /// How many there are to be ahead of what is shown.
    pub(crate) wants: usize,
}

impl Tape {
    pub(crate) fn new(world: &World) -> Self {
        Self {
            world: world.clone(),
            ticks: VecDeque::new(),
            at: 0,
            keys: VecDeque::from([world.clone()]),
            wants: 0,
        }
    }

    /// How many ticks there are that are not shown yet.
    pub(crate) fn ahead(&self) -> usize {
        self.ticks.len() - self.at
    }

    pub(crate) fn push(&mut self, change: Change) {
        self.ticks.push_back(change);
    }

    /// The first and the last tick that can be shown.
    pub(crate) fn span(&self) -> (u64, u64) {
        let now = self.world.tick();
        let first = self.keys.front().map_or(now, World::tick);
        (first, self.ticks.back().map_or(now, Change::tick))
    }

    /// Shows the next tick: whether there was one.
    pub(crate) fn next(&mut self) -> bool {
        let Some(change) = self.ticks.get(self.at) else {
            return false;
        };
        change.play(&mut self.world);
        self.at += 1;
        let now = self.world.tick();
        if self.keys.back().is_none_or(|key| key.tick() + KEYS <= now) {
            self.keys.push_back(self.world.clone());
        }
        while self
            .keys
            .get(1)
            .is_some_and(|key| key.tick() + KEEPS <= now)
        {
            self.keys.pop_front();
            let first = self.span().0;
            let old = self.ticks.iter().take_while(|it| it.tick() <= first);
            let old = old.count();
            self.ticks.drain(..old);
            self.at -= old;
        }
        true
    }

    /// Shows the world as it was, or will be, at `tick`: whether that is on it.
    pub(crate) fn seek(&mut self, tick: u64) -> bool {
        let (first, last) = self.span();
        if tick < first || tick > last {
            return false;
        }
        if tick < self.world.tick() {
            let mut keys = self.keys.iter().rev();
            let key = keys.find(|key| key.tick() <= tick);
            key.into_iter().for_each(|key| self.world = key.clone());
            let from = self.world.tick();
            let shown = self.ticks.iter().take_while(|it| it.tick() <= from);
            self.at = shown.count();
        }
        while self.world.tick() < tick && self.next() {}
        true
    }
}
