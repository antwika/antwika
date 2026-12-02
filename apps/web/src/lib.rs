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

/// The composition the page runs when its address names no game.
pub const COMPOSITION: &str = "games/logic-gates/compositions/logic-clock.ron";

/// The composition for the game an address's `#` part names: `pong`,
/// `breakout` or `snake`, or the clock grid.
#[must_use]
pub fn composition(hash: &str) -> &'static str {
    match hash.trim_start_matches('#') {
        "pong" => "games/arcade/compositions/pong.ron",
        "breakout" => "games/arcade/compositions/breakout.ron",
        "snake" => "games/arcade/compositions/snake.ron",
        "gems" => "games/arcade/compositions/gems.ron",
        "race" => "games/arcade/compositions/race.ron",
        "platformer" => "games/arcade/compositions/platformer.ron",
        "colony" => "games/arcade/compositions/colony.ron",
        "idle" => "games/arcade/compositions/idle.ron",
        "dungeon" => "games/arcade/compositions/dungeon.ron",
        "defense" => "games/arcade/compositions/defense.ron",
        "sudoku" => "games/arcade/compositions/sudoku.ron",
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
        .with("arcade_input", arcade_input::descriptor)
        .with("arcade_pong", arcade_pong::descriptor)
        .with("arcade_breakout", arcade_breakout::descriptor)
        .with("arcade_snake", arcade_snake::descriptor)
        .with("arcade_gems", arcade_gems::descriptor)
        .with("arcade_race", arcade_race::descriptor)
        .with("arcade_platformer", arcade_platformer::descriptor)
        .with("arcade_colony", arcade_colony::descriptor)
        .with("arcade_idle", arcade_idle::descriptor)
        .with("arcade_dungeon", arcade_dungeon::descriptor)
        .with("arcade_defense", arcade_defense::descriptor)
        .with("arcade_sudoku", arcade_sudoku::descriptor)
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
}
