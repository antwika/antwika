//! A reverb: four delays fed back into each other, after two diffusers.

use crate::mixer::settled;

/// One reverb, its size fixed by its delays, its time set as it plays.
#[derive(Clone, Debug)]
pub struct Reverb {
    rate: f32,
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    damp: [f32; 4],
    gain: [f32; 4],
    diffusers: [(Vec<f32>, usize); 2],
    /// The time it is coming to, and is at, in seconds.
    time: f32,
}

impl Reverb {
    /// A reverb at `rate` whose delays are `delays`, in seconds.
    pub fn new(rate: f32, delays: [f32; 4]) -> Self {
        let line = |seconds: f32| vec![0.0; ((seconds * rate) as usize).max(1)];
        let mut reverb = Self {
            rate,
            lines: delays.map(line),
            at: [0; 4],
            damp: [0.0; 4],
            gain: [0.0; 4],
            diffusers: [(line(delays[0] * 0.31), 0), (line(delays[0] * 0.13), 0)],
            time: 0.0,
        };
        reverb.set_time(1.0);
        reverb
    }

    /// Sets how long a sound takes to die away by sixty decibels.
    pub fn set_time(&mut self, seconds: f32) {
        if (seconds - self.time).abs() < 0.01 {
            return;
        }
        self.time = seconds;
        for (gain, line) in self.gain.iter_mut().zip(&self.lines) {
            let delay = line.len() as f32 / self.rate;
            *gain = 10f32.powf(-3.0 * delay / seconds.max(0.05));
        }
    }

    /// A sample in, a sample out for each ear.
    pub fn next(&mut self, input: f32) -> (f32, f32) {
        let mut input = input;
        for (line, at) in &mut self.diffusers {
            let delayed = line[*at];
            let fed = settled(input + delayed * 0.6, 0.0);
            line[*at] = fed;
            *at = (*at + 1) % line.len();
            input = delayed - fed * 0.6;
        }
        let out = [0, 1, 2, 3].map(|line| self.lines[line][self.at[line]]);
        let half = out.iter().sum::<f32>() * 0.5;
        for line in 0..4 {
            // Each fed the others' sum turned about (a Householder
            // matrix), its highs worn off on the way round.
            let back = out[line] - half;
            self.damp[line] += 0.55 * (back - self.damp[line]);
            let fed = input + self.damp[line] * self.gain[line];
            self.lines[line][self.at[line]] = settled(fed, 0.0);
            self.at[line] = (self.at[line] + 1) % self.lines[line].len();
        }
        ((out[0] + out[2]) * 0.5, (out[1] + out[3]) * 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud the tail of a click is from `from` to `to` seconds.
    fn tail(time: f32, from: f32, to: f32) -> f32 {
        let mut reverb = Reverb::new(48_000.0, [0.041, 0.053, 0.067, 0.079]);
        reverb.set_time(time);
        let mut sum = 0.0;
        for sample in 0..(to * 48_000.0) as usize {
            let (left, right) = reverb.next(if sample == 0 { 1.0 } else { 0.0 });
            assert!(left.is_finite() && right.is_finite());
            if sample as f32 >= from * 48_000.0 {
                sum += left * left + right * right;
            }
        }
        sum
    }

    #[test]
    fn a_longer_time_rings_longer_and_all_die_away() {
        assert!(tail(2.5, 1.0, 1.5) > tail(0.5, 1.0, 1.5) * 100.0);
        assert!(tail(2.5, 0.0, 0.5) > tail(2.5, 3.0, 3.5) * 100.0);
    }
}
