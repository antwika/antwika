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
    /// The folders of component schema files: shared ones first, then
    /// the game's own.
    pub schemas: Vec<String>,
    /// The folders of template files, likewise.
    pub templates: Vec<String>,
    /// The world file: the root template.
    pub world: String,
    /// The appearance file, for drawing; it names the tileset.
    #[serde(default)]
    pub appearance: Option<String>,
    /// The sounds file, for hearing; it names its slots and cues (D-705).
    #[serde(default)]
    pub sounds: Option<String>,
    /// Ticks per second at normal speed.
    pub ticks_per_second: u32,
    /// The random seed.
    pub seed: u64,
    /// Files of keys to claim, shared between compositions: each a map
    /// like `inputs`, read in order, a later one's keys over an earlier
    /// one's.
    #[serde(default)]
    pub input_maps: Vec<String>,
    /// Files of settings every system is given, each a map of integer
    /// settings by key, read in order, a later one's over an earlier one's;
    /// the world's own settings over them (D-455), and a system's own
    /// `config` over them all. The game's tuning, written once for all
    /// its systems.
    #[serde(default)]
    pub settings: Vec<String>,
    /// Keys the game claims, by name (`ArrowUp`, `Space`, `w`, ...), and
    /// the input kind each sends; over those of `input_maps`.
    #[serde(default)]
    pub inputs: std::collections::BTreeMap<String, u32>,
    /// The systems to run, with placement and settings.
    pub systems: Vec<SystemConfig>,
}
