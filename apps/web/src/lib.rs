//! The web app (D-29): the logic-gate clock in a browser. Plugins are
//! linked in (D-05), data is built in, and saves live in memory. The
//! browser glue in `web` compiles only for WASM; what it calls is here
//! and tested natively.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod web;

use antwika_composition::{Instance, compose};
use antwika_host_static::StaticHost;
use antwika_storage_web::EmbeddedData;

mod files {
    include!(concat!(env!("OUT_DIR"), "/files.rs"));
}

/// The composition the page runs.
pub const COMPOSITION: &str = "game/compositions/logic-clock.ron";

/// The game's data and compositions.
#[must_use]
pub fn data() -> EmbeddedData {
    EmbeddedData::new(&files::FILES)
}

/// The plugins linked into the app.
#[must_use]
pub fn host() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_clock_source",
            logic_gates_clock_source::descriptor,
        )
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

/// Composes the page's instance from the built-in files.
///
/// # Errors
///
/// A composition that does not load.
pub fn instance() -> Result<Instance, String> {
    compose(COMPOSITION, &data(), &mut host()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composes_the_game_from_built_in_files() {
        let instance = instance().unwrap();
        assert_eq!(instance.composition.name, "logic-clock");
        let assets = antwika_shell::load_assets(&instance, &data()).unwrap();
        assert_eq!(assets.tileset.columns, 16);
    }
}
