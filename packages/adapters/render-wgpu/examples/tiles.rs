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
use antwika_render_wgpu::figure::tiles::{GLINT, INK, Sheets, Step, painted, parse_sheets};
use antwika_render_wgpu::figure::{Book, FEET, SIDE, Stance, Thing, parse_figures, parse_models};
use antwika_render_wgpu::tileset::parse_tileset;
use std::collections::BTreeMap;

const DATA: &str = "packages/games/colony/data/";

type Color = [u8; 3];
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

/// A creature as `text` has it, put on `picture`, of one cell of 32 pixels.
fn figure(book: &Book, palette: &Palette, text: &str, picture: &mut [[u8; 4]]) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let after = |word: &str| words.iter().position(|it| *it == word);
    let number = |at: usize| words.get(at).and_then(|it| it.parse::<i32>().ok());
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
    let (frame, way) = (number(2).unwrap_or(0), number(3).unwrap_or(0));
    let drawn = book.drawn(&stance, frame as u32, way as u8);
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
    let of: Vec<&str> = after("in").map_or(Vec::new(), |at| words[at + 1..].to_vec());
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

fn png(path: &str) -> Result<(usize, Vec<[u8; 4]>), String> {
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

/// The sheet `name` as its models make it: how wide it is, and its pixels.
fn sheet(
    name: &str,
    sheets: &Sheets,
    palette: &Palette,
    book: &Book,
) -> Result<(usize, Vec<[u8; 4]>), String> {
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
    let far = |of: fn(&Placed) -> usize| pictures.iter().map(of).max().unwrap_or(0);
    let wide = far(|it| it.0.0 + usize::from(it.1.0)) * size;
    let high = far(|it| it.0.1 + usize::from(it.1.1)) * size;
    let mut all = vec![[0; 4]; wide * high];
    for ((column, row), cells, pixels) in pictures {
        for (nth, line) in pixels.chunks(usize::from(cells.0) * size).enumerate() {
            let from = (row * size + nth) * wide + column * size;
            all[from..from + line.len()].copy_from_slice(line);
        }
    }
    Ok((wide, all))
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
