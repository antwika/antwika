//! The web app (D-29): the logic-gate clock in a browser. Plugins are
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

/// The composition the page runs when its address names no game.
pub const COMPOSITION: &str = "games/logic-gates/compositions/logic-clock.ron";

/// The composition for the game an address's `#` part names: `pong`,
/// `breakout` or `snake`, or the clock grid.
#[must_use]
pub fn composition(hash: &str) -> &'static str {
    match hash.trim_start_matches('#') {
        "pong" => "games/pong/compositions/pong.ron",
        "breakout" => "games/breakout/compositions/breakout.ron",
        "snake" => "games/snake/compositions/snake.ron",
        "gems" => "games/gems/compositions/gems.ron",
        "ants" => "games/ants/compositions/ants.ron",
        "race" => "games/race/compositions/race.ron",
        "platformer" => "games/platformer/compositions/platformer.ron",
        "colony" => "games/colony/compositions/colony.ron",
        "idle" => "games/idle/compositions/idle.ron",
        "dungeon" => "games/dungeon/compositions/dungeon.ron",
        "defense" => "games/defense/compositions/defense.ron",
        "sudoku" => "games/sudoku/compositions/sudoku.ron",
        _ => COMPOSITION,
    }
}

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
        .with("common_input", common_input::descriptor)
        .with("common_systems", common_systems::descriptor)
        .with("game_pong", game_pong::descriptor)
        .with("game_breakout", game_breakout::descriptor)
        .with("game_snake", game_snake::descriptor)
        .with("game_gems", game_gems::descriptor)
        .with("game_ants", game_ants::descriptor)
        .with("game_race", game_race::descriptor)
        .with("game_platformer", game_platformer::descriptor)
        .with("game_colony", game_colony::descriptor)
        .with("game_idle", game_idle::descriptor)
        .with("game_dungeon", game_dungeon::descriptor)
        .with("game_defense", game_defense::descriptor)
        .with("game_sudoku", game_sudoku::descriptor)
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
    fn starts_the_game_from_built_in_files() {
        let mut clock = session(composition("")).unwrap();
        assert_eq!(clock.manifest().name, "logic-clock");
        for game in [
            "pong",
            "breakout",
            "snake",
            "sudoku",
            "defense",
            "dungeon",
            "idle",
            "colony",
            "platformer",
            "race",
            "gems",
            "ants",
        ] {
            assert_eq!(
                session(composition(&format!("#{game}")))
                    .unwrap()
                    .manifest()
                    .name,
                game
            );
        }
        clock.run(2).unwrap();
        let assets =
            antwika_shell::load_assets(clock.manifest().appearance.as_deref(), &data()).unwrap();
        assert_eq!(assets.tileset.columns, 16);
    }

    #[test]
    fn loads_the_colonys_atlas_within_what_webgl_2_promises() {
        let colony = session(composition("#colony")).unwrap();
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
