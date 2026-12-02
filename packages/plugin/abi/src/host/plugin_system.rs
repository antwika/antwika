//! A plugin's system, as the engine sees it.

use crate::command_words::{PluginCommand, decode};
use crate::descriptor::SystemEntry;
use crate::kernel::bridge::with_context;
use antwika_domain::command::Command;
use antwika_ports::system::{KernelError, KernelInput, KernelOutput, System, SystemDescriptor};
use std::any::Any;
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

impl System for PluginSystem {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.descriptor
    }

    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError> {
        // SAFETY: every pointer in the context borrows data that outlives
        // the call, and each written column is this call's alone.
        let (status, commands) = with_context(input, output, |context| unsafe {
            (self.entry.cpu)(context)
        });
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
        // A plugin knows its writes, not the world's ids: the world wants
        // a spawn's components in id order.
        PluginCommand::Spawn(components) => {
            let mut components = components
                .into_iter()
                .map(|(write, value)| Some((id(write)?, value)))
                .collect::<Option<Vec<_>>>()?;
            components.sort_by_key(|(id, _)| *id);
            Command::Spawn(components)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spawn_lists_its_components_in_world_order() {
        let spawn = PluginCommand::Spawn(vec![(0, vec![1]), (1, vec![])]);
        assert_eq!(
            to_command(spawn, &[7, 3]),
            Some(Command::Spawn(vec![(3, vec![]), (7, vec![1])]))
        );
    }
}
