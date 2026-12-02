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
