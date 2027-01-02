//! What keys, the wheel and drags do. Independent of winit, so it is
//! tested without a display; `window` only translates events.

use crate::card::{KEPT, Settings};
use crate::session::{Action, Session};
use crate::view::View;

/// A key, as the controls know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyName {
    /// Quit.
    Escape,
    /// Pause or resume.
    Space,
    /// The engine's pace and load, shown or hidden (D-427).
    F3,
    /// Save; with Shift, save a state texture.
    F5,
    /// Reload plugins.
    F6,
    /// Reload the engine.
    F7,
    /// Load.
    F9,
    /// Replay.
    F10,
    /// Fit the world on screen.
    Home,
    /// Pan left.
    Left,
    /// Pan right.
    Right,
    /// Pan up.
    Up,
    /// Pan down.
    Down,
    /// A typed character.
    Char(String),
}

impl KeyName {
    /// Whether holding the key down repeats it (D-424): what moves the
    /// view, the levels up and down, the zoom and the pan, so that a player
    /// goes far without tapping; nothing a game claims, which counts a key
    /// held as one press.
    #[must_use]
    pub fn repeats(&self) -> bool {
        match self {
            Self::Left | Self::Right | Self::Up | Self::Down => true,
            Self::Char(c) => matches!(c.as_str(), "<" | ">" | "+" | "=" | "-"),
            _ => false,
        }
    }
}

/// One input.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A key press.
    Key(KeyName),
    /// A key release; only games care.
    KeyUp(KeyName),
    /// Wheel lines, up positive, at a pixel.
    Wheel {
        /// Lines scrolled.
        lines: f32,
        /// The cursor.
        at: (f32, f32),
    },
    /// A drag by pixels, from where the cursor was.
    Drag {
        /// How far.
        by: (f32, f32),
        /// Where it was.
        at: (f32, f32),
    },
    /// A click at a pixel, which picks what is there (D-93).
    Click((f32, f32)),
    /// The pointer over a pixel, no button held: a glance at what is
    /// there (D-146).
    Hover((f32, f32)),
    /// The pointer left the screen: it is over nothing (D-628).
    Leave,
}

/// The most a press may move, in pixels, and still be a click.
const CLICK: f32 = 4.0;

/// The mouse's left button and where the cursor is: moving while held
/// drags, and let go where it was pressed, give or take a few pixels, it
/// clicks (D-93).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    at: (f32, f32),
    held: bool,
    travelled: f32,
    /// How much farther than `CLICK` a press may move and still be one.
    loose: f32,
}

impl Pointer {
    /// Where the cursor is.
    #[must_use]
    pub fn at(&self) -> (f32, f32) {
        self.at
    }

    /// Lets a press move `loose` pixels more and still be a click (D-471):
    /// a finger is never as still as a mouse.
    pub fn loosen(&mut self, loose: f32) {
        self.loose = loose;
    }

    /// Whether what is held has moved too far to be a click.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.held && self.travelled >= CLICK + self.loose
    }

    /// The button goes down.
    pub fn press(&mut self) {
        (self.held, self.travelled) = (true, 0.0);
    }

    /// The wheel's button goes down (D-426): a drag pans as with the
    /// first, and letting go is never a click.
    pub fn press_pan(&mut self) {
        (self.held, self.travelled) = (true, f32::MAX);
    }

    /// The cursor moves to `now`: a drag, if the button is held, or
    /// else a hover there (D-146).
    pub fn moved(&mut self, now: (f32, f32)) -> Option<Input> {
        let (at, by) = (self.at, (now.0 - self.at.0, now.1 - self.at.1));
        self.at = now;
        self.travelled += by.0.abs() + by.1.abs();
        Some(if self.held {
            Input::Drag { by, at }
        } else {
            Input::Hover(now)
        })
    }

    /// The button comes up: a click, if it hardly moved since it went
    /// down.
    pub fn release(&mut self) -> Option<Input> {
        let click = self.held && !self.dragging();
        self.held = false;
        click.then_some(Input::Click(self.at))
    }
}

/// The session plus what the controls remember.
pub struct Controls {
    /// The running instance.
    pub session: Session,
    /// The last message, for the title.
    pub message: String,
    /// Whether Shift is held.
    pub shift: bool,
}

const PAN: f32 = 64.0;

impl KeyName {
    /// The name compositions use to claim the key, if it can be claimed.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        Some(match self {
            Self::Space => "Space",
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
            Self::Char(c) => c,
            _ => return None,
        })
    }
}

impl Controls {
    /// Wraps a session.
    #[must_use]
    pub fn new(session: Session) -> Self {
        Self {
            session,
            message: String::new(),
            shift: false,
        }
    }

    /// Has `view`, just made, be as whoever looks at it had set it before (D-625).
    pub fn opened(&self, view: &mut View) {
        let kept = self.session.kept(KEPT);
        view.set(Settings::read(&kept.unwrap_or_default()));
    }

    fn act(&mut self, action: Action) {
        self.message = match self.session.act(action) {
            Ok(message) => message,
            Err(error) => format!("error: {error}"),
        };
    }

    /// Handles one input; returns `false` when the app should quit. Keys
    /// the game claims go to the game instead (D-58).
    pub fn handle(&mut self, input: Input, view: &mut View, screen: (u32, u32)) -> bool {
        let claimed =
            |session: &Session, key: &KeyName| key.name().and_then(|name| session.input_kind(name));
        if let Input::Key(key) = &input
            && let Some(kind) = claimed(&self.session, key)
        {
            self.session.input(kind, true);
            return true;
        }
        // What may be set, while it is open, and the gear that opens it (D-625).
        if view.settle(&input) {
            let kept = view.unkept().map(|text| self.session.keep(KEPT, &text));
            kept.and_then(Result::err)
                .into_iter()
                .for_each(|error| self.message = format!("error: {error}"));
            return true;
        }
        // The channel (D-541): the wheel brings it closer, the world's own
        // keys and a way to a saved moment are as ever, and what else a
        // player does turns it off, the view theirs from where it is.
        if view.on_air() {
            match &input {
                Input::Wheel { lines, .. } => {
                    view.closer(1.2f32.powf(*lines));
                    return true;
                }
                Input::Key(KeyName::Char(c)) if matches!(c.as_str(), "+" | "=" | "-") => {
                    view.closer(if c == "-" { 0.8 } else { 1.25 });
                    return true;
                }
                Input::Key(KeyName::Escape) => {
                    view.off_air();
                    return true;
                }
                Input::Key(KeyName::Char(c))
                    if matches!(c.as_str(), "." | "[" | "]" | "3" | "6") => {}
                Input::Key(KeyName::Char(c)) => {
                    if view.broadcast_key(self.session.world(), c) {
                        return true;
                    }
                    view.off_air();
                }
                Input::Key(
                    KeyName::Home | KeyName::Left | KeyName::Right | KeyName::Up | KeyName::Down,
                )
                | Input::Click(_)
                | Input::Drag { .. } => {
                    view.off_air();
                }
                _ => {}
            }
        }
        // An alert goes where it is of (D-540).
        if let Input::Click(at) = input
            && view.visit_alert(at)
        {
            return true;
        }
        // A panel takes what is over it (D-94).
        if view.offer(&input) {
            return true;
        }
        let size = (screen.0 as f32, screen.1 as f32);
        let center = (size.0 / 2.0, size.1 / 2.0);
        match input {
            Input::Wheel { lines, at } => view.camera.zoom_at(1.2f32.powf(lines), at, size),
            // Following, a drag moves the view off what it follows, and
            // it stays so far off it (D-466); else it pans.
            Input::Drag { by, .. } if view.ui.follow => {
                view.ui.aside.0 -= by.0 / view.camera.zoom;
                view.ui.aside.1 -= by.1 / view.camera.zoom;
            }
            Input::Drag { by, .. } => view.camera.pan(by),
            Input::Click(at) => view.pick(self.session.world(), at, screen),
            Input::Hover(_) | Input::Leave => {}
            Input::KeyUp(key) => {
                if let Some(kind) = claimed(&self.session, &key) {
                    self.session.input(kind, false);
                }
            }
            Input::Key(key) => match key {
                // Escape puts a board, then a sheet, away first, then
                // quits.
                KeyName::Escape if view.ui.close() => {}
                KeyName::Escape => return false,
                KeyName::Space => self.act(Action::TogglePause),
                KeyName::F3 => view.ui.toggle_pacing(),
                KeyName::F5 if self.shift => self.act(Action::SaveTexture),
                KeyName::F5 => self.act(Action::Save),
                KeyName::F6 => self.act(Action::Reload),
                KeyName::F7 => self.act(Action::ReloadEngine),
                KeyName::F9 => self.act(Action::Load),
                KeyName::F10 => self.act(Action::Replay),
                KeyName::Home => view.fit(screen),
                KeyName::Left => view.camera.pan((PAN, 0.0)),
                KeyName::Right => view.camera.pan((-PAN, 0.0)),
                KeyName::Up => view.camera.pan((0.0, PAN)),
                KeyName::Down => view.camera.pan((0.0, -PAN)),
                KeyName::Char(c) => match c.as_str() {
                    "." => self.act(Action::Step),
                    "[" => self.act(Action::Slower),
                    "]" => self.act(Action::Faster),
                    // Half an hour on, or an hour (D-566).
                    "3" => self.act(Action::Skip(30)),
                    "6" => self.act(Action::Skip(60)),
                    "+" | "=" => view.camera.zoom_at(1.25, center, size),
                    "-" => view.camera.zoom_at(0.8, center, size),
                    // A level deeper, or a level up (D-84).
                    ">" => view.change_level(1),
                    "<" => view.change_level(-1),
                    // Back to what was looked at, and following it (D-146).
                    "b" => view.ui.back(),
                    "f" => {
                        view.ui.follow = !view.ui.follow && view.picked().is_some();
                        view.ui.aside = (0.0, 0.0);
                    }
                    // Help, or a board (D-146).
                    key => {
                        if !view.broadcast_key(self.session.world(), key) {
                            view.toggle(key);
                        }
                    }
                },
            },
        }
        true
    }

    /// The window title.
    #[must_use]
    pub fn title(&self) -> String {
        format!("{}   {}", self.session.status(), self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheels_button_held_drags_and_is_never_a_click() {
        // D-426.
        let mut pointer = Pointer::default();
        pointer.press_pan();
        assert!(matches!(
            pointer.moved((3.0, 4.0)),
            Some(Input::Drag { .. })
        ));
        assert!(pointer.release().is_none());
        // A finger's press moves farther and is a click still (D-471).
        pointer.press();
        pointer.moved((10.0, 4.0));
        assert!(pointer.dragging());
        assert!(pointer.release().is_none());
        pointer.loosen(8.0);
        pointer.press();
        pointer.moved((17.0, 4.0));
        assert!(!pointer.dragging());
        assert!(pointer.release().is_some());
        // Without moving at all, still no click.
        pointer.press_pan();
        assert!(pointer.release().is_none());
    }

    #[test]
    fn the_keys_that_move_the_view_repeat_held_down() {
        // D-424.
        for key in [
            KeyName::Left,
            KeyName::Char("<".into()),
            KeyName::Char("-".into()),
        ] {
            assert!(key.repeats(), "{key:?}");
        }
        for key in [KeyName::Space, KeyName::Char("f".into()), KeyName::Escape] {
            assert!(!key.repeats(), "{key:?}");
        }
    }
}
