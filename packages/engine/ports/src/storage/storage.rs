//! The storage port.

/// Why storage failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError(pub String);

/// Named blobs: files on desktop, browser storage on the web.
pub trait Storage {
    /// Writes a blob.
    ///
    /// # Errors
    ///
    /// The blob could not be written.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StorageError>;

    /// Reads a blob.
    ///
    /// # Errors
    ///
    /// The blob could not be read.
    fn read(&self, name: &str) -> Result<Vec<u8>, StorageError>;
}
