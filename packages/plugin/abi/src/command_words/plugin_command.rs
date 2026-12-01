//! A command as a plugin sees it, and its word encoding.

use antwika_domain::entity::Entity;

/// A structural change, naming components by their position in the
/// system's `writes`: a system changes the structure only of components
/// it writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginCommand {
    /// Frees an entity.
    Despawn(Entity),
    /// Drops a written component from an entity.
    Remove {
        /// The entity.
        entity: Entity,
        /// The component's position in `writes`.
        write: u32,
    },
    /// Adds or replaces a written component.
    Insert {
        /// The entity.
        entity: Entity,
        /// The component's position in `writes`.
        write: u32,
        /// The value.
        value: Vec<u32>,
    },
    /// Creates an entity with written components.
    Spawn(Vec<(u32, Vec<u32>)>),
}

const DESPAWN: u32 = 0;
const REMOVE: u32 = 1;
const INSERT: u32 = 2;
const SPAWN: u32 = 3;

/// Encodes a command as words.
#[must_use]
pub fn encode(command: &PluginCommand) -> Vec<u32> {
    let mut out = Vec::new();
    let len = |value: &Vec<u32>| u32::try_from(value.len()).unwrap_or(u32::MAX);
    match command {
        PluginCommand::Despawn(entity) => {
            out.push(DESPAWN);
            out.extend(entity.to_words());
        }
        PluginCommand::Remove { entity, write } => {
            out.push(REMOVE);
            out.extend(entity.to_words());
            out.push(*write);
        }
        PluginCommand::Insert {
            entity,
            write,
            value,
        } => {
            out.extend([INSERT, entity.slot, entity.generation, *write, len(value)]);
            out.extend(value);
        }
        PluginCommand::Spawn(components) => {
            out.extend([SPAWN, u32::try_from(components.len()).unwrap_or(u32::MAX)]);
            for (write, value) in components {
                out.extend([*write, len(value)]);
                out.extend(value);
            }
        }
    }
    out
}

/// Decodes words made by [`encode`].
#[must_use]
pub fn decode(words: &[u32]) -> Option<PluginCommand> {
    let mut words = words.iter().copied();
    let mut next = || words.next();
    let entity = |next: &mut dyn FnMut() -> Option<u32>| Some(Entity::new(next()?, next()?));
    let value = |next: &mut dyn FnMut() -> Option<u32>| {
        let len = next()?;
        (0..len).map(|_| next()).collect::<Option<Vec<u32>>>()
    };
    let command = match next()? {
        DESPAWN => PluginCommand::Despawn(entity(&mut next)?),
        REMOVE => PluginCommand::Remove {
            entity: entity(&mut next)?,
            write: next()?,
        },
        INSERT => {
            let entity = entity(&mut next)?;
            let write = next()?;
            PluginCommand::Insert {
                entity,
                write,
                value: value(&mut next)?,
            }
        }
        SPAWN => {
            let count = next()?;
            let components = (0..count)
                .map(|_| Some((next()?, value(&mut next)?)))
                .collect::<Option<Vec<_>>>()?;
            PluginCommand::Spawn(components)
        }
        _ => return None,
    };
    next().is_none().then_some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_kind() {
        let entity = Entity::new(3, 1);
        for command in [
            PluginCommand::Despawn(entity),
            PluginCommand::Remove { entity, write: 2 },
            PluginCommand::Insert {
                entity,
                write: 0,
                value: vec![7, 8],
            },
            PluginCommand::Spawn(vec![(0, vec![1]), (1, vec![])]),
        ] {
            assert_eq!(decode(&encode(&command)), Some(command));
        }
    }

    #[test]
    fn refuses_malformed_words() {
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[9]), None);
        assert_eq!(decode(&[DESPAWN, 1]), None);
        assert_eq!(decode(&[DESPAWN, 1, 0, 5]), None);
        assert_eq!(decode(&[INSERT, 1, 0, 0, 2, 7]), None);
        assert_eq!(decode(&[SPAWN, 1, 0]), None);
    }
}
