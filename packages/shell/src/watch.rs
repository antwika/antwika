//! Watches (D-403): what to look out for in a running world, and what to
//! do when it happens. A watch's trigger names a component, and the values
//! some of its fields must hold; it fires for each entity that comes to
//! match it, at the tick it does: a thing made, with the component and kind
//! of a thing; a dwarf taking up a task, with its mind's task. What it then
//! does: say something over the entity, for a while, and hold the world
//! still, for a while, so that the moment can be seen.
//!
//! A watch knows nothing of any game: components and fields by name, as
//! the world's schemas have them.

use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use serde::Deserialize;
use std::collections::BTreeSet;

/// What to look out for, and what to do when it is seen.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Watch {
    /// What makes it fire.
    pub when: Trigger,
    /// What it does, in order, each time it fires.
    #[serde(default)]
    pub then: Vec<Effect>,
    /// Whether it fires only the first time; else at each entity that
    /// comes to match it.
    #[serde(default)]
    pub every: bool,
}

/// What makes a watch fire.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum Trigger {
    /// An entity comes to have `component` with each of `is`, a field and
    /// the value it holds; each component of `also` with its fields so too;
    /// and, through each of `via`, a component, a field of it naming an
    /// entity, and what that entity has, the entity it names so: one that
    /// did not, at the tick before, or did not exist. What matches when the
    /// watch begins does not fire it.
    Appears {
        component: String,
        #[serde(default)]
        is: Vec<(String, i64)>,
        #[serde(default)]
        also: Vec<Has>,
        #[serde(default)]
        via: Vec<(String, String, Vec<Has>)>,
    },
}

/// A component an entity has, and the value each of some of its fields
/// holds.
pub type Has = (String, Vec<(String, i64)>);

/// What a watch does when it fires.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum Effect {
    /// Shows `text` over the entity that fired it, for `seconds` of real
    /// time; `lasting`, for as long as the entity matches the trigger
    /// too, and `seconds` from when it no longer does. A `\n` in it
    /// begins a new line.
    Say {
        text: String,
        seconds: f32,
        #[serde(default)]
        lasting: bool,
    },
    /// Holds the world still for `seconds` of real time.
    Pause { seconds: f32 },
}

/// A watch that fired, and at what.
#[derive(Clone, Debug, PartialEq)]
pub struct Fired {
    /// Which watch it was, by its place in the list.
    pub watch: usize,
    /// The entity that came to match it.
    pub entity: Entity,
    /// What the watch does.
    pub then: Vec<Effect>,
}

/// Watches over a world, each with the entities matching it at the last
/// look, and whether it has fired.
#[derive(Clone, Debug, Default)]
pub struct Watcher {
    watches: Vec<Watch>,
    matching: Vec<Option<BTreeSet<u32>>>,
    fired: Vec<bool>,
}

impl Watcher {
    /// A watcher of `watches`, which has looked at nothing yet.
    #[must_use]
    pub fn new(watches: Vec<Watch>) -> Self {
        let count = watches.len();
        Self {
            watches,
            matching: vec![None; count],
            fired: vec![false; count],
        }
    }

    /// Whether it has anything to watch for.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.watches.is_empty()
    }

    /// Whether `entity` matched the watch at `watch` at the last look.
    #[must_use]
    pub fn matches(&self, watch: usize, entity: Entity) -> bool {
        self.matching
            .get(watch)
            .and_then(Option::as_ref)
            .is_some_and(|matching| matching.contains(&entity.slot))
    }

    /// Looks at `world`: each watch that fires, at each entity that has
    /// come to match it since the last look. At the first look none fires:
    /// what matches then was there already.
    pub fn look(&mut self, world: &World) -> Vec<Fired> {
        let mut fired = Vec::new();
        for (at, watch) in self.watches.iter().enumerate() {
            let now = matching(world, &watch.when);
            if let Some(before) = &self.matching[at]
                && (watch.every || !self.fired[at])
            {
                // One that fires once, for the first only.
                let most = if watch.every { usize::MAX } else { 1 };
                for &slot in now.difference(before).take(most) {
                    self.fired[at] = true;
                    fired.push(Fired {
                        watch: at,
                        entity: entity(world, slot),
                        then: watch.then.clone(),
                    });
                }
            }
            self.matching[at] = Some(now);
        }
        fired
    }
}

/// The entity in `slot` of `world`, at its generation now.
fn entity(world: &World, slot: u32) -> Entity {
    let generation = usize::try_from(slot)
        .ok()
        .and_then(|at| world.entities().generations().get(at).copied())
        .unwrap_or(0);
    Entity { slot, generation }
}

/// The slots matching `trigger` in `world`: those with its component as
/// it says, and each of its others so too.
fn matching(world: &World, trigger: &Trigger) -> BTreeSet<u32> {
    let Trigger::Appears {
        component,
        is,
        also,
        via,
    } = trigger;
    let mut found = having(world, component, is);
    for (component, is) in also {
        let other = having(world, component, is);
        found.retain(|slot| other.contains(slot));
    }
    for (component, field, has) in via {
        // The entities the field may name: those with all it has.
        let mut named: Option<BTreeSet<u32>> = None;
        for (component, is) in has {
            let other = having(world, component, is);
            named = Some(named.map_or(other.clone(), |named| &named & &other));
        }
        found.retain(|&slot| {
            referred(world, component, field, slot)
                .is_some_and(|to| named.as_ref().is_none_or(|named| named.contains(&to)))
        });
    }
    found
}

/// The slot of the entity that `field` of `component` on `slot` names,
/// if it has the component and the field names one.
fn referred(world: &World, component: &str, field: &str, slot: u32) -> Option<u32> {
    let id = world.component_id(component)?;
    let schema = world.schemas().get(usize::try_from(id).ok()?)?;
    let (offset, _) = schema.field(field)?;
    let words = world.set(id)?.get(slot)?;
    let to = *words.get(usize::try_from(offset).ok()?)?;
    (to != Entity::NONE.slot).then_some(to)
}

/// The slots with `component`, each field of `is` holding its value.
fn having(world: &World, component: &str, is: &[(String, i64)]) -> BTreeSet<u32> {
    let Some(id) = world.component_id(component) else {
        return BTreeSet::new();
    };
    let set = world.set(id);
    let schema = usize::try_from(id)
        .ok()
        .and_then(|at| world.schemas().get(at));
    // Each field the trigger names, where its first word is in the
    // component's words; a field the component has not matches nothing.
    let fields: Option<Vec<(usize, i64)>> = schema.and_then(|schema| {
        is.iter()
            .map(|(field, value)| {
                let (offset, _) = schema.field(field)?;
                Some((usize::try_from(offset).ok()?, *value))
            })
            .collect()
    });
    let (Some(set), Some(fields)) = (set, fields) else {
        return BTreeSet::new();
    };
    set.slots()
        .iter()
        .copied()
        .filter(|&slot| {
            set.get(slot).is_some_and(|words| {
                fields.iter().all(|&(offset, value)| {
                    words.get(offset).is_some_and(|&word| {
                        i64::from(word) == value || i64::from(word.cast_signed()) == value
                    })
                })
            })
        })
        .collect()
}
