//! The plugins this app has built in.

use antwika_host_static::StaticHost;

/// A host with the colony's plugins.
#[must_use]
pub fn host() -> StaticHost {
    StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor)
}
