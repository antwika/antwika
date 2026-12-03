//! The compute port as a vtable: the app's GPU, lent to the engine plugin.

use super::ByteSink;
use crate::descriptor::FfiStr;
use crate::kernel::KernelContext;
use crate::kernel::bridge::{with_context, with_io};
use antwika_ports::compute::{Compute, ComputeError};
use antwika_ports::system::{KernelInput, KernelOutput};
use std::ffi::c_void;

/// A compute adapter across the boundary. The engine calls `drop` once,
/// when it no longer needs it.
#[repr(C)]
#[derive(Debug)]
pub struct ComputeVtable {
    /// The app's boxed adapter.
    pub state: *mut c_void,
    /// Runs a WGSL kernel over the context's columns.
    pub run: unsafe extern "C" fn(
        state: *mut c_void,
        wgsl: FfiStr,
        context: *const KernelContext,
        error: ByteSink,
    ) -> u32,
    /// Frees the adapter.
    pub drop: unsafe extern "C" fn(state: *mut c_void),
}

unsafe extern "C" fn run(
    state: *mut c_void,
    wgsl: FfiStr,
    context: *const KernelContext,
    error: ByteSink,
) -> u32 {
    // SAFETY: `state` is the box `new` made; the engine passes a valid
    // WGSL string and context.
    let (compute, wgsl, context) = unsafe {
        (
            &*state.cast::<Box<dyn Compute>>(),
            wgsl.as_str().unwrap_or_default(),
            &*context,
        )
    };
    // SAFETY: the context's pointers are valid for this call.
    let result = unsafe { with_io(context, |input, output| compute.run(wgsl, input, output)) };
    match result {
        Ok(()) => 0,
        Err(failure) => {
            // SAFETY: the engine made `error` valid for this call.
            unsafe { error.send(failure.0.as_bytes()) };
            1
        }
    }
}

unsafe extern "C" fn drop_compute(state: *mut c_void) {
    // SAFETY: `state` is the box `new` made, dropped once.
    drop(unsafe { Box::from_raw(state.cast::<Box<dyn Compute>>()) });
}

impl ComputeVtable {
    /// Lends `compute` across the boundary.
    #[must_use]
    pub fn new(compute: Box<dyn Compute>) -> Self {
        Self {
            state: Box::into_raw(Box::new(compute)).cast(),
            run,
            drop: drop_compute,
        }
    }
}

/// A [`ComputeVtable`] used as a compute adapter again, in the engine.
#[derive(Debug)]
pub struct VtableCompute(pub ComputeVtable);

// SAFETY: the vtable wraps a `Box<dyn Compute>`, which is Send and Sync.
unsafe impl Send for VtableCompute {}
// SAFETY: as above.
unsafe impl Sync for VtableCompute {}

impl Compute for VtableCompute {
    fn run(
        &self,
        wgsl: &str,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError> {
        let mut error = Vec::new();
        let sink = ByteSink::into(&mut error);
        let (status, _) = with_context(input, output, |context| {
            // SAFETY: the vtable is valid until dropped, and the context
            // borrows live data.
            unsafe { (self.0.run)(self.0.state, FfiStr::borrowed(wgsl), context, sink) }
        });
        if status == 0 {
            Ok(())
        } else {
            Err(ComputeError(String::from_utf8_lossy(&error).into_owned()))
        }
    }
}

impl Drop for VtableCompute {
    fn drop(&mut self) {
        // SAFETY: the vtable is dropped once, here.
        unsafe { (self.0.drop)(self.0.state) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_ports::system::ColumnWrite;
    use std::collections::BTreeMap;

    struct Doubles;

    impl Compute for Doubles {
        fn run(
            &self,
            wgsl: &str,
            _: &KernelInput<'_>,
            output: &mut KernelOutput<'_>,
        ) -> Result<(), ComputeError> {
            if wgsl == "fail" {
                return Err(ComputeError("no device".into()));
            }
            output.writes[0]
                .values
                .iter_mut()
                .for_each(|value| *value *= 2);
            Ok(())
        }
    }

    #[test]
    fn crosses_the_boundary_and_back() {
        let compute = VtableCompute(ComputeVtable::new(Box::new(Doubles)));
        let config = BTreeMap::new();
        let input = KernelInput {
            tick: 0,
            seed: 0,
            lineage: 0,
            frame: 0,
            generations: &[],
            reads: &[],
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let mut values = [3u32, 4];
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 1,
                slots: &[0, 1],
                values: &mut values,
                merge: &[],
            }],
            commands: vec![],
        };
        assert_eq!(compute.run("ok", &input, &mut output), Ok(()));
        assert_eq!(
            compute.run("fail", &input, &mut output),
            Err(ComputeError("no device".into()))
        );
        drop(output);
        assert_eq!(values, [6, 8]);
    }
}
