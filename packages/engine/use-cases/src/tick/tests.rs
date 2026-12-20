use super::*;
use crate::fakes::{Copy, Counter, Failing, FakeCompute, Panicking, Spawner, descriptor, schema};
use crate::wiring::{Schedule, wire};
use antwika_domain::input::InputEvent;
use antwika_domain::schema::FieldKind;
use antwika_domain::snapshot::{SnapshotHash, encode};
use antwika_domain::system_config::{Placement, SystemConfig, Threads};
use antwika_domain::world::World;
use antwika_ports::system::System;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The next world and what applying its commands did.
#[derive(Debug, PartialEq, Eq)]
struct TickOutcome {
    world: World,
    report: antwika_domain::world::ApplyReport,
}

/// Ticks a copy of `world`.
fn run_tick(
    world: &World,
    schedule: &Schedule,
    compute: Option<&dyn antwika_ports::compute::Compute>,
) -> Result<TickOutcome, TickError> {
    let mut next = world.clone();
    let report = tick(&mut next, schedule, compute)?;
    Ok(TickOutcome {
        world: next,
        report,
    })
}

#[test]
fn a_failed_tick_leaves_the_world_as_it_was() {
    let mut world = world(
        3,
        vec![
            config("count", Placement::Cpu, Threads::Auto),
            config("fail", Placement::Cpu, Threads::Auto),
        ],
    );
    let before = world.clone();
    assert!(tick(&mut world, &schedule(&before), None).is_err());
    assert_eq!(world, before);
}

fn config(name: &str, run_on: Placement, threads: Threads) -> SystemConfig {
    SystemConfig {
        name: name.into(),
        run_on,
        threads,
        config: BTreeMap::from([("step".to_string(), 3)]),
    }
}

/// A world with `n` entities that each have `A`, `B`, `C` and `Count`.
fn world(n: u32, systems: Vec<SystemConfig>) -> World {
    let mut world = World::new(
        vec![
            schema("A", &[FieldKind::U32]),
            schema("B", &[FieldKind::U32]),
            schema("C", &[FieldKind::U32]),
            schema("Count", &[FieldKind::U32]),
            schema("Marker", &[]),
        ],
        1,
    )
    .unwrap();
    for i in 0..n {
        world
            .spawn(vec![
                (0, vec![i]),
                (1, vec![0]),
                (2, vec![0]),
                (3, vec![i * 10]),
                (4, vec![]),
            ])
            .unwrap();
    }
    world.set_systems(systems).unwrap();
    world
}

fn systems() -> Vec<Arc<dyn System>> {
    vec![
        Arc::new(Copy(descriptor(
            "copy",
            &["A"],
            &["B", "C"],
            Some("copy-wgsl"),
        ))),
        Arc::new(Counter(descriptor("count", &[], &["Count"], None))),
        Arc::new(Spawner(descriptor("spawn", &[], &[], None))),
        Arc::new(Failing(descriptor("fail", &[], &[], None))),
        Arc::new(Panicking(descriptor("panic", &[], &[], None))),
        Arc::new(Copy(descriptor("marker", &["A"], &["Marker"], None))),
        Arc::new(Copy(descriptor("gpu-fail", &["A"], &["A"], Some("fail")))),
    ]
}

fn schedule(world: &World) -> Schedule {
    wire(world, &systems()).unwrap()
}

fn hash(world: &World) -> SnapshotHash {
    SnapshotHash::of(&encode(world))
}

#[test]
fn every_system_reads_tick_n_and_writes_tick_n_plus_one() {
    let world = world(
        3,
        vec![
            config("copy", Placement::Cpu, Threads::Count(1)),
            config("count", Placement::Cpu, Threads::Auto),
        ],
    );
    let outcome = run_tick(&world, &schedule(&world), None).unwrap();
    let next = outcome.world;
    assert_eq!(next.tick(), 1);
    assert_eq!(next.sets()[1].values(), &[1, 2, 3]);
    assert_eq!(next.sets()[2].values(), &[1, 2, 3]);
    assert_eq!(next.sets()[3].values(), &[3, 13, 23]);
    assert_eq!(world.sets()[3].values(), &[0, 10, 20]);
}

#[test]
fn threads_chunks_and_order_do_not_change_the_result() {
    let systems = vec![
        config("copy", Placement::Cpu, Threads::Auto),
        config("count", Placement::Cpu, Threads::Auto),
    ];
    let world = world(1000, systems);
    let base = schedule(&world);
    let one = run_ticks(
        world.clone(),
        &base.clone().threaded(Threads::Count(1)),
        None,
        5,
    )
    .unwrap();
    let many = run_ticks(
        world.clone(),
        &base.clone().threaded(Threads::Count(7)).with_min_chunk(10),
        None,
        5,
    )
    .unwrap();
    let reversed = run_ticks(
        world,
        &base
            .reversed()
            .threaded(Threads::Count(3))
            .with_min_chunk(1),
        None,
        5,
    )
    .unwrap();
    assert_eq!(hash(&one), hash(&many));
    assert_eq!(hash(&one), hash(&reversed));
}

#[test]
fn marker_writes_are_not_split() {
    let world = world(
        50,
        vec![config("marker", Placement::Cpu, Threads::Count(4))],
    );
    let schedule = schedule(&world).with_min_chunk(1);
    assert!(run_tick(&world, &schedule, None).is_ok());
}

#[test]
fn applies_commands_from_input_after_the_tick() {
    let mut world = world(0, vec![config("spawn", Placement::Cpu, Threads::Auto)]);
    world.push_inputs([InputEvent {
        tick: 0,
        kind: 0,
        words: vec![42],
    }]);
    let outcome = run_tick(&world, &schedule(&world), None).unwrap();
    assert_eq!(outcome.report.applied, 1);
    assert_eq!(outcome.world.sets()[0].values(), &[42]);
}

#[test]
fn runs_gpu_placed_systems_through_compute() {
    let world = world(2, vec![config("copy", Placement::Gpu, Threads::Auto)]);
    let compute = FakeCompute(Arc::new(Copy(descriptor(
        "copy",
        &["A"],
        &["B", "C"],
        None,
    ))));
    let gpu = run_tick(&world, &schedule(&world), Some(&compute))
        .unwrap()
        .world;
    let cpu = run_tick(&world, &schedule(&world).placed(Placement::Cpu), None)
        .unwrap()
        .world;
    assert_eq!(hash(&gpu), hash(&cpu));
    assert_eq!(
        run_tick(&world, &schedule(&world), None),
        Err(TickError::NoCompute("copy".into()))
    );
}

#[test]
fn reports_failures() {
    let world = world(1, vec![config("fail", Placement::Cpu, Threads::Auto)]);
    assert_eq!(
        run_tick(&world, &schedule(&world), None),
        Err(TickError::Kernel {
            system: "fail".into(),
            error: antwika_ports::system::KernelError("broken".into())
        })
    );
    assert!(run_ticks(world.clone(), &schedule(&world), None, 2).is_err());
    let world = self::world(1, vec![config("gpu-fail", Placement::Gpu, Threads::Auto)]);
    let compute = FakeCompute(Arc::new(Failing(descriptor("x", &[], &[], None))));
    assert_eq!(
        run_tick(&world, &schedule(&world), Some(&compute)),
        Err(TickError::Compute {
            system: "gpu-fail".into(),
            error: antwika_ports::compute::ComputeError("no device".into())
        })
    );
    let world = self::world(1, vec![config("copy", Placement::Gpu, Threads::Auto)]);
    assert!(matches!(
        run_tick(&world, &schedule(&world), Some(&compute)),
        Err(TickError::Compute { .. })
    ));
    let other = World::new(vec![], 0).unwrap();
    assert_eq!(
        run_tick(&other, &schedule(&world), None),
        Err(TickError::ScheduleMismatch)
    );
}

#[test]
#[should_panic(expected = "kernel panicked")]
fn a_panicking_kernel_on_another_thread_panics_the_tick() {
    let world = world(
        100,
        vec![config("panic", Placement::Cpu, Threads::Count(4))],
    );
    let schedule = wire(
        &world,
        &[Arc::new(Panicking(descriptor("panic", &[], &["Count"], None))) as Arc<dyn System>],
    )
    .unwrap()
    .with_min_chunk(1);
    let _ = run_tick(&world, &schedule, None);
}

#[test]
fn several_systems_contribute_to_a_merged_component() {
    use antwika_domain::schema::{FieldSchema, Merge};
    let field = |name: &str, kind, merge| FieldSchema {
        name: name.into(),
        kind,
        merge: Some(merge),
        conserved: false,
    };
    let push = antwika_domain::schema::ComponentSchema {
        name: "Push".into(),
        version: 1,
        fields: vec![
            field("x", FieldKind::I32, Merge::Sum),
            field("hit", FieldKind::Bool, Merge::Any),
        ],
    };
    let mut world = World::new(vec![push], 0).unwrap();
    for _ in 0..2 {
        // Last tick's values do not carry over.
        world.spawn(vec![(0, vec![99, 0])]).unwrap();
    }
    let step = |name: &str, step: i64| SystemConfig {
        name: name.into(),
        config: BTreeMap::from([("step".to_string(), step)]),
        ..SystemConfig::default()
    };
    world
        .set_systems(vec![step("one", 3), step("two", 4)])
        .unwrap();
    let loaded: Vec<Arc<dyn System>> = vec![
        Arc::new(Counter(descriptor("one", &[], &["Push"], None))),
        Arc::new(Counter(descriptor("two", &[], &["Push"], None))),
    ];
    let schedule = wire(&world, &loaded).unwrap();
    let next = run_tick(&world, &schedule, None).unwrap().world;
    // Each counted up from nothing: 3 and 4 sum to 7, and either hit.
    assert_eq!(next.set(0).unwrap().values(), &[7, 1, 7, 1]);
}

#[test]
fn a_tick_that_makes_or_loses_a_conserved_quantity_fails() {
    use antwika_domain::schema::{ComponentSchema, FieldSchema};
    let energy = ComponentSchema {
        name: "Energy".into(),
        version: 1,
        fields: ["amount", "charge"]
            .into_iter()
            .zip([FieldKind::U32, FieldKind::I32])
            .map(|(name, kind)| FieldSchema {
                name: name.into(),
                kind,
                merge: None,
                conserved: true,
            })
            .collect(),
    };
    let mut world = World::new(vec![energy], 0).unwrap();
    for _ in 0..2 {
        world
            .spawn(vec![(0, vec![5, (-3i32).cast_unsigned()])])
            .unwrap();
    }
    let step = |step: i64| SystemConfig {
        name: "count".into(),
        config: BTreeMap::from([("step".to_string(), step)]),
        ..SystemConfig::default()
    };
    let loaded: Vec<Arc<dyn System>> = vec![Arc::new(Counter(descriptor(
        "count",
        &[],
        &["Energy"],
        None,
    )))];
    // Counting by nothing keeps the total; counting up makes energy.
    world.set_systems(vec![step(0)]).unwrap();
    let schedule = wire(&world, &loaded).unwrap();
    assert!(run_tick(&world, &schedule, None).is_ok());
    world.set_systems(vec![step(1)]).unwrap();
    let schedule = wire(&world, &loaded).unwrap();
    let mut changed = world.clone();
    assert_eq!(
        tick(&mut changed, &schedule, None),
        Err(TickError::Unconserved {
            component: "Energy".into(),
            field: "amount".into(),
            before: 10,
            after: 12,
        })
    );
    assert_eq!(changed, world, "left as it was");
}

#[test]
fn systems_run_every_so_many_ticks_and_rest_in_between() {
    use antwika_domain::schema::{ComponentSchema, FieldSchema, Merge};
    let push = ComponentSchema {
        name: "Push".into(),
        version: 1,
        fields: vec![FieldSchema {
            name: "x".into(),
            kind: FieldKind::U32,
            merge: Some(Merge::Sum),
            conserved: false,
        }],
    };
    let mut world = World::new(vec![push, schema("Tally", &[FieldKind::U32])], 0).unwrap();
    world.spawn(vec![(0, vec![0]), (1, vec![10])]).unwrap();
    let every = |name: &str, step: i64, every: i64, phase: i64| SystemConfig {
        name: name.into(),
        config: BTreeMap::from([
            ("step".to_string(), step),
            ("every".to_string(), every),
            ("phase".to_string(), phase),
        ]),
        ..SystemConfig::default()
    };
    world
        .set_systems(vec![
            every("one", 3, 2, 0),
            every("two", 4, 3, 1),
            every("tally", 1, 2, 0),
        ])
        .unwrap();
    let loaded: Vec<Arc<dyn System>> = vec![
        Arc::new(Counter(descriptor("one", &[], &["Push"], None))),
        Arc::new(Counter(descriptor("two", &[], &["Push"], None))),
        Arc::new(Counter(descriptor("tally", &[], &["Tally"], None))),
    ];
    let schedule = wire(&world, &loaded).unwrap();
    let mut pushes = Vec::new();
    for _ in 0..6 {
        tick(&mut world, &schedule, None).unwrap();
        pushes.push(world.set(0).unwrap().values()[0]);
    }
    // One pushes on even ticks, two on ticks 1 and 4; on ticks neither
    // runs, nothing pushes.
    assert_eq!(pushes, [3, 4, 3, 0, 7, 0]);
    // The tally kept its count between its runs at ticks 0, 2 and 4.
    assert_eq!(world.set(1).unwrap().values(), &[13]);
}

#[test]
fn a_timed_tick_counts_each_system_and_the_commands_and_does_as_a_tick_does() {
    let world = world(3, vec![config("count", Placement::Cpu, Threads::Auto)]);
    let schedule = schedule(&world);
    let mut timed = world.clone();
    let mut timings = Timings::default();
    tick_timed(&mut timed, &schedule, None, &mut timings).unwrap();
    tick_timed(&mut timed, &schedule, None, &mut timings).unwrap();
    assert_eq!(
        timed,
        run_tick(
            &run_tick(&world, &schedule, None).unwrap().world,
            &schedule,
            None
        )
        .unwrap()
        .world
    );
    let ranked = timings.ranked();
    let runs = |name: &str| {
        ranked
            .iter()
            .find(|(at, ..)| *at == name)
            .map(|&(_, _, runs)| runs)
    };
    assert_eq!(
        (runs("count"), runs("(commands)"), runs("(conserve)")),
        (Some(2), Some(2), Some(2))
    );
}

#[test]
fn systems_run_side_by_side_come_out_as_one_by_one() {
    let world = world(
        8,
        vec![
            config("count", Placement::Cpu, Threads::Auto),
            config("copy", Placement::Cpu, Threads::Auto),
        ],
    );
    let alone = schedule(&world);
    let together = schedule(&world).with_parallel_from(0);
    let mut one = world.clone();
    let mut other = world;
    for _ in 0..3 {
        tick(&mut one, &alone, None).unwrap();
        tick(&mut other, &together, None).unwrap();
    }
    assert_eq!(one, other);
}

#[test]
fn a_system_that_names_its_own_chunk_is_split_so_and_comes_out_the_same() {
    let whole = world(8, vec![config("count", Placement::Cpu, Threads::Count(4))]);
    let mut chunked_config = config("count", Placement::Cpu, Threads::Count(4));
    chunked_config.config.insert("chunk".to_string(), 1);
    let chunked = world(8, vec![chunked_config]);
    let (mut one, mut other) = (whole.clone(), chunked.clone());
    for _ in 0..3 {
        tick(&mut one, &schedule(&whole), None).unwrap();
        tick(&mut other, &schedule(&chunked), None).unwrap();
    }
    let counts = |world: &World| world.set(3).unwrap().values().to_vec();
    assert_eq!(counts(&one), counts(&other));
}

#[test]
fn a_tick_worked_out_in_pieces_comes_out_as_one_worked_out_at_once() {
    // D-462: two systems, so two pieces: stepped once the tick is still
    // under way, the world as it was; stepped again it is worked out,
    // and applied it is the tick done at once, its commands and timings
    // with it.
    let world = world(
        3,
        vec![
            config("copy", Placement::Cpu, Threads::Count(1)),
            config("count", Placement::Cpu, Threads::Auto),
            config("spawn", Placement::Cpu, Threads::Auto),
        ],
    );
    let schedule = Arc::new(schedule(&world));
    let whole = run_tick(&world, &schedule, None).unwrap();
    let shared = Arc::new(world.clone());
    let timings = Arc::new(std::sync::Mutex::new(Timings::default()));
    let mut slices = Slices::begin(
        shared.clone(),
        schedule.clone(),
        None,
        Some(timings.clone()),
    );
    let mut steps = 1;
    let worked = loop {
        if let Some(worked) = slices.step() {
            break worked.unwrap();
        }
        steps += 1;
        assert_eq!(*shared, world, "nothing changed while it is under way");
    };
    assert_eq!(steps, 4, "a piece for each system, and the end");
    drop(slices);
    let mut next = Arc::try_unwrap(shared).unwrap();
    let mut commands = Vec::new();
    let report = tick_applied(&mut next, &schedule, worked, Some(&timings), &mut commands).unwrap();
    assert_eq!((&next, report), (&whole.world, whole.report));
    assert_eq!(commands.len() as u32, whole.report.applied);
    let timings = timings.lock().unwrap();
    assert!(timings.spent.contains_key("count") && timings.spent.contains_key("(commands)"));
    // A schedule for other schemas fails at its first step.
    let other = Arc::new(World::new(vec![schema("Other", &[FieldKind::U32])], 0).unwrap());
    let mut wrong = Slices::begin(other, schedule, None, None);
    assert_eq!(
        wrong.step().map(|worked| worked.err()),
        Some(Some(TickError::ScheduleMismatch))
    );
}
