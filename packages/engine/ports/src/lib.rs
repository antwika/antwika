//! Ports: the interfaces the engine core needs, implemented by adapters
//! (principle 1). Nothing here does I/O itself.
#![forbid(unsafe_code)]

pub mod compute;
pub mod data_source;
pub mod plugin_host;
pub mod storage;
pub mod system;
