//! The shell: what the desktop and web apps share. A [`Session`] runs an
//! instance in real time, [`Controls`] turn input into actions and
//! camera moves, and a [`View`] draws the world. None of it needs a
//! window, so all of it is tested headless.
#![forbid(unsafe_code)]

mod controls;
mod session;
mod view;

pub use controls::{Controls, Input, KeyName};
pub use session::{Action, RuntimeLoader, SPEEDS, Session};
pub use view::{Assets, View, load_assets, screenshot};

/// The size and framing of a screenshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// Pixels across and down.
    pub size: (u32, u32),
    /// Pixels per tile, or fit the world.
    pub zoom: Option<f32>,
    /// The tile at the center, or the world's center.
    pub center: Option<(f32, f32)>,
}
