//! The web storage adapter. A browser has no file system: data files are
//! built into the app, and saves live in memory for the session.
#![forbid(unsafe_code)]

use antwika_ports::data_source::{DataError, DataSource};
use antwika_ports::storage::{Storage, StorageError};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Files compiled into the app: path and bytes.
#[derive(Clone, Copy, Debug)]
pub struct EmbeddedData {
    files: &'static [(&'static str, &'static [u8])],
}

impl EmbeddedData {
    /// Wraps a list of files, as a build script generates it.
    #[must_use]
    pub const fn new(files: &'static [(&'static str, &'static [u8])]) -> Self {
        Self { files }
    }
}

impl DataSource for EmbeddedData {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        self.files
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.to_vec())
            .ok_or_else(|| DataError {
                path: path.to_string(),
                reason: "not built into the app".into(),
            })
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        let prefix = format!("{dir}/");
        let mut names: Vec<String> = self
            .files
            .iter()
            .filter_map(|(name, _)| name.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('/'))
            .map(str::to_string)
            .collect();
        names.sort();
        if names.is_empty() {
            return Err(DataError {
                path: dir.to_string(),
                reason: "not built into the app".into(),
            });
        }
        Ok(names)
    }
}

/// Saves kept in memory until the page closes.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    blobs: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl Storage for MemoryStorage {
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StorageError> {
        self.blobs
            .borrow_mut()
            .insert(name.to_string(), bytes.to_vec());
        Ok(())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, StorageError> {
        self.blobs
            .borrow()
            .get(name)
            .cloned()
            .ok_or_else(|| StorageError(format!("{name}: nothing saved")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static FILES: [(&str, &[u8]); 3] =
        [("d/b.ron", b"b"), ("d/a.ron", b"a"), ("d/sub/c.ron", b"c")];

    #[test]
    fn reads_and_lists_built_in_files() {
        let data = EmbeddedData::new(&FILES);
        assert_eq!(data.read("d/a.ron"), Ok(b"a".to_vec()));
        assert_eq!(data.list("d"), Ok(vec!["a.ron".into(), "b.ron".into()]));
        assert!(data.read("x").is_err());
        assert!(data.list("x").is_err());
    }

    #[test]
    fn keeps_saves_in_memory() {
        let storage = MemoryStorage::default();
        assert!(storage.read("s").is_err());
        storage.write("s", b"state").unwrap();
        assert_eq!(storage.read("s"), Ok(b"state".to_vec()));
    }
}
