//! The C function table over [`crate::compose_world`].

use antwika_abi::ABI_VERSION;
use antwika_abi::descriptor::FfiStr;
use antwika_abi::runtime::{ByteSink, CompositionApi, DataVtable, VtableData};
use antwika_domain::snapshot::encode;

pub(crate) static API: CompositionApi = CompositionApi {
    abi_version: ABI_VERSION,
    compose,
};

unsafe extern "C" fn compose(
    path: FfiStr,
    data: *const DataVtable,
    world: ByteSink,
    manifest: ByteSink,
    error: ByteSink,
) -> u32 {
    // SAFETY: the caller passes a valid path, vtable and sinks for the call.
    unsafe {
        let Some(data) = data.as_ref() else {
            error.send(b"no data source");
            return 1;
        };
        match crate::compose_world(path.as_str().unwrap_or_default(), &VtableData(data)) {
            Ok((built, description)) => {
                world.send(&encode(&built));
                manifest.send(description.encode().as_bytes());
                0
            }
            Err(failure) => {
                error.send(failure.to_string().as_bytes());
                1
            }
        }
    }
}
