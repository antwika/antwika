//! Generates the game's own component types from `data/schemas`, and the
//! words its minds are written in from `data/minds/vocabulary.ron`
//! (D-117): a module of constants for each list, a word's number its
//! place in the list; and the catalogue's kinds and workshops by name,
//! from `data/content`, so that code names a kind rather than counts to
//! it (D-156).

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join("data/schemas");
    println!("cargo::rerun-if-changed={}", dir.display());
    let code = antwika_codegen::generate_dir(&dir).unwrap_or_else(|error| panic!("{error}"));
    let out_dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let out = Path::new(&out_dir);
    std::fs::write(out.join("components.rs"), code).expect("OUT_DIR is writable");
    let vocabulary = root.join("data/minds/vocabulary.ron");
    println!("cargo::rerun-if-changed={}", vocabulary.display());
    let text = std::fs::read_to_string(&vocabulary).expect("the vocabulary is there");
    let tasks = root.join("data/minds/tasks.ron");
    println!("cargo::rerun-if-changed={}", tasks.display());
    let tasks = std::fs::read_to_string(&tasks).expect("the tasks are there");
    let places = root.join("data/minds/places.ron");
    println!("cargo::rerun-if-changed={}", places.display());
    let places = std::fs::read_to_string(&places).expect("the place sets are there");
    let code = format!(
        "{}{}{}",
        words(&text),
        task_words(&tasks),
        place_sets(&places)
    );
    std::fs::write(out.join("words.rs"), code).expect("OUT_DIR is writable");
    let mut content = String::new();
    for (module, file) in [("kinds", "kinds.ron"), ("workshops", "workshops.ron")] {
        let path = root.join("data/content").join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("the content is there");
        content.push_str(&named(module, &text));
    }
    std::fs::write(out.join("content.rs"), content).expect("OUT_DIR is writable");
}

/// Rust for `tasks.ron` (D-156): a constant for each task, by its place,
/// its names, and those that are `work`.
fn task_words(text: &str) -> String {
    let entries: Vec<(String, bool)> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter_map(|line| {
            let name = line.strip_prefix("(name: \"")?.split('"').next()?;
            Some((name.to_string(), line.contains("work: true")))
        })
        .collect();
    let mut code = String::from("#[allow(dead_code)]\npub(crate) mod tasks {\n");
    for (number, (name, _)) in entries.iter().enumerate() {
        writeln!(
            code,
            "    pub(crate) const {}: u32 = {number};",
            name.to_uppercase()
        )
        .unwrap();
    }
    let names: Vec<&str> = entries.iter().map(|(name, _)| name.as_str()).collect();
    writeln!(code, "    pub(crate) const NAMES: &[&str] = &{names:?};").unwrap();
    let work: Vec<String> = entries
        .iter()
        .filter(|(_, work)| *work)
        .map(|(name, _)| name.to_uppercase())
        .collect();
    writeln!(code, "    /// The tasks that are work (D-143).").unwrap();
    writeln!(
        code,
        "    pub(crate) const WORK: &[u32] = &[{}];\n}}",
        work.join(", ")
    )
    .unwrap();
    code
}

/// The value of `key` in a line of RON, `key: "a"`, `key: 3` or
/// `key: ["a", "b"]`, as written.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let from = line.find(&format!("{key}: "))? + key.len() + 2;
    let rest = &line[from..];
    let end = if rest.starts_with('[') {
        rest.find(']')? + 1
    } else {
        rest.find([',', ')']).unwrap_or(rest.len())
    };
    Some(&rest[..end])
}

/// The constant for a word of a vocabulary list, `"a-b"` as `A_B`.
fn constant(list: &str, word: &str) -> String {
    let word = word
        .trim()
        .trim_matches('"')
        .to_uppercase()
        .replace('-', "_");
    format!("crate::words::{list}::{word}")
}

/// Rust for `places.ron` (D-159): each simple set of places as a
/// `Gathered`, its words as the vocabulary's constants, so that a word
/// it does not know fails to build.
fn place_sets(text: &str) -> String {
    let mut code = String::from(
        "/// The simple sets of places, as `data/minds/places.ron` says (D-159).\n\
         pub(crate) const GATHERED: &[crate::tasks::Gathered] = &[\n",
    );
    let lines = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter(|line| line.starts_with("(set: "));
    for line in lines {
        let word = |key| field(line, key).expect("a place set says its set and source");
        let senses: Vec<String> = word("senses")
            .trim_matches(['[', ']'])
            .split(',')
            .filter(|sense| !sense.trim().is_empty())
            .map(|sense| constant("place_sensors", sense))
            .collect();
        let suits =
            field(line, "suits").map_or("u32::MAX".to_string(), |role| constant("roles", role));
        writeln!(
            code,
            "    crate::tasks::Gathered {{ set: {}, source: {}, nearest: {}, aims: {}, climbs: {}, senses: &[{}], suits: {suits} }},",
            constant("places", word("set")),
            constant("sources", word("source")),
            field(line, "nearest").unwrap_or("0"),
            field(line, "aims").unwrap_or("false"),
            field(line, "climbs").unwrap_or("false"),
            senses.join(", "),
        )
        .unwrap();
    }
    code.push_str("];\n");
    code
}

/// Rust for a list of content, each entry `(name: "a-b", ...)` on a line of
/// its own: `pub mod module { pub const A_B: u32 = 0; ... }`, its number
/// its place in the list, as the world's generator numbers it.
fn named(module: &str, text: &str) -> String {
    let mut code = format!("#[allow(dead_code)]\npub(crate) mod {module} {{\n");
    let names = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim_start())
        .filter_map(|line| line.strip_prefix("(name: \""))
        .filter_map(|line| line.split('"').next());
    for (number, name) in names.enumerate() {
        let constant = name.to_uppercase().replace('-', "_");
        writeln!(code, "    pub(crate) const {constant}: u32 = {number};").unwrap();
    }
    code.push_str("}\n");
    code
}

/// Rust for the vocabulary's lists: `key: ["a", "b"]` becomes `pub mod
/// key { pub const A: u32 = 0; pub const B: u32 = 1; pub const NAMES ... }`.
fn words(text: &str) -> String {
    let text: String = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut code = String::new();
    let mut rest = text.as_str();
    while let Some(open) = rest.find('[') {
        let key = rest[..open]
            .trim_end()
            .trim_end_matches(':')
            .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or("")
            .to_string();
        let close = rest[open..].find(']').expect("a list closes") + open;
        let names: Vec<&str> = rest[open + 1..close]
            .split(',')
            .map(|name| name.trim().trim_matches('"'))
            .filter(|name| !name.is_empty())
            .collect();
        writeln!(code, "#[allow(dead_code)]\npub(crate) mod {key} {{").unwrap();
        for (number, name) in names.iter().enumerate() {
            writeln!(
                code,
                "    pub(crate) const {}: u32 = {number};",
                name.to_uppercase()
            )
            .unwrap();
        }
        writeln!(
            code,
            "    pub(crate) const NAMES: &[&str] = &{names:?};\n}}"
        )
        .unwrap();
        rest = &rest[close + 1..];
    }
    code
}
