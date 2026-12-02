//! The plugins this app has built in.

use antwika_host_static::StaticHost;

/// A host with the logic-gate game's plugins.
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
