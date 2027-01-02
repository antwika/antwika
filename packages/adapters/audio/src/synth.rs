//! The sounds, made and not recorded: a prototype's, to be heard through
//! the rooms, not to be kept.

use serde::Deserialize;
use std::f32::consts::TAU;

/// The sounds made here, to stand in a slot till a recorded one does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Kind {
    /// A tool on rock or wood.
    Strike,
    /// Rock coming loose.
    Crumble,
    /// A foot on the floor.
    Step,
    /// Something heavy coming down.
    Thud,
    /// A few syllables.
    Speech,
    /// A beast's voice.
    Growl,
    /// Metal rung: coins, a bell.
    Chime,
    /// A short note, for the player's own doings.
    Blip,
    /// Something into water.
    Splash,
    /// A hinge, a plank.
    Creak,
    /// A fire, as long as it burns.
    Crackle,
    /// Water dripping, as long as it is there.
    Drip,
    /// Water running.
    Flow,
    /// A thing at work, humming.
    Hum,
    /// A saw, a file, a broom, to and fro.
    Scrape,
    /// One asleep.
    Snore,
    /// The wind under the sky.
    Wind,
    /// The hum of the deep.
    Deep,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Self; 18] = [
        Self::Strike,
        Self::Crumble,
        Self::Step,
        Self::Thud,
        Self::Speech,
        Self::Growl,
        Self::Chime,
        Self::Blip,
        Self::Splash,
        Self::Creak,
        Self::Crackle,
        Self::Drip,
        Self::Flow,
        Self::Hum,
        Self::Scrape,
        Self::Snore,
        Self::Wind,
        Self::Deep,
    ];

    /// Whether it sounds till it is let go.
    #[must_use]
    pub fn lasts(self) -> bool {
        use Kind::{Crackle, Deep, Drip, Flow, Hum, Scrape, Snore, Wind};
        matches!(
            self,
            Crackle | Drip | Flow | Hum | Scrape | Snore | Wind | Deep
        )
    }
}

/// Noise: a xorshift, each voice its own.
#[derive(Clone, Copy, Debug)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// From nought to one.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    /// From minus one to one.
    pub fn white(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The samples a low-pass keeps to what it lets through before it asks again.
const KEEPS: u32 = 16;

/// The sine of `turn`, from nought to one, to a thousandth: a parabola, bent to
/// fit, as it is asked for with every sample (D-718).
fn sine(turn: f32) -> f32 {
    let turn = if turn > 0.5 { turn - 1.0 } else { turn };
    let arch = 16.0 * turn * (0.5 - turn.abs());
    arch + 0.225 * (arch * arch.abs() - arch)
}

/// How much is left, after `since`, of what fades to a third `over` a time; in
/// the end nothing.
fn faded(since: f32, over: f32) -> f32 {
    if since > 12.0 * over {
        return 0.0;
    }
    (-since / over).exp()
}

/// A sound as it is made, sample by sample.
#[derive(Clone, Debug)]
pub struct Tone {
    kind: Kind,
    rate: f32,
    /// The samples made.
    at: u32,
    noise: Noise,
    /// Its own pitch, from its seed.
    pitch: f32,
    /// A phase or two, and filters' memories.
    phase: [f32; 2],
    kept: [f32; 4],
    /// How much each of those lets through.
    shares: [f32; 4],
    /// A grain within it (a click, a drop, a syllable): the samples
    /// since it began, and its own pitch and loudness.
    grain: (f32, f32, f32),
}

impl Tone {
    /// A sound of `kind` at `rate` samples a second, `pitch` times as
    /// high, and as much shorter, as it is of itself.
    pub fn new(kind: Kind, rate: f32, seed: u32, pitch: f32) -> Self {
        let mut noise = Noise::new(seed);
        let rate = rate / pitch.clamp(0.1, 10.0);
        let pitch = noise.unit();
        Self {
            kind,
            rate,
            at: 0,
            noise,
            pitch,
            phase: [0.0; 2],
            kept: [0.0; 4],
            shares: [0.0; 4],
            grain: (f32::MAX, 0.0, 0.0),
        }
    }

    /// A sine of `hertz`, on the phase `which`.
    fn sine(&mut self, which: usize, hertz: f32) -> f32 {
        self.phase[which] = (self.phase[which] + hertz / self.rate).fract();
        sine(self.phase[which])
    }

    /// `input` with what is above `hertz` taken off, in the memory `which`.
    fn low(&mut self, which: usize, input: f32, hertz: f32) -> f32 {
        if self.at % KEEPS == 1 {
            self.shares[which] = 1.0 - (-TAU * hertz / self.rate).exp();
        }
        self.kept[which] += self.shares[which] * (input - self.kept[which]);
        self.kept[which] = crate::mixer::settled(self.kept[which], 0.0);
        self.kept[which]
    }

    /// The next sample, or none when it has ended.
    pub fn next(&mut self) -> Option<f32> {
        let t = self.at as f32 / self.rate;
        self.at = self.at.saturating_add(1);
        let fade = |over: f32| faded(t, over);
        Some(match self.kind {
            Kind::Strike => {
                if t > 0.25 {
                    return None;
                }
                let ring = 1500.0 + 900.0 * self.pitch;
                let click = self.noise.white() * fade(0.003);
                click * 0.7
                    + self.sine(0, ring) * fade(0.045) * 0.5
                    + self.sine(1, ring * 2.76) * fade(0.018) * 0.3
            }
            Kind::Crumble => {
                if t > 0.8 {
                    return None;
                }
                let grit = self.noise.white();
                let rumble = self.low(0, grit, 500.0 + 300.0 * self.pitch);
                let pebble = if self.noise.unit() < 40.0 / self.rate {
                    1.0
                } else {
                    0.0
                };
                let rattle = self.low(1, pebble * 6.0, 2500.0);
                (rumble * 2.5 + rattle) * (t / 0.01).min(1.0) * fade(0.18)
            }
            Kind::Step => {
                if t > 0.12 {
                    return None;
                }
                let thud = self.sine(0, 95.0 - 250.0 * t + 30.0 * self.pitch) * fade(0.025);
                let scuff = self.noise.white();
                thud * 0.8 + self.low(0, scuff, 1800.0) * fade(0.008) * 0.5
            }
            Kind::Speech => {
                let hertz = 150.0;
                // Three or four syllables, each a vowel of its own.
                let (long, syllables) = (0.13, 3.0 + (self.pitch * 2.0).floor());
                if t > long * syllables {
                    return None;
                }
                let within = t % long;
                if within < 1.0 / self.rate {
                    self.grain = (0.0, 500.0 + 500.0 * self.noise.unit(), self.noise.unit());
                }
                let bend = 1.0 + 0.12 * (self.grain.2 - 0.5) - 0.3 * within;
                self.phase[0] = (self.phase[0] + hertz * bend / self.rate).fract();
                let buzz = 1.0 - 2.0 * self.phase[0];
                // The vowel: the buzz through a low-pass at its first
                // formant, and a ring at its second.
                let mouth = self.low(0, buzz, self.grain.1);
                let shape = (within / 0.015).min(1.0) * ((long - within) / 0.04).clamp(0.0, 1.0);
                (mouth + self.low(1, buzz - mouth, self.grain.1 * 2.6) * 0.5) * shape
            }
            Kind::Thud => {
                if t > 0.35 {
                    return None;
                }
                let dull = self.noise.white();
                self.sine(0, 62.0 - 40.0 * t) * fade(0.08) + self.low(0, dull, 300.0) * fade(0.03)
            }
            Kind::Growl => {
                if t > 0.7 {
                    return None;
                }
                let shake = 1.0 + 0.12 * self.sine(1, 19.0);
                self.phase[0] =
                    (self.phase[0] + (60.0 + 30.0 * self.pitch) * shake / self.rate).fract();
                let rasp = 1.0 - 2.0 * self.phase[0];
                self.low(0, rasp, 650.0) * (t / 0.05).min(1.0) * ((0.7 - t) / 0.3).min(1.0) * 1.4
            }
            Kind::Chime => {
                if t > 1.2 {
                    return None;
                }
                let note = 1100.0 + 500.0 * self.pitch;
                self.sine(0, note) * fade(0.3) * 0.6 + self.sine(1, note * 2.41) * fade(0.12) * 0.3
            }
            Kind::Blip => {
                if t > 0.09 {
                    return None;
                }
                self.sine(0, 880.0) * (t / 0.005).min(1.0) * fade(0.03) * 0.8
            }
            Kind::Splash => {
                if t > 0.6 {
                    return None;
                }
                let spray = self.noise.white();
                self.low(0, spray, 400.0 + 3500.0 * fade(0.1))
                    * (t / 0.004).min(1.0)
                    * fade(0.13)
                    * 1.5
            }
            Kind::Creak => {
                if t > 0.6 {
                    return None;
                }
                let bend = 170.0 + 70.0 * self.sine(1, 2.5 + self.pitch);
                self.phase[0] = (self.phase[0] + bend / self.rate).fract();
                let rasp = 1.0 - 2.0 * self.phase[0];
                let shape = (t / 0.05).min(1.0) * ((0.6 - t) / 0.2).min(1.0);
                (rasp - self.low(0, rasp, 500.0)) * shape * 0.5
            }
            Kind::Flow => {
                let rush = self.noise.white();
                let swell = 0.7 + 0.3 * self.sine(0, 0.4 + 0.3 * self.pitch);
                (self.low(0, rush, 1400.0) - self.low(1, rush, 350.0)) * swell
            }
            Kind::Hum => {
                let beat = 0.8 + 0.2 * self.sine(1, 6.0);
                let hiss = self.noise.white();
                (self.sine(0, 110.0) * 0.5 + self.low(0, hiss, 400.0) * 0.5) * beat
            }
            Kind::Scrape => {
                let stroke = self.sine(0, 1.6).abs();
                let grit = self.noise.white();
                (self.low(0, grit, 2600.0) - self.low(1, grit, 700.0)) * stroke
            }
            Kind::Snore => {
                let breath = self.sine(0, 0.3).max(0.0);
                let rasp = self.noise.white() * (0.6 + 0.4 * self.sine(1, 38.0));
                self.low(0, rasp, 260.0) * breath * 3.0
            }
            Kind::Crackle => {
                if self.noise.unit() < 14.0 / self.rate {
                    self.grain = (0.0, 0.0, 0.2 + 0.8 * self.noise.unit());
                }
                let since = self.grain.0 / self.rate;
                self.grain.0 += 1.0;
                let snap = self.noise.white() * faded(since, 0.0015) * self.grain.2;
                let hiss = self.noise.white();
                snap + self.low(0, hiss, 900.0) * 0.06
            }
            Kind::Drip => {
                if self.noise.unit() < 0.7 / self.rate {
                    self.grain = (0.0, 700.0 + 500.0 * self.noise.unit(), 1.0);
                }
                let since = self.grain.0 / self.rate;
                self.grain.0 += 1.0;
                let hertz = self.grain.1 * (1.0 + 9.0 * since.min(0.08));
                self.sine(0, hertz) * faded(since, 0.03) * self.grain.2
            }
            Kind::Wind => {
                let gust = 0.5 + 0.5 * self.sine(0, 0.07 + 0.05 * self.pitch);
                let hush = self.noise.white();
                let soft = self.low(0, hush, 250.0 + 500.0 * gust);
                self.low(1, soft, 900.0) * (0.4 + 0.6 * gust) * 1.6
            }
            Kind::Deep => {
                let swell = 0.6 + 0.4 * self.sine(0, 0.05);
                let hush = self.noise.white();
                let dark = self.low(0, hush, 90.0);
                (self.low(1, dark, 90.0) * 7.0 + self.sine(1, 52.0) * 0.12) * swell
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four seconds of a kind, or all of it: a drop has fallen by then.
    fn made(kind: Kind, pitch: f32) -> Vec<f32> {
        let mut tone = Tone::new(kind, 48_000.0, 7, pitch);
        (0..192_000).map_while(|_| tone.next()).collect()
    }

    #[test]
    fn the_quick_sine_is_as_good_as_the_true_one() {
        for at in 0..1000u16 {
            let turn = f32::from(at) / 1000.0;
            let off = (sine(turn) - (turn * TAU).sin()).abs();
            assert!(off < 0.002, "{turn}: {off}");
        }
        assert!(faded(0.1, 0.1) > 0.36 && faded(1.3, 0.1) == 0.0);
    }

    #[test]
    fn every_sound_sounds_and_the_short_ones_end() {
        for kind in Kind::ALL {
            let made = made(kind, 1.0);
            let peak = made
                .iter()
                .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
            let square: f32 = made.iter().map(|sample| sample * sample).sum();
            let mean = (square / made.len() as f32).sqrt();
            println!(
                "{kind:?}: peak {peak:.2}, mean {mean:.3}, {} samples",
                made.len()
            );
            assert!(peak > 0.05 && peak < 1.6, "{kind:?} peaks at {peak}");
            assert!(made.iter().all(|sample| sample.is_finite()));
            assert_eq!(made.len() == 192_000, kind.lasts(), "{kind:?}");
        }
    }

    #[test]
    fn a_higher_pitch_is_shorter() {
        let (low, high) = (made(Kind::Chime, 0.5), made(Kind::Chime, 2.0));
        assert!(low.len() > high.len() * 3);
    }
}
