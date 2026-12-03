//! Systems and a compute adapter for tests.

use antwika_domain::command::Command;
use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
use antwika_ports::compute::{Compute, ComputeError};
use antwika_ports::system::{KernelError, KernelInput, KernelOutput, System, SystemDescriptor};
use std::sync::Arc;

pub fn schema(name: &str, kinds: &[FieldKind]) -> ComponentSchema {
    ComponentSchema {
        name: name.into(),
        version: 1,
        fields: kinds
            .iter()
            .enumerate()
            .map(|(index, &kind)| FieldSchema {
                name: format!("f{index}"),
                kind,
                merge: None,
                conserved: false,
            })
            .collect(),
    }
}

pub fn descriptor(
    name: &str,
    reads: &[&str],
    writes: &[&str],
    wgsl: Option<&str>,
) -> SystemDescriptor {
    SystemDescriptor {
        name: name.into(),
        reads: reads.iter().map(|s| s.to_string()).collect(),
        writes: writes.iter().map(|s| s.to_string()).collect(),
        spawns: Vec::new(),
        wgsl: wgsl.map(str::to_string),
        split: true,
    }
}

/// Writes `B = A + 1` for every entity with `B`, and `C = A` when it
/// also writes `C`.
pub struct Copy(pub SystemDescriptor);

impl System for Copy {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.0
    }

    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError> {
        let a = input.reads[0];
        for column in &mut output.writes {
            for (slot, value) in column.slots.iter().zip(column.values.iter_mut()) {
                *value = a.get(*slot).map_or(0, |v| v[0].wrapping_add(1));
            }
        }
        Ok(())
    }
}

/// Adds the `step` setting to every `Count`.
pub struct Counter(pub SystemDescriptor);

impl System for Counter {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.0
    }

    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError> {
        let step = u32::try_from(input.setting("step", 1)).unwrap_or(0);
        for value in output.writes[0].values.iter_mut() {
            *value = value.wrapping_add(step);
        }
        Ok(())
    }
}

/// Spawns one entity with component 0 set to the event's first word for
/// every input event.
pub struct Spawner(pub SystemDescriptor);

impl System for Spawner {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.0
    }

    fn run_cpu(
        &self,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), KernelError> {
        for event in input.inputs {
            output
                .commands
                .push(Command::Spawn(vec![(0, vec![event.words[0]])]));
        }
        Ok(())
    }
}

/// Always fails.
pub struct Failing(pub SystemDescriptor);

impl System for Failing {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.0
    }

    fn run_cpu(&self, _: &KernelInput<'_>, _: &mut KernelOutput<'_>) -> Result<(), KernelError> {
        Err(KernelError("broken".into()))
    }
}

/// Panics.
pub struct Panicking(pub SystemDescriptor);

impl System for Panicking {
    fn descriptor(&self) -> &SystemDescriptor {
        &self.0
    }

    fn run_cpu(&self, _: &KernelInput<'_>, _: &mut KernelOutput<'_>) -> Result<(), KernelError> {
        panic!("kernel panicked")
    }
}

/// Runs a CPU system as if it were the GPU kernel; fails for the WGSL
/// source `fail`.
pub struct FakeCompute(pub Arc<dyn System>);

impl Compute for FakeCompute {
    fn run(
        &self,
        wgsl: &str,
        input: &KernelInput<'_>,
        output: &mut KernelOutput<'_>,
    ) -> Result<(), ComputeError> {
        if wgsl == "fail" {
            return Err(ComputeError("no device".into()));
        }
        self.0
            .run_cpu(input, output)
            .map_err(|error| ComputeError(error.0))
    }
}
