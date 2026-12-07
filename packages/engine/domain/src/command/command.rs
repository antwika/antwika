//! One structural change.

use crate::entity::Entity;

/// A structural change a system asks for during a tick. Components are
/// named by their id: their position in the instance's sorted schemas.
///
/// The variant order is the canonical kind order: despawns, then
/// removals, then inserts, then spawns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Command {
    /// Frees an entity and drops all its components.
    Despawn(Entity),
    /// Drops one component from an entity.
    Remove {
        /// The entity.
        entity: Entity,
        /// The component id.
        component: u32,
    },
    /// Adds a component to an entity, or replaces its value.
    Insert {
        /// The entity.
        entity: Entity,
        /// The component id.
        component: u32,
        /// The value's words.
        value: Vec<u32>,
    },
    /// Creates an entity with these components, sorted by id.
    Spawn(Vec<(u32, Vec<u32>)>),
}

/// Sorts commands into canonical order and drops exact duplicates of
/// those that change an entity, which ask for one thing twice, so the
/// result does not depend on which system or thread emitted what. Every
/// spawn is kept: two alike are two things asked for (D-123).
#[must_use]
pub fn canonical_order(mut commands: Vec<Command>) -> Vec<Command> {
    commands.sort_unstable();
    commands.dedup_by(|a, b| a == b && !matches!(a, Command::Spawn(_)));
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawns_alike_are_all_kept_and_changes_alike_made_once() {
        let e1 = Entity::new(1, 0);
        let spawn = Command::Spawn(vec![(0, vec![7])]);
        let commands = vec![
            spawn.clone(),
            Command::Despawn(e1),
            spawn.clone(),
            Command::Despawn(e1),
        ];
        assert_eq!(
            canonical_order(commands),
            vec![Command::Despawn(e1), spawn.clone(), spawn]
        );
    }

    #[test]
    fn sorts_by_kind_then_entity_then_component() {
        let e1 = Entity::new(1, 0);
        let e2 = Entity::new(2, 0);
        let commands = vec![
            Command::Spawn(vec![]),
            Command::Insert {
                entity: e2,
                component: 0,
                value: vec![],
            },
            Command::Insert {
                entity: e1,
                component: 3,
                value: vec![],
            },
            Command::Remove {
                entity: e1,
                component: 0,
            },
            Command::Despawn(e2),
            Command::Despawn(e2),
        ];
        assert_eq!(
            canonical_order(commands),
            vec![
                Command::Despawn(e2),
                Command::Remove {
                    entity: e1,
                    component: 0
                },
                Command::Insert {
                    entity: e1,
                    component: 3,
                    value: vec![]
                },
                Command::Insert {
                    entity: e2,
                    component: 0,
                    value: vec![]
                },
                Command::Spawn(vec![]),
            ]
        );
    }
}
