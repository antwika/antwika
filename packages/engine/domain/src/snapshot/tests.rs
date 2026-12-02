use super::*;
use crate::entity::Entity;
use crate::input::InputEvent;
use crate::schema::{ComponentSchema, FieldKind, FieldSchema};
use crate::system_config::{Placement, SystemConfig, Threads};
use crate::world::World;
use crate::world::WorldError;

fn world() -> World {
    let schema = |name: &str, kind| ComponentSchema {
        name: name.into(),
        version: 2,
        fields: vec![FieldSchema {
            name: "value".into(),
            kind,
            merge: None,
            conserved: false,
        }],
    };
    let mut world = World::new(
        vec![
            schema("Level", FieldKind::Bool),
            schema("Link", FieldKind::Entity),
        ],
        99,
    )
    .unwrap();
    let a = world.spawn(vec![(0, vec![1])]).unwrap();
    world
        .spawn(vec![
            (0, vec![0]),
            (1, Entity::new(a.slot, a.generation).to_words().to_vec()),
        ])
        .unwrap();
    let doomed = world.spawn(vec![]).unwrap();
    world.apply(vec![crate::command::Command::Despawn(doomed)]);
    world
        .set_systems(vec![SystemConfig {
            name: "nand".into(),
            run_on: Placement::Gpu,
            threads: Threads::Count(3),
            config: [("period".to_string(), -60)].into_iter().collect(),
        }])
        .unwrap();
    world.push_inputs([InputEvent {
        tick: 5,
        kind: 2,
        words: vec![7, 8],
    }]);
    world.advance();
    world
}

#[test]
fn round_trips_exactly() {
    let world = world();
    let bytes = encode(&world);
    assert_eq!(decode(&bytes), Ok(world.clone()));
    assert_eq!(encode(&decode(&bytes).unwrap()), bytes);
}

#[test]
fn equal_worlds_have_equal_hashes() {
    assert_eq!(
        SnapshotHash::of(&encode(&world())),
        SnapshotHash::of(&encode(&world()))
    );
    let mut changed = world();
    changed.sets_mut()[0].values_mut()[0] = 0;
    assert_ne!(
        SnapshotHash::of(&encode(&world())),
        SnapshotHash::of(&encode(&changed))
    );
}

#[test]
fn texture_round_trips_exactly() {
    let bytes = encode(&world());
    let texture = to_texture(&bytes).unwrap();
    assert_eq!(texture.width, TEXTURE_WIDTH);
    assert_eq!(
        texture.rgba.len(),
        (texture.width * texture.height * 4) as usize
    );
    assert_eq!(from_texture(&texture), Ok(bytes));
}

#[test]
fn texture_handles_empty_sections_and_long_tables() {
    let mut bytes = encode(&world());
    let mut extra = ByteWriter::default();
    for _ in 0..400 {
        extra.section(77, |_| {});
    }
    bytes.extend_from_slice(extra.bytes());
    let texture = to_texture(&bytes).unwrap();
    assert_eq!(from_texture(&texture), Ok(bytes));
}

#[test]
fn skips_unknown_sections() {
    let mut bytes = encode(&world());
    let mut extra = ByteWriter::default();
    extra.section(77, |body| body.u32(1));
    bytes.extend_from_slice(extra.bytes());
    assert_eq!(decode(&bytes), Ok(world()));
}

#[test]
fn refuses_bad_snapshots() {
    let good = encode(&world());
    assert_eq!(decode(b"AN"), Err(SnapshotError::BadMagic));
    assert_eq!(decode(b"NOPE"), Err(SnapshotError::BadMagic));
    let mut version = good.clone();
    version[4] = 9;
    assert_eq!(decode(&version), Err(SnapshotError::UnsupportedVersion(9)));
    assert_eq!(
        decode(&good[..good.len() - 1]),
        Err(SnapshotError::Truncated)
    );

    let header = &good[..HEADER_LEN];
    let with = |kind, body: &dyn Fn(&mut ByteWriter)| {
        let mut out = ByteWriter::default();
        out.raw(header);
        out.section(kind, |b| body(b));
        decode(out.bytes())
    };
    assert_eq!(
        with(section::COMPONENT, &|b| b.string("Ghost")),
        Err(SnapshotError::InvalidData("component without schema"))
    );
    assert_eq!(
        with(section::SCHEMAS, &|b| {
            b.u32(1);
            b.string("A");
            b.u32(1);
            b.u32(1);
            b.string("f");
            b.u32(99);
        }),
        Err(SnapshotError::InvalidData("field kind"))
    );
    assert_eq!(
        with(section::SCHEMAS, &|b| {
            b.u32(1);
            b.string("A");
            b.u32(1);
            b.u32(1);
            b.string("f");
            b.u32(9 << 8);
        }),
        Err(SnapshotError::InvalidData("merge"))
    );
    assert_eq!(
        with(section::ENTITIES, &|b| {
            b.u32(0);
            b.u32(1);
            b.u32(5);
        }),
        Err(SnapshotError::InvalidData("free slot out of range"))
    );
    assert_eq!(
        with(section::SYSTEMS, &|b| {
            b.u32(1);
            b.string("s");
            b.u32(9);
        }),
        Err(SnapshotError::InvalidData("placement"))
    );
    assert_eq!(
        with(section::SYSTEMS, &|b| {
            b.u32(1);
            b.string("s");
            b.u32(0);
            b.u32(0);
            b.u32(1);
        }),
        Err(SnapshotError::Truncated)
    );
    assert_eq!(
        with(section::SYSTEMS, &|b| {
            b.u32(2);
            for _ in 0..2 {
                b.string("s");
                b.u32(0);
                b.u32(0);
                b.u32(0);
            }
        }),
        Err(SnapshotError::World(WorldError::DuplicateSystem(
            "s".into()
        )))
    );

    let mut out = ByteWriter::default();
    out.raw(header);
    out.section(section::SCHEMAS, |b| {
        b.u32(1);
        b.string("A");
        b.u32(1);
        b.u32(0);
    });
    out.section(section::COMPONENT, |b| {
        b.string("A");
        b.u32(2);
        b.words(&[3, 1]);
    });
    assert_eq!(
        decode(out.bytes()),
        Err(SnapshotError::InvalidData("component storage"))
    );
}

#[test]
fn refuses_bad_textures() {
    let texture = to_texture(&encode(&world())).unwrap();
    let mut magic = texture.clone();
    magic.rgba[0] = b'X';
    assert_eq!(from_texture(&magic), Err(SnapshotError::BadMagic));
    let mut version = texture.clone();
    version.rgba[4] = 9;
    assert_eq!(
        from_texture(&version),
        Err(SnapshotError::UnsupportedVersion(9))
    );
    let mut width = texture.clone();
    width.width = 3;
    assert_eq!(
        from_texture(&width),
        Err(SnapshotError::InvalidData("texture width"))
    );
    let mut short = texture.clone();
    short.rgba.truncate(4096);
    assert_eq!(from_texture(&short), Err(SnapshotError::Truncated));
    let mut header = texture;
    header.rgba[12] = 5;
    assert_eq!(
        from_texture(&header),
        Err(SnapshotError::InvalidData("texture header"))
    );
    assert_eq!(to_texture(b"short"), Err(SnapshotError::Truncated));
}

#[test]
fn merged_schemas_round_trip() {
    let push = ComponentSchema {
        name: "Push".into(),
        version: 1,
        fields: vec![FieldSchema {
            name: "x".into(),
            kind: FieldKind::Fx,
            merge: Some(crate::schema::Merge::Sum),
            conserved: false,
        }],
    };
    let mut world = World::new(vec![push], 1).unwrap();
    world.spawn(vec![(0, vec![5])]).unwrap();
    assert_eq!(decode(&encode(&world)).unwrap(), world);
}

#[test]
fn conserved_schemas_round_trip_and_hash_apart() {
    let energy = |conserved| ComponentSchema {
        name: "Energy".into(),
        version: 1,
        fields: vec![FieldSchema {
            name: "amount".into(),
            kind: FieldKind::U32,
            merge: None,
            conserved,
        }],
    };
    let mut world = World::new(vec![energy(true)], 1).unwrap();
    world.spawn(vec![(0, vec![5])]).unwrap();
    assert_eq!(decode(&encode(&world)).unwrap(), world);
    assert_ne!(energy(true).hash(), energy(false).hash());
}
