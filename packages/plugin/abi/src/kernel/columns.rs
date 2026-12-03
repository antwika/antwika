//! Named columns: a system declares what it reads and writes once, by
//! field and component, and the engine's lists and the kernel's columns
//! both come from that one declaration (D-98).

/// The position of `name` in `names`, for the component ids commands
/// use. Evaluated in a constant, a name that is not there fails the
/// build.
///
/// # Panics
///
/// When `name` is not in `names`.
#[must_use]
pub const fn index_of(names: &[&str], name: &str) -> u32 {
    let mut at = 0;
    while at < names.len() && !same(names[at].as_bytes(), name.as_bytes()) {
        at += 1;
    }
    assert!(at < names.len(), "a component the system does not name");
    #[allow(clippy::cast_possible_truncation, clippy::as_conversions)]
    let at = at as u32;
    at
}

const fn same(a: &[u8], b: &[u8]) -> bool {
    let mut at = 0;
    while at < a.len() && at < b.len() && a[at] == b[at] {
        at += 1;
    }
    at == a.len() && at == b.len()
}

/// Declares the columns a system reads: a struct with one
/// [`ColumnRef`](crate::kernel::ColumnRef) field per component, the
/// components' names in the same order as `NAMES` for its descriptor,
/// and `of`, which takes them from a kernel.
///
/// ```ignore
/// reads! {
///     /// What walk reads.
///     pub struct WalkReads {
///         destinations: Destination,
///         tiles: Tile,
///     }
/// }
/// let reads = WalkReads::of(kernel);
/// ```
#[macro_export]
macro_rules! reads {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident { $($field:ident: $component:ty),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy)]
        #[allow(dead_code)]
        $vis struct $name<'a> {
            $(
                #[doc = concat!("The ", stringify!($component), " column.")]
                pub $field: $crate::kernel::ColumnRef<'a>,
            )*
            _kernel: ::core::marker::PhantomData<$crate::kernel::ColumnRef<'a>>,
        }

        #[allow(dead_code)]
        impl<'a> $name<'a> {
            /// The components' names, in declared order.
            pub const NAMES: [$crate::descriptor::FfiStr; <[&str]>::len(&[$(stringify!($field)),*])] =
                [$($crate::descriptor::FfiStr::new(<$component>::NAME)),*];

            /// The columns, from a kernel.
            #[must_use]
            pub fn of(kernel: &$crate::kernel::Kernel<'a>) -> Self {
                let mut index = 0usize..;
                Self {
                    $($field: kernel.read(index.next().unwrap_or_default()),)*
                    _kernel: ::core::marker::PhantomData,
                }
            }
        }
    };
}

/// Declares the columns a system writes, and the components it only
/// spawns with (D-69): a struct with one
/// [`WriteColumn`](crate::kernel::WriteColumn) field per written
/// component, `NAMES` and `SPAWNS` for its descriptor, `of`, which takes
/// the columns from a kernel, and a constant per field, written and
/// spawned alike, with the id commands name it by.
///
/// ```ignore
/// writes! {
///     /// What walk writes.
///     pub struct WalkWrites {
///         walkers: Walker,
///         harms: Harm,
///     }
///     spawns { coins: Coin }
/// }
/// let Some(writes) = WalkWrites::of(kernel) else { return Err(1) };
/// kernel.command(&PluginCommand::Spawn(vec![(WalkWrites::coins, ...)]));
/// ```
#[macro_export]
macro_rules! writes {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident { $($field:ident: $component:ty),* $(,)? }
        $(spawns { $($spawn:ident: $spawned:ty),* $(,)? })?
    ) => {
        $(#[$meta])*
        #[allow(dead_code)]
        $vis struct $name<'k, 'a> {
            $(
                #[doc = concat!("The ", stringify!($component), " column.")]
                pub $field: &'k mut $crate::kernel::WriteColumn<'a>,
            )*
            _kernel: ::core::marker::PhantomData<&'k mut $crate::kernel::WriteColumn<'a>>,
        }

        #[allow(non_upper_case_globals, dead_code)]
        impl<'k, 'a> $name<'k, 'a> {
            /// The written components' names, in declared order.
            pub const NAMES: [$crate::descriptor::FfiStr; <[&str]>::len(&[$(stringify!($field)),*])] =
                [$($crate::descriptor::FfiStr::new(<$component>::NAME)),*];
            /// The names of the components only spawned with, in
            /// declared order.
            pub const SPAWNS: [$crate::descriptor::FfiStr; <[&str]>::len(&[$($(stringify!($spawn)),*)?])] =
                [$($($crate::descriptor::FfiStr::new(<$spawned>::NAME)),*)?];
            const IDS: [&'static str; <[&str]>::len(&[$(stringify!($field),)* $($(stringify!($spawn),)*)?])] =
                [$(<$component>::NAME,)* $($(<$spawned>::NAME,)*)?];
            $(
                #[doc = concat!("The id commands name ", stringify!($component), " by.")]
                pub const $field: u32 = $crate::kernel::index_of(&Self::IDS, <$component>::NAME);
            )*
            $($(
                #[doc = concat!("The id commands name ", stringify!($spawned), " by.")]
                pub const $spawn: u32 = $crate::kernel::index_of(&Self::IDS, <$spawned>::NAME);
            )*)?

            /// The columns, from a kernel; `None` when it has fewer
            /// than declared.
            #[allow(unused_mut, unused_variables)]
            pub fn of(kernel: &'k mut $crate::kernel::Kernel<'a>) -> Option<Self> {
                let mut columns = kernel.writes().iter_mut();
                Some(Self {
                    $($field: columns.next()?,)*
                    _kernel: ::core::marker::PhantomData,
                })
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tile;
    impl Tile {
        const NAME: &'static str = "Tile";
    }
    struct Walker;
    impl Walker {
        const NAME: &'static str = "Walker";
    }
    struct Coin;
    impl Coin {
        const NAME: &'static str = "Coin";
    }

    crate::reads! {
        /// Reads.
        struct Reads { tiles: Tile, walkers: Walker }
    }
    crate::writes! {
        /// Writes.
        struct Writes { walkers: Walker }
        spawns { coins: Coin, tiles: Tile }
    }
    crate::writes! {
        /// Writes nothing.
        struct Nothing {}
    }
    crate::writes! {
        /// Writes more than the kernel has.
        struct TooMany { walkers: Walker, tiles: Tile }
    }

    #[test]
    fn names_columns_and_ids_from_one_declaration() {
        let names = |list: &[crate::descriptor::FfiStr]| {
            // SAFETY: made from static strings.
            list.iter()
                .map(|name| unsafe { name.as_str() }.unwrap_or_default().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&Reads::NAMES), ["Tile", "Walker"]);
        assert_eq!(names(&Writes::NAMES), ["Walker"]);
        assert_eq!(names(&Writes::SPAWNS), ["Coin", "Tile"]);
        assert_eq!(names(&Nothing::SPAWNS), Vec::<String>::new());
        assert_eq!((Writes::walkers, Writes::coins, Writes::tiles), (0, 1, 2));
        assert!(!same(b"Tile", b"Tiles") && !same(b"Tile", b"Toil"));
        let names = std::hint::black_box(["Tile", "Walker"]);
        assert_eq!(index_of(&names, std::hint::black_box("Walker")), 1);
    }

    #[test]
    fn takes_the_named_columns_from_a_kernel() {
        use crate::kernel::Kernel;
        use crate::kernel::bridge::with_context;
        use antwika_domain::storage::SparseSet;
        use antwika_ports::system::{ColumnWrite, KernelInput, KernelOutput};
        let (tiles, walkers) = (
            SparseSet::from_parts(1, vec![1], vec![7]).unwrap(),
            SparseSet::from_parts(1, vec![2], vec![8]).unwrap(),
        );
        let reads = [tiles.view(), walkers.view()];
        let config = std::collections::BTreeMap::new();
        let input = KernelInput {
            tick: 0,
            seed: 0,
            lineage: 0,
            frame: 0,
            generations: &[0, 0, 0],
            reads: &reads,
            write_ids: &[],
            config: &config,
            inputs: &[],
        };
        let (slots, mut values) = ([2u32], [8u32]);
        let mut output = KernelOutput {
            writes: vec![ColumnWrite {
                words: 1,
                slots: &slots,
                values: &mut values,
                merge: &[],
            }],
            commands: vec![],
        };
        with_context(&input, &mut output, |context| {
            // SAFETY: the context borrows live data.
            let mut kernel = unsafe { Kernel::from_context(context) };
            let read = Reads::of(&kernel);
            assert_eq!((read.tiles.slots, read.walkers.slots), (&[1][..], &[2][..]));
            let write = Writes::of(&mut kernel).unwrap();
            write.walkers.values[0] = 9;
            assert!(Nothing::of(&mut kernel).is_some());
            assert!(TooMany::of(&mut kernel).is_none());
        });
        assert_eq!(values, [9]);
    }

    #[test]
    #[should_panic(expected = "does not name")]
    fn a_name_not_declared_has_no_id() {
        let _ = index_of(&["Tile"], "Walker");
    }
}
