//! Why a world could not be built.

use antwika_domain::world::WorldError;

/// What was wrong with the templates. Paths name instances from the
/// root, like `clock/counter/f0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildError {
    /// No template has this name.
    UnknownTemplate(String),
    /// Two templates share a name.
    DuplicateTemplate(String),
    /// Templates instantiate each other without end.
    TooDeep(String),
    /// A signal names something that does not exist.
    UnknownSignal {
        /// Where.
        path: String,
        /// The signal, as written.
        signal: String,
    },
    /// A signal refers to an output of a repeated instance.
    RepeatedOutput {
        /// Where.
        path: String,
        /// The repeated instance.
        instance: String,
    },
    /// An entity names an unknown component or field.
    UnknownField {
        /// Where.
        path: String,
        /// The component.
        component: String,
        /// The field, or empty for the component itself.
        field: String,
    },
    /// A value does not fit its field.
    BadValue {
        /// Where.
        path: String,
        /// The component.
        component: String,
        /// The field.
        field: String,
    },
    /// The world refused.
    World(WorldError),
}
