//! The web app (D-29): the colony in a browser. Plugins are
//! linked in (D-05), data is built in, and saves live in memory. The
//! browser glue in `web` compiles only for WASM; what it calls is here
//! and tested natively.
#![forbid(unsafe_code)]

pub mod scene;
#[cfg(target_arch = "wasm32")]
mod speaker;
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

/// The seed an address asks for, `seed=N` in its query or its `#` part,
/// if any (D-432): a different colony to start than the composition's.
#[must_use]
pub fn seed_in(address: &str) -> Option<u64> {
    address
        .split(['?', '#', '&'])
        .find_map(|part| part.strip_prefix("seed="))
        .and_then(|seed| seed.parse().ok())
}

/// Starts a session of the colony, from `seed` if given and otherwise
/// from its composition's: the composition's `seed:` line put in its
/// place over the built-in files (D-432).
///
/// # Errors
///
/// A composition that does not load.
pub fn seeded(seed: Option<u64>) -> Result<Session, String> {
    let Some(seed) = seed else {
        return session(COMPOSITION);
    };
    // Built in, it is there; were it not, the session would say so.
    let bytes =
        antwika_ports::data_source::DataSource::read(&data(), COMPOSITION).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes)
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("seed:") {
                format!("    seed: {seed},")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let files = scene::Overlay::new(data(), [(COMPOSITION.to_string(), text)].into());
    let loader = Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()));
    Session::new(
        loader,
        COMPOSITION,
        &files,
        Box::new(host()),
        Box::new(MemoryStorage::default()),
    )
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
    fn an_address_may_name_a_seed_to_start_another_colony() {
        assert_eq!(seed_in("https://x/?seed=42"), Some(42));
        assert_eq!(seed_in("#seed=7"), Some(7));
        assert_eq!(seed_in("?a=1&seed=9#b"), Some(9));
        assert_eq!(seed_in("?seed=x"), None);
        assert_eq!(seed_in(""), None);
        let other = seeded(Some(42)).unwrap();
        assert_eq!(other.world().seed(), 42);
        assert_eq!(seeded(None).unwrap().world().seed(), 1);
    }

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
