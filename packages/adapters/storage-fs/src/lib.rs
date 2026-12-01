//! The file-system adapter: [`DataSource`] and [`Storage`] on disk, and
//! state textures as lossless PNG (D-38).
#![forbid(unsafe_code)]

use antwika_domain::snapshot::{StateTexture, decode, from_texture};
use antwika_domain::world::World;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_ports::storage::{Storage, StorageError};
use std::path::PathBuf;

/// Reads data files by path, relative to the working folder.
#[derive(Clone, Copy, Debug, Default)]
pub struct FsData;

impl DataSource for FsData {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        std::fs::read(path).map_err(|error| DataError {
            path: path.to_string(),
            reason: error.to_string(),
        })
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        let error = |error: std::io::Error| DataError {
            path: dir.to_string(),
            reason: error.to_string(),
        };
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map_err(error)?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        Ok(names)
    }
}

/// Blobs as files in one folder.
#[derive(Clone, Debug)]
pub struct FsStorage {
    dir: PathBuf,
}

impl FsStorage {
    /// Storage in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
}

impl Storage for FsStorage {
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StorageError> {
        std::fs::write(self.dir.join(name), bytes)
            .map_err(|error| StorageError(format!("{name}: {error}")))
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, StorageError> {
        std::fs::read(self.dir.join(name)).map_err(|error| StorageError(format!("{name}: {error}")))
    }
}

/// Encodes a state texture as an 8-bit RGBA PNG.
///
/// # Errors
///
/// A texture whose size does not match its bytes.
pub fn encode_png(texture: &StateTexture) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, texture.width, texture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(&texture.rgba)
        .map_err(|error| error.to_string())?;
    writer.finish().map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// Decodes a PNG made by [`encode_png`].
///
/// # Errors
///
/// Bytes that are not an 8-bit RGBA PNG.
pub fn decode_png(bytes: &[u8]) -> Result<StateTexture, String> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut rgba = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut rgba)
        .map_err(|error| error.to_string())?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("not an 8-bit RGBA image".into());
    }
    rgba.truncate(info.buffer_size());
    Ok(StateTexture {
        width: info.width,
        height: info.height,
        rgba,
    })
}

/// Reads a snapshot file: a state texture when the name ends in `.png`,
/// the binary format otherwise.
///
/// # Errors
///
/// A file that cannot be read or is not a snapshot, named in the message.
pub fn read_snapshot(path: &str) -> Result<World, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let bytes = if path.ends_with(".png") {
        let texture = decode_png(&bytes).map_err(|error| format!("{path}: {error}"))?;
        from_texture(&texture).map_err(|error| format!("{path}: {error:?}"))?
    } else {
        bytes
    };
    decode(&bytes).map_err(|error| format!("{path}: {error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_lists_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("b.ron"), "b").unwrap();
        std::fs::write(dir.path().join("a.ron"), "a").unwrap();
        let root = dir.path().to_string_lossy().to_string();
        assert_eq!(FsData.list(&root), Ok(vec!["a.ron".into(), "b.ron".into()]));
        assert_eq!(FsData.read(&format!("{root}/a.ron")), Ok(b"a".to_vec()));
        assert!(FsData.read(&format!("{root}/c.ron")).is_err());
        assert!(FsData.list(&format!("{root}/c")).is_err());
    }

    #[test]
    fn stores_blobs() {
        let dir = tempfile::tempdir().unwrap();
        let storage = FsStorage::new(dir.path());
        storage.write("save.bin", b"state").unwrap();
        assert_eq!(storage.read("save.bin"), Ok(b"state".to_vec()));
        assert!(storage.read("missing").is_err());
        assert!(
            FsStorage::new(dir.path().join("missing"))
                .write("x", b"")
                .is_err()
        );
    }

    #[test]
    fn png_round_trips_exactly() {
        let texture = StateTexture {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 250, 251, 252, 253],
        };
        assert_eq!(decode_png(&encode_png(&texture).unwrap()), Ok(texture));
    }

    #[test]
    fn reads_snapshots_in_either_form() {
        use antwika_domain::snapshot::{encode, to_texture};
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).to_string_lossy().to_string();
        let world = World::new(vec![], 3).unwrap();
        let bytes = encode(&world);
        std::fs::write(path("a.bin"), &bytes).unwrap();
        std::fs::write(
            path("a.png"),
            encode_png(&to_texture(&bytes).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(read_snapshot(&path("a.bin")), Ok(world.clone()));
        assert_eq!(read_snapshot(&path("a.png")), Ok(world));
        std::fs::write(path("junk.png"), b"junk").unwrap();
        std::fs::write(path("junk.bin"), b"junk").unwrap();
        let blank = StateTexture {
            width: 1024,
            height: 1,
            rgba: vec![0; 4096],
        };
        std::fs::write(path("blank.png"), encode_png(&blank).unwrap()).unwrap();
        for name in ["missing", "junk.png", "junk.bin", "blank.png"] {
            assert!(
                read_snapshot(&path(name))
                    .unwrap_err()
                    .starts_with(&path(name))
            );
        }
    }

    #[test]
    fn refuses_bad_pngs() {
        let wrong_size = StateTexture {
            width: 2,
            height: 2,
            rgba: vec![0; 4],
        };
        assert!(encode_png(&wrong_size).is_err());
        assert!(decode_png(b"not a png").is_err());
        let texture = StateTexture {
            width: 64,
            height: 64,
            rgba: (0..64 * 64 * 4).map(|i| (i * 7 % 251) as u8).collect(),
        };
        let whole = encode_png(&texture).unwrap();
        assert!(decode_png(&whole[..whole.len() - 40]).is_err());
        let mut gray = Vec::new();
        let mut encoder = png::Encoder::new(&mut gray, 1, 1);
        encoder.set_color(png::ColorType::Grayscale);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0])
            .unwrap();
        assert_eq!(decode_png(&gray), Err("not an 8-bit RGBA image".into()));
    }
}
