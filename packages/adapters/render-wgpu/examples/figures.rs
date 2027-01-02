//! What a creature looks like in the game, as a picture, for whoever models it
//! (D-593): from its eight sides, walking, and close up.
//!
//! ```text
//! cargo run --release -p antwika-render-wgpu --example figures -- \
//!     out.png dwarf hat=helm hair=rust beard=long right=pick
//! ```
//!
//! Each look is `name=value`; `right`, `left` and `load` are things held. With
//! `clips=punch,kick` it is at those movements instead, each a row from its side and
//! one from before it.

use antwika_render_wgpu::Image;
use antwika_render_wgpu::figure::{Book, SIDE, Stance, Thing, parse_figures, parse_models};
use antwika_render_wgpu::tileset::parse_tileset;

const DATA: &str = "packages/games/colony/data/";
/// How much larger than its pixels it is shown, and what is behind it.
const LARGER: usize = 4;
const BEHIND: [u8; 3] = [104, 94, 117];
const ACROSS: usize = 8;

fn book() -> Result<Book, String> {
    let read = |name: &str| {
        let path = format!("{DATA}{name}");
        std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))
    };
    let mut file = parse_figures(&read("figures.ron")?)?;
    let models = std::mem::take(&mut file.models);
    let file = file.with(parse_models(&read(&models)?)?)?;
    let tiles =
        parse_tileset(&read("tilesets/colony.ron")?).map_err(|error| format!("{error:?}"))?;
    let none = Image {
        width: 0,
        height: 0,
        rgba: Vec::new(),
    };
    Book::new(file, &tiles, &none, |tone| tone)
}

fn stance(words: &[String], clip: &str) -> Stance {
    let mut stance = Stance {
        figure: words[0].clone(),
        clip: clip.into(),
        ..Stance::default()
    };
    for (name, value) in words[1..].iter().filter_map(|word| word.split_once('=')) {
        if ["right", "left", "load"].contains(&name) {
            let held = Thing::Shape(value.into(), Vec::new());
            stance.holds.insert(name.into(), held);
        } else {
            stance.looks.insert(name.into(), value.into());
        }
    }
    stance
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [out, figure, ..] = &words[..] else {
        return Err("say a file for the picture, and the creature".into());
    };
    let book = book()?;
    if !book.file.figures.contains_key(figure) {
        return Err(format!("no creature is called {figure}"));
    }
    let side = SIDE.unsigned_abs() as usize;
    let clips = words.iter().find_map(|word| word.strip_prefix("clips="));
    let clips: Vec<&str> = clips.map_or(Vec::new(), |it| it.split(',').collect());
    let rows = if clips.is_empty() { 3 } else { clips.len() * 2 };
    let (wide, high) = (ACROSS * side * LARGER, rows * side * LARGER);
    let mut rgb = BEHIND.repeat(wide * high);
    // A picture, its corner there, each of its pixels so large.
    let mut put = |rgba: &[u8], (left, top): (usize, usize), larger: usize| {
        for (at, pixel) in rgba.chunks(4).enumerate().filter(|it| it.1[3] > 0) {
            let (x, y) = (at % side * larger, at / side * larger);
            for (x, y) in (0..larger * larger).map(|n| (x + n % larger, y + n / larger)) {
                let to = ((top + y) * wide + left + x) * 3;
                let share = f32::from(pixel[3]) / 255.0;
                for (own, new) in rgb[to..to + 3].iter_mut().zip(pixel) {
                    *own = (f32::from(*own) * (1.0 - share) + f32::from(*new) * share) as u8;
                }
            }
        }
    };
    for (nth, clip) in clips.iter().enumerate() {
        let own = stance(&words[1..], clip);
        let frames = book.clip(&own).map_or(0, |clip| clip.frames);
        for (at, way) in (0..frames.min(8)).flat_map(|at| [(at, 2), (at, 0)]) {
            let row = nth * 2 + usize::from(way == 0);
            let left = at as usize * side * LARGER;
            put(
                &book.drawn(&own, at, way),
                (left, row * side * LARGER),
                LARGER,
            );
        }
    }
    let (stands, walks) = (stance(&words[1..], "stand"), stance(&words[1..], "walk"));
    let plain = clips.is_empty();
    for at in (0..8_u8).filter(|_| plain) {
        let left = usize::from(at) * side * LARGER;
        put(&book.drawn(&stands, 0, at), (left, 0), LARGER);
        let step = book.drawn(&walks, u32::from(at), 2);
        put(&step, (left, side * LARGER), LARGER);
    }
    // Close up, a picture is four cells each way, in pixels of their own.
    for (nth, way) in [0, 1, 7, 2, 4].into_iter().enumerate().filter(|_| plain) {
        for ((x, y), rgba) in book.close_up(&stands, 0, way).cells {
            let left = nth * side * 6 + x.unsigned_abs() as usize * side;
            put(
                &rgba,
                (left, side * (LARGER * 2 + y.unsigned_abs() as usize)),
                1,
            );
        }
    }
    let file = std::fs::File::create(out).map_err(|error| format!("{out}: {error}"))?;
    let mut encoder = png::Encoder::new(file, wide as u32, high as u32);
    encoder.set_color(png::ColorType::Rgb);
    let written = encoder.write_header();
    let written = written.and_then(|mut writer| writer.write_image_data(&rgb));
    written.map_err(|error| error.to_string())
}
