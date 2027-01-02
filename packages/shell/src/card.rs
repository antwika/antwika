//! The pictures the channel shows beside what it says (D-545): something over
//! time, bars, a family, who feels what for whom, a court's list, and one
//! person's own. Each draws itself as it is looked at, a part after another.

mod dials;
mod goods;
mod lens;
mod toy;
mod works;

pub(crate) use dials::Dials;
pub use dials::{KEPT, Settings};
pub use goods::{Bag, Shelf, Step};
pub(crate) use works::searched;
pub use works::{Mind, Search};

use antwika_gui::{CELL, Rect, cut};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::{fill, say};

/// A picture, and what is in it. Whoever is in one is named by its slot, for
/// its face.
#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    /// Something counted, over so many minutes.
    Graph {
        /// What.
        title: String,
        /// Its values, oldest first.
        values: Vec<i64>,
        /// Over how many minutes.
        minutes: u64,
        /// From which of them to which it changed all at once, if it did.
        leap: Option<(usize, usize)>,
        /// Whether they are hundredths of a whole, and told as that.
        share: bool,
    },
    /// Bars beside each other's names, some of somebody.
    Bars {
        /// Of what.
        title: String,
        /// Each its name, its value, and whose it is.
        bars: Vec<(String, i64, Option<u32>)>,
    },
    /// A family: parents, a couple, and their children, each with how many of
    /// its own.
    Tree {
        /// Whose.
        title: String,
        /// The parents.
        above: Vec<(u32, String)>,
        /// Whose family it is, and with whom.
        pair: Vec<(u32, String)>,
        /// The children.
        below: Vec<(u32, String, usize)>,
        /// Those of them all who are dead (D-680).
        dead: Vec<u32>,
    },
    /// Who feels what for whom.
    Web {
        /// What of.
        title: String,
        /// Those in it.
        nodes: Vec<(u32, String)>,
        /// Who, for whom, and how much, bad less than nothing.
        links: Vec<(u32, u32, i64)>,
    },
    /// What happened, each with when.
    List {
        /// What of.
        title: String,
        /// When, and what.
        rows: Vec<(String, String)>,
    },
    /// One person: how it fares, and what for, good or bad.
    Profile {
        /// Who.
        who: u32,
        /// Its name.
        name: String,
        /// What it does.
        role: String,
        /// How it fares, from -1000 to 1000.
        fares: i64,
        /// What for, each good or not.
        lines: Vec<(bool, String)>,
    },
    /// What the colony has, by the sort of thing (D-554).
    Shelves { title: String, shelves: Vec<Shelf> },
    /// A whole in its parts, each its name and how many.
    Whole {
        title: String,
        parts: Vec<(String, i64)>,
    },
    /// What there is more and fewer of: each its kind, its name and by how
    /// many.
    Moves {
        title: String,
        moves: Vec<(u32, String, i64)>,
    },
    /// What one has on it.
    Kit {
        who: u32,
        title: String,
        bags: Vec<Bag>,
    },
    /// How one's body fares: its needs, each how full, in hundredths; and
    /// its hurt parts, each how well it is, and what is wrong with it.
    Body {
        who: u32,
        title: String,
        needs: Vec<(String, u32)>,
        parts: Vec<(String, u32, String)>,
    },
    /// What came between two: when, what, and whether it was good; and how
    /// each feels for the other.
    Thread {
        title: String,
        pair: [(u32, String); 2],
        rows: Vec<(String, String, bool)>,
        warmth: (i64, i64),
    },
    /// Who holds which office, and the laws, each as it is told and by how
    /// much it changed (D-556).
    Laws {
        title: String,
        offices: Vec<(String, u32, String)>,
        laws: Vec<(String, String, i64)>,
    },
    /// Who would have how many votes, and whose; and who holds the office.
    Vote {
        title: String,
        runs: Vec<(u32, String, Vec<u32>)>,
        holder: Option<u32>,
    },
    /// One thing, or one of them, out of many, in large, and what there is to
    /// say of it (D-563).
    Focus {
        title: String,
        look: Look,
        name: String,
        facts: Vec<(String, String)>,
    },
    /// What one owns, each what it is worth; how much that is, in words and
    /// among all the others, and in all.
    Estate {
        who: u32,
        title: String,
        standing: String,
        rank: (usize, usize),
        total: i64,
        rows: Vec<(Option<Look>, String, i64)>,
    },
    /// All who were in a fight, by sides, and whether each came into it after it had
    /// begun (D-687).
    Sides {
        title: String,
        sides: [Vec<(u32, String, bool)>; 2],
    },
    /// A fight that is over: the first of each side, how often that struck and how
    /// hard.
    Fight {
        title: String,
        pair: [(u32, String); 2],
        struck: [i64; 2],
        harm: [i64; 2],
        /// What either is called.
        labels: [String; 2],
    },
    /// A deal between two, and what each gives the other (D-575).
    Deal {
        title: String,
        pair: [(u32, String); 2],
        gives: [(Look, String); 2],
    },
    /// What one has weighed doing, the first what it does, and how much it
    /// wanted each.
    Choice {
        who: u32,
        title: String,
        wants: Vec<(String, i64)>,
    },
    /// Figures, each with what it counts.
    Figures {
        title: String,
        rows: Vec<(String, i64)>,
    },
    /// A word for the game itself: in large, and under that, over some of
    /// those in it.
    Advert {
        title: String,
        big: String,
        small: String,
        looks: Vec<Look>,
    },
    /// One step of all there is to learn to make (D-557): what it takes, it
    /// itself, what comes of it, and how many of all things have been made.
    Path {
        title: String,
        takes: Vec<Step>,
        middle: Step,
        gives: Vec<Step>,
        done: (usize, usize),
    },
    /// How one finds its way, shown over the map itself (D-631).
    Search { title: String, search: Search },
    /// What one weighs, as lights (D-632).
    Mind { title: String, mind: Mind },
    /// Ticks from the one it is on: the systems, and in which of them each runs
    /// (D-633).
    Tick {
        title: String,
        tick: u64,
        systems: Vec<(String, Vec<bool>)>,
    },
    /// The core's ports, and what is plugged into each (D-634).
    Ports {
        title: String,
        ports: Vec<(String, Vec<String>)>,
    },
}

/// Something with a look of its own: somebody or something there is, by its
/// slot; a kind of thing; and a place where things are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    One(u32),
    Kind(u32),
    Shop(u32),
    /// A piece of the picture of such a place, row by row, if it has any.
    Piece(u32, usize),
}

/// Draws what `look` looks like in the square at `corner`, `side` across: a
/// place where things are made whole, of its pieces.
pub fn pictured(
    overlay: &mut Overlay,
    faces: Faces<'_>,
    look: Look,
    corner: (f32, f32),
    side: f32,
) {
    let pieces: Vec<u16> = match look {
        Look::Shop(shop) => (0..64)
            .map_while(|nth| faces(Look::Piece(shop, nth)))
            .collect(),
        _ => Vec::new(),
    };
    let across = (pieces.len() as f32).sqrt().round() as usize;
    if across > 1 {
        let each = side / across as f32;
        for (nth, &tile) in pieces.iter().enumerate() {
            let (x, y) = ((nth % across) as f32, (nth / across) as f32);
            let at = (corner.0 + x * each, corner.1 + y * each);
            overlay.icon(at, (each, each), tile);
        }
        return;
    }
    faces(look)
        .into_iter()
        .for_each(|tile| overlay.icon(corner, (side, side), tile));
}

impl Card {
    /// How high it is, its head and margins too, `w` across with its text at
    /// `k`: no higher than what is in it (D-570), which is drawn once, aside, to see
    /// how far down it goes (D-608).
    pub(crate) fn high(&self, w: f32, k: f32) -> f32 {
        let most = self.asks(w, k);
        // What is drawn as large as there is room for is as high as that.
        if matches!(
            self,
            Self::Graph { .. }
                | Self::Web { .. }
                | Self::Advert { .. }
                | Self::Path { .. }
                | Self::Mind { .. }
                | Self::Tick { .. }
                | Self::Ports { .. }
        ) {
            return most;
        }
        let mut overlay = Overlay::default();
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: w - 16.0 * k,
            h: most - 28.0 * k,
        };
        contents(&mut overlay, self, area, k, 99.0, [0; 3], &|_| Some(0));
        let foot = overlay.quads().iter().map(|quad| {
            // A letter hangs a little under its line.
            let under = if quad.glyph.is_some() { 2.0 * k } else { 0.0 };
            quad.at.1 + quad.size.1 + under
        });
        most.min(foot.fold(0.0, f32::max) + 28.0 * k)
    }

    /// The most it may ask for.
    fn asks(&self, w: f32, k: f32) -> f32 {
        let rows = |many: usize, each: f32| many.max(1) as f32 * each;
        let inside = match self {
            Self::Graph { .. } => 118.0,
            Self::Bars { bars, .. } => rows(bars.len(), 22.0),
            Self::Tree { above, .. } => rows(if above.is_empty() { 2 } else { 3 }, 66.0),
            Self::Web { .. } => 190.0,
            Self::List { rows: all, .. } => rows(all.len(), 28.0),
            Self::Profile { lines, .. } => 60.0 + rows(lines.len(), 27.0),
            Self::Shelves { shelves, .. } => rows(shelves.len(), 26.0),
            Self::Whole { parts, .. } => 44.0 + rows(parts.len(), 18.0),
            Self::Moves { moves, .. } => rows(moves.len(), 24.0),
            Self::Kit { bags, .. } => rows(bags.len(), 34.0).max(46.0),
            Self::Body { needs, parts, .. } => {
                rows(needs.len() + parts.len().max(1) + 1, 13.0).max(46.0)
            }
            Self::Thread { rows: all, .. } => 58.0 + rows(all.len(), 27.0),
            Self::Laws { laws, .. } => 70.0 + rows(laws.len(), 17.0),
            Self::Vote { runs, .. } => rows(runs.len(), 46.0),
            Self::Path { takes, gives, .. } => {
                let down = if takes.len() > 4 {
                    takes.len().div_ceil(2)
                } else {
                    takes.len()
                };
                28.0 + rows(down.max(gives.len()).max(2), 44.0)
            }
            Self::Focus { name, facts, .. } => {
                let size = (w * 0.34).min(72.0 * k);
                let columns = |scale: f32| {
                    let room = w - 16.0 * k - size * 1.1 - 8.0 * k;
                    (room / (CELL.0 * k * scale)).floor().max(4.0) as usize
                };
                let head = antwika_gui::wrap(name, columns(1.5)).len() as f32 * 14.0 + 3.0;
                let told = facts.iter().map(|(_, told)| {
                    let lines = antwika_gui::wrap(told, columns(1.0)).len();
                    13.0 + 10.5 * lines as f32
                });
                (head + told.sum::<f32>() + 8.0).max(size * 1.1 / k + 4.0)
            }
            Self::Estate { rows: all, .. } => 48.0 + rows(all.len(), 20.0),
            Self::Fight { .. } => 114.0,
            Self::Sides { sides, .. } => {
                let across = (w / 2.0 / (52.0 * k)).floor().clamp(1.0, 3.0) as usize;
                let most = sides.iter().map(Vec::len).max().unwrap_or(1);
                rows(most.div_ceil(across).min(lens::SIDES), 56.0)
            }
            Self::Deal { .. } => 104.0,
            Self::Choice { wants, .. } => 54.0 + rows(wants.len(), 28.0),
            Self::Figures { rows: all, .. } => {
                let across = if all.len() > 3 { 2 } else { 1 };
                rows(all.len().div_ceil(across), 40.0)
            }
            Self::Advert { .. } | Self::Ports { .. } => 190.0,
            Self::Search { .. } => 62.0,
            Self::Mind { .. } | Self::Tick { .. } => 230.0,
        };
        (inside + 28.0) * k
    }

    /// The figures in it, each with what it is of: what can be told apart from
    /// the same picture another time (D-565).
    pub(crate) fn figures(&self) -> Vec<(String, i64)> {
        match self {
            // One in hundredths is told of in its own words (D-686).
            Self::Graph {
                title,
                values,
                share: false,
                ..
            } => {
                let last = values.last().map(|&value| (title.to_lowercase(), value));
                last.into_iter().collect()
            }
            Self::Bars { bars, .. } => bars.iter().map(|it| (it.0.clone(), it.1)).collect(),
            Self::Shelves { shelves, .. } => {
                let shelves = shelves.iter();
                shelves.map(|it| (it.name.clone(), it.count)).collect()
            }
            Self::Whole { parts, .. } => parts.clone(),
            Self::Body { needs, .. } => {
                let needs = needs.iter();
                needs.map(|it| (it.0.clone(), i64::from(it.1))).collect()
            }
            Self::Estate { total, .. } => vec![(say("all of it"), *total)],
            Self::Figures { rows, .. } => rows.clone(),
            Self::Path { done, .. } => {
                let made = i64::try_from(done.0).unwrap_or(0);
                vec![(say("things ever made"), made)]
            }
            _ => Vec::new(),
        }
    }

    /// What its figures are of: hundredths, or things, which need no sign.
    pub(crate) fn sign(&self) -> &'static str {
        if matches!(self, Self::Body { .. }) {
            "%"
        } else {
            ""
        }
    }

    /// What it is the same picture as, another time.
    pub(crate) fn same(&self) -> String {
        let who = match self {
            Self::Body { who, .. }
            | Self::Estate { who, .. }
            | Self::Choice { who, .. }
            | Self::Profile { who, .. } => *who,
            _ => 0,
        };
        format!("{:?}{who}{}", std::mem::discriminant(self), title(self))
    }
}

/// What has changed in a picture since it was last shown (D-565): how long ago
/// that was, and each figure that is another now, and by how much.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Since {
    pub ago: String,
    pub by: Vec<(String, i64)>,
    /// What each of them is of: hundredths, or things.
    pub sign: &'static str,
}

/// Along the foot of a picture's `area`: what changed since it was last shown.
/// The area left over it.
pub fn since(overlay: &mut Overlay, since: &Since, area: Rect, k: f32, age: f32) -> Rect {
    if since.by.is_empty() {
        return area;
    }
    let high = 13.0 * k;
    let left = Rect {
        h: area.h - high - 2.0 * k,
        ..area
    };
    let come = eased_in(age, 1.4, 0.4);
    let y = area.y + area.h - high;
    overlay.fill((area.x, y), (area.w * come, high), [34, 29, 43, 250]);
    if come < 1.0 {
        return left;
    }
    let mut x = area.x + 5.0 * k;
    let row = y + 3.0 * k;
    x += overlay.text(
        (x, row),
        k,
        FAINT,
        &fill("since {ago}:", &[("ago", &since.ago)]),
    ) + 6.0 * k;
    for (nth, (name, by)) in since.by.iter().enumerate() {
        let told = format!("{name} {by:+}{}", since.sign);
        if age < 1.8 + nth as f32 * 0.25 || x + wide(&told, k) > area.x + area.w - 4.0 * k {
            break;
        }
        let ink = if *by < 0 { BAD } else { GOOD };
        x += overlay.text((x, row), k, ink, &told) + 8.0 * k;
    }
    left
}

/// The tile something is drawn as.
pub type Faces<'a> = &'a dyn Fn(Look) -> Option<u16>;

const INK: [u8; 4] = [236, 222, 196, 255];
const FAINT: [u8; 4] = [160, 146, 152, 255];
const GOOD: [u8; 4] = [122, 186, 108, 255];
const BAD: [u8; 4] = [214, 84, 70, 255];

/// How far in something is that begins `after` seconds in and takes `lasts`,
/// quick at first.
pub fn eased_in(age: f32, after: f32, lasts: f32) -> f32 {
    let share = ((age - after) / lasts).clamp(0.0, 1.0);
    1.0 - (1.0 - share).powi(3)
}

/// How large something is that pops up at `after`: too large a moment, and
/// settling.
pub fn popped(age: f32, after: f32) -> f32 {
    let t = (age - after) / 0.32;
    if t <= 0.0 {
        return 0.0;
    }
    let t = t.min(1.0);
    1.0 + 1.6 * (1.0 - t).powi(2) * (t * std::f32::consts::PI).sin() - (1.0 - t).powi(4)
}

/// How wide `text` is at `scale`.
pub fn wide(text: &str, scale: f32) -> f32 {
    antwika_gui::cells(text) as f32 * CELL.0 * scale
}

/// What is drawn as a heart, and not as it is written (D-575).
pub const HEART: &str = "<3";

/// A heart with a dark rim, as high as a line of text at `scale`.
fn heart(overlay: &mut Overlay, (middle, top): (f32, f32), scale: f32, color: [u8; 4]) {
    // Each row its spans, from which column to which.
    const ROWS: [&[(u8, u8)]; 7] = [
        &[(1, 4), (6, 9)],
        &[(0, 10)],
        &[(0, 10)],
        &[(1, 9)],
        &[(2, 8)],
        &[(3, 7)],
        &[(4, 6)],
    ];
    let left = middle - 5.0 * scale;
    let mut fill = |rim: f32, ink: [u8; 4]| {
        for (row, spans) in (0_u8..).zip(ROWS) {
            for &(from, to) in spans {
                let at = (
                    left + f32::from(from) * scale - rim,
                    top + f32::from(row) * scale - rim,
                );
                let wide = f32::from(to - from) * scale + rim * 2.0;
                overlay.fill(at, (wide, scale + rim * 2.0), ink);
            }
        }
    };
    fill((scale * 0.9).max(1.0), [14, 12, 20, color[3]]);
    fill(0.0, color);
}

/// `text` with a dark rim, its middle at `middle` across.
pub fn rimmed(
    overlay: &mut Overlay,
    (middle, top): (f32, f32),
    scale: f32,
    color: [u8; 4],
    text: &str,
) {
    if text == HEART {
        heart(overlay, (middle, top), scale, color);
        return;
    }
    let left = middle - wide(text, scale) / 2.0;
    let rim = (scale * 0.9).max(1.0);
    let dark = [14, 12, 20, color[3]];
    for (dx, dy) in [
        (-1.0, 0.0),
        (1.0, 0.0),
        (0.0, -1.0),
        (0.0, 1.0),
        (-1.0, -1.0),
        (1.0, 1.0),
        (-1.0, 1.0),
        (1.0, -1.0),
    ] {
        overlay.text((left + dx * rim, top + dy * rim), scale, dark, text);
    }
    overlay.text((left, top), scale, color, text);
}

/// A line from `from` toward `to`, `share` of the way, of small squares.
pub fn line(
    overlay: &mut Overlay,
    from: (f32, f32),
    to: (f32, f32),
    thick: f32,
    share: f32,
    color: [u8; 4],
) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = (dx.abs().max(dy.abs()) / (thick * 0.7).max(1.0))
        .ceil()
        .max(1.0) as usize;
    let drawn = (steps as f32 * share.clamp(0.0, 1.0)) as usize;
    for step in 0..drawn {
        let t = step as f32 / steps as f32;
        let at = (from.0 + dx * t - thick / 2.0, from.1 + dy * t - thick / 2.0);
        overlay.fill(at, (thick, thick), color);
    }
}

/// A face in a frame, its middle at `at`, `size` across, and its name under it.
#[allow(clippy::too_many_arguments)]
fn face(
    overlay: &mut Overlay,
    faces: Faces<'_>,
    who: u32,
    name: &str,
    at: (f32, f32),
    size: f32,
    k: f32,
    (age, after): (f32, f32),
) {
    let pop = popped(age, after);
    if pop <= 0.0 {
        return;
    }
    let side = size * pop;
    let up = toy::bob(who, k, age);
    let corner = (at.0 - side / 2.0, at.1 - side / 2.0 + up);
    toy::framed(overlay, corner, side, k, who);
    pictured(overlay, faces, Look::One(who), corner, side);
    rimmed(overlay, (at.0, at.1 + size / 2.0 + 3.5 * k), k, INK, name);
}

/// What `card` is headed.
fn title(card: &Card) -> &str {
    match card {
        Card::Graph { title, .. }
        | Card::Bars { title, .. }
        | Card::Tree { title, .. }
        | Card::Web { title, .. }
        | Card::List { title, .. }
        | Card::Shelves { title, .. }
        | Card::Whole { title, .. }
        | Card::Moves { title, .. }
        | Card::Kit { title, .. }
        | Card::Body { title, .. }
        | Card::Thread { title, .. }
        | Card::Laws { title, .. }
        | Card::Vote { title, .. }
        | Card::Focus { title, .. }
        | Card::Estate { title, .. }
        | Card::Fight { title, .. }
        | Card::Sides { title, .. }
        | Card::Deal { title, .. }
        | Card::Choice { title, .. }
        | Card::Figures { title, .. }
        | Card::Advert { title, .. }
        | Card::Path { title, .. }
        | Card::Search { title, .. }
        | Card::Mind { title, .. }
        | Card::Tick { title, .. }
        | Card::Ports { title, .. } => title,
        Card::Profile { name, .. } => name,
    }
}

/// Draws `card` in `area`, on for `age` seconds, its text at `k`, in `tint`.
pub fn draw(
    overlay: &mut Overlay,
    card: &Card,
    area: Rect,
    k: f32,
    age: f32,
    tint: [u8; 3],
    faces: Faces<'_>,
) {
    // In from the right, a little too far, and back.
    let come = popped(age, 0.0).min(1.06);
    if come <= 0.0 {
        return;
    }
    let area = Rect {
        x: area.x + (1.0 - come) * area.w * 0.5,
        ..area
    };
    let inside = slate(overlay, title(card), area, k, age, tint);
    contents(overlay, card, inside, k, age, tint, faces);
}

/// A slab with `heading` on the beam along its head: what is within it.
fn slate(
    overlay: &mut Overlay,
    heading: &str,
    area: Rect,
    k: f32,
    age: f32,
    tint: [u8; 3],
) -> Rect {
    let head = 14.0 * k;
    toy::slab(overlay, area, k, age, head, tint);
    let heading: String = heading.to_uppercase();
    let fits = (area.w / (CELL.0 * k * 1.2)).floor() as usize;
    let heading = cut(&heading, fits.saturating_sub(1));
    let under = (area.x + 5.8 * k, area.y + 5.3 * k);
    overlay.text(under, k * 1.2, [30, 18, 14, 255], &heading);
    overlay.text(
        (area.x + 5.0 * k, area.y + 4.5 * k),
        k * 1.2,
        [255, 228, 168, 255],
        &heading,
    );
    Rect {
        x: area.x + 8.0 * k,
        y: area.y + head + 7.0 * k,
        w: area.w - 16.0 * k,
        h: area.h - head - 14.0 * k,
    }
}

/// What is in `card`, within its head and its margins.
fn contents(
    overlay: &mut Overlay,
    card: &Card,
    inside: Rect,
    k: f32,
    age: f32,
    tint: [u8; 3],
    faces: Faces<'_>,
) {
    match card {
        Card::Graph {
            values,
            minutes,
            leap,
            share,
            ..
        } => {
            let sign = if *share { "%" } else { "" };
            graph(
                overlay,
                (values, *minutes, *leap, sign),
                inside,
                k,
                age,
                tint,
            );
        }
        Card::Bars { bars: all, .. } => bars(overlay, all, inside, k, age, tint, faces),
        Card::Tree {
            above,
            pair,
            below,
            dead,
            ..
        } => tree(overlay, (above, pair, below, dead), inside, k, age, faces),
        Card::Web { nodes, links, .. } => web(overlay, nodes, links, inside, k, age, faces),
        Card::List { rows, .. } => list(overlay, rows, inside, k, age, tint),
        Card::Profile {
            who,
            role,
            fares,
            lines,
            ..
        } => profile(overlay, (*who, role, *fares, lines), inside, k, age, faces),
        Card::Deal { pair, gives, .. } => goods::deal(overlay, pair, gives, inside, k, age, faces),
        Card::Shelves { shelves, .. } => goods::shelves(overlay, shelves, inside, k, age, faces),
        Card::Whole { parts, .. } => goods::whole(overlay, parts, inside, k, age),
        Card::Moves { moves, .. } => goods::moves(overlay, moves, inside, k, age, faces),
        Card::Kit { who, bags, .. } => goods::kit(overlay, (*who, bags), inside, k, age, faces),
        Card::Body {
            who, needs, parts, ..
        } => goods::body(overlay, (*who, needs, parts), inside, k, age, faces),
        Card::Thread {
            pair, rows, warmth, ..
        } => goods::thread(overlay, (pair, rows, *warmth), inside, k, age, faces),
        Card::Laws { offices, laws, .. } => {
            goods::laws(overlay, (offices, laws), inside, k, age, faces);
        }
        Card::Vote { runs, holder, .. } => {
            goods::vote(overlay, (runs, *holder), inside, k, age, faces);
        }
        Card::Focus {
            look, name, facts, ..
        } => lens::focus(overlay, (*look, name, facts), inside, k, age, faces),
        Card::Estate {
            who,
            standing,
            rank,
            total,
            rows,
            ..
        } => lens::estate(
            overlay,
            (*who, standing, *rank, *total, rows),
            inside,
            k,
            age,
            faces,
        ),
        Card::Fight {
            pair,
            struck,
            harm,
            labels,
            ..
        } => {
            let all = (pair, *struck, *harm, labels);
            lens::fight(overlay, all, inside, k, age, faces);
        }
        Card::Sides { sides, .. } => lens::sides(overlay, sides, inside, k, age, faces),
        Card::Choice { who, wants, .. } => {
            lens::choice(overlay, (*who, wants), inside, k, age, faces);
        }
        Card::Search { search, .. } => works::costs(overlay, search, inside, k, age),
        Card::Mind { mind, .. } => works::mind(overlay, mind, inside, k, age, faces),
        Card::Tick { tick, systems, .. } => {
            works::tick(overlay, (*tick, systems), inside, k, age);
        }
        Card::Ports { ports, .. } => works::ports(overlay, ports, inside, k, age),
        Card::Figures { rows, .. } => lens::figures(overlay, rows, inside, k, age, tint),
        Card::Advert {
            big, small, looks, ..
        } => lens::advert(overlay, (big, small, looks), inside, k, age, tint, faces),
        Card::Path {
            takes,
            middle,
            gives,
            done,
            ..
        } => goods::path(
            overlay,
            (takes, middle, gives, *done),
            inside,
            k,
            age,
            faces,
        ),
    }
}

/// Values over time as a line that draws itself, the last told in large.
fn graph(
    overlay: &mut Overlay,
    (values, minutes, leap, sign): (&[i64], u64, Option<(usize, usize)>, &str),
    area: Rect,
    k: f32,
    age: f32,
    [r, g, b]: [u8; 3],
) {
    let least = values.iter().copied().min().unwrap_or(0);
    let most = values.iter().copied().max().unwrap_or(0);
    let span = (most - least).max(1) as f32;
    let foot = 12.0 * k;
    let high = area.h - foot;
    for step in 0..=3_u8 {
        let y = area.y + high * f32::from(step) / 3.0;
        overlay.fill((area.x, y), (area.w, k), toy::TRACE);
    }
    let at = |index: usize, value: i64| {
        let across = index as f32 / values.len().saturating_sub(1).max(1) as f32;
        (
            area.x + across * area.w,
            area.y + high - (value - least) as f32 / span * high * 0.92 - high * 0.04,
        )
    };
    // Where it leapt, lit once the line has come by (D-569).
    if let Some((from, to)) = leap.filter(|_| age > 1.8) {
        let value = |at: usize| values.get(at).copied().unwrap_or(0);
        let (a, b) = (at(from, value(from)), at(to, value(to)));
        let beat = 0.6 + 0.4 * (age * 5.0).sin().abs();
        let ink = if value(to) < value(from) { BAD } else { GOOD };
        let lit = [ink[0], ink[1], ink[2], (70.0 * beat) as u8];
        let wide_ = (b.0 - a.0).max(6.0 * k);
        overlay.fill((a.0, area.y), (wide_, high), lit);
        let told = format!("{:+}{sign}", value(to) - value(from));
        let half = wide(&told, 1.4 * k) / 2.0;
        let x = (a.0 + wide_ / 2.0).clamp(area.x + half, area.x + area.w - half);
        rimmed(overlay, (x, area.y + 2.0 * k), 1.4 * k, ink, &told);
    }
    let shown = eased_in(age, 0.4, 1.6);
    let last = ((values.len().max(1) - 1) as f32 * shown) as usize;
    let mut before: Option<(f32, f32)> = None;
    for (index, &value) in values.iter().enumerate().take(last + 1) {
        let point = at(index, value);
        if let Some(before) = before {
            overlay.fill(
                (before.0, point.1),
                ((point.0 - before.0).max(1.0), area.y + high - point.1),
                [r, g, b, 40],
            );
            // A track, for whoever rides it.
            line(overlay, before, point, 3.0 * k, 1.0, toy::EDGE);
            line(overlay, before, point, 1.4 * k, 1.0, [r, g, b, 255]);
        }
        before = Some(point);
    }
    if let Some(((x, y), value)) = before.zip(values.get(last)) {
        // It jolts along, and hops for joy once there.
        let hop = (age * if shown < 1.0 { 22.0 } else { 5.0 }).sin().abs();
        let rider = (x.clamp(area.x + 8.0 * k, area.x + area.w - 8.0 * k), y);
        let foot = (
            rider.0,
            (rider.1 - 1.5 * k - hop * 1.5 * k).max(area.y + 9.0 * k),
        );
        toy::somebody(overlay, foot, 1.1 * k, [r, g, b], age);
        let told = format!("{value}{sign}");
        let x = x.min(area.x + area.w - wide(&told, 1.6 * k) / 2.0);
        let above = if y - area.y > 32.0 * k { -28.0 } else { 6.0 };
        rimmed(overlay, (x, y + above * k), 1.6 * k, INK, &told);
    }
    let foot = area.y + area.h - 8.0 * k;
    overlay.text(
        (area.x, foot),
        k,
        FAINT,
        &fill("{minutes} min ago", &[("minutes", &minutes.to_string())]),
    );
    let now = say("now");
    overlay.text((area.x + area.w - wide(&now, k), foot), k, FAINT, &now);
}

fn bars(
    overlay: &mut Overlay,
    bars: &[(String, i64, Option<u32>)],
    area: Rect,
    k: f32,
    age: f32,
    [r, g, b]: [u8; 3],
    faces: Faces<'_>,
) {
    let row = (area.h / bars.len().max(1) as f32).min(22.0 * k);
    let named = bars.iter().map(|bar| wide(&bar.0, k)).fold(0.0, f32::max);
    let pictured = bars.iter().any(|bar| bar.2.is_some());
    let icon = if pictured { row * 0.9 } else { 0.0 };
    let left = area.x + named + icon + 8.0 * k;
    let room = (area.x + area.w - left - 24.0 * k).max(1.0);
    let far = bars.iter().map(|bar| bar.1.abs()).max().unwrap_or(1).max(1) as f32;
    for (at, (name, value, who)) in bars.iter().enumerate() {
        let grown = eased_in(age, 0.35 + at as f32 * 0.12, 0.5);
        let y = area.y + at as f32 * row;
        let middle = y + (row - 8.0 * k) / 2.0;
        if let Some(tile) = who.and_then(|who| faces(Look::One(who))) {
            overlay.icon((area.x, y), (icon, icon), tile);
        }
        overlay.text((area.x + icon + 3.0 * k, middle), k, INK, name);
        let long = room * value.abs() as f32 / far * grown;
        let ink = if *value < 0 { BAD } else { [r, g, b, 255] };
        let size = (long.max(1.0), row * 0.72);
        toy::bar(
            overlay,
            (left, y + row * 0.1),
            size,
            ink,
            (k, age + at as f32),
        );
        if grown > 0.6 {
            overlay.text((left + long + 3.0 * k, middle), k, INK, &value.to_string());
        }
    }
}

type Kin = Vec<(u32, String)>;
/// A child: who, and how many of its own.
type Child = (u32, String, usize);

fn tree(
    overlay: &mut Overlay,
    (above, pair, below, dead): (&Kin, &Kin, &[Child], &[u32]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let rows = if above.is_empty() { 2.0 } else { 3.0 };
    let step = area.h / rows;
    let size = (step * 0.5).min(area.w / 7.0).min(34.0 * k);
    let across = |at: usize, many: usize| area.x + area.w * (at as f32 + 0.5) / many.max(1) as f32;
    let row = |row: f32| area.y + step * row + size * 0.6;
    let first = if above.is_empty() { 0.0 } else { 1.0 };
    let gold = toy::GOLD;
    // A stone over each that is dead, a moment after its face.
    let stone = |overlay: &mut Overlay, who: u32, at: (f32, f32), size: f32, after: f32| {
        let pop = popped(age, after + 0.35);
        if pop > 0.0 && dead.contains(&who) {
            toy::grave(overlay, (at.0, at.1 + toy::bob(who, k, age)), size, pop);
        }
    };
    // Lines first, faces over them.
    let own = across(0, pair.len());
    for at in 0..above.len() {
        let from = (across(at, above.len()), row(0.0));
        let share = eased_in(age, 0.7, 0.4);
        line(overlay, from, (own, row(first)), 1.4 * k, share, gold);
    }
    let middle = (across(0, pair.len()) + across(pair.len().max(1) - 1, pair.len())) / 2.0;
    if pair.len() > 1 {
        let far = across(pair.len() - 1, pair.len());
        let share = eased_in(age, 1.0, 0.4);
        line(
            overlay,
            (own, row(first)),
            (far, row(first)),
            1.4 * k,
            share,
            BAD,
        );
        // It beats.
        let beats = 1.0 + 0.22 * (age * 5.0).sin().max(0.0);
        let heart = popped(age, 1.4) * 1.9 * k * beats;
        rimmed(
            overlay,
            (middle, row(first) - 9.0 * k),
            heart.max(0.1),
            BAD,
            HEART,
        );
    }
    for at in 0..below.len() {
        let to = (across(at, below.len()), row(first + 1.0));
        let share = eased_in(age, 1.3 + at as f32 * 0.15, 0.4);
        line(overlay, (middle, row(first)), to, 1.4 * k, share, gold);
    }
    for (at, (who, name)) in above.iter().enumerate() {
        let place = (across(at, above.len()), row(0.0));
        face(overlay, faces, *who, name, place, size, k, (age, 0.4));
        stone(overlay, *who, place, size, 0.4);
    }
    for (at, (who, name)) in pair.iter().enumerate() {
        let place = (across(at, pair.len()), row(first));
        let after = 0.6 + at as f32 * 0.4;
        face(
            overlay,
            faces,
            *who,
            name,
            place,
            size * 1.15,
            k,
            (age, after),
        );
        stone(overlay, *who, place, size * 1.15, after);
    }
    for (at, (who, name, more)) in below.iter().enumerate() {
        let place = (across(at, below.len()), row(first + 1.0));
        let after = 1.5 + at as f32 * 0.18;
        face(overlay, faces, *who, name, place, size, k, (age, after));
        stone(overlay, *who, place, size, after);
        if *more > 0 && age > after {
            let told = format!("+{more}");
            rimmed(
                overlay,
                (place.0 + size * 0.6, place.1 - size * 0.7),
                k,
                GOOD,
                &told,
            );
        }
    }
}

fn web(
    overlay: &mut Overlay,
    nodes: &[(u32, String)],
    links: &[(u32, u32, i64)],
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.h / 5.0).min(area.w / 7.0).min(30.0 * k);
    let center = (area.x + area.w / 2.0, area.y + area.h / 2.0 - 4.0 * k);
    // The first in the middle, the rest about it.
    let place = |at: usize| {
        if at == 0 {
            return center;
        }
        let round = nodes.len().saturating_sub(1).max(1) as f32;
        let turn = (at - 1) as f32 / round * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        (
            center.0 + turn.cos() * (area.w - size) * 0.42,
            center.1 + turn.sin() * (area.h - size * 1.5) * 0.44,
        )
    };
    let of = |slot: u32| nodes.iter().position(|node| node.0 == slot).map(place);
    for (at, &(who, whom, warmth)) in links.iter().enumerate() {
        let Some((from, to)) = of(who).zip(of(whom)) else {
            continue;
        };
        // Beside the line the other way, if there is one.
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let far = dx.hypot(dy).max(1.0);
        let side = (-dy / far * 2.5 * k, dx / far * 2.5 * k);
        let from = (from.0 + side.0, from.1 + side.1);
        // To the edge of its frame.
        let to = (
            to.0 + side.0 - dx / far * size * 0.62,
            to.1 + side.1 - dy / far * size * 0.62,
        );
        let ink = if warmth < 0 { BAD } else { toy::FOND };
        let share = eased_in(age, 0.9 + at as f32 * 0.22, 0.4);
        toy::feeling(
            overlay,
            (from, to),
            warmth,
            (k, age + at as f32 * 1.7),
            share,
        );
        // A knot, or a burn, at whom it is for.
        if share >= 1.0 {
            for (head, ink) in [(6.5 * k, toy::EDGE), (4.5 * k, ink)] {
                let corner = (to.0 - head / 2.0, to.1 - head / 2.0);
                overlay.drop(corner, (head, head), ink, at as u8);
            }
        }
    }
    for (at, (who, name)) in nodes.iter().enumerate() {
        let after = 0.35 + at as f32 * 0.1;
        let size = if at == 0 { size * 1.25 } else { size };
        face(overlay, faces, *who, name, place(at), size, k, (age, after));
    }
    let foot = area.y + area.h - 7.0 * k;
    overlay.text((area.x, foot), k, BAD, &say("cannot stand"));
    let fond = say("is fond of");
    overlay.text(
        (area.x + area.w - wide(&fond, k), foot),
        k,
        toy::FOND,
        &fond,
    );
}

fn list(
    overlay: &mut Overlay,
    rows: &[(String, String)],
    area: Rect,
    k: f32,
    age: f32,
    [r, g, b]: [u8; 3],
) {
    let step = (area.h / rows.len().max(1) as f32).min(28.0 * k);
    let columns = ((area.w - 6.0 * k) / (CELL.0 * k)).floor().max(8.0) as usize;
    for (at, (when, what)) in rows.iter().enumerate() {
        let come = eased_in(age, 0.4 + at as f32 * 0.25, 0.35);
        if come <= 0.0 {
            continue;
        }
        let x = area.x + (1.0 - come) * 40.0 * k;
        let y = area.y + at as f32 * step;
        toy::rounded(
            overlay,
            (x - 2.0 * k, y - 2.0 * k),
            (area.w + 2.0 * k, step - 3.0 * k),
            2.0 * k,
            [r, g, b, 16],
        );
        overlay.fill((x - 2.0 * k, y), (2.5 * k, step - 7.0 * k), [r, g, b, 255]);
        overlay.text((x + 5.0 * k, y), k, FAINT, when);
        let what = cut(what, columns);
        overlay.text((x + 5.0 * k, y + 11.0 * k), k, INK, &what);
    }
}

fn profile(
    overlay: &mut Overlay,
    (who, role, fares, lines): (u32, &str, i64, &[(bool, String)]),
    area: Rect,
    k: f32,
    age: f32,
    faces: Faces<'_>,
) {
    let size = (area.w * 0.36).min(48.0 * k);
    let at = (area.x + size * 0.55, area.y + size * 0.55);
    face(overlay, faces, who, "", at, size, k, (age, 0.25));
    let left = area.x + size + 12.0 * k;
    overlay.text((left, area.y + 2.0 * k), k, FAINT, role);
    // How it fares, from the middle out.
    let (y, wide_) = (area.y + 16.0 * k, area.x + area.w - left);
    overlay.text((left, y), k, INK, &say("mood"));
    let bar = y + 11.0 * k;
    overlay.fill((left, bar), (wide_, 7.0 * k), toy::DIM);
    let grown = eased_in(age, 0.5, 0.7);
    let share = (fares as f32 / 1000.0).clamp(-1.0, 1.0) * wide_ / 2.0 * grown;
    let middle = left + wide_ / 2.0;
    let ink = if fares < 0 { BAD } else { GOOD };
    overlay.fill((middle + share.min(0.0), bar), (share.abs(), 7.0 * k), ink);
    overlay.fill((middle, bar - k), (1.0, 9.0 * k), INK);
    let columns = ((area.w - 12.0 * k) / (CELL.0 * k)).floor().max(8.0) as usize;
    let mut y = area.y + size + 12.0 * k;
    for (nth, (good, told)) in lines.iter().enumerate() {
        if age < 0.8 + nth as f32 * 0.3 {
            break;
        }
        let ink = if *good { GOOD } else { BAD };
        overlay.text((area.x, y), k, ink, if *good { "+" } else { "-" });
        for told in antwika_gui::wrap(told, columns) {
            if y + 8.0 * k > area.y + area.h {
                break;
            }
            overlay.text((area.x + 9.0 * k, y), k, INK, &told);
            y += 11.0 * k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(card: &Card, age: f32) -> Overlay {
        let mut overlay = Overlay::default();
        let area = Rect {
            x: 100.0,
            y: 50.0,
            w: 500.0,
            h: 400.0,
        };
        let faces = |look: Look| (look != Look::One(9)).then_some(7);
        draw(&mut overlay, card, area, 1.5, age, [200, 100, 50], &faces);
        overlay
    }

    /// Every card there is, each with more and with less in it.
    fn cards() -> Vec<Card> {
        let who = |slot: u32| (slot, format!("dwarf{slot}"));
        let step = |kind: u32, known: bool| Step {
            look: Look::Kind(kind),
            name: "a thing".into(),
            known,
        };
        let told = |text: &str| text.to_string();
        vec![
            Card::Focus {
                title: "closer".into(),
                look: Look::Kind(3),
                name: "a thing of a long name".into(),
                facts: (0..14)
                    .map(|at| {
                        (
                            format!("fact {at}"),
                            told("told of in rather many words, all in all"),
                        )
                    })
                    .collect(),
            },
            Card::Estate {
                who: 1,
                title: "owns".into(),
                standing: "one of the rich".into(),
                rank: (1, 6),
                total: 90,
                rows: vec![
                    (None, "2 rooms".into(), 60),
                    (
                        Some(Look::Kind(3)),
                        "a crown of a name too long to be told of here in full at all".into(),
                        30,
                    ),
                ],
            },
            Card::Fight {
                title: "fight".into(),
                pair: [who(1), who(2)],
                struck: [5, 3],
                harm: [40, 0],
                labels: ["blows".into(), "harm".into()],
            },
            Card::Sides {
                title: "sides".into(),
                sides: [
                    vec![(1, told("dwarf1"), false)],
                    (2..20)
                        .map(|it| (it, format!("dwarf{it}"), it > 4))
                        .collect(),
                ],
            },
            Card::Deal {
                title: "a deal".into(),
                pair: [who(1), who(9)],
                gives: [
                    (Look::Kind(2), "3 coins".into()),
                    (
                        Look::Kind(4),
                        "a hammer of so long a name that it is cut".into(),
                    ),
                ],
            },
            Card::Choice {
                who: 1,
                title: "why".into(),
                wants: vec![("drink".into(), 500), ("work".into(), -20)],
            },
            Card::Figures {
                title: "figures".into(),
                rows: (0..5)
                    .map(|at| (format!("figure {at}"), at * 900))
                    .collect(),
            },
            Card::Figures {
                title: "few".into(),
                rows: vec![("one".into(), 1)],
            },
            Card::Advert {
                title: "advert".into(),
                big: "DIG YOUR OWN STORY".into(),
                small: "Now.".into(),
                looks: vec![Look::One(1), Look::One(9), Look::Kind(2)],
            },
            Card::Graph {
                title: "a long title that does not fit in the head of so small a card".into(),
                values: vec![5, 9, -4, 7, 30],
                minutes: 4,
                leap: Some((1, 2)),
                share: true,
            },
            Card::Graph {
                title: "nothing".into(),
                values: vec![],
                minutes: 0,
                leap: None,
                share: false,
            },
            Card::Bars {
                title: "bars".into(),
                bars: vec![("a".into(), 5, Some(1)), ("b".into(), -9, None)],
            },
            Card::Tree {
                title: "tree".into(),
                above: vec![who(1), who(2)],
                pair: vec![who(3), who(4)],
                below: vec![(5, "x".into(), 2), (9, "y".into(), 0)],
                dead: vec![1, 3, 9],
            },
            Card::Tree {
                title: "alone".into(),
                above: vec![],
                pair: vec![who(3)],
                below: vec![(5, "x".into(), 0)],
                dead: vec![],
            },
            Card::Web {
                title: "web".into(),
                nodes: vec![who(1), who(2), who(3)],
                links: vec![(1, 2, -500), (2, 1, 300), (3, 77, 100)],
            },
            Card::List {
                title: "list".into(),
                rows: vec![("now".into(), "a deed".into()), ("then".into(), "b".into())],
            },
            Card::Shelves {
                title: "shelves".into(),
                shelves: vec![
                    Shelf {
                        name: "food".into(),
                        count: 40,
                        change: 3,
                        kinds: (0..30).map(|kind| (kind, 12)).collect(),
                    },
                    Shelf {
                        name: "stone".into(),
                        count: 1,
                        change: -3,
                        kinds: vec![(3, 1)],
                    },
                    Shelf {
                        name: "wood".into(),
                        count: 1,
                        change: 0,
                        kinds: vec![],
                    },
                ],
            },
            Card::Whole {
                title: "whole".into(),
                parts: vec![("about".into(), 3), ("put away".into(), 1)],
            },
            Card::Moves {
                title: "moves".into(),
                moves: vec![
                    (1, "ale".into(), 5),
                    (
                        2,
                        "a thing with a name far too long to be told in full here".into(),
                        -9,
                    ),
                ],
            },
            Card::Kit {
                who: 1,
                title: "kit".into(),
                bags: vec![
                    Bag {
                        name: "hand".into(),
                        kind: None,
                        worn: Some(90),
                        room: 0,
                        inside: vec![(4, 1)],
                    },
                    Bag {
                        name: "pack".into(),
                        kind: Some(5),
                        worn: None,
                        room: 8,
                        inside: (0..40).map(|kind| (kind, 2)).collect(),
                    },
                ],
            },
            Card::Body {
                who: 1,
                title: "body".into(),
                needs: vec![
                    ("food".into(), 20),
                    ("water".into(), 50),
                    ("sleep".into(), 90),
                ],
                parts: vec![("leg".into(), 40, "cut".into())],
            },
            Card::Body {
                who: 1,
                title: "body".into(),
                needs: vec![],
                parts: vec![],
            },
            Card::Thread {
                title: "thread".into(),
                pair: [who(1), who(2)],
                rows: vec![
                    ("now".into(), "a row".into(), false),
                    ("then".into(), "a gift".into(), true),
                ],
                warmth: (-300, 200),
            },
            Card::Laws {
                title: "laws".into(),
                offices: vec![("judge".into(), 1, "Dorna".into())],
                laws: vec![
                    ("tax".into(), "20%".into(), 5),
                    ("rent".into(), "1%".into(), -5),
                    ("fine".into(), "0%".into(), 0),
                ],
            },
            Card::Vote {
                title: "vote".into(),
                runs: vec![
                    (1, "Dorna".into(), (2..60).collect()),
                    (2, "Brakk".into(), vec![1]),
                ],
                holder: Some(1),
            },
            Card::Path {
                title: "path".into(),
                takes: vec![step(1, true), step(2, false)],
                middle: step(3, true),
                gives: vec![step(4, false)],
                done: (3, 40),
            },
            Card::Path {
                title: "path".into(),
                // Two columns of them (D-583).
                takes: (0..6).map(|at| step(at, at % 2 == 0)).collect(),
                middle: step(3, true),
                gives: vec![step(4, false)],
                done: (3, 40),
            },
            Card::Path {
                title: "path".into(),
                takes: vec![],
                middle: step(9, false),
                gives: vec![],
                done: (0, 0),
            },
            Card::Search {
                title: "search".into(),
                search: Search {
                    seen: vec![((4, 4), 0), ((3, 4), 10)],
                    tried: 9,
                    gates: vec![],
                    way: vec![(3, 4), (4, 4)],
                },
            },
            Card::Mind {
                title: "mind".into(),
                mind: Mind {
                    who: 1,
                    rules: 9,
                    senses: 12,
                    wires: (0..9).map(|at| (at, at + 2)).collect(),
                    wants: vec![(3, "drink".into(), 70), (4, "work".into(), -5)],
                },
            },
            Card::Tick {
                title: "tick".into(),
                tick: 99,
                systems: (0..20)
                    .map(|at| (format!("system{at}"), vec![true, at % 2 == 0]))
                    .collect(),
            },
            Card::Ports {
                title: "ports".into(),
                ports: vec![
                    ("data".into(), vec!["disk".into(), "web".into()]),
                    ("saves".into(), vec!["disk".into()]),
                    ("compute".into(), vec!["gpu".into()]),
                ],
            },
            Card::Profile {
                who: 1,
                name: "Dorna".into(),
                role: "miner".into(),
                fares: -400,
                lines: vec![
                    (false, "is tired ".repeat(250)),
                    (true, "has a friend".into()),
                ],
            },
        ]
    }

    #[test]
    fn each_picture_draws_itself_little_by_little() {
        for card in cards() {
            assert!(drawn(&card, -0.1).quads().is_empty(), "{card:?}");
            let (early, late) = (drawn(&card, 0.3), drawn(&card, 9.0));
            assert!(!early.quads().is_empty() && !late.quads().is_empty());
            let nothing = matches!(&card, Card::Graph { values, .. } if values.is_empty());
            assert!(
                nothing || late.quads().len() > early.quads().len(),
                "{card:?}"
            );
        }
    }

    #[test]
    fn what_pops_up_is_too_large_a_moment_and_settles() {
        assert_eq!(popped(0.0, 1.0), 0.0);
        let most = (0..40)
            .map(|at| popped(at as f32 * 0.01, 0.0))
            .fold(0.0, f32::max);
        assert!(most > 1.05, "{most}");
        assert!((popped(5.0, 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn what_changed_since_it_was_last_shown_is_along_the_foot() {
        // D-565.
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 200.0,
        };
        let mut overlay = Overlay::default();
        let none = Since::default();
        assert_eq!(since(&mut overlay, &none, area, 1.0, 5.0), area);
        assert!(overlay.quads().is_empty());
        let many = Since {
            ago: "a minute ago".into(),
            by: vec![
                ("wood".into(), 5),
                ("stone".into(), -3),
                ("x".repeat(90), 1),
            ],
            sign: "",
        };
        let count = |age: f32| {
            let mut overlay = Overlay::default();
            let left = since(&mut overlay, &many, area, 1.0, age);
            assert!(left.h < area.h);
            overlay.quads().len()
        };
        // It comes, then a change after another, and none it has no room for.
        assert!(count(1.5) < count(1.85) && count(1.85) < count(2.2));
        assert_eq!(count(2.2), count(9.0));
        // What is told apart is of the same picture, whatever is in it.
        let figures = |card: &Card| (card.same(), card.figures());
        let cards = cards();
        let told = cards.iter().filter(|card| !figures(card).1.is_empty());
        assert!(told.count() >= 7);
        let estate = |total: i64| Card::Estate {
            who: 1,
            title: "owns".into(),
            standing: String::new(),
            rank: (0, 1),
            total,
            rows: Vec::new(),
        };
        let (one, other) = (figures(&estate(4)), figures(&estate(9)));
        assert!(one.0 == other.0 && one.1 != other.1);
    }

    #[test]
    fn a_picture_is_as_high_as_what_is_in_it_asks_for() {
        // D-570.
        let bars = |many: usize| Card::Bars {
            title: "bars".into(),
            bars: vec![("a".into(), 5, None); many],
        };
        assert!(bars(6).high(300.0, 1.0) > bars(2).high(300.0, 1.0) * 2.0);
        assert_eq!(bars(3).high(300.0, 2.0), bars(3).high(300.0, 1.0) * 2.0);
        for card in cards() {
            let high = card.high(400.0, 1.0);
            assert!((50.0..700.0).contains(&high), "{high}: {card:?}");
        }
    }

    #[test]
    fn a_workshop_is_drawn_whole_of_its_pieces_and_a_thing_of_its_one_tile() {
        let drawn = |look: Look, pieces: usize| {
            let mut overlay = Overlay::default();
            let faces = |look: Look| match look {
                Look::Piece(_, nth) => (nth < pieces).then_some(nth as u16),
                _ => Some(99),
            };
            pictured(&mut overlay, &faces, look, (10.0, 20.0), 90.0);
            let quads = overlay.quads().iter();
            quads
                .map(|it| (it.tile.unwrap(), it.at, it.size.0))
                .collect::<Vec<_>>()
        };
        let whole = drawn(Look::Shop(3), 9);
        assert_eq!(whole.len(), 9);
        assert_eq!(whole[0], (0, (10.0, 20.0), 30.0));
        assert_eq!(whole[5], (5, (70.0, 50.0), 30.0));
        // One with no pieces, and anything else, is a tile.
        assert_eq!(drawn(Look::Shop(3), 0), [(99, (10.0, 20.0), 90.0)]);
        assert_eq!(drawn(Look::Kind(3), 9), [(99, (10.0, 20.0), 90.0)]);
    }
}
