//! Strings and slices that cross the C boundary.

use std::marker::PhantomData;

/// A borrowed UTF-8 string: pointer and length in bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FfiStr {
    ptr: *const u8,
    len: u32,
}

// SAFETY: an `FfiStr` only ever points at immutable `'static` data or at
// data the host keeps alive and unchanged while a kernel runs.
unsafe impl Sync for FfiStr {}
// SAFETY: as above.
unsafe impl Send for FfiStr {}

impl FfiStr {
    /// The empty string.
    pub const EMPTY: Self = Self::new("");

    /// Borrows a static string.
    #[must_use]
    pub const fn new(value: &'static str) -> Self {
        Self {
            ptr: value.as_ptr(),
            len: const_len(value.len()),
        }
    }

    /// Builds a string from raw parts, as a host receives them.
    ///
    /// # Safety
    ///
    /// Reading it later requires the pointer to be valid for `len` bytes.
    #[must_use]
    pub const unsafe fn from_raw(ptr: *const u8, len: u32) -> Self {
        Self { ptr, len }
    }

    /// Borrows a string for the duration of a call.
    #[must_use]
    pub fn borrowed(value: &str) -> Self {
        Self {
            ptr: value.as_ptr(),
            len: u32::try_from(value.len()).unwrap_or(u32::MAX),
        }
    }

    /// Reads the string.
    ///
    /// # Safety
    ///
    /// The pointer must be valid for `len` bytes for `'a`.
    #[must_use]
    pub unsafe fn as_str<'a>(self) -> Option<&'a str> {
        // SAFETY: the caller guarantees the pointer and length.
        let bytes = unsafe { slice(self.ptr, self.len) };
        std::str::from_utf8(bytes).ok()
    }
}

/// A borrowed slice: pointer and element count.
#[repr(C)]
#[derive(Debug)]
pub struct FfiSlice<T> {
    ptr: *const T,
    len: u32,
    marker: PhantomData<T>,
}

impl<T> Clone for FfiSlice<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for FfiSlice<T> {}

// SAFETY: as for `FfiStr`; the elements are only read.
unsafe impl<T: Sync> Sync for FfiSlice<T> {}
// SAFETY: as above.
unsafe impl<T: Sync> Send for FfiSlice<T> {}

impl<T> FfiSlice<T> {
    /// Borrows a static slice.
    #[must_use]
    pub const fn new(value: &'static [T]) -> Self {
        Self {
            ptr: value.as_ptr(),
            len: const_len(value.len()),
            marker: PhantomData,
        }
    }

    /// Borrows a slice for the duration of a call.
    #[must_use]
    pub fn borrowed(value: &[T]) -> Self {
        Self {
            ptr: value.as_ptr(),
            len: u32::try_from(value.len()).unwrap_or(u32::MAX),
            marker: PhantomData,
        }
    }

    /// Reads the slice.
    ///
    /// # Safety
    ///
    /// The pointer must be valid for `len` elements for `'a`.
    #[must_use]
    pub unsafe fn as_slice<'a>(self) -> &'a [T] {
        // SAFETY: the caller guarantees the pointer and length.
        unsafe { slice(self.ptr, self.len) }
    }
}

/// Builds a slice from a pointer and length; a null pointer or zero
/// length gives an empty slice.
///
/// # Safety
///
/// A non-null pointer must be valid for `len` elements for `'a`.
pub(crate) unsafe fn slice<'a, T>(ptr: *const T, len: u32) -> &'a [T] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: the caller guarantees the pointer and length.
    unsafe { std::slice::from_raw_parts(ptr, usize::try_from(len).unwrap_or(0)) }
}

/// A length in a `const` context, where `TryFrom` is unavailable.
#[allow(clippy::as_conversions, reason = "const fn; the assert proves it fits")]
const fn const_len(len: usize) -> u32 {
    assert!(len <= u32::MAX as usize, "too long for the plugin ABI");
    len as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::clone_on_copy, reason = "covers the manual `Clone` impl")]
    fn strings_and_slices_round_trip() {
        static NUMBERS: [u32; 3] = [1, 2, 3];
        // SAFETY: the data is static.
        unsafe {
            assert_eq!(FfiStr::new("hi").as_str(), Some("hi"));
            assert_eq!(FfiStr::EMPTY.as_str(), Some(""));
            assert_eq!(FfiStr::borrowed("x").as_str(), Some("x"));
            assert_eq!(FfiSlice::new(&NUMBERS).as_slice(), &[1, 2, 3]);
            let copy = Clone::clone(&FfiSlice::borrowed(&NUMBERS[..1]));
            assert_eq!(copy.as_slice(), &[1]);
            let bad = [0xffu8];
            let raw = FfiStr::from_raw(bad.as_ptr(), 1);
            assert_eq!(raw.as_str(), None);
            assert!(slice::<u8>(std::ptr::null(), 4).is_empty());
        }
    }
}
