//! Little-endian byte writing and reading.

use super::SnapshotError;
use crate::convert::{to_u32, to_usize};

/// Writes little-endian integers and length-prefixed strings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ByteWriter {
    bytes: Vec<u8>,
}

impl ByteWriter {
    /// The bytes written so far.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Takes the bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// Writes raw bytes.
    pub fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Writes a `u32`.
    pub fn u32(&mut self, value: u32) {
        self.raw(&value.to_le_bytes());
    }

    /// Writes a length as a `u32`.
    pub fn len(&mut self, value: usize) {
        self.u32(to_u32(value));
    }

    /// Writes a `u64`.
    pub fn u64(&mut self, value: u64) {
        self.raw(&value.to_le_bytes());
    }

    /// Writes an `i64`.
    pub fn i64(&mut self, value: i64) {
        self.raw(&value.to_le_bytes());
    }

    /// Writes words.
    pub fn words(&mut self, words: &[u32]) {
        // Room made once, then filled four bytes at a time (D-455): a
        // crowd's columns are millions of words, and a write for each
        // took most of the time of sending them.
        let from = self.bytes.len();
        self.bytes
            .resize(from.saturating_add(words.len().saturating_mul(4)), 0);
        let room = self.bytes[from..].as_chunks_mut::<4>().0;
        for (bytes, word) in room.iter_mut().zip(words) {
            *bytes = word.to_le_bytes();
        }
    }

    /// A writer over `bytes`, emptied: their room is used again.
    #[must_use]
    pub fn over(mut bytes: Vec<u8>) -> Self {
        bytes.clear();
        Self { bytes }
    }

    /// Writes a length-prefixed UTF-8 string.
    pub fn string(&mut self, value: &str) {
        self.len(value.len());
        self.raw(value.as_bytes());
    }

    /// Writes a section: kind, byte length, then what `body` writes.
    pub fn section(&mut self, kind: u32, body: impl FnOnce(&mut Self)) {
        let mut inner = Self::default();
        body(&mut inner);
        self.u32(kind);
        self.len(inner.bytes.len());
        self.raw(&inner.bytes);
    }
}

/// Reads what [`ByteWriter`] writes.
#[derive(Clone, Debug)]
pub struct ByteReader<'a> {
    bytes: &'a [u8],
}

impl<'a> ByteReader<'a> {
    /// Reads from the start of `bytes`.
    #[must_use]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    /// Whether everything has been read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Reads `count` raw bytes.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], SnapshotError> {
        if count > self.bytes.len() {
            return Err(SnapshotError::Truncated);
        }
        let (head, tail) = self.bytes.split_at(count);
        self.bytes = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], SnapshotError> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    /// Reads a `u32`.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn u32(&mut self) -> Result<u32, SnapshotError> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads a length written as a `u32`.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn len(&mut self) -> Result<usize, SnapshotError> {
        self.u32().map(to_usize)
    }

    /// Reads a `u64`.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn u64(&mut self) -> Result<u64, SnapshotError> {
        self.array().map(u64::from_le_bytes)
    }

    /// Reads an `i64`.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn i64(&mut self) -> Result<i64, SnapshotError> {
        self.array().map(i64::from_le_bytes)
    }

    /// Reads `count` words.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn words(&mut self, count: usize) -> Result<Vec<u32>, SnapshotError> {
        let bytes = self.take(count.checked_mul(4).ok_or(SnapshotError::Truncated)?)?;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&chunk| u32::from_le_bytes(chunk))
            .collect())
    }

    /// Reads as many `u32` words as `into` holds, into it.
    ///
    /// # Errors
    ///
    /// Truncated data.
    pub fn words_into(&mut self, into: &mut [u32]) -> Result<(), SnapshotError> {
        let count = into.len().checked_mul(4);
        let bytes = self.take(count.ok_or(SnapshotError::Truncated)?)?;
        for (word, &chunk) in into.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(chunk);
        }
        Ok(())
    }

    /// Reads a length-prefixed UTF-8 string.
    ///
    /// # Errors
    ///
    /// Truncated data or invalid UTF-8.
    pub fn string(&mut self) -> Result<String, SnapshotError> {
        let len = self.len()?;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| SnapshotError::InvalidUtf8)
    }

    /// Reads a section: its kind and a reader over its body.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::Truncated`].
    pub fn section(&mut self) -> Result<(u32, Self), SnapshotError> {
        let kind = self.u32()?;
        let len = self.len()?;
        Ok((kind, Self::new(self.take(len)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let mut out = ByteWriter::default();
        out.u32(7);
        out.u64(1 << 40);
        out.i64(-3);
        out.string("hé");
        out.words(&[1, 2]);
        out.section(9, |body| body.u32(5));
        let bytes = out.into_bytes();
        let mut input = ByteReader::new(&bytes);
        assert_eq!(input.u32(), Ok(7));
        assert_eq!(input.u64(), Ok(1 << 40));
        assert_eq!(input.i64(), Ok(-3));
        assert_eq!(input.string().as_deref(), Ok("hé"));
        assert_eq!(input.words(2), Ok(vec![1, 2]));
        let (kind, mut body) = input.section().unwrap();
        assert_eq!((kind, body.u32()), (9, Ok(5)));
        assert!(input.is_empty());
        // Words read into their place, and room used again.
        let mut out = ByteWriter::over(bytes);
        out.words(&[3, 1 << 30, 5]);
        let mut input = ByteReader::new(out.bytes());
        let mut words = [0; 2];
        assert_eq!(input.words_into(&mut words), Ok(()));
        assert_eq!((words, input.u32()), ([3, 1 << 30], Ok(5)));
        assert_eq!(input.words_into(&mut words), Err(SnapshotError::Truncated));
    }

    #[test]
    fn reports_truncation_and_bad_utf8() {
        assert_eq!(
            ByteReader::new(&[1, 2]).u32(),
            Err(SnapshotError::Truncated)
        );
        assert_eq!(
            ByteReader::new(&[]).words(usize::MAX),
            Err(SnapshotError::Truncated)
        );
        assert_eq!(
            ByteReader::new(&[1, 0, 0, 0, 0xff]).string(),
            Err(SnapshotError::InvalidUtf8)
        );
    }
}
