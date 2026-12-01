//! The data-source port as a vtable, for the composition plugin.

use super::ByteSink;
use crate::descriptor::FfiStr;
use antwika_ports::data_source::{DataError, DataSource};
use std::ffi::c_void;

/// A data source across the boundary. `read` writes a file's bytes and
/// `list` a folder's names, one per line; both write the reason and
/// return non-zero on failure.
#[repr(C)]
#[derive(Debug)]
pub struct DataVtable {
    /// The caller's `&&dyn DataSource`.
    pub state: *const c_void,
    /// Reads a file.
    pub read: unsafe extern "C" fn(state: *const c_void, path: FfiStr, out: ByteSink) -> u32,
    /// Lists a folder.
    pub list: unsafe extern "C" fn(state: *const c_void, dir: FfiStr, out: ByteSink) -> u32,
}

unsafe fn source<'a>(state: *const c_void) -> &'a dyn DataSource {
    // SAFETY: `state` is the `&&dyn DataSource` `new` was given.
    unsafe { *state.cast::<&dyn DataSource>() }
}

fn answer(result: Result<Vec<u8>, DataError>, out: &ByteSink) -> u32 {
    let (status, bytes) = match result {
        Ok(bytes) => (0, bytes),
        Err(error) => (1, error.reason.into_bytes()),
    };
    // SAFETY: the caller made `out` valid for this call.
    unsafe { out.send(&bytes) };
    status
}

unsafe extern "C" fn read(state: *const c_void, path: FfiStr, out: ByteSink) -> u32 {
    // SAFETY: the callee passes a valid path and the state `new` made.
    let (source, path) = unsafe { (source(state), path.as_str().unwrap_or_default()) };
    answer(source.read(path), &out)
}

unsafe extern "C" fn list(state: *const c_void, dir: FfiStr, out: ByteSink) -> u32 {
    // SAFETY: as above.
    let (source, dir) = unsafe { (source(state), dir.as_str().unwrap_or_default()) };
    answer(
        source.list(dir).map(|names| names.join("\n").into_bytes()),
        &out,
    )
}

impl DataVtable {
    /// A vtable over `source`, which must outlive every use.
    #[must_use]
    pub fn new(source: &&dyn DataSource) -> Self {
        Self {
            state: std::ptr::from_ref(source).cast(),
            read,
            list,
        }
    }
}

/// A [`DataVtable`] used as a data source again, on the other side.
#[derive(Debug)]
pub struct VtableData<'a>(pub &'a DataVtable);

impl VtableData<'_> {
    fn call(
        &self,
        function: unsafe extern "C" fn(*const c_void, FfiStr, ByteSink) -> u32,
        path: &str,
    ) -> Result<Vec<u8>, DataError> {
        let mut out = Vec::new();
        // SAFETY: the vtable is valid for this call, and `out` outlives it.
        let status = unsafe {
            function(
                self.0.state,
                FfiStr::borrowed(path),
                ByteSink::into(&mut out),
            )
        };
        if status == 0 {
            Ok(out)
        } else {
            Err(DataError {
                path: path.to_string(),
                reason: String::from_utf8_lossy(&out).into_owned(),
            })
        }
    }
}

impl DataSource for VtableData<'_> {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        self.call(self.0.read, path)
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        let text = String::from_utf8_lossy(&self.call(self.0.list, dir)?).into_owned();
        Ok(text.lines().map(str::to_string).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Files;

    impl DataSource for Files {
        fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
            match path {
                "a" => Ok(b"bytes".to_vec()),
                _ => Err(DataError {
                    path: path.into(),
                    reason: "missing".into(),
                }),
            }
        }

        fn list(&self, _: &str) -> Result<Vec<String>, DataError> {
            Ok(vec!["x".into(), "y".into()])
        }
    }

    #[test]
    fn crosses_the_boundary_and_back() {
        let files = Files;
        let source: &dyn DataSource = &files;
        let vtable = DataVtable::new(&source);
        let data = VtableData(&vtable);
        assert_eq!(data.read("a"), Ok(b"bytes".to_vec()));
        assert_eq!(
            data.read("b"),
            Err(DataError {
                path: "b".into(),
                reason: "missing".into()
            })
        );
        assert_eq!(data.list("d"), Ok(vec!["x".to_string(), "y".to_string()]));
    }
}
