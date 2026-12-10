//! The native plugin host (D-05): loads `.so` and `.dll` plugins from a
//! folder, and the engine and composition plugins.
//!
//! Each load copies the library to a fresh temporary file first. The
//! original can then be rebuilt while the instance runs, and loading it
//! again gives the new code: that is a hot swap (D-18). The old copy
//! stays loaded until the last thing using it is dropped.

use antwika_abi::ENTRY_SYMBOL;
use antwika_abi::descriptor::PluginDescriptor;
use antwika_abi::host::load_descriptor;
use antwika_abi::runtime::{
    COMPOSITION_SYMBOL, CompositionApi, ENGINE_SYMBOL, EngineApi, RawPlugin, RawPluginHost,
};
use antwika_domain::schema::SchemaHash;
use antwika_ports::plugin_host::{LoadedPlugin, PluginError, PluginHost};
use antwika_runtime::Runtime;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

static COPIES: AtomicU32 = AtomicU32::new(0);

/// The engine library's name, as `cargo xtask plugins` builds it.
pub const ENGINE_LIBRARY: &str = "antwika_engine";
/// The composition library's name.
pub const COMPOSITION_LIBRARY: &str = "antwika_composition";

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

    /// Loads a copy of a library and returns it with the pointer its
    /// entry symbol returns.
    fn open(
        &self,
        name: &str,
        symbol: &str,
    ) -> Result<(Arc<libloading::Library>, *const ()), PluginError> {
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
        // SAFETY: loading runs the library's initializers; plugins are
        // trusted native code, as the design accepts (D-05).
        let library = unsafe { libloading::Library::new(&copy) }
            .map_err(|error| invalid(error.to_string()))?;
        // The copy is mapped now; removing the file leaves it loaded.
        // Windows refuses to remove a loaded library's file, so there the
        // copy stays until the library is unloaded.
        let _ = std::fs::remove_file(&copy);
        // SAFETY: every entry symbol is a function without arguments
        // returning a pointer to a static table.
        let entry = unsafe { library.get::<extern "C" fn() -> *const ()>(symbol.as_bytes()) }
            .map_err(|_| invalid(format!("no `{symbol}` symbol")))?;
        let table = entry();
        Ok((Arc::new(library), table))
    }

    /// Loads the engine and composition libraries from the folder.
    ///
    /// # Errors
    ///
    /// A missing library or symbol, or a table for another ABI version.
    pub fn runtime(&self) -> Result<Runtime, String> {
        let message = |error: PluginError| format!("{error:?}");
        let (engine_library, engine) = self.open(ENGINE_LIBRARY, ENGINE_SYMBOL).map_err(message)?;
        let (composition_library, composition) = self
            .open(COMPOSITION_LIBRARY, COMPOSITION_SYMBOL)
            .map_err(message)?;
        let libraries: Arc<dyn std::any::Any + Send + Sync> =
            Arc::new((engine_library, composition_library));
        // SAFETY: the tables are statics in the libraries `libraries` keeps.
        unsafe {
            Runtime::from_tables(
                engine.cast::<EngineApi>(),
                composition.cast::<CompositionApi>(),
                Some(libraries),
            )
        }
    }
}

impl RawPluginHost for NativeHost {
    fn raw(&mut self, name: &str) -> Result<RawPlugin, PluginError> {
        let (library, descriptor) = self.open(name, ENTRY_SYMBOL)?;
        if descriptor.is_null() {
            return Err(PluginError::Invalid {
                plugin: name.to_string(),
                reason: "null descriptor".into(),
            });
        }
        Ok(RawPlugin {
            descriptor: descriptor.cast::<PluginDescriptor>(),
            library: Some(library),
        })
    }
}

impl PluginHost for NativeHost {
    fn load(
        &mut self,
        name: &str,
        schemas: &BTreeMap<String, SchemaHash>,
    ) -> Result<LoadedPlugin, PluginError> {
        let raw = self.raw(name)?;
        // SAFETY: the plugin's descriptor is a static in its library,
        // which every system keeps loaded.
        unsafe { load_descriptor(&*raw.descriptor, schemas, raw.library) }
    }
}
