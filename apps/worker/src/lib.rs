//! The web app's engine in a worker of the page (D-480), so that a tick
//! holds no frame up: it does what the page asks of it and tells what
//! changed, as [`antwika_runtime::distant`] has it. Built with threads, it
//! works on several of them. The browser glue in `web` compiles only for
//! WASM; what it calls is here and tested natively.

pub mod crew;
pub mod hoard;
#[cfg(target_arch = "wasm32")]
mod web;

use antwika_host_static::StaticHost;
use antwika_runtime::Runtime;
use antwika_runtime::distant::Keeper;
use std::time::Duration;

/// Threads that share a memory share its allocator too.
#[cfg(target_arch = "wasm32")]
#[global_allocator]
static HOARD: hoard::Hoard = hoard::Hoard;

/// An engine's keeper with the plugins linked into the worker.
///
/// # Errors
///
/// An engine built for another ABI version.
pub fn keeper(now: fn() -> Duration) -> Result<Keeper, String> {
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let runtime = Runtime::linked(antwika_engine::api(), antwika_composition::api())?;
    Ok(Keeper::new(runtime, Box::new(host), now))
}
