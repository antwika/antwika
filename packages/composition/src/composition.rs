//! The composition file.

use antwika_domain::system_config::SystemConfig;
use serde::Deserialize;

/// What an instance is made of. Paths are relative to the composition
/// file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Composition {
    /// The instance's name.
    pub name: String,
    /// The plugins to load, by name.
    pub plugins: Vec<String>,
    /// The folder of component schema files.
    pub schemas: String,
    /// The folder of template files.
    pub templates: String,
    /// The world file: the root template.
    pub world: String,
    /// Tileset index files, for drawing.
    #[serde(default)]
    pub tilesets: Vec<String>,
    /// The appearance file, for drawing.
    #[serde(default)]
    pub appearance: Option<String>,
    /// Ticks per second at normal speed.
    pub ticks_per_second: u32,
    /// The random seed.
    pub seed: u64,
    /// The systems to run, with placement and settings.
    pub systems: Vec<SystemConfig>,
}
