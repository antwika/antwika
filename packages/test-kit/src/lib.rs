//! Test helpers. Used only as a dev-dependency.
#![forbid(unsafe_code)]

use antwika_domain::command::Command;
use antwika_domain::storage::SparseSet;
use antwika_domain::world::Lineage;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_ports::system::{ColumnWrite, KernelError, KernelInput, KernelOutput, System};
use std::collections::BTreeMap;

/// Builds a column of one-word values.
///
/// # Panics
///
/// Slots that are not ascending.
#[must_use]
pub fn column(words: u32, entries: &[(u32, &[u32])]) -> SparseSet {
    SparseSet::from_parts(
        words,
        entries.iter().map(|(slot, _)| *slot).collect(),
        entries
            .iter()
            .flat_map(|(_, value)| value.iter().copied())
            .collect(),
    )
    .expect("ascending slots and matching values")
}

/// Empty columns of the given words per value, as a system's columns
/// before any entity has them.
#[must_use]
pub fn empty(words: &[usize]) -> Vec<SparseSet> {
    words
        .iter()
        .map(|&words| column(u32::try_from(words).unwrap_or(u32::MAX), &[]))
        .collect()
}

/// Runs one system's CPU kernel once, over all of each written column.
/// Every slot below `slots` is alive at generation 0.
///
/// # Errors
///
/// The kernel's error.
pub fn run_system(
    system: &dyn System,
    reads: &[SparseSet],
    writes: &mut [SparseSet],
    slots: u32,
    config: &BTreeMap<String, i64>,
) -> Result<Vec<Command>, KernelError> {
    run_system_in(Lineage::new().get(), system, reads, writes, slots, config)
}

/// Runs a system as [`run_system`] does, in a world of lineage
/// `lineage` (D-86): runs in the same lineage may share what a kernel
/// keeps from one to the next.
///
/// # Errors
///
/// The kernel's error.
pub fn run_system_in(
    lineage: u64,
    system: &dyn System,
    reads: &[SparseSet],
    writes: &mut [SparseSet],
    slots: u32,
    config: &BTreeMap<String, i64>,
) -> Result<Vec<Command>, KernelError> {
    run_at(lineage, 0, system, reads, writes, slots, config)
}

/// Runs a system as [`run_system`] does, on tick `tick`.
///
/// # Errors
///
/// The kernel's error.
pub fn run_system_at(
    tick: u64,
    system: &dyn System,
    reads: &[SparseSet],
    writes: &mut [SparseSet],
    slots: u32,
    config: &BTreeMap<String, i64>,
) -> Result<Vec<Command>, KernelError> {
    run_at(
        Lineage::new().get(),
        tick,
        system,
        reads,
        writes,
        slots,
        config,
    )
}

/// Runs a system as [`run_system_in`] does, on tick `tick`.
fn run_at(
    lineage: u64,
    tick: u64,
    system: &dyn System,
    reads: &[SparseSet],
    writes: &mut [SparseSet],
    slots: u32,
    config: &BTreeMap<String, i64>,
) -> Result<Vec<Command>, KernelError> {
    let generations = vec![0; usize::try_from(slots).unwrap_or(0)];
    let views: Vec<_> = reads.iter().map(SparseSet::view).collect();
    // The written columns, then the components the system only spawns
    // with, numbered in that order.
    let ids = writes
        .len()
        .saturating_add(system.descriptor().spawns.len());
    let write_ids: Vec<u32> = (0..u32::try_from(ids).unwrap_or(0)).collect();
    let input = KernelInput {
        tick,
        seed: 0,
        lineage,
        frame: antwika_ports::system::fresh_frame(),
        generations: &generations,
        reads: &views,
        write_ids: &write_ids,
        config,
        inputs: &[],
    };
    let mut output = KernelOutput {
        writes: writes
            .iter_mut()
            .map(|set| {
                let words = set.words();
                let (slots, values) = set.split_mut();
                ColumnWrite {
                    words,
                    slots,
                    values,
                    merge: &[],
                }
            })
            .collect(),
        commands: Vec::new(),
    };
    system.run_cpu(&input, &mut output)?;
    Ok(output.commands)
}

/// Files held in memory, for composing without a disk.
#[derive(Clone, Debug, Default)]
pub struct MemoryData {
    files: BTreeMap<String, Vec<u8>>,
}

impl MemoryData {
    /// No files.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a file.
    #[must_use]
    pub fn with(mut self, path: &str, bytes: impl Into<Vec<u8>>) -> Self {
        self.files.insert(path.to_string(), bytes.into());
        self
    }

    /// Adds every file under `dir` on disk, at `prefix` plus its path
    /// below `dir`.
    ///
    /// # Panics
    ///
    /// A folder that cannot be read.
    #[must_use]
    pub fn with_dir(mut self, dir: &std::path::Path, prefix: &str) -> Self {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .expect("readable folder")
            .flatten()
            .collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = format!("{prefix}/{name}");
            if entry.path().is_dir() {
                self = self.with_dir(&entry.path(), &path);
            } else {
                self = self.with(&path, std::fs::read(entry.path()).expect("readable file"));
            }
        }
        self
    }
}

impl DataSource for MemoryData {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        self.files.get(path).cloned().ok_or_else(|| DataError {
            path: path.to_string(),
            reason: "no such file".into(),
        })
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        let prefix = format!("{dir}/");
        let names: Vec<String> = self
            .files
            .keys()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('/'))
            .map(str::to_string)
            .collect();
        if names.is_empty() {
            return Err(DataError {
                path: dir.to_string(),
                reason: "no such folder".into(),
            });
        }
        Ok(names)
    }
}

/// The first component of each entity `commands` spawn, by its id: what
/// a system made, without the rest of what it did.
#[must_use]
pub fn spawned(commands: &[Command]) -> Vec<(u32, Vec<u32>)> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::Spawn(parts) => parts.first().cloned(),
            _ => None,
        })
        .collect()
}

/// The slots of the entities `commands` despawn: what a system had
/// forgotten, without the rest of what it did.
#[must_use]
pub fn despawned(commands: &[Command]) -> Vec<u32> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::Despawn(entity) => Some(entity.slot),
            _ => None,
        })
        .collect()
}

/// One run of a system's kernel with its columns given by name (D-156):
/// each put where the system's descriptor says it reads or writes it,
/// every other one empty, so that a test names only what it is about.
pub struct Run<'a> {
    system: &'a dyn System,
    columns: BTreeMap<String, SparseSet>,
    tick: u64,
}

/// What a [`Run`] left: the commands it gave and the columns it wrote.
pub struct Ran {
    /// The commands it gave.
    pub commands: Vec<Command>,
    columns: BTreeMap<String, SparseSet>,
}

impl<'a> Run<'a> {
    /// A run of `system`, at tick 0, with every column empty.
    #[must_use]
    pub fn of(system: &'a dyn System) -> Self {
        Self {
            system,
            columns: BTreeMap::new(),
            tick: 0,
        }
    }

    /// With the column of `component`, `words` to a value, holding `rows`.
    ///
    /// # Panics
    ///
    /// A component the system neither reads nor writes, or slots that are
    /// not ascending.
    #[must_use]
    pub fn with(mut self, component: &str, words: usize, rows: &[(u32, Vec<u32>)]) -> Self {
        let descriptor = self.system.descriptor();
        assert!(
            descriptor
                .reads
                .iter()
                .chain(&descriptor.writes)
                .any(|name| name == component),
            "{} neither reads nor writes {component}",
            descriptor.name
        );
        let mut rows = rows.to_vec();
        rows.sort_by_key(|&(slot, _)| slot);
        let borrowed: Vec<(u32, &[u32])> = rows
            .iter()
            .map(|(slot, value)| (*slot, value.as_slice()))
            .collect();
        let words = u32::try_from(words).unwrap_or(u32::MAX);
        self.columns
            .insert(component.to_string(), column(words, &borrowed));
        self
    }

    /// On tick `tick`.
    #[must_use]
    pub fn at(mut self, tick: u64) -> Self {
        self.tick = tick;
        self
    }

    /// The run, every slot below `slots` alive, with `config`.
    ///
    /// # Errors
    ///
    /// The kernel's error.
    pub fn run(mut self, slots: u32, config: &BTreeMap<String, i64>) -> Result<Ran, KernelError> {
        let descriptor = self.system.descriptor();
        let mut take = |name: &String| self.columns.remove(name).unwrap_or_else(|| column(0, &[]));
        let reads: Vec<SparseSet> = descriptor.reads.iter().map(&mut take).collect();
        let mut writes: Vec<SparseSet> = descriptor.writes.iter().map(&mut take).collect();
        let commands = run_at(
            Lineage::new().get(),
            self.tick,
            self.system,
            &reads,
            &mut writes,
            slots,
            config,
        )?;
        Ok(Ran {
            commands,
            columns: descriptor.writes.iter().cloned().zip(writes).collect(),
        })
    }
}

impl Ran {
    /// The value the run left `slot` of the written `component`, if it has
    /// one.
    #[must_use]
    pub fn value(&self, component: &str, slot: u32) -> Option<&[u32]> {
        self.columns.get(component)?.get(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_ports::system::SystemDescriptor;

    struct Bump(SystemDescriptor);

    impl System for Bump {
        fn descriptor(&self) -> &SystemDescriptor {
            &self.0
        }

        fn run_cpu(
            &self,
            input: &KernelInput<'_>,
            output: &mut KernelOutput<'_>,
        ) -> Result<(), KernelError> {
            assert_eq!(input.generations.len(), 2);
            output.writes[0].values[0] += input.reads[0].values[0];
            Ok(())
        }
    }

    #[test]
    fn holds_files_in_memory() {
        let dir = std::env::temp_dir().join(format!("antwika-test-kit-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/b.ron"), "b").unwrap();
        let data = MemoryData::new().with("x/a.ron", "a").with_dir(&dir, "x");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(data.read("x/a.ron"), Ok(b"a".to_vec()));
        assert_eq!(data.read("x/sub/b.ron"), Ok(b"b".to_vec()));
        assert_eq!(data.list("x"), Ok(vec!["a.ron".to_string()]));
        assert!(data.read("nope").is_err());
        assert!(data.list("nope").is_err());
    }

    #[test]
    fn runs_a_system_over_columns() {
        let mut writes = [column(1, &[(0, &[1])])];
        let reads = [column(1, &[(1, &[5])])];
        let bump = Bump(SystemDescriptor::default());
        assert_eq!(bump.descriptor().name, "");
        let commands = run_system(&bump, &reads, &mut writes, 2, &BTreeMap::new());
        assert_eq!(commands, Ok(vec![]));
        assert_eq!(writes[0].values(), &[6]);
    }

    #[test]
    fn spawned_names_the_first_part_of_each_spawn_only() {
        use antwika_domain::entity::Entity;
        let commands = [
            Command::Spawn(vec![(3, vec![7]), (4, vec![8])]),
            Command::Despawn(Entity::new(1, 0)),
            Command::Spawn(vec![]),
        ];
        assert_eq!(spawned(&commands), vec![(3, vec![7])]);
        assert_eq!(despawned(&commands), vec![1]);
    }
}
