//! The web app (D-29): the colony in a browser. Plugins are
//! linked in (D-05), data is built in, and saves live in memory. The
//! browser glue in `web` compiles only for WASM; what it calls is here
//! and tested natively.
#![forbid(unsafe_code)]

pub mod scene;
pub mod touch;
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

/// The composition the page runs: the colony.
pub const COMPOSITION: &str = "games/colony/compositions/colony.ron";

/// The game's data and compositions.
#[must_use]
pub fn data() -> EmbeddedData {
    EmbeddedData::new(&files::FILES)
}

/// The plugins linked into the app.
#[must_use]
pub fn host() -> StaticHost {
    StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor)
}

/// Starts a session of `composition`: the linked engine and composition, the
/// built-in plugins and files, and saves in memory.
///
/// # Errors
///
/// A composition that does not load.
pub fn session(composition: &str) -> Result<Session, String> {
    let loader = Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()));
    Session::new(
        loader,
        composition,
        &data(),
        Box::new(host()),
        Box::new(MemoryStorage::default()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_the_colony_from_built_in_files() {
        let mut colony = session(COMPOSITION).unwrap();
        assert_eq!(colony.manifest().name, "colony");
        colony.run(2).unwrap();
        assert_eq!(colony.world().tick(), 2);
    }

    #[test]
    fn loads_the_colonys_atlas_within_what_webgl_2_promises() {
        let colony = session(COMPOSITION).unwrap();
        let assets =
            antwika_shell::load_assets(colony.manifest().appearance.as_deref(), &data()).unwrap();
        // The browser's device asks only WebGL 2's limits, textures of 2,048
        // a side (D-243): every tile's cell is in the atlas, and the atlas
        // and the row of its average colors are no larger.
        let limit = 2048;
        let (atlas, tileset) = (&assets.atlas, &assets.tileset);
        assert!(atlas.width <= limit && atlas.height <= limit);
        let cells = u32::try_from(tileset.cells().len()).unwrap();
        assert!(cells <= limit);
        assert!(cells.div_ceil(tileset.columns) * tileset.tile_size <= atlas.height);
        // A tile drawn alike with another is drawn from that one's cell.
        let shared = tileset
            .tiles
            .iter()
            .find(|tile| tile.cell.is_some())
            .unwrap();
        assert!(u32::from(tileset.index(&shared.name).unwrap()) < cells);
    }
}
