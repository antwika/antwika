//! The mixer: each voice a gain, a side and a low-pass, into two shared
//! reverbs and the room's first echoes.

use crate::reverb::Reverb;
use crate::sound::{Playing, Sound};
use std::f32::consts::{FRAC_PI_4, TAU};

/// The most voices at once.
const MOST: usize = 48;
/// The longest a first echo is late, in seconds.
const LATEST: f32 = 0.3;

/// Where a voice is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// How loud, from nought to one.
    pub gain: f32,
    /// Its side, from minus one, left, to one, right.
    pub pan: f32,
    /// Above how many hertz it is dulled.
    pub cutoff: f32,
    /// How much of it goes to the small reverb and to the large.
    pub small: f32,
    pub large: f32,
}

/// A first echo off a wall: how late, how loud, and on which side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tap {
    pub late: f32,
    pub gain: f32,
    pub pan: f32,
}

/// The room the listener is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// How long each reverb rings, in seconds.
    pub small: f32,
    pub large: f32,
    /// The first echoes, off the wall each way.
    pub taps: [Tap; 4],
}

impl Default for Room {
    fn default() -> Self {
        Self {
            small: 0.4,
            large: 1.5,
            taps: [Tap::default(); 4],
        }
    }
}

/// `now`, or `to` when it is as good as there: what comes ever nearer to nothing
/// is at last so small a number that reckoning with it takes many times as long
/// (D-718).
pub(crate) fn settled(now: f32, to: f32) -> f32 {
    if (now - to).abs() < 1e-7 { to } else { now }
}

/// A place as the mixer plays it: to each ear, the low-pass's share, and
/// to each reverb.
type Set = [f32; 5];

fn set(place: Place, rate: f32) -> Set {
    let angle = (place.pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    let share = 1.0 - (-TAU * place.cutoff.clamp(80.0, 20_000.0) / rate).exp();
    [
        place.gain * angle.cos(),
        place.gain * angle.sin(),
        share,
        place.small,
        place.large,
    ]
}

#[derive(Clone, Debug)]
struct Voice {
    /// What holds it, if it lasts.
    key: Option<u64>,
    playing: Playing,
    /// Its own loudness.
    level: f32,
    now: Set,
    to: Set,
    low: f32,
    /// Let go: it fades, and is gone.
    gone: bool,
}

/// The mixer.
#[derive(Clone, Debug)]
pub struct Mixer {
    rate: f32,
    voices: Vec<Voice>,
    small: Reverb,
    large: Reverb,
    /// What the walls echo: the dry sound, kept a while.
    echo: Vec<f32>,
    at: usize,
    /// The taps now and those before, and how far over it has gone.
    taps: [[Tap; 4]; 2],
    over: f32,
    seed: u32,
    /// The loudest sample so far.
    peak: f32,
    /// How loud all of it is to be, and how loud it is on the way there.
    volume: [f32; 2],
}

impl Mixer {
    /// A mixer at `rate` samples a second.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        let rate = rate as f32;
        Self {
            rate,
            voices: Vec::new(),
            small: Reverb::new(rate, [0.0113, 0.0171, 0.0229, 0.0293]),
            large: Reverb::new(rate, [0.0431, 0.0557, 0.0673, 0.0811]),
            echo: vec![0.0; (LATEST * rate) as usize + 1],
            at: 0,
            taps: [[Tap::default(); 4]; 2],
            over: 1.0,
            seed: 1,
            peak: 0.0,
            volume: [1.0; 2],
        }
    }

    /// Has all of it be as loud as `share` of what it is, from nought to one.
    pub fn louden(&mut self, share: f32) {
        self.volume[0] = share.clamp(0.0, 1.0);
    }

    /// The samples a second.
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.rate as u32
    }

    /// The voices sounding.
    #[must_use]
    pub fn voices(&self) -> usize {
        self.voices.len()
    }

    /// The loudest sample so far.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.peak
    }

    fn voice(&mut self, key: Option<u64>, sound: &Sound, place: Place) -> Voice {
        self.seed = self.seed.wrapping_add(1);
        let to = set(place, self.rate);
        Voice {
            key,
            playing: Playing::new(sound, self.rate, self.seed),
            level: sound.gain,
            // A short sound is there at once; a lasting one comes in.
            now: if key.is_some() {
                [0.0, 0.0, to[2], 0.0, 0.0]
            } else {
                to
            },
            to,
            low: 0.0,
            gone: false,
        }
    }

    /// Plays a short sound once. With every voice taken, it takes the
    /// quietest short one's place if it is louder, and else is not heard.
    pub fn play(&mut self, sound: &Sound, place: Place) {
        let voice = self.voice(None, sound, place);
        if self.voices.len() < MOST {
            return self.voices.push(voice);
        }
        let loud = |voice: &Voice| voice.to[0] + voice.to[1];
        let quietest = self
            .voices
            .iter_mut()
            .filter(|voice| voice.key.is_none())
            .min_by(|a, b| loud(a).total_cmp(&loud(b)));
        if let Some(old) = quietest.filter(|old| loud(old) < loud(&voice)) {
            *old = voice;
        }
    }

    /// Has a lasting sound heard at `place`, begun if it is not yet.
    pub fn hold(&mut self, key: u64, sound: &Sound, place: Place) {
        let to = set(place, self.rate);
        let held = |voice: &&mut Voice| voice.key == Some(key);
        if let Some(voice) = self.voices.iter_mut().find(held) {
            (voice.to, voice.gone) = (to, false);
        } else {
            let voice = self.voice(Some(key), sound, place);
            self.voices.push(voice);
        }
    }

    /// Lets go of every lasting sound whose key `keep` does not hold.
    pub fn keep(&mut self, keep: impl Fn(u64) -> bool) {
        for voice in &mut self.voices {
            if voice.key.is_some_and(|key| !keep(key)) {
                voice.gone = true;
                (voice.to[0], voice.to[1]) = (0.0, 0.0);
            }
        }
    }

    /// Moves the listener into `room`.
    pub fn room(&mut self, room: Room) {
        self.small.set_time(room.small);
        self.large.set_time(room.large);
        if room.taps != self.taps[0] {
            self.taps = [room.taps, self.taps[0]];
            self.over = 0.0;
        }
    }

    /// Lets go by unheard what sounds once, and has what lasts be there still.
    pub fn skip(&mut self) {
        let lasts = |voice: &Voice| voice.key.is_some() && !voice.gone;
        self.voices.retain(lasts);
    }

    /// Fills `out`, a sample for the left ear and one for the right by
    /// turns.
    pub fn render(&mut self, out: &mut [f32]) {
        // Turned all the way down, there is nothing to make (D-718).
        if self.volume[0] <= 0.0 && self.volume[1] < 1e-4 {
            self.skip();
            return out.fill(0.0);
        }
        // A thirtieth of a second to come to a new place.
        let toward = 1.0 - (-30.0 / self.rate).exp();
        let span = self.echo.len();
        for frame in out.as_chunks_mut::<2>().0 {
            let (mut left, mut right, mut dry, mut small, mut large) = (0.0, 0.0, 0.0, 0.0, 0.0);
            self.voices.retain_mut(|voice| {
                let Some(sample) = voice.playing.next() else {
                    return false;
                };
                for (now, to) in voice.now.iter_mut().zip(voice.to) {
                    *now = settled(*now + toward * (to - *now), to);
                }
                let low = voice.low + voice.now[2] * (sample * voice.level - voice.low);
                voice.low = settled(low, 0.0);
                left += voice.low * voice.now[0];
                right += voice.low * voice.now[1];
                let heard = voice.low * (voice.now[0] + voice.now[1]);
                dry += heard;
                small += heard * voice.now[3];
                large += heard * voice.now[4];
                !(voice.gone && voice.now[0] + voice.now[1] < 1e-4)
            });
            self.echo[self.at] = dry;
            self.over = (self.over + 20.0 / self.rate).min(1.0);
            for (taps, share) in self.taps.iter().zip([self.over, 1.0 - self.over]) {
                for tap in taps.iter().filter(|tap| tap.gain > 0.0 && share > 0.0) {
                    let late = ((tap.late.min(LATEST) * self.rate) as usize).min(span - 1);
                    let echoed = self.echo[(self.at + span - late) % span] * tap.gain * share;
                    left += echoed * (1.0 - tap.pan).min(1.0);
                    right += echoed * (1.0 + tap.pan).min(1.0);
                }
            }
            self.at = (self.at + 1) % span;
            let (near, far) = (self.small.next(small), self.large.next(large));
            // Loud sums bend instead of breaking.
            let bent = |sample: f32| (sample * 1.3).tanh();
            self.volume[1] += toward * (self.volume[0] - self.volume[1]);
            frame[0] = bent(left + near.0 + far.0) * self.volume[1];
            frame[1] = bent(right + near.1 + far.1) * self.volume[1];
            self.peak = self.peak.max(frame[0].abs()).max(frame[1].abs());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::Kind;

    fn place(gain: f32, pan: f32, cutoff: f32) -> Place {
        Place {
            gain,
            pan,
            cutoff,
            small: 0.0,
            large: 0.0,
        }
    }

    /// The energy in each ear of `seconds` of the mixer.
    fn energy(mixer: &mut Mixer, seconds: f32) -> (f32, f32) {
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        mixer.render(&mut out);
        out.as_chunks::<2>()
            .0
            .iter()
            .fold((0.0, 0.0), |(left, right), frame| {
                (left + frame[0] * frame[0], right + frame[1] * frame[1])
            })
    }

    #[test]
    fn a_voice_is_on_its_side_and_ends() {
        let mut mixer = Mixer::new(48_000);
        mixer.play(&Sound::made(Kind::Strike), place(1.0, 1.0, 16_000.0));
        let (left, right) = energy(&mut mixer, 0.5);
        assert!(right > 1.0 && left < right * 0.001, "{left} {right}");
        assert_eq!(mixer.voices(), 0);
    }

    #[test]
    fn it_is_as_loud_as_asked_for_and_comes_to_that_at_once_but_without_a_click() {
        let heard = |share: f32| {
            let mut mixer = Mixer::new(48_000);
            mixer.louden(share);
            energy(&mut mixer, 0.5);
            mixer.play(&Sound::made(Kind::Strike), place(1.0, 0.0, 16_000.0));
            energy(&mut mixer, 0.5).0
        };
        assert!(heard(0.0) < 1e-6);
        let (half, full) = (heard(0.5), heard(1.0));
        assert!((half * 4.0 - full).abs() < full * 0.01, "{half} {full}");
        assert_eq!(heard(7.0), full);
    }

    #[test]
    fn what_is_skipped_is_gone_unheard_but_for_what_lasts() {
        let mut mixer = Mixer::new(48_000);
        mixer.play(&Sound::made(Kind::Strike), place(1.0, 0.0, 16_000.0));
        mixer.hold(1, &Sound::made(Kind::Hum), place(1.0, 0.0, 16_000.0));
        mixer.hold(2, &Sound::made(Kind::Hum), place(1.0, 0.0, 16_000.0));
        mixer.keep(|key| key == 1);
        mixer.skip();
        assert_eq!(mixer.voices(), 1);
        // Turned down it comes to rest, and then makes nothing.
        mixer.louden(0.0);
        energy(&mut mixer, 1.0);
        mixer.play(&Sound::made(Kind::Strike), place(1.0, 0.0, 16_000.0));
        assert_eq!(energy(&mut mixer, 0.1), (0.0, 0.0));
        assert_eq!(mixer.voices(), 1);
    }

    #[test]
    fn a_low_cutoff_dulls_and_a_reverb_rings_on() {
        let heard = |cutoff: f32, large: f32, from: f32| {
            let mut mixer = Mixer::new(48_000);
            mixer.play(
                &Sound::made(Kind::Strike),
                Place {
                    large,
                    ..place(1.0, 0.0, cutoff)
                },
            );
            energy(&mut mixer, from);
            energy(&mut mixer, 0.3).0
        };
        assert!(heard(16_000.0, 0.0, 0.0) > heard(300.0, 0.0, 0.0) * 5.0);
        // Half a second on, only the reverb is left.
        assert_eq!(heard(16_000.0, 0.0, 0.5), 0.0);
        assert!(heard(16_000.0, 0.5, 0.5) > 1e-4);
    }

    #[test]
    fn a_held_sound_lasts_till_let_go_and_echoes_come_late() {
        let mut mixer = Mixer::new(48_000);
        mixer.hold(9, &Sound::made(Kind::Crackle), place(1.0, 0.0, 16_000.0));
        mixer.hold(9, &Sound::made(Kind::Crackle), place(0.5, 0.0, 16_000.0));
        energy(&mut mixer, 1.0);
        assert_eq!(mixer.voices(), 1);
        mixer.keep(|key| key != 9);
        energy(&mut mixer, 1.0);
        assert_eq!(mixer.voices(), 0);
        // A wall to the right: the click is heard again there, later.
        let mut room = Room::default();
        room.taps[0] = Tap {
            late: 0.2,
            gain: 0.5,
            pan: 1.0,
        };
        mixer.room(room);
        energy(&mut mixer, 0.1);
        mixer.play(&Sound::made(Kind::Step), place(1.0, -1.0, 16_000.0));
        let first = energy(&mut mixer, 0.15);
        let then = energy(&mut mixer, 0.2);
        assert!(first.0 > 0.1 && first.1 < first.0 * 0.001, "{first:?}");
        assert!(then.1 > 0.01 && then.0 < then.1 * 0.001, "{then:?}");
    }

    #[test]
    fn more_than_all_the_voices_keeps_the_loudest() {
        let mut mixer = Mixer::new(48_000);
        for _ in 0..MOST + 16 {
            mixer.play(&Sound::made(Kind::Step), place(0.1, 0.0, 16_000.0));
        }
        mixer.play(&Sound::made(Kind::Strike), place(1.0, 0.0, 16_000.0));
        assert_eq!(mixer.voices(), MOST);
        assert!(
            mixer
                .voices
                .iter()
                .any(|voice| voice.to[0] + voice.to[1] > 1.0)
        );
        energy(&mut mixer, 0.2);
        assert!(mixer.peak() > 0.1 && mixer.peak() <= 1.0);
    }
}
