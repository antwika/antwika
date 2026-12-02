//! Canonical bytes to world.

use super::{ByteReader, FORMAT_VERSION, MAGIC, SnapshotError, section};
use crate::entity::EntityAllocator;
use crate::input::InputEvent;
use crate::schema::{ComponentSchema, FieldKind, FieldSchema, Merge};
use crate::storage::SparseSet;
use crate::system_config::{Placement, SystemConfig, Threads};
use crate::world::World;
use std::collections::{BTreeMap, BTreeSet};

/// Reads snapshot bytes back into a world. Unknown section kinds are
/// skipped, so later versions can add sections.
///
/// # Errors
///
/// Bytes that are not a valid snapshot.
pub fn decode(bytes: &[u8]) -> Result<World, SnapshotError> {
    let mut input = ByteReader::new(bytes);
    if input.take(4).map_err(|_| SnapshotError::BadMagic)? != MAGIC {
        return Err(SnapshotError::BadMagic);
    }
    let version = input.u32()?;
    if version != FORMAT_VERSION {
        return Err(SnapshotError::UnsupportedVersion(version));
    }
    let tick = input.u64()?;
    let seed = input.u64()?;
    let mut schemas: Vec<ComponentSchema> = Vec::new();
    let mut entities = EntityAllocator::new();
    let mut components: BTreeMap<String, (Vec<u32>, Vec<u32>)> = BTreeMap::new();
    let mut systems = Vec::new();
    let mut inputs = Vec::new();
    while !input.is_empty() {
        let (kind, mut body) = input.section()?;
        match kind {
            section::SCHEMAS => schemas = read_schemas(&mut body)?,
            section::ENTITIES => entities = read_entities(&mut body)?,
            section::COMPONENT => {
                let name = body.string()?;
                let schema = schemas
                    .iter()
                    .find(|schema| schema.name == name)
                    .ok_or(SnapshotError::InvalidData("component without schema"))?;
                let count = body.len()?;
                let slots = body.words(count)?;
                let words = usize::try_from(schema.words()).unwrap_or(usize::MAX);
                let values =
                    body.words(count.checked_mul(words).ok_or(SnapshotError::Truncated)?)?;
                components.insert(name, (slots, values));
            }
            section::SYSTEMS => systems = read_systems(&mut body)?,
            section::INPUTS => inputs = read_inputs(&mut body)?,
            _ => {}
        }
    }
    let mut sorted = schemas.clone();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let sets = sorted
        .iter()
        .map(|schema| {
            let (slots, values) = components.remove(&schema.name).unwrap_or_default();
            SparseSet::from_parts(schema.words(), slots, values)
                .map_err(|_| SnapshotError::InvalidData("component storage"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    World::from_parts(tick, seed, sorted, entities, sets, systems, inputs)
        .map_err(SnapshotError::World)
}

fn read_schemas(body: &mut ByteReader<'_>) -> Result<Vec<ComponentSchema>, SnapshotError> {
    (0..body.len()?)
        .map(|_| {
            let name = body.string()?;
            let version = body.u32()?;
            let fields = (0..body.len()?)
                .map(|_| {
                    let name = body.string()?;
                    let code = body.u32()?;
                    let kind = FieldKind::from_code(code & 0xff)
                        .ok_or(SnapshotError::InvalidData("field kind"))?;
                    let merge = match code >> 8 & 0xff {
                        0 => None,
                        rule => Some(
                            Merge::from_code(rule).ok_or(SnapshotError::InvalidData("merge"))?,
                        ),
                    };
                    Ok(FieldSchema {
                        name,
                        kind,
                        merge,
                        conserved: code >> 16 == 1,
                    })
                })
                .collect::<Result<_, SnapshotError>>()?;
            Ok(ComponentSchema {
                name,
                version,
                fields,
            })
        })
        .collect()
}

fn read_entities(body: &mut ByteReader<'_>) -> Result<EntityAllocator, SnapshotError> {
    let count = body.len()?;
    let generations = body.words(count)?;
    let free_count = body.len()?;
    let free: BTreeSet<u32> = body.words(free_count)?.into_iter().collect();
    EntityAllocator::from_parts(generations, free)
        .map_err(|_| SnapshotError::InvalidData("free slot out of range"))
}

fn read_systems(body: &mut ByteReader<'_>) -> Result<Vec<SystemConfig>, SnapshotError> {
    (0..body.len()?)
        .map(|_| {
            let name = body.string()?;
            let run_on =
                Placement::from_code(body.u32()?).ok_or(SnapshotError::InvalidData("placement"))?;
            let threads = Threads::from_code(body.u32()?);
            let config = (0..body.len()?)
                .map(|_| Ok((body.string()?, body.i64()?)))
                .collect::<Result<_, SnapshotError>>()?;
            Ok(SystemConfig {
                name,
                run_on,
                threads,
                config,
            })
        })
        .collect()
}

fn read_inputs(body: &mut ByteReader<'_>) -> Result<Vec<InputEvent>, SnapshotError> {
    (0..body.len()?)
        .map(|_| {
            let tick = body.u64()?;
            let kind = body.u32()?;
            let count = body.len()?;
            Ok(InputEvent {
                tick,
                kind,
                words: body.words(count)?,
            })
        })
        .collect()
}
