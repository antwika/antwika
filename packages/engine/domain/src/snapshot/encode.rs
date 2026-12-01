//! World to canonical bytes.

use super::{ByteWriter, FORMAT_VERSION, MAGIC, section};
use crate::world::World;

/// Writes a world as canonical snapshot bytes (D-37). Equal worlds give
/// equal bytes, so the bytes' hash identifies the state.
#[must_use]
pub fn encode(world: &World) -> Vec<u8> {
    let mut out = ByteWriter::default();
    out.raw(&MAGIC);
    out.u32(FORMAT_VERSION);
    out.u64(world.tick());
    out.u64(world.seed());
    out.section(section::SCHEMAS, |body| {
        body.len(world.schemas().len());
        world
            .schemas()
            .iter()
            .for_each(|schema| schema.encode(body));
    });
    out.section(section::ENTITIES, |body| {
        let entities = world.entities();
        body.len(entities.generations().len());
        body.words(entities.generations());
        let free: Vec<u32> = entities.free_slots().collect();
        body.len(free.len());
        body.words(&free);
    });
    for (schema, set) in world.schemas().iter().zip(world.sets()) {
        out.section(section::COMPONENT, |body| {
            body.string(&schema.name);
            body.len(set.len());
            body.words(set.slots());
            body.words(set.values());
        });
    }
    out.section(section::SYSTEMS, |body| {
        body.len(world.systems().len());
        for system in world.systems() {
            body.string(&system.name);
            body.u32(system.run_on.code());
            body.u32(system.threads.code());
            body.len(system.config.len());
            for (key, value) in &system.config {
                body.string(key);
                body.i64(*value);
            }
        }
    });
    out.section(section::INPUTS, |body| {
        body.len(world.inputs().len());
        for event in world.inputs() {
            body.u64(event.tick);
            body.u32(event.kind);
            body.len(event.words.len());
            body.words(&event.words);
        }
    });
    out.into_bytes()
}
