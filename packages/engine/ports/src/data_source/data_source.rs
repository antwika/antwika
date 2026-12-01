//! The data-source port.

/// Why data could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError {
    /// The path asked for.
    pub path: String,
    /// What went wrong.
    pub reason: String,
}

/// Files addressed by `/`-separated paths: a folder on desktop, files
/// built into the app on the web.
pub trait DataSource {
    /// Reads a file.
    ///
    /// # Errors
    ///
    /// The file could not be read.
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError>;

    /// The names of the files in a folder, sorted.
    ///
    /// # Errors
    ///
    /// The folder could not be listed.
    fn list(&self, dir: &str) -> Result<Vec<String>, DataError>;
}
