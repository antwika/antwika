use super::*;
use crate::command::Command;
use crate::entity::{AllocatorError, Entity, EntityAllocator};
use crate::input::InputEvent;
use crate::schema::{ComponentSchema, FieldKind, FieldSchema};
use crate::storage::{SparseSet, StorageError};
use crate::system_config::SystemConfig;

pub(crate) fn schema(name: &str, kinds: &[FieldKind]) -> ComponentSchema {
    ComponentSchema {
        name: name.into(),
        version: 1,
        fields: kinds
            .iter()
            .enumerate()
            .map(|(index, &kind)| FieldSchema {
                name: format!("f{index}"),
                kind,
                merge: None,
                conserved: false,
            })
            .collect(),
    }
}

fn world() -> World {
    World::new(
        vec![
            schema("Level", &[FieldKind::Bool]),
            schema("Marker", &[]),
            schema("Link", &[FieldKind::Entity]),
        ],
        7,
    )
    .unwrap()
}

#[test]
fn sorts_schemas_by_name_into_ids() {
    let world = world();
    assert_eq!(world.component_id("Level"), Some(0));
    assert_eq!(world.component_id("Link"), Some(1));
    assert_eq!(world.component_id("Marker"), Some(2));
    assert_eq!(world.component_id("Nope"), None);
    assert_eq!(world.seed(), 7);
    assert_eq!(world.tick(), 0);
    assert_eq!(world.set(1).map(SparseSet::words), Some(2));
    assert_eq!(world.set(9), None);
}

#[test]
fn refuses_duplicate_names() {
    let schemas = vec![schema("A", &[]), schema("A", &[])];
    assert_eq!(
        World::new(schemas, 0),
        Err(WorldError::DuplicateComponent("A".into()))
    );
    let mut world = world();
    let system = SystemConfig {
        name: "s".into(),
        ..SystemConfig::default()
    };
    assert_eq!(
        world.set_systems(vec![system.clone(), system]),
        Err(WorldError::DuplicateSystem("s".into()))
    );
}

#[test]
fn spawns_with_components() {
    let mut world = world();
    let entity = world.spawn(vec![(2, vec![]), (0, vec![1])]).unwrap();
    assert_eq!(world.sets()[0].get(entity.slot), Some(&[1][..]));
    assert!(world.sets()[2].contains(entity.slot));
    assert_eq!(
        world.spawn(vec![(0, vec![1, 2])]),
        Err(WorldError::InvalidSpawn)
    );
    assert_eq!(
        world.spawn(vec![(9, vec![])]),
        Err(WorldError::InvalidSpawn)
    );
}

#[test]
fn spawns_many_at_once() {
    let mut world = world();
    let spawned = world
        .spawn_many(vec![vec![(0, vec![1])], vec![(2, vec![]), (0, vec![0])]])
        .unwrap();
    assert_eq!(spawned, vec![Entity::new(0, 0), Entity::new(1, 0)]);
    assert_eq!(world.sets()[0].values(), &[1, 0]);
    assert_eq!(
        world.spawn_many(vec![vec![(9, vec![])]]),
        Err(WorldError::InvalidSpawn)
    );
    let mut full = World::from_parts(
        0,
        0,
        vec![],
        EntityAllocator::with_limit(1),
        vec![],
        vec![],
        vec![],
    )
    .unwrap();
    assert_eq!(
        full.spawn_many(vec![vec![], vec![]]),
        Err(WorldError::Allocator(AllocatorError::Full))
    );
    assert_eq!(full.entities().alive_count(), 0);
}

#[test]
fn applies_commands_in_canonical_order() {
    let mut world = world();
    let a = world.spawn(vec![(0, vec![0])]).unwrap();
    let b = world.spawn(vec![(0, vec![0]), (2, vec![])]).unwrap();
    let c = world.spawn(vec![(2, vec![])]).unwrap();
    let report = world.apply(vec![
        Command::Remove {
            entity: c,
            component: 2,
        },
        Command::Spawn(vec![(0, vec![1])]),
        Command::Insert {
            entity: a,
            component: 2,
            value: vec![],
        },
        Command::Insert {
            entity: a,
            component: 0,
            value: vec![1],
        },
        Command::Remove {
            entity: b,
            component: 2,
        },
        Command::Despawn(b),
    ]);
    // The despawn of `b` comes first in canonical order, so the removal
    // from `b` finds it dead and is rejected.
    assert_eq!(
        report,
        ApplyReport {
            applied: 5,
            rejected: 1
        }
    );
    assert!(!world.sets()[2].contains(c.slot));
    assert!(!world.entities().is_alive(b));
    assert!(world.sets()[2].contains(a.slot));
    assert_eq!(world.sets()[0].get(a.slot), Some(&[1][..]));
    let spawned = Entity::new(1, 1);
    assert!(world.entities().is_alive(spawned));
    assert_eq!(world.sets()[0].get(spawned.slot), Some(&[1][..]));
    assert!(!world.sets()[2].contains(spawned.slot));
}

#[test]
fn rejects_invalid_commands() {
    let mut world = world();
    let a = world.spawn(vec![]).unwrap();
    let dead = Entity::new(a.slot, 5);
    let report = world.apply(vec![
        Command::Despawn(dead),
        Command::Remove {
            entity: dead,
            component: 0,
        },
        Command::Remove {
            entity: a,
            component: 9,
        },
        Command::Insert {
            entity: a,
            component: 0,
            value: vec![],
        },
        Command::Insert {
            entity: a,
            component: 2,
            value: vec![],
        },
        Command::Insert {
            entity: a,
            component: 2,
            value: vec![],
        },
        Command::Insert {
            entity: a,
            component: 0,
            value: vec![0],
        },
        Command::Insert {
            entity: a,
            component: 0,
            value: vec![1],
        },
        Command::Spawn(vec![(9, vec![])]),
    ]);
    // Exact duplicates collapse; of two different inserts for one slot
    // the first in canonical order wins.
    assert_eq!(
        report,
        ApplyReport {
            applied: 2,
            rejected: 6
        }
    );
    assert_eq!(world.sets()[0].get(a.slot), Some(&[0][..]));
}

#[test]
fn reports_a_full_allocator_on_spawn() {
    let mut world = World::from_parts(
        0,
        0,
        vec![],
        EntityAllocator::with_limit(0),
        vec![],
        vec![],
        vec![],
    )
    .unwrap();
    assert_eq!(
        world.spawn(vec![]),
        Err(WorldError::Allocator(AllocatorError::Full))
    );
}

#[test]
fn keeps_inputs_for_current_and_future_ticks() {
    let mut world = world();
    let event = |tick| InputEvent {
        tick,
        kind: 0,
        words: vec![],
    };
    world.push_inputs([event(1), event(0), event(2)]);
    assert_eq!(world.current_inputs(), &[event(0)]);
    world.advance();
    assert_eq!(world.tick(), 1);
    assert_eq!(world.current_inputs(), &[event(1)]);
    assert_eq!(world.inputs(), &[event(1), event(2)]);
    world.push_inputs([event(0)]);
    assert_eq!(world.inputs().len(), 2);
}

#[test]
fn checks_parts() {
    let schemas = vec![schema("A", &[FieldKind::U32])];
    let alive = || EntityAllocator::from_parts(vec![0], Default::default()).unwrap();
    let set =
        |words, slot| SparseSet::from_parts(words, vec![slot], vec![0; words as usize]).unwrap();
    assert_eq!(
        World::from_parts(0, 0, schemas.clone(), alive(), vec![], vec![], vec![]),
        Err(WorldError::SetCount)
    );
    assert_eq!(
        World::from_parts(
            0,
            0,
            schemas.clone(),
            alive(),
            vec![set(2, 0)],
            vec![],
            vec![]
        ),
        Err(WorldError::SetWords("A".into()))
    );
    assert_eq!(
        World::from_parts(
            0,
            0,
            schemas.clone(),
            alive(),
            vec![set(1, 3)],
            vec![],
            vec![]
        ),
        Err(WorldError::DeadOwner("A".into()))
    );
    let mut world =
        World::from_parts(3, 4, schemas, alive(), vec![set(1, 0)], vec![], vec![]).unwrap();
    world.sets_mut()[0].values_mut()[0] = 9;
    assert_eq!(world.sets()[0].values(), &[9]);
    assert_eq!(world.systems(), &[]);
    let _ = StorageError::UnsortedSlots;
}

#[test]
fn a_copy_can_follow_another_tick() {
    let mut world = world();
    world.set_tick(42);
    assert_eq!(world.tick(), 42);
}

#[test]
fn takes_back_what_commands_and_replaced_storage_changed() {
    let mut world = world();
    let a = world.spawn(vec![(0, vec![0])]).unwrap();
    let b = world.spawn(vec![(0, vec![1]), (2, vec![])]).unwrap();
    let before = world.clone();
    let mut undo = Undo::default();
    // Nothing to keep for no commands.
    world.apply_keeping(Vec::new(), &mut undo);
    let replaced = world.replace_set(1, SparseSet::new(0)).unwrap();
    undo.keep(1, replaced);
    assert_eq!(world.replace_set(9, SparseSet::new(0)), None);
    world.apply_keeping(
        vec![
            Command::Despawn(b),
            Command::Remove {
                entity: a,
                component: 0,
            },
            Command::Insert {
                entity: a,
                component: 2,
                value: vec![],
            },
            Command::Insert {
                entity: a,
                component: 9,
                value: vec![],
            },
            Command::Spawn(vec![(1, vec![])]),
        ],
        &mut undo,
    );
    assert_ne!(world, before);
    world.undo(undo);
    assert_eq!(world, before);
    world.undo(Undo::default());
    assert_eq!(world, before, "an empty undo changes nothing");
}
