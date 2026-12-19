//! The template data model.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A reusable part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Template {
    /// The template's name, unique among templates.
    pub name: String,
    /// Named inputs, each bound to a signal by whoever instantiates it.
    #[serde(default)]
    pub inputs: Vec<String>,
    /// Named outputs and the signal each one is.
    #[serde(default)]
    pub outputs: BTreeMap<String, SignalRef>,
    /// The template's own entities.
    #[serde(default)]
    pub entities: Vec<TemplateEntity>,
    /// Instances of other templates.
    #[serde(default)]
    pub instances: Vec<TemplateInstance>,
    /// Integer settings the world this is gives every system (D-455),
    /// over the composition's settings files and under a system's own:
    /// what is true of this world and not of the game, as how wide and
    /// high its map is. Only the world's own are read, not those of the
    /// templates it instantiates.
    #[serde(default)]
    pub settings: BTreeMap<String, i64>,
}

/// An entity a template spawns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateEntity {
    /// The entity's name within the template.
    pub id: String,
    /// Its position relative to the template's origin.
    #[serde(default)]
    pub at: (i32, i32),
    /// Component name to field name to value. Missing fields are zero.
    #[serde(default)]
    pub components: BTreeMap<String, BTreeMap<String, Value>>,
}

/// An instance of a template inside another.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateInstance {
    /// The instance's name within the template.
    pub id: String,
    /// The template it instantiates.
    pub template: String,
    /// Its origin relative to the outer template's origin.
    #[serde(default)]
    pub at: (i32, i32),
    /// The instantiated template's inputs, bound to signals of the outer
    /// template.
    #[serde(default)]
    pub inputs: BTreeMap<String, SignalRef>,
    /// Copies in a grid, if set. A repeated instance's outputs cannot be
    /// referenced.
    #[serde(default)]
    pub repeat: Option<Repeat>,
    /// Field values that replace the template's, by component, in every
    /// entity of the instance that has the component.
    #[serde(default)]
    pub set: BTreeMap<String, BTreeMap<String, Value>>,
}

/// A grid of copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    /// Copies per row.
    pub columns: u32,
    /// Rows.
    pub rows: u32,
    /// The distance between copies.
    pub step: (i32, i32),
}

/// A signal: an entity, named from where the template sees it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SignalRef {
    /// One of this template's inputs.
    Input(String),
    /// One of this template's entities.
    Entity(String),
    /// An output of one of this template's instances: instance, output.
    Out(String, String),
    /// No entity.
    None,
}

/// A field value in a template.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    /// An integer, for `U32` and `I32` fields.
    Int(i64),
    /// A boolean, for `Bool` fields.
    Bool(bool),
    /// Raw Q16.16 bits, for `Fx` fields.
    FxBits(i32),
    /// The entity's x position plus this offset, for `I32` fields.
    X(i32),
    /// The entity's y position plus this offset, for `I32` fields.
    Y(i32),
    /// A signal, for `Entity` fields.
    Signal(SignalRef),
}
