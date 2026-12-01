//! Templates: entities and nested parts declared in data (principle 6).
//!
//! A template has named inputs and outputs, its own entities, and
//! instances of other templates wired to them. The world itself is a
//! template without inputs.
mod template;

pub use template::{Repeat, SignalRef, Template, TemplateEntity, TemplateInstance, Value};
