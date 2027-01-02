//! Sound for a world of tiles (D-705).
//!
//! Nothing here changes the world: it is read, as the renderer reads it,
//! and what is heard is mixed from it.
//!
//! - [`Space`] is the ground as sound meets it: rock and solid things,
//!   doors, stairs and air, read from the world's columns.
//! - [`Flood`] spreads from the listener over open tiles, round corners,
//!   through doors and, dearly, through rock: every tile in reach knows
//!   how far the sound has come, what it came through, and which way it
//!   reaches the listener.
//! - [`Probe`] is a tile's room, by rays: how far the walls are, and how
//!   much of it is open. It makes the reverb and the first echoes.
//! - [`Bank`] is a game's sounds file: its slots, each a sound recorded
//!   ([`Sample`]) or, till it has one, made here ([`Kind`]); and its
//!   cues, each a change in the world that sounds a slot.
//! - [`Mixer`] plays the voices: a gain, a side, a low-pass and two
//!   shared reverbs.
//! - [`Soundscape`] reads a world each frame, finds by the cues what
//!   sounded, and places it.
//! - [`Output`] plays the mixer on the machine's device or through
//!   another program, and [`wav`] writes it to a file.
#![forbid(unsafe_code)]

#[cfg(any(windows, target_os = "macos"))]
mod device;
mod flood;
mod mixer;
#[cfg(not(target_arch = "wasm32"))]
mod output;
#[cfg(not(target_arch = "wasm32"))]
mod piped;
mod probe;
mod reverb;
mod sample;
mod scape;
mod slots;
mod sound;
mod space;
mod synth;
mod wav;

pub use flood::{Flood, Heard, Spread};
pub use mixer::{Mixer, Place, Room, Tap};
#[cfg(not(target_arch = "wasm32"))]
pub use output::{Output, rate};
#[cfg(not(target_arch = "wasm32"))]
pub use piped::{PLAYER, Piped};
pub use probe::{Probe, probe};
pub use sample::Sample;
pub use scape::{Listener, Soundscape, Told};
pub use slots::{Bank, Bed, Cue, On, Ready, Slot, Sounds, Where};
pub use sound::{Sound, Source};
pub use space::{Space, Spot};
pub use synth::Kind;
pub use wav::wav;
