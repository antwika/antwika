use super::*;
use crate::fakes::{Copy, descriptor, schema};
use antwika_domain::schema::FieldKind;
use antwika_domain::system_config::{Placement, SystemConfig, Threads};
use antwika_domain::world::World;
use antwika_ports::system::System;
use std::sync::Arc;

fn world(systems: &[(&str, Placement)]) -> World {
    let mut world = World::new(
        vec![
            schema("A", &[FieldKind::U32]),
            schema("B", &[FieldKind::U32]),
        ],
        0,
    )
    .unwrap();
    world
        .set_systems(
            systems
                .iter()
                .map(|(name, run_on)| SystemConfig {
                    name: (*name).into(),
                    run_on: *run_on,
                    ..SystemConfig::default()
                })
                .collect(),
        )
        .unwrap();
    world
}

fn copy(name: &str, reads: &[&str], writes: &[&str], wgsl: Option<&str>) -> Arc<dyn System> {
    Arc::new(Copy(descriptor(name, reads, writes, wgsl)))
}

#[test]
fn wires_configured_systems_only() {
    let world = world(&[("copy", Placement::Cpu)]);
    let schedule = wire(
        &world,
        &[
            copy("copy", &["A"], &["B"], None),
            copy("idle", &["A"], &["B"], None),
        ],
    )
    .unwrap();
    assert_eq!(schedule.systems().len(), 1);
    assert_eq!(schedule.systems()[0].reads, vec![0]);
    assert_eq!(schedule.systems()[0].writes, vec![1]);
    let schedule = schedule
        .with_min_chunk(0)
        .threaded(Threads::Count(2))
        .reversed();
    assert_eq!(schedule.min_chunk, 1);
    assert_eq!(schedule.systems()[0].config.threads, Threads::Count(2));
}

#[test]
fn places_systems_for_parity_runs() {
    let world = world(&[("gpu", Placement::Cpu), ("cpu", Placement::Gpu)]);
    let loaded = [
        copy("gpu", &["A"], &["A"], Some("wgsl")),
        copy("cpu", &["A"], &["B"], Some("wgsl")),
    ];
    let schedule = wire(&world, &loaded).unwrap().placed(Placement::Gpu);
    assert!(
        schedule
            .systems()
            .iter()
            .all(|s| s.config.run_on == Placement::Gpu)
    );
    let schedule = schedule.placed(Placement::Cpu);
    assert!(
        schedule
            .systems()
            .iter()
            .all(|s| s.config.run_on == Placement::Cpu)
    );
    let world = self::world(&[("plain", Placement::Cpu)]);
    let schedule = wire(&world, &[copy("plain", &["A"], &["B"], None)])
        .unwrap()
        .placed(Placement::Gpu);
    assert_eq!(schedule.systems()[0].config.run_on, Placement::Cpu);
}

#[test]
fn refuses_broken_rules() {
    let world1 = world(&[("copy", Placement::Cpu)]);
    assert_eq!(
        wire(&world1, &[]).err(),
        Some(WiringError::UnknownSystem("copy".into()))
    );
    assert_eq!(
        wire(
            &world1,
            &[
                copy("copy", &["A"], &["B"], None),
                copy("copy", &["A"], &["B"], None)
            ]
        )
        .err(),
        Some(WiringError::DuplicateSystem("copy".into()))
    );
    assert_eq!(
        wire(&world1, &[copy("copy", &["Z"], &["B"], None)]).err(),
        Some(WiringError::UnknownComponent {
            system: "copy".into(),
            component: "Z".into()
        })
    );
    let world2 = world(&[("one", Placement::Cpu), ("two", Placement::Cpu)]);
    assert_eq!(
        wire(
            &world2,
            &[
                copy("one", &[], &["B"], None),
                copy("two", &[], &["B"], None)
            ]
        )
        .err(),
        Some(WiringError::TwoWriters {
            component: "B".into(),
            first: "one".into(),
            second: "two".into()
        })
    );
    let world3 = world(&[("copy", Placement::Gpu)]);
    assert_eq!(
        wire(&world3, &[copy("copy", &["A"], &["B"], None)]).err(),
        Some(WiringError::NoGpuKernel("copy".into()))
    );
}

#[test]
fn commands_name_writes_then_spawn_only_components() {
    let world = world(&[("maker", Placement::Cpu)]);
    let mut made = descriptor("maker", &[], &["B"], None);
    made.spawns = vec!["A".into()];
    let schedule = wire(&world, &[Arc::new(Copy(made.clone()))]).unwrap();
    assert_eq!(schedule.systems()[0].writes, vec![1]);
    assert_eq!(schedule.systems()[0].commands, vec![1, 0]);
    // A component it only spawns with may still have a writer of its own.
    made.spawns = vec!["Nope".into()];
    assert!(matches!(
        wire(&world, &[Arc::new(Copy(made))]),
        Err(WiringError::UnknownComponent { .. })
    ));
}

#[test]
fn only_a_merged_component_takes_several_writers() {
    use antwika_domain::schema::{FieldSchema, Merge};
    let mut world = World::new(
        vec![
            schema("A", &[FieldKind::U32]),
            antwika_domain::schema::ComponentSchema {
                name: "Push".into(),
                version: 1,
                fields: vec![FieldSchema {
                    name: "x".into(),
                    kind: FieldKind::Fx,
                    merge: Some(Merge::Sum),
                    conserved: false,
                }],
            },
        ],
        0,
    )
    .unwrap();
    world
        .set_systems(
            ["one", "two"]
                .iter()
                .map(|name| SystemConfig {
                    name: (*name).into(),
                    ..SystemConfig::default()
                })
                .collect(),
        )
        .unwrap();
    let schedule = wire(
        &world,
        &[
            copy("one", &[], &["Push"], None),
            copy("two", &[], &["Push"], None),
        ],
    )
    .unwrap();
    assert_eq!(
        schedule.systems()[0].merges,
        vec![vec![Merge::word_code(Some(Merge::Sum), FieldKind::Fx)]]
    );
    assert!(matches!(
        wire(
            &world,
            &[
                copy("one", &[], &["A"], None),
                copy("two", &[], &["A"], None)
            ]
        ),
        Err(WiringError::TwoWriters { .. })
    ));
}
