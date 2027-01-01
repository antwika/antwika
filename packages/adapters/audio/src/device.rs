//! The mixer played by the machine's own sound device, where that needs
//! nothing built that is not there: Windows and macOS.

use crate::mixer::Mixer;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex, PoisonError};

/// A device playing a mixer, till dropped.
pub struct Device {
    _stream: cpal::Stream,
}

/// The samples a second the machine's device plays at, if it has one.
#[must_use]
pub fn rate() -> Option<u32> {
    let device = cpal::default_host().default_output_device()?;
    Some(device.default_output_config().ok()?.sample_rate().0)
}

impl Device {
    /// Plays `mixer` on the machine's device, as the device would have it:
    /// its own number of channels, the first two the left and the right.
    ///
    /// # Errors
    ///
    /// No device, one of another rate than the mixer's, or one that does
    /// not start.
    pub fn start(mixer: Arc<Mutex<Mixer>>) -> Result<Self, String> {
        let wrong = |error: &dyn std::fmt::Display| format!("the sound device: {error}");
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no sound device")?;
        let supported = device
            .default_output_config()
            .map_err(|error| wrong(&error))?;
        let rate = mixer.lock().unwrap_or_else(PoisonError::into_inner).rate();
        if supported.sample_rate().0 != rate {
            return Err(format!(
                "the sound device plays at {}, not {rate}",
                supported.sample_rate().0
            ));
        }
        let channels = usize::from(supported.channels()).max(1);
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let mut stereo = Vec::new();
        // Fills `stereo` with as many frames as `frames`, from the mixer.
        let mut mixed = move |frames: usize| {
            stereo.resize(frames * 2, 0.0);
            mixer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .render(&mut stereo);
            std::mem::take(&mut stereo)
        };
        // A frame's sample for the channel: left, right, or none; one
        // channel alone has both.
        let one = move |frame: &[f32], channel: usize| match (channels, channel) {
            (1, _) => (frame[0] + frame[1]) * 0.5,
            (_, 0 | 1) => frame[channel],
            _ => 0.0,
        };
        let failed = |error: cpal::StreamError| eprintln!("the sound device: {error}");
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let stereo = mixed(out.len() / channels);
                    for (frame, into) in stereo.chunks(2).zip(out.chunks_mut(channels)) {
                        for (channel, sample) in into.iter_mut().enumerate() {
                            *sample = one(frame, channel);
                        }
                    }
                },
                failed,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    let stereo = mixed(out.len() / channels);
                    for (frame, into) in stereo.chunks(2).zip(out.chunks_mut(channels)) {
                        for (channel, sample) in into.iter_mut().enumerate() {
                            *sample =
                                (one(frame, channel).clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
                        }
                    }
                },
                failed,
                None,
            ),
            other => return Err(format!("the sound device wants samples as {other:?}")),
        }
        .map_err(|error| wrong(&error))?;
        stream.play().map_err(|error| wrong(&error))?;
        Ok(Self { _stream: stream })
    }
}
