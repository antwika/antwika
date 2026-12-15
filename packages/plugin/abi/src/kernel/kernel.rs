//! The safe view of a kernel call.

use super::KernelContext;
use super::context::ColumnView;
use crate::command_words::{PluginCommand, encode};
use crate::descriptor::FfiSlice;
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;

/// A written column, or the chunk of it this call owns.
#[derive(Debug)]
pub struct WriteColumn<'a> {
    /// Words per value.
    pub words: u32,
    /// The slots of the values.
    pub slots: &'a [u32],
    /// The values of tick N+1, filled with tick N's values.
    pub values: &'a mut [u32],
}

impl WriteColumn<'_> {
    /// Each slot with its value.
    pub fn entries(&mut self) -> impl Iterator<Item = (u32, &mut [u32])> {
        let words = usize::try_from(self.words).unwrap_or(1).max(1);
        self.slots
            .iter()
            .copied()
            .zip(self.values.chunks_mut(words))
    }
}

/// One kernel call: tick N's frozen columns, the columns to write, the
/// settings, the input and a way to send commands.
pub struct Kernel<'a> {
    context: &'a KernelContext,
    reads: Vec<ColumnRef<'a>>,
    writes: Vec<WriteColumn<'a>>,
}

impl<'a> Kernel<'a> {
    /// Wraps a raw context.
    ///
    /// # Safety
    ///
    /// Every pointer in `context` must be valid as its length says for
    /// `'a`, and the written values must not be aliased elsewhere.
    #[must_use]
    pub unsafe fn from_context(context: &'a KernelContext) -> Self {
        // SAFETY: the caller guarantees the context's pointers.
        let reads = unsafe { context.reads.as_slice() }
            .iter()
            // SAFETY: as above.
            .map(|view| unsafe { column(view) })
            .collect();
        // SAFETY: as above.
        let writes = unsafe { context.writes.as_slice() }
            .iter()
            .map(|column| WriteColumn {
                words: column.words,
                // SAFETY: as above.
                slots: unsafe { column.slots.as_slice() },
                // SAFETY: as above; the host gives each call disjoint values.
                values: unsafe { slice_mut(column.values, column.values_len) },
            })
            .collect();
        Self {
            context,
            reads,
            writes,
        }
    }

    /// The tick being computed from.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.context.tick
    }

    /// The world's lineage: no other world has it, not even a copy of
    /// this one (D-86). What a kernel keeps under it from one tick to
    /// the next must never change what the kernel computes.
    #[must_use]
    pub fn lineage(&self) -> u64 {
        self.context.lineage
    }

    /// This run of the tick (D-99): the same for every system in it and
    /// never for another, so what is shared under it was worked out from
    /// this very world. `0` shares nothing.
    #[must_use]
    pub fn frame(&self) -> u64 {
        self.context.frame
    }

    /// The world's seed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.context.seed
    }

    /// A read column by declared position; empty if there is none.
    #[must_use]
    pub fn read(&self, index: usize) -> ColumnRef<'a> {
        self.reads.get(index).copied().unwrap_or(ColumnRef {
            words: 0,
            slots: &[],
            values: &[],
            sparse: &[],
        })
    }

    /// The written columns, in declared order.
    pub fn writes(&mut self) -> &mut [WriteColumn<'a>] {
        &mut self.writes
    }

    /// The generation of every slot in tick N.
    #[must_use]
    pub fn generations(&self) -> &'a [u32] {
        // SAFETY: guaranteed by `from_context`.
        unsafe { self.context.generations.as_slice() }
    }

    /// Whether an entity reference is live in tick N.
    #[must_use]
    pub fn is_alive(&self, entity: Entity) -> bool {
        usize::try_from(entity.slot)
            .ok()
            .and_then(|slot| self.generations().get(slot))
            == Some(&entity.generation)
    }

    /// An integer setting, or `default`.
    #[must_use]
    pub fn setting(&self, key: &str, default: i64) -> i64 {
        self.setting_given(key).unwrap_or(default)
    }

    /// The setting `key` as the composition gives it, or none: for a game
    /// that keeps no defaults in its code.
    #[must_use]
    pub fn setting_given(&self, key: &str) -> Option<i64> {
        // SAFETY: guaranteed by `from_context`.
        unsafe { self.context.config.as_slice() }
            .iter()
            // SAFETY: as above.
            .find(|entry| unsafe { entry.key.as_str() } == Some(key))
            .map(|entry| entry.value)
    }

    /// This tick's input events: kind and words.
    pub fn inputs(&self) -> impl Iterator<Item = (u32, &'a [u32])> {
        // SAFETY: guaranteed by `from_context`.
        unsafe { self.context.inputs.as_slice() }
            .iter()
            // SAFETY: as above.
            .map(|input| (input.kind, unsafe { input.words.as_slice() }))
    }

    /// Sends a command for the end of the tick.
    pub fn command(&self, command: &PluginCommand) {
        let words = encode(command);
        let sink = &self.context.commands;
        // SAFETY: the host's sink takes the words for the call's duration.
        unsafe { (sink.push)(sink.state, FfiSlice::borrowed(&words)) };
    }
}

/// # Safety
///
/// As [`Kernel::from_context`].
unsafe fn column(view: &ColumnView) -> ColumnRef<'_> {
    // SAFETY: the caller guarantees the view's pointers.
    unsafe {
        ColumnRef {
            words: view.words,
            slots: view.slots.as_slice(),
            values: view.values.as_slice(),
            sparse: view.sparse.as_slice(),
        }
    }
}

/// # Safety
///
/// A non-null pointer must be valid and unaliased for `len` words.
pub(crate) unsafe fn slice_mut<'a>(ptr: *mut u32, len: u32) -> &'a mut [u32] {
    if ptr.is_null() || len == 0 {
        return &mut [];
    }
    // SAFETY: the caller guarantees the pointer and length.
    unsafe { std::slice::from_raw_parts_mut(ptr, usize::try_from(len).unwrap_or(0)) }
}
