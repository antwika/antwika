//! The trait plugin authors implement, and its C entry point.

use super::{Kernel, KernelContext};

/// A CPU kernel, written against the safe [`Kernel`] view.
pub trait CpuKernel {
    /// Runs the kernel.
    ///
    /// # Errors
    ///
    /// A non-zero error code the host reports with the system's name.
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32>;
}

/// The C entry point for a [`CpuKernel`]; put `run_kernel::<K>` in a
/// [`crate::descriptor::SystemEntry`].
///
/// # Safety
///
/// `context` must be null or valid as [`Kernel::from_context`] requires.
pub unsafe extern "C" fn run_kernel<K: CpuKernel>(context: *const KernelContext) -> u32 {
    // SAFETY: the host passes a valid context or null.
    let Some(context) = (unsafe { context.as_ref() }) else {
        return u32::MAX;
    };
    // SAFETY: the host guarantees the context's pointers.
    let mut kernel = unsafe { Kernel::from_context(context) };
    match K::run(&mut kernel) {
        Ok(()) => 0,
        Err(code) => code.max(1),
    }
}
