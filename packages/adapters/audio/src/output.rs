//! Where a mixer's sound goes: the machine's own device where one is
//! built in (Windows, macOS), else through a program that plays it.

use crate::mixer::Mixer;
use crate::piped::Piped;
use std::sync::{Arc, Mutex};

/// A mixer being played, till dropped.
pub struct Output {
    #[cfg(any(windows, target_os = "macos"))]
    _device: Option<crate::device::Device>,
    _piped: Option<Piped>,
}

/// The samples a second to mix at: the device's own, where there is one
/// to ask, else `usual`.
#[must_use]
pub fn rate(usual: u32) -> u32 {
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(rate) = crate::device::rate() {
        return rate;
    }
    usual
}

impl Output {
    /// Plays `mixer`: through the program `player`, if one is named, else
    /// on the machine's device, else through the usual program.
    ///
    /// # Errors
    ///
    /// No device that starts, or no such program.
    pub fn start(mixer: Arc<Mutex<Mixer>>, player: Option<&str>) -> Result<Self, String> {
        #[cfg(any(windows, target_os = "macos"))]
        if player.is_none() {
            return Ok(Self {
                _device: Some(crate::device::Device::start(mixer)?),
                _piped: None,
            });
        }
        Ok(Self {
            #[cfg(any(windows, target_os = "macos"))]
            _device: None,
            _piped: Some(Piped::start(mixer, player.unwrap_or(crate::piped::PLAYER))?),
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_named_program_is_started_and_one_that_is_not_there_is_not() {
        let mixer = Arc::new(Mutex::new(Mixer::new(rate(48_000))));
        assert!(Output::start(Arc::clone(&mixer), Some("true")).is_ok());
        assert!(Output::start(mixer, Some("no-such-player-here")).is_err());
    }
}
