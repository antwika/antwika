//! Snapshot bytes as a lossless RGBA8 texture (D-38).

use super::{ByteReader, ByteWriter, HEADER_LEN, SnapshotError};
use crate::convert::{to_u32, to_usize};

/// Texels per row.
pub const TEXTURE_WIDTH: u32 = 1024;
const TEXTURE_MAGIC: [u8; 4] = *b"ANTT";
const TEXTURE_VERSION: u32 = 1;
const HEADER_KIND: u32 = 0;

/// A state texture: RGBA8 texels, row by row. Each texel holds four bytes
/// of the snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateTexture {
    /// Texels per row, always [`TEXTURE_WIDTH`].
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

struct Entry {
    kind: u32,
    bytes: Vec<u8>,
}

/// Lays snapshot bytes out as a texture: a table of contents, then the
/// header and every section, each starting on a new row.
///
/// # Errors
///
/// Bytes that are not a snapshot.
pub fn to_texture(snapshot: &[u8]) -> Result<StateTexture, SnapshotError> {
    let mut input = ByteReader::new(snapshot);
    let mut entries = vec![Entry {
        kind: HEADER_KIND,
        bytes: input.take(HEADER_LEN)?.to_vec(),
    }];
    while !input.is_empty() {
        let kind = input.u32()?;
        let len = input.len()?;
        entries.push(Entry {
            kind,
            bytes: input.take(len)?.to_vec(),
        });
    }
    let row_bytes = to_usize(TEXTURE_WIDTH).saturating_mul(4);
    let toc_words = entries.len().saturating_mul(3).saturating_add(3);
    let mut row = rows(toc_words.saturating_mul(4), row_bytes);
    let mut toc = ByteWriter::default();
    toc.raw(&TEXTURE_MAGIC);
    toc.u32(TEXTURE_VERSION);
    toc.len(entries.len());
    let mut starts = Vec::with_capacity(entries.len());
    for entry in &entries {
        toc.u32(entry.kind);
        toc.len(row);
        toc.len(entry.bytes.len());
        starts.push(row);
        row = row.saturating_add(rows(entry.bytes.len(), row_bytes));
    }
    let mut rgba = toc.into_bytes();
    for (entry, start) in entries.iter().zip(starts) {
        rgba.resize(start.saturating_mul(row_bytes), 0);
        rgba.extend_from_slice(&entry.bytes);
    }
    rgba.resize(row.saturating_mul(row_bytes), 0);
    Ok(StateTexture {
        width: TEXTURE_WIDTH,
        height: to_u32(row),
        rgba,
    })
}

/// Reads a texture made by [`to_texture`] back into the exact snapshot
/// bytes.
///
/// # Errors
///
/// A texture that is not a state texture.
pub fn from_texture(texture: &StateTexture) -> Result<Vec<u8>, SnapshotError> {
    let mut toc = ByteReader::new(&texture.rgba);
    if toc.take(4)? != TEXTURE_MAGIC {
        return Err(SnapshotError::BadMagic);
    }
    let version = toc.u32()?;
    if version != TEXTURE_VERSION {
        return Err(SnapshotError::UnsupportedVersion(version));
    }
    if texture.width != TEXTURE_WIDTH {
        return Err(SnapshotError::InvalidData("texture width"));
    }
    let row_bytes = to_usize(TEXTURE_WIDTH).saturating_mul(4);
    let mut out = ByteWriter::default();
    for index in 0..toc.len()? {
        let kind = toc.u32()?;
        let start = toc.len()?.saturating_mul(row_bytes);
        let len = toc.len()?;
        let bytes = texture
            .rgba
            .get(start..start.saturating_add(len))
            .ok_or(SnapshotError::Truncated)?;
        match (index, kind) {
            (0, HEADER_KIND) => out.raw(bytes),
            (0, _) => return Err(SnapshotError::InvalidData("texture header")),
            _ => {
                out.u32(kind);
                out.len(len);
                out.raw(bytes);
            }
        }
    }
    Ok(out.into_bytes())
}

fn rows(bytes: usize, row_bytes: usize) -> usize {
    bytes.div_ceil(row_bytes).max(1)
}
