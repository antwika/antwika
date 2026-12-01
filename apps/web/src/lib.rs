//! The web app (D-29): the logic-gate clock in a browser. Plugins are
//! linked in (D-05), data is built in, and saves live in memory. The
//! browser glue in `web` compiles only for WASM; what it calls is here
//! and tested natively.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod web;

use antwika_host_static::StaticHost;
use antwika_runtime::Runtime;
use antwika_shell::Session;
use antwika_storage_web::EmbeddedData;
use antwika_storage_web::MemoryStorage;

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
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

/// Starts the page's session: the linked engine and composition, the
/// built-in plugins and files, and saves in memory.
///
/// # Errors
///
/// A composition that does not load.
pub fn session() -> Result<Session, String> {
    let loader = Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()));
    Session::new(
        loader,
        COMPOSITION,
        &data(),
        Box::new(host()),
        Box::new(MemoryStorage::default()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_the_game_from_built_in_files() {
        let mut session = session().unwrap();
        assert_eq!(session.manifest().name, "logic-clock");
        session.run(2).unwrap();
        let assets =
            antwika_shell::load_assets(session.manifest().appearance.as_deref(), &data()).unwrap();
        assert_eq!(assets.tileset.columns, 16);
    }
}
