//! What whoever watches may set (D-625): how bright all is and how much contrast it
//! has, how large what is written over it is, and how loud it will be. A small gear
//! along the top of the channel opens them, on a slab as all the channel's pictures
//! are on, for a mouse and for a finger; and in which language all is written (D-710).

use super::toy::{DIM, EDGE, GOLD, bar, rounded};
use super::{slate, wide};
use crate::controls::Input;
use crate::variety::drawn;
use antwika_gui::{CELL, FONT, Rect, density, larger, touch, unit};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::say;

/// The name what is set is kept under, beside the saves.
pub const KEPT: &str = "settings.txt";

/// One that may be set: what it is called, and the least and the most it may be, in
/// hundredths.
struct Dial {
    name: &'static str,
    least: u32,
    most: u32,
}

const DIALS: [Dial; 5] = [
    Dial {
        name: "Brightness",
        least: 50,
        most: 150,
    },
    Dial {
        name: "Contrast",
        least: 50,
        most: 150,
    },
    Dial {
        name: "UI scale",
        least: 70,
        most: 160,
    },
    Dial {
        name: "Volume",
        least: 0,
        most: 100,
    },
    Dial {
        name: "CRT look",
        least: 0,
        most: 100,
    },
];
/// The one that is on or off, and nothing between (D-679).
const SWITCH: usize = 4;
/// What the language is kept under.
const LANGUAGE: &str = "Language";
/// How far one press sets one, in hundredths.
const STEP: u32 = 10;

const GEAR: &[&str] = &[
    "....kkk....",
    ".kk.kkk.kk.",
    ".kkkkkkkkk.",
    "..kkkkkkk..",
    "kkkk...kkkk",
    "kkkk...kkkk",
    "kkkk...kkkk",
    "..kkkkkkk..",
    ".kkkkkkkkk.",
    ".kk.kkk.kk.",
    "....kkk....",
];

/// What whoever watches has set, each in hundredths: as it is made, all a hundred; and
/// the language chosen, by its code, if one was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings([u32; 5], Option<String>);

impl Default for Settings {
    fn default() -> Self {
        Self([100; 5], None)
    }
}

impl Settings {
    /// Those `text` has, as [`Self::written`] has them, a line each; what it has not,
    /// or is no number, as it is made, and none past its ends.
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for (at, dial) in DIALS.iter().enumerate() {
            let own = |line: &str| line.strip_prefix(dial.name)?.trim().parse().ok();
            let value: Option<u32> = text.lines().find_map(own);
            value.into_iter().for_each(|value| settings.set(at, value));
        }
        let own = |line: &str| Some(line.strip_prefix(LANGUAGE)?.trim().to_string());
        settings.1 = text.lines().find_map(own);
        settings
    }

    /// Them as text, to keep.
    #[must_use]
    pub fn written(&self) -> String {
        let all = DIALS.iter().zip(self.0);
        let all = all.map(|(dial, value)| format!("{} {value}\n", dial.name));
        let language = self.1.iter().map(|code| format!("{LANGUAGE} {code}\n"));
        all.chain(language).collect()
    }

    /// The code of the language that was chosen, if one was (D-710).
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.1.as_deref()
    }

    fn set(&mut self, at: usize, value: u32) {
        self.0[at] = value.clamp(DIALS[at].least, DIALS[at].most);
    }

    /// How bright the picture is and how much contrast it has, one as it is made.
    #[must_use]
    pub fn grade(&self) -> (f32, f32) {
        (self.0[0] as f32 / 100.0, self.0[1] as f32 / 100.0)
    }

    /// How loud all is, of what it may be (D-705).
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.0[3] as f32 / 100.0
    }

    /// How much it is as on a tube of glass: a little, or not at all (D-679).
    #[must_use]
    pub fn tube(&self) -> f32 {
        self.0[SWITCH] as f32 / 100.0
    }

    /// How large what is over the picture is, in hundredths.
    #[must_use]
    pub fn scale(&self) -> u32 {
        self.0[2]
    }
}

/// What a press on a part of it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Gear,
    Close,
    Less(usize),
    More(usize),
    Along(usize),
    Turn(usize),
    /// The language before the one there is, or the one after.
    Tongue(bool),
}

/// The gear, and, open, what may be set.
#[derive(Clone, Debug, Default)]
pub(crate) struct Dials {
    pub settings: Settings,
    open: bool,
    age: f32,
    /// Where each part was last drawn, and the slab, if it was.
    parts: Vec<(Rect, Press)>,
    slab: Option<Rect>,
    /// Whether any was set since it was last kept.
    changed: bool,
    /// The languages there are to choose from, each its code and its name, and which is
    /// spoken.
    pub tongues: Vec<(String, String)>,
    pub spoken: usize,
}

impl Dials {
    /// Takes `input`, if it is for it: open, whatever is pressed beside it closes it.
    pub(crate) fn take(&mut self, input: &Input) -> bool {
        let on = |at: (f32, f32)| self.slab.is_some_and(|slab| slab.contains(at));
        let part = |at: (f32, f32)| self.parts.iter().find(|(rect, _)| rect.contains(at));
        match *input {
            Input::Click(at) => {
                let Some(&(rect, press)) = part(at) else {
                    let was = self.open;
                    self.open = on(at);
                    return was;
                };
                match press {
                    Press::Gear => (self.open, self.age) = (!self.open, 0.0),
                    Press::Close => self.open = false,
                    Press::Less(nth) => self.by(nth, false),
                    Press::More(nth) => self.by(nth, true),
                    Press::Along(nth) => self.along(nth, rect, at.0),
                    Press::Turn(nth) => self.put(nth, 100 - self.settings.0[nth]),
                    Press::Tongue(next) => {
                        let many = self.tongues.len();
                        self.spoken = (self.spoken + if next { 1 } else { many - 1 }) % many;
                        self.settings.1 = Some(self.tongues[self.spoken].0.clone());
                        self.changed = true;
                    }
                }
                true
            }
            // A press on the gear, too: a browser tells of each as of a drag nowhere, and
            // no hand is quite still; a drag would turn the channel off.
            Input::Drag { by, at } if self.covers(at) => {
                if let Some(&(rect, Press::Along(nth))) = part(at) {
                    self.along(nth, rect, at.0 + by.0);
                }
                true
            }
            Input::Wheel { at, .. } => on(at),
            Input::Key(crate::controls::KeyName::Escape) => std::mem::take(&mut self.open),
            _ => false,
        }
    }

    /// Whether the pixel `at` is over any of it: nothing under it is pointed at.
    pub(crate) fn covers(&self, at: (f32, f32)) -> bool {
        self.slab.is_some_and(|slab| slab.contains(at))
            || self.parts.iter().any(|(rect, _)| rect.contains(at))
    }

    /// Where the gear is pressed, if there is one to see.
    pub(crate) fn gear(&self) -> Option<Rect> {
        let gear = self.parts.iter().find(|it| it.1 == Press::Gear);
        gear.map(|it| it.0)
    }

    /// What is set, to keep, if any of it was since it was last asked.
    pub(crate) fn unkept(&mut self) -> Option<String> {
        let changed = std::mem::take(&mut self.changed);
        changed.then(|| self.settings.written())
    }

    /// There is none of it to see, or to press.
    pub(crate) fn hide(&mut self) {
        self.parts.clear();
        self.slab = None;
    }

    /// Closed, as it is when the channel comes on.
    pub(crate) fn close(&mut self) {
        self.open = false;
        self.hide();
    }

    fn put(&mut self, nth: usize, value: u32) {
        let was = self.settings.clone();
        self.settings.set(nth, value);
        self.changed |= was != self.settings;
    }

    fn by(&mut self, nth: usize, more: bool) {
        let had = self.settings.0[nth];
        let to = if more {
            had + STEP
        } else {
            had.saturating_sub(STEP)
        };
        self.put(nth, to);
    }

    /// Sets one to what is under `x` along its bar.
    fn along(&mut self, nth: usize, rect: Rect, x: f32) {
        let Dial { least, most, .. } = DIALS[nth];
        let share = ((x - rect.x) / rect.w).clamp(0.0, 1.0);
        let steps = (share * (most - least) as f32 / STEP as f32).round() as u32;
        self.put(nth, least + steps * STEP);
    }

    /// Draws the gear at `gear` on a screen of `size` pixels, and, open, what may be
    /// set, `passed` seconds on.
    pub(crate) fn draw(
        &mut self,
        overlay: &mut Overlay,
        gear: Rect,
        size: (f32, f32),
        passed: f32,
    ) {
        self.hide();
        let dot = gear.w / GEAR.len() as f32;
        let middle = (gear.x + gear.w / 2.0, gear.y + gear.h / 2.0);
        let ink = if self.open {
            [250, 215, 120]
        } else {
            [176, 176, 192]
        };
        drawn(overlay, GEAR, middle, (dot, 1.0), |it| {
            (it == 'k').then_some(ink)
        });
        // Pressed a little beside it, too; and as large as a finger asks for.
        let finger = if touch() { 20.0 * density() } else { 0.0 };
        let half = (gear.w / 2.0 + 3.0 * dot).max(finger);
        let pressed = Rect {
            x: middle.0 - half,
            y: middle.1 - half,
            w: half * 2.0,
            h: half * 2.0,
        };
        if self.open {
            self.age += passed;
            self.opened(overlay, size);
        }
        self.parts.push((pressed, Press::Gear));
    }

    /// What may be set, on its slab: as large as ever, however large all else is, so
    /// that what is pressed stays where it is.
    fn opened(&mut self, overlay: &mut Overlay, size: (f32, f32)) {
        let k = unit(size) / larger() * FONT;
        // Larger to a finger than to a mouse.
        let (w, high) = if touch() {
            (230.0, 28.0)
        } else {
            (164.0, 12.0)
        };
        let (w, high) = ((w * k).min(size.0 - 20.0 * k), high * k);
        let row = high + 14.0 * k;
        let several = self.tongues.len() > 1;
        // Under the bar along the top, and what is told under that on a tall screen,
        // be they as large as can be.
        let bars = if size.1 > size.0 { 2.0 } else { 1.0 };
        let area = Rect {
            x: size.0 - w - 10.0 * k,
            y: (18.0 * bars * 1.6 + 6.0) * k,
            w,
            h: row * (DIALS.len() + usize::from(several)) as f32 + 27.0 * k,
        };
        let inside = slate(
            overlay,
            &say("Settings"),
            area,
            k,
            self.age,
            [120, 190, 200],
        );
        self.slab = Some(area);
        let shut = Rect {
            x: area.x + area.w - 15.0 * k,
            y: area.y,
            w: 19.0 * k,
            h: 18.0 * k,
        };
        overlay.text(
            (shut.x + 4.0 * k, area.y + 4.5 * k),
            1.2 * k,
            [255, 228, 168, 255],
            "x",
        );
        self.parts.push((shut, Press::Close));
        for (nth, dial) in DIALS.iter().enumerate() {
            let y = inside.y + nth as f32 * row;
            let value = self.settings.0[nth];
            if nth == SWITCH {
                let along = Rect {
                    x: inside.x,
                    y,
                    w: inside.w,
                    h: row - 4.0 * k,
                };
                turned(overlay, &say(dial.name), along, (high, k), value > 0);
                self.parts.push((along, Press::Turn(nth)));
                continue;
            }
            let (ink, told) = ([238, 232, 216, 255], format!("{value}%"));
            overlay.text((inside.x, y), k, ink, &say(dial.name));
            let right = inside.x + inside.w - wide(&told, k);
            overlay.text((right, y), k, ink, &told);
            let y = y + 10.0 * k;
            let side = high;
            let ends = [
                (inside.x, "-", Press::Less(nth)),
                (inside.x + inside.w - side, "+", Press::More(nth)),
            ];
            for (x, sign, press) in ends {
                rounded(overlay, (x, y), (side, high), 1.5 * k, EDGE);
                let within = (x + k, y + k);
                let inner = (side - 2.0 * k, high - 2.0 * k);
                rounded(overlay, within, inner, k, [74, 64, 90, 255]);
                let at = (
                    x + (side - CELL.0 * 1.2 * k) / 2.0,
                    y + (high - 7.0 * 1.2 * k) / 2.0,
                );
                overlay.text(at, 1.2 * k, ink, sign);
                let rect = Rect {
                    x,
                    y,
                    w: side,
                    h: high,
                };
                self.parts.push((rect, press));
            }
            let along = Rect {
                x: inside.x + side + 3.0 * k,
                y,
                w: inside.w - side * 2.0 - 6.0 * k,
                h: high,
            };
            let share = (value - dial.least) as f32 / (dial.most - dial.least) as f32;
            rounded(overlay, (along.x, y), (along.w, high), 2.0 * k, EDGE);
            let (at, room) = ((along.x + k, y + k), along.w - 2.0 * k);
            rounded(overlay, at, (room, high - 2.0 * k), 1.5 * k, DIM);
            bar(
                overlay,
                at,
                (room * share, high - 2.0 * k),
                GOLD,
                (k, self.age),
            );
            self.parts.push((along, Press::Along(nth)));
        }
        let along = Rect {
            x: inside.x,
            y: inside.y + DIALS.len() as f32 * row,
            w: inside.w,
            h: row - 4.0 * k,
        };
        let spoken = self.tongues.get(self.spoken).filter(|_| several);
        let parts = spoken.map(|(_, name)| tongue(overlay, name, along, (high, k)));
        self.parts.extend(parts.into_iter().flatten());
    }
}

/// Which language is spoken, by its name in itself, along `area`, between a way to the
/// one before and one to the next: those ways.
fn tongue(
    overlay: &mut Overlay,
    name: &str,
    area: Rect,
    (high, k): (f32, f32),
) -> [(Rect, Press); 2] {
    let middle = area.y + area.h / 2.0;
    let ink = [238, 232, 216, 255];
    overlay.text((area.x, middle - 4.0 * k), k, ink, &say(LANGUAGE));
    let next = area.x + area.w - high;
    let left = next - wide(name, k) - 5.0 * k;
    overlay.text((left, middle - 4.0 * k), k, GOLD, name);
    let back = left - high - 5.0 * k;
    [(back, "<", false), (next, ">", true)].map(|(x, sign, on)| {
        let rect = Rect {
            x,
            y: middle - high / 2.0,
            w: high,
            h: high,
        };
        rounded(overlay, (rect.x, rect.y), (high, high), 1.5 * k, EDGE);
        let inner = (high - 2.0 * k, high - 2.0 * k);
        let within = (rect.x + k, rect.y + k);
        rounded(overlay, within, inner, k, [74, 64, 90, 255]);
        let at = (x + (high - CELL.0 * 1.2 * k) / 2.0, middle - 3.5 * 1.2 * k);
        overlay.text(at, 1.2 * k, ink, sign);
        (rect, Press::Tongue(on))
    })
}

/// One that is on or off, called `name`, along `area`: a knob in a groove, at the one
/// end or the other.
fn turned(overlay: &mut Overlay, name: &str, area: Rect, (high, k): (f32, f32), on: bool) {
    let middle = area.y + area.h / 2.0;
    let ink = [238, 232, 216, 255];
    overlay.text((area.x, middle - 4.0 * k), k, ink, name);
    let (w, h) = (high * 2.2, high);
    let (x, y) = (area.x + area.w - w, middle - h / 2.0);
    let told = if on { say("on") } else { say("off") };
    let left = x - wide(&told, k) - 5.0 * k;
    overlay.text((left, middle - 4.0 * k), k, ink, &told);
    rounded(overlay, (x, y), (w, h), 2.0 * k, EDGE);
    let groove = if on { [132, 104, 56, 255] } else { DIM };
    let within = (w - 2.0 * k, h - 2.0 * k);
    rounded(overlay, (x + k, y + k), within, 1.5 * k, groove);
    let knob = if on { x + w - h } else { x };
    let ink = if on { GOLD } else { [128, 120, 140, 255] };
    let side = h - 4.0 * k;
    let corner = (knob + 2.0 * k, y + 2.0 * k);
    rounded(overlay, corner, (side, side), k, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::KeyName;

    const SIZE: (f32, f32) = (1280.0, 720.0);

    fn shown(dials: &mut Dials) -> String {
        let mut overlay = Overlay::default();
        let gear = Rect {
            x: 900.0,
            y: 4.0,
            w: 22.0,
            h: 22.0,
        };
        dials.draw(&mut overlay, gear, SIZE, 1.0);
        overlay.quads().iter().filter_map(|it| it.glyph).collect()
    }

    fn middle(dials: &Dials, press: Press) -> (f32, f32) {
        let part = dials.parts.iter().find(|it| it.1 == press).unwrap().0;
        (part.x + part.w / 2.0, part.y + part.h / 2.0)
    }

    #[test]
    fn the_gear_opens_what_may_be_set_and_what_is_beside_it_closes_it() {
        // D-625.
        let mut dials = Dials::default();
        assert_eq!(shown(&mut dials), "");
        assert!(!dials.take(&Input::Click((5.0, 600.0))), "none of its own");
        let gear = middle(&dials, Press::Gear);
        assert!(dials.covers(gear) && !dials.covers((5.0, 600.0)));
        // A press that is hardly a drag is not the view's.
        let drag = |at| Input::Drag { by: (0.0, 0.0), at };
        assert!(dials.take(&drag(gear)) && !dials.take(&drag((5.0, 600.0))));
        for shut in [
            Input::Click((5.0, 600.0)),
            Input::Click(gear),
            Input::Key(KeyName::Escape),
        ] {
            assert!(dials.take(&Input::Click(gear)));
            let told = shown(&mut dials);
            assert!(told.contains("Brightness100%") && told.contains("Volume100%"));
            assert!(dials.take(&shut), "{shut:?}");
            assert_eq!(shown(&mut dials), "");
        }
        assert!(!dials.take(&Input::Key(KeyName::Escape)));
        dials.take(&Input::Click(gear));
        shown(&mut dials);
        let close = middle(&dials, Press::Close);
        assert!(dials.take(&Input::Click(close)) && shown(&mut dials).is_empty());
        // Nothing was set.
        assert_eq!(dials.unkept(), None);
    }

    #[test]
    fn each_is_set_step_by_step_or_along_its_bar_and_no_farther_than_it_goes() {
        let mut dials = Dials::default();
        shown(&mut dials);
        dials.take(&Input::Click(middle(&dials, Press::Gear)));
        shown(&mut dials);
        let click = |dials: &mut Dials, press: Press| {
            let at = middle(dials, press);
            assert!(dials.take(&Input::Click(at)));
        };
        click(&mut dials, Press::More(0));
        click(&mut dials, Press::Less(1));
        assert_eq!(dials.settings.grade(), (1.1, 0.9));
        click(&mut dials, Press::More(3));
        assert_eq!(dials.settings.0[3], 100, "as loud as it goes");
        // In the middle of its bar, and, dragged, to its end.
        click(&mut dials, Press::Along(2));
        assert_eq!(dials.settings.scale(), 120);
        let at = middle(&dials, Press::Along(2));
        let drag = |by: f32, at| Input::Drag { by: (by, 0.0), at };
        assert!(dials.take(&drag(900.0, at)));
        assert_eq!(dials.settings.scale(), 160);
        // A drag elsewhere on the slab moves nothing, and is not the view's; one
        // beside it is, and so is the wheel.
        let slab = dials.slab.unwrap();
        let edge = (slab.x + 2.0, slab.y + slab.h - 2.0);
        let wheel = |at| Input::Wheel { lines: 1.0, at };
        assert!(dials.take(&drag(9.0, edge)) && dials.take(&wheel(edge)));
        assert!(!dials.take(&drag(9.0, (5.0, 600.0))) && !dials.take(&wheel((5.0, 600.0))));
        assert!(dials.take(&Input::Click(edge)) && dials.open);
        // Kept once, and read again as it was.
        let text = dials.unkept().unwrap();
        assert_eq!(dials.unkept(), None);
        assert_eq!(Settings::read(&text), dials.settings);
        let odd = Settings::read("Brightness 9000\nVolume x\nsomething 3\nUI scale 10\n");
        assert_eq!((odd.0, odd.1), ([150, 100, 70, 100, 100], None));
        // On or off, and on till it is turned (D-679).
        assert_eq!(dials.settings.tube(), 1.0);
        click(&mut dials, Press::Turn(4));
        assert_eq!(dials.settings.tube(), 0.0);
        assert!(shown(&mut dials).contains("CRTlookoff"));
        click(&mut dials, Press::Turn(4));
        assert!(dials.settings.tube() > 0.0 && shown(&mut dials).contains("CRTlookon"));
        dials.close();
        assert!(!dials.covers(edge));
    }

    #[test]
    fn the_language_is_one_of_those_there_are_and_kept_once_chosen() {
        // D-710.
        let own = |code: &str, name: &str| (code.to_string(), name.to_string());
        let mut dials = Dials::default();
        shown(&mut dials);
        dials.take(&Input::Click(middle(&dials, Press::Gear)));
        assert!(
            !shown(&mut dials).contains("Language"),
            "none to choose from"
        );
        dials.tongues = vec![own("en", "English"), own("ko", "한국어")];
        assert!(
            shown(&mut dials).contains("Language<>English")
                || shown(&mut dials).contains("LanguageEnglish")
        );
        for (next, code) in [(true, "ko"), (true, "en"), (false, "ko")] {
            let at = middle(&dials, Press::Tongue(next));
            assert!(dials.take(&Input::Click(at)));
            shown(&mut dials);
            assert_eq!(dials.settings.language(), Some(code));
        }
        assert!(shown(&mut dials).contains("한국어"));
        let kept = dials.unkept().unwrap();
        assert!(kept.ends_with("Language ko\n"));
        assert_eq!(Settings::read(&kept), dials.settings);
    }
}
