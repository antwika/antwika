//! What one tick after another changes, kept until it is shown (D-550). The
//! engine tells of whole columns, most of a megabyte a tick, though few of the
//! numbers in them are others than before: only those are kept.

use antwika_abi::runtime::Delta;
use antwika_domain::command::Command;
use antwika_domain::world::World;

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

    /// Does to `world`, a copy as it was before, what was done.
    pub(crate) fn play(self, world: &mut World) {
        let (tick, commands, columns) = match self {
            Self::Everything(all) => return *world = *all,
            Self::Some {
                tick,
                commands,
                columns,
            } => (tick, commands, columns),
        };
        for of_tick in commands {
            world.apply(of_tick);
        }
        for column in columns {
            let into = values(world, column.component).unwrap_or_default();
            for (at, value) in column.values {
                into[at as usize] = value;
            }
        }
        world.set_tick(tick);
    }
}
