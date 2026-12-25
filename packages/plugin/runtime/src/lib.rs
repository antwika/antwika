//! The app's side of the engine and composition plugins (D-05, D-42).
//!
//! A [`Runtime`] holds the two function tables, linked in or loaded from
//! libraries, and checks their ABI version. It composes an instance's
//! tick 0 and makes [`EngineInstance`]s, which own their plugins'
//! libraries for as long as the engine uses them.

use antwika_abi::ABI_VERSION;
use antwika_abi::descriptor::{FfiSlice, FfiStr};
use antwika_abi::runtime::{
    ByteSink, CompositionApi, ComputeVtable, DataVtable, Delta, EngineApi, Manifest, RawPlugin,
};
use antwika_ports::compute::{Compute, ComputeError};
use antwika_ports::data_source::DataSource;
use antwika_ports::system::{KernelInput, KernelOutput};
use std::any::Any;
use std::ffi::c_void;
use std::sync::Arc;

pub mod distant;

/// What keeps a runtime's libraries loaded.
pub type Libraries = Arc<dyn Any + Send + Sync>;

/// The engine and composition tables, and what keeps them valid.
#[derive(Clone)]
pub struct Runtime {
    engine: *const EngineApi,
    composition: *const CompositionApi,
    _libraries: Option<Libraries>,
}

// SAFETY: the tables are immutable statics in a library `libraries`
// keeps loaded, or in the app.
unsafe impl Send for Runtime {}
// SAFETY: as above.
unsafe impl Sync for Runtime {}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl Runtime {
    /// Tables linked into the app.
    ///
    /// # Errors
    ///
    /// A table built for another ABI version.
    pub fn linked(
        engine: &'static EngineApi,
        composition: &'static CompositionApi,
    ) -> Result<Self, String> {
        // SAFETY: the tables are 'static.
        unsafe { Self::from_tables(engine, composition, None) }
    }

    /// Tables from loaded libraries.
    ///
    /// # Errors
    ///
    /// A null table, or one built for another ABI version.
    ///
    /// # Safety
    ///
    /// Non-null tables must stay valid while `libraries` lives.
    pub unsafe fn from_tables(
        engine: *const EngineApi,
        composition: *const CompositionApi,
        libraries: Option<Libraries>,
    ) -> Result<Self, String> {
        // SAFETY: the caller guarantees non-null tables are valid.
        let versions = unsafe {
            (
                engine.as_ref().map(|t| t.abi_version),
                composition.as_ref().map(|t| t.abi_version),
            )
        };
        match versions {
            (Some(ABI_VERSION), Some(ABI_VERSION)) => Ok(Self {
                engine,
                composition,
                _libraries: libraries,
            }),
            (None, _) | (_, None) => Err("a null engine or composition table".into()),
            (engine, composition) => Err(format!(
                "engine ABI {}, composition ABI {}, expected {ABI_VERSION}",
                engine.unwrap_or_default(),
                composition.unwrap_or_default()
            )),
        }
    }

    fn engine_api(&self) -> &EngineApi {
        // SAFETY: checked non-null in `from_tables`, valid while `self` lives.
        unsafe { &*self.engine }
    }

    /// Builds tick 0 of the composition at `path`: its snapshot bytes and
    /// manifest.
    ///
    /// # Errors
    ///
    /// The composition's message.
    pub fn compose(
        &self,
        path: &str,
        data: &dyn DataSource,
    ) -> Result<(Vec<u8>, Manifest), String> {
        let (mut world, mut manifest, mut error) = (Vec::new(), Vec::new(), Vec::new());
        let vtable = DataVtable::new(&data);
        // SAFETY: checked non-null in `from_tables`; every argument outlives the call.
        let status = unsafe {
            ((*self.composition).compose)(
                FfiStr::borrowed(path),
                &vtable,
                ByteSink::into(&mut world),
                ByteSink::into(&mut manifest),
                ByteSink::into(&mut error),
            )
        };
        if status != 0 {
            return Err(text(&error));
        }
        Ok((world, Manifest::decode(&text(&manifest))?))
    }

    /// A new engine instance at a snapshot's state, without systems.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot.
    pub fn engine(&self, snapshot: &[u8]) -> Result<EngineInstance, String> {
        let mut error = Vec::new();
        // SAFETY: the table is valid; the arguments outlive the call.
        let instance = unsafe {
            (self.engine_api().create)(FfiSlice::borrowed(snapshot), ByteSink::into(&mut error))
        };
        if instance.is_null() {
            return Err(text(&error));
        }
        Ok(EngineInstance {
            runtime: self.clone(),
            instance,
            plugins: Vec::new(),
            got: Vec::new(),
        })
    }
}

/// A running engine instance and the plugins it uses.
pub struct EngineInstance {
    runtime: Runtime,
    instance: *mut c_void,
    plugins: Vec<RawPlugin>,
    /// The last delta's bytes followed: their room is used again.
    got: Vec<u8>,
}

// SAFETY: the instance is used through `&mut self` or `&self` calls only,
// and the engine holds no thread-bound state.
unsafe impl Send for EngineInstance {}

impl Drop for EngineInstance {
    fn drop(&mut self) {
        // SAFETY: the instance is live and destroyed once, before its
        // plugins' libraries are released.
        unsafe { (self.runtime.engine_api().destroy)(self.instance) }
    }
}

/// A shared compute adapter, so each new instance can borrow it.
struct Shared(Arc<dyn Compute>);

impl Compute for Shared {
    fn run(
        &self,
        wgsl: &str,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError> {
        self.0.run(wgsl, input, output)
    }
}

impl EngineInstance {
    fn call(&self, f: impl FnOnce(&EngineApi, ByteSink) -> u32) -> Result<(), String> {
        let mut error = Vec::new();
        let status = f(self.runtime.engine_api(), ByteSink::into(&mut error));
        if status == 0 {
            Ok(())
        } else {
            Err(text(&error))
        }
    }

    /// Adds a plugin's systems; the engine checks its version and schemas.
    /// Wire again afterwards.
    ///
    /// # Errors
    ///
    /// The engine's refusal.
    pub fn add_plugin(&mut self, plugin: RawPlugin) -> Result<(), String> {
        // SAFETY: the instance is live and `plugin` keeps the descriptor
        // valid; it is stored below for as long as the engine uses it.
        self.call(|api, error| unsafe {
            (api.add_plugin)(self.instance, plugin.descriptor, error)
        })?;
        self.plugins.push(plugin);
        Ok(())
    }

    /// Wires the systems.
    ///
    /// # Errors
    ///
    /// A broken wiring rule.
    pub fn wire(&mut self) -> Result<(), String> {
        // SAFETY: the instance is live.
        self.call(|api, error| unsafe { (api.wire)(self.instance, error) })
    }

    /// Swaps every plugin for `plugins` and wires them (D-18); on failure
    /// the old plugins are wired again and the error returned.
    ///
    /// # Errors
    ///
    /// A plugin the engine refuses, or wiring that fails.
    pub fn replace_plugins(&mut self, plugins: Vec<RawPlugin>) -> Result<(), String> {
        let old = std::mem::take(&mut self.plugins);
        let attempt = self.install(plugins);
        if attempt.is_err() {
            let restored = self.install(old);
            debug_assert!(restored.is_ok(), "the old plugins wired before");
        }
        attempt
    }

    fn install(&mut self, plugins: Vec<RawPlugin>) -> Result<(), String> {
        // SAFETY: the instance is live.
        unsafe { (self.runtime.engine_api().clear_plugins)(self.instance) };
        self.plugins.clear();
        plugins
            .into_iter()
            .try_for_each(|plugin| self.add_plugin(plugin))?;
        self.wire()
    }

    /// Lends systems placed on the GPU a GPU.
    pub fn set_compute(&mut self, compute: Arc<dyn Compute>) {
        let vtable = ComputeVtable::new(Box::new(Shared(compute)));
        // SAFETY: the instance is live; the engine takes the vtable.
        unsafe { (self.runtime.engine_api().set_compute)(self.instance, vtable) };
    }

    /// Runs ticks.
    ///
    /// # Errors
    ///
    /// Not wired, or a tick that fails.
    pub fn tick(&mut self, count: u64) -> Result<(), String> {
        // SAFETY: the instance is live.
        self.call(|api, error| unsafe { (api.tick)(self.instance, count, error) })
    }

    /// Works out a piece of the next tick (D-462): whether that was its
    /// last, and the tick is done.
    ///
    /// # Errors
    ///
    /// Not wired, or a tick that fails.
    pub fn slice(&mut self) -> Result<bool, String> {
        let mut error = Vec::new();
        let sink = ByteSink::into(&mut error);
        // SAFETY: the instance is live; `error` outlives the call.
        let state = unsafe { (self.runtime.engine_api().slice)(self.instance, sink) };
        if state > 1 {
            Err(text(&error))
        } else {
            Ok(state == 1)
        }
    }

    /// The time each system and step took since the last call, each
    /// name with its time and its runs (D-427).
    pub fn timings(&mut self) -> Vec<(String, std::time::Duration, u64)> {
        let mut bytes = Vec::new();
        // SAFETY: the instance is live; `bytes` outlives the call.
        unsafe { (self.runtime.engine_api().timings)(self.instance, ByteSink::into(&mut bytes)) };
        String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let name = fields.next()?.to_string();
                let nanos: u64 = fields.next()?.parse().ok()?;
                let runs: u64 = fields.next()?.parse().ok()?;
                Some((name, std::time::Duration::from_nanos(nanos), runs))
            })
            .collect()
    }

    /// The state as snapshot bytes.
    #[must_use]
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        // SAFETY: the instance is live; `bytes` outlives the call.
        unsafe { (self.runtime.engine_api().snapshot)(self.instance, ByteSink::into(&mut bytes)) };
        bytes
    }

    /// Replaces the state with a snapshot's and wires the systems to it.
    ///
    /// # Errors
    ///
    /// Bytes that are not a snapshot, or wiring that fails; the state is
    /// kept.
    pub fn load(&mut self, snapshot: &[u8]) -> Result<(), String> {
        // SAFETY: the instance is live; the bytes outlive the call.
        self.call(|api, error| unsafe {
            (api.load)(self.instance, FfiSlice::borrowed(snapshot), error)
        })
    }

    /// What changed since the last call, as a [`Delta`]'s bytes: for a
    /// copy of the world somewhere else (D-480).
    pub fn changes(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        // SAFETY: the instance is live; `bytes` outlives the call.
        unsafe { (self.runtime.engine_api().delta)(self.instance, ByteSink::into(&mut bytes)) };
        bytes
    }

    /// What changed since the last call (see [`Delta`]).
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta.
    pub fn delta(&mut self) -> Result<Delta, String> {
        Delta::decode(&self.changes())
    }

    /// Brings `world`, a copy of the instance's as it was at the last
    /// call, up to date with what changed since (D-455): the delta's
    /// bytes read straight into it, in room kept from call to call.
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta, or that do not fit the copy.
    pub fn follow(&mut self, world: &mut antwika_domain::world::World) -> Result<(), String> {
        let mut bytes = std::mem::take(&mut self.got);
        bytes.clear();
        // SAFETY: the instance is live; `bytes` outlives the call.
        unsafe { (self.runtime.engine_api().delta)(self.instance, ByteSink::into(&mut bytes)) };
        let followed = Delta::follow(&bytes, world);
        self.got = bytes;
        followed
    }

    /// Queues an input event for the tick it names.
    pub fn push_input(&mut self, event: &antwika_domain::input::InputEvent) {
        let words = FfiSlice::borrowed(&event.words);
        // SAFETY: the instance is live; the words outlive the call.
        unsafe {
            (self.runtime.engine_api().push_input)(self.instance, event.tick, event.kind, words)
        };
    }

    /// The plugins in use.
    #[must_use]
    pub fn plugins(&self) -> &[RawPlugin] {
        &self.plugins
    }
}
