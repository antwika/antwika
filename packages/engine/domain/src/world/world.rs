//! The world: tick, seed, schemas, entities, components, systems and
//! pending input.

use super::{ApplyReport, Lineage, Undo};
use crate::command::{Command, canonical_order};
use crate::convert::{to_u32, to_usize};
use crate::entity::{AllocatorError, Entity, EntityAllocator};
use crate::input::InputEvent;
use crate::schema::ComponentSchema;
use crate::storage::{SparseSet, StorageError};
use crate::system_config::SystemConfig;
use std::collections::{BTreeMap, BTreeSet};

/// How many entities make a world big enough that copying its columns
/// side by side pays for the threads (D-455).
const BIG: usize = 65536;

/// Everything a snapshot holds. Component ids are positions in the
/// schemas, which are sorted by name, so ids never depend on load order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    tick: u64,
    seed: u64,
    schemas: Vec<ComponentSchema>,
    entities: EntityAllocator,
    sets: Vec<SparseSet>,
    systems: Vec<SystemConfig>,
    inputs: Vec<InputEvent>,
    lineage: Lineage,
}

/// Why a world could not be built or changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// Two schemas share a name.
    DuplicateComponent(String),
    /// Two system configurations share a name.
    DuplicateSystem(String),
    /// The number of sets does not match the schemas.
    SetCount,
    /// A set's value size does not match its schema.
    SetWords(String),
    /// A set holds a value for a slot with no live entity.
    DeadOwner(String),
    /// The allocator refused.
    Allocator(AllocatorError),
    /// Storage refused.
    Storage(StorageError),
    /// A spawn named an unknown component or gave a wrong value.
    InvalidSpawn,
}

impl World {
    /// An empty world at tick zero.
    ///
    /// # Errors
    ///
    /// Two schemas with the same name.
    pub fn new(schemas: Vec<ComponentSchema>, seed: u64) -> Result<Self, WorldError> {
        let schemas = sort_schemas(schemas)?;
        let sets = schemas
            .iter()
            .map(|schema| SparseSet::new(schema.words()))
            .collect();
        Ok(Self {
            tick: 0,
            seed,
            schemas,
            entities: EntityAllocator::new(),
            sets,
            systems: Vec::new(),
            inputs: Vec::new(),
            lineage: Lineage::new(),
        })
    }

    /// Rebuilds a world from its parts, as a snapshot stores them.
    ///
    /// # Errors
    ///
    /// Parts that do not fit together.
    pub fn from_parts(
        tick: u64,
        seed: u64,
        schemas: Vec<ComponentSchema>,
        entities: EntityAllocator,
        sets: Vec<SparseSet>,
        systems: Vec<SystemConfig>,
        inputs: Vec<InputEvent>,
    ) -> Result<Self, WorldError> {
        let schemas = sort_schemas(schemas)?;
        if sets.len() != schemas.len() {
            return Err(WorldError::SetCount);
        }
        for (schema, set) in schemas.iter().zip(&sets) {
            if set.words() != schema.words() {
                return Err(WorldError::SetWords(schema.name.clone()));
            }
            if set
                .slots()
                .iter()
                .any(|&slot| entities.entity_at(slot).is_none())
            {
                return Err(WorldError::DeadOwner(schema.name.clone()));
            }
        }
        let mut world = Self {
            tick,
            seed,
            schemas,
            entities,
            sets,
            systems: Vec::new(),
            inputs: Vec::new(),
            lineage: Lineage::new(),
        };
        world.set_systems(systems)?;
        world.push_inputs(inputs);
        Ok(world)
    }

    /// This world's lineage, which no other world shares, not even a
    /// copy of it (D-86).
    #[must_use]
    pub fn lineage(&self) -> u64 {
        self.lineage.get()
    }

    /// The current tick.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The random seed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// The schemas, sorted by name; a schema's position is its id.
    #[must_use]
    pub fn schemas(&self) -> &[ComponentSchema] {
        &self.schemas
    }

    /// The id of a component.
    #[must_use]
    pub fn component_id(&self, name: &str) -> Option<u32> {
        self.schemas
            .binary_search_by(|schema| schema.name.as_str().cmp(name))
            .ok()
            .map(to_u32)
    }

    /// The entity allocator.
    #[must_use]
    pub fn entities(&self) -> &EntityAllocator {
        &self.entities
    }

    /// The storage of every component, by id.
    #[must_use]
    pub fn sets(&self) -> &[SparseSet] {
        &self.sets
    }

    /// The storage of every component, for writers to change values in
    /// place.
    pub fn sets_mut(&mut self) -> &mut [SparseSet] {
        &mut self.sets
    }

    /// One component's storage.
    #[must_use]
    pub fn set(&self, id: u32) -> Option<&SparseSet> {
        self.sets.get(to_usize(id))
    }

    /// The systems' configurations, sorted by name.
    #[must_use]
    pub fn systems(&self) -> &[SystemConfig] {
        &self.systems
    }

    /// Replaces the systems' configurations.
    ///
    /// # Errors
    ///
    /// Two configurations with the same name.
    pub fn set_systems(&mut self, mut systems: Vec<SystemConfig>) -> Result<(), WorldError> {
        systems.sort();
        if let Some(pair) = systems.windows(2).find(|pair| pair[0].name == pair[1].name) {
            return Err(WorldError::DuplicateSystem(pair[0].name.clone()));
        }
        self.systems = systems;
        Ok(())
    }

    /// All pending input events, sorted.
    #[must_use]
    pub fn inputs(&self) -> &[InputEvent] {
        &self.inputs
    }

    /// The pending input events for the current tick.
    #[must_use]
    pub fn current_inputs(&self) -> &[InputEvent] {
        let end = self.inputs.partition_point(|event| event.tick <= self.tick);
        let start = self.inputs.partition_point(|event| event.tick < self.tick);
        self.inputs.get(start..end).unwrap_or_default()
    }

    /// Adds input events; events for past ticks are dropped.
    pub fn push_inputs(&mut self, events: impl IntoIterator<Item = InputEvent>) {
        let tick = self.tick;
        self.inputs
            .extend(events.into_iter().filter(|event| event.tick >= tick));
        self.inputs.sort();
    }

    /// Sets the tick, for a copy that follows another world through
    /// deltas.
    pub fn set_tick(&mut self, tick: u64) {
        self.tick = tick;
    }

    /// Moves to the next tick and drops the inputs it no longer needs.
    pub fn advance(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        self.inputs.retain(|event| event.tick >= tick);
    }

    /// Creates an entity with components, as world building does.
    ///
    /// # Errors
    ///
    /// An unknown component, a wrong value length, or a full allocator.
    pub fn spawn(&mut self, mut components: Vec<(u32, Vec<u32>)>) -> Result<Entity, WorldError> {
        components.sort();
        if !self.valid_components(&components) {
            return Err(WorldError::InvalidSpawn);
        }
        let entity = self.entities.allocate().map_err(WorldError::Allocator)?;
        for (id, value) in components {
            self.sets[to_usize(id)]
                .merge(&[], &[(entity.slot, value)])
                .map_err(WorldError::Storage)?;
        }
        Ok(entity)
    }

    /// Creates many entities at once, merging each component's values in
    /// one pass, so building a large world stays linear.
    ///
    /// # Errors
    ///
    /// As [`World::spawn`]; nothing is spawned on error.
    pub fn spawn_many(
        &mut self,
        entities: Vec<Vec<(u32, Vec<u32>)>>,
    ) -> Result<Vec<Entity>, WorldError> {
        let mut entities = entities;
        for components in &mut entities {
            components.sort();
            if !self.valid_components(components) {
                return Err(WorldError::InvalidSpawn);
            }
        }
        let mut allocator = self.entities.clone();
        let mut inserts: Vec<BTreeMap<u32, Vec<u32>>> = vec![BTreeMap::new(); self.sets.len()];
        let mut spawned = Vec::with_capacity(entities.len());
        for components in entities {
            let entity = allocator.allocate().map_err(WorldError::Allocator)?;
            for (id, value) in components {
                inserts[to_usize(id)].insert(entity.slot, value);
            }
            spawned.push(entity);
        }
        self.entities = allocator;
        for (set, inserts) in self.sets.iter_mut().zip(inserts) {
            let inserts: Vec<(u32, Vec<u32>)> = inserts.into_iter().collect();
            set.merge(&[], &inserts).map_err(WorldError::Storage)?;
        }
        Ok(spawned)
    }

    /// Replaces a component's storage and returns what it held; `None`
    /// for an unknown id, which changes nothing.
    pub fn replace_set(&mut self, id: u32, set: SparseSet) -> Option<SparseSet> {
        self.sets
            .get_mut(to_usize(id))
            .map(|old| std::mem::replace(old, set))
    }

    /// Applies commands as [`World::apply`] does, first keeping in `undo`
    /// the entities and the storage of every component the commands may
    /// change, and nothing else.
    pub fn apply_keeping(&mut self, commands: Vec<Command>, undo: &mut Undo) -> ApplyReport {
        if !commands.is_empty() {
            undo.keep_entities(&self.entities);
            // Copied side by side (D-455): a crowd's columns are long,
            // and each is copied whole.
            let touched: Vec<u32> = self.touched(&commands).into_iter().collect();
            // Only in a world big enough that a thread costs less than
            // a copy.
            let big = self.entities.alive_count() >= BIG;
            let apart = if big { 1 } else { touched.len() };
            let kept = crate::cores::side_by_side(&touched, apart, |&id| {
                (id, self.sets[to_usize(id)].clone())
            });
            for (id, set) in kept {
                undo.keep(id, set);
            }
        }
        self.apply(commands)
    }

    /// Puts back what `undo` kept: the storage, the last kept first, so
    /// that the earliest copy of a component wins, and the entities.
    pub fn undo(&mut self, undo: Undo) {
        let (sets, entities) = undo.into_parts();
        for (id, set) in sets {
            self.replace_set(id, set);
        }
        if let Some(entities) = entities {
            self.entities = entities;
        }
    }

    /// The components whose storage commands may change: those named,
    /// and every one that holds a despawned entity.
    fn touched(&self, commands: &[Command]) -> BTreeSet<u32> {
        let mut touched = BTreeSet::new();
        for command in commands {
            match command {
                Command::Despawn(entity) => touched.extend(
                    (0..to_u32(self.sets.len()))
                        .filter(|&id| self.sets[to_usize(id)].contains(entity.slot)),
                ),
                Command::Remove { component, .. } | Command::Insert { component, .. } => {
                    touched.insert(*component);
                }
                Command::Spawn(components) => touched.extend(components.iter().map(|(id, _)| *id)),
            }
        }
        touched.retain(|&id| to_usize(id) < self.sets.len());
        touched
    }

    /// Applies a tick's commands in canonical order: removals first (from
    /// despawns and removes), then inserts and spawns.
    pub fn apply(&mut self, commands: Vec<Command>) -> ApplyReport {
        if commands.is_empty() {
            return ApplyReport::default();
        }
        let mut report = ApplyReport::default();
        let count = self.sets.len();
        let mut removes: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); count];
        let mut inserts: Vec<BTreeMap<u32, Vec<u32>>> = vec![BTreeMap::new(); count];
        let mut spawns = Vec::new();
        for command in canonical_order(commands) {
            match command {
                Command::Despawn(entity) => {
                    let freed = self.entities.free(entity);
                    if freed {
                        // Only from the components that hold it: a column
                        // without it is not rebuilt (D-133).
                        for (set, removes) in self.sets.iter().zip(removes.iter_mut()) {
                            if set.contains(entity.slot) {
                                removes.insert(entity.slot);
                            }
                        }
                    }
                    report.count(freed);
                }
                Command::Remove { entity, component } => {
                    let valid = self.entities.is_alive(entity) && to_usize(component) < count;
                    if valid {
                        removes[to_usize(component)].insert(entity.slot);
                    }
                    report.count(valid);
                }
                Command::Insert {
                    entity,
                    component,
                    value,
                } => {
                    let valid = self.entities.is_alive(entity)
                        && self.valid_components(&[(component, value.clone())])
                        && !inserts[to_usize(component)].contains_key(&entity.slot);
                    if valid {
                        inserts[to_usize(component)].insert(entity.slot, value);
                    }
                    report.count(valid);
                }
                Command::Spawn(components) => spawns.push(components),
            }
        }
        // Only components a command touched are rebuilt, side by side
        // (D-136).
        let removing = self
            .sets
            .iter_mut()
            .zip(&removes)
            .filter(|(_, removes)| !removes.is_empty())
            .map(|(set, removes)| (set, removes.iter().copied().collect(), Vec::new()));
        merge_all(removing.collect());
        for components in spawns {
            let valid = self.valid_components(&components);
            let entity = valid.then(|| self.entities.allocate().ok()).flatten();
            if let Some(entity) = entity {
                for (id, value) in components {
                    inserts[to_usize(id)].insert(entity.slot, value);
                }
            }
            report.count(entity.is_some());
        }
        let inserting = self
            .sets
            .iter_mut()
            .zip(inserts)
            .filter(|(_, inserts)| !inserts.is_empty())
            .map(|(set, inserts)| (set, Vec::new(), inserts.into_iter().collect()));
        merge_all(inserting.collect());
        report
    }

    fn valid_components(&self, components: &[(u32, Vec<u32>)]) -> bool {
        components.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && components.iter().all(|(id, value)| {
                self.schemas
                    .get(to_usize(*id))
                    .is_some_and(|schema| to_usize(schema.words()) == value.len())
            })
    }
}

/// A column, and what to take from it and put in it.
type Merge<'a> = (&'a mut SparseSet, Vec<u32>, Vec<(u32, Vec<u32>)>);

/// Merges into each column what is taken and put, side by side.
fn merge_all(merges: Vec<Merge<'_>>) {
    let merges: Vec<std::sync::Mutex<Merge<'_>>> =
        merges.into_iter().map(std::sync::Mutex::new).collect();
    crate::cores::side_by_side(&merges, 1, |merge| {
        let mut merge = merge
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (set, removes, inserts) = &mut *merge;
        let _ = set.merge(removes, inserts);
    });
}

fn sort_schemas(mut schemas: Vec<ComponentSchema>) -> Result<Vec<ComponentSchema>, WorldError> {
    schemas.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(pair) = schemas.windows(2).find(|pair| pair[0].name == pair[1].name) {
        return Err(WorldError::DuplicateComponent(pair[0].name.clone()));
    }
    Ok(schemas)
}
