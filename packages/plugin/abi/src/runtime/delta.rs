//! What changed in an engine instance since the app last asked: the
//! whole state, or only the values of some columns.

use antwika_domain::command::Command;
use antwika_domain::entity::Entity;
use antwika_domain::snapshot::{ByteReader, ByteWriter, decode};
use antwika_domain::world::World;

const EVERYTHING: u32 = 0;
const VALUES: u32 = 1;
const CHANGES: u32 = 2;

/// A command's kind, as written.
const DESPAWN: u32 = 0;
const REMOVE: u32 = 1;
const INSERT: u32 = 2;
const SPAWN: u32 = 3;

/// A change to follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delta {
    /// The whole state, as snapshot bytes: after creating or loading an
    /// instance, or after a tick that spawned, despawned or changed
    /// which entities have which components.
    Everything(Vec<u8>),
    /// The new tick and the values of the columns systems wrote; which
    /// entities have which components did not change.
    Values {
        /// The tick reached.
        tick: u64,
        /// Component id and all its values, in slot order.
        columns: Vec<(u32, Vec<u32>)>,
    },
    /// The new tick, the commands each tick since applied, in turn, and
    /// the values of the columns systems wrote (D-455): after ticks that
    /// spawned, despawned or changed which entities have which
    /// components. The copy applies the commands as the instance did,
    /// then takes the values. Before, every such tick sent the whole
    /// state, which for a crowd took longer than the tick.
    Changes {
        /// The tick reached.
        tick: u64,
        /// Each tick's commands, the first tick first.
        commands: Vec<Vec<Command>>,
        /// Component id and all its values, in slot order, once the
        /// commands are applied.
        columns: Vec<(u32, Vec<u32>)>,
    },
}

/// Writes columns' values: how many, then each its id and its words.
fn write_columns<V: AsRef<[u32]>>(out: &mut ByteWriter, columns: &[(u32, V)]) {
    out.len(columns.len());
    for (id, values) in columns {
        let values = values.as_ref();
        out.u32(*id);
        out.len(values.len());
        out.words(values);
    }
}

/// Writes a delta of values alone.
fn write_values<V: AsRef<[u32]>>(out: &mut ByteWriter, tick: u64, columns: &[(u32, V)]) {
    out.u32(VALUES);
    out.u64(tick);
    write_columns(out, columns);
}

/// Writes a delta of ticks' commands and values.
fn write_changes<V: AsRef<[u32]>>(
    out: &mut ByteWriter,
    tick: u64,
    commands: &[Vec<Command>],
    columns: &[(u32, V)],
) {
    out.u32(CHANGES);
    out.u64(tick);
    out.len(commands.len());
    for of_tick in commands {
        out.len(of_tick.len());
        of_tick
            .iter()
            .for_each(|command| write_command(out, command));
    }
    write_columns(out, columns);
}

/// Writes the delta of ticks up to `tick`: their `commands`, if any, a
/// tick's together, and the values of `columns`, each a component's id
/// and its words as they are in the world. What [`Delta::encode`] writes
/// for [`Delta::Values`] or [`Delta::Changes`], without a copy of the
/// columns first (D-455).
pub fn write_ticks(
    out: &mut ByteWriter,
    tick: u64,
    commands: &[Vec<Command>],
    columns: &[(u32, &[u32])],
) {
    if commands.is_empty() {
        write_values(out, tick, columns);
    } else {
        write_changes(out, tick, commands, columns);
    }
}

/// Reads columns' values straight into the copy's columns, which they
/// must fit.
fn read_values(input: &mut ByteReader<'_>, world: &mut World) -> Result<(), String> {
    let error = |error| format!("delta: {error:?}");
    for _ in 0..input.len().map_err(error)? {
        let id = input.u32().map_err(error)?;
        let count = input.len().map_err(error)?;
        let set = usize::try_from(id)
            .ok()
            .and_then(|id| world.sets_mut().get_mut(id));
        let target = set
            .map(|set| set.values_mut())
            .filter(|target| target.len() == count)
            .ok_or_else(|| format!("delta: column {id} does not fit"))?;
        input.words_into(target).map_err(error)?;
    }
    Ok(())
}

/// Reads a tick's commands.
fn read_commands(input: &mut ByteReader<'_>) -> Result<Vec<Command>, String> {
    let count = input.len().map_err(|error| format!("delta: {error:?}"))?;
    (0..count).map(|_| read_command(input)).collect()
}

/// Reads what [`write_columns`] writes.
fn read_columns(input: &mut ByteReader<'_>) -> Result<Vec<(u32, Vec<u32>)>, String> {
    let error = |error| format!("delta: {error:?}");
    (0..input.len().map_err(error)?)
        .map(|_| {
            let id = input.u32().map_err(error)?;
            let count = input.len().map_err(error)?;
            Ok((id, input.words(count).map_err(error)?))
        })
        .collect()
}

/// Writes a command: its kind, then what it names.
fn write_command(out: &mut ByteWriter, command: &Command) {
    let named = |out: &mut ByteWriter, kind: u32, entity: &Entity| {
        out.u32(kind);
        out.u32(entity.slot);
        out.u32(entity.generation);
    };
    match command {
        Command::Despawn(entity) => named(out, DESPAWN, entity),
        Command::Remove { entity, component } => {
            named(out, REMOVE, entity);
            out.u32(*component);
        }
        Command::Insert {
            entity,
            component,
            value,
        } => {
            named(out, INSERT, entity);
            write_columns(out, &[(*component, value)]);
        }
        Command::Spawn(components) => {
            out.u32(SPAWN);
            write_columns(out, components);
        }
    }
}

/// Reads what [`write_command`] writes.
fn read_command(input: &mut ByteReader<'_>) -> Result<Command, String> {
    let error = |error| format!("delta: {error:?}");
    let kind = input.u32().map_err(error)?;
    if kind == SPAWN {
        return Ok(Command::Spawn(read_columns(input)?));
    }
    let entity = Entity::new(input.u32().map_err(error)?, input.u32().map_err(error)?);
    match kind {
        DESPAWN => Ok(Command::Despawn(entity)),
        REMOVE => Ok(Command::Remove {
            entity,
            component: input.u32().map_err(error)?,
        }),
        INSERT => read_columns(input)?
            .pop()
            .map(|(component, value)| Command::Insert {
                entity,
                component,
                value,
            })
            .ok_or_else(|| "delta: an insert of nothing".to_string()),
        kind => Err(format!("delta: unknown command {kind}")),
    }
}

impl Delta {
    /// The bytes that cross the boundary.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = ByteWriter::default();
        match self {
            Self::Everything(snapshot) => {
                out.u32(EVERYTHING);
                out.raw(snapshot);
            }
            Self::Values { tick, columns } => write_values(&mut out, *tick, columns),
            Self::Changes {
                tick,
                commands,
                columns,
            } => write_changes(&mut out, *tick, commands, columns),
        }
        out.into_bytes()
    }

    /// Reads the bytes [`Delta::encode`] writes.
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut input = ByteReader::new(bytes);
        let error = |error| format!("delta: {error:?}");
        match input.u32().map_err(error)? {
            EVERYTHING => Ok(Self::Everything(
                input
                    .take(bytes.len().saturating_sub(4))
                    .map_err(error)?
                    .to_vec(),
            )),
            VALUES => {
                let tick = input.u64().map_err(error)?;
                let columns = read_columns(&mut input)?;
                Ok(Self::Values { tick, columns })
            }
            CHANGES => {
                let tick = input.u64().map_err(error)?;
                let commands = (0..input.len().map_err(error)?)
                    .map(|_| read_commands(&mut input))
                    .collect::<Result<_, String>>()?;
                let columns = read_columns(&mut input)?;
                Ok(Self::Changes {
                    tick,
                    commands,
                    columns,
                })
            }
            kind => Err(format!("delta: unknown kind {kind}")),
        }
    }

    /// Brings a copy of the instance's world up to date.
    ///
    /// # Errors
    ///
    /// As [`Delta::follow`].
    pub fn apply(self, world: &mut World) -> Result<(), String> {
        Self::follow(&self.encode(), world)
    }

    /// Brings a copy of the instance's world up to date with a delta's
    /// bytes, as [`Delta::encode`] writes them: commands played as they
    /// are read, and values read straight into the copy's columns
    /// (D-455), without a delta made of them between.
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta, a snapshot that does not decode, or
    /// values that do not fit the copy's columns.
    pub fn follow(bytes: &[u8], world: &mut World) -> Result<(), String> {
        let mut input = ByteReader::new(bytes);
        let error = |error| format!("delta: {error:?}");
        let kind = input.u32().map_err(error)?;
        if kind == EVERYTHING {
            *world = decode(&bytes[4..]).map_err(|error| format!("delta: {error:?}"))?;
            return Ok(());
        }
        if kind != VALUES && kind != CHANGES {
            return Err(format!("delta: unknown kind {kind}"));
        }
        let tick = input.u64().map_err(error)?;
        let ticks = if kind == CHANGES {
            input.len().map_err(error)?
        } else {
            0
        };
        for _ in 0..ticks {
            world.apply(read_commands(&mut input)?);
        }
        read_values(&mut input, world)?;
        world.set_tick(tick);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
    use antwika_domain::snapshot::encode;

    fn world() -> World {
        let schema = ComponentSchema {
            name: "A".into(),
            version: 1,
            fields: vec![FieldSchema {
                name: "v".into(),
                kind: FieldKind::U32,
                merge: None,
                conserved: false,
            }],
        };
        let mut world = World::new(vec![schema], 0).unwrap();
        world.spawn(vec![(0, vec![1])]).unwrap();
        world
    }

    #[test]
    fn round_trips_and_brings_a_copy_up_to_date() {
        let mut source = world();
        let mut copy = World::new(vec![], 9).unwrap();
        let everything = Delta::Everything(encode(&source));
        assert_eq!(Delta::decode(&everything.encode()), Ok(everything.clone()));
        everything.apply(&mut copy).unwrap();
        assert_eq!(copy, source);
        source.sets_mut()[0].values_mut()[0] = 5;
        source.set_tick(3);
        let values = Delta::Values {
            tick: 3,
            columns: vec![(0, vec![5])],
        };
        assert_eq!(Delta::decode(&values.encode()), Ok(values.clone()));
        values.apply(&mut copy).unwrap();
        assert_eq!(copy, source);
    }

    #[test]
    fn changes_round_trip_and_play_the_ticks_commands_on_a_copy() {
        let mut source = world();
        let mut copy = source.clone();
        let first = Entity::new(0, 0);
        let ticks = vec![
            vec![
                Command::Spawn(vec![(0, vec![2])]),
                Command::Spawn(vec![(0, vec![3])]),
            ],
            vec![
                Command::Despawn(first),
                Command::Remove {
                    entity: Entity::new(1, 0),
                    component: 0,
                },
                Command::Insert {
                    entity: Entity::new(2, 0),
                    component: 0,
                    value: vec![4],
                },
            ],
            // The freed slot is taken again, by its next generation.
            vec![Command::Spawn(vec![(0, vec![6])])],
        ];
        for of_tick in &ticks {
            source.apply(of_tick.clone());
        }
        // What systems wrote since comes as values.
        *source.sets_mut()[0].values_mut().last_mut().unwrap() = 8;
        source.set_tick(3);
        let changes = Delta::Changes {
            tick: 3,
            commands: ticks,
            columns: vec![(0, source.sets()[0].values().to_vec())],
        };
        assert_eq!(Delta::decode(&changes.encode()), Ok(changes.clone()));
        changes.apply(&mut copy).unwrap();
        assert_eq!(copy, source);
        assert_eq!(copy.sets()[0].len(), 2);
    }

    #[test]
    fn refuses_changes_that_are_not_commands() {
        let bytes = |words: &[u32]| -> Vec<u8> {
            words.iter().flat_map(|word| word.to_le_bytes()).collect()
        };
        // Kind, the tick's two words, one tick of one command.
        let head = [CHANGES, 0, 0, 1, 1];
        let of = |command: &[u32]| Delta::decode(&bytes(&[&head[..], command].concat()));
        assert_eq!(of(&[9, 0, 0]), Err("delta: unknown command 9".into()));
        assert_eq!(
            of(&[INSERT, 0, 0, 0]),
            Err("delta: an insert of nothing".into())
        );
        assert!(of(&[REMOVE, 0, 0]).is_err());
        assert!(of(&[DESPAWN, 0]).is_err());
        assert!(of(&[SPAWN, 1, 0]).is_err());
        assert!(of(&[]).is_err());
        // Values that do not fit the copy once the commands are played.
        let mut copy = world();
        let misfit = Delta::Changes {
            tick: 1,
            commands: vec![vec![Command::Spawn(vec![(0, vec![2])])]],
            columns: vec![(0, vec![1])],
        };
        assert!(misfit.apply(&mut copy).is_err());
        // Bytes followed that are no delta, or stop short.
        assert_eq!(
            Delta::follow(&bytes(&[9]), &mut copy),
            Err("delta: unknown kind 9".into())
        );
        assert!(Delta::follow(&[1, 0], &mut copy).is_err());
        assert!(Delta::follow(&bytes(&[VALUES, 0, 0, 1]), &mut copy).is_err());
    }

    #[test]
    fn refuses_what_does_not_fit() {
        let mut copy = world();
        assert!(
            Delta::Values {
                tick: 0,
                columns: vec![(0, vec![1, 2])]
            }
            .apply(&mut copy)
            .is_err()
        );
        assert!(
            Delta::Values {
                tick: 0,
                columns: vec![(7, vec![1])]
            }
            .apply(&mut copy)
            .is_err()
        );
        assert!(
            Delta::Everything(b"junk".to_vec())
                .apply(&mut copy)
                .is_err()
        );
        assert_eq!(
            Delta::decode(&[9, 0, 0, 0]),
            Err("delta: unknown kind 9".into())
        );
        assert!(Delta::decode(&[1, 0]).is_err());
        assert!(Delta::decode(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]).is_err());
    }
}
