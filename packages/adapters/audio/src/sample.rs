//! A recorded sound: a WAV or an Ogg Vorbis file read into samples.

use std::sync::Arc;

/// A recorded sound, one channel, at the rate it was recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// Samples a second.
    pub rate: u32,
    /// The samples, left and right mixed to one.
    pub data: Arc<[f32]>,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

impl Sample {
    /// Reads a recorded sound, an Ogg Vorbis file or a WAV file, by how
    /// it begins.
    ///
    /// # Errors
    ///
    /// A file that is neither, or that does not read.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        if bytes.starts_with(b"OggS") {
            Self::ogg(bytes)
        } else {
            Self::wav(bytes)
        }
    }

    /// Reads an Ogg Vorbis file, of any number of channels.
    ///
    /// # Errors
    ///
    /// Not an Ogg Vorbis file, or one that breaks off.
    pub fn ogg(bytes: &[u8]) -> Result<Self, String> {
        let wrong = |error: lewton::VorbisError| format!("an Ogg file that does not read: {error}");
        let mut reader =
            lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(wrong)?;
        let channels = usize::from(reader.ident_hdr.audio_channels).max(1);
        let rate = reader.ident_hdr.audio_sample_rate;
        let mut data = Vec::new();
        while let Some(packet) = reader.read_dec_packet_itl().map_err(wrong)? {
            let frames = packet.chunks_exact(channels);
            data.extend(frames.map(|frame| {
                frame.iter().map(|&one| f32::from(one)).sum::<f32>() / (32_768.0 * channels as f32)
            }));
        }
        Ok(Self {
            rate,
            data: data.into(),
        })
    }

    /// Reads a WAV file: plain samples of 8, 16, 24 or 32 bits, or floats
    /// of 32, of any number of channels.
    ///
    /// # Errors
    ///
    /// Not a WAV file, or one of a kind not read.
    pub fn wav(bytes: &[u8]) -> Result<Self, String> {
        if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
            return Err("not a WAV file".into());
        }
        // The chunks, each a name, a length and that many bytes.
        let (mut at, mut format, mut data) = (12, None, None);
        while let (Some(name), Some(long)) = (bytes.get(at..at + 4), word(bytes, at + 4)) {
            let from = at + 8;
            let to = from.saturating_add(long as usize).min(bytes.len());
            match name {
                b"fmt " => format = Some(from),
                b"data" => data = Some(&bytes[from..to]),
                _ => {}
            }
            at = to + (to & 1);
        }
        let (Some(format), Some(data)) = (format, data) else {
            return Err("a WAV file without its format or its samples".into());
        };
        let read = |at: usize| half(bytes, format + at).ok_or("a WAV format cut short");
        let (code, channels, bits) = (read(0)?, usize::from(read(2)?), read(14)?);
        let rate = word(bytes, format + 4).ok_or("a WAV format cut short")?;
        // An extensible format says what it is further on.
        let code = if code == 0xFFFE { read(24)? } else { code };
        let one: fn(&[u8]) -> f32 = match (code, bits) {
            (1, 8) => |b| (f32::from(b[0]) - 128.0) / 128.0,
            (1, 16) => |b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
            (1, 24) => |b| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2_147_483_648.0,
            (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
            (3, 32) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            _ => {
                return Err(format!(
                    "a WAV file of kind {code} and {bits} bits is not read"
                ));
            }
        };
        if channels == 0 || rate == 0 {
            return Err("a WAV file of no channels or no rate".into());
        }
        let wide = usize::from(bits / 8);
        let mixed = data
            .chunks_exact(wide * channels)
            .map(|frame| frame.chunks_exact(wide).map(one).sum::<f32>() / channels as f32)
            .collect();
        Ok(Self { rate, data: mixed })
    }

    /// How long it is, in seconds.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.data.len() as f32 / self.rate as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::wav;

    /// A WAV file of `frames` frames of `channels` channels, of kind
    /// `code` and `bits` bits, every sample `bytes`.
    fn file(code: u16, channels: u16, bits: u16, sample: &[u8], frames: usize) -> Vec<u8> {
        let mut out = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        out.extend(16u32.to_le_bytes());
        out.extend(code.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(22_050u32.to_le_bytes());
        out.extend([0; 6]);
        out.extend(bits.to_le_bytes());
        // A chunk of another kind, of an odd length, is stepped over.
        out.extend(b"LIST\x03\0\0\0abc\0data");
        let data = sample.repeat(frames * usize::from(channels));
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn what_wav_writes_is_read_back() {
        let sample = Sample::wav(&wav(&[0.5, -0.5, 0.25, 0.25], 48_000)).expect("a WAV");
        assert_eq!(sample.rate, 48_000);
        assert_eq!(sample.data.len(), 2);
        assert!(sample.data[0].abs() < 1e-4 && (sample.data[1] - 0.25).abs() < 1e-4);
        assert!((sample.seconds() - 2.0 / 48_000.0).abs() < 1e-9);
    }

    #[test]
    fn every_kind_of_sample_is_read() {
        let kinds: [(u16, u16, &[u8]); 5] = [
            (1, 8, &[192]),
            (1, 16, &[0, 64]),
            (1, 24, &[0, 0, 64]),
            (1, 32, &[0, 0, 0, 64]),
            (3, 32, &0.5f32.to_le_bytes()),
        ];
        for (code, bits, bytes) in kinds {
            let sample = Sample::wav(&file(code, 2, bits, bytes, 3)).expect("a WAV");
            assert_eq!((sample.rate, sample.data.len()), (22_050, 3));
            assert!(
                sample.data.iter().all(|&one| (one - 0.5).abs() < 1e-6),
                "{bits}"
            );
        }
        // An extensible format, its kind further on.
        let mut long = file(0xFFFE, 1, 16, &[0, 64], 2);
        long.splice(
            36..36,
            [0; 8].into_iter().chain(1u16.to_le_bytes()).chain([0; 14]),
        );
        long[16] = 40;
        assert_eq!(Sample::wav(&long).expect("a WAV").data.len(), 2);
    }

    #[test]
    fn an_ogg_file_is_read_and_one_cut_short_is_not() {
        let bytes = include_bytes!("../tests/tick.ogg");
        let sample = Sample::read(bytes).expect("an Ogg file");
        assert_eq!(sample.rate, 44_100);
        assert!(
            (0.01..1.0).contains(&sample.seconds()),
            "{}",
            sample.seconds()
        );
        assert!(sample.data.iter().any(|one| one.abs() > 0.05));
        assert!(sample.data.iter().all(|one| one.abs() <= 1.0));
        assert!(Sample::read(&bytes[..40]).is_err());
        let mut broken = bytes.to_vec();
        let half = broken.len() / 2;
        broken[half..].fill(0xFF);
        assert!(Sample::ogg(&broken).is_err());
        assert!(Sample::read(b"RIFF").is_err());
    }

    #[test]
    fn what_is_no_wav_is_refused() {
        assert!(Sample::wav(b"OggS").is_err());
        assert!(Sample::wav(b"RIFF\0\0\0\0WAVE").is_err());
        assert!(Sample::wav(&file(1, 2, 12, &[0, 0], 1)).is_err());
        assert!(Sample::wav(&file(1, 0, 16, &[0, 0], 1)).is_err());
        let cut = file(1, 1, 16, &[0, 0], 1);
        assert!(Sample::wav(&cut[..30]).is_err());
    }
}
