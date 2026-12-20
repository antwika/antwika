//! Engine and composition tables written without the workspace's
//! crates. Only the version is read in tests; the functions are stubs.
#![allow(dead_code, unexpected_cfgs)]

extern "C" fn stub() {}

const VERSION: u32 = if cfg!(wrong_abi) { 99 } else { 10 };

#[repr(C)]
pub struct EngineApi {
    abi_version: u32,
    functions: [extern "C" fn(); 13],
}

#[repr(C)]
pub struct CompositionApi {
    abi_version: u32,
    compose: extern "C" fn(),
}

static ENGINE: EngineApi = EngineApi { abi_version: VERSION, functions: [stub; 13] };
static COMPOSITION: CompositionApi = CompositionApi { abi_version: VERSION, compose: stub };

#[cfg(engine)]
#[unsafe(no_mangle)]
pub extern "C" fn antwika_engine_v1() -> *const EngineApi {
    &ENGINE
}

#[cfg(not(engine))]
#[unsafe(no_mangle)]
pub extern "C" fn antwika_composition_v1() -> *const CompositionApi {
    &COMPOSITION
}
