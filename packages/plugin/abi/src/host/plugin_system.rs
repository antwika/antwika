//! A plugin's system, as the engine sees it.

use crate::command_words::{PluginCommand, decode};
use crate::descriptor::{FfiSlice, FfiStr, SystemEntry};
use crate::kernel::{ColumnMut, ColumnView, CommandSink, ConfigEntry, InputView, KernelContext};
use antwika_domain::command::Command;
use antwika_ports::system::{KernelError, KernelInput, KernelOutput, System, SystemDescriptor};
use std::any::Any;
use std::ffi::c_void;
use std::sync::Arc;

/// A system provided by a plugin. It keeps the plugin's library loaded
/// for as long as it lives.
pub struct PluginSystem {
    descriptor: SystemDescriptor,
    entry: SystemEntry,
    _library: Option<Arc<dyn Any + Send + Sync>>,
}

// SAFETY: a `SystemEntry` points only at immutable data in the plugin,
// which `_library` keeps loaded, and at a kernel that is safe to call
// from any thread (D-18: kernels hold no state).
unsafe impl Send for PluginSystem {}
// SAFETY: as above.
unsafe impl Sync for PluginSystem {}

impl PluginSystem {
    pub(crate) fn new(
        descriptor: SystemDescriptor,
        entry: SystemEntry,
        library: Option<Arc<dyn Any + Send + Sync>>,
    ) -> Self {
        Self {
            descriptor,
            entry,
            _library: library,
        }
    }
}

unsafe extern "C" fn push(state: *mut c_void, words: FfiSlice<u32>) {
    // SAFETY: `state` is the `Vec` `run_cpu` passed in, alive for the call.
    let commands = unsafe { &mut *state.cast::<Vec<Vec<u32>>>() };
    // SAFETY: the kernel passes words valid for the call.
    commands.push(unsafe { words.as_slice() }.to_vec());
}

impl System for PluginSystem {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.descriptor
    }

    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError> {
        let reads: Vec<ColumnView> = input
            .reads
            .iter()
            .map(|column| ColumnView {
                words: column.words,
                slots: FfiSlice::borrowed(column.slots),
                values: FfiSlice::borrowed(column.values),
                sparse: FfiSlice::borrowed(column.sparse),
            })
            .collect();
        let writes: Vec<ColumnMut> = output
            .writes
            .iter_mut()
            .map(|column| ColumnMut {
                words: column.words,
                slots: FfiSlice::borrowed(column.slots),
                values: column.values.as_mut_ptr(),
                values_len: u32::try_from(column.values.len()).unwrap_or(u32::MAX),
            })
            .collect();
        let config: Vec<ConfigEntry> = input
            .config
            .iter()
            .map(|(key, value)| ConfigEntry {
                key: FfiStr::borrowed(key),
                value: *value,
            })
            .collect();
        let inputs: Vec<InputView> = input
            .inputs
            .iter()
            .map(|event| InputView {
                tick: event.tick,
                kind: event.kind,
                words: FfiSlice::borrowed(&event.words),
            })
            .collect();
        let mut commands: Vec<Vec<u32>> = Vec::new();
        let context = KernelContext {
            tick: input.tick,
            seed: input.seed,
            generations: FfiSlice::borrowed(input.generations),
            reads: FfiSlice::borrowed(&reads),
            writes: FfiSlice::borrowed(&writes),
            config: FfiSlice::borrowed(&config),
            inputs: FfiSlice::borrowed(&inputs),
            commands: CommandSink {
                state: (&raw mut commands).cast(),
                push,
            },
        };
        // SAFETY: every pointer in `context` borrows data that outlives
        // the call, and each written column is this call's alone.
        let status = unsafe { (self.entry.cpu)(&context) };
        if status != 0 {
            return Err(KernelError(format!(
                "{} failed with code {status}",
                self.descriptor.name
            )));
        }
        for words in commands {
            let command = decode(&words)
                .and_then(|command| to_command(command, input.write_ids))
                .ok_or_else(|| {
                    KernelError(format!("{} sent a malformed command", self.descriptor.name))
                })?;
            output.commands.push(command);
        }
        Ok(())
    }
}

fn to_command(command: PluginCommand, write_ids: &[u32]) -> Option<Command> {
    let id = |write: u32| write_ids.get(usize::try_from(write).ok()?).copied();
    Some(match command {
        PluginCommand::Despawn(entity) => Command::Despawn(entity),
        PluginCommand::Remove { entity, write } => Command::Remove {
            entity,
            component: id(write)?,
        },
        PluginCommand::Insert {
            entity,
            write,
            value,
        } => Command::Insert {
            entity,
            component: id(write)?,
            value,
        },
        PluginCommand::Spawn(components) => Command::Spawn(
            components
                .into_iter()
                .map(|(write, value)| Some((id(write)?, value)))
                .collect::<Option<Vec<_>>>()?,
        ),
    })
}
