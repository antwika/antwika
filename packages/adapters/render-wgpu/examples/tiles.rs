//! Paints the sheets of the game's art from their models (D-596): each sheet there
//! is a model of, `data/art/models/SHEET.glb`, into `data/art/SHEET.png`.
//!
//! ```text
//! python3 scripts/art/models.py --sheets target/sheets.ron
//! cargo run --release -p antwika-render-wgpu --example tiles -- target/sheets.ron
//! ```
//!
//! `cargo xtask art` does both. With `--check` it writes nothing, and fails if a
//! sheet is not what its models make; with names after it, it paints those sheets.
//!
//! With `--iso=FOLDER` it paints them there as the isometric view has them (D-597),
//! for `scripts/tileset.py`: of each cell what stands or lies in it, in one three
//! times as large, or twice if small, of the model `NAME iso` if there is one; and in
//! `FOLDER/flat` the ground under what has both.
//!
//! Every sprite of a sheet's index with a cell of its own is painted: by the model
//! of its name, or of that after `model:`; and with `figure:`, a creature as it
//! looks in the game, in the nearest of the palette's colours:
//!
//! ```text
//! bed-sleeping 1 0
//!   model: bed
//!   figure: dwarf stand 0 0 sex=m eyes=shut in skin beard linen at 0 -3 above 19
//! ```

use antwika_render_wgpu::Image;
use antwika_render_wgpu::figure::sheet::ISOMETRIC;
use antwika_render_wgpu::figure::tiles::{
    GLINT, INK, Sheets, Sprite, Step, foot, painted, parse_sheets, turned,
};
use antwika_render_wgpu::figure::{Book, FEET, SIDE, Stance, Thing, parse_figures, parse_models};
use antwika_render_wgpu::tileset::parse_tileset;
use std::collections::BTreeMap;

const DATA: &str = "packages/games/colony/data/";

type Color = [u8; 3];
/// A sheet: how wide it is, and its pixels.
type Painted = (usize, Vec<[u8; 4]>);
/// Where a picture goes in its sheet, how many cells it takes, and its pixels.
type Placed = ((usize, usize), (u8, u8), Vec<[u8; 4]>);

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn color(text: &str) -> Option<Color> {
    let part = |at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// The palette: its ramps in order, its ink, and its glint.
struct Palette {
    ramps: Vec<(String, Vec<Color>)>,
    ink: Color,
    glint: Color,
}

impl Palette {
    fn read() -> Result<Self, String> {
        let text = read(&format!("{DATA}art/palette.txt"))?;
        let mut own = Self {
            ramps: Vec::new(),
            ink: [0; 3],
            glint: [0; 3],
        };
        for line in text.lines() {
            let Some((name, colors)) = line.split_once(':') else {
                continue;
            };
            let mut colors = colors.split_whitespace().filter_map(color);
            if let Some(name) = name.strip_prefix("ramp ") {
                own.ramps.push((name.into(), colors.collect()));
            } else if name == "color ink" {
                own.ink = colors.next_back().unwrap_or_default();
            } else if name == "color glint" {
                own.glint = colors.next_back().unwrap_or_default();
            }
        }
        Ok(own)
    }

    fn number(&self, name: &str) -> Option<(u8, u8)> {
        let at = self.ramps.iter().position(|ramp| ramp.0 == name)?;
        Some((at as u8, self.ramps[at].1.len() as u8 - 1))
    }

    fn pixel(&self, (ramp, step, clear): Step) -> [u8; 4] {
        let [r, g, b] = match ramp {
            INK => self.ink,
            GLINT => self.glint,
            _ => self.ramps[usize::from(ramp)].1[usize::from(step)],
        };
        if clear == 0 { [0; 4] } else { [r, g, b, clear] }
    }

    /// The nearest to `own` of the colours of the ramps `of`, or of ink.
    fn nearest(&self, own: Color, of: &[&str]) -> Color {
        let ramps = self.ramps.iter().filter(|it| of.contains(&it.0.as_str()));
        let all = ramps.flat_map(|ramp| &ramp.1).chain([&self.ink]);
        let far = |it: &Color| {
            let by = |at: usize| (i32::from(own[at]) - i32::from(it[at])).pow(2);
            by(0) * 18 + by(1) * 27 + by(2) * 15
        };
        all.copied().min_by_key(|it| far(it)).unwrap_or(own)
    }
}

/// A sprite of an index with a cell of its own: its name, its cell, and its fields.
struct Entry {
    name: String,
    cell: (usize, usize),
    fields: BTreeMap<String, String>,
}

/// The size of an index's cells, and its entries.
fn index(text: &str) -> (usize, Vec<Entry>) {
    let (mut size, mut all) = (0, Vec::<Entry>::new());
    let mut own = false;
    for line in text.lines().filter(|it| !it.trim_start().starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match (&words[..], line.starts_with(' ')) {
            (["size:", number], _) => size = number.parse().unwrap_or(0),
            ([field, ..], true) if own => {
                let value = words[1..].join(" ");
                let field = field.trim_end_matches(':').to_string();
                all.last_mut().map(|it| it.fields.insert(field, value));
            }
            ([name, column, row], false) => {
                own = true;
                all.push(Entry {
                    name: (*name).into(),
                    cell: (column.parse().unwrap_or(0), row.parse().unwrap_or(0)),
                    fields: BTreeMap::new(),
                });
            }
            ([_], false) => own = false,
            _ => {}
        }
    }
    (size, all)
}

fn book() -> Result<Book, String> {
    let mut file = parse_figures(&read(&format!("{DATA}figures.ron"))?)?;
    let models = std::mem::take(&mut file.models);
    let file = file.with(parse_models(&read(&format!("{DATA}{models}"))?)?)?;
    let tiles = parse_tileset(&read(&format!("{DATA}tilesets/colony.ron"))?);
    let none = Image {
        width: 0,
        height: 0,
        rgba: Vec::new(),
    };
    let tiles = tiles.map_err(|error| format!("{error:?}"))?;
    Book::new(file, &tiles, &none, |tone| tone)
}

/// How `words` have a creature stand, and the frame of what it is at.
fn stance(words: &[&str]) -> (Stance, u32) {
    let mut stance = Stance {
        figure: words[0].into(),
        clip: words[1].into(),
        ..Stance::default()
    };
    for (name, value) in words.iter().filter_map(|word| word.split_once('=')) {
        if ["right", "left", "load"].contains(&name) {
            let held = Thing::Shape(value.into(), Vec::new());
            stance.holds.insert(name.into(), held);
        } else {
            stance.looks.insert(name.into(), value.into());
        }
    }
    let frame = words.get(2).and_then(|it| it.parse().ok());
    (stance, frame.unwrap_or(0))
}

/// The ramps a creature told of by `words` is in.
fn named<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let at = words.iter().position(|it| *it == "in");
    at.map_or(Vec::new(), |at| words[at + 1..].to_vec())
}

/// A creature as `text` has it, in the isometric view, on `picture`, `side` pixels a
/// side: so far off its place, and above the row `iso` has, if it says so.
fn stood(
    book: &Book,
    palette: &Palette,
    (text, iso): (&str, &str),
    picture: &mut [[u8; 4]],
    side: i32,
) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (stance, frame) = stance(&words);
    let way: u8 = words.get(3).and_then(|it| it.parse().ok()).unwrap_or(0);
    let off: Vec<i32> = iso
        .split_whitespace()
        .filter_map(|it| it.parse().ok())
        .collect();
    let (dx, dy, above) = match off[..] {
        [dx, dy, above] => (dx, dy, above),
        _ => (0, 0, side),
    };
    let drawn = book.drawn(&stance, frame, way + ISOMETRIC);
    let of = named(&words);
    for (x, y) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))) {
        let at = ((y * SIDE + x) * 4) as usize;
        let to = (
            x - FEET.0 + side / 2 + dx,
            y - FEET.1 + i32::from(foot(side as u8)) + dy,
        );
        let within = (0..side).contains(&to.0) && (0..above.min(side)).contains(&to.1);
        if within && drawn[at + 3] == 255 {
            let [r, g, b] = palette.nearest([drawn[at], drawn[at + 1], drawn[at + 2]], &of);
            picture[(to.1 * side + to.0) as usize] = [r, g, b, 255];
        }
    }
}

/// A creature as `text` has it, put on `picture`, of one cell of 32 pixels.
fn figure(book: &Book, palette: &Palette, text: &str, picture: &mut [[u8; 4]]) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let after = |word: &str| words.iter().position(|it| *it == word);
    let number = |at: usize| words.get(at).and_then(|it| it.parse::<i32>().ok());
    let (stance, frame) = stance(&words);
    let drawn = book.drawn(&stance, frame, number(3).unwrap_or(0) as u8);
    let solid = |x: i32, y: i32| drawn[((y * SIDE + x) * 4 + 3) as usize] == 255;
    let columns = (0..SIDE).filter(|&x| (0..SIDE).any(|y| solid(x, y)));
    let columns: Vec<i32> = columns.collect();
    let (first, last) = (columns[0], columns[columns.len() - 1]);
    // What is wider than its cell about its feet is put in its middle.
    let left = if first < FEET.0 - 16 || last > FEET.0 + 15 {
        (first + last) / 2 - 15
    } else {
        FEET.0 - 16
    };
    let to = after("at").map_or((0, 0), |at| {
        (number(at + 1).unwrap_or(0), number(at + 2).unwrap_or(0))
    });
    let above = after("above").and_then(|at| number(at + 1)).unwrap_or(32);
    let of = named(&words);
    for (x, y) in (0..32).flat_map(|y| (0..32).map(move |x| (x, y))) {
        let from = (x - to.0 + left, y - to.1 + FEET.1 - 28);
        if y >= above || !(0..SIDE).contains(&from.0) || !(0..SIDE).contains(&from.1) {
            continue;
        }
        let at = ((from.1 * SIDE + from.0) * 4) as usize;
        let own = [drawn[at], drawn[at + 1], drawn[at + 2]];
        let pixel = &mut picture[(y * 32 + x) as usize];
        match drawn[at + 3] {
            255 => {
                let [r, g, b] = palette.nearest(own, &of);
                *pixel = [r, g, b, 255];
            }
            0 => {}
            _ if pixel[3] == 0 => {
                let [r, g, b] = palette.ink;
                *pixel = [r, g, b, 102];
            }
            _ => {}
        }
    }
}

fn png(path: &str) -> Result<Painted, String> {
    let file = std::fs::File::open(path).map_err(|error| format!("{path}: {error}"))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader.output_buffer_size().ok_or("too large")?;
    let mut all = vec![0; size];
    let info = reader.next_frame(&mut all).map_err(|e| e.to_string())?;
    let pixels = all.chunks(4).map(|it| [it[0], it[1], it[2], it[3]]);
    Ok((info.width as usize, pixels.collect()))
}

fn written(path: &str, wide: usize, pixels: &[[u8; 4]]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
    let mut encoder = png::Encoder::new(file, wide as u32, (pixels.len() / wide) as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    let bytes: Vec<u8> = pixels.iter().flatten().copied().collect();
    writer
        .write_image_data(&bytes)
        .map_err(|error| error.to_string())
}

/// The sheet `name` as the isometric view has it, each cell in one of its own: how
/// wide it is, and its pixels; and the ground alone of what stands on some.
fn iso_sheet(
    name: &str,
    sheets: &Sheets,
    palette: &Palette,
    book: &Book,
) -> Result<[Painted; 2], String> {
    let (size, entries) = index(&read(&format!("{DATA}art/{name}.txt"))?);
    let side = if size == 32 { 96 } else { 32 };
    let none = BTreeMap::new();
    let models = sheets.get(name).unwrap_or(&none);
    let ramps = |name: &str| palette.number(name);
    let wrong = |own: &str| {
        let own = own.to_string();
        move |error| format!("{name}: {own}: {error}")
    };
    let (mut stands, mut lies): (Vec<Placed>, Vec<Placed>) = (Vec::new(), Vec::new());
    for entry in entries {
        let own = entry.fields.get("model").unwrap_or(&entry.name);
        let model = models
            .get(&format!("{own} iso"))
            .or_else(|| models.get(own));
        let mut cells = (1, 1);
        let mut pictures = vec![vec![[0; 4]; side * side]];
        if let Some(model) = model.filter(|model| !model.wraps) {
            cells = model.cells;
            let all = turned(model, size as u8, side as u8, &ramps).map_err(wrong(own))?;
            let pixels = |cell: Vec<Step>| cell.into_iter().map(|it| palette.pixel(it)).collect();
            pictures = all.into_iter().map(pixels).collect();
            let plain = model.parts.iter().filter(|part| part.plain).cloned();
            let ground = Sprite {
                parts: plain.collect(),
                ..model.clone()
            };
            if !ground.parts.is_empty() && ground.parts.len() < model.parts.len() {
                let steps = painted(&ground, size as u8, &ramps).map_err(wrong(own))?;
                let pixels = steps.into_iter().map(|it| palette.pixel(it)).collect();
                lies.push((entry.cell, cells, pixels));
            }
        }
        if let Some(text) = entry.fields.get("figure") {
            let iso = entry.fields.get("iso").map_or("", String::as_str);
            stood(book, palette, (text, iso), &mut pictures[0], side as i32);
        }
        for (nth, pixels) in pictures.into_iter().enumerate() {
            let (x, y) = (nth % usize::from(cells.0), nth / usize::from(cells.0));
            stands.push(((entry.cell.0 + x, entry.cell.1 + y), (1, 1), pixels));
        }
    }
    let (wide, _) = png(&format!("{DATA}art/{name}.png"))?;
    Ok([
        laid(stands, side, wide / size),
        laid(lies, size, wide / size),
    ])
}

/// `pictures` in a sheet of cells `size` pixels a side, at least `least` across.
fn laid(pictures: Vec<Placed>, size: usize, least: usize) -> Painted {
    let far = |of: fn(&Placed) -> usize| pictures.iter().map(of).max().unwrap_or(0);
    let wide = far(|it| it.0.0 + usize::from(it.1.0)).max(least) * size;
    let high = far(|it| it.0.1 + usize::from(it.1.1)) * size;
    let mut all = vec![[0; 4]; wide * high];
    for ((column, row), cells, pixels) in pictures {
        for (nth, line) in pixels.chunks(usize::from(cells.0) * size).enumerate() {
            let from = (row * size + nth) * wide + column * size;
            all[from..from + line.len()].copy_from_slice(line);
        }
    }
    (wide, all)
}

/// The sheet `name` as its models make it: how wide it is, and its pixels.
fn sheet(name: &str, sheets: &Sheets, palette: &Palette, book: &Book) -> Result<Painted, String> {
    let (size, entries) = index(&read(&format!("{DATA}art/{name}.txt"))?);
    let none = BTreeMap::new();
    let models = sheets.get(name).unwrap_or(&none);
    let mut pictures: Vec<Placed> = Vec::new();
    for entry in entries {
        let own = entry.fields.get("model").unwrap_or(&entry.name);
        let (cells, mut pixels) = match (models.get(own), entry.fields.get("figure")) {
            (Some(model), _) => {
                let ramps = |name: &str| palette.number(name);
                let steps = painted(model, size as u8, &ramps)
                    .map_err(|error| format!("{name}: {own}: {error}"))?;
                let pixels = steps.into_iter().map(|step| palette.pixel(step));
                (model.cells, pixels.collect())
            }
            (None, Some(_)) => ((1, 1), vec![[0; 4]; size * size]),
            _ => {
                // One of a block is painted with its first.
                let (x, y) = entry.cell;
                let within = pictures.iter().any(|((left, top), cells, _)| {
                    let (wide, high) = (usize::from(cells.0), usize::from(cells.1));
                    (*left..left + wide).contains(&x) && (*top..top + high).contains(&y)
                });
                if within {
                    continue;
                }
                return Err(format!("{name}: no model of {own}"));
            }
        };
        if let Some(text) = entry.fields.get("figure") {
            figure(book, palette, text, &mut pixels);
        }
        pictures.push((entry.cell, cells, pixels));
    }
    Ok(laid(pictures, size, 0))
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (flags, words): (Vec<String>, Vec<String>) =
        words.into_iter().partition(|it| it.starts_with("--"));
    let [made, only @ ..] = &words[..] else {
        return Err("say the file `models.py --sheets` has made".into());
    };
    let sheets = parse_sheets(&read(made)?)?;
    let (palette, book) = (Palette::read()?, book()?);
    // Those of creatures alone have no models of their own.
    let all = sheets.keys().map(String::as_str).chain(["dwarf", "folk"]);
    let all: std::collections::BTreeSet<&str> = all.collect();
    let mut stale = Vec::new();
    if let Some(folder) = flags.iter().find_map(|it| it.strip_prefix("--iso=")) {
        std::fs::create_dir_all(format!("{folder}/flat")).map_err(|error| error.to_string())?;
        for name in all {
            let [stands, lies] = iso_sheet(name, &sheets, &palette, &book)?;
            written(&format!("{folder}/{name}.png"), stands.0, &stands.1)?;
            if !lies.1.is_empty() {
                written(&format!("{folder}/flat/{name}.png"), lies.0, &lies.1)?;
            }
        }
        return Ok(());
    }
    for name in all {
        if !only.is_empty() && !only.iter().any(|it| it == name) {
            continue;
        }
        let (wide, pixels) = sheet(name, &sheets, &palette, &book)?;
        let path = format!("{DATA}art/{name}.png");
        if png(&path).is_ok_and(|it| it == (wide, pixels.clone())) {
            continue;
        }
        if flags.iter().any(|it| it == "--check") {
            stale.push(name);
        } else {
            written(&path, wide, &pixels)?;
            eprintln!("painted {path}");
        }
    }
    if stale.is_empty() {
        return Ok(());
    }
    Err(format!(
        "not what their models make: {}; run cargo xtask art",
        stale.join(", ")
    ))
}
