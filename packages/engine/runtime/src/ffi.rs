//! The C function table over [`Engine`].

use crate::Engine;
use antwika_abi::ABI_VERSION;
use antwika_abi::descriptor::{FfiSlice, PluginDescriptor};
use antwika_abi::runtime::{ByteSink, ComputeVtable, EngineApi, VtableCompute};
use std::ffi::c_void;

pub(crate) static API: EngineApi = EngineApi {
    abi_version: ABI_VERSION,
    create,
    destroy,
    add_plugin,
    clear_plugins,
    wire,
    set_compute,
    tick,
    snapshot,
    load,
    delta,
    push_input,
    timings,
    slice,
};

/// # Safety
///
/// `instance` must be a live pointer `create` returned.
unsafe fn engine<'a>(instance: *mut c_void) -> &'a mut Engine {
    // SAFETY: as above.
    unsafe { &mut *instance.cast::<Engine>() }
}

fn status(result: Result<(), String>, error: &ByteSink) -> u32 {
    match result {
        Ok(()) => 0,
        Err(message) => {
            // SAFETY: the caller made `error` valid for this call.
            unsafe { error.send(message.as_bytes()) };
            1
        }
    }
}

unsafe extern "C" fn create(snapshot: FfiSlice<u8>, error: ByteSink) -> *mut c_void {
    // SAFETY: the caller passes bytes valid for the call.
    match Engine::new(unsafe { snapshot.as_slice() }) {
        Ok(engine) => Box::into_raw(Box::new(engine)).cast(),
        Err(message) => {
            status(Err(message), &error);
            std::ptr::null_mut()
        }
    }
}

unsafe extern "C" fn destroy(instance: *mut c_void) {
    // SAFETY: the caller passes a pointer `create` returned, once.
    drop(unsafe { Box::from_raw(instance.cast::<Engine>()) });
}

unsafe extern "C" fn add_plugin(
    instance: *mut c_void,
    plugin: *const PluginDescriptor,
    error: ByteSink,
) -> u32 {
    // SAFETY: the caller passes a live instance and a descriptor it keeps
    // valid until the systems are cleared.
    let result = unsafe {
        match plugin.as_ref() {
            Some(descriptor) => engine(instance).add_plugin(descriptor),
            None => Err("plugin: null descriptor".into()),
        }
    };
    status(result, &error)
}

unsafe extern "C" fn clear_plugins(instance: *mut c_void) {
    // SAFETY: the caller passes a live instance.
    unsafe { engine(instance) }.clear_plugins();
}

unsafe extern "C" fn wire(instance: *mut c_void, error: ByteSink) -> u32 {
    // SAFETY: the caller passes a live instance.
    status(unsafe { engine(instance) }.wire(), &error)
}

unsafe extern "C" fn set_compute(instance: *mut c_void, compute: ComputeVtable) {
    // SAFETY: the caller passes a live instance.
    unsafe { engine(instance) }.set_compute(Box::new(VtableCompute(compute)));
}

unsafe extern "C" fn tick(instance: *mut c_void, count: u64, error: ByteSink) -> u32 {
    // SAFETY: the caller passes a live instance.
    status(unsafe { engine(instance) }.tick(count), &error)
}

unsafe extern "C" fn slice(instance: *mut c_void, error: ByteSink) -> u32 {
    // SAFETY: the caller passes a live instance.
    match unsafe { engine(instance) }.slice() {
        Ok(done) => u32::from(done),
        Err(message) => status(Err(message), &error).saturating_add(1),
    }
}

unsafe extern "C" fn snapshot(instance: *const c_void, out: ByteSink) {
    // SAFETY: the caller passes a live instance and a sink valid for the call.
    unsafe { out.send(&(*instance.cast::<Engine>()).snapshot()) };
}

unsafe extern "C" fn load(instance: *mut c_void, snapshot: FfiSlice<u8>, error: ByteSink) -> u32 {
    // SAFETY: the caller passes a live instance and bytes valid for the call.
    status(
        unsafe { engine(instance).load(snapshot.as_slice()) },
        &error,
    )
}

unsafe extern "C" fn delta(instance: *mut c_void, out: ByteSink) {
    // SAFETY: the caller passes a live instance and a sink valid for the call.
    unsafe { out.send(engine(instance).delta()) };
}

unsafe extern "C" fn push_input(instance: *mut c_void, tick: u64, kind: u32, words: FfiSlice<u32>) {
    // SAFETY: the caller passes a live instance and words valid for the call.
    let words = unsafe { words.as_slice() }.to_vec();
    // SAFETY: as above.
    unsafe { engine(instance) }.push_input(antwika_domain::input::InputEvent { tick, kind, words });
}

unsafe extern "C" fn timings(instance: *mut c_void, out: ByteSink) {
    // SAFETY: the caller passes a live instance and a sink valid for the call.
    unsafe { out.send(engine(instance).timings().as_bytes()) };
}
