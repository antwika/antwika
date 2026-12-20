//! A plugin written without the workspace's crates, mirroring the C
//! layout of `antwika-abi` by hand. Its one system writes 42 into every
//! value of its written column.
#![allow(dead_code, unexpected_cfgs)]

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Str {
    ptr: *const u8,
    len: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Slice<T> {
    ptr: *const T,
    len: u32,
}

unsafe impl Sync for Str {}
unsafe impl<T> Sync for Slice<T> {}

#[repr(C)]
pub struct SchemaEntry {
    component: Str,
    hash: [u8; 32],
}

#[repr(C)]
pub struct ColumnMut {
    words: u32,
    slots: Slice<u32>,
    values: *mut u32,
    values_len: u32,
    merge: Slice<u32>,
}

#[repr(C)]
pub struct Context {
    tick: u64,
    seed: u64,
    lineage: u64,
    frame: u64,
    generations: Slice<u32>,
    reads: Slice<u8>,
    writes: Slice<ColumnMut>,
}

#[repr(C)]
pub struct SystemEntry {
    name: Str,
    reads: Slice<Str>,
    writes: Slice<Str>,
    spawns: Slice<Str>,
    wgsl: Str,
    split: bool,
    cpu: unsafe extern "C" fn(*const Context) -> u32,
}

#[repr(C)]
pub struct PluginDescriptor {
    abi_version: u32,
    name: Str,
    version: Str,
    schemas: Slice<SchemaEntry>,
    systems: Slice<SystemEntry>,
}

const fn s(value: &'static str) -> Str {
    Str { ptr: value.as_ptr(), len: value.len() as u32 }
}

unsafe extern "C" fn answer(context: *const Context) -> u32 {
    let context = unsafe { &*context };
    let writes = unsafe { std::slice::from_raw_parts(context.writes.ptr, context.writes.len as usize) };
    for column in writes {
        let values = unsafe { std::slice::from_raw_parts_mut(column.values, column.values_len as usize) };
        values.fill(42);
    }
    0
}

static WRITES: [Str; 1] = [s("Answer")];
static SYSTEMS: [SystemEntry; 1] = [SystemEntry {
    name: s("answer"),
    reads: Slice { ptr: std::ptr::null(), len: 0 },
    writes: Slice { ptr: WRITES.as_ptr(), len: 1 },
    spawns: Slice { ptr: std::ptr::null(), len: 0 },
    wgsl: s(""),
    split: false,
    cpu: answer,
}];

static DESCRIPTOR: PluginDescriptor = PluginDescriptor {
    abi_version: if cfg!(wrong_abi) { 99 } else { 10 },
    name: s("fixture"),
    version: s("0.0.1"),
    schemas: Slice { ptr: std::ptr::null(), len: 0 },
    systems: Slice { ptr: SYSTEMS.as_ptr(), len: 1 },
};

#[cfg(not(no_entry))]
#[unsafe(no_mangle)]
pub extern "C" fn antwika_plugin_v1() -> *const PluginDescriptor {
    if cfg!(null_entry) { std::ptr::null() } else { &DESCRIPTOR }
}

#[cfg(no_entry)]
#[unsafe(no_mangle)]
pub extern "C" fn something_else() -> u32 {
    DESCRIPTOR.abi_version
}
