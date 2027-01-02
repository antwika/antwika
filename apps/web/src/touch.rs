//! Fingers on a phone's screen as the mouse's inputs: one finger drags
//! and taps, two pinch to zoom. The buttons a phone plays with are named
//! here too (D-471): the keys the game claims, and the app's own, a row
//! at the foot of the page and the rest in a menu.

use antwika_render_wgpu::appearance::Inspect;
use antwika_render_wgpu::tongue::say;
use antwika_shell::{Input, Pointer};

/// How far a finger may slip, in points, and still tap (D-471).
const SLIP: f32 = 8.0;

/// The fingers down, by their ids.
#[derive(Default)]
pub struct Touches {
    down: Vec<(u64, (f32, f32))>,
    pointer: Pointer,
    /// Two fingers were down since the last was lifted: no tap then.
    pinched: bool,
}

fn spread(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn middle(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1))
}

/// Wheel lines for a zoom by `factor`: the controls zoom by 1.2 a line.
fn lines(factor: f32) -> f32 {
    factor.ln() / 1.2f32.ln()
}

impl Touches {
    /// A finger goes down at `at`.
    pub fn start(&mut self, id: u64, at: (f32, f32)) -> Option<Input> {
        self.down.retain(|(other, _)| *other != id);
        self.down.push((id, at));
        match self.down.len() {
            1 => {
                self.pinched = false;
                self.grab(at);
            }
            // A second finger: the drag is over, and the pinch begins.
            _ => self.pinched = true,
        }
        None
    }

    /// A finger moves to `at`.
    pub fn moved(&mut self, id: u64, at: (f32, f32)) -> Option<Input> {
        let index = self.down.iter().position(|(other, _)| *other == id)?;
        let was = self.down[index].1;
        self.down[index].1 = at;
        match self.down.as_slice() {
            // No drag till it has gone too far to be a tap: a finger
            // pressing a dwarf would nudge the view.
            [_] => {
                let drag = self.pointer.moved(at);
                drag.filter(|_| self.pointer.dragging())
            }
            [(_, a), (_, b), ..] if index < 2 => {
                let (a0, b0) = if index == 0 { (was, *b) } else { (*a, was) };
                let (before, after) = (spread(a0, b0), spread(*a, *b));
                (before > 1.0 && after > 1.0).then(|| Input::Wheel {
                    lines: lines(after / before),
                    at: middle(*a, *b),
                })
            }
            _ => None,
        }
    }

    /// A finger is lifted, or the browser takes it back.
    pub fn end(&mut self, id: u64, cancelled: bool) -> Option<Input> {
        self.down.retain(|(other, _)| *other != id);
        match self.down.as_slice() {
            [] => {
                let tap = self.pointer.release();
                (!self.pinched && !cancelled).then_some(tap).flatten()
            }
            // Back to one finger after a pinch: it drags from where it is.
            [(_, at)] => {
                let at = *at;
                self.grab(at);
                None
            }
            _ => None,
        }
    }

    /// The pointer held at `at`, without a drag from where it was.
    fn grab(&mut self, at: (f32, f32)) {
        self.pointer.release();
        self.pointer.moved(at);
        self.pointer.loosen(SLIP * antwika_gui::density());
        // What is left of a pinch only drags.
        if self.pinched {
            self.pointer.press_pan();
        } else {
            self.pointer.press();
        }
    }
}

/// A button for a finger: the key it is as good as, what it says, and
/// where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    /// `play`, the game's own keys, over the row; `row`, always in the
    /// row at the foot; `idle` and `looking`, in the row while nothing is
    /// looked at, or something is; else the menu's part it is in.
    pub place: String,
    /// The key.
    pub key: String,
    /// What it says: a sign, a bar, and a word; or a word alone.
    pub label: String,
}

/// `label` in the language that is spoken, but for its sign (D-710).
fn said(label: &str) -> String {
    match label.split_once('|') {
        Some((sign, word)) => format!("{sign}|{}", say(word)),
        None => say(label),
    }
}

/// The app's own keys, each where its button is and what it says.
const APP_KEYS: [(&str, &str, &str); 19] = [
    ("row", "Space", "\u{2759}\u{2759}|pause"),
    ("row", "<", "\u{25b2}|up"),
    ("row", ">", "\u{25bc}|down"),
    ("idle", "[", "\u{ab}|slower"),
    ("idle", "]", "\u{bb}|faster"),
    ("looking", "b", "\u{2190}|back"),
    ("looking", "f", "\u{25ce}|follow"),
    ("looking", "Escape", "\u{2715}|close"),
    ("Time", "[", "slower"),
    ("Time", "]", "faster"),
    ("Time", ".", "one tick"),
    ("Time", "3", "skip 30 min"),
    ("Time", "6", "skip 1 hour"),
    ("View", "+", "zoom in"),
    ("View", "-", "zoom out"),
    ("View", "Home", "whole map"),
    ("Colony", "F5", "save"),
    ("Colony", "F9", "load"),
    ("Colony", "F10", "replay"),
];

/// Every button of a game that claims `inputs` and is looked at as
/// `inspect` says: the arrows, if it claims them, and a button for each
/// other kind it claims; the app's keys it leaves alone; and in the menu
/// each board, map and graph there is, so that all a keyboard opens a
/// finger does too (D-471).
#[must_use]
pub fn buttons(inputs: &[(String, u32)], inspect: Option<&Inspect>) -> Vec<Button> {
    let button = |place: &str, key: &str, label: &str| Button {
        place: place.to_string(),
        key: key.to_string(),
        label: label.to_string(),
    };
    let kind = |key: &str| {
        inputs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, kind)| *kind)
    };
    let mut kinds = Vec::new();
    let mut found = Vec::new();
    let arrows = [
        ("ArrowUp", "\u{25b2}"),
        ("ArrowLeft", "\u{25c0}"),
        ("ArrowDown", "\u{25bc}"),
        ("ArrowRight", "\u{25b6}"),
    ];
    for (key, label) in arrows {
        if let Some(k) = kind(key) {
            kinds.push(k);
            found.push(button("play", key, label));
        }
    }
    let mut rest: Vec<&(String, u32)> = inputs.iter().collect();
    rest.sort_by_key(|(name, kind)| (*kind, name.clone()));
    for (name, k) in rest {
        if !kinds.contains(k) {
            kinds.push(*k);
            found.push(button("play", name, name));
        }
    }
    let mut own: Vec<Button> = Vec::new();
    if let Some(inspect) = inspect {
        let boards = inspect.boards.iter();
        own.extend(boards.map(|board| button(&say("Boards"), &board.key, &board.title)));
        let heats = inspect.heats.iter();
        own.extend(heats.map(|heat| button(&say("Maps"), &heat.key, &heat.title)));
        // The channel, always at hand while nothing is looked at, and the
        // way to the latest alert (D-540, D-541).
        own.extend(inspect.broadcast.iter().flat_map(|cast| {
            [
                button("idle", &cast.key, &said("\u{25b6}|watch")),
                button(&say("View"), &cast.alerts, &say("the latest alert")),
            ]
        }));
        let graphs = Some(&inspect.graphs).filter(|key| !key.is_empty());
        own.extend(graphs.map(|key| button(&say("Graphs"), key, &say("the colony"))));
    }
    own.push(button(&say("Graphs"), "F3", &say("the engine")));
    own.extend(APP_KEYS.map(|(place, key, label)| button(&say(place), key, &said(label))));
    own.push(button(&say("Colony"), "h", &say("help")));
    found.extend(own.into_iter().filter(|own| kind(&own.key).is_none()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_finger_drags_and_taps() {
        let mut touches = Touches::default();
        assert!(touches.start(1, (10.0, 10.0)).is_none());
        assert!(
            touches
                .end(1, false)
                .is_some_and(|input| matches!(input, Input::Click(_)))
        );
        touches.start(1, (10.0, 10.0));
        let drag = touches.moved(1, (40.0, 10.0));
        assert!(matches!(
            drag,
            Some(Input::Drag {
                by: (30.0, 0.0),
                ..
            })
        ));
        // Dragged too far for a tap.
        assert!(touches.end(1, false).is_none());
    }

    #[test]
    fn two_fingers_pinch_and_do_not_tap() {
        let mut touches = Touches::default();
        touches.start(1, (0.0, 0.0));
        touches.start(2, (100.0, 0.0));
        // Spread from 100 to 120 pixels: a zoom by 1.2, about the middle.
        let pinch = touches.moved(2, (120.0, 0.0));
        assert!(matches!(
            pinch,
            Some(Input::Wheel { lines, at: (60.0, 0.0) }) if (1.2f32.powf(lines) - 1.2).abs() < 1e-4
        ));
        assert!(touches.end(2, false).is_none());
        // The finger left drags again, from where it is.
        assert!(matches!(
            touches.moved(1, (5.0, 0.0)),
            Some(Input::Drag { by: (5.0, 0.0), .. })
        ));
        assert!(touches.end(1, false).is_none());
    }

    #[test]
    fn a_third_finger_and_strangers_are_let_be() {
        let mut touches = Touches::default();
        assert!(touches.moved(9, (0.0, 0.0)).is_none());
        touches.start(1, (0.0, 0.0));
        touches.start(2, (100.0, 0.0));
        touches.start(3, (50.0, 50.0));
        assert!(touches.moved(3, (60.0, 60.0)).is_none());
        assert!(touches.end(3, false).is_none());
        assert!(touches.end(2, false).is_none());
        assert!(touches.end(1, false).is_none());
    }

    #[test]
    fn a_cancelled_touch_does_not_tap() {
        let mut touches = Touches::default();
        touches.start(1, (0.0, 0.0));
        assert!(touches.end(1, true).is_none());
    }

    #[test]
    fn a_finger_that_slips_a_little_taps_and_moves_nothing() {
        // D-471.
        let mut touches = Touches::default();
        touches.start(1, (10.0, 10.0));
        assert!(touches.moved(1, (15.0, 12.0)).is_none());
        assert!(matches!(touches.end(1, false), Some(Input::Click(_))));
        // Farther, it drags.
        touches.start(1, (10.0, 10.0));
        assert!(touches.moved(1, (15.0, 12.0)).is_none());
        assert!(touches.moved(1, (25.0, 12.0)).is_some());
        assert!(touches.end(1, false).is_none());
    }

    #[test]
    fn the_keys_a_game_claims_have_buttons_and_the_apps_have_not() {
        let inputs = |pairs: &[(&str, u32)]| -> Vec<(String, u32)> {
            pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
        };
        let play = |found: &[Button]| -> Vec<String> {
            found
                .iter()
                .filter(|button| button.place == "play")
                .map(|button| button.key.clone())
                .collect()
        };
        // Snake: the arrows; W, A, S and D are the same kinds.
        let snake = buttons(
            &inputs(&[
                ("ArrowLeft", 0),
                ("ArrowRight", 1),
                ("ArrowUp", 2),
                ("ArrowDown", 3),
                ("a", 0),
                ("d", 1),
                ("w", 2),
                ("s", 3),
            ]),
            None,
        );
        assert_eq!(
            play(&snake),
            ["ArrowUp", "ArrowLeft", "ArrowDown", "ArrowRight"]
        );
        // Idle claims Space, so there is no pause.
        let idle = buttons(&inputs(&[("1", 0), ("2", 1), ("Space", 6)]), None);
        assert_eq!(play(&idle), ["1", "2", "Space"]);
        assert_eq!(idle.iter().filter(|b| b.key == "Space").count(), 1);
    }

    #[test]
    fn every_board_map_and_graph_of_the_colony_has_a_button() {
        // D-471: before, a phone opened none of them.
        let session = crate::seeded(None).unwrap();
        let path = session.manifest().appearance.clone();
        let assets = antwika_shell::load_assets(path.as_deref(), &crate::data()).unwrap();
        let inspect = assets.appearance.inspect.as_ref().unwrap();
        let found = buttons(&session.manifest().inputs, Some(inspect));
        let has = |key: &str| found.iter().any(|button| button.key == key);
        assert!(inspect.boards.iter().all(|board| has(&board.key)));
        assert!(inspect.heats.iter().all(|heat| has(&heat.key)));
        assert!(has(&inspect.graphs) && has("h") && has("Space") && has("F5"));
        assert!(found.iter().all(|button| button.place != "play"));
        // No more than seven at once in the row, the menu's with them.
        let row = |place: &str| found.iter().filter(|b| b.place == place).count();
        assert_eq!((row("row"), row("idle"), row("looking")), (3, 3, 3));
    }
}
