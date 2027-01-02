//! Panels laid out to fit any screen (D-94).
//!
//! A [`Panel`] is a title and lines of text. [`lay`] places it on a
//! screen of any size, so that none of it is ever out of reach: on a
//! wide screen at the right, on a tall one along the bottom, never wider
//! or taller than the screen allows. Text is drawn larger on a larger
//! screen, wraps to the panel's width, and what does not fit scrolls,
//! with a bar to show where. [`respond`] answers input over a panel:
//! the wheel and a drag scroll it, a click on its close box closes it,
//! and any of it over the panel is the panel's, not the world's.
//!
//! Nothing here draws: a laid panel is a list of [`Paint`]s, boxes and
//! text in screen pixels, for a renderer to draw in a font whose glyphs
//! are [`CELL`] pixels at a scale of one.
#![forbid(unsafe_code)]

/// A glyph's cell in pixels at a scale of one.
pub const CELL: (f32, f32) = (6.0, 8.0);

/// The fewest pixels of screen, on its shorter side, for each step up in
/// scale.
const STEP: f32 = 360.0;
/// How much larger all is drawn on a screen wider than high, a desk's, looked
/// at from farther off than a phone (D-544).
const WIDE: f32 = 1.3;
/// The largest scale.
const LARGEST: f32 = 4.0;
/// The most a panel takes of a wide screen's width, or a tall one's
/// height.
const SHARE: f32 = 0.5;
/// The widest a panel wants to be, in characters.
const COLUMNS: f32 = 34.0;
/// A wheel line, in rows.
const WHEEL: f32 = 3.0;

const BACKGROUND: [u8; 4] = [18, 18, 26, 235];
const TITLE: [u8; 4] = [40, 36, 56, 255];
const HEADING: [u8; 4] = [240, 200, 90, 255];
const TEXT: [u8; 4] = [230, 230, 225, 255];
const BAR: [u8; 4] = [90, 90, 110, 255];
const LINK: [u8; 4] = [130, 200, 250, 255];
const STATUS: [u8; 4] = [18, 18, 26, 215];
/// A tab not shown, and the one shown (D-291).
const TAB: [u8; 4] = [44, 44, 60, 255];
const TAB_SHOWN: [u8; 4] = [80, 66, 30, 255];
/// A gauge's empty track, and its fill when high, middling and low.
const TRACK: [u8; 4] = [48, 48, 60, 255];
const HIGH: [u8; 4] = [96, 186, 96, 255];
const MIDDLING: [u8; 4] = [220, 176, 60, 255];
const LOW: [u8; 4] = [214, 80, 64, 255];
/// The most columns a gauge's label takes, those its bar takes, and those
/// between a gauge and the next beside it (D-481).
const LABEL: usize = 8;
const LONGEST: usize = 8;
const APART: usize = 2;

/// A box on screen, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub w: f32,
    /// Its height.
    pub h: f32,
}

impl Rect {
    /// Whether the pixel `at` is in it.
    #[must_use]
    pub fn contains(&self, at: (f32, f32)) -> bool {
        (self.x..self.x + self.w).contains(&at.0) && (self.y..self.y + self.h).contains(&at.1)
    }
}

/// What to draw: a solid box, or text from its top left.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// A box of one color.
    Fill {
        /// Where.
        rect: Rect,
        /// Red, green, blue and opacity, sRGB.
        color: [u8; 4],
    },
    /// A line of text.
    Text {
        /// Its top left corner.
        at: (f32, f32),
        /// Pixels for each pixel of the font.
        scale: f32,
        /// Its color.
        color: [u8; 4],
        /// What it says.
        text: String,
    },
}

/// A line of a panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    /// The head of a part, set apart above.
    Heading(String),
    /// Text, wrapped to the panel's width.
    Text(String),
    /// Text that leads somewhere when clicked: to what the number says
    /// (D-146).
    Link(String, usize),
    /// Tabs, each a word, and the one shown: a click on one answers
    /// [`Response::Tab`] (D-291).
    Tabs(Vec<String>, usize),
    /// A bar filled `fill` thousandths of the way, after its label and
    /// before its note (D-291).
    Gauge {
        /// What it measures.
        label: String,
        /// How full, in thousandths.
        fill: u16,
        /// What follows it.
        note: String,
    },
}

/// Which side of the screen a panel keeps to, on a screen wider than
/// tall; on one taller than wide, the bottom or the top (D-146).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// The right, or the bottom.
    #[default]
    Right,
    /// The left, or the top.
    Left,
}

/// A panel: its title, its lines, and where it keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    /// What it is about.
    pub title: String,
    /// Its lines.
    pub items: Vec<Item>,
    /// Where it keeps.
    pub side: Side,
}

/// How far a panel is scrolled: the first row shown, and what a drag has
/// moved toward the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    /// The first row shown.
    pub row: usize,
    /// Pixels dragged and not yet a whole row.
    pub carry: f32,
}

/// A panel laid out on one screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// All of it.
    pub frame: Rect,
    /// Its close box.
    pub close: Rect,
    /// Where its rows are shown.
    pub body: Rect,
    /// Its rows, wrapped, as many as there are.
    pub rows: usize,
    /// How many rows the body shows.
    pub shown: usize,
    /// A row's height, in pixels.
    pub row: f32,
    /// Where each row leads, if anywhere, every row in turn (D-146).
    pub links: Vec<Option<usize>>,
    /// Each tab: its row, its first column and the column past its last,
    /// and which tab it is (D-291).
    pub tabs: Vec<(usize, usize, usize, usize)>,
    /// A character's width, in pixels.
    pub cell: f32,
    /// The first row shown, as it was scrolled.
    pub first: usize,
    /// What to draw.
    pub paints: Vec<Paint>,
}

/// The screen's pixels to one of its points (the browser's device pixel
/// ratio), as `f32` bits; 0 for one (D-432).
static DENSITY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether the screen is pressed with a finger (D-471).
static TOUCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The least scale of text on a screen pressed with a finger, in points
/// to a pixel of the font (D-471): a phone is held no nearer than its
/// text of one point asks for.
const TOUCH_SCALE: f32 = 1.4;

/// Sets whether the screen is pressed with a finger (D-471): its text is
/// larger, and its tabs, its links and a panel's close box are as tall as
/// a finger wants.
pub fn set_touch(touch: bool) {
    TOUCH.store(touch, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the screen is pressed with a finger, as [`set_touch`] said.
#[must_use]
pub fn touch() -> bool {
    TOUCH.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets how many of the screen's pixels make one of its points (D-432):
/// text and what is pressed are sized in points, so that a dense phone
/// screen shows them as large as any other.
pub fn set_density(pixels_per_point: f32) {
    let density = if pixels_per_point.is_finite() && pixels_per_point >= 1.0 {
        pixels_per_point
    } else {
        1.0
    };
    DENSITY.store(density.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The density [`set_density`] set, one if none.
#[must_use]
pub fn density() -> f32 {
    match DENSITY.load(std::sync::atomic::Ordering::Relaxed) {
        0 => 1.0,
        bits => f32::from_bits(bits),
    }
}

/// How many hundredths as large as it would be all is drawn, as whoever looks at it
/// asked for (D-625); 0 for as it would be.
static LARGER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Has all panels and their text drawn `hundredths` of as large as they would be
/// (D-625).
pub fn set_larger(hundredths: u32) {
    LARGER.store(hundredths, std::sync::atomic::Ordering::Relaxed);
}

/// How many times as large as it would be all is drawn, as [`set_larger`] said.
#[must_use]
pub fn larger() -> f32 {
    match LARGER.load(std::sync::atomic::Ordering::Relaxed) {
        0 => 1.0,
        hundredths => hundredths as f32 / 100.0,
    }
}

/// `scale` in whole pixels, sharper, but as it is where another size is asked for:
/// rounded, a little larger was as large as before.
fn whole(scale: f32) -> f32 {
    if (larger() - 1.0).abs() < f32::EPSILON {
        scale.round()
    } else {
        scale
    }
}

/// How large the font is drawn, of the size of what it is in (D-473).
pub const FONT: f32 = 0.85;

/// How large text is drawn on a screen of `screen` pixels, in pixels to
/// one of the font: `FONT` of [`unit`], and no smaller than one, where its
/// strokes would fade.
#[must_use]
pub fn scale(screen: (f32, f32)) -> f32 {
    let scale = unit(screen) * FONT;
    // Whole pixels on a phone, whose text is the smallest: sharper.
    let scale = if touch() { whole(scale) } else { scale };
    scale.max(1.0)
}

/// How large what is not text, an inventory's boxes, is drawn on a
/// screen of `screen` pixels: one step up for every few hundred points of
/// its shorter side, so that it reads alike on a phone and a large
/// monitor (D-432).
#[must_use]
pub fn unit(screen: (f32, f32)) -> f32 {
    let density = density();
    let steps = (screen.0.min(screen.1) / density / STEP)
        .floor()
        .clamp(1.0, LARGEST);
    if touch() {
        // Whole pixels, so that every glyph is as sharp as another.
        return whole(steps.max(TOUCH_SCALE) * density * larger()).max(1.0);
    }
    let steps = if screen.0 > screen.1 {
        steps * WIDE
    } else {
        steps
    };
    steps * density * larger()
}

/// How many cells `character` is wide: one, or two if it is Chinese, Japanese or
/// Korean, or made to go with them (D-605).
#[must_use]
pub fn across(character: char) -> usize {
    let doubled = matches!(u32::from(character),
        0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0xffe0..=0xffe6 | 0x20000..=0x3fffd);
    1 + usize::from(doubled)
}

/// How many cells `text` is wide.
#[must_use]
pub fn cells(text: &str) -> usize {
    text.chars().map(across).sum()
}

/// As much of `text` as there is room for in `columns` cells.
#[must_use]
pub fn cut(text: &str, columns: usize) -> String {
    let mut left = columns;
    let fits = text.chars().take_while(|it| {
        let wide = across(*it);
        let fits = wide <= left;
        left = left.saturating_sub(wide);
        fits
    });
    fits.collect()
}

/// `text` and as many spaces as make it `columns` cells wide.
fn padded(text: &str, columns: usize) -> String {
    format!("{text}{}", " ".repeat(columns.saturating_sub(cells(text))))
}

/// `text` broken into lines of at most `columns` cells, at spaces
/// where it can be, and within words where it must; text set in by
/// spaces stays set in on every line, while there is room.
#[must_use]
pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let body = text.trim_start_matches(' ');
    let indent = (text.len() - body.len()).min(columns - 1);
    if indent > 0 {
        let pad = " ".repeat(indent);
        return wrap(body, columns - indent)
            .into_iter()
            .map(|line| format!("{pad}{line}"))
            .collect();
    }
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        let length = cells(&line);
        let own: usize = word.iter().copied().map(across).sum();
        let fits = length + usize::from(length > 0) + own <= columns;
        if !fits && length > 0 {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        // A word longer than a line goes on as many as it needs.
        let mut left = own;
        while cells(&line) + left > columns {
            let (mut room, mut many) = (columns - cells(&line), 0);
            while let Some(wide) = word
                .get(many)
                .map(|it| across(*it))
                .filter(|it| *it <= room)
            {
                (room, many) = (room - wide, many + 1);
            }
            // One wider than a line is on one of its own.
            let many = many.max(usize::from(line.is_empty()));
            left -= word[..many].iter().copied().map(across).sum::<usize>();
            line.extend(word.drain(..many));
            lines.push(std::mem::take(&mut line));
        }
        line.extend(word);
    }
    lines.push(line);
    lines
}

/// How a row is drawn: heading a part, text, a link to somewhere, tabs
/// (each its first column, the column past its last, and which, and the
/// one shown), or a gauge (its bar's first column and the one past its
/// last, and how full).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Style {
    Heading,
    Text,
    Link(usize),
    Tabs(Vec<(usize, usize, usize)>, usize),
    /// Each bar: its first column, the one past its last, and how full.
    Gauges(Vec<(usize, usize, u16)>),
}

/// Tabs laid in rows of at most `columns`, each word set apart by a
/// space either side.
fn tab_rows(tabs: &[String], shown: usize, columns: usize) -> Vec<(String, Style)> {
    let mut rows = Vec::new();
    let (mut text, mut spans) = (String::new(), Vec::new());
    for (index, tab) in tabs.iter().enumerate() {
        let word = cut(tab, columns.saturating_sub(2));
        let width = cells(&word) + 2;
        let at = cells(&text);
        if at > 0 && at + 1 + width > columns {
            rows.push((
                std::mem::take(&mut text),
                Style::Tabs(std::mem::take(&mut spans), shown),
            ));
        }
        if !text.is_empty() {
            text.push(' ');
        }
        let first = cells(&text);
        text.push_str(&format!(" {word} "));
        spans.push((first, first + width, index));
    }
    rows.push((text, Style::Tabs(spans, shown)));
    // Pressed with a finger, each row of tabs three times as tall: a
    // blank row either side of it, of the same tabs (D-440, D-473).
    if touch() {
        rows = rows
            .into_iter()
            .flat_map(|(text, style)| {
                let blank = " ".repeat(cells(&text));
                [
                    (blank.clone(), style.clone()),
                    (text, style.clone()),
                    (blank, style),
                ]
            })
            .collect();
    }
    rows
}

/// Gauges, each its label, how full and its note, side by side in columns
/// as many as `columns` have room for (D-481): a label, its bar, and the
/// note after it, over the columns beside it as far as it needs; one with
/// no room for its note has it on the rows under it.
fn gauge_rows(gauges: &[(&String, u16, &String)], columns: usize) -> Vec<(String, Style)> {
    let widest = gauges.iter().map(|(label, ..)| cells(label)).max();
    let lead = (widest.unwrap_or(0).min(LABEL) + 1).min(columns);
    let slot = (lead + LONGEST).min(columns);
    let mut rows = Vec::new();
    let (mut text, mut bars) = (String::new(), Vec::new());
    for (label, fill, note) in gauges {
        let note_width = cells(note);
        let whole = slot + note_width + usize::from(note_width > 0);
        let fits = whole <= columns;
        // The next column free.
        let used = cells(&text);
        let mut at = (used + APART).div_ceil(slot + APART) * (slot + APART);
        if used == 0 || !fits || at + whole > columns {
            if used > 0 {
                let bars = std::mem::take(&mut bars);
                rows.push((std::mem::take(&mut text), Style::Gauges(bars)));
            }
            at = 0;
        }
        let label = cut(label, lead.saturating_sub(1));
        text = padded(&text, at) + &padded(&label, slot);
        bars.push((at + lead, at + slot, *fill));
        if fits && note_width > 0 {
            text = format!("{text} {note}");
        }
        if !fits {
            let under = format!("{}{note}", " ".repeat(lead.min(columns - 1)));
            let bars = std::mem::take(&mut bars);
            rows.push((std::mem::take(&mut text), Style::Gauges(bars)));
            rows.extend(
                wrap(&under, columns)
                    .into_iter()
                    .map(|line| (line, Style::Text)),
            );
        }
    }
    if !text.is_empty() {
        rows.push((text, Style::Gauges(bars)));
    }
    rows
}

/// One row of a panel's body: its text and how it is drawn; a blank row
/// sets a heading apart.
fn rows(items: &[Item], columns: usize) -> Vec<(String, Style)> {
    let mut rows = Vec::new();
    let mut gauges = Vec::new();
    for item in items {
        if !matches!(item, Item::Gauge { .. }) {
            rows.extend(gauge_rows(&std::mem::take(&mut gauges), columns));
        }
        let (text, style) = match item {
            Item::Heading(text) => {
                if !rows.is_empty() {
                    rows.push((String::new(), Style::Text));
                }
                (text, Style::Heading)
            }
            Item::Text(text) => (text, Style::Text),
            Item::Link(text, to) => (text, Style::Link(*to)),
            Item::Tabs(tabs, shown) => {
                rows.extend(tab_rows(tabs, *shown, columns));
                continue;
            }
            // Those one after another laid out together, below.
            Item::Gauge { label, fill, note } => {
                gauges.push((label, (*fill).min(1000), note));
                continue;
            }
        };
        // A link pressed with a finger as tall as tabs are (D-471).
        let blank = || (touch() && matches!(style, Style::Link(_))).then(String::new);
        let lines = blank()
            .into_iter()
            .chain(wrap(text, columns))
            .chain(blank());
        rows.extend(lines.map(|line| (line, style.clone())));
    }
    rows.extend(gauge_rows(&gauges, columns));
    rows
}

/// `panel` laid out on a screen of `screen` pixels, scrolled as far as
/// `scroll` says, which is kept within what there is to scroll.
#[must_use]
pub fn lay(panel: &Panel, screen: (f32, f32), scroll: &mut Scroll) -> Laid {
    let area = Rect {
        x: 0.0,
        y: 0.0,
        w: screen.0,
        h: screen.1,
    };
    lay_in(panel, area, screen, scroll)
}

/// `panel` laid out within `area` of a screen of `screen` pixels, as
/// [`lay`] lays it on the whole screen (D-146).
#[must_use]
pub fn lay_in(panel: &Panel, area: Rect, screen: (f32, f32), scroll: &mut Scroll) -> Laid {
    let scale = scale(screen);
    let left = panel.side == Side::Left;
    let origin = (area.x, area.y);
    let screen = (area.w, area.h);
    let (cell, row) = (CELL.0 * scale, (CELL.1 + 3.0) * scale);
    let margin = 4.0 * scale;
    let wide = screen.0 >= screen.1;
    // A wide screen keeps it at the right; a tall one along the bottom.
    let width = if wide {
        (COLUMNS * cell + margin * 2.0).min(screen.0 * SHARE)
    } else {
        screen.0 - margin * 2.0
    }
    .max(0.0);
    // On a screen too small for even one character, no text at all.
    let columns = ((width - margin * 2.0) / cell).floor().max(0.0) as usize;
    let body_rows = if columns == 0 {
        Vec::new()
    } else {
        rows(&panel.items, columns)
    };
    // A finger's title bar, with the close box, taller (D-471).
    let title_height = if touch() { row * 2.9 } else { row + margin };
    let wanted = title_height + row * body_rows.len() as f32 + margin * 2.0;
    let most = if wide {
        screen.1 - margin * 2.0
    } else {
        screen.1 * SHARE
    }
    .max(0.0);
    let height = wanted.min(most);
    let frame = Rect {
        x: origin.0
            + if wide && left {
                margin
            } else {
                screen.0 - width - margin
            },
        y: origin.1
            + if wide || left {
                margin
            } else {
                screen.1 - height - margin
            },
        w: width,
        h: height,
    }
    .clamped(origin, screen);
    let body = Rect {
        x: frame.x + margin,
        y: frame.y + title_height + margin,
        w: frame.w - margin * 2.0,
        h: (frame.h - title_height - margin * 2.0).max(0.0),
    };
    let shown = (body.h / row).floor() as usize;
    scroll.row = scroll.row.min(body_rows.len().saturating_sub(shown));
    let side = if touch() { title_height } else { row };
    let close = Rect {
        x: frame.x + frame.w - side,
        y: frame.y,
        w: side,
        h: side,
    };
    // The title's text, in the middle of a taller bar.
    let inset = if touch() {
        (title_height - CELL.1 * scale) / 2.0
    } else {
        margin / 2.0
    };
    let mut paints = vec![
        Paint::Fill {
            rect: frame,
            color: BACKGROUND,
        },
        Paint::Fill {
            rect: Rect {
                h: title_height.min(frame.h),
                ..frame
            },
            color: TITLE,
        },
    ];
    let title_columns = ((frame.w - side - margin * 2.0) / cell).floor().max(0.0) as usize;
    paints.push(Paint::Text {
        at: (frame.x + margin, frame.y + inset),
        scale,
        color: HEADING,
        text: shortened(&panel.title, title_columns),
    });
    if frame.w >= side + margin * 2.0 && frame.h >= side {
        paints.push(Paint::Text {
            at: (close.x + (side - cell) / 2.0, close.y + inset),
            scale,
            color: TEXT,
            text: "x".into(),
        });
    }
    // The rows' text over all their boxes: a taller row's text lies over
    // the box of the row under it too.
    let mut texts = Vec::new();
    for (index, (text, style)) in body_rows.iter().skip(scroll.row).take(shown).enumerate() {
        let top = body.y + row * index as f32;
        let span = |first: usize, past: usize, inset: f32| Rect {
            x: body.x + cell * first as f32,
            y: top + inset,
            w: cell * (past - first) as f32,
            h: row - inset * 2.0,
        };
        match style {
            Style::Tabs(tabs, chosen) => {
                for &(first, past, which) in tabs {
                    paints.push(Paint::Fill {
                        rect: span(first, past, 0.0),
                        color: if which == *chosen { TAB_SHOWN } else { TAB },
                    });
                }
            }
            Style::Gauges(bars) => {
                for &(first, past, fill) in bars.iter().filter(|(first, past, _)| past > first) {
                    let track = span(first, past, scale * 2.0);
                    let fill = f32::from(fill) / 1000.0;
                    paints.push(Paint::Fill {
                        rect: track,
                        color: TRACK,
                    });
                    if fill > 0.0 {
                        paints.push(Paint::Fill {
                            rect: Rect {
                                w: (track.w * fill).max(scale),
                                ..track
                            },
                            color: match fill {
                                f if f < 0.25 => LOW,
                                f if f < 0.5 => MIDDLING,
                                _ => HIGH,
                            },
                        });
                    }
                }
            }
            _ => {}
        }
        texts.push(Paint::Text {
            at: (body.x, top),
            scale,
            color: match style {
                Style::Heading | Style::Tabs(..) => HEADING,
                Style::Text | Style::Gauges(..) => TEXT,
                Style::Link(_) => LINK,
            },
            text: text.clone(),
        });
    }
    paints.append(&mut texts);
    // Where the rows shown are among all of them.
    if body_rows.len() > shown && shown > 0 {
        let total = body_rows.len() as f32;
        let track = Rect {
            x: frame.x + frame.w - margin,
            w: margin / 2.0,
            ..body
        };
        paints.push(Paint::Fill {
            rect: Rect {
                y: track.y + track.h * scroll.row as f32 / total,
                h: track.h * shown as f32 / total,
                ..track
            },
            color: BAR,
        });
    }
    // Empty text draws nothing, wherever it would be.
    paints.retain(|paint| !matches!(paint, Paint::Text { text, .. } if text.is_empty()));
    let links = body_rows
        .iter()
        .map(|(_, style)| match style {
            Style::Link(to) => Some(*to),
            _ => None,
        })
        .collect();
    let tabs = body_rows
        .iter()
        .enumerate()
        .flat_map(|(at, (_, style))| match style {
            Style::Tabs(tabs, _) => tabs
                .iter()
                .map(|&(first, past, which)| (at, first, past, which))
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    Laid {
        frame,
        close,
        body,
        rows: body_rows.len(),
        shown,
        row,
        links,
        tabs,
        cell,
        first: scroll.row,
        paints,
    }
}

/// Where the link under the pixel `at` of `laid` leads, if one is there:
/// to show what it names before it is clicked (D-291).
#[must_use]
pub fn link_at(laid: &Laid, at: (f32, f32)) -> Option<usize> {
    if !laid.body.contains(at) || laid.row <= 0.0 {
        return None;
    }
    let row = ((at.1 - laid.body.y) / laid.row).floor() as usize + laid.first;
    laid.links.get(row).copied().flatten()
}

impl Rect {
    /// The part of it within the area from `origin` of `size` pixels.
    fn clamped(self, origin: (f32, f32), size: (f32, f32)) -> Self {
        let (right, bottom) = (origin.0 + size.0, origin.1 + size.1);
        let x = self.x.clamp(origin.0, right);
        let y = self.y.clamp(origin.1, bottom);
        Self {
            x,
            y,
            w: self.w.min(right - x),
            h: self.h.min(bottom - y),
        }
    }
}

/// `items` in lines of at most `columns`, set apart in each.
fn flowed(items: &[String], columns: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for item in items {
        match lines.last_mut() {
            Some(line) if cells(line) + 3 + cells(item) <= columns => {
                line.push_str("   ");
                line.push_str(item);
            }
            _ => lines.push(item.clone()),
        }
    }
    lines
}

/// A bar along the top of a screen of `screen` pixels, of `items` set
/// apart, cut to fit; and how tall it is (D-146). On a screen taller than
/// wide, or pressed with a finger, on as many lines as they need (D-471): on a phone all but the
/// first two or three were cut off.
#[must_use]
pub fn bar(items: &[String], screen: (f32, f32)) -> (Vec<Paint>, f32) {
    let scale = scale(screen);
    let (cell, row) = (CELL.0 * scale, (CELL.1 + 3.0) * scale);
    let margin = 4.0 * scale;
    let columns = ((screen.0 - margin * 2.0) / cell).floor().max(0.0) as usize;
    let lines = if screen.1 > screen.0 || touch() {
        flowed(items, columns)
    } else {
        vec![items.join("   ")]
    };
    let height = (row * lines.len().max(1) as f32 + margin).min(screen.1);
    let mut paints = vec![Paint::Fill {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: screen.0,
            h: height,
        },
        color: STATUS,
    }];
    for (index, line) in lines.iter().enumerate() {
        let text = shortened(line, columns);
        if !text.is_empty() {
            paints.push(Paint::Text {
                at: (margin, margin / 2.0 + row * index as f32),
                scale,
                color: TEXT,
                text,
            });
        }
    }
    (paints, height)
}

/// A small box of `lines` beside the pointer at `at`, kept on a screen
/// of `screen` pixels: the first line a heading (D-146).
#[must_use]
pub fn tip(lines: &[String], at: (f32, f32), screen: (f32, f32)) -> Vec<Paint> {
    let scale = scale(screen);
    let (cell, row) = (CELL.0 * scale, (CELL.1 + 3.0) * scale);
    let margin = 3.0 * scale;
    let longest = lines.iter().map(|line| cells(line)).max().unwrap_or(0);
    let columns = (((screen.0 - margin * 2.0) / cell).floor().max(0.0) as usize).min(longest);
    if columns == 0 {
        return Vec::new();
    }
    let size = (
        columns as f32 * cell + margin * 2.0,
        lines.len() as f32 * row + margin * 2.0,
    );
    // Below and right of the pointer, or above and left where there is no
    // room.
    let offset = 4.0 * scale;
    let x = if at.0 + offset + size.0 <= screen.0 {
        at.0 + offset
    } else {
        at.0 - offset - size.0
    };
    let y = if at.1 + offset + size.1 <= screen.1 {
        at.1 + offset
    } else {
        at.1 - offset - size.1
    };
    let rect = Rect {
        x: x.max(0.0),
        y: y.max(0.0),
        w: size.0,
        h: size.1,
    };
    let mut paints = vec![Paint::Fill {
        rect,
        color: BACKGROUND,
    }];
    for (index, line) in lines.iter().enumerate() {
        paints.push(Paint::Text {
            at: (rect.x + margin, rect.y + margin + row * index as f32),
            scale,
            color: if index == 0 { HEADING } else { TEXT },
            text: shortened(line, columns),
        });
    }
    paints
}

/// `text` cut to `columns` characters, with an ellipsis where it was
/// cut.
fn shortened(text: &str, columns: usize) -> String {
    if cells(text) <= columns {
        return text.into();
    }
    if columns < 4 {
        return cut(text, columns);
    }
    let kept = cut(text, columns - 3);
    format!("{kept}...")
}

/// Input as a panel takes it, in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The wheel, lines up positive, at a pixel.
    Wheel {
        /// Lines turned.
        lines: f32,
        /// Where the cursor is.
        at: (f32, f32),
    },
    /// A click.
    Click((f32, f32)),
    /// A drag by `by`, from `at`.
    Drag {
        /// How far.
        by: (f32, f32),
        /// Where the cursor was.
        at: (f32, f32),
    },
}

/// What a panel made of some input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    /// It was not over the panel.
    Ignored,
    /// The panel took it.
    Used,
    /// Its close box was clicked.
    Close,
    /// A row leading somewhere was clicked: where (D-146).
    Link(usize),
    /// A tab was clicked: which (D-291).
    Tab(usize),
}

/// What the panel `laid` makes of `event`, scrolling `scroll` if it is
/// the wheel or a drag over it.
pub fn respond(laid: &Laid, scroll: &mut Scroll, event: Event) -> Response {
    let most = laid.rows.saturating_sub(laid.shown);
    let by_rows = |scroll: &mut Scroll, rows: f32| {
        let row = (scroll.row as f32 + rows).round().clamp(0.0, most as f32);
        scroll.row = row as usize;
    };
    match event {
        Event::Wheel { at, .. } | Event::Click(at) | Event::Drag { at, .. }
            if !laid.frame.contains(at) =>
        {
            Response::Ignored
        }
        Event::Click(at) if laid.close.contains(at) => Response::Close,
        Event::Click(at) => {
            let row = if laid.body.contains(at) && laid.row > 0.0 {
                ((at.1 - laid.body.y) / laid.row).floor() as usize + scroll.row
            } else {
                usize::MAX
            };
            let column = ((at.0 - laid.body.x) / laid.cell.max(1.0)).floor() as usize;
            if let Some(&(_, _, _, which)) = laid
                .tabs
                .iter()
                .find(|&&(on, first, past, _)| on == row && (first..past).contains(&column))
            {
                return Response::Tab(which);
            }
            laid.links
                .get(row)
                .copied()
                .flatten()
                .map_or(Response::Used, Response::Link)
        }
        Event::Wheel { lines, .. } => {
            by_rows(scroll, -lines * WHEEL);
            Response::Used
        }
        Event::Drag { by, .. } => {
            // Dragging up shows what is below, as on a touch screen.
            scroll.carry -= by.1;
            let rows = (scroll.carry / laid.row).trunc();
            scroll.carry -= rows * laid.row;
            by_rows(scroll, rows);
            Response::Used
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{PoisonError, RwLock, RwLockReadGuard};

    /// Held to change the screen's density and touch, which are the whole
    /// process's, or, by many at once, for them to stay as they are.
    static SCREEN: RwLock<()> = RwLock::new(());

    fn still() -> RwLockReadGuard<'static, ()> {
        SCREEN.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn panel(lines: usize) -> Panel {
        let mut items = vec![Item::Heading("Vitals".into())];
        items.extend((0..lines).map(|i| Item::Text(format!("line {i}"))));
        items.push(Item::Heading("End".into()));
        Panel {
            title: "Dorna the very long-named miner of the deep".into(),
            items,
            ..Panel::default()
        }
    }

    /// Every paint of `laid` lies on the screen.
    fn on_screen(laid: &Laid, screen: (f32, f32)) {
        let inside = |rect: Rect| {
            rect.x >= 0.0
                && rect.y >= 0.0
                && rect.x + rect.w <= screen.0
                && rect.y + rect.h <= screen.1
        };
        for paint in &laid.paints {
            match paint {
                Paint::Fill { rect, .. } => assert!(inside(*rect), "{rect:?} on {screen:?}"),
                Paint::Text {
                    at, scale, text, ..
                } => {
                    let width = CELL.0 * scale * cells(text) as f32;
                    let rect = Rect {
                        x: at.0,
                        y: at.1,
                        w: width,
                        h: CELL.1 * scale,
                    };
                    assert!(inside(rect), "{text:?} at {rect:?} on {screen:?}");
                }
            }
        }
    }

    #[test]
    fn a_dense_screen_draws_in_points_and_one_touched_larger_and_its_tabs_and_links_three_rows_tall()
     {
        // The screen's own is the process's: no other test meanwhile.
        let _alone = SCREEN.write().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(unit((1000.0, 2000.0)), 2.0);
        set_density(3.0);
        // A phone 393 points across: a point a pixel of the font, as any
        // text on it (D-440).
        assert_eq!(unit((1179.0, 2556.0)), 3.0);
        // Its text a little smaller (D-473, D-605).
        assert!((scale((1179.0, 2556.0)) - 2.55).abs() < 1e-4);
        // A tablet 1,100 points across: three.
        assert_eq!(unit((3300.0, 4400.0)), 9.0);
        // Pressed with a finger, larger, in whole pixels (D-471).
        set_touch(true);
        assert_eq!(unit((1179.0, 2556.0)), 4.0);
        assert_eq!(scale((1179.0, 2556.0)), 3.0);
        assert_eq!(unit((3300.0, 4400.0)), 9.0, "large enough as it is");
        // Its tabs three rows tall, the word in the middle, all pressed.
        let laid = rows(&[Item::Tabs(vec!["Now".into(), "Mind".into()], 0)], 30);
        assert_eq!(laid.len(), 3);
        assert_eq!((laid[0].0.trim(), laid[2].0.trim()), ("", ""));
        assert_eq!(laid[0].1, laid[1].1);
        // A finger on the blank row presses the tab above it.
        let panel = Panel {
            title: "Dorna".into(),
            items: vec![Item::Tabs(vec!["Now".into(), "Mind".into()], 0)],
            ..Panel::default()
        };
        let mut scroll = Scroll::default();
        let laid = lay(&panel, (1179.0, 2556.0), &mut scroll);
        let &(on, first, _, which) = laid.tabs.iter().find(|tab| tab.0 == 1).unwrap();
        let at = (
            laid.body.x + laid.cell * (first as f32 + 1.0),
            laid.body.y + laid.row * (on as f32 + 0.5),
        );
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(at)),
            Response::Tab(which)
        );
        // A link too, and the close box as tall as the title's bar.
        let panel = Panel {
            title: "Dwarves".into(),
            items: vec![Item::Link("Dorna".into(), 7), Item::Text("plain".into())],
            ..Panel::default()
        };
        let laid = lay(&panel, (1179.0, 2556.0), &mut scroll);
        assert_eq!(laid.links, vec![Some(7), Some(7), Some(7), None]);
        on_screen(&laid, (1179.0, 2556.0));
        assert!(laid.close.w > 2.0 * laid.row && laid.close.h == laid.close.w);
        // Larger, or smaller, as asked for (D-625), by as much and not by whole steps.
        set_larger(110);
        assert!((unit((1179.0, 2556.0)) - 4.62).abs() < 1e-4);
        assert!((scale((1179.0, 2556.0)) - 4.62 * FONT).abs() < 1e-4);
        set_larger(100);
        set_touch(false);
        assert!(!touch());
        set_density(1.25);
        assert_eq!(unit((900.0, 1250.0)), 2.5);
        set_larger(80);
        assert_eq!(unit((900.0, 1250.0)), 2.0);
        set_larger(100);
        // On a desk's screen, wider than high, larger (D-544).
        assert_eq!(unit((1250.0, 900.0)), 2.5 * WIDE);
        set_density(f32::NAN);
        assert_eq!(scale((1000.0, 2000.0)), 1.7);
        set_density(0.5);
        assert_eq!(scale((360.0, 360.0)), 1.0);
    }

    #[test]
    fn text_grows_with_the_screen_and_wraps_at_spaces_or_within_words() {
        let _still = still();
        assert_eq!(
            [
                (240.0, 320.0),
                (720.0, 1280.0),
                (2160.0, 3840.0),
                (9000.0, 9000.0)
            ]
            .map(scale),
            [1.0, 1.7, 3.4, 3.4]
        );
        assert_eq!(wrap("a bb ccc", 4), vec!["a bb", "ccc"]);
        // One of Chinese or Japanese is as wide as two (D-605).
        assert_eq!(wrap("山山山 a", 4), vec!["山山", "山 a"]);
        assert_eq!(wrap("山", 1), vec!["山", ""]);
        assert_eq!(cells("a山"), 3);
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap("ab cdefgh", 4), vec!["ab", "cdef", "gh"]);
        assert_eq!(wrap("", 4), vec![""]);
        assert_eq!(wrap("  ab cd", 5), vec!["  ab", "  cd"]);
        assert_eq!(
            wrap("    ab", 2),
            vec![" a", " b"],
            "set in no further than leaves room"
        );
        assert_eq!(wrap("abc", 0), vec!["a", "b", "c"]);
        assert_eq!(shortened("abcdef", 5), "ab...");
        assert_eq!(shortened("abcdef", 2), "ab");
        assert_eq!(shortened("abc", 5), "abc");
    }

    #[test]
    fn a_panel_stays_on_every_screen_at_the_side_of_a_wide_one_and_the_foot_of_a_tall_one() {
        let _still = still();
        for screen in [
            (1920.0, 1080.0),
            (1280.0, 720.0),
            (390.0, 844.0),
            (320.0, 240.0),
            (120.0, 90.0),
            (20.0, 300.0),
            (1.0, 1.0),
        ] {
            for lines in [0, 3, 200] {
                let mut scroll = Scroll {
                    row: 1000,
                    carry: 0.0,
                };
                let laid = lay(&panel(lines), screen, &mut scroll);
                on_screen(&laid, screen);
                assert!(scroll.row <= laid.rows.saturating_sub(laid.shown));
            }
        }
        let wide = lay(&panel(3), (1280.0, 720.0), &mut Scroll::default());
        let margin = 4.0 * scale((1280.0, 720.0));
        let right = wide.frame.x + wide.frame.w;
        assert!((right - (1280.0 - margin)).abs() < 1e-3, "at the right");
        assert_eq!(wide.frame.y, margin);
        let tall = lay(&panel(3), (390.0, 844.0), &mut Scroll::default());
        assert_eq!(
            (tall.frame.x, tall.frame.y + tall.frame.h),
            (
                4.0 * scale((390.0, 844.0)),
                844.0 - 4.0 * scale((390.0, 844.0))
            ),
            "at the foot"
        );
        assert!(tall.frame.w > 380.0, "the width of the screen");
        // A long one shows what fits, with a bar beside it.
        let long = lay(&panel(200), (1280.0, 720.0), &mut Scroll::default());
        assert!(long.shown < long.rows);
        assert!(
            long.paints
                .iter()
                .any(|paint| matches!(paint, Paint::Fill { color, .. } if *color == BAR))
        );
        // A short one needs no bar.
        assert!(
            !wide
                .paints
                .iter()
                .any(|paint| matches!(paint, Paint::Fill { color, .. } if *color == BAR))
        );
    }

    #[test]
    fn the_wheel_and_drags_scroll_and_the_close_box_closes() {
        let _still = still();
        let screen = (1280.0, 720.0);
        let mut scroll = Scroll::default();
        let laid = lay(&panel(200), screen, &mut scroll);
        let inside = (laid.body.x + 10.0, laid.body.y + 10.0);
        let most = laid.rows - laid.shown;
        assert_eq!(
            respond(
                &laid,
                &mut scroll,
                Event::Wheel {
                    lines: -2.0,
                    at: inside
                }
            ),
            Response::Used
        );
        assert_eq!(scroll.row, 6);
        respond(
            &laid,
            &mut scroll,
            Event::Wheel {
                lines: 10.0,
                at: inside,
            },
        );
        assert_eq!(scroll.row, 0, "not above the top");
        respond(
            &laid,
            &mut scroll,
            Event::Wheel {
                lines: -1000.0,
                at: inside,
            },
        );
        assert_eq!(scroll.row, most, "nor past the end");
        // A drag of a row and a half up moves one row on, keeping the half.
        let mut scroll = Scroll::default();
        let drag = Event::Drag {
            by: (0.0, -1.5 * laid.row),
            at: inside,
        };
        respond(&laid, &mut scroll, drag);
        assert!(scroll.row == 1 && (scroll.carry - 0.5 * laid.row).abs() < 1e-3);
        respond(&laid, &mut scroll, drag);
        assert_eq!(scroll.row, 3);
        // Outside the panel, nothing; on it, used; on its close box, closed.
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click((1.0, 1.0))),
            Response::Ignored
        );
        assert_eq!(
            respond(
                &laid,
                &mut scroll,
                Event::Drag {
                    by: (0.0, 1.0),
                    at: (1.0, 1.0)
                }
            ),
            Response::Ignored
        );
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(inside)),
            Response::Used
        );
        let close = (laid.close.x + 1.0, laid.close.y + 1.0);
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(close)),
            Response::Close
        );
        assert!(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 2.0,
                h: 2.0
            }
            .contains((1.0, 1.0))
        );
    }

    #[test]
    fn a_click_on_a_link_says_where_it_leads_and_on_other_text_only_that_it_was_taken() {
        let _still = still();
        let screen = (1280.0, 800.0);
        let panel = Panel {
            title: "Torgun".into(),
            items: vec![
                Item::Heading("Feelings".into()),
                Item::Link("Dorna: friend".into(), 7),
                Item::Text("plain".into()),
            ],
            ..Panel::default()
        };
        let mut scroll = Scroll::default();
        let laid = lay(&panel, screen, &mut scroll);
        assert_eq!(laid.links, vec![None, Some(7), None]);
        let row = |index: f32| (laid.body.x + 1.0, laid.body.y + laid.row * index + 1.0);
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(row(1.0))),
            Response::Link(7)
        );
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(row(2.0))),
            Response::Used
        );
        let title = (laid.frame.x + 2.0, laid.frame.y + 2.0);
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(title)),
            Response::Used,
            "its title"
        );
        let linked = laid
            .paints
            .iter()
            .any(|paint| matches!(paint, Paint::Text { color, text, .. } if *color == LINK && text == "Dorna: friend"));
        assert!(linked, "drawn as a link");
    }

    #[test]
    fn tabs_wrap_and_answer_a_click_and_gauges_fill_as_far_as_they_say() {
        let _still = still();
        // D-291: tabs on as many rows as they need, the one shown lit; a
        // gauge's bar coloured by how full, its note after it or, with no
        // room, under it.
        let tabs: Vec<String> = ["Now", "Self", "Things", "People", "Story", "Body", "Mind"]
            .map(String::from)
            .to_vec();
        let gauge = |fill: u16, note: &str| Item::Gauge {
            label: "Water".into(),
            fill,
            note: note.into(),
        };
        let panel = Panel {
            title: "Dorna".into(),
            items: vec![
                Item::Tabs(tabs, 1),
                gauge(900, "asleep"),
                gauge(400, ""),
                gauge(100, "a long note that cannot fit beside the bar"),
                gauge(0, ""),
                Item::Link("Brakk".into(), 3),
            ],
            ..Panel::default()
        };
        let screen = (800.0, 600.0);
        let mut scroll = Scroll::default();
        let laid = lay(&panel, screen, &mut scroll);
        on_screen(&laid, screen);
        let rows: Vec<usize> = laid.tabs.iter().map(|tab| tab.0).collect();
        assert_eq!(rows.first(), Some(&0));
        assert!(rows.last() > Some(&0), "wrapped: {:?}", laid.tabs);
        let filled = |color| {
            laid.paints
                .iter()
                .filter(
                    |paint| matches!(paint, Paint::Fill { color: found, .. } if *found == color),
                )
                .count()
        };
        assert_eq!(filled(TAB_SHOWN), 1);
        assert_eq!(filled(TAB), 6);
        assert_eq!((filled(HIGH), filled(MIDDLING), filled(LOW)), (1, 1, 1));
        assert_eq!(filled(TRACK), 4);
        // D-481: bars no longer than they need be, two side by side where
        // there is room, one with a note over as much of the row as that
        // takes, and one whose note has no room by itself.
        let texts = |items: &[Item], columns: usize| -> Vec<String> {
            let laid = super::rows(items, columns).into_iter();
            laid.map(|(text, _)| text.trim_end().to_string()).collect()
        };
        let needs = ["", "", "asleep", "", ""].map(|note| gauge(500, note));
        assert_eq!(
            texts(&needs, 34),
            [
                "Water           Water",
                "Water          asleep",
                "Water           Water",
            ]
        );
        assert_eq!(texts(&needs[..2], 48), ["Water           Water"]);
        assert_eq!(texts(&needs[..3], 30).len(), 2);
        assert_eq!(
            texts(&[gauge(1, ""), gauge(1, "far too long"), gauge(1, "")], 18),
            ["Water", "Water", "      far too long", "Water"]
        );
        let mixed = [gauge(1, ""), Item::Text("told".into()), gauge(1, "")];
        assert_eq!(texts(&mixed, 40), ["Water", "told", "Water"]);
        // Too narrow for a bar at all, it is still laid out.
        assert_eq!(super::rows(&needs, 1).len(), 11);
        let (on, first, _, which) = laid.tabs[2];
        let at = (
            laid.body.x + laid.cell * (first as f32 + 1.0),
            laid.body.y + laid.row * (on as f32 + 0.5),
        );
        assert_eq!(
            respond(&laid, &mut scroll, Event::Click(at)),
            Response::Tab(which)
        );
        // A link under the pointer says where it leads; elsewhere, nothing.
        let link = laid.links.iter().position(Option::is_some).unwrap();
        let over = (
            laid.body.x + 2.0,
            laid.body.y + laid.row * (link as f32 + 0.5),
        );
        assert_eq!(link_at(&laid, over), Some(3));
        assert_eq!(link_at(&laid, at), None);
        assert_eq!(link_at(&laid, (0.0, 0.0)), None);
    }

    #[test]
    fn a_text_is_cut_by_how_wide_its_letters_are_and_a_gauge_has_its_bar_after_them() {
        // D-711.
        assert_eq!(cut("\u{ac00}\u{b098}\u{b2e4}", 5), "\u{ac00}\u{b098}");
        assert_eq!((cut("abc", 2), cut("abc", 9)), ("ab".into(), "abc".into()));
        let label = "\u{ac00}\u{b098}".to_string();
        let rows = gauge_rows(&[(&label, 500, &String::new())], 20);
        assert_eq!(cells(&rows[0].0), 5 + LONGEST);
    }

    #[test]
    fn a_panel_on_the_left_keeps_left_or_to_the_top_and_within_its_area() {
        let _still = still();
        let panel = |side| Panel {
            title: "Dwarves".into(),
            items: vec![Item::Text("Dorna".into())],
            side,
        };
        let mut scroll = Scroll::default();
        let wide = lay(&panel(Side::Left), (1280.0, 800.0), &mut scroll).frame;
        assert!(wide.x < 640.0, "{wide:?}");
        let tall = lay(&panel(Side::Left), (400.0, 800.0), &mut scroll).frame;
        assert!(tall.y < 400.0, "{tall:?}");
        let below = Rect {
            x: 0.0,
            y: 40.0,
            w: 1280.0,
            h: 760.0,
        };
        let inside = lay_in(&panel(Side::Right), below, (1280.0, 800.0), &mut scroll).frame;
        assert!(inside.y >= 40.0, "{inside:?}");
    }

    #[test]
    fn the_bar_spans_the_top_and_a_tip_stays_on_screen_beside_the_pointer() {
        let _still = still();
        let screen = (800.0, 600.0);
        let (paints, height) = bar(&["Dwarves 5".into(), "Coins 50".into()], screen);
        assert!(height > 0.0);
        assert!(matches!(&paints[1], Paint::Text { text, .. } if text == "Dwarves 5   Coins 50"));
        // On a tall screen, on as many lines as it takes (D-471).
        let (paints, tall) = bar(
            &["Dwarves 5".into(), "Coins 50".into(), "Mood 7".into()],
            (160.0, 600.0),
        );
        assert_eq!(paints.len(), 3, "{paints:?}");
        assert_eq!(tall, 26.0);
        let (_, none) = bar(&[], (800.0, 0.0));
        assert_eq!(none, 0.0);
        for at in [(10.0, 10.0), (790.0, 590.0)] {
            let paints = tip(&["Torgun".into(), "mining".into()], at, screen);
            for paint in &paints {
                if let Paint::Fill { rect, .. } = paint {
                    assert!(rect.x >= 0.0 && rect.x + rect.w <= screen.0, "{rect:?}");
                    assert!(rect.y >= 0.0 && rect.y + rect.h <= screen.1, "{rect:?}");
                }
            }
        }
        assert!(tip(&[], (0.0, 0.0), screen).is_empty());
    }
}
