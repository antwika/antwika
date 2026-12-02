//! What keys, the wheel and drags do. Independent of winit, so it is
//! tested without a display; `window` only translates events.

use crate::session::{Action, Session};
use crate::view::View;

/// A key, as the controls know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyName {
    /// Quit.
    Escape,
    /// Pause or resume.
    Space,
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
    /// A drag by pixels.
    Drag((f32, f32)),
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
        let size = (screen.0 as f32, screen.1 as f32);
        let center = (size.0 / 2.0, size.1 / 2.0);
        let camera = &mut view.camera;
        match input {
            Input::Wheel { lines, at } => camera.zoom_at(1.2f32.powf(lines), at, size),
            Input::Drag(delta) => camera.pan(delta),
            Input::KeyUp(key) => {
                if let Some(kind) = claimed(&self.session, &key) {
                    self.session.input(kind, false);
                }
            }
            Input::Key(key) => match key {
                KeyName::Escape => return false,
                KeyName::Space => self.act(Action::TogglePause),
                KeyName::F5 if self.shift => self.act(Action::SaveTexture),
                KeyName::F5 => self.act(Action::Save),
                KeyName::F6 => self.act(Action::Reload),
                KeyName::F7 => self.act(Action::ReloadEngine),
                KeyName::F9 => self.act(Action::Load),
                KeyName::F10 => self.act(Action::Replay),
                KeyName::Home => view.fit(screen),
                KeyName::Left => camera.pan((PAN, 0.0)),
                KeyName::Right => camera.pan((-PAN, 0.0)),
                KeyName::Up => camera.pan((0.0, PAN)),
                KeyName::Down => camera.pan((0.0, -PAN)),
                KeyName::Char(c) => match c.as_str() {
                    "." => self.act(Action::Step),
                    "[" => self.act(Action::Slower),
                    "]" => self.act(Action::Faster),
                    "+" | "=" => camera.zoom_at(1.25, center, size),
                    "-" => camera.zoom_at(0.8, center, size),
                    // A level deeper, or a level up (D-84).
                    ">" => view.change_level(1),
                    "<" => view.change_level(-1),
                    _ => {}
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
