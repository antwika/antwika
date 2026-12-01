//! Text reports of states and their differences.

use antwika_domain::snapshot::{SnapshotHash, encode};
use antwika_domain::world::World;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// A slot whose value differs: before and after, or absent.
type Change<'a> = (u32, Option<&'a [u32]>, Option<&'a [u32]>);

/// The most differing slots listed per component.
const EXAMPLES: usize = 5;

/// Describes a state.
#[must_use]
pub fn show(world: &World) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "tick      {}", world.tick());
    let _ = writeln!(out, "seed      {}", world.seed());
    let _ = writeln!(out, "hash      {}", SnapshotHash::of(&encode(world)));
    let _ = writeln!(
        out,
        "entities  {} alive, {} slots",
        world.entities().alive_count(),
        world.entities().generations().len()
    );
    let _ = writeln!(out, "components");
    for (schema, set) in world.schemas().iter().zip(world.sets()) {
        let _ = writeln!(
            out,
            "  {:<16} v{} {:>8} values, {} words each",
            schema.name,
            schema.version,
            set.len(),
            set.words()
        );
    }
    let _ = writeln!(out, "systems");
    for system in world.systems() {
        let config: Vec<String> = system
            .config
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        let _ = writeln!(
            out,
            "  {:<16} {:?} {:?} {}",
            system.name,
            system.run_on,
            system.threads,
            config.join(" ")
        );
    }
    let _ = writeln!(out, "inputs    {} pending", world.inputs().len());
    out
}

/// Describes how `b` differs from `a`.
#[must_use]
pub fn diff(a: &World, b: &World) -> String {
    let mut out = String::new();
    if a.tick() != b.tick() {
        let _ = writeln!(out, "tick: {} -> {}", a.tick(), b.tick());
    }
    if a.seed() != b.seed() {
        let _ = writeln!(out, "seed: {} -> {}", a.seed(), b.seed());
    }
    if a.entities() != b.entities() {
        let _ = writeln!(
            out,
            "entities: {} -> {} alive",
            a.entities().alive_count(),
            b.entities().alive_count()
        );
    }
    let names: BTreeSet<&str> = a
        .schemas()
        .iter()
        .chain(b.schemas())
        .map(|s| s.name.as_str())
        .collect();
    for name in names {
        let (Some(x), Some(y)) = (a.component_id(name), b.component_id(name)) else {
            let _ = writeln!(
                out,
                "{name}: only in {}",
                if a.component_id(name).is_some() {
                    "the first"
                } else {
                    "the second"
                }
            );
            continue;
        };
        let (x, y) = (&a.sets()[x as usize], &b.sets()[y as usize]);
        let slots: BTreeSet<u32> = x.slots().iter().chain(y.slots()).copied().collect();
        let changed: Vec<Change<'_>> = slots
            .into_iter()
            .map(|slot| (slot, x.get(slot), y.get(slot)))
            .filter(|(_, before, after)| before != after)
            .collect();
        if changed.is_empty() {
            continue;
        }
        let _ = writeln!(out, "{name}: {} values differ", changed.len());
        for (slot, before, after) in changed.iter().take(EXAMPLES) {
            let _ = writeln!(
                out,
                "  slot {slot}: {} -> {}",
                words(*before),
                words(*after)
            );
        }
        if changed.len() > EXAMPLES {
            let _ = writeln!(out, "  ...");
        }
    }
    if a.systems() != b.systems() {
        let _ = writeln!(out, "systems differ");
    }
    if out.is_empty() {
        out.push_str("no differences\n");
    }
    out
}

fn words(value: Option<&[u32]>) -> String {
    value.map_or_else(|| "absent".into(), |words| format!("{words:?}"))
}
