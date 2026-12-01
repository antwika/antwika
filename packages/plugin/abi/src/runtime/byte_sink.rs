//! Bytes handed back across the boundary.

use crate::descriptor::FfiSlice;
use std::ffi::c_void;

/// Where a callee writes bytes: a result, a text, an error message.
#[repr(C)]
#[derive(Debug)]
pub struct ByteSink {
    /// The caller's state.
    pub state: *mut c_void,
    /// Appends bytes.
    pub write: unsafe extern "C" fn(state: *mut c_void, bytes: FfiSlice<u8>),
}

unsafe extern "C" fn append(state: *mut c_void, bytes: FfiSlice<u8>) {
    // SAFETY: `state` is the `Vec` `into` borrowed, alive for the call.
    let target = unsafe { &mut *state.cast::<Vec<u8>>() };
    // SAFETY: the callee passes bytes valid for the call.
    target.extend_from_slice(unsafe { bytes.as_slice() });
}

impl ByteSink {
    /// A sink appending to `target`, which must outlive every use.
    #[must_use]
    pub fn into(target: &mut Vec<u8>) -> Self {
        Self {
            state: std::ptr::from_mut(target).cast(),
            write: append,
        }
    }

    /// Writes bytes.
    ///
    /// # Safety
    ///
    /// The sink must be one the caller made valid for this call.
    pub unsafe fn send(&self, bytes: &[u8]) {
        // SAFETY: as above.
        unsafe { (self.write)(self.state, FfiSlice::borrowed(bytes)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_to_a_vec() {
        let mut out = Vec::new();
        let sink = ByteSink::into(&mut out);
        // SAFETY: `out` outlives the sink.
        unsafe {
            sink.send(b"ab");
            sink.send(b"c");
        }
        assert_eq!(out, b"abc");
    }
}
