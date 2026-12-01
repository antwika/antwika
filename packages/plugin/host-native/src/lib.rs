//! The native plugin host (D-05): loads `.so` and `.dll` plugins from a
//! folder.
//!
//! Each load copies the library to a fresh temporary file first. The
//! original can then be rebuilt while the instance runs, and loading it
//! again gives the new code: that is a hot swap (D-18). The old copy
//! stays loaded until its last system is dropped.

use antwika_abi::ENTRY_SYMBOL;
use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_domain::schema::SchemaHash;
use antwika_ports::plugin_host::{LoadedPlugin, PluginError, PluginHost};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

static COPIES: AtomicU32 = AtomicU32::new(0);

/// Plugins in a folder, named as compositions name them.
#[derive(Clone, Debug)]
pub struct NativeHost {
    dir: PathBuf,
    copies: PathBuf,
}

/// The file a plugin is built to: `lib<name>.so` on Linux, `<name>.dll`
/// on Windows.
#[must_use]
pub fn file_name(name: &str) -> String {
    format!(
        "{}{name}{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    )
}

impl NativeHost {
    /// Plugins in `dir`; loaded copies go to the system's temporary
    /// folder.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self::with_copies(dir, std::env::temp_dir().join("antwika-plugins"))
    }

    /// Plugins in `dir`; loaded copies go to `copies`.
    #[must_use]
    pub fn with_copies(dir: impl Into<PathBuf>, copies: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            copies: copies.into(),
        }
    }

    /// The folder plugins are loaded from.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn copy(&self, name: &str) -> Result<PathBuf, PluginError> {
        let source = self.dir.join(file_name(name));
        if !source.is_file() {
            return Err(PluginError::NotFound(source.display().to_string()));
        }
        let invalid = |reason: String| PluginError::Invalid {
            plugin: name.to_string(),
            reason,
        };
        std::fs::create_dir_all(&self.copies).map_err(|error| invalid(error.to_string()))?;
        let count = COPIES.fetch_add(1, Ordering::Relaxed);
        let copy = self.copies.join(format!(
            "{}-{count}-{}",
            std::process::id(),
            file_name(name)
        ));
        std::fs::copy(&source, &copy).map_err(|error| invalid(error.to_string()))?;
        Ok(copy)
    }
}

impl PluginHost for NativeHost {
    fn load(
        &mut self,
        name: &str,
        schemas: &BTreeMap<String, SchemaHash>,
    ) -> Result<LoadedPlugin, PluginError> {
        let copy = self.copy(name)?;
        let invalid = |reason: String| PluginError::Invalid {
            plugin: name.to_string(),
            reason,
        };
        // SAFETY: loading runs the library's initializers; plugins are
        // trusted native code, as the design accepts (D-05).
        let library = unsafe { libloading::Library::new(&copy) }
            .map_err(|error| invalid(error.to_string()))?;
        // The copy is mapped now; removing the file leaves it loaded.
        let _ = std::fs::remove_file(&copy);
        // SAFETY: the symbol has this signature in every plugin.
        let entry = unsafe {
            library.get::<extern "C" fn() -> *const PluginDescriptor>(ENTRY_SYMBOL.as_bytes())
        }
        .map_err(|_| invalid(format!("no `{ENTRY_SYMBOL}` symbol")))?;
        let descriptor = entry();
        // SAFETY: the plugin returns a pointer to its static descriptor,
        // valid while the library is loaded.
        let descriptor =
            unsafe { descriptor.as_ref() }.ok_or_else(|| invalid("null descriptor".into()))?;
        let library: Arc<dyn std::any::Any + Send + Sync> = Arc::new(library);
        // SAFETY: every system keeps `library`, and so the descriptor,
        // alive.
        unsafe { load_descriptor(descriptor, schemas, Some(library)) }
    }
}
