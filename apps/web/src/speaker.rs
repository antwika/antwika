//! The game's sound in a page (D-705): what the mixer makes, handed to
//! the browser a little ahead of when it is heard.
//!
//! A browser plays no sound before the player has touched the page: till
//! then what is mixed is thrown away, so that it is not all heard at
//! once when the sound comes on.

use antwika_shell::Sound;
use web_sys::{AudioContext, AudioContextOptions, AudioContextState};

/// How far ahead of the clock sound is handed over, in seconds, and the
/// frames handed over at a time.
const AHEAD: f64 = 0.12;
const FRAMES: usize = 2048;
/// The samples a second mixed in a page: as much as is heard of these sounds, and a
/// third less to make than what it would play at (D-718).
const RATE: f32 = 32_000.0;

/// The page's way out for sound.
pub struct Speaker {
    context: AudioContext,
    /// Up to when, on the context's clock, sound has been handed over.
    until: f64,
    mixed: Vec<f32>,
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Speaker {
    /// The page's speaker, if the browser has one.
    pub fn new() -> Option<Self> {
        let options = AudioContextOptions::new();
        options.set_sample_rate(RATE);
        // A browser that will not have that rate has its own.
        let context = AudioContext::new_with_context_options(&options);
        Some(Self {
            context: context.or_else(|_| AudioContext::new()).ok()?,
            until: 0.0,
            mixed: vec![0.0; FRAMES * 2],
            left: vec![0.0; FRAMES],
            right: vec![0.0; FRAMES],
        })
    }

    /// The samples a second it plays at.
    pub fn rate(&self) -> u32 {
        self.context.sample_rate() as u32
    }

    /// Hands over what `sound` makes, as far ahead as is kept; to be
    /// called each frame.
    pub fn play(&mut self, sound: &Sound) {
        if self.context.state() != AudioContextState::Running {
            // Not yet let to: asked again, what is made meanwhile let go.
            let _ = self.context.resume();
            sound.skip();
            self.until = 0.0;
            return;
        }
        let now = self.context.current_time();
        if self.until < now {
            self.until = now + 0.02;
        }
        let rate = self.context.sample_rate();
        while self.until < now + AHEAD {
            sound.render(&mut self.mixed);
            for (frame, (left, right)) in self
                .mixed
                .chunks(2)
                .zip(self.left.iter_mut().zip(&mut self.right))
            {
                (*left, *right) = (frame[0], frame[1]);
            }
            let handed = self
                .context
                .create_buffer(2, FRAMES as u32, rate)
                .and_then(|buffer| {
                    buffer.copy_to_channel(&self.left, 0)?;
                    buffer.copy_to_channel(&self.right, 1)?;
                    let source = self.context.create_buffer_source()?;
                    source.set_buffer(Some(&buffer));
                    source.connect_with_audio_node(&self.context.destination())?;
                    source.start_with_when(self.until)
                });
            if handed.is_err() {
                return;
            }
            self.until += FRAMES as f64 / f64::from(rate);
        }
    }
}
