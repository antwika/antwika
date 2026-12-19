use super::*;
use crate::fakes::schema;
use antwika_domain::entity::Entity;
use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
use antwika_domain::system_config::SystemConfig;
use antwika_domain::template::{
    Repeat, SignalRef, Template, TemplateEntity, TemplateInstance, Value,
};
use antwika_domain::world::WorldError;
use std::collections::BTreeMap;

fn schemas() -> Vec<ComponentSchema> {
    vec![
        ComponentSchema {
            name: "Gate".into(),
            version: 1,
            fields: vec![
                FieldSchema {
                    name: "a".into(),
                    kind: FieldKind::Entity,
                    merge: None,
                    conserved: false,
                },
                FieldSchema {
                    name: "b".into(),
                    kind: FieldKind::Entity,
                    merge: None,
                    conserved: false,
                },
            ],
        },
        ComponentSchema {
            name: "Pos".into(),
            version: 1,
            fields: vec![
                FieldSchema {
                    name: "x".into(),
                    kind: FieldKind::I32,
                    merge: None,
                    conserved: false,
                },
                FieldSchema {
                    name: "y".into(),
                    kind: FieldKind::I32,
                    merge: None,
                    conserved: false,
                },
            ],
        },
        ComponentSchema {
            name: "Misc".into(),
            version: 1,
            fields: vec![
                FieldSchema {
                    name: "u".into(),
                    kind: FieldKind::U32,
                    merge: None,
                    conserved: false,
                },
                FieldSchema {
                    name: "i".into(),
                    kind: FieldKind::I32,
                    merge: None,
                    conserved: false,
                },
                FieldSchema {
                    name: "b".into(),
                    kind: FieldKind::Bool,
                    merge: None,
                    conserved: false,
                },
                FieldSchema {
                    name: "f".into(),
                    kind: FieldKind::Fx,
                    merge: None,
                    conserved: false,
                },
            ],
        },
    ]
}

fn fields(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn entity(
    id: &str,
    at: (i32, i32),
    components: &[(&str, BTreeMap<String, Value>)],
) -> TemplateEntity {
    TemplateEntity {
        id: id.into(),
        at,
        components: components
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    }
}

fn sig(signal: SignalRef) -> Value {
    Value::Signal(signal)
}

fn input(name: &str) -> SignalRef {
    SignalRef::Input(name.into())
}

/// A gate whose inputs are template inputs, positioned by its origin.
fn gate() -> Template {
    Template {
        name: "gate".into(),
        inputs: vec!["a".into(), "b".into()],
        outputs: BTreeMap::from([("out".into(), SignalRef::Entity("g".into()))]),
        entities: vec![entity(
            "g",
            (1, 0),
            &[
                (
                    "Gate",
                    fields(&[("a", sig(input("a"))), ("b", sig(input("b")))]),
                ),
                ("Pos", fields(&[("x", Value::X(0)), ("y", Value::Y(0))])),
            ],
        )],
        instances: vec![],
        settings: BTreeMap::new(),
    }
}

fn instance(
    id: &str,
    template: &str,
    at: (i32, i32),
    inputs: &[(&str, SignalRef)],
) -> TemplateInstance {
    TemplateInstance {
        id: id.into(),
        template: template.into(),
        at,
        inputs: inputs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        repeat: None,
        set: BTreeMap::new(),
    }
}

/// Two gates wired in a loop: each reads the other's output.
fn latch() -> Template {
    Template {
        name: "latch".into(),
        inputs: vec!["set".into()],
        outputs: BTreeMap::from([("q".into(), SignalRef::Out("p".into(), "out".into()))]),
        entities: vec![],
        instances: vec![
            instance(
                "p",
                "gate",
                (0, 0),
                &[
                    ("a", input("set")),
                    ("b", SignalRef::Out("n".into(), "out".into())),
                ],
            ),
            instance(
                "n",
                "gate",
                (0, 1),
                &[
                    ("a", SignalRef::Out("p".into(), "out".into())),
                    ("b", SignalRef::None),
                ],
            ),
        ],
        settings: BTreeMap::new(),
    }
}

fn root(entities: Vec<TemplateEntity>, instances: Vec<TemplateInstance>) -> Template {
    Template {
        name: "world".into(),
        entities,
        instances,
        ..Template::default()
    }
}

fn build(templates: &[Template]) -> Result<antwika_domain::world::World, BuildError> {
    build_world(schemas(), templates, "world", 5, vec![])
}

fn gate_inputs(world: &antwika_domain::world::World, slot: u32) -> (Entity, Entity) {
    let value = world.sets()[0].get(slot).unwrap();
    (
        Entity::from_words([value[0], value[1]]),
        Entity::from_words([value[2], value[3]]),
    )
}

#[test]
fn spawns_depth_first_and_resolves_signals_across_instances() {
    let world = build(&[
        gate(),
        latch(),
        root(
            vec![entity(
                "switch",
                (9, 9),
                &[("Pos", fields(&[("x", Value::X(0)), ("y", Value::Y(0))]))],
            )],
            vec![instance(
                "l",
                "latch",
                (10, 20),
                &[("set", SignalRef::Entity("switch".into()))],
            )],
        ),
    ])
    .unwrap();
    assert_eq!(world.seed(), 5);
    assert_eq!(world.entities().alive_count(), 3);
    // Slot 0 is the switch, 1 is l/p, 2 is l/n.
    assert_eq!(
        gate_inputs(&world, 1),
        (Entity::new(0, 0), Entity::new(2, 0))
    );
    assert_eq!(gate_inputs(&world, 2), (Entity::new(1, 0), Entity::NONE));
    let pos = world.component_id("Pos").unwrap();
    assert_eq!(world.sets()[pos as usize].get(2), Some(&[11, 21][..]));
}

#[test]
fn repeats_instances_in_a_grid() {
    let mut copies = instance(
        "g",
        "gate",
        (0, 0),
        &[("a", SignalRef::None), ("b", SignalRef::None)],
    );
    copies.repeat = Some(Repeat {
        columns: 2,
        rows: 3,
        step: (5, 7),
    });
    let world = build(&[gate(), root(vec![], vec![copies])]).unwrap();
    let pos = world.component_id("Pos").unwrap() as usize;
    assert_eq!(world.sets()[pos].len(), 6);
    assert_eq!(world.sets()[pos].get(5), Some(&[6, 14][..]));
}

#[test]
fn instances_set_field_values() {
    let mut copies = instance(
        "g",
        "gate",
        (0, 0),
        &[("a", SignalRef::None), ("b", SignalRef::None)],
    );
    copies.repeat = Some(Repeat {
        columns: 2,
        rows: 1,
        step: (1, 0),
    });
    copies.set = BTreeMap::from([("Pos".into(), fields(&[("y", Value::Int(9))]))]);
    let world = build(&[gate(), root(vec![], vec![copies.clone()])]).unwrap();
    let pos = world.component_id("Pos").unwrap() as usize;
    assert_eq!(world.sets()[pos].get(1), Some(&[2, 9][..]));
    copies.set = BTreeMap::from([("Misc".into(), BTreeMap::new())]);
    assert!(matches!(
        build(&[gate(), root(vec![], vec![copies])]),
        Err(BuildError::UnknownField { component, .. }) if component == "Misc"
    ));
}

#[test]
fn encodes_every_field_kind() {
    let world = build(&[root(
        vec![entity(
            "m",
            (0, 0),
            &[(
                "Misc",
                fields(&[
                    ("u", Value::Int(7)),
                    ("i", Value::Int(-2)),
                    ("b", Value::Bool(true)),
                    ("f", Value::FxBits(-1)),
                ]),
            )],
        )],
        vec![],
    )])
    .unwrap();
    let misc = world.component_id("Misc").unwrap() as usize;
    assert_eq!(
        world.sets()[misc].get(0),
        Some(&[7, (-2i32).cast_unsigned(), 1, u32::MAX][..])
    );
}

#[test]
fn refuses_bad_templates() {
    let unknown_signal = |path: &str, signal: SignalRef| {
        Err(BuildError::UnknownSignal {
            path: path.into(),
            signal: format!("{signal:?}"),
        })
    };
    assert_eq!(build(&[]), Err(BuildError::UnknownTemplate("world".into())));
    assert_eq!(
        build(&[gate(), gate()]),
        Err(BuildError::DuplicateTemplate("gate".into()))
    );

    let looping = Template {
        name: "world".into(),
        instances: vec![instance("again", "world", (0, 0), &[])],
        ..Template::default()
    };
    assert!(matches!(build(&[looping]), Err(BuildError::TooDeep(_))));

    let at_root = |signal: SignalRef| {
        root(
            vec![entity(
                "e",
                (0, 0),
                &[("Gate", fields(&[("a", sig(signal))]))],
            )],
            vec![],
        )
    };
    assert_eq!(
        build(&[at_root(SignalRef::Entity("x".into()))]),
        unknown_signal("", SignalRef::Entity("x".into()))
    );
    assert_eq!(
        build(&[at_root(input("x"))]),
        unknown_signal("", input("x"))
    );
    assert_eq!(
        build(&[at_root(SignalRef::Out("x".into(), "y".into()))]),
        unknown_signal("", SignalRef::Out("x".into(), "y".into()))
    );
    let with_child = root(
        vec![entity(
            "e",
            (0, 0),
            &[(
                "Gate",
                fields(&[("a", sig(SignalRef::Out("c".into(), "nope".into())))]),
            )],
        )],
        vec![instance("c", "gate", (0, 0), &[])],
    );
    assert_eq!(
        build(&[gate(), with_child]),
        unknown_signal("", SignalRef::Out("c".into(), "nope".into()))
    );
    let unbound = root(vec![], vec![instance("c", "gate", (0, 0), &[])]);
    assert_eq!(build(&[gate(), unbound]), unknown_signal("c", input("a")));

    let mut copies = instance("c", "gate", (0, 0), &[]);
    copies.repeat = Some(Repeat {
        columns: 1,
        rows: 1,
        step: (0, 0),
    });
    let repeated = root(
        vec![entity(
            "e",
            (0, 0),
            &[(
                "Gate",
                fields(&[("a", sig(SignalRef::Out("c".into(), "out".into())))]),
            )],
        )],
        vec![copies],
    );
    assert_eq!(
        build(&[gate(), repeated]),
        Err(BuildError::RepeatedOutput {
            path: String::new(),
            instance: "c".into()
        })
    );

    let echo = Template {
        name: "echo".into(),
        inputs: vec!["x".into()],
        outputs: BTreeMap::from([("y".into(), input("x"))]),
        ..Template::default()
    };
    let cycle = root(
        vec![entity(
            "e",
            (0, 0),
            &[(
                "Gate",
                fields(&[("a", sig(SignalRef::Out("c".into(), "y".into())))]),
            )],
        )],
        vec![instance(
            "c",
            "echo",
            (0, 0),
            &[("x", SignalRef::Out("c".into(), "y".into()))],
        )],
    );
    assert!(matches!(build(&[echo, cycle]), Err(BuildError::TooDeep(_))));
}

#[test]
fn refuses_bad_fields_and_values() {
    let one = |component: &str, field: &str, value: Value| {
        build(&[root(
            vec![entity(
                "e",
                (0, 0),
                &[(component, fields(&[(field, value)]))],
            )],
            vec![],
        )])
    };
    let bad = |component: &str, field: &str| {
        Err(BuildError::BadValue {
            path: String::new(),
            component: component.into(),
            field: field.into(),
        })
    };
    assert_eq!(
        one("Nope", "x", Value::Int(0)),
        Err(BuildError::UnknownField {
            path: String::new(),
            component: "Nope".into(),
            field: String::new()
        })
    );
    assert_eq!(
        one("Misc", "nope", Value::Int(0)),
        Err(BuildError::UnknownField {
            path: String::new(),
            component: "Misc".into(),
            field: "nope".into()
        })
    );
    assert_eq!(one("Misc", "u", Value::Int(-1)), bad("Misc", "u"));
    assert_eq!(one("Misc", "i", Value::Int(1 << 40)), bad("Misc", "i"));
    assert_eq!(one("Misc", "b", Value::Int(1)), bad("Misc", "b"));
}

#[test]
fn reports_world_errors() {
    let duplicate = vec![schema("A", &[]), schema("A", &[])];
    assert_eq!(
        build_world(duplicate, &[], "world", 0, vec![]),
        Err(BuildError::World(WorldError::DuplicateComponent(
            "A".into()
        )))
    );
    let system = SystemConfig {
        name: "s".into(),
        ..SystemConfig::default()
    };
    assert_eq!(
        build_world(vec![], &[], "world", 0, vec![system.clone(), system]),
        Err(BuildError::World(WorldError::DuplicateSystem("s".into())))
    );
}
