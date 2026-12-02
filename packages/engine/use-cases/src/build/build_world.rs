//! Expands templates into entities.

use super::BuildError;
use antwika_domain::entity::Entity;
use antwika_domain::schema::{ComponentSchema, FieldKind};
use antwika_domain::system_config::SystemConfig;
use antwika_domain::template::{SignalRef, Template, TemplateInstance, Value};
use antwika_domain::world::World;
use std::collections::BTreeMap;

const MAX_DEPTH: usize = 64;
const MAX_RESOLVE_STEPS: usize = 4096;

/// One instantiated template.
struct Node<'t> {
    template: &'t Template,
    path: String,
    parent: Option<usize>,
    origin: (i32, i32),
    /// Its inputs, as signals in the parent's scope.
    inputs: &'t BTreeMap<String, SignalRef>,
    /// Field values the instance sets.
    set: &'t BTreeMap<String, BTreeMap<String, Value>>,
    entities: BTreeMap<&'t str, Entity>,
    /// Child instances that are not repeated, by id.
    children: BTreeMap<&'t str, usize>,
    repeated: Vec<&'t str>,
}

/// Builds a world from templates: the root template is instantiated at
/// the origin, entities are spawned depth first in declaration order,
/// and every signal is resolved to the entity it names.
///
/// # Errors
///
/// See [`BuildError`].
pub fn build_world(
    schemas: Vec<ComponentSchema>,
    templates: &[Template],
    root: &str,
    seed: u64,
    systems: Vec<SystemConfig>,
) -> Result<World, BuildError> {
    let mut by_name = BTreeMap::new();
    for template in templates {
        if by_name.insert(template.name.as_str(), template).is_some() {
            return Err(BuildError::DuplicateTemplate(template.name.clone()));
        }
    }
    let mut world = World::new(schemas, seed).map_err(BuildError::World)?;
    world.set_systems(systems).map_err(BuildError::World)?;
    let root_instance = TemplateInstance {
        id: String::new(),
        template: root.to_string(),
        ..TemplateInstance::default()
    };
    let mut nodes = Vec::new();
    let mut next_slot = 0u32;
    instantiate(
        &by_name,
        &root_instance,
        None,
        (0, 0),
        String::new(),
        0,
        &mut nodes,
        &mut next_slot,
    )?;
    let mut spawns = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        for entity in &node.template.entities {
            let position = (
                node.origin.0.saturating_add(entity.at.0),
                node.origin.1.saturating_add(entity.at.1),
            );
            let mut components = Vec::new();
            for (component, fields) in &entity.components {
                let id = world
                    .component_id(component)
                    .ok_or_else(|| BuildError::UnknownField {
                        path: node.path.clone(),
                        component: component.clone(),
                        field: String::new(),
                    })?;
                let schema = &world.schemas()[usize::try_from(id).unwrap_or(usize::MAX)];
                let mut fields = fields.clone();
                if let Some(set) = node.set.get(component) {
                    fields.extend(set.clone());
                }
                let value = encode_value(&nodes, index, schema, &fields, position)?;
                components.push((id, value));
            }
            spawns.push(components);
        }
    }
    world.spawn_many(spawns).map_err(BuildError::World)?;
    Ok(world)
}

#[allow(clippy::too_many_arguments)]
fn instantiate<'t>(
    templates: &BTreeMap<&str, &'t Template>,
    instance: &'t TemplateInstance,
    parent: Option<usize>,
    origin: (i32, i32),
    path: String,
    depth: usize,
    nodes: &mut Vec<Node<'t>>,
    next_slot: &mut u32,
) -> Result<usize, BuildError> {
    if depth > MAX_DEPTH {
        return Err(BuildError::TooDeep(path));
    }
    let template = *templates
        .get(instance.template.as_str())
        .ok_or_else(|| BuildError::UnknownTemplate(instance.template.clone()))?;
    let mut entities = BTreeMap::new();
    for entity in &template.entities {
        entities.insert(entity.id.as_str(), Entity::new(*next_slot, 0));
        *next_slot = next_slot.saturating_add(1);
    }
    if let Some(component) = instance.set.keys().find(|component| {
        !template
            .entities
            .iter()
            .any(|entity| entity.components.contains_key(component.as_str()))
    }) {
        return Err(BuildError::UnknownField {
            path,
            component: component.clone(),
            field: String::new(),
        });
    }
    let index = nodes.len();
    nodes.push(Node {
        template,
        path: path.clone(),
        parent,
        origin,
        inputs: &instance.inputs,
        set: &instance.set,
        entities,
        children: BTreeMap::new(),
        repeated: Vec::new(),
    });
    for child in &template.instances {
        let child_path = if path.is_empty() {
            child.id.clone()
        } else {
            format!("{path}/{}", child.id)
        };
        let base = (
            origin.0.saturating_add(child.at.0),
            origin.1.saturating_add(child.at.1),
        );
        match child.repeat {
            None => {
                let child_index = instantiate(
                    templates,
                    child,
                    Some(index),
                    base,
                    child_path,
                    depth.saturating_add(1),
                    nodes,
                    next_slot,
                )?;
                nodes[index].children.insert(child.id.as_str(), child_index);
            }
            Some(repeat) => {
                for row in 0..repeat.rows {
                    for column in 0..repeat.columns {
                        let at = (
                            base.0
                                .saturating_add(repeat.step.0.saturating_mul(signed(column))),
                            base.1
                                .saturating_add(repeat.step.1.saturating_mul(signed(row))),
                        );
                        let copy_path = format!("{child_path}[{column},{row}]");
                        instantiate(
                            templates,
                            child,
                            Some(index),
                            at,
                            copy_path,
                            depth.saturating_add(1),
                            nodes,
                            next_slot,
                        )?;
                    }
                }
                nodes[index].repeated.push(child.id.as_str());
            }
        }
    }
    Ok(index)
}

fn signed(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn resolve(nodes: &[Node<'_>], mut node: usize, signal: &SignalRef) -> Result<Entity, BuildError> {
    let mut signal = signal.clone();
    for _ in 0..MAX_RESOLVE_STEPS {
        let current = &nodes[node];
        let unknown = || unknown_signal(&current.path, &signal);
        match &signal {
            SignalRef::None => return Ok(Entity::NONE),
            SignalRef::Entity(id) => {
                return current
                    .entities
                    .get(id.as_str())
                    .copied()
                    .ok_or_else(unknown);
            }
            SignalRef::Input(name) => {
                let bound = current.inputs.get(name).cloned().ok_or_else(unknown)?;
                node = current.parent.ok_or_else(unknown)?;
                signal = bound;
            }
            SignalRef::Out(instance, port) => {
                if current.repeated.contains(&instance.as_str()) {
                    return Err(BuildError::RepeatedOutput {
                        path: current.path.clone(),
                        instance: instance.clone(),
                    });
                }
                let child = *current
                    .children
                    .get(instance.as_str())
                    .ok_or_else(unknown)?;
                let bound = nodes[child]
                    .template
                    .outputs
                    .get(port)
                    .cloned()
                    .ok_or_else(unknown)?;
                node = child;
                signal = bound;
            }
        }
    }
    Err(BuildError::TooDeep(nodes[node].path.clone()))
}

fn unknown_signal(path: &str, signal: &SignalRef) -> BuildError {
    BuildError::UnknownSignal {
        path: path.to_string(),
        signal: format!("{signal:?}"),
    }
}

fn encode_value(
    nodes: &[Node<'_>],
    index: usize,
    schema: &ComponentSchema,
    fields: &BTreeMap<String, Value>,
    position: (i32, i32),
) -> Result<Vec<u32>, BuildError> {
    let words = usize::try_from(schema.words()).unwrap_or(usize::MAX);
    let mut value = vec![0u32; words];
    let node = &nodes[index];
    for (name, field) in fields {
        let error = |unknown: bool| {
            let path = node.path.clone();
            let component = schema.name.clone();
            let field = name.clone();
            if unknown {
                BuildError::UnknownField {
                    path,
                    component,
                    field,
                }
            } else {
                BuildError::BadValue {
                    path,
                    component,
                    field,
                }
            }
        };
        let (offset, kind) = schema.field(name).ok_or_else(|| error(true))?;
        let at = usize::try_from(offset).unwrap_or(usize::MAX);
        let encoded: Vec<u32> = match (kind, field) {
            (FieldKind::U32, Value::Int(n)) => vec![u32::try_from(*n).map_err(|_| error(false))?],
            (FieldKind::I32, Value::Int(n)) => {
                vec![i32::try_from(*n).map_err(|_| error(false))?.cast_unsigned()]
            }
            (FieldKind::I32, Value::X(dx)) => vec![position.0.saturating_add(*dx).cast_unsigned()],
            (FieldKind::I32, Value::Y(dy)) => vec![position.1.saturating_add(*dy).cast_unsigned()],
            (FieldKind::Bool, Value::Bool(b)) => vec![u32::from(*b)],
            (FieldKind::Fx, Value::FxBits(bits)) => vec![bits.cast_unsigned()],
            (FieldKind::Entity, Value::Signal(signal)) => {
                resolve(nodes, index, signal)?.to_words().to_vec()
            }
            _ => return Err(error(false)),
        };
        value.splice(at..at.saturating_add(encoded.len()), encoded);
    }
    Ok(value)
}
