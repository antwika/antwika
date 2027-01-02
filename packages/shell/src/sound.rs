//! The world's sound (D-705): the game's sounds file, what the player
//! does, and what the listener hears of the world each frame.
//!
//! The listener is the middle of the screen on the level shown. What the
//! player does sounds a slot `ui.NAME` of the sounds file, if it has one:
//! some by the key itself, most by what has changed since the frame
//! before, so that a board opened by a click sounds as one opened by its
//! key.

use crate::{Controls, Input, KeyName, View};
use antwika_audio::{Bank, Listener, Mixer, Soundscape, Told};
use antwika_domain::world::World;
use antwika_ports::data_source::DataSource;
use antwika_render_wgpu::appearance::Tone;
use std::sync::{Arc, Mutex};

/// The samples a second sound is mixed at, where nothing asks otherwise.
pub const RATE: u32 = 48_000;
/// A report with so much blood in it, and more, has its BAM (D-603).
const GORY: f32 = 0.3;

/// What was so at the last frame, to tell what the player has changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Was {
    paused: bool,
    on_air: bool,
    board: bool,
    sheet: bool,
    follow: bool,
    level: i32,
    overlays: usize,
    /// How long the channel's report has been on, if one is.
    report: Option<f32>,
}

/// The slot an alert of `tone` sounds, after `ui.`.
fn alert(tone: Tone) -> &'static str {
    match tone {
        Tone::Plain => "alert.plain",
        Tone::Tense => "alert.tense",
        Tone::Sad => "alert.sad",
        Tone::Funny => "alert.funny",
        Tone::Warm => "alert.warm",
        Tone::Grand => "alert.grand",
    }
}

/// A game's sound.
pub struct Sound {
    scape: Soundscape,
    was: Option<Was>,
    /// A click since the last frame, yet to be heard as one.
    clicked: bool,
}

impl Sound {
    /// The sound of the sounds file at `path`, read from `data`, for
    /// `world`, mixed at `rate` samples a second; none if the game names
    /// none.
    ///
    /// # Errors
    ///
    /// A file that does not load, or that does not fit the world.
    pub fn load(
        path: Option<&str>,
        data: &dyn DataSource,
        world: &World,
        rate: u32,
    ) -> Result<Option<Self>, String> {
        let Some(path) = path else {
            return Ok(None);
        };
        let read = |path: &str| {
            data.read(path)
                .map_err(|error| format!("{path}: {}", error.reason))
        };
        let text = String::from_utf8(read(path)?).map_err(|_| format!("{path}: not UTF-8"))?;
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let within = |file: &str| read(&format!("{folder}/{file}"));
        let bank = Bank::load(&text, &within).map_err(|error| format!("{path}: {error}"))?;
        if let Some(misfit) = bank.misfits(world).first() {
            return Err(format!("{path}: {misfit}"));
        }
        Ok(Some(Self {
            scape: Soundscape::new(rate, bank),
            was: None,
            clicked: false,
        }))
    }

    /// Its mixer, for whatever plays it.
    #[must_use]
    pub fn mixer(&self) -> Arc<Mutex<Mixer>> {
        self.scape.mixer()
    }

    /// Fills `out` with what is heard next, left and right by turns.
    pub fn render(&self, out: &mut [f32]) {
        self.scape.render(out);
    }

    /// Lets what is to be heard next go by unheard.
    pub fn skip(&self) {
        self.scape.skip();
    }

    /// How often each slot was heard, and was too far off.
    #[must_use]
    pub fn counts(&self) -> Vec<(&str, u64, u64)> {
        self.scape.counts()
    }

    /// Hears what the player does, before it is done: what sounds by its
    /// key alone.
    pub fn input(&mut self, input: &Input) {
        let name = match input {
            Input::Click(_) => {
                self.clicked = true;
                return;
            }
            Input::Key(KeyName::F5) => "save",
            Input::Key(KeyName::F9) => "load",
            Input::Key(KeyName::F10) => "replay",
            Input::Key(KeyName::F6 | KeyName::F7) => "reload",
            Input::Key(KeyName::Char(key)) => match key.as_str() {
                "." => "step",
                "[" => "slower",
                "]" => "faster",
                "3" | "6" => "skip",
                "b" => "back",
                _ => return,
            },
            _ => return,
        };
        self.scape.ui(name);
    }

    /// Once a frame, after the player's doings are done: sounds what they
    /// changed, the alerts come and the channel's BAM, and hears `world`
    /// from the middle of what `view` shows.
    pub fn frame(&mut self, controls: &Controls, view: &mut View) -> Told {
        let mixer = self.scape.mixer();
        let mixer = mixer.lock().map(|mut mixer| mixer.louden(view.volume()));
        mixer.unwrap_or_default();
        let report = view.director().and_then(|director| director.shot());
        let now = Was {
            paused: controls.session.paused(),
            on_air: view.on_air(),
            board: view.ui.open().is_some(),
            sheet: view.picked().is_some(),
            follow: view.ui.follow,
            level: view.level(),
            overlays: view.active().len(),
            report: report.map(|shot| shot.age),
        };
        // A report begun since the last frame, with much blood in it.
        let begun = |was: &Was| {
            now.report
                .is_some_and(|age| was.report.is_none_or(|before| age < before))
        };
        let gory = report.is_some_and(|shot| shot.gore >= GORY);
        let turned = |on: bool, yes: &'static str, no: &'static str| if on { yes } else { no };
        let clicked = std::mem::take(&mut self.clicked);
        let mut heard = Vec::new();
        if let Some(was) = self.was.as_ref().filter(|was| **was != now) {
            let changed = [
                (
                    was.paused != now.paused,
                    turned(now.paused, "pause", "resume"),
                ),
                (
                    was.on_air != now.on_air,
                    turned(now.on_air, "channel.on", "channel.off"),
                ),
                (was.board != now.board, turned(now.board, "open", "close")),
                (was.sheet != now.sheet, turned(now.sheet, "pick", "close")),
                (was.follow != now.follow, "follow"),
                (
                    was.level != now.level,
                    turned(now.level > was.level, "level.down", "level.up"),
                ),
                (was.overlays != now.overlays, "overlay"),
                (begun(was) && gory, "gory"),
            ];
            heard.extend(
                changed
                    .iter()
                    .filter(|(changed, _)| *changed)
                    .map(|&(_, name)| name),
            );
        }
        // A click that changed nothing is heard as a click.
        if clicked && heard.is_empty() {
            heard.push("click");
        }
        heard.extend(view.fresh_alerts().into_iter().map(alert));
        for name in heard {
            self.scape.ui(name);
        }
        self.was = Some(now);
        let camera = view.shown();
        let listener = Listener {
            at: camera.center,
            level: view.level(),
            zoom: camera.zoom,
        };
        self.scape.hear(controls.session.world(), listener)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tone_of_alert_has_its_slot() {
        let tones = [
            Tone::Plain,
            Tone::Tense,
            Tone::Sad,
            Tone::Funny,
            Tone::Warm,
            Tone::Grand,
        ];
        let mut slots: Vec<&str> = tones.into_iter().map(alert).collect();
        slots.dedup();
        assert_eq!(slots.len(), 6);
        assert!(slots.iter().all(|slot| slot.starts_with("alert.")));
    }
}
