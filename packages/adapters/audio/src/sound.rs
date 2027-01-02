//! A sound to play: one made here, or a recorded one.

use crate::sample::Sample;
use crate::synth::{Kind, Noise, Tone};
use std::sync::Arc;

/// Where a sound comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// Made as it plays.
    Made(Kind),
    /// Recorded.
    Recorded(Sample),
}

/// A sound, and how it is played.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub source: Source,
    /// How loud, beside the others.
    pub gain: f32,
    /// How many times as high, and as fast, as it is of itself.
    pub pitch: f32,
    /// How much higher or lower each playing may be, as a share.
    pub vary: f32,
    /// Whether it sounds till it is let go, over and over.
    pub lasts: bool,
}

impl Sound {
    /// The made sound `kind`, as it is.
    #[must_use]
    pub fn made(kind: Kind) -> Self {
        Self {
            source: Source::Made(kind),
            gain: 1.0,
            pitch: 1.0,
            vary: 0.0,
            lasts: kind.lasts(),
        }
    }
}

/// A sound as it plays, sample by sample.
#[derive(Clone, Debug)]
pub(crate) enum Playing {
    Made(Tone),
    Recorded {
        data: Arc<[f32]>,
        /// Where it is in its samples, and how far a sample out takes it.
        at: f64,
        step: f64,
        lasts: bool,
    },
}

impl Playing {
    /// `sound` begun, mixed at `rate` samples a second, its own by `seed`.
    pub fn new(sound: &Sound, rate: f32, seed: u32) -> Self {
        let bend = 1.0 + sound.vary * Noise::new(seed).white();
        let pitch = (sound.pitch * bend).clamp(0.1, 10.0);
        match &sound.source {
            Source::Made(kind) => Self::Made(Tone::new(*kind, rate, seed, pitch)),
            Source::Recorded(sample) => Self::Recorded {
                data: Arc::clone(&sample.data),
                at: 0.0,
                step: f64::from(sample.rate as f32 / rate * pitch),
                lasts: sound.lasts,
            },
        }
    }

    /// The next sample, or none when it has ended.
    pub fn next(&mut self) -> Option<f32> {
        match self {
            Self::Made(tone) => tone.next(),
            Self::Recorded {
                data,
                at,
                step,
                lasts,
            } => {
                let long = data.len();
                if long == 0 || (!*lasts && *at >= long as f64) {
                    return None;
                }
                let whole = *at as usize;
                // Between two samples, by how far it is from each; round
                // again at the end, if it lasts.
                let (this, next) = (data[whole % long], data[(whole + 1) % long]);
                let next = if *lasts || whole + 1 < long {
                    next
                } else {
                    0.0
                };
                let share = (*at - whole as f64) as f32;
                *at += *step;
                if *lasts && *at >= long as f64 {
                    *at -= long as f64;
                }
                Some(this + (next - this) * share)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorded(lasts: bool, pitch: f32) -> Sound {
        let sample = Sample {
            rate: 24_000,
            data: vec![0.0, 1.0, 0.0, -1.0].into(),
        };
        Sound {
            source: Source::Recorded(sample),
            gain: 1.0,
            pitch,
            vary: 0.0,
            lasts,
        }
    }

    fn played(sound: &Sound, most: usize) -> Vec<f32> {
        let mut playing = Playing::new(sound, 48_000.0, 3);
        (0..most).map_while(|_| playing.next()).collect()
    }

    #[test]
    fn a_recorded_sound_is_played_at_the_mixers_rate_and_ends() {
        // Half the mixer's rate: each sample twice, the way between them.
        let once = played(&recorded(false, 1.0), 100);
        assert_eq!(once, vec![0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5]);
        // Twice as high, it is as recorded, and half as long.
        assert_eq!(
            played(&recorded(false, 2.0), 100),
            vec![0.0, 1.0, 0.0, -1.0]
        );
        let none = Sound {
            source: Source::Recorded(Sample {
                rate: 1,
                data: Vec::new().into(),
            }),
            ..recorded(false, 1.0)
        };
        assert!(played(&none, 10).is_empty());
    }

    #[test]
    fn one_that_lasts_goes_round_and_a_made_one_varies() {
        let round = played(&recorded(true, 2.0), 10);
        assert_eq!(
            round,
            vec![0.0, 1.0, 0.0, -1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 1.0]
        );
        let even = Sound::made(Kind::Chime);
        let bent = Sound {
            vary: 0.5,
            ..even.clone()
        };
        assert!(even.lasts != Sound::made(Kind::Wind).lasts);
        assert_ne!(played(&even, 400_000).len(), played(&bent, 400_000).len());
    }
}
