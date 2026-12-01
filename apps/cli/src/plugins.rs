//! The plugins this app has built in.

use antwika_host_static::StaticHost;

/// A host with the logic-gate game's plugins.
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
