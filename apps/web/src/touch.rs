//! Fingers on a phone's screen as the mouse's inputs: one finger drags
//! and taps, two pinch to zoom. The pad of buttons a phone plays with
//! is named here too: the keys the game claims, and the app's own.

use antwika_shell::{Input, Pointer};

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
            [_] => self.pointer.moved(at),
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
        self.pointer.press();
    }
}

/// The app's own keys a phone gets buttons for, with their labels,
/// unless the game claims them: zoom (a pinch does too), a level up or
/// deeper, follow what is picked, back to what was, close what is open
/// or picked, pause, help and fit.
pub const APP_KEYS: [(&str, &str); 10] = [
    ("+", "zoom +"),
    ("-", "zoom −"),
    ("<", "level ↑"),
    (">", "level ↓"),
    ("f", "follow"),
    ("b", "back"),
    ("Escape", "close"),
    ("Space", "pause"),
    ("h", "help"),
    ("Home", "fit"),
];

/// The pad for a game that claims `inputs`: the arrows, if it claims
/// them, then a button for each other kind, then the app's keys it
/// leaves alone, each as (key, label).
#[must_use]
pub fn pad(inputs: &[(String, u32)]) -> Vec<(String, String)> {
    let kind = |key: &str| {
        inputs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, kind)| *kind)
    };
    let mut kinds = Vec::new();
    let mut keys = Vec::new();
    let arrows = [
        ("ArrowUp", "▲"),
        ("ArrowLeft", "◀"),
        ("ArrowDown", "▼"),
        ("ArrowRight", "▶"),
    ];
    for (key, label) in arrows {
        if let Some(k) = kind(key) {
            kinds.push(k);
            keys.push((key.to_string(), label.to_string()));
        }
    }
    let mut rest: Vec<&(String, u32)> = inputs.iter().collect();
    rest.sort_by_key(|(name, kind)| (*kind, name.clone()));
    for (name, k) in rest {
        if !kinds.contains(k) {
            kinds.push(*k);
            keys.push((name.clone(), name.clone()));
        }
    }
    for (key, label) in APP_KEYS {
        if kind(key).is_none() {
            keys.push((key.to_string(), label.to_string()));
        }
    }
    keys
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
    fn pads_the_keys_a_game_claims() {
        let inputs = |pairs: &[(&str, u32)]| -> Vec<(String, u32)> {
            pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
        };
        let keys = |pad: Vec<(String, String)>| -> Vec<String> {
            pad.into_iter().map(|(key, _)| key).collect()
        };
        // Snake: the arrows; W, A, S and D are the same kinds.
        let snake = inputs(&[
            ("ArrowLeft", 0),
            ("ArrowRight", 1),
            ("ArrowUp", 2),
            ("ArrowDown", 3),
            ("a", 0),
            ("d", 1),
            ("w", 2),
            ("s", 3),
        ]);
        assert_eq!(
            keys(pad(&snake)),
            [
                "ArrowUp",
                "ArrowLeft",
                "ArrowDown",
                "ArrowRight",
                "+",
                "-",
                "<",
                ">",
                "f",
                "b",
                "Escape",
                "Space",
                "h",
                "Home"
            ]
        );
        // Pong: the second paddle's W and S are kinds of their own.
        let pong = inputs(&[
            ("ArrowLeft", 0),
            ("ArrowRight", 1),
            ("ArrowUp", 2),
            ("ArrowDown", 3),
            ("w", 4),
            ("s", 5),
        ]);
        assert_eq!(keys(pad(&pong))[4..6], ["w", "s"]);
        // Idle claims Space, so no pause button.
        let idle = inputs(&[("1", 0), ("2", 1), ("Space", 6)]);
        assert_eq!(
            keys(pad(&idle)),
            [
                "1", "2", "Space", "+", "-", "<", ">", "f", "b", "Escape", "h", "Home"
            ]
        );
        // The colony claims nothing.
        assert_eq!(
            keys(pad(&[])),
            ["+", "-", "<", ">", "f", "b", "Escape", "Space", "h", "Home"]
        );
    }
}
