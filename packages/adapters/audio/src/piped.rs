//! The mixer played through another program: its samples written, as
//! they are due, to the program's input: the way out where no sound
//! library is built, `paplay` under WSLg and on Linux.

use crate::mixer::Mixer;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The program asked when none is named: `{rate}` is the samples a
/// second; it is given samples of sixteen bits, left and right by turns.
pub const PLAYER: &str = "paplay --raw --rate={rate} --channels=2 --format=s16le --latency-msec=60";
/// The frames written at a time, and how far ahead of the clock.
const BLOCK: usize = 480;
const AHEAD: Duration = Duration::from_millis(40);

/// A mixer being played, till dropped.
pub struct Piped {
    child: Child,
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
}

impl Piped {
    /// Starts `command`, its words split at spaces, and feeds it what
    /// `mixer` plays.
    ///
    /// # Errors
    ///
    /// The program does not start.
    pub fn start(mixer: Arc<Mutex<Mixer>>, command: &str) -> Result<Self, String> {
        let rate = mixer.lock().unwrap_or_else(PoisonError::into_inner).rate();
        let command = command.replace("{rate}", &rate.to_string());
        let mut words = command.split_whitespace();
        let program = words.next().ok_or("no program to play the sound")?;
        let mut child = Command::new(program)
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|error| format!("{program}: {error}"))?;
        let mut input = child.stdin.take().ok_or("the player takes no input")?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let writer = std::thread::spawn(move || {
            let began = Instant::now();
            let mut written = 0u64;
            let mut block = vec![0.0f32; BLOCK * 2];
            let mut bytes = Vec::with_capacity(BLOCK * 4);
            // Till let go, or the player is gone.
            let mut playing = true;
            while playing && !stopped.load(Ordering::Relaxed) {
                let due = Duration::from_secs_f64(written as f64 / f64::from(rate));
                if let Some(early) = due.checked_sub(began.elapsed() + AHEAD) {
                    std::thread::sleep(early);
                }
                mixer
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .render(&mut block);
                bytes.clear();
                for sample in &block {
                    let whole = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
                    bytes.extend_from_slice(&whole.to_le_bytes());
                }
                playing = input.write_all(&bytes).is_ok();
                written += BLOCK as u64;
            }
        });
        Ok(Self {
            child,
            stop,
            writer: Some(writer),
        })
    }
}

impl Drop for Piped {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = self.writer.take().map(JoinHandle::join);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::mixer::Place;
    use crate::synth::Kind;

    #[test]
    fn a_program_is_fed_the_sound_as_fast_as_it_plays() {
        let file = std::env::temp_dir().join(format!("antwika-piped-{}", std::process::id()));
        let mixer = Arc::new(Mutex::new(Mixer::new(48_000)));
        let place = Place {
            gain: 1.0,
            pan: 0.0,
            cutoff: 16_000.0,
            small: 0.0,
            large: 0.0,
        };
        mixer
            .lock()
            .expect("the mixer")
            .hold(1, &crate::sound::Sound::made(Kind::Wind), place);
        let command = format!("dd of={} status=none", file.display());
        let piped = Piped::start(Arc::clone(&mixer), &command).expect("dd starts");
        std::thread::sleep(Duration::from_millis(300));
        drop(piped);
        let bytes = std::fs::read(&file).expect("what was played");
        let _ = std::fs::remove_file(&file);
        // Three tenths of a second, and what is written ahead: 192 bytes
        // a millisecond.
        assert!(
            (200 * 192..=450 * 192).contains(&bytes.len()),
            "{}",
            bytes.len()
        );
        assert!(
            bytes
                .as_chunks::<2>()
                .0
                .iter()
                .any(|&pair| i16::from_le_bytes(pair).abs() > 300)
        );
        assert!(Piped::start(Arc::clone(&mixer), "no-such-player-here").is_err());
        // A player that is gone at once is written to no more.
        let gone = Piped::start(Arc::clone(&mixer), "true").expect("true starts");
        std::thread::sleep(Duration::from_millis(150));
        drop(gone);
        assert!(Piped::start(mixer, " ").is_err());
    }
}
