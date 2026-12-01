//! The input log file: every event of a run, for replay.

use super::InputEvent;
use crate::snapshot::{ByteReader, ByteWriter, SnapshotError};

const MAGIC: [u8; 4] = *b"ANTI";
const VERSION: u32 = 1;

/// Writes an input log.
#[must_use]
pub fn encode_log(events: &[InputEvent]) -> Vec<u8> {
    let mut out = ByteWriter::default();
    out.raw(&MAGIC);
    out.u32(VERSION);
    out.len(events.len());
    for event in events {
        out.u64(event.tick);
        out.u32(event.kind);
        out.len(event.words.len());
        out.words(&event.words);
    }
    out.into_bytes()
}

/// Reads an input log.
///
/// # Errors
///
/// Bytes that are not an input log.
pub fn decode_log(bytes: &[u8]) -> Result<Vec<InputEvent>, SnapshotError> {
    let mut input = ByteReader::new(bytes);
    if input.take(4).map_err(|_| SnapshotError::BadMagic)? != MAGIC {
        return Err(SnapshotError::BadMagic);
    }
    let version = input.u32()?;
    if version != VERSION {
        return Err(SnapshotError::UnsupportedVersion(version));
    }
    (0..input.len()?)
        .map(|_| {
            let tick = input.u64()?;
            let kind = input.u32()?;
            let count = input.len()?;
            Ok(InputEvent {
                tick,
                kind,
                words: input.words(count)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let events = vec![InputEvent {
            tick: 3,
            kind: 1,
            words: vec![9],
        }];
        assert_eq!(decode_log(&encode_log(&events)), Ok(events));
    }

    #[test]
    fn refuses_bad_logs() {
        assert_eq!(decode_log(b"AN"), Err(SnapshotError::BadMagic));
        assert_eq!(decode_log(b"ANTX"), Err(SnapshotError::BadMagic));
        let mut bytes = encode_log(&[]);
        bytes[4] = 2;
        assert_eq!(
            decode_log(&bytes),
            Err(SnapshotError::UnsupportedVersion(2))
        );
        let bytes = encode_log(&[InputEvent {
            tick: 1,
            kind: 0,
            words: vec![],
        }]);
        assert_eq!(
            decode_log(&bytes[..bytes.len() - 1]),
            Err(SnapshotError::Truncated)
        );
    }
}
