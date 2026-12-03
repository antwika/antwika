//! Converting between the engine's kernel inputs and the C context, in
//! both directions: the engine calls plugins' kernels with a context, and
//! an app's GPU adapter, called through a vtable, gets the context back
//! as kernel inputs.

use super::context::{ColumnMut, ColumnView, CommandSink, ConfigEntry, InputView, KernelContext};
use crate::descriptor::{FfiSlice, FfiStr};
use antwika_domain::input::InputEvent;
use antwika_domain::storage::ColumnRef;
use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
use std::collections::BTreeMap;
use std::ffi::c_void;

unsafe extern "C" fn push(state: *mut c_void, words: FfiSlice<u32>) {
    // SAFETY: `state` is the `Vec` `with_context` passed in, alive for the call.
    let commands = unsafe { &mut *state.cast::<Vec<Vec<u32>>>() };
    // SAFETY: the kernel passes words valid for the call.
    commands.push(unsafe { words.as_slice() }.to_vec());
}

/// Calls `f` with a C context borrowing `input` and `output`; returns its
/// result and the commands sent to the context's sink, as words.
pub fn with_context<R>(
    input: &KernelInput<'_>,
    output: &mut KernelOutput<'_>,
    f: impl FnOnce(&KernelContext) -> R,
) -> (R, Vec<Vec<u32>>) {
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
            merge: FfiSlice::borrowed(column.merge),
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
        lineage: input.lineage,
        frame: input.frame,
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
    let result = f(&context);
    (result, commands)
}

/// Calls `f` with kernel inputs and outputs read from a C context.
/// Commands `f` adds to the output are dropped: GPU kernels send none.
///
/// # Safety
///
/// Every pointer in `context` must be valid as its length says for the
/// call, and the written values must not be aliased elsewhere.
pub unsafe fn with_io<R>(
    context: &KernelContext,
    f: impl FnOnce(&KernelInput<'_>, &mut KernelOutput<'_>) -> R,
) -> R {
    // SAFETY: the caller guarantees the context's pointers.
    let reads: Vec<ColumnRef<'_>> = unsafe { context.reads.as_slice() }
        .iter()
        // SAFETY: as above.
        .map(|view| unsafe {
            ColumnRef {
                words: view.words,
                slots: view.slots.as_slice(),
                values: view.values.as_slice(),
                sparse: view.sparse.as_slice(),
            }
        })
        .collect();
    // SAFETY: as above.
    let config: BTreeMap<String, i64> = unsafe { context.config.as_slice() }
        .iter()
        // SAFETY: as above.
        .map(|entry| {
            (
                unsafe { entry.key.as_str() }
                    .unwrap_or_default()
                    .to_string(),
                entry.value,
            )
        })
        .collect();
    // SAFETY: as above.
    let inputs: Vec<InputEvent> = unsafe { context.inputs.as_slice() }
        .iter()
        // SAFETY: as above.
        .map(|view| InputEvent {
            tick: view.tick,
            kind: view.kind,
            words: unsafe { view.words.as_slice() }.to_vec(),
        })
        .collect();
    let input = KernelInput {
        tick: context.tick,
        seed: context.seed,
        lineage: context.lineage,
        frame: context.frame,
        // SAFETY: as above.
        generations: unsafe { context.generations.as_slice() },
        reads: &reads,
        write_ids: &[],
        config: &config,
        inputs: &inputs,
    };
    // SAFETY: as above; each written column's values are this call's alone.
    let writes = unsafe { context.writes.as_slice() }
        .iter()
        .map(|column| ColumnWrite {
            words: column.words,
            // SAFETY: as above.
            slots: unsafe { column.slots.as_slice() },
            // SAFETY: as above.
            values: unsafe { super::kernel::slice_mut(column.values, column.values_len) },
            // SAFETY: as above.
            merge: unsafe { column.merge.as_slice() },
        })
        .collect();
    let mut output = KernelOutput {
        writes,
        commands: Vec::new(),
    };
    f(&input, &mut output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::storage::SparseSet;

    #[test]
    fn a_context_round_trips_to_kernel_inputs() {
        let read = SparseSet::from_parts(1, vec![1], vec![7]).unwrap();
        let reads = [read.view()];
        let config = BTreeMap::from([("k".to_string(), 3)]);
        let events = [InputEvent {
            tick: 4,
            kind: 2,
            words: vec![9],
        }];
        let input = KernelInput {
            tick: 4,
            seed: 5,
            lineage: 0,
            frame: 0,
            generations: &[0, 0],
            reads: &reads,
            write_ids: &[],
            config: &config,
            inputs: &events,
        };
        let (slots, mut values) = ([0u32, 1], [0u32, 0]);
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 1,
                slots: &slots,
                values: &mut values,
                merge: &[],
            }],
            commands: vec![],
        };
        let ((), commands) = with_context(&input, &mut output, |context| {
            // SAFETY: the context borrows live data.
            unsafe {
                with_io(context, |input, output| {
                    assert_eq!((input.tick, input.seed), (4, 5));
                    assert_eq!(input.reads[0].get(1), Some(&[7][..]));
                    assert_eq!(input.setting("k", 0), 3);
                    assert_eq!(input.inputs, &events);
                    output.writes[0].values[1] = 42;
                });
                (context.commands.push)(context.commands.state, FfiSlice::borrowed(&[1, 2]));
            }
        });
        assert_eq!(values, [0, 42]);
        assert_eq!(commands, vec![vec![1, 2]]);
    }
}
